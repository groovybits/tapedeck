# VideoBench experiment exchange

A tape ID identifies an immutable manifest. Its SHA-256 covers the title, original and variant digests, recipe, worker readbacks and review index. The review index pins each report by digest and length. Keep that ID separately. Anyone with write access can create a different report and a new ID. A hash alone cannot certify who ran a measurement.

## From a queue to a tape

[Import the complete batch](../README.md#bring-in-a-videobench-experiment) using the separately retained export pin. Each track has an ID in source order, size and SHA-256. The queue also carries the original sweep, master offset and duration. Where supplied, track receipts retain the codec, dimensions, picture count, worker manifest digest, elapsed milliseconds and number of attempts. TapeDeck accepts the declarative fields in a VideoBench sweep. It never executes settings or follows a manifest-provided path. Older tapes without recipes reopen with their existing cues. Manually added tapes have no encoder recipe.

## What opens in VideoBench

The [open command](../README.md#reopen-a-measured-comparison) creates a new private folder atomically. It writes four regular files. Choose a location with enough free space for the master and selected rendition. Keep the entire folder together.

| Member | Contents |
| --- | --- |
| `A.mp4` | Verified master, including any material before the encoded excerpt |
| `B.mp4` | Verified selected encode |
| `Tape.json` | VideoBench A/B manifest, deck SHA-256 and sizes, start milliseconds, optional length and latest recorded preview for this track |
| `Review.json` | `ensomnia.review.v1` receipt with the source tape ID, selected variant ID, SHA-256 of the exact Tape.json bytes, recipe, all track readbacks and review history |

The actual extensions follow the library files. The supported set is MP4, MOV and WebM. The browser pair reader has a 256 MiB limit per recording. The manifest uses the existing VideoBench `groovy-tape/1` interchange format. No background service or upload is needed.

## Which evidence survives

Record takes a saved, measured A/B folder. It rehashes both clips and compares their lengths and hashes against the selected library members. It keeps only the validated settings and numeric preview. It rejects inconsistent deck order, a different recording, invalid sample indices or a missing preview. It retains both ordered arrays of microsecond timestamps and the index pairs into those arrays. A timestamp absent from a pair stays unpaired. This alone cannot tell whether a picture was lost on the network. The seek, skipped, partial and truncated flags remain part of the record. A two-rate experiment, if present, retains its selected pair, rates, distance and measured error.

The new revision includes the complete recordings, previous reviews, new review and parent ID. Select the new ID to reopen the latest result. Each variant retains a separate last review. The prior revision is unchanged. A revision supports up to 64 reviews, each with up to 16,000 samples per side and 16,000 ordered pairs. The A/B manifest is limited to 4 MiB. The library index and exchange receipt each fit within 64 KiB.

The read-only local viewer shows summary counts and recipe details. It never serves the numeric report files through the media endpoint. Run `tapedeck verify` for full integrity checks and [save a private copy](native-storage.md) to keep a revision off the local disk. A remote save of one revision includes its declared reports and recording bytes. Keep separate backups of any previous revision IDs you plan to reopen independently.

[Reproduce the integration test](../CONTRIBUTING.md#check-the-videobench-exchange)
