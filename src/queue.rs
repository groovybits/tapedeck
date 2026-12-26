// SPDX-License-Identifier: MIT
//! Read VideoBench queue exports through the immutable archive's staging area.
//! Only validated recipe fields and track readbacks survive import. A recipe never
//! becomes a command and no filename in a receipt is used for a filesystem lookup.
use super::*;

const MAX_SECONDS: u64 = 2_147_483_647;

pub(super) fn validate(receipt: &Value, count: usize) -> Result<()> {
    let duration = &receipt["seconds"];
    if !(1..=6).contains(&count)
        || receipt.as_object().map(|o| o.len()) != Some(4)
        || !receipt["sha256"].as_str().is_some_and(valid_id)
        || !receipt["sweep_sha256"].as_str().is_some_and(valid_id)
        || !matches!(receipt["start_seconds"].as_u64(), Some(0..=MAX_SECONDS))
        || !(duration == "end" || matches!(duration.as_u64(), Some(1..=MAX_SECONDS)))
    {
        return Err("Invalid queue receipt or master interval".into());
    }
    Ok(())
}

fn pinned(dir: &File, name: &str, pin: &str, limit: u64) -> Result<Value> {
    if !valid_id(pin) {
        return Err(format!("Expected the lowercase SHA-256 for {name}").into());
    }
    let mut data = Vec::new();
    at(dir, name.as_ref(), libc::O_RDONLY)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit || format!("{:x}", Sha256::digest(&data)) != pin {
        return Err(format!("{name} differs from the expected queue export").into());
    }
    Ok(serde_json::from_slice(&data)?)
}

fn member(stage: &mut Stage<'_>, export: &File, index: usize, record: &Value) -> Result<Value> {
    let name = format!("{}.mp4", label(index));
    let input = match index {
        0 => "A.mp4",
        1 => "B.mp4",
        _ => &name,
    };
    let size = record["bytes"].as_u64().ok_or("Missing queue media size")?;
    let pin = record["sha256"]
        .as_str()
        .ok_or("Missing queue media digest")?;
    let source = at(export, input.as_ref(), libc::O_RDONLY)?;
    if !valid_id(pin) || size == 0 || source.metadata()?.len() != size {
        return Err(format!("Invalid digest or incorrect length for {input}").into());
    }
    let (bytes, sha) = transfer(source, Some(stage.file(&name)?))?;
    if bytes != size || pin != sha {
        return Err(format!("{input} differs from the verified queue receipt").into());
    }
    Ok(json!({"file":name,"bytes":bytes,"sha256":sha}))
}

