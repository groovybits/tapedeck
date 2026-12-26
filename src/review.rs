// SPDX-License-Identifier: MIT
//! One track per rendition. The immutable manifest holds the recipe and revision
//! index. Large numeric preview reports are separate hashed members, never paths
//! or commands supplied by an input document.
use super::*;

const REPORT_LIMIT: u64 = 4 * 1024 * 1024;
const JS_INT: u64 = 9_007_199_254_740_991;
const READBACK: &[&str] = &[
    "codec",
    "frames",
    "width",
    "height",
    "attempts",
    "manifest_sha256",
    "elapsed_ms",
];

fn in_range(v: &Value, min: u64, max: u64) -> bool {
    v.as_u64().is_some_and(|n| (min..=max).contains(&n))
}

fn allowed(v: &Value, values: &str) -> bool {
    v.as_str()
        .is_some_and(|text| values.split_whitespace().any(|s| s == text))
}

// Accept declarative VideoBench settings only. Even a fully pinned manifest
// cannot turn the local archive into an arbitrary metadata or command channel.
fn variant_ok(v: &Value, track: &Value) -> bool {
    let Some(v) = v.as_object() else {
        return false;
    };
    const SOFTWARE: &str = "ultrafast superfast veryfast faster fast medium slow slower veryslow";
    const FULL: &str = "yuv420p yuv420p10le yuv422p yuv422p10le yuv444p yuv444p10le";
    const YUV420: &str = "yuv420p yuv420p10le";
    let encoder = match v.get("codec") {
        None => "libx264",
        Some(value) => value.as_str().unwrap_or_default(),
    };
    let (codec, presets, formats, min_side) = match encoder {
        "libx264" => ("h264", SOFTWARE, FULL, 16),
        "libx265" => ("hevc", SOFTWARE, FULL, 16),
        "libsvtav1" => ("av1", "veryfast fast medium slow", YUV420, 64),
        "h264_videotoolbox" | "h264_nvenc" | "h264_qsv" => ("h264", "default", "yuv420p", 64),
        "hevc_videotoolbox" | "hevc_nvenc" | "hevc_qsv" => ("hevc", "default", YUV420, 64),
        _ => return false,
    };
    let software_avc_hevc = matches!(encoder, "libx264" | "libx265");
    // Early queues omitted optional readbacks. If present they must agree with
    // this variant, even when the export contains several identical movies.
    if track.get("codec").is_some_and(|actual| actual != codec)
        || ["width", "height"].iter().any(|key| {
            v.get(*key)
                .zip(track.get(*key))
                .is_some_and(|(a, b)| a != b)
        })
    {
        return false;
    }
    v.contains_key("preset")
        && (v.contains_key("crf") != v.contains_key("bitrate_kbps"))
        && v.contains_key("width") == v.contains_key("height")
        && v.iter().all(|(k, s)| match k.as_str() {
            "preset" => allowed(s, presets),
            "codec" => true, // Exact encoder allowlist above.
            "pixel_format" => allowed(s, formats),
            "fps" => allowed(s, "24000/1001 24 25 30000/1001 30 50 60000/1001 60"),
            "crf" => (software_avc_hevc || encoder == "libsvtav1") && in_range(s, 0, 51),
            "bitrate_kbps" => in_range(s, 1, 1_000_000),
            "max_gop" => in_range(s, 1, 600),
            "max_b_frames" => software_avc_hevc && in_range(s, 0, 16),
            "width" => in_range(s, min_side, 3840),
            "height" => in_range(s, min_side, 2160),
            "audio_kbps" => matches!(s.as_u64(), Some(96 | 128 | 160 | 192 | 256 | 320)),
            _ => false,
        })
}

pub(super) fn experiment(recipe: Value, items: &[Value]) -> Value {
    let tracks = items
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut track = json!({"id":label(i+1),"bytes":row["bytes"],"sha256":row["sha256"]});
            for &k in READBACK {
                if let Some(value) = row.get(k) {
                    track[k] = value.clone();
                }
            }
            track
        })
        .collect::<Vec<_>>();
    json!({"recipe":recipe,"tracks":tracks,"history":[]})
}

