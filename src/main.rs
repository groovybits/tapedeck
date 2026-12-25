use serde_json::{json, Value};
use std::{
    env,
    path::{Path, PathBuf},
};
use tapedeck::{archive, archive::rights, catalog, remote, server};
const USAGE: &str = "tapedeck setup NEW_LIBRARY
tapedeck check-store PREFIX   (write and read a fixed test marker, no media)
tapedeck backup LIBRARY ID PREFIX NEW_LIBRARY   (upload, restore and verify a new copy)
tapedeck add LIBRARY TITLE MASTER [VARIANT ...]
tapedeck import-queue LIBRARY TITLE EXPORT SHA256
tapedeck recipe LIBRARY ID OUTPUT [--variant VARIANT]
tapedeck reviews LIBRARY ID VARIANT
tapedeck open LIBRARY ID VARIANT OUTPUT [--review REVIEW_ID]
tapedeck record LIBRARY ID VARIANT PAIR
tapedeck rights-record LIBRARY ID VARIANT REVIEW_ID RULES.json
tapedeck rights-show LIBRARY ID VARIANT RIGHTS_ID
tapedeck rights-check LIBRARY ID VARIANT RIGHTS_ID OUTLET
tapedeck rights-export LIBRARY ID VARIANT RIGHTS_ID NEW_FOLDER
tapedeck rights-import LIBRARY ID VARIANT RIGHTS_ID FOLDER
tapedeck source-link QUEUE_LIBRARY QUEUE_RIGHTS_ID SOURCE_LIBRARY SOURCE_RIGHTS_ID NEW_FOLDER
tapedeck source-check QUEUE_LIBRARY SOURCE_LIBRARY LINK_ID FOLDER
tapedeck list LIBRARY [QUERY]
tapedeck verify LIBRARY ID
tapedeck save LIBRARY ID PREFIX
tapedeck restore LIBRARY ID PREFIX
tapedeck serve LIBRARY [PORT]";
fn backup(
    root: &Path,
    id: &str,
    prefix: &str,
    copy: &Path,
) -> Result<Value, Box<dyn std::error::Error>> {
    let tape = remote::backup(root, id, prefix, copy)?;
    let reviews = tape["experiment"]["history"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let next = if reviews.is_empty() {
        "No measured reviews were saved in this revision. Use tapedeck record on a measured pair and back up its new ID."
    } else {
        "Use tapedeck open with this ID and the reviewed variant to inspect the restored measurements."
    };
    Ok(
        json!({"verified":true, "id":id, "prefix":prefix, "library":root.to_string_lossy(), "restored":copy.to_string_lossy(),
        "variants":tape["variants"].as_array().map(Vec::len), "reviews":reviews.len(),
        "last_variant":reviews.last().map(|v| &v["variant"]), "next":next}),
    )
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--version" {
        println!("tapedeck {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.is_empty() || args[0] == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let [command, root, rest @ ..] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let root = Path::new(root);
    let utf8 = |s: &std::ffi::OsStr| s.to_str().map(str::to_owned).ok_or("Expected UTF-8 text");
    let out = match (command.to_str(), rest) {
        (Some("setup"), []) => {
            archive::setup(root)?;
            json!({"library":root.to_string_lossy(),"next":"Use tapedeck add for recordings or import-queue for a completed experiment. Keep the tape ID."})
        }
        (Some("check-store"), []) => {
            let prefix = utf8(root.as_os_str())?;
            remote::check_store(&prefix)?;
            json!({"prefix":prefix,"marker_verified":true,"next":"Use tapedeck backup with the latest tape ID and a new restore folder. No media was sent during this check."})
        }
        (Some("backup"), [id, prefix, copy]) => {
            backup(root, &utf8(id)?, &utf8(prefix)?, Path::new(copy))?
        }
        (Some("add"), [title, master, variants @ ..]) => archive::ingest(
            root,
            &utf8(title)?,
            Path::new(master),
            &variants.iter().map(PathBuf::from).collect::<Vec<_>>(),
        )?,
        (Some("import-queue"), [title, export, pin]) => {
            archive::import_queue(root, &utf8(title)?, Path::new(export), &utf8(pin)?)?
        }
        (Some("recipe"), [id, output]) => {
            archive::export_recipe(root, &utf8(id)?, Path::new(output), None)?
        }
        (Some("recipe"), [id, output, flag, variant]) if flag == "--variant" => {
            archive::export_recipe(root, &utf8(id)?, Path::new(output), Some(&utf8(variant)?))?
        }
        (Some("reviews"), [id, variant]) => archive::reviews(root, &utf8(id)?, &utf8(variant)?)?,
        (Some("open"), [id, variant, output, flag, review]) if flag == "--review" => {
            archive::open_review(
                root,
                &utf8(id)?,
                &utf8(variant)?,
                Path::new(output),
                Some(&utf8(review)?),
            )?
        }
        (Some("open"), [id, variant, output]) => {
            archive::open_pair(root, &utf8(id)?, &utf8(variant)?, Path::new(output))?
        }
        (Some("record"), [id, variant, pair]) => {
            archive::record(root, &utf8(id)?, &utf8(variant)?, Path::new(pair))?
        }
        (Some("rights-record"), [id, variant, review, rules]) => rights::record(
            root,
            &utf8(id)?,
            &utf8(variant)?,
            &utf8(review)?,
            Path::new(rules),
        )?,
        (Some("rights-show"), [id, variant, key]) => {
            rights::show(root, &utf8(id)?, &utf8(variant)?, &utf8(key)?)?
        }
        (Some("rights-check"), [id, variant, key, outlet]) => rights::check(
            root,
            &utf8(id)?,
            &utf8(variant)?,
            &utf8(key)?,
            &utf8(outlet)?,
        )?,
        (Some("rights-export"), [id, variant, key, output]) => rights::export(
            root,
            &utf8(id)?,
            &utf8(variant)?,
            &utf8(key)?,
            Path::new(output),
        )?,
        (Some("rights-import"), [id, variant, key, input]) => rights::import(
            root,
            &utf8(id)?,
            &utf8(variant)?,
            &utf8(key)?,
            Path::new(input),
        )?,
        (Some("source-link"), [queued, source, transport, output]) => rights::source_link(
            root,
            &utf8(queued)?,
            Path::new(source),
            &utf8(transport)?,
            Path::new(output),
        )?,
        (Some("source-check"), [source, key, input]) => {
            rights::source_check(root, Path::new(source), &utf8(key)?, Path::new(input))?
        }
        (Some("list"), args) if args.len() <= 1 => {
            let mut rows = archive::catalog(root)?;
            if let Some(value) = args.first() {
                let q = utf8(value)?;
                rows.as_array_mut()
                    .ok_or("Invalid catalog")?
                    .retain(|r| catalog::contains(r["title"].as_str().unwrap_or(""), &q));
            }
            rows
        }
        (Some("verify"), [id]) => archive::verify(root, &utf8(id)?)?,
        (Some("save"), [id, prefix]) => return remote::save(root, &utf8(id)?, &utf8(prefix)?),
        (Some("restore"), [id, prefix]) => {
            return remote::restore(root, &utf8(id)?, &utf8(prefix)?)
        }
        (Some("serve"), args) if args.len() <= 1 => {
            let port = match args.first() {
                Some(s) => utf8(s)?.parse::<u16>()?,
                None => 8787,
            };
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(server::serve(root.to_owned(), port))?;
            return Ok(());
        }
        _ => return Err(USAGE.into()),
    };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
fn main() {
    if let Err(err) = run() {
        eprintln!("tapedeck: {err}");
        std::process::exit(1)
    }
}
