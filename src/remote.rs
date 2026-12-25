// SPDX-License-Identifier: MIT
//! Immutable, opt-in S3 backup. Only the CLI calls the network entry points.
use crate::archive;
use axum::{body::Bytes, http::Uri};
use object_store::{
    aws::{AmazonS3, AmazonS3Builder, S3ConditionalPut},
    path::Path as Key,
    Error as StoreError, ObjectStore, PutMode,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env,
    error::Error,
    io::{Read, Seek, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
// Object boundaries are part of the v1 storage layout. Individual objects are
// small enough for conditional PUT, even when a recording exceeds 5 GiB.
const PART: u64 = 8 * 1024 * 1024;

fn folder(prefix: &str) -> Result<Key> {
    if prefix.len() > 320
        || !prefix.split('/').all(|s| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    {
        return Err("Use a relative folder prefix without empty components or ..".into());
    }
    Ok(Key::parse(format!("{prefix}/v1"))?)
}

fn location(prefix: &str, id: &str) -> Result<Key> {
    if !archive::valid_id(id) {
        return Err("Use a lowercase SHA-256 tape ID".into());
    }
    Ok(folder(prefix)?.child(id))
}

fn endpoint(s: &str) -> Result<bool> {
    let uri: Uri = s.parse().map_err(|_| "Invalid S3 endpoint")?;
    let host = uri.host().ok_or("Missing S3 endpoint host")?;
    let local = uri.scheme_str() == Some("http") && matches!(host, "127.0.0.1" | "[::1]");
    if !local && uri.scheme_str() != Some("https")
        || host.is_empty()
        || s.contains(['@', '?', '#', '%', '\\'])
        || uri.path() != "/"
    {
        return Err("Set the S3 API origin only. Use HTTPS or an HTTP loopback address".into());
    }
    Ok(local)
}

fn setting(name: &str) -> Result<String> {
    env::var(name)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Set {name} for private S3 storage").into())
}

fn client() -> Result<AmazonS3> {
    let origin = setting("TAPEDECK_S3_ENDPOINT")?;
    let http = endpoint(&origin)?;
    let bucket = setting("TAPEDECK_S3_BUCKET")?;
    if !(3..=63).contains(&bucket.len())
        || bucket.contains("..")
        || !bucket
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'))
    {
        return Err("Set a valid private S3 bucket name".into());
    }
    // Explicit credentials and endpoint only. No implicit cloud metadata lookup.
    let mut builder = AmazonS3Builder::new()
        .with_endpoint(origin.trim_end_matches('/'))
        .with_allow_http(http)
        .with_bucket_name(bucket)
        .with_region(env::var("TAPEDECK_S3_REGION").unwrap_or_else(|_| "us-east-1".into()))
        .with_virtual_hosted_style_request(false)
        .with_conditional_put(S3ConditionalPut::ETagMatch)
        .with_access_key_id(setting("AWS_ACCESS_KEY_ID")?)
        .with_secret_access_key(setting("AWS_SECRET_ACCESS_KEY")?);
    if env::var_os("AWS_SESSION_TOKEN").is_some() {
        builder = builder.with_token(setting("AWS_SESSION_TOKEN")?);
    }
    builder
        .build()
        .map_err(|_| "Check private S3 settings".into())
}

async fn read(store: &dyn ObjectStore, key: &Key, limit: u64) -> Result<Bytes> {
    let object = store
        .get(key)
        .await
        .map_err(|_| "Could not read tape object. Check the ID, prefix and access.")?;
    if object.meta.size == 0 || object.meta.size > limit {
        return Err("Unexpected tape object size".into());
    }
    Ok(object.bytes().await.map_err(|_| "Incomplete tape object")?)
}

async fn create(store: &dyn ObjectStore, key: &Key, body: Bytes) -> Result<()> {
    match store
        .put_opts(key, body.clone().into(), PutMode::Create.into())
        .await
    {
        Ok(_) | Err(StoreError::AlreadyExists { .. }) => (),
        Err(_) => {
            return Err(
                "S3 conditional write failed. Check permissions and retry the same tape.".into(),
            )
        }
    }
    // Read back both new writes and existing parts. A retry can reuse only
    // identical bytes, never a conflicting object with the same name.
    if read(store, key, body.len() as u64).await? != body {
        return Err("Remote tape object differs. No overwrite attempted.".into());
    }
    Ok(())
}

fn members(tape: &Value) -> impl Iterator<Item = (&str, &str, u64)> {
    // Both callers validate the complete schema before deriving any paths.
    archive::members(tape).map(|v| {
        (
            v["file"].as_str().unwrap(),
            v["sha256"].as_str().unwrap(),
            v["bytes"].as_u64().unwrap(),
        )
    })
}

fn part(base: &Key, sha: &str, offset: u64) -> Key {
    base.child("media")
        .child(sha)
        .child((offset / PART).to_string())
}

// A changed chunk must never claim an immutable key. For a multipart
// recording, pin the running hash at each boundary on the same file handle.
// Verify the complete pass against the manifest before writing any part.
// The final checkpoint is already in the manifest. Single-part members
// need no extra pass. Retained digests cost 4 KiB per GiB of media.
fn checkpoints(source: &mut (impl Read + Seek), size: u64, sha: &str) -> Result<Vec<[u8; 32]>> {
    let mut checks = Vec::new();
    if size > PART {
        let mut digest = Sha256::new();
        let mut buffer = vec![0; PART as usize];
        let mut remaining = size;
        while remaining > 0 {
            let n = PART.min(remaining);
            source.read_exact(&mut buffer[..n as usize])?;
            digest.update(&buffer[..n as usize]);
            remaining -= n;
            if remaining > 0 {
                checks.push(digest.clone().finalize().into());
            }
        }
        if format!("{:x}", digest.finalize()) != sha {
            return Err("Recording changed during save".into());
        }
        source.rewind()?;
    }
    Ok(checks)
}

async fn upload(store: &dyn ObjectStore, root: &Path, id: &str, base: &Key) -> Result<()> {
    let mut tape = archive::verify(root, id)?;
    tape.as_object_mut().unwrap().remove("id");
    let manifest = serde_json::to_vec(&tape)?;
    if format!("{:x}", Sha256::digest(&manifest)) != id {
        return Err("Only original TapeDeck manifests can be saved".into());
    }
    for (file, sha, size) in members(&tape) {
        let mut source = archive::open_member(root, id, file)?;
        let mut checks = checkpoints(&mut source, size, sha)?.into_iter();
        let mut digest = Sha256::new();
        let mut offset = 0;
        while offset < size {
            let n = PART.min(size - offset);
            let mut buffer = vec![0; n as usize];
            source.read_exact(&mut buffer)?;
            digest.update(&buffer);
            let current = digest.clone().finalize();
            let valid = if offset + n == size {
                format!("{current:x}") == sha
            } else {
                checks.next().as_ref().map(|v| &v[..]) == Some(&current[..])
            };
            if !valid {
                return Err("Recording changed during save".into());
            }
            create(store, &part(base, sha, offset), buffer.into()).await?;
            offset += n;
        }
        if source.metadata()?.len() != size {
            return Err("Recording changed during save".into());
        }
    }
    // This is the commit marker. Unfinished tapes never receive one.
    create(store, &base.child("tape.json"), manifest.into()).await
}

async fn download(store: &dyn ObjectStore, root: &Path, id: &str, base: &Key) -> Result<()> {
    let manifest = read(store, &base.child("tape.json"), archive::LIMIT).await?;
    if format!("{:x}", Sha256::digest(&manifest)) != id {
        return Err("Remote manifest differs from the requested tape ID".into());
    }
    let tape: Value = serde_json::from_slice(&manifest)?;
    archive::validate_manifest(&tape)?;
    let dir = archive::directory(root, true)?;
    match root.join(id).symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("Tape destination exists. Choose another library.".into()),
    }
    let mut stage = archive::Stage::new(&dir)?;
    for (file, sha, size) in members(&tape) {
        let mut out = stage.file(file)?;
        let mut digest = Sha256::new();
        let mut offset = 0;
        while offset < size {
            let n = PART.min(size - offset);
            let bytes = read(store, &part(base, sha, offset), n).await?;
            if bytes.len() as u64 != n {
                return Err("Incomplete recording part".into());
            }
            digest.update(&bytes);
            out.write_all(&bytes)?;
            offset += n;
        }
        if format!("{:x}", digest.finalize()) != sha {
            return Err("Recording differs from the pinned tape manifest".into());
        }
        out.sync_all()?;
        if file.ends_with(".json") {
            stage.check_report(&tape, file)?;
        }
    }
    let mut file = stage.file("tape.json")?;
    file.write_all(&manifest)?;
    file.sync_all()?;
    stage.publish(id)
}

// A fixed, non-media marker works even when the client has no list or
// delete permission. Rechecking can reuse it only if the bytes match.
async fn probe(store: &dyn ObjectStore, prefix: &str) -> Result<()> {
    let key = folder(prefix)?.child("connection-check.txt");
    create(store, &key, Bytes::from_static(b"TapeDeck storage check v1\n"))
        .await
        .map_err(|_| "Check the API origin, private bucket, prefix, credentials and permission to create and read an object. A different check marker cannot be reused.".into())
}

pub fn check_store(prefix: &str) -> Result<()> {
    let store = client()?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(probe(&store, prefix))
}

/// Round trip one explicit revision. Reserve a fresh destination before any
/// transfer, so the caller cannot accidentally restore over an existing tape.
pub fn backup(root: &Path, id: &str, prefix: &str, copy: &Path) -> Result<Value> {
    let store = client()?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(round_trip(&store, root, id, prefix, copy))
}

async fn round_trip(
    store: &dyn ObjectStore,
    root: &Path,
    id: &str,
    prefix: &str,
    copy: &Path,
) -> Result<Value> {
    let base = location(prefix, id)?;
    archive::setup(copy)?;
    eprintln!(
        "1/3 Checking and saving the selected revision. Keep the ID {id} and prefix {prefix}."
    );
    upload(store, root, id, &base).await.map_err(|err|
        format!("{err} Fix the cause, then retry tapedeck save with the same ID and prefix. Restore into the reserved folder {copy:?}."))?;
    eprintln!("2/3 Restoring to {copy:?}.");
    download(store, copy, id, &base).await.map_err(|err|
        format!("{err} The backup completed. Retry tapedeck restore with this ID and prefix in a fresh folder."))?;
    eprintln!("3/3 Checking every restored file against the original ID.");
    archive::verify(copy, id)
}

pub fn save(root: &Path, id: &str, remote: &str) -> Result<()> {
    let base = location(remote, id)?;
    let store = client()?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(upload(&store, root, id, &base))
}

pub fn restore(root: &Path, id: &str, remote: &str) -> Result<()> {
    let base = location(remote, id)?;
    let store = client()?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(download(&store, root, id, &base))
}

#[cfg(test)]
mod tests {
    use super::*;
    use object_store::memory::InMemory;
    use std::fs;

    fn run(future: impl std::future::Future<Output = Result<()>>) -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(future)
    }

    #[test]
    fn round_trip_reserves_new_libraries_and_verifies_a_separate_copy() -> Result<()> {
        run(async {
            let tmp = tempfile::tempdir()?;
            let local = tmp.path().join("local");
            let copy = tmp.path().join("copy");
            let source = tmp.path().join("input.mp4");
            fs::write(&source, b"data")?;
            let tape = archive::ingest(&local, "Test", &source, &[])?;
            let id = tape["id"].as_str().unwrap();
            let store = InMemory::new();
            let base = location("lab", id)?;
            assert!(round_trip(&store, &local, id, "lab", &local).await.is_err());
            assert!(store.head(&base.child("tape.json")).await.is_err());
            assert_eq!(round_trip(&store, &local, id, "lab", &copy).await?, tape);
            assert!(round_trip(&store, &local, id, "lab", &copy).await.is_err());
            assert_eq!(archive::verify(&local, id)?, tape);
            assert_eq!(archive::verify(&copy, id)?, tape);
            Ok(())
        })
    }

    #[test]
    fn restored_tape_requires_explicit_rights_import_and_intact_evidence() -> Result<()> {
        use archive::rights;
        use serde_json::json;
        run(async {
            let tmp = tempfile::tempdir()?;
            let local = tmp.path().join("source");
            let restored = tmp.path().join("restored");
            let pair = tmp.path().join("pair");
            let rules = tmp.path().join("rules.json");
            let export = tmp.path().join("portable");
            let [a, b] = ["a.mp4", "b.mp4"].map(|s| tmp.path().join(s));
            fs::write(&a, b"master")?;
            fs::write(&b, b"first")?;
            let original = archive::ingest(&local, "Test", &a, &[b])?;
            let parent = original["id"].as_str().unwrap();
            archive::open_pair(&local, parent, "VB01", &pair)?;
            let file = pair.join("Tape.json");
            let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
            doc["settings"]["preview"] = json!({"timesUs":[[1],[2]],"pairs":[[0,0]],
                "skipped":[false,false],"partial":[false,false],"truncated":[false,false],"seek":false});
            fs::write(&file, serde_json::to_vec(&doc)?)?;
            let tape = archive::record(&local, parent, "VB01", &pair)?;
            let id = tape["id"].as_str().unwrap();
            let rows = archive::reviews(&local, id, "VB01")?;
            let review = rows[0]["review_id"].as_str().unwrap();
            let mut request = json!({"title_id":"show","episode_id":"pilot",
                "status":"approved","grants":["vod"],"program":101});
            // No original transport evidence in this preview.
            fs::write(&rules, serde_json::to_vec(&request)?)?;
            assert!(rights::record(&local, id, "VB01", review, &rules).is_err());
            request.as_object_mut().unwrap().remove("program");
            fs::write(&rules, serde_json::to_vec(&request)?)?;
            let decision = rights::record(&local, id, "VB01", review, &rules)?;
            let key = decision["rights_id"].as_str().unwrap();
            rights::export(&local, id, "VB01", key, &export)?;
            assert_eq!(
                round_trip(&InMemory::new(), &local, id, "lab", &restored).await?,
                tape
            );
            assert!(rights::check(&restored, id, "VB01", key, "vod").is_err());
            assert!(rights::import(&restored, id, "VB01", &"0".repeat(64), &export).is_err());
            let media = restored.join(id).join("VB01.mp4");
            fs::write(&media, b"other")?;
            assert!(rights::import(&restored, id, "VB01", key, &export).is_err());
            assert!(!restored.join("rights").exists());
            fs::write(&media, b"first")?;
            assert_eq!(
                rights::import(&restored, id, "VB01", key, &export)?,
                decision
            );
            assert_eq!(
                rights::check(&restored, id, "VB01", key, "vod")?["eligible"],
                true
            );
            assert!(rights::check(&restored, id, "VB01", key, "live").is_err());
            assert_eq!(archive::verify(&restored, id)?, tape);
            Ok(())
        })
    }

    #[test]
    fn fixed_marker_reused_without_overwrite() -> Result<()> {
        run(async {
            let store = InMemory::new();
            assert!(probe(&store, "../lab").await.is_err());
            probe(&store, "lab/qa").await?;
            let key = Key::from("lab/qa/v1/connection-check.txt");
            let before = store.head(&key).await?;
            probe(&store, "lab/qa").await?;
            assert_eq!(store.head(&key).await?, before);
            store.put(&key, "different".into()).await?;
            assert!(probe(&store, "lab/qa").await.is_err());
            assert_eq!(read(&store, &key, 100).await?, "different");
            Ok(())
        })
    }

    #[test]
    fn explicit_destination_only() {
        let id = "a".repeat(64);
        assert!(location("my-lab/records", &id).is_ok());
        assert!(location("private", &id.to_uppercase()).is_err());
        assert!(location("private", "../sibling").is_err());
        for prefix in [
            "",
            "a/../b",
            "https://example.invalid",
            "/abs",
            "folder//sub",
            "abc?def",
            "x%2fy",
        ] {
            assert!(location(prefix, &id).is_err());
        }
        assert!(endpoint("https://minio.example.invalid:9000").is_ok());
        assert!(endpoint("http://127.0.0.1:9000").unwrap());
        assert!(endpoint("http://[::1]:9000/").unwrap());
        for s in [
            "http://storage.example.invalid",
            "https://user@private",
            "https://test/path",
            "https://test/?q=1",
            "file:///tmp",
        ] {
            assert!(endpoint(s).is_err());
        }
    }

    #[test]
    fn edited_part_never_claims_its_immutable_key() -> Result<()> {
        use object_store::limit::LimitStore;
        use std::future::Future;
        use std::os::unix::fs::FileExt;
        use std::task::{Context, Waker};

        run(async {
            let local = tempfile::tempdir()?;
            let input = local.path().join("test.ts");
            fs::File::create(&input)?.set_len(2 * PART + 1)?;
            let tape = archive::ingest(local.path(), "Three parts", &input, &[])?;
            let id = tape["id"].as_str().unwrap();
            let sha = tape["master"]["sha256"].as_str().unwrap();
            let base = location("test", id)?;
            let store = LimitStore::new(InMemory::new(), 1);

            // Hold the only request slot. The first PUT waits after verification,
            // so the next part can change without relying on timers or threads.
            let gate = Key::from("gate");
            store.put(&gate, Bytes::from_static(b"hold").into()).await?;
            let permit = store.get(&gate).await?;
            let mut save = Box::pin(upload(&store, local.path(), id, &base));
            let mut cx = Context::from_waker(Waker::noop());
            assert!(save.as_mut().poll(&mut cx).is_pending());
            let file = fs::OpenOptions::new()
                .write(true)
                .open(local.path().join(id).join("master.ts"))?;
            file.write_all_at(&[1], PART)?;
            drop(permit);
            assert!(save.await.is_err());
            assert_eq!(store.head(&part(&base, sha, 0)).await?.size, PART);
            assert!(store.head(&part(&base, sha, PART)).await.is_err());
            assert!(store.head(&base.child("tape.json")).await.is_err());

            file.write_all_at(&[0], PART)?;
            upload(&store, local.path(), id, &base).await?;
            assert_eq!(store.head(&part(&base, sha, PART)).await?.size, PART);
            Ok(())
        })
    }

    #[test]
    fn verified_parts_resume_and_restore_only_named_files() -> Result<()> {
        run(async {
            let store = InMemory::new();
            let local = tempfile::tempdir()?;
            let source = local.path().join("src.mp4");
            let rendition = local.path().join("small.mov");
            fs::write(&source, vec![11u8; PART as usize + 3])?;
            fs::write(&rendition, b"variant")?;
            let tape = archive::ingest(local.path(), "Split master", &source, &[rendition])?;
            let id = tape["id"].as_str().unwrap();
            let base = location("private/tapes", id)?;
            let sha = tape["master"]["sha256"].as_str().unwrap();
            fs::write(local.path().join(id).join("extra.txt"), b"private")?;
            // Simulate an interrupted save that already uploaded the first part.
            let first = part(&base, sha, 0);
            store.put(&first, vec![11u8; PART as usize].into()).await?;
            let before = store.head(&first).await?.version;
            upload(&store, local.path(), id, &base).await?;
            upload(&store, local.path(), id, &base).await?;
            assert_eq!(store.head(&first).await?.version, before);
            assert_eq!(store.head(&part(&base, sha, PART)).await?.size, 3);
            assert!(store.head(&base.child("extra.txt")).await.is_err());
            store
                .put(&base.child("unknown.txt"), "ignore".into())
                .await?;
            let target = tempfile::tempdir()?;
            download(&store, target.path(), id, &base).await?;
            assert_eq!(archive::verify(target.path(), id)?, tape);
            assert_eq!(fs::read_dir(target.path().join(id))?.count(), 3);
            assert!(download(&store, target.path(), id, &base).await.is_err());
            assert_eq!(archive::verify(target.path(), id)?, tape);
            Ok(())
        })
    }

    #[test]
    fn restore_rechecks_graphs_and_audio_against_the_archived_variant() -> Result<()> {
        use serde_json::json;
        run(async {
            let store = InMemory::new();
            let tmp = tempfile::tempdir()?;
            let local = tmp.path().join("source");
            let restored = tmp.path().join("restored");
            let pair = tmp.path().join("pair");
            let [a, b, c] = ["a.mp4", "b.mp4", "c.mp4"].map(|s| tmp.path().join(s));
            fs::write(&a, b"master")?;
            fs::write(&b, b"first")?;
            fs::write(&c, b"other")?;
            let original = archive::ingest(&local, "Test", &a, &[b, c])?;
            let parent = original["id"].as_str().unwrap();
            archive::open_pair(&local, parent, "VB01", &pair)?;
            let mut doc: Value = serde_json::from_slice(&fs::read(pair.join("Tape.json"))?)?;
            doc["settings"]["preview"] = json!({"timesUs":[[1,11,21,31],[2,12,22,32]],"pairs":[[0,0],[3,3]],
                "skipped":[false,false],"partial":[false,false],"truncated":[false,false],"seek":false});
            doc["settings"]["likely"] = json!({"reason":"similar-neighbors","starts":[1]});
            let deck = json!({"sampleRate":48000,"frames":48000,"binFrames":48000,
                "channels":[[[-0.8,0.65,0.3]]]});
            doc["settings"]["audio"] = json!({"decks":[deck,deck],"driftUs":[0,null,23]});
            let samples = vec![json!([null, null, 12000, 210, 450, 0, 0]); 4];
            doc["settings"]["picture"] =
                json!({"side":1,"metric":"contrast","decks":[samples,samples]});
            doc["settings"]["vmaf"] = json!({
                "schema":"videobench.vmaf.v1","scope":"full-files",
                "engine":"videobench-web-vmaf/2","version":"3.2.1","player":"0.5.10",
                "source_sha256":[original["master"]["sha256"], original["variants"][0]["sha256"]],
                "models":{"neg":"vmaf_v0.6.1neg","v1":"vmaf_v1.0.16_3d0h","legacy":"vmaf_v0.6.1"},
                "mean_milli":{"neg":91734,"v1":94600,"legacy":95010},"counts":[48,47],
                "scored":1,"target":[640,360],"signal":"bt709","assumed709":[false,false],
                "kernel":"bicubic","format":"yuv420p"
            });
            doc["settings"]["vmaf_graph"] = json!({
                "schema":"videobench.vmaf-graph.v1",
                "columns":["neg","v1","legacy","psnr_y","psnr_cb","psnr_cr","float_ssim",
                    "cambi_full_reference","cambi_source","cambi"],
                "rows":[[3,4,5,91.734,94.6,95.01,42,43,44,1,0,0,0]]
            });
            doc["settings"]["selection"] = json!({"gapStep":2,"quality":{"row":0,"metric":"neg"}});
            fs::write(pair.join("Tape.json"), serde_json::to_vec(&doc)?)?;
            let mut saved = archive::record(&local, parent, "VB01", &pair)?;
            let id = saved["id"].as_str().unwrap();
            let base = location("tests", id)?;
            upload(&store, &local, id, &base).await?;
            download(&store, &restored, id, &base).await?;
            assert_eq!(archive::verify(&restored, id)?, saved);
            let reopened = tmp.path().join("reopened");
            archive::open_pair(&restored, id, "VB01", &reopened)?;
            let result: Value = serde_json::from_slice(&fs::read(reopened.join("Tape.json"))?)?;
            assert_eq!(result["settings"], doc["settings"]);

            saved.as_object_mut().unwrap().remove("id");
            // Re-pin after changing the encode or a single field in the report.
            // Every object digest matches, but the report must still fail.
            for (variant, pointer, value) in [
                ("VB02", "/selection/quality/row", 0),
                ("VB01", "/selection/quality/row", 3),
                ("VB01", "/audio/driftUs/2", 2_000_001),
                ("VB01", "/picture/decks/1/0/6", 1),
                ("VB01", "/selection/gapStep", 3),
                ("VB01", "/likely/starts/0", 2),
            ] {
                let mut altered = doc["settings"].clone();
                *altered.pointer_mut(pointer).unwrap() = json!(value);
                let report = Bytes::from(serde_json::to_vec(&altered)?);
                let row = &mut saved["experiment"]["history"][0];
                row["variant"] = json!(variant);
                row["bytes"] = json!(report.len());
                row["sha256"] = json!(format!("{:x}", Sha256::digest(&report)));
                let raw = serde_json::to_vec(&saved)?;
                let forged = format!("{:x}", Sha256::digest(&raw));
                let other = location("tests", &forged)?;
                for (name, sha, _) in members(&saved) {
                    if name == "review01.json" {
                        create(&store, &part(&other, sha, 0), report.clone()).await?;
                    } else {
                        store
                            .copy(&part(&base, sha, 0), &part(&other, sha, 0))
                            .await?;
                    }
                }
                store.put(&other.child("tape.json"), raw.into()).await?;
                let err = download(&store, &restored, &forged, &other)
                    .await
                    .unwrap_err();
                assert_eq!(err.to_string(), "Invalid measured comparison");
            }
            assert_eq!(fs::read_dir(restored)?.count(), 1);
            Ok(())
        })
    }

    #[test]
    fn conflict_truncation_and_forged_paths_never_publish() -> Result<()> {
        run(async {
            let store = InMemory::new();
            let local = tempfile::tempdir()?;
            let source = local.path().join("src.ts");
            fs::write(&source, b"real")?;
            let mut tape = archive::ingest(local.path(), "No overwrite", &source, &[])?;
            let id = tape["id"].as_str().unwrap().to_owned();
            let base = location("private", &id)?;
            let key = part(&base, tape["master"]["sha256"].as_str().unwrap(), 0);
            let marker = base.child("tape.json");
            store.put(&key, "fake".into()).await?;
            assert!(upload(&store, local.path(), &id, &base).await.is_err());
            assert_eq!(read(&store, &key, 4).await?.as_ref(), b"fake");
            assert!(store.head(&marker).await.is_err());
            store.delete(&key).await?;
            upload(&store, local.path(), &id, &base).await?;
            let target = tempfile::tempdir()?;
            for bad in ["fake", "x", "too long"] {
                store.put(&key, bad.into()).await?;
                assert!(download(&store, target.path(), &id, &base).await.is_err());
                assert_eq!(fs::read_dir(target.path())?.count(), 0);
            }
            tape.as_object_mut().unwrap().remove("id");
            tape["master"]["file"] = Value::String("../escape.ts".into());
            let raw = serde_json::to_vec(&tape)?;
            let forged = format!("{:x}", Sha256::digest(&raw));
            let other = location("private", &forged)?;
            store.put(&other.child("tape.json"), raw.into()).await?;
            assert!(download(&store, target.path(), &forged, &other)
                .await
                .is_err());
            assert!(download(&store, target.path(), &id, &other).await.is_err());
            assert_eq!(fs::read_dir(target.path())?.count(), 0);
            Ok(())
        })
    }
}