pub(super) fn history(tape: &Value) -> &[Value] {
    tape["experiment"]["history"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub(super) fn validate(tape: &Value) -> Result<()> {
    let Some(exp) = tape.get("experiment") else {
        return Ok(());
    };
    let variants = tape["variants"].as_array().unwrap();
    let tracks = exp["tracks"]
        .as_array()
        .ok_or("Missing experiment tracks")?;
    let events = exp["history"]
        .as_array()
        .ok_or("Missing experiment history")?;
    if exp.as_object().map(|v| v.len()) != Some(3)
        || tracks.len() != variants.len()
        || events.len() > 64
    {
        return Err("Unexpected experiment metadata or more than 64 reviews".into());
    }
    let recipe = exp.get("recipe").ok_or("Missing recipe")?;
    if !recipe.is_null() {
        let receipt = tape
            .get("queue")
            .ok_or("Recipe requires a verified queue")?;
        if recipe["schema"] != "videobench.sweep.v1"
            || recipe["seconds"] != receipt["seconds"]
            || recipe.get("start_seconds").unwrap_or(&json!(0)) != &receipt["start_seconds"]
            || recipe.as_object().map(|v| v.len())
                != Some(3 + usize::from(recipe.get("start_seconds").is_some()))
            || !recipe["variants"].as_array().is_some_and(|v| {
                v.len() == tracks.len() && v.iter().zip(tracks).all(|(v, t)| variant_ok(v, t))
            })
        {
            return Err("Invalid VideoBench recipe or inconsistent master cue".into());
        }
    }
    for (i, track) in tracks.iter().enumerate() {
        if track["id"] != label(i + 1)
            || track["bytes"] != variants[i]["bytes"]
            || track["sha256"] != variants[i]["sha256"]
            || !track.as_object().is_some_and(|obj| {
                obj.iter().all(|(key, v)| match key.as_str() {
                    "id" | "bytes" | "sha256" => true,
                    "codec" => allowed(v, "h264 hevc av1"),
                    "manifest_sha256" => v.as_str().is_some_and(valid_id),
                    "elapsed_ms" => v.is_null() || in_range(v, 0, JS_INT),
                    "frames" | "width" | "height" | "attempts" => in_range(v, 1, JS_INT),
                    _ => false,
                })
            })
        {
            return Err("Track differs from the archived encode".into());
        }
    }
    for (index, row) in events.iter().enumerate() {
        if row.as_object().map(|o| o.len()) != Some(6)
            || !tracks.iter().any(|t| t["id"] == row["variant"])
            || row["file"] != format!("review{:02}.json", index + 1)
            || !in_range(&row["bytes"], 1, REPORT_LIMIT)
            || !in_range(&row["pairs"], 0, 16_000)
            || !["parent", "sha256"]
                .iter()
                .all(|k| row[k].as_str().is_some_and(valid_id))
        {
            return Err("Invalid review history".into());
        }
    }
    Ok(())
}

fn two(v: &Value) -> bool {
    v.as_array().is_some_and(|a| a.len() == 2)
}

fn valid_preview(p: &Value) -> bool {
    if p.as_object().map(|o| o.len()) != Some(6)
        || !p["seek"].is_boolean()
        || !two(&p["timesUs"])
        || !["partial", "skipped", "truncated"]
            .iter()
            .all(|k| two(&p[k]) && p[k][0].is_boolean() && p[k][1].is_boolean())
    {
        return false;
    }
    let Some(rows) = p["pairs"].as_array() else {
        return false;
    };
    rows.len() <= 16_000
        && [0, 1].into_iter().all(|side| {
            let Some(times) = p["timesUs"][side].as_array() else {
                return false;
            };
            !times.is_empty()
                && times.len() <= 16_000
                && times.iter().all(|v| in_range(v, 0, JS_INT))
                && times.windows(2).all(|t| t[0].as_u64() < t[1].as_u64())
                && rows
                    .iter()
                    .all(|row| two(row) && in_range(&row[side], 0, times.len() as u64 - 1))
                && rows
                    .windows(2)
                    .all(|w| w[0][side].as_u64() < w[1][side].as_u64())
        })
}

fn version_ok(value: &Value, allow_revision: bool) -> bool {
    let Some(version) = value.as_str().filter(|s| s.len() <= 52) else {
        return false;
    };
    let core = match version.split_once('+') {
        Some((v, rev))
            if allow_revision
                && (7..=40).contains(&rev.len())
                && rev
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) =>
        {
            v
        }
        Some(_) => return false,
        None => version,
    };
    let mut parts = core.split('.');
    parts.clone().count() == 3
        && parts.all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

// A full-file measurement is independent of the preview's cue, sample times
// and matches. It belongs only to these two recordings, in this order.
fn valid_vmaf(v: &Value, media: [&Value; 2]) -> bool {
    let means = &v["mean_milli"];
    if v.as_object().map(|o| o.len()) != Some(15)
        || v["schema"] != "videobench.vmaf.v1"
        || v["scope"] != "full-files"
        || !allowed(&v["engine"], "videobench-web-vmaf/2 videobench-mac-vmaf/2")
        || !version_ok(&v["version"], false)
        || !version_ok(&v["player"], true)
        || v["source_sha256"] != json!([media[0]["sha256"],media[1]["sha256"]])
        || v["models"] != json!({"neg":"vmaf_v0.6.1neg","v1":"vmaf_v1.0.16_3d0h","legacy":"vmaf_v0.6.1"})
        || means.as_object().map(|o| o.len()) != Some(3)
        || !["neg", "v1", "legacy"].iter().all(|k| in_range(&means[k], 0, 100_000))
        || !two(&v["counts"])
        || !two(&v["target"])
        || !two(&v["assumed709"])
        || !allowed(&v["signal"], "bt709 hlg-code-values")
        || !allowed(&v["format"], "yuv420p yuv422p yuv444p yuv420p10le yuv422p10le yuv444p10le yuv420p12le yuv422p12le yuv444p12le")
        || ![0, 1].into_iter().all(|i| {
            in_range(&v["counts"][i], 1, 4096)
                && in_range(&v["target"][i], 180, 1920)
                && v["assumed709"][i].is_boolean()
                && (v["signal"] == "bt709" || v["assumed709"][i] == false)
        })
    {
        return false;
    }
    let [a, b] = [0, 1].map(|i| v["counts"][i].as_u64().unwrap());
    let [w, h] = [0, 1].map(|i| v["target"][i].as_u64().unwrap());
    let kernel_ok = match v["kernel"].as_str() {
        Some("bicubic" | "bilinear" | "lanczos") => true,
        // Only the direct Mac CLI path can score 1080p without scaling.
        Some("identity") => {
            v["engine"] == "videobench-mac-vmaf/2"
                && [w, h] == [1920, 1080]
                && a.max(b) <= 64
                && v["signal"] == "bt709"
                && v["assumed709"] == json!([false, false])
                && v["format"] == "yuv420p"
        }
        _ => false,
    };
    kernel_ok
        && w.is_multiple_of(2)
        && h.is_multiple_of(2)
        && w.min(h) <= 1080
        && w.max(h) >= 320
        && w * h * a.max(b) <= 943_718_400
        && in_range(&v["scored"], 1, a.min(b))
}

// A graph is optional evidence for the validated full-file score, independent
// of any preview. Keep sparse source indices so omitted frames remain gaps.
const GRAPH_COLUMNS: [&str; 10] = [
    "neg",
    "v1",
    "legacy",
    "psnr_y",
    "psnr_cb",
    "psnr_cr",
    "float_ssim",
    "cambi_full_reference",
    "cambi_source",
    "cambi",
];
const DIAGNOSTICS: [&str; 8] = [
    "integer_adm2",
    "integer_aim",
    "integer_vif_scale0",
    "integer_vif_scale1",
    "integer_vif_scale2",
    "integer_vif_scale3",
    "integer_motion2",
    "integer_motion3",
];

fn valid_vmaf_graph(g: &Value, v: &Value) -> bool {
    let (Some(columns), Some(rows)) = (g["columns"].as_array(), g["rows"].as_array()) else {
        return false;
    };
    let mut optional = DIAGNOSTICS.into_iter();
    if g.as_object().map(|o| o.len()) != Some(3)
        || g["schema"] != "videobench.vmaf-graph.v1"
        || !columns.starts_with(&GRAPH_COLUMNS.map(Value::from))
        || !columns[GRAPH_COLUMNS.len()..]
            .iter()
            .all(|col| optional.any(|key| col == key))
        || v["scored"].as_u64() != Some(rows.len() as u64)
    {
        return false;
    }
    let mut next = [0_u64; 2];
    let mut sums = [0.0; 3];
    for row in rows {
        let Some(fields) = row.as_array().filter(|a| a.len() == columns.len() + 3) else {
            return false;
        };
        for side in 0..2 {
            let Some(index) = fields[side].as_u64() else {
                return false;
            };
            if index < next[side] || index >= v["counts"][side].as_u64().unwrap() {
                return false;
            }
            next[side] = index + 1;
        }
        if !in_range(&fields[2], 0, 64) {
            return false;
        }
        for (i, field) in fields[3..].iter().enumerate() {
            let Some(x) = field.as_f64() else {
                return false;
            };
            if !x.is_finite() || x.abs() > 10_000.0 {
                return false;
            }
            if i < 3 {
                if !(0.0..=100.0).contains(&x) {
                    return false;
                }
                sums[i] += x;
            }
        }
    }
    // The browser sums in row order before scaling the mean. Scores are
    // nonnegative, so Rust and Math.round agree even on exact half ties.
    sums.iter().enumerate().all(|(i, sum)| {
        let mean = (sum / rows.len() as f64 * 1000.0).round() as u64;
        v["mean_milli"][GRAPH_COLUMNS[i]].as_u64() == Some(mean)
    })
}

// The index counts preview pairs only. Full-file scores and original packet
// measurements have independent clocks and can precede the preview.
fn preview_pairs(settings: &Value) -> usize {
    settings["preview"]["pairs"].as_array().map_or(0, Vec::len)
}

fn valid_readings(readings: &Value, pairs: usize) -> bool {
    readings.as_array().is_some_and(|rows| {
        !rows.is_empty()
            && rows.len() == pairs
            && rows.iter().all(|row| {
                two(row)
                    && in_range(&row[0], 0, 64)
                    && row[1]
                        .as_f64()
                        .is_some_and(|mse| (0.0..=65_025.0).contains(&mse))
            })
    })
}

fn valid_picture_row(row: &Value, elapsed_us: u64) -> bool {
    let Some([bits, peak, luma, contrast, black, still, gap]) = row.as_array().map(Vec::as_slice)
    else {
        return false;
    };
    // No comparison spans the beginning of a deck or a capture/clock gap.
    in_range(gap, 0, if elapsed_us == 0 { 0 } else { 2 })
        && in_range(luma, 0, 255_000)
        && in_range(contrast, 0, 255_000)
        && in_range(black, 0, 100_000)
        && if elapsed_us == 0 || gap != 0 {
            bits.is_null() && peak.is_null() && still == 0
        } else {
            (bits.is_null() || in_range(bits, 0, 64))
                && (peak.is_null() || in_range(peak, 0, 64))
                && in_range(still, 0, elapsed_us)
        }
}

// Unlike pair readings, each picture graph uses its own validated sample
// clock. Unpaired pictures still have levels and a place on the timeline.
fn valid_picture(picture: &Value, settings: &Value) -> bool {
    let decks = &picture["decks"];
    preview_pairs(settings) > 0
        && picture.as_object().is_some_and(|o| o.len() == 3)
        && in_range(&picture["side"], 0, 1)
        && allowed(&picture["metric"], "bits peak luma contrast black still")
        && two(decks)
        && [0, 1].into_iter().all(|side| {
            let times = settings["preview"]["timesUs"][side].as_array().unwrap();
            let first = times[0].as_u64().unwrap();
            decks[side].as_array().is_some_and(|rows| {
                rows.len() == times.len()
                    && rows
                        .iter()
                        .zip(times)
                        .all(|(row, t)| valid_picture_row(row, t.as_u64().unwrap() - first))
            })
        })
}

// This measures the original transport recording, not the size or playback
// clock of its archived MP4 copy. Sections follow the meter's packet indices.
fn valid_packet_snapshot(s: &Value) -> bool {
    const PCR_CYCLE_MS: f64 = (1_u64 << 33) as f64 / 90.0;
    let Some(pcr) = s.get("pcrPid") else {
        return false;
    };
    // Older graphs and video-only copies omit both audio fields.
    let audio = match (s.get("audioPID"), s.get("audio")) {
        (None, None) => None,
        (Some(pid), Some(bins))
            if in_range(pid, 16, 8190)
                && pid != &s["pid"]
                && bins.as_array().is_some_and(|a| a.len() == 96) =>
        {
            Some(bins)
        }
        _ => return false,
    };
    let fields = if audio.is_some() { 14 } else { 12 };
    if !s.as_object().is_some_and(|o| o.len() == fields)
        || s["scope"] != "original"
        || !in_range(&s["program"], 1, 65_535)
        || !in_range(&s["pid"], 16, 8190)
        || !(pcr.is_null() || in_range(pcr, 16, 8190))
        || !in_range(&s["programs"], 1, 65_535)
        || !in_range(&s["sourceBytes"], 188, 256 * 1024 * 1024)
        || !in_range(&s["leadingBytes"], 0, 187)
        || !["bins", "video", "errors", "pcrMs"]
            .iter()
            .all(|key| s[key].as_array().is_some_and(|a| a.len() == 96))
    {
        return false;
    }
    let packets = (s["sourceBytes"].as_u64().unwrap() - s["leadingBytes"].as_u64().unwrap()) / 188;
    if s["packets"].as_u64() != Some(packets) {
        return false;
    }
    let mut has_video = false;
    let mut has_audio = false;
    let mut start = 0;
    for i in 0..96 {
        let end = ((i as u64 + 1) * packets).div_ceil(96);
        let n = end - start;
        start = end;
        let Some(video) = s["video"][i].as_u64().filter(|&v| v <= n) else {
            return false;
        };
        let ms = &s["pcrMs"][i];
        if let Some(audio) = audio {
            let count = &audio[i];
            if !in_range(count, 0, n - video)
                || (!ms.is_null() && pcr == &s["audioPID"] && count == 0)
            {
                return false;
            }
            has_audio |= count != 0;
        }
        if s["bins"][i].as_u64() != Some(n)
            || !in_range(&s["errors"][i], 0, 188 * n)
            || (!ms.is_null()
                && (n == 0
                    || pcr.is_null()
                    || (pcr == &s["pid"] && video == 0)
                    || !ms
                        .as_f64()
                        .is_some_and(|v| (0.0..PCR_CYCLE_MS).contains(&v))))
        {
            return false;
        }
        has_video |= video != 0;
    }
    has_video && (audio.is_none() || has_audio)
}

fn valid_packets(packets: &Value, settings: &Value, media: [&Value; 2]) -> bool {
    settings.get("vmaf").is_none()
        && packets.as_object().is_some_and(|sides| {
            !sides.is_empty()
                && sides.iter().all(|(side, snapshot)| {
                    let track = match side.as_str() {
                        "a" => media[0],
                        "b" => media[1],
                        _ => return false,
                    };
                    track["file"]
                        .as_str()
                        .is_some_and(|name| name.ends_with(".mp4"))
                        && valid_packet_snapshot(snapshot)
                })
        })
}

fn valid_audio_bin(bin: &Value) -> bool {
    let Some(values) = bin.as_array().filter(|v| v.len() == 3) else {
        return false;
    };
    let (Some(min), Some(max), Some(rms)) =
        (values[0].as_f64(), values[1].as_f64(), values[2].as_f64())
    else {
        return false;
    };
    -16.0 <= min
        && min <= max
        && max <= 16.0
        && (0.0..=16.0).contains(&rms)
        && rms <= min.abs().max(max.abs()) * 1.000_001 + 1e-9
}

fn valid_audio_deck(deck: &Value) -> bool {
    if deck.as_object().map(|o| o.len()) != Some(4)
        || !in_range(&deck["sampleRate"], 8_000, 192_000)
        || !in_range(&deck["frames"], 1, JS_INT)
        || !in_range(&deck["binFrames"], 1, JS_INT)
    {
        return false;
    }
    let bins = deck["frames"]
        .as_u64()
        .unwrap()
        .div_ceil(deck["binFrames"].as_u64().unwrap());
    bins <= 160
        && deck["channels"].as_array().is_some_and(|channels| {
            (1..=2).contains(&channels.len())
                && channels.iter().all(|channel| {
                    channel.as_array().is_some_and(|rows| {
                        rows.len() as u64 == bins && rows.iter().all(valid_audio_bin)
                    })
                })
        })
}

// A single deck can supply levels. Drift compares both decks at up to
// four positions per second of A, retaining null gaps in the timeline.
fn valid_audio(audio: &Value, settings: &Value) -> bool {
    let decks = &audio["decks"];
    let Some(drift) = audio["driftUs"].as_array() else {
        return false;
    };
    if preview_pairs(settings) == 0
        || audio.as_object().map(|o| o.len()) != Some(2)
        || !two(decks)
        || (decks[0].is_null() && decks[1].is_null())
        || ![0, 1]
            .into_iter()
            .all(|i| decks[i].is_null() || valid_audio_deck(&decks[i]))
    {
        return false;
    }
    if drift.is_empty() {
        return true;
    }
    let preview = &settings["preview"];
    if decks[0].is_null()
        || decks[1].is_null()
        || preview["seek"] != false
        || preview["partial"] != json!([false, false])
        || drift.len() > 21_000
    {
        return false;
    }
    let frames = decks[0]["frames"].as_u64().unwrap();
    let rate = decks[0]["sampleRate"].as_u64().unwrap();
    // Drift is relative to the first successful measurement, even after gaps.
    let mut measured = drift.iter().filter(|v| !v.is_null()).peekable();
    drift.len() as u64 <= (frames * 4).div_ceil(rate)
        && measured.next().and_then(Value::as_i64) == Some(0)
        && measured.peek().is_some()
        && measured.all(|v| {
            v.as_i64()
                .is_some_and(|n| (-2_000_000..=2_000_000).contains(&n))
        })
}

// Ratings use the one-based pair number shown to the reviewer. An explicit
// null is a rating for the whole comparison, still requiring a paired preview.
fn valid_ratings(ratings: &Value, pairs: usize) -> bool {
    pairs > 0
        && ratings.as_array().is_some_and(|rows| {
            (1..=128).contains(&rows.len())
                && rows.iter().all(|row| {
                    row.as_object().is_some_and(|o| o.len() == 3)
                        && allowed(&row["type"], "overall detail motion banding audio sync")
                        && in_range(&row["score"], 1, 5)
                        && row
                            .get("pair")
                            .is_some_and(|pair| pair.is_null() || in_range(pair, 1, pairs as u64))
                })
        })
}

// Replay VideoBench's reviewSteps on the validated preview without allocating
// its display map. Between anchors each side advances until it runs out, so
// the longer span determines the number of unscored steps.
fn valid_gap_step(value: &Value, preview: &Value) -> bool {
    let (Some(mut step), Some(pairs)) = (value.as_u64(), preview["pairs"].as_array()) else {
        return false;
    };
    let (mut left, mut right) = (0, 0);
    for pair in pairs {
        let a = pair[0].as_u64().unwrap();
        let b = pair[1].as_u64().unwrap();
        let gap = (a - left).max(b - right);
        if step <= gap {
            return step < gap; // Equality selects the confirmed pair.
        }
        step -= gap + 1;
        left = a + 1;
        right = b + 1;
    }
    let [a, b] = [0, 1].map(|side| preview["timesUs"][side].as_array().unwrap().len() as u64);
    step < (a - left).max(b - right)
}

// Preserve only display hints from a complete, aligned preview. The archive
// can check their locations and clocks, but cannot repeat the RGB comparison.
fn valid_likely(likely: &Value, preview: &Value) -> bool {
    let (Some(starts), Some(pairs)) = (likely["starts"].as_array(), preview["pairs"].as_array())
    else {
        return false;
    };
    if likely.as_object().map(|o| o.len()) != Some(2)
        || likely["reason"] != "similar-neighbors"
        || starts.is_empty()
        || preview["seek"] != false
        || ["partial", "skipped", "truncated"]
            .iter()
            .any(|k| preview[k][0] != false || preview[k][1] != false)
        || pairs.iter().any(|pair| pair[0] != pair[1])
    {
        return false;
    }
    let [a, b] = [0, 1].map(|side| preview["timesUs"][side].as_array().unwrap());
    if a.len() != b.len()
        || a.iter()
            .zip(b)
            .any(|(x, y)| x.as_u64().unwrap().abs_diff(y.as_u64().unwrap()) > 2)
    {
        return false;
    }
    // Each start must consume a distinct two-picture hole in ascending order.
    let mut holes = pairs.windows(2).filter_map(|w| {
        let i = w[0][0].as_u64().unwrap() + 1;
        (w[1][0] == i + 2).then_some(i)
    });
    starts.iter().all(|start| holes.any(|i| start == i))
}

// Each cursor indexes its own saved report. Sparse source frame numbers
// and the two-rate experiment's pairIndex are independent of these positions.
fn valid_selection(selection: &Value, settings: &Value) -> bool {
    let Some(fields) = selection.as_object() else {
        return false;
    };
    let graph = &settings["vmaf_graph"];
    !fields.is_empty()
        && fields.iter().all(|(key, value)| match key.as_str() {
            "previewPair" => value
                .as_u64()
                .is_some_and(|index| index < preview_pairs(settings) as u64),
            "gapStep" => {
                !fields.contains_key("previewPair") && valid_gap_step(value, &settings["preview"])
            }
            "quality" => {
                value.as_object().is_some_and(|q| q.len() == 2)
                    && value["row"].as_u64().is_some_and(|index| {
                        graph["rows"]
                            .as_array()
                            .is_some_and(|rows| index < rows.len() as u64)
                    })
                    && value["metric"].is_string()
                    && graph["columns"]
                        .as_array()
                        .is_some_and(|columns| columns.contains(&value["metric"]))
            }
            _ => false,
        })
}

fn settings_ok(s: &Value, media: [&Value; 2]) -> bool {
    let bound = JS_INT / 1000;
    if s["sides"] != json!(["a", "b"])
        || !two(&s["startMs"])
        || ![0, 1]
            .into_iter()
            .all(|i| in_range(&s["startMs"][i], 0, bound))
        || !(s["lengthMs"].is_null() || in_range(&s["lengthMs"], 1, bound))
        || if s["preview"].is_null() {
            (s.get("vmaf").is_none() && s.get("packets").is_none()) || !s["experiment"].is_null()
        } else {
            !valid_preview(&s["preview"])
        }
        || s.get("vmaf").is_some_and(|v| !valid_vmaf(v, media))
        || s.get("vmaf_graph")
            .is_some_and(|g| !valid_vmaf_graph(g, &s["vmaf"]))
        || s.get("selection")
            .is_some_and(|selection| !valid_selection(selection, s))
        || s.get("likely")
            .is_some_and(|likely| !valid_likely(likely, &s["preview"]))
        || s.get("readings")
            .is_some_and(|rows| !valid_readings(rows, preview_pairs(s)))
        || s.get("picture")
            .is_some_and(|picture| !valid_picture(picture, s))
        || s.get("packets")
            .is_some_and(|packets| !valid_packets(packets, s, media))
        || s.get("audio").is_some_and(|audio| !valid_audio(audio, s))
        || s.get("ratings")
            .is_some_and(|rows| !valid_ratings(rows, preview_pairs(s)))
        || !s.as_object().is_some_and(|o| {
            o.keys().all(|k| {
                matches!(
                    k.as_str(),
                    "sides"
                        | "startMs"
                        | "lengthMs"
                        | "preview"
                        | "experiment"
                        | "vmaf"
                        | "vmaf_graph"
                        | "selection"
                        | "likely"
                        | "readings"
                        | "picture"
                        | "packets"
                        | "audio"
                        | "ratings"
                )
            })
        })
    {
        return false;
    }
    let e = &s["experiment"];
    let p = &s["preview"];
    if e.is_null() {
        return true;
    }
    let n = p["pairs"].as_array().unwrap().len();
    if e.as_object().map(|o| o.len()) != Some(4)
        || !two(&e["rates"])
        || n < 3
        || !in_range(&e["rates"][0], 1, 20_000)
        || !in_range(&e["rates"][1], 1, 20_000)
        || e["rates"][0].as_u64() >= e["rates"][1].as_u64()
        || !in_range(&e["pairIndex"], 0, n as u64 - 1)
        || !in_range(&e["distance"], 0, 64)
        || !e["mse"].as_f64().is_some_and(|n| n > 0.0 && n <= 65025.0)
        || p["seek"] != false
        || p["skipped"] != json!([false, false])
        || p["partial"] != json!([false, false])
    {
        return false;
    }
    let index = p["pairs"][e["pairIndex"].as_u64().unwrap() as usize][0]
        .as_u64()
        .unwrap() as usize;
    let t = p["timesUs"][0][index].as_u64().unwrap();
    let start = s["startMs"][0].as_u64().unwrap();
    start.is_multiple_of(1000)
        && t >= start * 1000
        && s["lengthMs"]
            .as_u64()
            .is_none_or(|length| length.is_multiple_of(1000) && t - start * 1000 < length * 1000)
}

fn bounded(file: File) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(REPORT_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > REPORT_LIMIT {
        return Err("Review exceeds 4 MiB".into());
    }
    Ok(bytes)
}

pub(super) fn read_settings(file: File, tape: &Value, row: &Value) -> Result<Value> {
    let bytes = bounded(file)?;
    if row["bytes"] != bytes.len() as u64
        || row["sha256"] != format!("{:x}", Sha256::digest(&bytes))
    {
        return Err("Review differs from its receipt".into());
    }
    let s: Value = serde_json::from_slice(&bytes)?;
    let media = pair(
        tape,
        row["variant"].as_str().ok_or("Missing review variant")?,
    )?;
    if !settings_ok(&s, media)
        || (s.get("packets").is_some() && tape.get("queue").is_some())
        || row["pairs"] != preview_pairs(&s) as u64
    {
        return Err("Invalid measured comparison".into());
    }
    Ok(s)
}

impl Stage<'_> {
    pub(crate) fn check_report(&self, tape: &Value, name: &str) -> Result<()> {
        let row = history(tape)
            .iter()
            .find(|r| r["file"] == name)
            .ok_or("Missing review")?;
        load_review(&self.dir, tape, row)?;
        Ok(())
    }

    fn write_json(&mut self, name: &str, value: &Value, limit: u64) -> Result<(u64, String)> {
        let bytes = serde_json::to_vec(value)?;
        if bytes.len() as u64 > limit {
            return Err("Experiment record exceeds its limit".into());
        }
        let mut dest = self.file(name)?;
        dest.write_all(&bytes)?;
        dest.sync_all()?;
        Ok((bytes.len() as u64, format!("{:x}", Sha256::digest(&bytes))))
    }
}

pub(super) fn pair<'a>(tape: &'a Value, variant: &str) -> Result<[&'a Value; 2]> {
    let v = tape["variants"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .find(|(i, _)| label(i + 1) == variant)
        .ok_or("Choose an existing variant such as VB01")?
        .1;
    let files = [&tape["master"], v];
    if files
        .iter()
        .any(|f| !matches!(extension(f), "mp4" | "mov" | "webm"))
    {
        return Err("VideoBench local tapes require MP4, MOV or WebM".into());
    }
    Ok(files)
}

fn extension(row: &Value) -> &str {
    row["file"].as_str().unwrap().split_once('.').unwrap().1
}

fn copy_verified(dir: &File, row: &Value, out: File) -> Result<()> {
    let input = at(dir, row["file"].as_str().unwrap().as_ref(), libc::O_RDONLY)?;
    let (size, digest) = transfer(input, Some(out))?;
    if row["bytes"] != size || row["sha256"] != digest {
        return Err("Tape member changed".into());
    }
    Ok(())
}

fn with_experiment(root: &File, id: &str) -> Result<Value> {
    let mut tape = inspect(root, id, false, None)?.0;
    tape.as_object_mut().unwrap().remove("id");
    if tape.get("experiment").is_none() {
        tape["experiment"] = experiment(Value::Null, tape["variants"].as_array().unwrap());
    }
    Ok(tape)
}

// An event is distinct from its parent tape and from the report bytes. A
// subsequent save can contain the same measurements. Bind the stable slot,
// report and media to the parent without depending on the latest tape ID.
fn review_id(tape: &Value, row: &Value) -> String {
    let track = tape["experiment"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|track| track["id"] == row["variant"])
        .unwrap();
    let mut hash = Sha256::new();
    hash.update(b"ensomnia.review-id.v1");
    for value in [
        &row["parent"],
        &row["file"],
        &row["variant"],
        &tape["master"]["sha256"],
        &track["sha256"],
        &row["sha256"],
    ] {
        hash.update([0]);
        hash.update(value.as_str().unwrap().as_bytes());
    }
    format!("{:x}", hash.finalize())
}

fn receipt_row(tape: &Value, row: &Value) -> Value {
    json!({"review_id":review_id(tape, row),"variant":row["variant"],
           "parent":row["parent"],"pairs":row["pairs"]})
}

pub(super) fn select_review<'a>(
    tape: &'a Value,
    variant: &str,
    requested: Option<&str>,
) -> Result<Option<&'a Value>> {
    let mut candidates = history(tape).iter().filter(|row| row["variant"] == variant);
    Ok(match requested {
        None => candidates.next_back(),
        Some(key) if valid_id(key) => Some(
            candidates
                .find(|row| review_id(tape, row) == key)
                .ok_or("Review does not belong to this tape and variant")?,
        ),
        Some(_) => return Err("Choose a full review ID from tapedeck reviews".into()),
    })
}

