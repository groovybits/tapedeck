// SPDX-License-Identifier: MIT
//! The reviewed transport copy on B must be the queue's master on A.
//! A link proves identity only. Outlet checks always use the separate decisions.
use super::*;

fn endpoint(decision: &Decision) -> Value {
    let record = &decision.record;
    json!({
        "rights_id": decision.key, "tape_id": record["tape_id"], "variant": record["variant"],
        "review_id": record["review_id"], "review_sha256": record["review_sha256"],
        "media_sha256": record["media_sha256"],
    })
}

fn verified_link(queue: &Path, queue_key: &str, source: &Path, source_key: &str) -> Result<Value> {
    let q = Decision::pinned(queue, queue_key, None)?;
    let s = Decision::pinned(source, source_key, None)?;
    let rules = &s.record["rules"];
    if !q.is_queue || s.is_queue || rules["program"].is_null() || s.record["video_pid"].is_null() {
        return Err(
            "Choose a queue rendition and a source with a reviewed deck B transport program".into(),
        );
    }
    if ["title_id", "episode_id"]
        .iter()
        .any(|&k| rules[k] != q.record["rules"][k])
    {
        return Err("The title and episode IDs must match".into());
    }
    if s.media_bytes != q.master_bytes || s.record["media_sha256"] != q.record["master_sha256"] {
        return Err("The queue master differs from the reviewed source on deck B".into());
    }

    let mut source = endpoint(&s);
    source["program"] = rules["program"].clone();
    source["video_pid"] = s.record["video_pid"].clone();
    source["audio_pids"] = rules["audio_pids"].clone();
    let mut rendition = endpoint(&q);
    rendition["master_sha256"] = q.record["master_sha256"].clone();
    Ok(json!({
        "schema":"ensomnia.source-link.v1", "title_id":rules["title_id"],
        "episode_id":rules["episode_id"], "bytes":s.media_bytes,
        "source":source, "rendition":rendition,
    }))
}

/// Write a private portable link. No media, archive or decision is modified.
pub fn source_link(
    queue: &Path,
    queue_key: &str,
    source: &Path,
    source_key: &str,
    output: &Path,
) -> Result<Value> {
    let record = verified_link(queue, queue_key, source, source_key)?;
    let bytes = serde_json::to_vec(&record)?;
    let key = format!("{:x}", Sha256::digest(&bytes));
    let parent = directory(output.parent().ok_or("Missing output parent")?, false)?;
    write_record(
        &parent,
        output.file_name().ok_or("Choose a new link folder")?,
        LINK,
        &bytes,
    )?;
    Ok(json!({"link_id":key,"record":record}))
}

/// Rebuild from independently restored libraries and reject any changed field.
pub fn source_check(queue: &Path, source: &Path, key: &str, input: &Path) -> Result<Value> {
    let raw = bounded(&directory(input, false)?, LINK.as_ref())?;
    if format!("{:x}", Sha256::digest(&raw)) != key {
        return Err("Source link differs from its supplied ID".into());
    }
    let doc: Value = serde_json::from_slice(&raw)?;
    let queue_key = doc["rendition"]["rights_id"]
        .as_str()
        .ok_or("Missing rendition rights ID")?;
    let source_key = doc["source"]["rights_id"]
        .as_str()
        .ok_or("Missing source rights ID")?;
    let record = verified_link(queue, queue_key, source, source_key)?;
    if serde_json::to_vec(&record)? != raw {
        return Err("Source link differs from the verified reviews".into());
    }
    Ok(json!({"link_id":key,"record":record}))
}
