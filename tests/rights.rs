// SPDX-License-Identifier: MIT
//! Fresh processes, generated media bytes and two reviews with distinct audio.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::symlink, path::Path, process::Command};
use tapedeck::archive::{self, rights};
use tempfile::tempdir;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cli(dir: &Path, args: &[&str], success: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_tapedeck"))
        .current_dir(dir)
        .env_clear()
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(if success { 0 } else { 1 }),
        "{args:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    if success {
        serde_json::from_slice(&output.stdout).unwrap()
    } else {
        assert!(output.stdout.is_empty());
        Value::Null
    }
}

fn cut(dir: &Path, name: &str) -> Result<(String, String)> {
    let root = dir.join("library");
    let master = dir.join("master.mp4");
    let variant = dir.join("variant.mp4");
    fs::write(&master, "master")?;
    fs::write(&variant, name)?;
    // The two slots deliberately contain identical bytes.
    let mut tape = archive::ingest(&root, "Pilot", &master, &[variant.clone(), variant])?;
    let pair = dir.join(name);
    archive::open_pair(&root, tape["id"].as_str().unwrap(), "VB01", &pair)?;
    let file = pair.join("Tape.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
    doc["decks"][1]["label"] = json!("input (TS copy 2 · P101).mp4");
    for pid in [257, 258] {
        doc["settings"]["packets"] = json!({"b":{
            "scope":"original","program":101,"pid":256,"audioPID":pid,"pcrPid":256,
            "programs":2,"sourceBytes":192*188,"leadingBytes":0,"packets":192,
            "bins":vec![2;96],"video":vec![1;96],"audio":vec![1;96],
            "errors":vec![0;96],"pcrMs":vec![Value::Null;96]}});
        fs::write(&file, serde_json::to_vec(&doc)?)?;
        tape = archive::record(&root, tape["id"].as_str().unwrap(), "VB01", &pair)?;
    }
    let id = tape["id"].as_str().unwrap();
    let first = archive::reviews(&root, id, "VB01")?[0]["review_id"]
        .as_str()
        .unwrap()
        .to_owned();
    Ok((id.to_owned(), first))
}

fn rules() -> Value {
    json!({"title_id":"show-1","episode_id":"ep-1","status":"approved",
        "grants":["broadcast","catch-up"],"captions_sha256":"a".repeat(64),
        "art_sha256":"b".repeat(64)})
}

#[test]
fn rights_follow_one_cut_and_one_selected_review() -> Result<()> {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let root = dir.join("library");
    let (a, first) = cut(dir, "cut-a")?;
    let (b, other) = cut(dir, "cut-b")?;
    let original = archive::verify(&root, &a)?;
    let rules_path = dir.join("rules.json");
    fs::write(&rules_path, serde_json::to_vec(&rules())?)?;
    let saved = cli(
        dir,
        &["rights-record", "library", &a, "VB01", &first, "rules.json"],
        true,
    );
    let key = saved["rights_id"].as_str().unwrap();
    let record = &saved["record"];
    assert_eq!(record["review_id"], first);
    assert_eq!(record["media_sha256"], original["variants"][0]["sha256"]);
    assert_eq!(
        record["review_sha256"],
        original["experiment"]["history"][0]["sha256"]
    );
    assert_eq!(record["rules"]["program"], 101);
    assert_eq!(record["video_pid"], 256);
    assert_eq!(record["rules"]["audio_pids"], json!([257]));
    assert_eq!(
        record["rules"]["captions_sha256"],
        rules()["captions_sha256"]
    );
    assert_eq!(record["rules"]["art_sha256"], rules()["art_sha256"]);
    assert_eq!(
        cli(dir, &["rights-show", "library", &a, "VB01", key], true),
        saved
    );
    let mut next = rules();
    next["grants"] = json!(["live", "vod"]);
    fs::write(&rules_path, serde_json::to_vec(&next)?)?;
    let second = rights::record(&root, &b, "VB01", &other, &rules_path)?;
    let second_key = second["rights_id"].as_str().unwrap();
    for (outlet, yes) in [
        ("broadcast", true),
        ("live", false),
        ("catch-up", true),
        ("vod", false),
    ] {
        cli(
            dir,
            &["rights-check", "library", &a, "VB01", key, outlet],
            yes,
        );
        cli(
            dir,
            &["rights-check", "library", &b, "VB01", second_key, outlet],
            !yes,
        );
    }
    assert!(rights::check(&root, &a, "VB01", key, "all").is_err());
    assert!(rights::show(&root, &b, "VB01", key).is_err());
    assert!(rights::show(&root, &a, "VB02", key).is_err());
    assert!(rights::record(&root, &a, "VB02", &first, &rules_path).is_err());
    assert!(rights::record(&root, &a, "VB01", &other, &rules_path).is_err());
    assert!(rights::record(&root, &a, "VB01", "latest", &rules_path).is_err());
    // The original review still exists under a new tape ID. Its approval does not.
    let later = archive::record(&root, &a, "VB01", &dir.join("cut-a"))?;
    let id = later["id"].as_str().unwrap();
    assert_eq!(archive::reviews(&root, id, "VB01")?[0]["review_id"], first);
    assert!(rights::check(&root, id, "VB01", key, "broadcast").is_err());
    assert_eq!(archive::verify(&root, &a)?, original);
    Ok(())
}

#[test]
fn rights_require_explicit_status_known_grants_and_matching_tracks() -> Result<()> {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let root = dir.join("library");
    let (a, first) = cut(dir, "cut-a")?;
    let path = dir.join("rules.json");
    let save = |doc: Value| -> Result<Value> {
        fs::write(&path, serde_json::to_vec(&doc)?)?;
        rights::record(&root, &a, "VB01", &first, &path)
    };
    for (field, value) in [
        ("title_id", json!("../x")),
        ("episode_id", json!("")),
        ("status", json!("yes")),
        ("grants", json!(["live", "live"])),
        ("grants", json!(["broadcast", "other"])),
        ("grants", json!(["VOD"])),
        ("grants", json!(true)),
        ("grants", json!(null)),
        ("program", json!(102)),
        ("audio_pids", json!([258])),
        ("audio_pids", json!([257, 258])),
        ("audio_pids", json!([257, 257])),
        ("art_sha256", json!("art.png")),
        ("captions_sha256", json!("x".repeat(64))),
        ("extra", json!("unexpected")),
    ] {
        let mut doc = rules();
        doc[field] = value;
        assert!(save(doc).is_err(), "{field}");
    }
    for field in ["status", "grants", "title_id", "episode_id"] {
        let mut doc = rules();
        doc.as_object_mut().unwrap().remove(field);
        assert!(save(doc).is_err());
    }
    fs::write(&path, br#"{"title_id":"x","episode_id":"1","status":"draft","status":"approved","grants":["live"]}"#)?;
    assert!(rights::record(&root, &a, "VB01", &first, &path).is_err());
    assert!(!root.join("rights").exists());
    for (status, grants) in [
        ("draft", json!(["broadcast", "live", "catch-up", "vod"])),
        ("approved", json!([])),
    ] {
        let mut doc = rules();
        doc["status"] = json!(status);
        doc["grants"] = grants;
        doc["program"] = json!(101);
        doc["audio_pids"] = json!([257]);
        let record = save(doc)?;
        let key = record["rights_id"].as_str().unwrap();
        for outlet in ["broadcast", "live", "catch-up", "vod"] {
            assert_eq!(record["record"]["eligible"][outlet], false);
            assert!(rights::check(&root, &a, "VB01", key, outlet).is_err());
        }
    }
    Ok(())
}

#[test]
fn rights_recheck_separate_pins_and_every_archived_byte() -> Result<()> {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let root = dir.join("library");
    let (id, first) = cut(dir, "cut-a")?;
    let path = dir.join("rules.json");
    fs::write(&path, serde_json::to_vec(&rules())?)?;
    let saved = rights::record(&root, &id, "VB01", &first, &path)?;
    let key = saved["rights_id"].as_str().unwrap();
    let packet = dir.join("portable");
    assert_eq!(
        cli(
            dir,
            &["rights-export", "library", &id, "VB01", key, "portable"],
            true
        ),
        saved
    );
    assert!(rights::export(&root, &id, "VB01", key, &packet).is_err());
    let file = packet.join("rights.json");
    let raw = fs::read(&file)?;
    assert_eq!(format!("{:x}", Sha256::digest(&raw)), key);
    fs::rename(root.join("rights"), dir.join("aside"))?;
    assert!(rights::check(&root, &id, "VB01", key, "broadcast").is_err());
    for (ptr, replacement) in [
        ("/eligible/live", json!(true)),
        ("/media_sha256", json!("a".repeat(64))),
        ("/review_sha256", json!("b".repeat(64))),
        ("/rules/program", json!(102)),
        ("/rules/audio_pids", json!([258])),
        ("/variant", json!("VB02")),
    ] {
        let mut modified = saved["record"].clone();
        *modified.pointer_mut(ptr).unwrap() = replacement;
        let bytes = serde_json::to_vec(&modified)?;
        let new_pin = format!("{:x}", Sha256::digest(&bytes));
        fs::write(&file, &bytes)?;
        for pin in [key, &new_pin] {
            assert!(
                rights::import(&root, &id, "VB01", pin, &packet).is_err(),
                "{ptr}"
            );
        }
    }
    assert!(!root.join("rights").exists());
    fs::write(&file, &raw)?;
    assert_eq!(
        cli(
            dir,
            &["rights-import", "library", &id, "VB01", key, "portable"],
            true
        ),
        saved
    );
    for file in [
        root.join(&id).join("VB01.mp4"),
        root.join(&id).join("review01.json"),
        root.join(&id).join("review02.json"),
        root.join("rights").join(key).join("rights.json"),
    ] {
        let bytes = fs::read(&file)?;
        let mut changed = bytes.clone();
        changed[0] ^= 1;
        fs::write(&file, changed)?;
        assert!(rights::check(&root, &id, "VB01", key, "broadcast").is_err());
        assert!(rights::export(&root, &id, "VB01", key, &dir.join("invalid")).is_err());
        fs::remove_file(&file)?;
        assert!(rights::show(&root, &id, "VB01", key).is_err());
        fs::write(&file, bytes)?;
    }
    assert_eq!(rights::show(&root, &id, "VB01", key)?, saved);
    Ok(())
}

#[test]
fn rights_refuse_links_traversal_and_oversized_inputs() -> Result<()> {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let root = dir.join("library");
    let (id, first) = cut(dir, "cut-a")?;
    let rules_file = dir.join("rules.json");
    fs::write(&rules_file, vec![b' '; 65537])?;
    assert!(rights::record(&root, &id, "VB01", &first, &rules_file).is_err());
    fs::write(&rules_file, serde_json::to_vec(&rules())?)?;
    let link = dir.join("link");
    symlink(&rules_file, &link)?;
    assert!(rights::record(&root, &id, "VB01", &first, &link).is_err());
    symlink(dir, root.join("rights"))?;
    assert!(rights::record(&root, &id, "VB01", &first, &rules_file).is_err());
    fs::remove_file(root.join("rights"))?;
    let saved = rights::record(&root, &id, "VB01", &first, &rules_file)?;
    let key = saved["rights_id"].as_str().unwrap();
    assert!(rights::show(&root, &id, "VB01", "../etc").is_err());
    assert!(rights::export(&root, &id, "VB01", key, &root.join("../outside")).is_err());
    assert!(rights::export(&root, &id, "VB01", key, &root.join(&id).join("nested")).is_err());
    let file = root.join("rights").join(key).join("rights.json");
    fs::hard_link(&file, dir.join("second-link"))?;
    assert!(rights::show(&root, &id, "VB01", key).is_err());
    Ok(())
}

fn queue_review(dir: &Path) -> Result<(String, String)> {
    let root = dir.join("library");
    let save = |name: &str, bytes: &[u8]| -> Result<String> {
        fs::write(dir.join(name), bytes)?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    };
    let sweep =
        json!({"schema":"videobench.sweep.v1","seconds":1,"variants":[{"preset":"fast","crf":18}]});
    let queue = json!({"schema":"videobench.queue-tape.v1",
        "sweep_sha256":save("sweep.json",&serde_json::to_vec(&sweep)?)?,
        "source":{"bytes":5,"sha256":save("A.mp4", b"cut-a")?},
        "variants":[{"id":"VB01","bytes":6,"sha256":save("B.mp4",b"encode")?}]});
    let pin = save("Queue.json", &serde_json::to_vec(&queue)?)?;
    let base = archive::import_queue(&root, "A different display title", dir, &pin)?;
    let parent = base["id"].as_str().unwrap();
    let pair = dir.join("queued");
    archive::open_pair(&root, parent, "VB01", &pair)?;
    let file = pair.join("Tape.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
    doc["settings"]["preview"] = json!({"timesUs":[[1],[2]],"pairs":[[0,0]],
        "skipped":[false,false],"partial":[false,false],"truncated":[false,false],"seek":false});
    fs::write(&file, serde_json::to_vec(&doc)?)?;
    let tape = archive::record(&root, parent, "VB01", &pair)?;
    let id = tape["id"].as_str().unwrap();
    let rows = archive::reviews(&root, id, "VB01")?;
    Ok((
        id.to_owned(),
        rows[0]["review_id"].as_str().unwrap().to_owned(),
    ))
}

fn decision(dir: &Path, tape: &(String, String), request: Value) -> Result<String> {
    let file = dir.join("rules.json");
    fs::write(&file, serde_json::to_vec(&request)?)?;
    let receipt = rights::record(&dir.join("library"), &tape.0, "VB01", &tape.1, &file)?;
    Ok(receipt["rights_id"].as_str().unwrap().to_owned())
}

#[test]
fn source_link_reopens_separate_libraries_without_inheriting_grants() -> Result<()> {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let root = dir.join("library");
    let source = cut(dir, "cut-a")?;
    let queue = queue_review(dir)?;
    let s = decision(dir, &source, rules())?;
    let mut request = rules();
    request["grants"] = json!(["live"]);
    let q = decision(dir, &queue, request)?;
    let saved = cli(
        dir,
        &["source-link", "library", &q, "library", &s, "link"],
        true,
    );
    let key = saved["link_id"].as_str().unwrap();
    let record = &saved["record"];
    assert_eq!(record["source"]["review_id"], source.1);
    assert_eq!(record["rendition"]["review_id"], queue.1);
    assert_eq!(record["source"]["audio_pids"], json!([257]));
    assert_eq!(record["source"]["program"], 101);
    assert_eq!(record["source"]["video_pid"], 256);
    assert_eq!(record["bytes"], 5);
    assert_eq!(
        record["source"]["media_sha256"],
        record["rendition"]["master_sha256"]
    );
    assert!(record["rendition"].get("program").is_none());
    assert!(!record.to_string().contains("grants"));
    let link = dir.join("link");
    assert!(rights::source_link(&root, &q, &root, &s, &link).is_err());
    let a = dir.join("queue-copy");
    let b = dir.join("source-copy");
    for (lib, tape, pin) in [(&a, &queue, &q), (&b, &source, &s)] {
        let export = dir.join(pin);
        rights::export(&root, &tape.0, "VB01", pin, &export)?;
        archive::setup(lib)?;
        fs::rename(root.join(&tape.0), lib.join(&tape.0))?;
        assert!(rights::source_check(&a, &b, key, &link).is_err());
        rights::import(lib, &tape.0, "VB01", pin, &export)?;
    }
    assert_eq!(
        cli(
            dir,
            &["source-check", "queue-copy", "source-copy", key, "link"],
            true
        ),
        saved
    );
    assert!(rights::check(&a, &queue.0, "VB01", &q, "broadcast").is_err());
    assert!(rights::check(&b, &source.0, "VB01", &s, "live").is_err());
    rights::check(&a, &queue.0, "VB01", &q, "live")?;
    rights::check(&b, &source.0, "VB01", &s, "broadcast")?;
    assert!(rights::source_check(&b, &a, key, &link).is_err());
    assert!(rights::source_check(&a, &b, &s, &link).is_err());
    let file = link.join("source-link.json");
    let raw = fs::read(&file)?;
    assert_eq!(format!("{:x}", Sha256::digest(&raw)), key);
    for field in [
        "/source/program",
        "/rendition/review_id",
        "/source/rights_id",
        "/bytes",
    ] {
        let mut bad = record.clone();
        *bad.pointer_mut(field).unwrap() = json!(1234);
        let bytes = serde_json::to_vec(&bad)?;
        let changed = format!("{:x}", Sha256::digest(&bytes));
        fs::write(&file, bytes)?;
        assert!(rights::source_check(&a, &b, key, &link).is_err());
        assert!(rights::source_check(&a, &b, &changed, &link).is_err());
    }
    fs::write(&file, &raw)?;
    fs::write(b.join(&source.0).join("VB01.mp4"), b"cut-b")?;
    assert!(rights::source_check(&a, &b, key, &link).is_err());
    Ok(())
}

#[test]
fn source_link_refuses_other_media_catalog_and_reversed_roles() -> Result<()> {
    let tmp = tempdir()?;
    let dir = tmp.path();
    let root = dir.join("library");
    let source = cut(dir, "cut-a")?;
    let q = queue_review(dir)?;
    let s = decision(dir, &source, rules())?;
    let other = decision(dir, &cut(dir, "cut-b")?, rules())?;
    let queued = decision(dir, &q, rules())?;
    let output = dir.join("never-created");
    for (rendition, program) in [
        (&queued, &other),
        (&s, &queued),
        (&s, &s),
        (&queued, &queued),
    ] {
        assert!(rights::source_link(&root, rendition, &root, program, &output).is_err());
    }
    for field in ["title_id", "episode_id"] {
        let mut request = rules();
        request[field] = json!("other");
        let wrong = decision(dir, &q, request)?;
        assert!(rights::source_link(&root, &wrong, &root, &s, &output).is_err());
    }
    // Even on the right tape with the right bytes, the operator's selected
    // review must establish B's program. Never borrow an earlier snapshot.
    let pair = dir.join("cut-a");
    let mut doc: Value = serde_json::from_slice(&fs::read(pair.join("Tape.json"))?)?;
    let preview: Value = serde_json::from_slice(&fs::read(dir.join("queued/Tape.json"))?)?;
    doc["settings"] = preview["settings"].clone();
    fs::write(pair.join("Tape.json"), serde_json::to_vec(&doc)?)?;
    let revised = archive::record(&root, &source.0, "VB01", &pair)?;
    let id = revised["id"].as_str().unwrap();
    let rows = archive::reviews(&root, id, "VB01")?;
    let review = rows[2]["review_id"].as_str().unwrap();
    let ordinary = decision(dir, &(id.to_owned(), review.to_owned()), rules())?;
    assert!(rights::source_link(&root, &queued, &root, &ordinary, &output).is_err());
    assert!(!output.exists());
    let mut request = rules();
    request["status"] = json!("draft");
    let draft = decision(dir, &q, request)?;
    rights::source_link(&root, &draft, &root, &s, &dir.join("draft"))?;
    assert!(rights::check(&root, &q.0, "VB01", &draft, "broadcast").is_err());
    Ok(())
}
