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

Verify installation, backup, restore and upgrades on a clean library and an existing one. Document access and recovery before distributing the suite.
