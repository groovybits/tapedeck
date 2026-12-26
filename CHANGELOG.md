# TapeDeck changes

## 1.1.0 · Keep AV1 and hardware settings with a reviewed encode

Import a VideoBench queue with SVT-AV1, VideoToolbox, NVENC or Intel Quick Sync settings. Reopen the selected track and export its exact recipe, including HEVC Main 10. TapeDeck checks the encoder options and rejects conflicting codec or size reports. Check hardware support on the worker before replay.

## 1.0.0 · Restore a reviewed comparison across versions

Check the media, settings, ratings and measurements after restoring a saved revision. Use a separate backup for each revision you need to keep. Share a review through a new object path so an earlier link cannot open a replacement.

## 0.9.0 · Keep the reviewed version with the export

Reopen a measured pair from the VideoBench recording workflow. Compare the selected variant with its recipe, measurements and ratings. A private backup and a report shared with another person are separate actions.

## 0.8.0 · Reopen a saved experiment

Restore the master and its encodes in a separate library. Use the saved review to revisit a picture or gap and check the available measurements. Keep credentials and access decisions outside the media export.

## 0.7.0 release candidate · Compare, repeat and recover a review

* Compare two saved reviews of the same encode. Check the time windows, unpaired samples and capture warnings, then reopen either result by review ID.
* Keep the selected pair or gap, picture readings, ratings, audio levels and available drift measurements with that review. Reopen full-file VMAF graphs and metric selections independently of the preview.
* Save the selected program, video PID and available audio PID with the original transport packet graph. [Link a reviewed program copy to each queue rendition](docs/recover-program.md) and verify the link after restoring both tapes.
* Use `tapedeck recipe` to export the verified master with one or all queue settings. A new encode starts with its own review history.
* [Record a private decision](docs/rights.md) for broadcast, live streaming, catch-up and on-demand viewing. Drafts and unlisted outlets fail the eligibility check. Keep exported decisions and source links separately from the tape backup. These checks do not publish or restrict playback.

## 0.6.0 · Resume interrupted backups

* Check each part against the verified recording before uploading it. If a local edit changes a part during transfer, TapeDeck stops before that part can block a later retry.
* Keep the same tape ID and prefix when retrying an interrupted upload of the original recording. For a conflict left by an earlier build, [verify the local tape and choose a fresh prefix](docs/native-storage.md#integrity-and-recovery).

## 0.5.0 · Back up a measured review

* Use [the private library guide](docs/native-storage.md) to reserve a fresh library, check a MinIO bucket with a small marker and verify a round trip in a separate folder.
* Keep the latest measured revision ID with the storage prefix. The restore checks every member before opening the selected variant.
* Keep existing folders intact. A failed backup reports where to retry and how to resume interrupted transfers.

## 0.3.0 · From a recorded program to a saved experiment

* Follow [one worked example](https://github.com/groovybits/videobench/blob/main/INSTALL.md#test-a-recorded-program-on-two-workers) from a transport stream through a four-variant sweep to a verified tape.
* Open the complete worker export in VideoBench or import it with the Rust CLI for a portable library copy. Browser and Mac review positions stay on the device. The library format is unchanged.
* [Repeat the recovery check](https://github.com/groovybits/videobench/blob/main/tools/VARIANT-QUEUE.md#reproduce-a-worker-interruption) with two containers and a generated master.

## 0.2.3 · Native library

* [Reopen a saved comparison](docs/reviews.md) with its cues, matched sample indices, unpaired sample times and capture warnings. Keep earlier revisions intact.
* Retain the full encoder recipe and per-variant readbacks. View the selected recording’s settings, worker attempts and review counts.
* Check each report during verification, private save and restore. Reuse an interrupted upload only after verifying identical content.

* Import a master and up to 16 variants, list tapes and verify every stored byte with the Rust CLI.
* Search by title with the same Rust function on the command line and in the browser via WebAssembly. Compare renditions at the same playback time.
* Save and restore one verified recording with the [MinIO and S3 client](docs/native-storage.md). Interrupted saves can resume without replacing objects.
* [Run the checks](CONTRIBUTING.md) for local storage, browser playback, isolation, ranges and failed writes.
* Verify a complete VideoBench export before creating a tape. Preserve variant order, master cue, excerpt duration and queue and sweep digests.
* Read isolated development MinIO credentials from mounted files. Stop before startup if either input is absent or malformed.

[Source history](https://github.com/groovybits/tapedeck/commits/main/)