pub(super) fn load_review(dir: &File, tape: &Value, row: &Value) -> Result<Value> {
    read_settings(
        at(dir, row["file"].as_str().unwrap().as_ref(), libc::O_RDONLY)?,
        tape,
        row,
    )
}

fn summary(settings: Value) -> Value {
    let p = &settings["preview"];
    let mut result = if p.is_null() {
        json!({"samples":null, "start_ms":settings["startMs"], "length_ms":settings["lengthMs"]})
    } else {
        let samples = [0, 1].map(|side| p["timesUs"][side].as_array().unwrap().len());
        json!({"samples":samples,"start_ms":settings["startMs"],"length_ms":settings["lengthMs"],
        "skipped":p["skipped"],"partial":p["partial"],"truncated":p["truncated"],"seek":p["seek"]})
    };
    if let Some(v) = settings.get("vmaf") {
        // Keep the deck hashes, model IDs and tool versions in the report.
        result["vmaf"] = json!({"scope":v["scope"],"mean_milli":v["mean_milli"],
            "counts":v["counts"],"scored":v["scored"],"target":v["target"],
            "signal":v["signal"],"assumed709":v["assumed709"]});
    }
    result
}

/// Oldest first, scoped to one track. A failed checksum must stay visible as
/// an unavailable review. Never silently substitute the previous measurement.
pub fn reviews(root: &Path, id: &str, variant: &str) -> Result<Value> {
    let base = directory(root, false)?;
    let tape = with_experiment(&base, id)?;
    pair(&tape, variant)?;
    let dir = at(&base, id.as_ref(), DIR)?;
    let mut rows = Vec::new();
    for row in history(&tape).iter().filter(|r| r["variant"] == variant) {
        let mut view = receipt_row(&tape, row);
        view["summary"] = load_review(&dir, &tape, row)
            .map(summary)
            .unwrap_or(Value::Null);
        rows.push(view);
    }
    Ok(Value::Array(rows))
}