/// Import an export from tools/queue-tape.py using its separately retained digest.
pub fn import_queue(root: &Path, title: &str, export: &Path, pin: &str) -> Result<Value> {
    if !valid_title(title) {
        return Err("Give the tape a title".into());
    }
    let dir = directory(export, false)?;
    let queue = pinned(&dir, "Queue.json", pin, 1024 * 1024)?;
    if queue["schema"] != "videobench.queue-tape.v1" {
        return Err("Expected videobench.queue-tape.v1".into());
    }
    let items = queue["variants"]
        .as_array()
        .ok_or("Missing queue variants")?;
    // A queue describes encodes. Only measured pairs carry review data.
    if [&queue, &queue["source"]]
        .into_iter()
        .chain(items)
        .any(|entry| {
            [
                "vmaf",
                "vmaf_graph",
                "selection",
                "likely",
                "readings",
                "picture",
                "packets",
                "audio",
                "ratings",
            ]
            .iter()
            .any(|key| entry.get(*key).is_some() || entry["settings"].get(*key).is_some())
        })
    {
        return Err("Queue metadata cannot include VMAF evidence or review data".into());
    }
    let sweep_pin = queue["sweep_sha256"]
        .as_str()
        .ok_or("Missing sweep digest")?;
    let sweep = pinned(&dir, "sweep.json", sweep_pin, 8192)?;
    let receipt = json!({
        "sha256":pin, "sweep_sha256":sweep_pin,
        "start_seconds":sweep.get("start_seconds").unwrap_or(&json!(0)),
        "seconds":sweep["seconds"]
    });
    validate(&receipt, items.len())?;
    if sweep["schema"] != "videobench.sweep.v1"
        || !sweep["variants"]
            .as_array()
            .is_some_and(|v| v.len() == items.len() && v.iter().all(Value::is_object))
        || items
            .iter()
            .enumerate()
            .any(|(i, item)| item["id"] != label(i + 1))
    {
        return Err("Expected an ordered queue matching its VideoBench sweep".into());
    }

    let experiment = review::experiment(sweep, items);
    let root = directory(root, true)?;
    let mut stage = Stage::new(&root)?;
    let master = member(&mut stage, &dir, 0, &queue["source"])?;
    let variants = items
        .iter()
        .enumerate()
        .map(|(i, item)| member(&mut stage, &dir, i + 1, item))
        .collect::<Result<Vec<_>>>()?;
    finish(
        stage,
        json!({"schema":SCHEMA,"title":title,"master":master,"variants":variants,"queue":receipt,"experiment":experiment}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn metadata(path: &Path, data: &Value) -> Result<String> {
        let mut bytes = serde_json::to_vec(data)?;
        bytes.push(b'\n');
        fs::write(path, &bytes)?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }

    fn fixture(dir: &Path) -> Result<Value> {
        fs::create_dir(dir)?;
        let sweep = json!({"schema":"videobench.sweep.v1","start_seconds":7,"seconds":3,
            "variants":[{"preset":"fast","crf":18},{"preset":"fast","crf":24}]});
        let hash = metadata(&dir.join("sweep.json"), &sweep)?;
        let media = |name: &str, data: &[u8]| -> Result<Value> {
            fs::write(dir.join(name), data)?;
            Ok(json!({"sha256":format!("{:x}",Sha256::digest(data)),"bytes":data.len()}))
        };
        let master = media("A.mp4", b"full recording")?;
        let mut first = media("B.mp4", b"first")?;
        first["id"] = json!("VB01");
        let mut second = media("VB02.mp4", b"second")?;
        second["id"] = json!("VB02");
        Ok(
            json!({"schema":"videobench.queue-tape.v1","sweep_sha256":hash,
            "source":master,"variants":[first,second]}),
        )
    }

    #[test]
    fn imports_all_media_and_preserves_pins_recipe_and_cues() -> Result<()> {
        let tmp = tempdir()?;
        let root = tmp.path().join("library");
        let export = tmp.path().join("export");
        let mut queue = fixture(&export)?;
        // Even a pinned, extraneous path must never override the fixed filenames.
        queue["variants"][0]["file"] = json!("../do-not-use.mp4");
        let pin = metadata(&export.join("Queue.json"), &queue)?;
        let tape = import_queue(&root, "Example", &export, &pin)?;
        let id = tape["id"].as_str().unwrap();
        assert_eq!(verify(&root, id)?, tape);
        assert_eq!(
            tape["queue"],
            json!({"sha256":pin,"sweep_sha256":queue["sweep_sha256"],
            "start_seconds":7,"seconds":3})
        );
        assert_eq!(fs::read(root.join(id).join("VB01.mp4"))?, b"first");
        assert_eq!(fs::read(root.join(id).join("VB02.mp4"))?, b"second");
        assert!(!tape.to_string().contains("do-not-use"));
        assert!(import_queue(&root, "Example", &export, &pin).is_err());
        assert_eq!(fs::read_dir(&root)?.count(), 1);
        let mut manifest = tape.clone();
        manifest.as_object_mut().unwrap().remove("id");
        validate_manifest(&manifest)?;
        for (key, value) in [
            ("seconds", json!(0)),
            ("start_seconds", json!(-1)),
            ("sha256", json!("bad")),
            ("sweep_sha256", json!(null)),
            ("path", json!("extra")),
        ] {
            let mut invalid = manifest.clone();
            invalid["queue"][key] = value;
            assert!(validate_manifest(&invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn reopen_mixed_worker_queue_and_export_only_the_selected_recipe() -> Result<()> {
        let tmp = tempdir()?;
        let root = tmp.path().join("library");
        let export = tmp.path().join("export");
        let mut queue = fixture(&export)?;
        let sweep = json!({"schema":"videobench.sweep.v1","start_seconds":7,"seconds":3,
            "variants":[{"codec":"libsvtav1","preset":"fast","crf":26},
                {"codec":"hevc_videotoolbox","preset":"default","bitrate_kbps":4000,"pixel_format":"yuv420p10le"}]});
        queue["sweep_sha256"] = json!(metadata(&export.join("sweep.json"), &sweep)?);
        queue["variants"][0]["codec"] = json!("av1");
        queue["variants"][1]["codec"] = json!("h264");
        let receipt = export.join("Queue.json");
        let pin = metadata(&receipt, &queue)?;
        assert!(import_queue(&root, "Wrong codec", &export, &pin).is_err());
        assert_eq!(fs::read_dir(&root)?.count(), 0);
        queue["variants"][1]["codec"] = json!("hevc");
        let pin = metadata(&receipt, &queue)?;
        let tape = import_queue(&root, "Worker settings", &export, &pin)?;
        let id = tape["id"].as_str().unwrap();
        assert_eq!(verify(&root, id)?, tape);
        let pair = open_pair(&root, id, "VB01", &tmp.path().join("pair"))?;
        assert_eq!(pair["recipe"], sweep);
        assert_eq!(pair["tracks"][0]["codec"], "av1");
        let selected = tmp.path().join("selected");
        let replay = export_recipe(&root, id, &selected, Some("VB02"))?;
        assert_eq!(replay["outputs"][0]["source_variant"], "VB02");
        let result: Value = serde_json::from_slice(&fs::read(selected.join("sweep.json"))?)?;
        assert_eq!(result["variants"], json!([sweep["variants"][1]]));
        assert_eq!(result["start_seconds"], 7);
        Ok(())
    }

    #[test]
    fn export_preserves_recipe_mapping_and_checks_master() -> Result<()> {
        let tmp = tempdir()?;
        let root = tmp.path().join("library");
        let export = tmp.path().join("export");
        let queue = fixture(&export)?;
        let pin = metadata(&export.join("Queue.json"), &queue)?;
        let tape = import_queue(&root, "Example", &export, &pin)?;
        let id = tape["id"].as_str().unwrap();
        let selected = tmp.path().join("selected");
        let sweep = |out: &Path| -> Result<Value> {
            Ok(serde_json::from_slice(&fs::read(out.join("sweep.json"))?)?)
        };
        assert!(export_recipe(&root, id, &selected, Some("VB03")).is_err());
        assert!(!selected.exists());
        let detail = export_recipe(&root, id, &selected, Some("VB02"))?;
        assert_eq!(
            sweep(&selected)?["variants"],
            json!([{"preset":"fast","crf":24}])
        );
        assert_eq!(sweep(&selected)?["start_seconds"], 7);
        assert_eq!(detail["outputs"][0]["source_variant"], "VB02");
        assert_eq!(detail["outputs"][0]["output"], "VB01");
        assert_eq!(
            detail["outputs"][0]["source_sha256"],
            tape["variants"][1]["sha256"]
        );
        assert_eq!(detail["master_sha256"], tape["master"]["sha256"]);
        assert_eq!(
            detail["sweep_sha256"],
            format!(
                "{:x}",
                Sha256::digest(fs::read(selected.join("sweep.json"))?)
            )
        );
        assert_eq!(
            detail,
            serde_json::from_slice::<Value>(&fs::read(selected.join("Source.json"))?)?
        );
        assert!(export_recipe(&root, id, &selected, None).is_err());
        assert_eq!(sweep(&selected)?["variants"].as_array().unwrap().len(), 1);
        let full = tmp.path().join("full");
        export_recipe(&root, id, &full, None)?;
        assert_eq!(sweep(&full)?, tape["experiment"]["recipe"]);
        assert_eq!(
            fs::read(full.join("master.mp4"))?,
            fs::read(export.join("A.mp4"))?
        );
        let bad = tmp.path().join("bad");
        let plain = ingest(&root, "Unmeasured", &export.join("A.mp4"), &[])?;
        assert!(export_recipe(&root, plain["id"].as_str().unwrap(), &bad, None).is_err());
        let path = root.join(id).join("master.mp4");
        let mut bytes = fs::read(&path)?;
        bytes[0] ^= 1;
        fs::write(path, bytes)?;
        assert!(export_recipe(&root, id, &bad, None).is_err());
        assert!(!bad.exists());
        Ok(())
    }

    #[test]
    fn bad_pin_order_or_damaged_variant_never_publishes() -> Result<()> {
        let tmp = tempdir()?;
        let root = tmp.path().join("library");
        fs::create_dir(&root)?;
        let export = tmp.path().join("export");
        let mut queue = fixture(&export)?;
        let pin = metadata(&export.join("Queue.json"), &queue)?;
        let rejected = |pin: &str| -> Result<()> {
            assert!(import_queue(&root, "Bad export", &export, pin).is_err());
            assert_eq!(fs::read_dir(&root)?.count(), 0);
            Ok(())
        };
        rejected(&"0".repeat(64))?;
        let mut misplaced = queue.clone();
        misplaced["settings"] = json!({"vmaf":null});
        rejected(&metadata(&export.join("Queue.json"), &misplaced)?)?;
        let mut misplaced = queue.clone();
        misplaced["variants"][0]["vmaf"] = json!({});
        rejected(&metadata(&export.join("Queue.json"), &misplaced)?)?;
        let mut misplaced = queue.clone();
        misplaced["variants"][0]["settings"] = json!({"vmaf_graph":{}});
        rejected(&metadata(&export.join("Queue.json"), &misplaced)?)?;
        let mut misplaced = queue.clone();
        misplaced["source"]["vmaf_graph"] = Value::Null;
        rejected(&metadata(&export.join("Queue.json"), &misplaced)?)?;
        for (key, value) in [
            ("selection", json!({"previewPair":0})),
            ("likely", json!({"reason":"similar-neighbors","starts":[1]})),
            ("readings", json!([[2, 1.5]])),
            ("picture", json!({"side":0,"metric":"bits","decks":[[],[]]})),
            ("packets", json!({"a":{"program":1}})),
            ("audio", json!({"decks":[null,null],"driftUs":[]})),
            ("ratings", json!([{"type":"audio","score":3,"pair":null}])),
        ] {
            for pointer in ["", "/source", "/variants/0", "/variants/1"] {
                let mut misplaced = queue.clone();
                misplaced.pointer_mut(pointer).unwrap()[key] = Value::Null;
                rejected(&metadata(&export.join("Queue.json"), &misplaced)?)?;
                let mut misplaced = queue.clone();
                misplaced.pointer_mut(pointer).unwrap()["settings"][key] = value.clone();
                rejected(&metadata(&export.join("Queue.json"), &misplaced)?)?;
            }
        }
        assert_eq!(metadata(&export.join("Queue.json"), &queue)?, pin);
        fs::write(export.join("VB02.mp4"), b"damage")?; // same byte count
        rejected(&pin)?;
        fs::write(export.join("VB02.mp4"), b"cut")?;
        rejected(&pin)?;
        fs::write(export.join("VB02.mp4"), b"second")?;
        queue["variants"][1]["id"] = json!("VB01");
        rejected(&metadata(&export.join("Queue.json"), &queue)?)?;
        queue["variants"][1]["id"] = json!("VB02");
        let updated = metadata(&export.join("Queue.json"), &queue)?;
        let hash = metadata(
            &export.join("sweep.json"),
            &json!({
                "schema":"videobench.sweep.v1","seconds":"end",
                "variants":[{"preset":"fast","crf":18},{"preset":"fast","crf":24}]
            }),
        )?;
        rejected(&updated)?;
        queue["sweep_sha256"] = json!(hash);
        let pin = metadata(&export.join("Queue.json"), &queue)?;
        let full = import_queue(&root, "Whole", &export, &pin)?;
        assert_eq!(full["queue"]["start_seconds"], 0);
        assert_eq!(full["queue"]["seconds"], "end");
        Ok(())
    }
}
