# TapeDeck release history

[GitHub releases](https://github.com/groovybits/tapedeck/releases) · [All suite releases](https://github.com/groovybits/videobench/releases)

Each entry identifies the source tag for its suite version. A suite release can reuse the same component. Older entries also cover source tags without standalone packages.

## suite-v1.1.0

**Keep AV1 and hardware settings with a reviewed encode**

Import a VideoBench queue with SVT-AV1, VideoToolbox, NVENC or Intel Quick Sync settings. Reopen the selected track and export its exact recipe, including HEVC Main 10. TapeDeck checks the encoder options and rejects conflicting codec or size reports. Check hardware support on the worker before replay.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v1.1.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v1.1.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v1.1.0)

## suite-v1.0.0

**Restore a reviewed comparison across versions**

Check the media, settings, ratings and measurements after restoring a saved revision. Use a separate backup for each revision you need to keep. Share a review through a new object path so an earlier link cannot open a replacement.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v1.0.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v1.0.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v1.0.0)

## suite-v0.9.0

**Keep the reviewed version with the export**

Reopen a measured pair from the VideoBench recording workflow. Compare the selected variant with its recipe, measurements and ratings. A private backup and a report shared with another person are separate actions.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.9.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.9.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.9.0)

## suite-v0.8.0

**Reopen a saved experiment**

Restore the master and its encodes in a separate library. Use the saved review to revisit a picture or gap and check the available measurements. Keep credentials and access decisions outside the media export.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.8.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.8.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.8.0)

## suite-v0.7.0

Perception Studio 0.7.0 pairs TapeDeck 0.7.0 with VideoBench 0.7.0.

Compare saved reviews of the same encode and reopen a selected pair or gap. After restoring both tapes, verify the queue master against the reviewed program copy. Keep source links and outlet decisions separately. A local eligibility check does not publish content or control playback.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.7.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.7.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.7.0)

## suite-v0.6.0

Suite 0.6.0 used TapeDeck 0.6.0.

TapeDeck checked each part against the verified recording before upload. An interrupted backup could resume with the same tape ID and prefix when the original content was intact. A changed part stopped the transfer.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.6.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.6.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.6.0)

## suite-v0.5.0

Suite 0.5.0 used TapeDeck 0.5.0.

TapeDeck added storage setup and connection checks for measured reviews. Users could retain the revision ID and storage prefix, then restore into a separate folder and verify every member before opening a variant.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.5.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.5.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.5.0)

## suite-v0.4.0

Suite 0.4.0 used the same TapeDeck 0.3.0 source as suite 0.3.0.

VideoBench added direct navigation to the next gap and controls for stepping through preview pairs. TapeDeck retained the existing worker export and library workflow.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.4.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.4.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.4.0)

## suite-v0.3.0

Suite 0.3.0 used TapeDeck 0.3.0.

TapeDeck could import a complete worker export as a portable library copy. The recorded program and its variants stayed together. Browser and Mac review positions remained on the device, and the library format stayed the same.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.3.0) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.3.0/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.3.0)

## suite-v0.2.3

Suite 0.2.3 used TapeDeck 0.2.3.

The native Rust library imported a master and up to 16 variants. It verified worker exports and retained cues, encoder settings, review data and capture warnings. A verified recording could be saved to MinIO or S3 and restored.

[Suite release](https://github.com/groovybits/videobench/releases/tag/suite-v0.2.3) · [Source versions](https://github.com/groovybits/videobench/blob/suite-v0.2.3/suite.json) · [Tagged source](https://github.com/groovybits/tapedeck/tree/suite-v0.2.3)
