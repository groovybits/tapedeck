# TapeDeck · Perception Studio

[Perceptual Studio manuals](https://ensomnia.net/lab/manuals/) · [Architecture, runbooks and documentation source](https://github.com/groovybits/videobench/tree/main/docs/studio)

TapeDeck keeps a master recording, its encodes and their reviews together in a private library on your Mac or Linux computer. Switch between versions as you watch, then reopen the exact pair you measured in [VideoBench](https://ensomnia.net/lab/videobench/).

[Start a library](#start-a-library) · [Import an experiment](#bring-in-a-videobench-experiment) · [Back up a tape](docs/native-storage.md) · [Command reference](docs/workflows.md#command-reference) · [Credits & contributions](https://ensomnia.net/lab/credits/)

**Perception Studio 0.7.0 release candidate** · [Candidate changes](CHANGELOG.md) · [Previous 0.6.0 source](https://github.com/groovybits/tapedeck/tree/e95665bc4b04d2713380335153d8f9d552b4b145)

Compare two saved reviews, return to a [picture, transport or VMAF graph](docs/reviews.md#picture-and-transport-graphs), or repeat a recipe. [Recover a program and two encodes](docs/recover-program.md) to check which recording each one used and what the operator approved for each outlet.

**[Try the live player](https://ensomnia.net/lab/videobench/)** · Start with **Test Signals → Quick test card → Run reel**. For your own clips, use **TapeDeck** to keep the decks together. The browser shelf and the Rust library are separate stores.

## One tape, two encodes

```mermaid
flowchart LR
    A["A · Master"] -->|Pair with| B1["B1 · Small encode"]
    A -->|Pair with| B2["B2 · Large encode"]
    B1 -->|Analyze in VideoBench| R1["VB01 reviews"]
    B2 -->|Analyze in VideoBench| R2["VB02 reviews"]
```

Each review belongs to one master and one encode. Recording a new review gives the tape a new ID. You can still open the previous revision by its original ID.

## Start a library

From this checkout, use a current stable Rust toolchain and three clips your browser can play. Substitute your own file paths or [generate short sample clips](docs/workflows.md#make-sample-clips). Choose a fresh library folder with room for a copy of each file.

```sh
cargo build --locked
td="$PWD/target/debug/tapedeck"
"$td" setup ./library
"$td" add ./library "Sunset test" ./master.mp4 ./small.mp4 ./large.mp4
```

Copy the 64-character `id` from the output into `ID` below. Keep it separately so you can verify the tape again later.

```sh
ID='paste-the-tape-id-here'
"$td" verify ./library "$ID" && "$td" serve ./library
```

1. **Check the ID.** A successful `verify` prints the manifest with the same ID after checking file sizes and SHA-256 digests.
2. **Watch the second encode.** Open [the local viewer](http://127.0.0.1:8787/), select **Sunset test**, play **A Master** and choose **B2 · VB02.mp4**.
3. **Switch between A and B.** TapeDeck keeps your place by elapsed time where possible. Use VideoBench for frame alignment.

Press **Control-C** to stop the viewer. To return later, run `"$td" list ./library` and `"$td" serve ./library` in the same shell. Skip `setup` for an existing library.

## Bring in a VideoBench experiment

Already ran a batch? [Import the queue export](docs/workflows.md#import-a-queue) in place of `add` to keep the encoder settings, worker reports and timing. If the excerpt starts seven seconds into the master, switching to B there takes you to the beginning of the encode.

## Reopen a measured comparison

[Open the pair in VideoBench and record a review](docs/workflows.md#measure-and-record-a-pair). The second encode above is `VB02`. Export the new revision to recover the clips, cues and saved measurements without running analysis again.

### Save from browser VideoBench

The browser shelf stays in that profile. [Save or transfer a browser review](docs/workflows.md#save-from-browser-videobench) before clearing browser storage or closing a private session.

To share a result, [export a report, collect ratings or post steps to repeat the test](https://github.com/groovybits/videobench/blob/main/SHARING.md). Pass the file directly or use a restricted link from your own storage. Keep the tape library and its backups private.

### Compare saved reviews

In the local viewer, open a revision with two reviews of the same encode. Expand its details below the player and choose **Selected review** and **Compare with**. Check the time windows and capture warnings first. Pair counts describe sample coverage. [See how to reopen either result](docs/workflows.md#compare-saved-reviews).

### Rerun a recipe

[Export a queue recipe](docs/workflows.md#rerun-a-recipe) for one encode or the whole batch. TapeDeck supplies the checked master and settings. Start the next run in VideoBench and keep its results separately.

## Check a program after restore

Keep the review of the original program copy on a source tape. Use that exact copy as your queue master. Each encode keeps its own measurements and [outlet decision](docs/rights.md). A source link verifies that the master matches the reviewed copy, even after restoring the two tapes into different libraries.

**Back up the decision and link folders separately.** Keep their IDs in a trusted record. The [recovery guide](docs/recover-program.md) covers the order of operations. TapeDeck can check whether an operator approved a particular outlet. It does not publish or control viewer access.

## Use a container

[Build with Docker or Podman](docs/workflows.md#use-a-container) for command-line access. For playback on macOS, run the viewer natively.

## Scope

TapeDeck copies up to 16 encodes per master without transcoding. It works offline after the build. The viewer is read-only and local. Only explicit `save` or `backup` commands send recordings to [private MinIO or S3 storage](docs/native-storage.md). Public HLS delivery is separate. Existing libraries and browser saves stay in place.

**For 1.0**, we aim to verify that the same recordings, settings and reviews reopen after a clean install, an upgrade, a rollback and a restore from an independent backup. [TapeDeck roadmap](ROADMAP.md) · [Suite roadmap](https://github.com/groovybits/videobench/blob/main/ROADMAP.md)

[Review format](docs/reviews.md) · [Changes](CHANGELOG.md) · [Tests and WebAssembly build](CONTRIBUTING.md) · [Privacy and security](SECURITY.md) · [MIT license](LICENSE)

## Get involved

[Ask a question](https://github.com/groovybits/videobench/discussions/categories/q-a) · [Read the wiki](https://github.com/groovybits/tapedeck/wiki) · [Report a bug](https://github.com/groovybits/tapedeck/issues/new/choose)

We welcome feedback on the first library setup, restoring a tape and switching reviews. [Help improve TapeDeck](CONTRIBUTING.md) using generated clips and a scratch library.
