# TapeDeck changes

## 0.3.0-dev · Native library

* Import a master and up to 16 variants, list tapes and verify every stored byte with the Rust CLI.
* Search by title with the same Rust function on the command line and in the browser via WebAssembly. Compare renditions at the same playback time.
* Save and restore one verified recording with the [MinIO and S3 client](docs/native-storage.md). Interrupted saves can resume without replacing objects.
* [Run the checks](CONTRIBUTING.md) for local storage, browser playback, isolation, ranges and failed writes.
* Verify a complete VideoBench export before creating a tape. Preserve variant order, master cue, excerpt duration and queue and sweep digests.
* Read isolated development MinIO credentials from mounted files. Stop before startup if either input is absent or malformed.

[Source history](https://github.com/groovybits/tapedeck/commits/main/)
