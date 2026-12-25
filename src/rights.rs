// SPDX-License-Identifier: MIT
//! Private, explicit eligibility decisions for one measured rendition. A record
//! pin identifies the operator's choice. No lookup by title or latest revision.
use super::*;
use serde::{Deserialize, Serialize};

const OUTLETS: [&str; 4] = ["broadcast", "live", "catch-up", "vod"];
const FILE: &str = "rights.json";
const LINK: &str = "source-link.json";

#[path = "source_link.rs"]
mod source_link;
pub use source_link::{source_check, source_link};

// Decode the operator's file directly into a struct. Reject duplicate fields
// (especially status or grants) instead of taking the last JSON value.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    title_id: String,
    episode_id: String,
    status: String,
    grants: Vec<String>,
    program: Option<u16>,
    audio_pids: Option<Vec<u16>>,
    captions_sha256: Option<String>,
    art_sha256: Option<String>,
}

fn identifier(s: &str) -> bool {
    s.len() <= 64
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

impl Rules {
    fn validate(&self) -> Result<()> {
        if !identifier(&self.title_id) || !identifier(&self.episode_id) {
            return Err("Use short stable title and episode IDs".into());
        }
        if !matches!(self.status.as_str(), "draft" | "approved") {
            return Err("Choose draft or approved".into());
        }
        for (i, grant) in self.grants.iter().enumerate() {
            if !OUTLETS.contains(&grant.as_str()) || self.grants[..i].contains(grant) {
                return Err("Choose each of broadcast, live, catch-up or vod at most once".into());
            }
        }
        for pin in [&self.captions_sha256, &self.art_sha256]
            .into_iter()
            .flatten()
        {
            if !valid_id(pin) {
                return Err("Use full lowercase SHA-256 values for captions and art".into());
            }
        }
        Ok(())
    }

    // A packet snapshot describes the original transport behind deck B. The
    // current review format proves at most one audio PID. Never borrow A's
    // selection or infer an additional track from a program number.
    fn bind(&mut self, packets: &Value) -> Result<()> {
        let program = packets["program"].as_u64().map(|p| p as u16);
        let audio = packets["audioPID"].as_u64().map(|pid| vec![pid as u16]);
        if (self.program.is_some() && self.program != program)
            || (self.audio_pids.is_some() && self.audio_pids != audio)
        {
            return Err(
                "Program or audio PIDs not established by the selected deck B review".into(),
            );
        }
        self.program = program;
        self.audio_pids = audio;
        Ok(())
    }
}

struct Decision {
    record: Value,
    bytes: Vec<u8>,
    key: String,
    // Derived only from the verified tape. Keep the existing decision format.
    is_queue: bool,
    master_bytes: u64,
    media_bytes: u64,
}

impl Decision {
    fn verify(
        base: &File,
        id: &str,
        variant: &str,
        review_id: &str,
        mut rules: Rules,
    ) -> Result<Self> {
        rules.validate()?;
        let tape = inspect(base, id, true, None)?.0;
        let [master, media] = review::pair(&tape, variant)?;
        let row = review::select_review(&tape, variant, Some(review_id))?
            .ok_or("Choose a saved quality review")?;
        let dir = at(base, id.as_ref(), DIR)?;
        let settings = review::load_review(&dir, &tape, row)?;
        let packets = &settings["packets"]["b"];
        rules.bind(packets)?;
        let mut eligible = json!({});
        for outlet in OUTLETS {
            eligible[outlet] =
                json!(rules.status == "approved" && rules.grants.iter().any(|g| g == outlet));
        }
        let record = json!({
            "schema": "ensomnia.rights.v1", "title": tape["title"], "tape_id": id,
            "variant": variant, "rendition_id": format!("{id}:{variant}"),
            "master_sha256": master["sha256"], "media_sha256": media["sha256"],
            "review_id": review_id, "review_sha256": row["sha256"],
            "video_pid": packets["pid"], "rules": rules, "eligible": eligible,
        });
        let bytes = serde_json::to_vec(&record)?;
        let key = format!("{:x}", Sha256::digest(&bytes));
        Ok(Self {
            record,
            bytes,
            key,
            is_queue: tape.get("queue").is_some(),
            master_bytes: master["bytes"].as_u64().unwrap(),
            media_bytes: media["bytes"].as_u64().unwrap(),
        })
    }

    // Recreate the canonical record from verified media and the named review.
    // Neither a matching file digest nor a stored eligibility flag suffices.
    fn read(base: &File, key: &str, folder: &File, expected: Option<(&str, &str)>) -> Result<Self> {
        let raw = bounded(folder, FILE.as_ref())?;
        if format!("{:x}", Sha256::digest(&raw)) != key {
            return Err("Rights record differs from its supplied ID".into());
        }
        let doc: Value = serde_json::from_slice(&raw)?;
        let id = doc["tape_id"].as_str().ok_or("Missing tape ID")?;
        let variant = doc["variant"].as_str().ok_or("Missing rendition")?;
        if expected.is_some_and(|pair| pair != (id, variant)) {
            return Err("Rights do not match this revision and rendition".into());
        }
        let review = doc["review_id"].as_str().ok_or("Missing review ID")?;
        let rules = serde_json::from_value(doc["rules"].clone())?;
        let result = Self::verify(base, id, variant, review, rules)?;
        if result.bytes != raw {
            return Err("Rights do not match this revision, rendition and review".into());
        }
        Ok(result)
    }

    fn open(root: &Path, id: &str, variant: &str, key: &str) -> Result<Self> {
        Self::pinned(root, key, Some((id, variant)))
    }

    // A separately trusted rights ID already pins the exact review, tape and
    // variant. Explicit selectors on rights commands must also agree with it.
    fn pinned(root: &Path, key: &str, expected: Option<(&str, &str)>) -> Result<Self> {
        if !valid_id(key) {
            return Err("Choose a full rights ID".into());
        }
        let base = directory(root, false)?;
        let shelf = at(&base, "rights".as_ref(), DIR)?;
        let folder = at(&shelf, key.as_ref(), DIR)?;
        Self::read(&base, key, &folder, expected)
    }

    fn store(&self, base: &File) -> Result<()> {
        if let Err(err) = mkdir(base, "rights".as_ref()) {
            if err.kind() != io::ErrorKind::AlreadyExists {
                return Err(err.into());
            }
        }
        let shelf = at(base, "rights".as_ref(), DIR)?;
        write_record(&shelf, self.key.as_ref(), FILE, &self.bytes)
    }

    fn receipt(&self) -> Value {
        json!({"rights_id":self.key,"record":self.record})
    }
}

fn write_record(parent: &File, name: &OsStr, filename: &str, bytes: &[u8]) -> Result<()> {
    // Never add a nested export to an existing immutable tape or decision.
    for marker in [MANIFEST, FILE, LINK] {
        if !matches!(at(parent, marker.as_ref(), libc::O_RDONLY), Err(e) if e.kind() == io::ErrorKind::NotFound)
        {
            return Err("Choose a folder outside any archived tape or record".into());
        }
    }
    let mut stage = Stage::new(parent)?;
    let mut file = stage.file(filename)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    stage.publish_as(name)
}

fn bounded(dir: &File, name: &OsStr) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    at(dir, name, libc::O_RDONLY)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("Rights input exceeds 64 KiB".into());
    }
    Ok(bytes)
}

