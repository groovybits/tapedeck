# TapeDeck in Perception Studio

[Suite roadmap](https://github.com/groovybits/videobench/blob/main/ROADMAP.md) · [Run TapeDeck](README.md) · [Test it](CONTRIBUTING.md)

## 0.2.3 · Save and reopen a verified comparison

- [x] Build the native Rust library, local playback server and WebAssembly title search.
- [x] Import and verify the master and all variants from one VideoBench queue export. Switch versions at the correct time for an excerpt.
- [x] Save and restore a verified tape using private MinIO or S3 storage. Resume incomplete saves.
- [x] Keep recipes, track receipts, numeric previews and review history alongside the verified media. [Reopen a selected comparison](docs/reviews.md) in VideoBench.
- [x] Recover a partially uploaded revision in isolated MinIO, verify every restored member and reopen all four variants after the source queue is gone.

## 0.3 · Connect the library and encoder workers

- [x] Show queue status, cancellation and recovery. Confirm that four variants from two workers survive a worker restart without duplicate results.
- [x] Connect the standalone library to the suite's web, desktop and container workflows. Keep existing storage intact.

## 0.4 · Frame review

Recheck the saved frame and gap positions against the fixed practical comparisons as the matcher improves. Keep presentation time separate from the alignment decision.

## 0.5 · Public readiness

Use the [native storage guide](docs/native-storage.md) to create a library, check the storage connection and restore the measured revision into a new location. Reopen the master, variants and saved review after a worker restart. Browser saves remain local to the profile unless explicitly exported.

## 0.6.0 · Resume an interrupted backup

TapeDeck checks the original part before each upload. When a recording has changed, verify the source before retrying. The [storage guide](docs/native-storage.md) covers recovery into a new library.

## 0.7.0 · Reproduce an experiment

In development, the local viewer compares two saved previews for a variant. Reopen either by ID or export a queue recipe for another run. Next connect the full measurement history to the player and the encoder controls.

Keep a versioned history of results per tape and variant. Record the source identity, settings, window and software version with scores, unpaired ranges, audio, transport readings, ratings and notes. Show which checks were skipped. Reopen results without repeating analysis. Save a new revision when the settings change.

## 0.8.0 · Broadcast and streaming exchange

Keep track of the selected program and its clocks, audio, captions and cues as it moves from MPEG-TS to HLS and back.

## 0.9.0 · Station rehearsal

Use the same tape IDs to rehearse a station schedule. Include timed starts, pre-rolls, commercial breaks, IDs, slates, live holds, return cues, a fallback for missing media and a record of what actually played. Check a recording of the rehearsal against the schedule before enabling live output.

## 1.0.0 · Install and recover

Verify a clean installation, an upgrade and a rollback with a populated library. Compare the media, settings and reviews after restoring from an independent backup. Follow the [Perception Studio release plan](https://ensomnia.net/lab/roadmap/#road-to-1-0).
