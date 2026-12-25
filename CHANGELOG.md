# TapeDeck changes

## In development · Compare and repeat saved work

* Reopen a selected preview pair and full-file VMAF metric and row by review. Keep each revision’s preview readings and personal ratings separate.

* Keep full-file VMAF results with the exact pair of recordings, even if you skipped the preview. Compare scored counts and mean scores separately from preview coverage.
* Pick two reviews of the same encode in the local viewer. Compare sample coverage, time windows and capture warnings side by side.
* List saved measurements with `tapedeck reviews` and open a specific one with `--review` from a later tape revision.
* Use `tapedeck recipe` to export the checked master and one or all saved queue settings for another run.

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