/// Export a checked master and a declarative sweep. This command never starts
/// a worker. Keep the original track ID when a single setting becomes VB01.
pub fn export_recipe(root: &Path, id: &str, out: &Path, variant: Option<&str>) -> Result<Value> {
    let base = directory(root, false)?;
    let tape = with_experiment(&base, id)?;
    let exp = &tape["experiment"];
    let mut recipe = exp["recipe"].clone();
    if recipe.is_null() {
        return Err(
            "This tape has no saved encoder recipe. Import a completed VideoBench queue.".into(),
        );
    }
    let tracks = exp["tracks"].as_array().unwrap();
    let source_tracks = if let Some(choice) = variant {
        let i = tracks
            .iter()
            .position(|track| track["id"] == choice)
            .ok_or("Choose an existing variant such as VB01")?;
        recipe["variants"] = json!([recipe["variants"][i]]);
        &tracks[i..=i]
    } else {
        tracks.as_slice()
    };
    let outputs: Vec<_> = source_tracks
        .iter()
        .enumerate()
        .map(|(i, track)| {
            json!({"output":label(i+1), "source_variant":track["id"],
            "source_sha256":track["sha256"]})
        })
        .collect();
    let dir = at(&base, id.as_ref(), DIR)?;
    let name = out.file_name().ok_or("Choose a new recipe directory")?;
    let parent = directory(out.parent().ok_or("Missing destination parent")?, false)?;
    let mut stage = Stage::new(&parent)?;
    copy_verified(&dir, &tape["master"], stage.file("master.mp4")?)?;
    let (_, sha) = stage.write_json("sweep.json", &recipe, 8192)?;
    let receipt = json!({"schema":"ensomnia.recipe-export.v1","tape_id":id,
        "master_sha256":tape["master"]["sha256"],"sweep_sha256":sha,
        "source_sweep_sha256":tape["queue"]["sweep_sha256"],"outputs":outputs});
    stage.write_json("Source.json", &receipt, LIMIT)?;
    stage.publish_as(name)?;
    Ok(receipt)
}

/// Verify and export the chosen pair and most recent matching review. Only the
/// caller selects the output directory. The VideoBench reader verifies both
/// media digests again when the pair is opened.
pub fn open_pair(root: &Path, id: &str, variant: &str, out: &Path) -> Result<Value> {
    open_review(root, id, variant, out, None)
}

/// An explicit review ID must resolve on this exact tape and track, even
/// when two variants contain identical bytes. Only omission means latest.
pub fn open_review(
    root: &Path,
    id: &str,
    variant: &str,
    out: &Path,
    requested: Option<&str>,
) -> Result<Value> {
    let base = directory(root, false)?;
    let tape = with_experiment(&base, id)?;
    let members = pair(&tape, variant)?;
    let dir = at(&base, id.as_ref(), DIR)?;
    let selected = select_review(&tape, variant, requested)?;
    // Reject missing or damaged selections before staging either recording.
    let preview = selected
        .map(|row| load_review(&dir, &tape, row))
        .transpose()?;
    let name = out.file_name().ok_or("Choose a new pair directory")?;
    let parent = directory(out.parent().ok_or("Missing destination parent")?, false)?;
    let mut stage = Stage::new(&parent)?;
    let mut decks = Vec::new();
    for (side, item) in ["a", "b"].into_iter().zip(members) {
        let ext = extension(item);
        let dest = format!("{}.{ext}", side.to_uppercase());
        copy_verified(&dir, item, stage.file(&dest)?)?;
        decks.push(json!({"side":side,"label":item["file"],"ext":ext,"bytes":item["bytes"],"sha256":item["sha256"]}));
    }
    let mut settings = json!({"sides":["a","b"], "startMs":[tape["queue"]["start_seconds"].as_u64().unwrap_or(0)*1000,0]});
    if let Some(seconds) = tape["queue"]["seconds"].as_u64() {
        settings["lengthMs"] = json!(seconds * 1000);
    }
    if let Some(saved) = preview {
        settings = saved;
    }
    // Bind the selection to the digest of the exact exported pair. Equal
    // pair counts alone cannot tell two different measurements apart.
    let selection = selected.map(|row| review_id(&tape, row));
    let (_, sha) = stage.write_json(
        "Tape.json",
        &json!({"format":"groovy-tape/1","decks":decks,"settings":settings,"review_id":selection}),
        REPORT_LIMIT,
    )?;
    let exp = &tape["experiment"];
    let events: Vec<_> = history(&tape)
        .iter()
        .map(|e| receipt_row(&tape, e))
        .collect();
    let review = json!({"schema":"ensomnia.review.v2","tape_id":id,"variant":variant,"tape_sha256":sha,
        "selected_review_id":selection,
        "recipe":exp["recipe"],"tracks":exp["tracks"],"history":events});
    stage.write_json("Review.json", &review, LIMIT)?;
    stage.publish_as(name)?;
    Ok(review)
}

// Mac transport copies and playback proxies have MP4 extensions. These
// generated suffixes are their only remaining provenance after a reopen.
fn transport_label(label: &str) -> bool {
    matches_transport_label(label, None)
}

fn matches_transport_label(label: &str, snapshot: Option<&Value>) -> bool {
    let Some((_, suffix)) = label.rsplit_once('(') else {
        return false;
    };
    // VMAF must also exclude renamed copies with case changes. A new packet
    // report requires the exact spelling emitted by the Mac remuxer.
    let normalized;
    let (suffix, prefix, separator) = if snapshot.is_some() {
        (suffix, "TS copy ", " · P")
    } else {
        normalized = suffix.to_ascii_lowercase();
        (normalized.as_str(), "ts copy ", " · p")
    };
    let Some(kind) = suffix.strip_suffix(").mp4") else {
        return false;
    };
    if kind == "ts preview" {
        return snapshot.is_none();
    }
    let Some(copy) = kind.strip_prefix(prefix) else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let copy = match copy.strip_suffix(" · video only") {
        Some(_) if snapshot.is_some_and(|s| s.get("audioPID").is_some()) => return false,
        Some(name) => name,
        None => copy,
    };
    copy.split_once(separator).is_some_and(|(index, program)| {
        digits(index)
            && digits(program)
            && snapshot.is_none_or(|s| program.parse::<u64>().is_ok_and(|p| s["program"] == p))
    })
}