/// Record a draft or explicit approval without changing the archived tape.
pub fn record(root: &Path, id: &str, variant: &str, review: &str, rules: &Path) -> Result<Value> {
    let parent = directory(rules.parent().ok_or("Missing rules folder")?, false)?;
    let raw = bounded(&parent, rules.file_name().ok_or("Missing rules file")?)?;
    if !raw.trim_ascii_start().starts_with(b"{") {
        return Err("Expected a JSON object with release rules".into());
    }
    let base = directory(root, false)?;
    let decision = Decision::verify(&base, id, variant, review, serde_json::from_slice(&raw)?)?;
    decision.store(&base)?;
    Ok(decision.receipt())
}

pub fn show(root: &Path, id: &str, variant: &str, key: &str) -> Result<Value> {
    Ok(Decision::open(root, id, variant, key)?.receipt())
}

/// Only an explicit, verified grant for exactly this outlet returns success.
pub fn check(root: &Path, id: &str, variant: &str, key: &str, outlet: &str) -> Result<Value> {
    if !OUTLETS.contains(&outlet) {
        return Err("Choose broadcast, live, catch-up or vod".into());
    }
    let decision = Decision::open(root, id, variant, key)?;
    if decision.record["eligible"][outlet] != true {
        return Err("Ineligible: draft or no grant for this outlet".into());
    }
    Ok(json!({"eligible": true, "outlet":outlet, "rights_id":key, "tape_id":id, "variant":variant}))
}

pub fn export(root: &Path, id: &str, variant: &str, key: &str, output: &Path) -> Result<Value> {
    let decision = Decision::open(root, id, variant, key)?;
    let parent = directory(output.parent().ok_or("Missing output parent")?, false)?;
    write_record(
        &parent,
        output.file_name().ok_or("Choose a new rights folder")?,
        FILE,
        &decision.bytes,
    )?;
    Ok(decision.receipt())
}

/// Restore only after the exact tape has been restored, using an independent pin.
pub fn import(root: &Path, id: &str, variant: &str, key: &str, input: &Path) -> Result<Value> {
    let base = directory(root, false)?;
    let decision = Decision::read(&base, key, &directory(input, false)?, Some((id, variant)))?;
    decision.store(&base)?;
    Ok(decision.receipt())
}
