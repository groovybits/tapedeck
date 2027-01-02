# TapeDeck · Perception Studio

[Perception Studio](https://ensomnia.net/lab/) · [Downloads](https://ensomnia.net/lab/downloads/) · [Devices](https://ensomnia.net/lab/support/#devices) · [Use cases](https://ensomnia.net/lab/features/#use-cases) · [Historical 1.1.0 manuals](https://ensomnia.net/lab/manuals/) · [Support](https://ensomnia.net/lab/support/)

TapeDeck keeps a master recording, its encodes and their reviews together. In [VideoBench](https://ensomnia.net/lab/videobench/), save a comparison and return to the same pictures and scores. Use the TapeDeck command line on macOS or Linux to keep a private library with multiple revisions and verified backups.

[Perception Studio 2.1.0](https://github.com/groovybits/videobench/releases/tag/suite-v2.1.0) uses **TapeDeck 1.1.0** for the command-line library and local viewer. [Check the component versions](https://github.com/groovybits/videobench/blob/suite-v2.1.0/suite.json).

[Start a library](#start-a-library) · [Import an experiment](#bring-in-a-videobench-experiment) · [Back up a tape](docs/native-storage.md) · [Command reference](docs/workflows.md#command-reference) · [Credits & contributions](https://ensomnia.net/lab/credits/)

![The TapeDeck shelf in VideoBench shows a master and web copy saved together, with a Load button under Recent tapes.](docs/videobench-tapedeck.png)

*In VideoBench 1.8.3, choose **Load** under **Recent tapes** to reopen both clips in the same browser profile.*

[TapeDeck release changes](CHANGELOG.md) · [Previous 1.0.0 source](https://github.com/groovybits/tapedeck/tree/suite-v1.0.0)

Compare two saved reviews, return to a [picture, transport or VMAF graph](docs/reviews.md#picture-and-transport-graphs), or repeat a recipe. [Recover a program and two encodes](docs/recover-program.md) to check which recording each one used and what the operator approved for each outlet.

## Choose where to save

| Where you work | How to return to a comparison |
| --- | --- |
| [VideoBench in a browser](https://ensomnia.net/lab/videobench/) | Load your master in **A** and an encode in **B**. After analysis, open **TapeDeck → My tapes**, name the tape and choose **Save tape**. Reopen it with **Recent ↓ → Load** on the same site, device and browser profile. |
| [VideoBench 2.1.0 for Mac](https://ensomnia.net/lab/downloads/#mac-download) | On Intel or Apple silicon with macOS 14 or later, open the signed and notarized DMG and drag **VideoBench** to **Applications**. Choose **File → Save Local Tape…** and reopen the folder with **File → Open Local Tape…**. |
| TapeDeck CLI on macOS or Linux | [Start a library](#start-a-library) to keep multiple revisions, import queue results or [verify a private backup](docs/native-storage.md). |

These stores are separate. Keep your original clips and save each encoded movie separately. [Transfer a measured pair](docs/workflows.md#save-from-browser-videobench) before clearing site data. A CSV contains measurements only.

<details>
<summary>Use VideoBench on Windows, Android, iPhone or iPad</summary>

Open the [web player](https://ensomnia.net/lab/videobench/). On Windows, use Chrome or Edge and install the app from the browser menu if offered. On Android, open Chrome’s menu and choose **Add to Home screen**. If the option is missing, bookmark the page.

On iPhone or iPad, use the web player. The native app requires iOS or iPadOS 18 or later.

[TestFlight 2.1.0 (74)](https://ensomnia.net/lab/downloads/#apple-store) is available to internal testers on iPhone, iPad and Mac Catalyst.

</details>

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

Build the TapeDeck CLI from the [1.1.0 source checkout](https://github.com/groovybits/tapedeck/tree/suite-v1.1.0) with stable Rust and Cargo. For the example, [generate three short MP4s](docs/workflows.md#make-sample-clips) or substitute your own playable clips. Choose a fresh library folder with room for a copy of each file. Keep real recordings and libraries outside the checkout.

```sh
cargo build --locked
td="$PWD/target/debug/tapedeck"
"$td" --version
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

Already ran a batch? TapeDeck can keep software H.264, HEVC and SVT-AV1 alongside hardware H.264 and HEVC recipes. [Import the queue export](docs/workflows.md#import-a-queue) in place of `add` to keep the encoder settings, worker reports and timing. If the excerpt starts seven seconds into the master, switching to B there takes you to the beginning of the encode.

## Reopen a measured comparison

After stopping the viewer, export the master and second encode to a new folder.

```sh
"$td" open ./library "$ID" VB02 ./compare-second
```

With the sample MP4s you get `A.mp4`, `B.mp4`, `Tape.json` and `Review.json`. In the browser, use **TapeDeck → Open folder…** or **Select files…** and include all four files. In the Mac app, choose **File → Open Local Tape…** and select the folder. [Analyze the pair and record the review](docs/workflows.md#measure-and-record-a-pair) to get a new revision ID. Open that revision to revisit the saved measurements.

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

[Before upgrading or rolling back](docs/native-storage.md#upgrade-and-roll-back-a-library), keep the previous executable and back up each revision you need. Restore to a new folder, verify its ID and reopen a measured pair to check its ratings and settings.

[TapeDeck roadmap](ROADMAP.md) · [Suite roadmap](https://github.com/groovybits/videobench/blob/main/ROADMAP.md)

[Review format](docs/reviews.md) · [Changes](CHANGELOG.md) · [Tests and WebAssembly build](CONTRIBUTING.md) · [Privacy and security](SECURITY.md) · [MIT license](LICENSE)

## Get involved

[Ask a setup question](https://github.com/groovybits/videobench/discussions/categories/q-a) or [report a TapeDeck bug](https://github.com/groovybits/tapedeck/issues/new/choose). Include the output of `"$td" --version`, your OS, the failing command or viewer action and what you expected. For the in-player shelf, use [VideoBench support](https://ensomnia.net/lab/support/).

Reports are public. Use [generated clips](docs/workflows.md#make-sample-clips) in a scratch library. Remove paths, tape IDs, bucket names and credentials. Keep recordings and manifests private.

[Architecture and runbooks](https://github.com/groovybits/videobench/tree/main/docs/studio) · [Contributor guide](CONTRIBUTING.md) · [Release guide](RELEASING.md) · [Project wiki](https://github.com/groovybits/tapedeck/wiki)