/// Save a VideoBench pair as a fresh immutable revision. A caller can retain the
/// latest ID alone or keep previous IDs to reproduce older selections.
pub fn record(root: &Path, id: &str, variant: &str, pair_dir: &Path) -> Result<Value> {
    let base = directory(root, false)?;
    let mut tape = with_experiment(&base, id)?;
    let dir = directory(pair_dir, false)?;
    let raw = bounded(at(&dir, "Tape.json".as_ref(), libc::O_RDONLY)?)?;
    let doc: Value = serde_json::from_slice(&raw)?;
    let settings = &doc["settings"];
    let media = pair(&tape, variant)?;
    if doc["format"] != "groovy-tape/1"
        || !two(&doc["decks"])
        || !settings_ok(settings, media)
        || (settings.get("packets").is_some() && tape.get("queue").is_some())
    {
        return Err(
            "Choose a measured VideoBench A/B tape with a valid preview, packet report or full-file VMAF result"
                .into(),
        );
    }
    let mut prior = None;
    if [
        "vmaf",
        "selection",
        "likely",
        "readings",
        "picture",
        "packets",
        "audio",
        "ratings",
    ]
    .iter()
    .any(|key| settings.get(*key).is_some())
    {
        let selected = doc.get("review_id");
        if doc.as_object().map(|o| o.len()) != Some(3 + usize::from(selected.is_some())) {
            return Err("Unexpected pair metadata or unrelated review ID".into());
        }
        if let Some(key) = selected.filter(|v| !v.is_null()) {
            let row = history(&tape)
                .iter()
                .find(|row| row["variant"] == variant && key == &review_id(&tape, row))
                .ok_or("Unexpected pair metadata or unrelated review ID")?;
            if settings.get("packets").is_some() {
                prior = Some(load_review(&at(&base, id.as_ref(), DIR)?, &tape, row)?);
            }
        }
    }
    for (i, item) in media.iter().enumerate() {
        let deck = &doc["decks"][i];
        let side = ["a", "b"][i];
        let ext = extension(item);
        // Reject program IDs and proxy or live descriptors instead of losing
        // their meaning when the report is rebound to the archived files.
        if settings.get("vmaf").is_some()
            && (deck.as_object().map(|o| o.len()) != Some(5)
                || deck["label"].as_str().is_none_or(transport_label))
        {
            return Err("VMAF requires two complete file decks".into());
        }
        if let Some(snapshot) = settings["packets"].get(side) {
            // A reopened pair has canonical names. It may carry forward the
            // same evidence from the selected review without the private title.
            let carried = deck["label"] == item["file"]
                && prior
                    .as_ref()
                    .is_some_and(|s| &s["packets"][side] == snapshot);
            if deck.as_object().map(|o| o.len()) != Some(5)
                || !(carried
                    || deck["label"]
                        .as_str()
                        .is_some_and(|label| matches_transport_label(label, Some(snapshot))))
            {
                return Err("Packet measurements must match the selected TS copy program".into());
            }
        }
        if deck["side"] != side
            || deck["ext"] != ext
            || deck["sha256"] != item["sha256"]
            || deck["bytes"] != item["bytes"]
        {
            return Err("Saved comparison belongs to different media".into());
        }
        let name = format!("{}.{ext}", side.to_uppercase());
        let (bytes, sha) = transfer(at(&dir, name.as_ref(), libc::O_RDONLY)?, None)?;
        if item["bytes"] != bytes || item["sha256"] != sha {
            return Err("Changed comparison input".into());
        }
    }
    let count = history(&tape).len();
    if count >= 64 {
        return Err("Start a new tape after 64 measured reviews".into());
    }
    let mut stage = Stage::new(&base)?;
    let old = at(&base, id.as_ref(), DIR)?;
    for row in members(&tape) {
        let name = row["file"].as_str().unwrap();
        copy_verified(&old, row, stage.file(name)?)?;
        if name.ends_with(".json") {
            stage.check_report(&tape, name)?;
        }
    }
    let name = format!("review{:02}.json", count + 1);
    let (size, sha) = stage.write_json(&name, settings, REPORT_LIMIT)?;
    let pairs = preview_pairs(settings);
    tape["experiment"]["history"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "variant":variant,"parent":id,"pairs":pairs,"file":name,"bytes":size,"sha256":sha
        }));
    finish(stage, tape)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample(root: &Path) -> Result<Value> {
        let source = root.join("master.mov");
        let b1 = root.join("first.mp4");
        let b2 = root.join("second.webm");
        fs::write(&source, b"master")?;
        fs::write(&b1, b"small")?;
        fs::write(&b2, b"large")?;
        ingest(&root.join("shelf"), "Test", &source, &[b1, b2])
    }

    fn settings() -> Value {
        json!({"sides":["a","b"],"startMs":[1000,0],"lengthMs":1000,
          "preview":{"timesUs":[[1000000,1100000,1200000,1300000],[0,100000,300000]],
          "pairs":[[0,0],[1,1],[3,2]],"skipped":[false,false],"partial":[false,false],
          "truncated":[false,false],"seek":false},
          "experiment":{"rates":[500,1200],"mse":3.25,"pairIndex":2,"distance":5}})
    }

    fn measured(dir: &Path) -> Result<()> {
        let p = dir.join("Tape.json");
        let mut d: Value = serde_json::from_slice(&fs::read(&p)?)?;
        d["settings"] = settings();
        d["decks"][0]["label"] = json!("private tag");
        fs::write(p, serde_json::to_vec(&d)?)?;
        Ok(())
    }

    #[test]
    fn reopen_preserves_track_order_cues_and_unpaired_picture() -> Result<()> {
        let tmp = tempdir()?;
        let dir = tmp.path();
        let base = sample(dir)?;
        let id = base["id"].as_str().unwrap();
        let root = dir.join("shelf");
        let before = dir.join("first");
        let original = open_pair(&root, id, "VB02", &before)?;
        assert_eq!(original["recipe"], Value::Null);
        assert_eq!(original["history"], json!([]));
        assert_eq!(fs::read(before.join("B.webm"))?, b"large");
        assert!(record(&root, id, "VB02", &before).is_err());
        measured(&before)?;
        assert!(record(&root, id, "VB01", &before).is_err());
        let saved = record(&root, id, "VB02", &before)?;
        let next = saved["id"].as_str().unwrap();
        assert_ne!(id, next);
        assert_eq!(verify(&root, id)?, base);
        assert_eq!(verify(&root, next)?, saved);
        assert!(open_media(&root, next, "review01.json").is_err());
        assert!(open_pair(&root, next, "VB02", &before).is_err());
        fs::remove_dir_all(before)?;
        let out = dir.join("later");
        let receipt = open_pair(&root, next, "VB02", &out)?;
        let listed = reviews(&root, next, "VB02")?;
        let key = listed[0]["review_id"].as_str().unwrap();
        assert!(valid_id(key));
        assert_ne!(key, id);
        assert_ne!(key, next);
        assert_eq!(receipt["selected_review_id"], key);
        assert_eq!(
            receipt["history"],
            json!([{"parent":id,"variant":"VB02","pairs":3,"review_id":key}])
        );
        assert_eq!(listed[0]["summary"]["samples"], json!([4, 3]));
        assert_eq!(reviews(&root, next, "VB01")?, json!([]));
        assert!(reviews(&root, next, "VB03").is_err());
        assert_eq!(
            receipt["tracks"][1]["sha256"],
            base["variants"][1]["sha256"]
        );
        assert_eq!(
            receipt,
            serde_json::from_slice::<Value>(&fs::read(out.join("Review.json"))?)?
        );
        let bytes = fs::read(out.join("Tape.json"))?;
        assert_eq!(
            receipt["tape_sha256"],
            format!("{:x}", Sha256::digest(&bytes))
        );
        let pair: Value = serde_json::from_slice(&bytes)?;
        assert!(!pair.to_string().contains("private tag"));
        assert_eq!(pair["settings"], settings());
        let other = dir.join("different");
        open_pair(&root, next, "VB01", &other)?;
        let other_pair: Value = serde_json::from_slice(&fs::read(other.join("Tape.json"))?)?;
        assert!(other_pair["settings"].get("preview").is_none());
        measured(&other)?;
        let third = record(&root, next, "VB01", &other)?;
        let last = third["id"].as_str().unwrap();
        assert_eq!(history(&third).len(), 2);
        assert_eq!(history(&third)[1]["parent"], next);
        assert_eq!(verify(&root, last)?, third);
        open_pair(&root, last, "VB02", &dir.join("again"))?;
        assert_eq!(fs::read(dir.join("again/Tape.json"))?, bytes);
        assert_eq!(reviews(&root, last, "VB02")?, listed);
        let chosen = dir.join("chosen");
        for invalid in [id, next, &key[..12], "", "../review01.json"] {
            assert!(open_review(&root, last, "VB02", &chosen, Some(invalid)).is_err());
            assert!(!chosen.exists());
        }
        assert!(open_review(&root, last, "VB01", &chosen, Some(key)).is_err());
        let reopened = open_review(&root, last, "VB02", &chosen, Some(key))?;
        assert_eq!(reopened["selected_review_id"], key);
        assert_eq!(fs::read(chosen.join("Tape.json"))?, bytes);
        Ok(())
    }

    #[test]
    fn corrupt_reports_and_unrelated_decks_do_not_publish() -> Result<()> {
        let tmp = tempdir()?;
        let dir = tmp.path();
        let base = sample(dir)?;
        let id = base["id"].as_str().unwrap();
        let root = dir.join("shelf");
        let out = dir.join("pair");
        open_pair(&root, id, "VB01", &out)?;
        measured(&out)?;
        fs::write(out.join("B.mp4"), b"large")?;
        assert!(record(&root, id, "VB01", &out).is_err());
        fs::write(out.join("B.mp4"), b"small")?;
        let tape = record(&root, id, "VB01", &out)?;
        let saved = tape["id"].as_str().unwrap();
        let file = root.join(saved).join("review01.json");
        let mut bytes = fs::read(&file)?;
        bytes[0] ^= 1;
        fs::write(&file, &bytes)?;
        assert!(verify(&root, saved).is_err());
        let failed = dir.join("reopen");
        assert!(open_pair(&root, saved, "VB01", &failed).is_err());
        let rows = reviews(&root, saved, "VB01")?;
        assert_eq!(rows[0].get("summary"), Some(&Value::Null));
        assert!(open_review(
            &root,
            saved,
            "VB01",
            &failed,
            Some(rows[0]["review_id"].as_str().unwrap())
        )
        .is_err());
        assert!(!failed.exists());
        assert!(record(&root, saved, "VB01", &out).is_err());
        assert_eq!(fs::read_dir(&root)?.count(), 2);
        let mut doc = tape;
        doc.as_object_mut().unwrap().remove("id");
        validate_manifest(&doc)?;
        for (k, v) in [
            ("file", json!("../outside")),
            ("variant", json!("VB03")),
            ("parent", json!("bad")),
            ("pairs", json!(16_001)),
        ] {
            let mut altered = doc.clone();
            altered["experiment"]["history"][0][k] = v;
            assert!(validate_manifest(&altered).is_err());
        }
        Ok(())
    }

    #[test]
    fn vmaf_rejects_generated_transport_suffixes_only() {
        for name in [
            "input (TS preview).mp4",
            "(ts PREVIEW).Mp4",
            "clip (TS copy 1 · P42 · video only).mp4",
            "name (original) (tS coPy 003 · p65535).MP4",
            "(TS COPY 1 · P0 · VIDEO ONLY).MP4",
        ] {
            assert!(transport_label(name), "{name}");
        }
        for name in [
            "preview.mp4",
            "TS preview).mp4",
            "input (TS preview).mp4.backup",
            "(TS copy  · P42).mp4",
            "(TS copy 1 · P).mp4",
            "(TS copy 1 · P42a).mp4",
            "(TS copy 1 · P42 · audio only).mp4",
        ] {
            assert!(!transport_label(name), "{name}");
        }
    }

    fn graph_settings(media: [&Value; 2]) -> Value {
        let mut s = settings();
        s["vmaf"] = json!({
            "schema":"videobench.vmaf.v1","scope":"full-files",
            "engine":"videobench-web-vmaf/2","version":"3.2.1","player":"0.7.0",
            "source_sha256":[media[0]["sha256"],media[1]["sha256"]],
            "models":{"neg":"vmaf_v0.6.1neg","v1":"vmaf_v1.0.16_3d0h","legacy":"vmaf_v0.6.1"},
            "mean_milli":{"neg":1,"v1":93000,"legacy":100000},"counts":[4,5],"scored":2,
            "target":[640,360],"signal":"bt709","assumed709":[false,false],
            "kernel":"bicubic","format":"yuv420p"
        });
        let mut columns = GRAPH_COLUMNS.to_vec();
        columns.extend(["integer_aim", "integer_motion3"]);
        s["vmaf_graph"] = json!({
            "schema":"videobench.vmaf-graph.v1","columns":columns,
            "rows":[
                [0,1,0,0,92,100,40.12345678901234,44,45,1,0,1,2,-10000,3],
                [3,4,64,0.001,94,100,39,42,41,0.9,1,2,3,1,10000]
            ]
        });
        s
    }

    fn packet_snapshot() -> Value {
        // 187 bytes of leading data, two whole packets and a trailing byte.
        let mut s = json!({"scope":"original","program":101,"pid":256,"pcrPid":256,
            "programs":2,"sourceBytes":564,"leadingBytes":187,"packets":2,
            "bins":vec![0;96],"video":vec![0;96],"errors":vec![0;96],
            "pcrMs":vec![Value::Null;96]});
        s["bins"][0] = json!(1);
        s["bins"][48] = json!(1);
        s["video"][0] = json!(1);
        s["errors"][48] = json!(188);
        s["pcrMs"][0] = json!(0.125);
        s
    }

    fn packet_snapshot_with_audio(pid: u64, bin: usize) -> Value {
        let mut s = packet_snapshot();
        s["sourceBytes"] = json!(187 + 192 * 188);
        s["packets"] = json!(192);
        s["bins"] = json!(vec![2; 96]);
        s["video"] = json!(vec![1; 96]);
        s["audioPID"] = json!(pid);
        s["audio"] = json!(vec![0; 96]);
        s["audio"][bin] = json!(1);
        s
    }

    #[test]
    fn packet_audio_requires_a_distinct_pid_and_matching_packet_counts() {
        let s = packet_snapshot_with_audio(257, 48);
        assert!(valid_packet_snapshot(&s));
        for pid in [16, 8190] {
            assert!(valid_packet_snapshot(&packet_snapshot_with_audio(pid, 0)));
        }
        for key in ["audioPID", "audio"] {
            let mut bad = s.clone();
            bad.as_object_mut().unwrap().remove(key);
            assert!(!valid_packet_snapshot(&bad));
            bad["extra"] = Value::Null;
            assert!(!valid_packet_snapshot(&bad));
        }
        for (pointer, values) in [
            ("/audioPID", json!([null, 0, 15, 256, 8191, 257.5, "257"])),
            (
                "/audio",
                json!([null, {}, vec![0; 96], vec![1; 95], vec![1; 97]]),
            ),
            ("/audio/0", json!([null, -1, 0.5, "1", 2, u64::MAX])),
        ] {
            for value in values.as_array().unwrap() {
                let mut bad = s.clone();
                *bad.pointer_mut(pointer).unwrap() = value.clone();
                assert!(!valid_packet_snapshot(&bad), "{pointer} {value}");
            }
        }
        let mut timed = s;
        timed["pcrPid"] = json!(257);
        assert!(!valid_packet_snapshot(&timed)); // Only bin 48 has audio.
        timed["pcrMs"][0] = Value::Null;
        timed["pcrMs"][48] = json!(0);
        assert!(valid_packet_snapshot(&timed));
    }

    #[test]
    fn packet_sections_follow_original_bytes_and_pcr_pid() {
        let s = packet_snapshot();
        assert!(valid_packet_snapshot(&s));
        for key in s.as_object().unwrap().keys() {
            let mut bad = s.clone();
            bad.as_object_mut().unwrap().remove(key);
            bad["unknown"] = Value::Null;
            assert!(!valid_packet_snapshot(&bad), "{key}");
        }
        for (pointer, values) in [
            ("/scope", json!(["copy", null])),
            ("/program", json!([0, 65536, "101", 1.25])),
            ("/pid", json!([15, 8191, null, 1.25])),
            ("/pcrPid", json!([null, 15, 8191, "256"])),
            ("/programs", json!([0, 65536])),
            ("/sourceBytes", json!([187, 268435457, 564.5])),
            ("/leadingBytes", json!([-1, 0, 188, 1.5])),
            ("/packets", json!([1, 3, "2"])),
            ("/bins/48", json!([0, 2])),
            ("/video/0", json!([0, 2, -1, 0.5])),
            ("/errors/48", json!([189, -1, 0.5])),
            ("/pcrMs/0", json!([-1, "1", (1_u64 << 33) as f64 / 90.0])),
            ("/pcrMs/1", json!([0])),
            ("/pcrMs/48", json!([1])),
        ] {
            for value in values.as_array().unwrap() {
                let mut bad = s.clone();
                *bad.pointer_mut(pointer).unwrap() = value.clone();
                assert!(!valid_packet_snapshot(&bad), "{pointer} {value}");
            }
        }
        for key in ["bins", "video", "errors", "pcrMs"] {
            let mut bad = s.clone();
            bad[key].as_array_mut().unwrap().pop();
            assert!(!valid_packet_snapshot(&bad));
        }
        let mut other = s;
        other["pcrPid"] = Value::Null;
        other["pcrMs"][0] = Value::Null;
        assert!(valid_packet_snapshot(&other));
        other["video"][0] = json!(0);
        assert!(!valid_packet_snapshot(&other));
        other["video"][0] = json!(1);
        other["pcrPid"] = json!(8190);
        other["pcrMs"][48] = json!(0);
        assert!(valid_packet_snapshot(&other));
    }

    #[test]
    fn packets_require_remuxes_and_are_independent_of_preview() {
        let a = json!({"file":"master.mp4","sha256":"a".repeat(64)});
        let b = json!({"file":"VB01.mp4","sha256":"b".repeat(64)});
        let media = [&a, &b];
        let valid = |s: &Value| settings_ok(s, media);
        let p = packet_snapshot();
        let mut s = settings();
        s["experiment"] = Value::Null;
        s["packets"] = json!({"a":p,"b":p});
        assert!(valid(&s));
        let mov = json!({"file":"VB01.mov"});
        assert!(!settings_ok(&s, [&a, &mov]));
        let mut scored = graph_settings(media);
        scored["packets"] = s["packets"].clone();
        assert!(!valid(&scored));
        s["preview"]["pairs"] = json!([]);
        assert!(valid(&s));
        s["preview"] = Value::Null;
        assert!(valid(&s));
        s.as_object_mut().unwrap().remove("preview");
        s["packets"] = json!({"a":p});
        assert!(settings_ok(&s, [&a, &mov]));
        for bad in [
            json!(null),
            json!({}),
            json!({"a":null}),
            json!({"a":p,"c":p}),
        ] {
            s["packets"] = bad;
            assert!(!valid(&s));
        }
    }

    #[test]
    fn packet_only_review_preserves_the_program_without_private_labels() -> Result<()> {
        let tmp = tempdir()?;
        let dir = tmp.path();
        let root = dir.join("shelf");
        let base = sample(dir)?;
        let id = base["id"].as_str().unwrap();
        let source = dir.join("pair");
        open_pair(&root, id, "VB01", &source)?;
        let file = source.join("Tape.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
        doc["settings"]["packets"] = json!({"b":packet_snapshot()});
        for label in [
            "VB01.mp4",
            "input (TS preview).mp4",
            "input (TS copy 2 · P102).mp4",
            "input (ts copy 2 · P101).mp4",
        ] {
            doc["decks"][1]["label"] = json!(label);
            fs::write(&file, serde_json::to_vec(&doc)?)?;
            assert!(record(&root, id, "VB01", &source).is_err(), "{label}");
        }
        doc["decks"][1]["label"] = json!("private (TS copy 2 · P101 · video only).mp4");
        fs::write(&file, serde_json::to_vec(&doc)?)?;
        let saved = record(&root, id, "VB01", &source)?;
        let next = saved["id"].as_str().unwrap();
        assert_eq!(verify(&root, next)?, saved);
        let rows = reviews(&root, next, "VB01")?;
        assert_eq!(rows[0]["pairs"], 0);
        let out = dir.join("reopened");
        open_review(&root, next, "VB01", &out, rows[0]["review_id"].as_str())?;
        let file = out.join("Tape.json");
        let mut opened: Value = serde_json::from_slice(&fs::read(&file)?)?;
        assert_eq!(opened["decks"][1]["label"], "VB01.mp4");
        assert_eq!(opened["settings"], doc["settings"]);
        record(&root, next, "VB01", &out)?;
        opened["settings"]["packets"]["b"]["program"] = json!(102);
        fs::write(&file, serde_json::to_vec(&opened)?)?;
        assert!(record(&root, next, "VB01", &out).is_err());
        Ok(())
    }

    #[test]
    fn packet_audio_follows_the_selected_review_and_copy_label() -> Result<()> {
        let tmp = tempdir()?;
        let dir = tmp.path();
        let root = dir.join("shelf");
        let base = sample(dir)?;
        let id = base["id"].as_str().unwrap();
        let source = dir.join("pair");
        open_pair(&root, id, "VB01", &source)?;
        let file = source.join("Tape.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
        let first = packet_snapshot_with_audio(257, 48);
        let second = packet_snapshot_with_audio(258, 95);
        doc["settings"]["packets"] = json!({"b":first});
        doc["decks"][1]["label"] = json!("input (TS copy 2 · P101 · video only).mp4");
        fs::write(&file, serde_json::to_vec(&doc)?)?;
        assert!(record(&root, id, "VB01", &source).is_err());
        doc["decks"][1]["label"] = json!("input (TS copy 2 · P101).mp4");
        fs::write(&file, serde_json::to_vec(&doc)?)?;
        let saved = record(&root, id, "VB01", &source)?;
        doc["settings"]["packets"]["b"] = second.clone();
        fs::write(&file, serde_json::to_vec(&doc)?)?;
        let next = record(&root, saved["id"].as_str().unwrap(), "VB01", &source)?;
        let latest = next["id"].as_str().unwrap();
        assert_eq!(verify(&root, latest)?, next);
        let rows = reviews(&root, latest, "VB01")?;
        assert_ne!(rows[0]["review_id"], rows[1]["review_id"]);
        for (i, expected) in [first, second].iter().enumerate() {
            let out = dir.join(format!("revision{i}"));
            let key = rows[i]["review_id"].as_str().unwrap();
            open_review(&root, latest, "VB01", &out, Some(key))?;
            let file = out.join("Tape.json");
            let reopened: Value = serde_json::from_slice(&fs::read(&file)?)?;
            assert_eq!(&reopened["settings"]["packets"]["b"], expected);
            assert_eq!(reopened["decks"][1]["label"], "VB01.mp4");
            record(&root, latest, "VB01", &out)?;
            // A canonical label may only carry the selected evidence unchanged.
            for key in ["audioPID", "audio"] {
                let mut changed = reopened.clone();
                changed["settings"]["packets"]["b"][key] =
                    packet_snapshot_with_audio(259, 0)[key].clone();
                fs::write(&file, serde_json::to_vec(&changed)?)?;
                assert!(record(&root, latest, "VB01", &out).is_err(), "{key}");
            }
        }
        Ok(())
    }

    fn picture() -> Value {
        json!({"side":0,"metric":"bits","decks":[
            [[null,null,0,0,100000,0,0],[0,64,255000,255000,0,100000,0],
             [null,null,1000,500,1200,0,1],[64,0,1050,250,800,0,0]],
            [[null,null,1200,250,0,0,0],[null,2,1500,700,0,0,0],
             [null,null,2500,1250,0,0,2]]
        ]})
    }

    #[test]
    fn picture_uses_each_deck_clock_and_resets_at_gaps() {
        let a = json!({"sha256":"a".repeat(64)});
        let b = json!({"sha256":"b".repeat(64)});
        let media = [&a, &b];
        let valid = |s: &Value| settings_ok(s, media);
        let mut s = settings();
        s["experiment"] = Value::Null;
        s["picture"] = picture();
        for metric in ["bits", "peak", "luma", "contrast", "black", "still"] {
            s["picture"]["metric"] = json!(metric);
            assert!(valid(&s));
        }
        for (pointer, values) in [
            (
                "/picture",
                json!([null, {}, {"metric":"bits","decks":[[],[]]}]),
            ),
            ("/picture/side", json!([null, "0", false, -1, 0.5, 2])),
            ("/picture/metric", json!([null, 1, "Bits", "mse"])),
            ("/picture/decks", json!([null, [], [[]], [[], [], []]])),
            ("/picture/decks/1", json!([null, [], {}])),
            (
                "/picture/decks/0/1",
                json!([null, {}, [1, 2, 3, 4, 5, 0], [1, 2, 3, 4, 5, 0, 0, 0]]),
            ),
            ("/picture/decks/0/1/0", json!([-1, 65, "1", true, 0.5])),
            ("/picture/decks/0/1/1", json!([-1, 65, "1", true, 0.5])),
            ("/picture/decks/0/1/2", json!([null, -1, 255001, 0.5])),
            ("/picture/decks/0/1/3", json!([null, -1, 255001, 0.5])),
            ("/picture/decks/0/1/4", json!([null, -1, 100001, 0.5])),
            ("/picture/decks/0/1/5", json!([null, -1, 100001, 0.5])),
            ("/picture/decks/0/0/6", json!([1, 2])),
            ("/picture/decks/1/2/6", json!([null, -1, 3, 0.5, "1"])),
        ] {
            for value in values.as_array().unwrap() {
                let mut bad = s.clone();
                *bad.pointer_mut(pointer).unwrap() = value.clone();
                assert!(!valid(&bad), "{pointer} {value}");
            }
        }
        for (side, row) in [(0, 0), (0, 2), (1, 2)] {
            for column in [0, 1, 5] {
                let mut bad = s.clone();
                bad["picture"]["decks"][side][row][column] = json!(1);
                assert!(!valid(&bad));
            }
        }
        let mut extra = s.clone();
        extra["picture"]["label"] = json!("extra");
        assert!(!valid(&extra));
        let mut missing = s.clone();
        missing["picture"]["decks"][0]
            .as_array_mut()
            .unwrap()
            .remove(2);
        assert!(!valid(&missing)); // Missing the unpaired sample.
        s["preview"]["pairs"] = json!([]);
        assert!(!valid(&s));
        let mut scored = graph_settings(media);
        scored["experiment"] = Value::Null;
        scored["preview"] = Value::Null;
        assert!(valid(&scored));
        scored["picture"] = picture();
        assert!(!valid(&scored));
    }

    #[test]
    fn picture_and_metric_follow_the_selected_review() -> Result<()> {
        let tmp = tempdir()?;
        let dir = tmp.path();
        let root = dir.join("shelf");
        let base = sample(dir)?;
        let id = base["id"].as_str().unwrap();
        let source = dir.join("pair");
        open_pair(&root, id, "VB01", &source)?;
        let file = source.join("Tape.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
        let mut first = settings();
        first["picture"] = picture();
        doc["settings"] = first.clone();
        fs::write(&file, serde_json::to_vec(&doc)?)?;
        let saved = record(&root, id, "VB01", &source)?;
        let mut second = first.clone();
        second["picture"]["side"] = json!(1);
        second["picture"]["metric"] = json!("black");
        second["picture"]["decks"][1][1][4] = json!(98765);
        doc["settings"] = second.clone();
        fs::write(&file, serde_json::to_vec(&doc)?)?;
        let next = record(&root, saved["id"].as_str().unwrap(), "VB01", &source)?;
        let latest = next["id"].as_str().unwrap();
        assert_eq!(verify(&root, latest)?, next);
        let rows = reviews(&root, latest, "VB01")?;
        assert_eq!(rows[0]["summary"], rows[1]["summary"]);
        for (i, expected) in [first, second].iter().enumerate() {
            let out = dir.join(format!("revision{i}"));
            let key = rows[i]["review_id"].as_str().unwrap();
            open_review(&root, latest, "VB01", &out, Some(key))?;
            let reopened: Value = serde_json::from_slice(&fs::read(out.join("Tape.json"))?)?;
            assert_eq!(&reopened["settings"], expected);
        }
        Ok(())
    }

    #[test]
    fn audio_requires_a_pair_and_bounds_levels_and_drift() {
        let valid = |s: &Value| settings_ok(s, [&Value::Null; 2]);
        let mut s = settings();
        s["experiment"] = Value::Null;
        let a = json!({"sampleRate":8000,"frames":4001,"binFrames":4000,
            "channels":[[[-16,16,16],[0,0,0]],[[-0.75,0.25,0.4],[-1,1,0.5]]]});
        let b = json!({"sampleRate":192000,"frames":1,"binFrames":JS_INT,
            "channels":[[[0,0,0]]]});
        let drift = json!([0, -2_000_000, 2_000_000]);
        let expected = summary(s.clone());
        s["audio"] = json!({"decks":[a,b],"driftUs":drift});
        assert!(valid(&s));
        assert_eq!(summary(s.clone()), expected);
        s["audio"]["driftUs"] = json!([null, 0, 15]);
        assert!(valid(&s));
        for (pointer, values) in [
            ("/preview/pairs", json!([[]])),
            ("/preview/seek", json!([true])),
            ("/preview/partial", json!([[true, false], [false, true]])),
            ("/audio", json!([null,{},{"decks":[a,b]},{"driftUs":[]} ])),
            (
                "/audio/decks",
                json!([null, [], [a], [a, b, null], [null, b], [a, null]]),
            ),
            (
                "/audio/decks/0/sampleRate",
                json!([7999, 192001, 8000.5, "8000"]),
            ),
            (
                "/audio/decks/0/frames",
                json!([0, 4000, 4001.5, JS_INT + 1]),
            ),
            ("/audio/decks/1/binFrames", json!([0, 1.5, JS_INT + 1])),
            (
                "/audio/decks/1/channels",
                json!([null, [], [[]], [[[0, 0, 0]], [[0, 0, 0]], [[0, 0, 0]]]]),
            ),
            ("/audio/decks/0/channels/1", json!([null, [], [[0, 0, 0]]])),
            (
                "/audio/decks/0/channels/0/0",
                json!([
                    null,
                    [],
                    [0, 0],
                    [0, 0, 0, 0],
                    [null, 0, 0],
                    [0, "1", 0],
                    [0, 0, false],
                    [1, 0, 0],
                    [-16.1, 0, 0],
                    [0, 16.1, 0],
                    [0, 0, -0.1],
                    [-16, 16, 16.00001],
                    [0, 0, 1.1e-9],
                    [-0.5, 0.2, 0.500000502]
                ]),
            ),
            (
                "/audio/driftUs",
                json!([
                    null,
                    {},
                    [null, null],
                    [0, null],
                    [0, 1, 2, 3],
                    [1, 0],
                    [null, -1, 0],
                    [0, -2000001],
                    [0, 2000001],
                    [0, 1, 0.5],
                    [0, 1, "1"],
                    [0, 1, false]
                ]),
            ),
        ] {
            for value in values.as_array().unwrap() {
                let mut bad = s.clone();
                *bad.pointer_mut(pointer).unwrap() = value.clone();
                assert!(!valid(&bad), "{pointer} {value}");
            }
        }
        for (pointer, key) in [("/audio", "envelope"), ("/audio/decks/0", "samples")] {
            let mut bad = s.clone();
            bad.pointer_mut(pointer).unwrap()[key] = json!([0]);
            assert!(!valid(&bad));
        }
        for bin in [
            json!([0, 0, 1e-9]),
            json!([-0.5, 0.2, 0.5000005005]),
            json!([-0.2, 0.5, 0.5000005005]),
        ] {
            s["audio"]["decks"][0]["channels"][0][0] = bin;
            assert!(valid(&s));
        }
        s["audio"]["driftUs"] = json!([]);
        s["preview"]["seek"] = json!(true);
        s["preview"]["partial"][1] = json!(true);
        for decks in [json!([null, b]), json!([a, null])] {
            s["audio"]["decks"] = decks;
            assert!(valid(&s));
        }
        s["audio"]["decks"] = json!([null, null]);
        assert!(!valid(&s));
    }

    #[test]
    fn audio_caps_long_reports() {
        let deck = json!({"sampleRate":48000,"frames":JS_INT,"binFrames":JS_INT.div_ceil(160),
            "channels":[vec![[0,0,0];160]]});
        let mut s = settings();
        s["audio"] = json!({"decks":[deck,deck],"driftUs":vec![0;21_000]});
        assert!(settings_ok(&s, [&Value::Null; 2]));
        s["audio"]["driftUs"]
            .as_array_mut()
            .unwrap()
            .push(Value::Null);
        assert!(!settings_ok(&s, [&Value::Null; 2]));
        s["audio"]["driftUs"] = json!([]);
        s["audio"]["decks"][0]["binFrames"] = json!(JS_INT.div_ceil(161));
        s["audio"]["decks"][0]["channels"][0]
            .as_array_mut()
            .unwrap()
            .push(json!([0, 0, 0]));
        assert!(!settings_ok(&s, [&Value::Null; 2]));
    }

    #[test]
    fn readings_and_ratings_require_a_paired_preview() {
        let a = json!({"sha256":"a".repeat(64)});
        let b = json!({"sha256":"b".repeat(64)});
        let media = [&a, &b];
        let valid = |s: &Value| settings_ok(s, media);
        let readings = json!([[0, 0], [64, 65025], [5, 3.25]]);
        let ratings = json!([
            {"type":"overall","score":5,"pair":null},
            {"type":"detail","score":1,"pair":1},
            {"type":"motion","score":4,"pair":3},
            {"type":"banding","score":2,"pair":2},
            {"type":"audio","score":5,"pair":null},
            {"type":"sync","score":3,"pair":3}
        ]);
        for (key, rows) in [("readings", &readings), ("ratings", &ratings)] {
            let mut s = settings();
            s[key] = rows.clone();
            assert!(valid(&s));
            s["experiment"] = Value::Null;
            s["preview"]["pairs"] = json!([]);
            assert!(!valid(&s));
            let mut graph = graph_settings(media);
            graph["experiment"] = Value::Null;
            graph["preview"] = Value::Null;
            assert!(valid(&graph));
            graph[key] = rows.clone();
            assert!(!valid(&graph));
        }
        let mut s = settings();
        s["readings"] = readings;
        s["ratings"] = ratings;
        s["selection"] = json!({"previewPair":1});
        assert!(valid(&s));
        assert_eq!(summary(s.clone()), summary(settings()));
        for (pointer, bad_values) in [
            ("/readings", json!([null, {}, [], [[1, 2]]])),
            ("/readings/0", json!([null, {}, [0], [0, 1, 2]])),
            ("/readings/0/0", json!([null, "0", false, -1, 1.5, 65])),
            ("/readings/0/1", json!([null, "1", false, -0.1, 65025.1])),
            ("/ratings", json!([null, {}, []])),
            (
                "/ratings/0",
                json!([null,[],{"type":"overall","score":1},
                {"type":"overall","score":1,"other":null},
                {"type":"overall","score":1,"pair":null,"other":1}]),
            ),
            ("/ratings/0/type", json!([null, 3, "", "Overall", "other"])),
            ("/ratings/0/score", json!([null, "1", true, 0, 1.5, 6])),
            ("/ratings/0/pair", json!(["1", false, -1, 0, 1.5, 4])),
        ] {
            for bad in bad_values.as_array().unwrap() {
                let mut invalid = s.clone();
                *invalid.pointer_mut(pointer).unwrap() = bad.clone();
                assert!(!valid(&invalid), "{pointer} {bad}");
            }
        }
        let rating = s["ratings"][0].clone();
        s["ratings"] = Value::Array(vec![rating.clone(); 128]);
        assert!(valid(&s));
        s["ratings"].as_array_mut().unwrap().push(rating);
        assert!(!valid(&s));
    }

    #[test]
    fn selection_is_scoped_to_the_saved_preview_and_graph() {
        let a = json!({"sha256":"a".repeat(64)});
        let b = json!({"sha256":"b".repeat(64)});
        let media = [&a, &b];
        let mut s = graph_settings(media);
        let expected = summary(s.clone());
        for selection in [
            json!({"previewPair":0}),
            json!({"gapStep":2,"quality":{"row":0,"metric":"neg"}}),
            json!({"quality":{"row":0,"metric":"neg"}}),
            json!({"previewPair":2,"quality":{"row":1,"metric":"integer_motion3"}}),
        ] {
            s["selection"] = selection;
            assert!(settings_ok(&s, media));
            assert_eq!(summary(s.clone()), expected);
        }
        for selection in [
            Value::Null,
            json!([]),
            json!({}),
            json!({"previewPair":0,"extra":true}),
            json!({"previewPair":null,"quality":{"row":0,"metric":"v1"}}),
            json!({"previewPair":-1}),
            json!({"previewPair":0.5}),
            json!({"previewPair":"0"}),
            json!({"previewPair":true}),
            json!({"previewPair":3}),
            json!({"previewPair":0,"quality":null}),
            json!({"previewPair":1,"gapStep":2}),
            json!({"gapStep":2,"quality":{"row":2,"metric":"neg"}}),
            json!({"gapStep":null}),
            json!({"gapStep":-1}),
            json!({"gapStep":2.5}),
            json!({"gapStep":"2"}),
            json!({"gapStep":true}),
            json!({"gapStep":u64::MAX}),
            json!({"quality":[]}),
            json!({"quality":{"row":0}}),
            json!({"quality":{"metric":"neg"}}),
            json!({"quality":{"row":0,"metric":"neg","extra":1}}),
            json!({"quality":{"row":null,"metric":"neg"}}),
            json!({"quality":{"row":-1,"metric":"neg"}}),
            json!({"quality":{"row":1.5,"metric":"neg"}}),
            json!({"quality":{"row":"1","metric":"neg"}}),
            json!({"quality":{"row":2,"metric":"neg"}}),
            json!({"quality":{"row":0,"metric":null}}),
            json!({"quality":{"row":0,"metric":1}}),
            json!({"quality":{"row":0,"metric":"NEG"}}),
            json!({"quality":{"row":0,"metric":"integer_adm2"}}),
        ] {
            s["selection"] = selection;
            assert!(!settings_ok(&s, media), "{}", s["selection"]);
        }
        s["selection"] = json!({"quality":{"row":1,"metric":"v1"}});
        s.as_object_mut().unwrap().remove("vmaf_graph");
        assert!(!settings_ok(&s, media));
        s["selection"] = json!({"previewPair":0});
        s["experiment"] = Value::Null;
        s["preview"]["pairs"] = json!([]);
        assert!(!settings_ok(&s, media));
        s["selection"] = json!({"gapStep":3});
        assert!(settings_ok(&s, media));
        s["selection"] = json!({"gapStep":4});
        assert!(!settings_ok(&s, media));
        s["selection"] = json!({"gapStep":0});
        s["preview"] = Value::Null;
        assert!(!settings_ok(&s, media));
    }

    #[test]
    fn gap_steps_walk_both_sides_between_confirmed_pairs() {
        let valid = |s: &Value| settings_ok(s, [&Value::Null; 2]);
        let mut s = settings();
        s["experiment"] = Value::Null;
        s["preview"]["timesUs"] = json!([[0, 1, 2, 3, 4, 5, 6], [0, 1, 2, 3, 4, 5, 6, 7]]);
        s["preview"]["pairs"] = json!([[0, 2], [4, 3], [5, 5]]);
        // Two leading B pictures, three A pictures, one B picture,
        // then two tail steps, one of which has both sides visible.
        for step in 0..=11 {
            s["selection"] = json!({"gapStep":step});
            assert_eq!(valid(&s), !matches!(step, 2 | 6 | 8 | 11), "step {step}");
        }
        s["selection"] = json!({"gapStep":0});
        s["preview"]["pairs"] = json!([[0, 0], [1, 1], [2, 2]]);
        assert!(!valid(&s));
        s["preview"]["pairs"] = json!([]);
        s["preview"]["timesUs"][0] = json!([]);
        assert!(!valid(&s));
    }

    #[test]
    fn likely_hints_require_complete_aligned_clocks_and_two_unscored_neighbors() {
        let valid = |s: &Value| settings_ok(s, [&Value::Null; 2]);
        let mut s = settings();
        s["experiment"] = Value::Null;
        s["startMs"] = json!([0, 0]);
        s["preview"]["timesUs"] = json!([
            [0, 10, 20, 30, 40, 50, 60, 70, 80],
            [2, 8, 20, 30, 40, 50, 60, 70, 80]
        ]);
        s["preview"]["pairs"] = json!([[0, 0], [3, 3], [6, 6], [7, 7]]);
        let plain = summary(s.clone());
        s["likely"] = json!({"reason":"similar-neighbors","starts":[4]});
        assert!(valid(&s)); // An eligible hole need not be marked.
        s["likely"]["starts"] = json!([1, 4]);
        assert!(valid(&s));
        assert_eq!(summary(s.clone()), plain);
        assert_eq!(preview_pairs(&s), 4);
        for (pointer, values) in [
            (
                "/likely",
                json!([null,{},{"reason":"similar-neighbors","starts":[1],"score":1}]),
            ),
            ("/likely/reason", json!([null, "match"])),
            (
                "/likely/starts",
                json!([
                    null,
                    1,
                    [],
                    [0],
                    [1, 1],
                    [4, 1],
                    [2],
                    [7],
                    [8],
                    [-1],
                    [1.5],
                    ["1"],
                    [true],
                    [u64::MAX]
                ]),
            ),
            ("/preview/seek", json!([true])),
            ("/preview/partial", json!([[false, true], [true, false]])),
            ("/preview/skipped", json!([[false, true], [true, false]])),
            ("/preview/truncated", json!([[false, true], [true, false]])),
            ("/preview/timesUs/1/8", json!([77, 83])),
            (
                "/preview/timesUs/1",
                json!([[0, 10, 20, 30, 40, 50, 60, 70]]),
            ),
            (
                "/preview/pairs",
                json!([
                    [],
                    [[3, 3], [6, 6]],
                    [[0, 0], [3, 3]],
                    [[0, 0], [3, 3], [6, 6], [7, 8]],
                    [[0, 0], [1, 1], [3, 3], [6, 6]],
                    [[0, 0], [4, 4], [6, 6]]
                ]),
            ),
        ] {
            for value in values.as_array().unwrap() {
                let mut bad = s.clone();
                *bad.pointer_mut(pointer).unwrap() = value.clone();
                assert!(!valid(&bad), "{pointer} {value}");
            }
        }
        for (key, value) in [
            ("run", json!({})),
            ("readings", json!([[0, 0], [0, 0], [0, 0], [0, 0], [0, 0]])),
            ("ratings", json!([{"type":"motion","score":4,"pair":5}])),
            ("selection", json!({"previewPair":4})),
        ] {
            let mut bad = s.clone();
            bad[key] = value;
            assert!(!valid(&bad), "{key}");
        }
    }

    #[test]
    fn vmaf_graph_preserves_sparse_rows_without_changing_summary() -> Result<()> {
        let tmp = tempdir()?;
        let base = sample(tmp.path())?;
        let id = base["id"].as_str().unwrap();
        let root = tmp.path().join("shelf");
        let source = tmp.path().join("source");
        open_pair(&root, id, "VB01", &source)?;
        let path = source.join("Tape.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&path)?)?;
        let media = [&doc["decks"][0], &doc["decks"][1]];
        let mut s = graph_settings(media);
        s["preview"] = Value::Null;
        s["experiment"] = Value::Null;
        let mut score_only = s.clone();
        score_only.as_object_mut().unwrap().remove("vmaf_graph");
        let expected = summary(score_only);
        assert!(settings_ok(&s, media));
        assert_eq!(summary(s.clone()), expected);
        let mut lone = settings();
        lone["vmaf_graph"] = s["vmaf_graph"].clone();
        assert!(!settings_ok(&lone, media));
        let mut core = s.clone();
        core["vmaf_graph"]["columns"]
            .as_array_mut()
            .unwrap()
            .truncate(10);
        for row in core["vmaf_graph"]["rows"].as_array_mut().unwrap() {
            row.as_array_mut().unwrap().truncate(13);
        }
        assert!(settings_ok(&core, media));
        for (pointer, replacement) in [
            ("/vmaf_graph", Value::Null),
            ("/vmaf_graph/schema", json!("unknown")),
            ("/vmaf_graph/columns/2", json!("neg")),
            ("/vmaf_graph/columns/10", json!("integer_motion3")),
            ("/vmaf_graph/columns/11", json!("integer_adm2")),
            ("/vmaf_graph/columns/11", json!("extra")),
            ("/vmaf_graph/rows", json!([])),
            ("/vmaf_graph/rows/1", json!([0, 1, 2])),
            ("/vmaf_graph/rows/1/0", json!(0)),
            ("/vmaf_graph/rows/1/1", json!(1)),
            ("/vmaf_graph/rows/1/0", json!(4)),
            ("/vmaf_graph/rows/1/1", json!(5)),
            ("/vmaf_graph/rows/1/0", json!(1.5)),
            ("/vmaf_graph/rows/1/2", json!(65)),
            ("/vmaf_graph/rows/1/2", json!(-1)),
            ("/vmaf_graph/rows/0/3", json!(-0.0001)),
            ("/vmaf_graph/rows/0/5", json!(100.0001)),
            ("/vmaf_graph/rows/1/6", json!("39")),
            ("/vmaf_graph/rows/1/14", json!(10001)),
            ("/vmaf_graph/rows/0/13", json!(-10001)),
            ("/vmaf/mean_milli/neg", json!(0)),
            ("/vmaf/mean_milli/v1", json!(93001)),
            ("/vmaf/mean_milli/legacy", json!(99999)),
        ] {
            let mut bad = s.clone();
            *bad.pointer_mut(pointer).unwrap() = replacement;
            assert!(!settings_ok(&bad, media), "{pointer}");
        }
        let mut extra = s.clone();
        extra["vmaf_graph"]["url"] = json!("extra");
        assert!(!settings_ok(&extra, media));

        doc["settings"] = s.clone();
        fs::write(path, serde_json::to_vec(&doc)?)?;
        let saved = record(&root, id, "VB01", &source)?;
        let next = saved["id"].as_str().unwrap();
        assert_eq!(reviews(&root, next, "VB01")?[0]["summary"], expected);
        let out = tmp.path().join("restored");
        open_pair(&root, next, "VB01", &out)?;
        let restored: Value = serde_json::from_slice(&fs::read(out.join("Tape.json"))?)?;
        assert_eq!(restored["settings"], s);
        Ok(())
    }

    #[test]
    fn vmaf_requires_exact_models_versions_bounds_and_signal() {
        let a = json!({"sha256":"a".repeat(64)});
        let b = json!({"sha256":"b".repeat(64)});
        let valid = |v: &Value| valid_vmaf(v, [&a, &b]);
        let mut v = json!({
            "schema":"videobench.vmaf.v1", "scope":"full-files",
            "engine":"videobench-mac-vmaf/2", "version":"3.2.1", "player":"0.5.10",
            "source_sha256":[a["sha256"], b["sha256"]],
            "models":{"neg":"vmaf_v0.6.1neg","v1":"vmaf_v1.0.16_3d0h","legacy":"vmaf_v0.6.1"},
            "mean_milli":{"neg":0,"v1":94600,"legacy":100000}, "counts":[4096,47],
            "scored":47,"target":[360,640],"signal":"bt709","assumed709":[true,false],
            "kernel":"lanczos","format":"yuv444p12le"
        });
        assert!(valid(&v)); // Portrait at the exact frame-pixel cap.
        let mut only = settings();
        only["vmaf"] = v.clone();
        assert!(settings_ok(&only, [&a, &b]));
        only["preview"] = Value::Null;
        assert!(!settings_ok(&only, [&a, &b])); // Experiment depends on a measured pair.
        only["experiment"] = Value::Null;
        assert!(settings_ok(&only, [&a, &b]));
        assert_eq!(preview_pairs(&only), 0);
        let info = summary(only.clone());
        assert!(info["samples"].is_null());
        assert_eq!(info["vmaf"]["scored"], 47);
        assert!(!settings_ok(&only, [&b, &a]));
        only.as_object_mut().unwrap().remove("preview");
        assert!(settings_ok(&only, [&a, &b]));
        only.as_object_mut().unwrap().remove("vmaf");
        assert!(!settings_ok(&only, [&a, &b]));
        for key in v.as_object().unwrap().keys() {
            let mut without = v.clone();
            without.as_object_mut().unwrap().remove(key);
            assert!(!valid(&without), "{key}");
            without["unknown"] = json!(0);
            assert!(!valid(&without), "{key}");
        }
        for (key, value) in [
            ("schema", json!("videobench.vmaf.v2")),
            ("scope", json!("preview")),
            ("engine", json!("unknown")),
            ("version", json!("3.2.1+1234567")),
            ("version", json!("3.2")),
            ("version", json!("3.2.10.1")),
            ("version", json!("3.2.1000")),
            ("player", json!("0.5.10+123456")),
            ("player", json!("0.5.10+ABCDEF0")),
            ("player", json!(format!("0.5.10+{}", "a".repeat(41)))),
            ("source_sha256", json!([b["sha256"], a["sha256"]])),
            ("source_sha256", json!([a["sha256"], "B".repeat(64)])),
            (
                "models",
                json!({"neg":"vmaf_v0.6.1neg","v1":"unknown","legacy":"vmaf_v0.6.1"}),
            ),
            ("mean_milli", json!({"neg":0,"v1":-1,"legacy":0})),
            ("mean_milli", json!({"neg":0,"v1":100001,"legacy":0})),
            ("mean_milli", json!({"neg":0,"v1":0.5,"legacy":0})),
            ("mean_milli", json!({"neg":0,"v1":0,"legacy":0,"extra":0})),
            ("counts", json!([4097, 47])),
            ("counts", json!([0, 47])),
            ("counts", json!([48, 47, 1])),
            ("scored", json!(48)),
            ("scored", json!(0)),
            ("scored", json!(true)),
            ("target", json!([180, 318])),
            ("target", json!([178, 320])),
            ("target", json!([181, 320])),
            ("target", json!([360, 642])),
            ("signal", json!("hlg-code-values")),
            ("signal", json!("pq")),
            ("assumed709", json!([true, 1])),
            ("kernel", json!("nearest")),
            ("format", json!("yuv444p16le")),
            ("program", json!(1)),
            ("path", json!("private")),
        ] {
            let mut bad = v.clone();
            bad[key] = value;
            assert!(!valid(&bad), "{key}: {}", bad[key]);
        }
        let mut direct = v.clone();
        direct["kernel"] = json!("identity");
        direct["format"] = json!("yuv420p");
        direct["target"] = json!([1920, 1080]);
        direct["counts"] = json!([64, 47]);
        direct["assumed709"] = json!([false, false]);
        assert!(valid(&direct));
        for (key, value) in [
            ("engine", json!("videobench-web-vmaf/2")),
            ("target", json!([1080, 1920])),
            ("target", json!([1280, 720])),
            ("counts", json!([65, 47])),
            ("counts", json!([47, 65])),
            ("signal", json!("hlg-code-values")),
            ("assumed709", json!([true, false])),
            ("assumed709", json!([false, true])),
            ("format", json!("yuv420p10le")),
        ] {
            let mut bad = direct.clone();
            bad[key] = value;
            assert!(!valid(&bad), "identity {key}: {}", bad[key]);
        }
        v["engine"] = json!("videobench-web-vmaf/2");
        v["player"] = json!(format!("999.999.999+{}", "f".repeat(40)));
        v["signal"] = json!("hlg-code-values");
        v["assumed709"] = json!([false, false]);
        v["kernel"] = json!("bilinear");
        v["format"] = json!("yuv422p10le");
        v["counts"] = json!([47, 47]);
        v["target"] = json!([1920, 1080]);
        assert!(valid(&v));
        for target in [json!([1922, 1080]), json!([1082, 1920])] {
            v["target"] = target;
            assert!(!valid(&v));
        }
    }

    #[test]
    fn worker_recipes_match_their_own_encoder_and_readback() {
        for backend in ["videotoolbox", "nvenc", "qsv"] {
            for codec in ["h264", "hevc"] {
                let track = json!({"codec":codec,"width":640,"height":360});
                let v = json!({"codec":format!("{codec}_{backend}"),"preset":"default",
                    "bitrate_kbps":1200,"width":640,"height":360});
                assert!(variant_ok(&v, &track));
                let mut main10 = v.clone();
                main10["pixel_format"] = json!("yuv420p10le");
                assert_eq!(variant_ok(&main10, &track), codec == "hevc");
                for (key, value) in [
                    ("max_b_frames", json!(0)),
                    ("command", json!("ignored")),
                    ("pixel_format", json!("yuv422p")),
                    ("preset", json!("fast")),
                    ("width", json!(320)),
                    ("codec", json!("ffmpeg")),
                ] {
                    let mut bad = v.clone();
                    bad[key] = value;
                    assert!(!variant_ok(&bad, &track));
                }
                let mut quality = v.clone();
                quality.as_object_mut().unwrap().remove("bitrate_kbps");
                quality["crf"] = json!(23);
                assert!(!variant_ok(&quality, &track));
            }
        }
        let v =
            json!({"codec":"libsvtav1","crf":26,"preset":"medium","pixel_format":"yuv420p10le"});
        assert!(variant_ok(&v, &json!({"codec":"av1"})));
        assert!(!variant_ok(&v, &json!({"codec":"hevc"})));
        for (key, value) in [
            ("max_b_frames", json!(1)),
            ("preset", json!("slower")),
            ("pixel_format", json!("yuv444p")),
            ("width", json!(32)),
        ] {
            let mut bad = v.clone();
            bad["width"] = json!(320);
            bad["height"] = json!(180);
            bad[key] = value;
            assert!(!variant_ok(&bad, &Value::Null));
        }
    }

    #[test]
    fn refuse_extra_fields_and_invalid_pair_evidence() {
        for (key, value) in [
            ("url", json!("ignored")),
            ("timesUs", json!([[3, 1], [0]])),
            ("pairs", json!([[0, 0], [1, 0], [3, 2]])),
            ("pairs", json!([[4, 2]])),
            ("seek", json!(true)),
            ("partial", json!([true, false])),
        ] {
            let mut s = settings();
            s["preview"][key] = value;
            assert!(!settings_ok(&s, [&Value::Null; 2]), "{key}");
        }
        let mut unpaired = settings();
        unpaired.as_object_mut().unwrap().remove("experiment");
        unpaired["preview"]["pairs"] = json!([]);
        assert!(settings_ok(&unpaired, [&Value::Null; 2]));
        let mut v = json!({"crf":20,"preset":"fast","codec":"libx265","width":320,"height":240,
            "audio_kbps":128,"fps":"30000/1001","pixel_format":"yuv422p10le"});
        assert!(variant_ok(&v, &Value::Null));
        v["path"] = json!("ignored");
        assert!(!variant_ok(&v, &Value::Null));
    }
}
