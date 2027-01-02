# TapeDeck workflows

[Start a library](../README.md#start-a-library) · [Import a queue](#import-a-queue) · [Record a pair](#measure-and-record-a-pair) · [Compare reviews](#compare-saved-reviews) · [Repeat an encode](#rerun-a-recipe) · [Commands](#command-reference)

To save a comparison on this device, [open VideoBench](https://ensomnia.net/lab/videobench/) and [save a browser tape](#save-from-browser-videobench). For the full Mac app or a private library, [choose where to save](../README.md#choose-where-to-save).

The command-line examples use TapeDeck 1.1.0 on macOS or Linux. The [Perception Studio 2.1.0 manifest](https://github.com/groovybits/videobench/blob/suite-v2.1.0/suite.json) lists the VideoBench and TapeDeck versions for this release. To test recovery across two libraries, [follow one program through two encodes](recover-program.md).

Start from the TapeDeck checkout. If you opened a new shell, run `cargo build --locked` and set `td="$PWD/target/debug/tapedeck"`. Rust handles the catalog, streaming, file checks and storage transfers. The viewer uses Rust compiled to WebAssembly for title search and the browser’s decoder for playback. Keep your own recordings, libraries, exports and credentials outside Git.

## Make sample clips

For the [first tape](../README.md#start-a-library), generate a moving test pattern and two encodes with FFmpeg and libx264. Run these commands in a directory where the three output names are unused. The `-n` option prevents overwriting files.

```sh
ffmpeg -v error -n -f lavfi -i testsrc2=s=640x360:r=24:d=8 -an -c:v libx264 -crf 12 master.mp4
ffmpeg -v error -n -i master.mp4 -an -c:v libx264 -crf 36 small.mp4
ffmpeg -v error -n -i master.mp4 -an -c:v libx264 -crf 20 large.mp4
```

Use these three paths in the README's `add` command. For your own material, use regular MP4, MOV, WebM, MKV or TS files. Browser playback depends on the codec. A portable A/B comparison requires MP4, MOV or WebM.

## Import a queue

For a worked example, start with [a five-second recording and two workers](https://github.com/groovybits/videobench/blob/main/INSTALL.md#test-a-recorded-program-on-two-workers). Keep the original transport stream and receiver report. The experiment uses a copy of the selected program. You can open the completed export directly in VideoBench to compare all four encodes. **Save review** keeps a position and numeric readings in the current browser profile or Mac app. To preserve the files in a library, import the export with the command below.

Set up a new library or use an existing one. Run [VideoBench queue export](https://github.com/groovybits/videobench/blob/main/tools/QUEUE-TAPE.md) on a completed queue. Keep the SHA-256 printed at export as `PIN`. Supply that original receipt to TapeDeck. For an export folder called `take-01`, run

```sh
"$td" import-queue ./library "Evening color test" ./take-01 "$PIN"
"$td" serve ./library
```

Use a local library path such as `./library` or an absolute path. TapeDeck rejects paths containing `..`.

The importer checks the queue receipt, the sweep digest and the bytes of the master and every encode before adding a tape. A master excerpt starting at 7 seconds lines up with 0 seconds on each encode. This clock offset helps you switch versions while watching. VideoBench handles frame matching.

The library keeps the recipe, worker reports for each encode, timing and content digests. Choose **B** in the viewer and expand its recipe to inspect the selected version. A track can show the codec, size, frame count, attempts and elapsed time. These are worker observations. A playback offset alone cannot establish a frame match.

A single queue can include software H.264, HEVC and SVT-AV1 plus VideoToolbox, NVENC or Intel Quick Sync H.264 and HEVC. TapeDeck checks the allowed settings for each encoder. It compares the requested codec and any explicit dimensions with the worker’s reported values when supplied. The library can store a recipe for a device it lacks. Playback still depends on the local decoder.

## Measure and record a pair

Pick the tape ID from `add`, `import-queue` or `"$td" list ./library`. Set `ID` to that value. Choose a variant that exists on your tape. For the second encode, run

```sh
"$td" open ./library "$ID" VB02 ./compare-second
```

On Mac, choose **File → Open Local Tape** in VideoBench and select the new folder. Choose **Analyze** for a fresh preview, **VMAF** for a full-file score, or both. Wait for the measurements you want to finish, then choose **File → Save Local Tape**. Set `MEASURED` to the new A/B folder and record it against the original tape. For a browser workflow, [save the measured pair](#save-from-browser-videobench) first.

```sh
"$td" record ./library "$ID" VB02 "$MEASURED"
```

Set `REVISION` to the new ID printed by `record`. Verify that revision and export it to a fresh folder.

```sh
"$td" verify ./library "$REVISION"
"$td" open ./library "$REVISION" VB02 ./reopened
```

Open `reopened` in VideoBench to read the saved result without rerunning analysis. In **Report**, choose **View saved graphs** when available to inspect each scored picture pair and export the values as CSV. A summary-only review still shows its scores. Another variant opens with its own latest review or its original cues. The original tape ID still opens the previous revision.

Preview measurements retain the sample map, unpaired timestamps and capture warnings. When available, TapeDeck also stores [readings and ratings](reviews.md#preview-readings-and-ratings), [audio levels and drift](reviews.md#preview-audio-levels-and-drift) and [viewing positions](reviews.md#saved-viewing-positions).

[Full-file VMAF](reviews.md#full-file-vmaf) keeps the model means, scoring conditions and optional graph data independently of the preview window. The review excludes raw model reports, rendered pictures, audio samples, job logs and private paths. Portable A/B folders support MP4, MOV and WebM. TapeDeck can separately archive compatible TS or MKV recordings. Allow space for a full copy of each revision and choose a fresh output folder outside the library.

## Save from browser VideoBench

1. Load the original into **A** and the encode into **B**. **Analyze on load** inspects one clip and compares both when ready. A replacement clears the old report. To set cues first, turn off **Analyzers → Analyze on load**, then choose **Analyze**.
2. For an optional full-file score on supported clips, choose **Add VMAF** during analysis or run **VMAF** separately. A score can be saved without a preview. Wait for scoring to finish.
3. Open **TapeDeck → My tapes** and name the tape. For one encode, choose **Save tape**. For two, choose **Save both encodes** to keep both reviews here or **Save active only** to keep the selected pair and its graphs for transfer. If the tape includes multiple clips, look for **Save tape · active report**.
4. On the same site, device and browser profile, open **TapeDeck → Recent ↓**. Check the title and save time, then choose **Load**.

To move a measured pair into a [private library](../README.md#start-a-library), keep the two recordings and follow these steps.

1. In **My tapes**, choose **Tape.json ↓** on the **Saved pair** or **Saved VMAF** row. Put it in a new folder with copies of the exact recordings named as shown, such as `A.mov` and `B.mp4`. Use this folder as `MEASURED` in [the record command](#measure-and-record-a-pair).
2. To reopen the new revision, export it with `open`. In **TapeDeck**, choose **Open folder…** or **Select files…** and include both recordings, `Tape.json` and `Review.json`.

**If the transfer fails**, check that both clips are MP4, MOV or WebM and the saved pair includes a preview or VMAF measurement. A `Tape.json` export is limited to 4 MiB. For a larger report, keep the original shelf entry and analyze a shorter interval for transfer.

Keep the downloaded JSON private. It can contain file fingerprints, preview times, scores and per-picture readings. Clearing browser storage or closing a private session can remove the shelf copy.

## Compare saved reviews

Set `REVISION` to the tape ID containing the reviews you want. In the viewer, open that tape, choose an encode in **B** and expand its details under the player. Once that encode has two reviews, **Selected review** and **Compare with** show two measurements side by side. Check the start times, sample counts and capture warnings before comparing the pair counts. Different windows or skipped samples can change coverage without a change in picture quality. Switching to A keeps both selections.

To reopen an earlier review in VideoBench, copy its export command from the viewer. Replace `LIBRARY` with your private library path and give the export a fresh folder. If you use the checkout build, replace `tapedeck` with `"$td"`. Or run the first command below, set `REVIEW` to the chosen full `review_id` and run the second.

```sh
"$td" reviews ./library "$REVISION" VB02
"$td" open ./library "$REVISION" VB02 ./earlier --review "$REVIEW"
```

Each review ID belongs to one measurement of one encode. A parent ID identifies an earlier tape. Omitting `--review` opens the latest result for that encode. An unknown, damaged or unrelated selection stops the export. See [the file format and recovery checks](reviews.md) for what the receipt proves.

## Rerun a recipe

Set `REVISION` to the ID of a tape imported from the VideoBench queue or one of its measured revisions. Export the verified master and the settings for one encode. Omit `--variant VB02` to export the whole sweep. TapeDeck creates a new private folder. Choose a different folder for each run.

```sh
"$td" recipe ./library "$REVISION" ./repeat --variant VB02
```

The viewer offers the same export command for the selected recipe. The export contains `master.mp4`, `sweep.json` and `Source.json`. A single selection becomes VB01 in the next run. The source receipt links it to the original VB02 and records both sweep digests. You still need to start the encode explicitly.

For a trusted, self-contained master, use a local VideoBench checkout at `$BENCH`. With FrameAlign, FFmpeg and FFprobe on your path, run the [standalone experiment](https://github.com/groovybits/videobench/blob/main/EXPERIMENTS.md).

```sh
python3 -IB "$BENCH/tools/framealign-lab" --config ./repeat/sweep.json --out ./new-results ./repeat/master.mp4
```

Or use a fresh [worker queue](https://github.com/groovybits/videobench/blob/main/tools/VARIANT-QUEUE.md). Before replaying a hardware recipe, run `python3 -IB "$BENCH/tools/variant-queue.py" capabilities` on that worker. Check `format_tests` for the exact encoder and requested format. For example, HEVC Main 10 needs a passing `yuv420p10le` test. If unavailable, keep the original export and prepare a separate recipe for another encoder.

```sh
python3 -IB "$BENCH/tools/variant-queue.py" init ./new-queue ./repeat/master.mp4 ./repeat/sweep.json
python3 -IB "$BENCH/tools/variant-queue.py" worker ./new-queue --name repeat
python3 -IB "$BENCH/tools/variant-queue.py" status ./new-queue --verify
```

Keep the source receipt with your new results. A rerun uses the original excerpt and settings. Encoder versions can affect the output. Reimport a completed queue as a new experiment and measure it separately. Manually added tapes have no queue recipe.

## Use a container

```sh
docker build -t tapedeck:local .
docker run --rm --network none --user "$(id -u):$(id -g)" -v "$PWD/library:/library:ro" tapedeck:local list /library
```

Podman accepts the same build and run arguments. The container defaults to UID 65532. The example passes your UID and GID for a library you own. Check the user namespace mapping if the container cannot read a private folder. On Linux use host networking to serve through the host loopback interface. A forwarded port alone cannot reach a loopback listener inside an isolated container. On macOS run the viewer natively.

## Check a release decision

[Check an outlet decision](rights.md) against one measured cut. If the queue master is a reviewed program copy, [save a link to its source](recover-program.md). Keep each decision and link outside the tape backup and retain their IDs independently. A fresh tape restore carries no automatic approval.

## Private backups

Store the tape ID and storage prefix separately from the recordings for each revision you want to recover. [Try a backup and open the recovered tape](native-storage.md#try-a-backup-and-open-the-recovered-tape) before relying on the copy.

If a file changes during a save, verify the original tape before you retry. TapeDeck checks every part before upload and preserves any complete backup. See [backup recovery](native-storage.md#integrity-and-recovery) for help with interrupted transfers and conflicting parts.

For a separate development MinIO service, follow the [private file setup](native-storage.md#optional-development-minio) for `root-user` and `root-password` outside the checkout. Set `TAPEDECK_MINIO_SECRETS_DIR` to that directory. Run `docker compose -f compose.minio.yaml up -d --build`. The API binds to 127.0.0.1 on port 19070 by default. Use your preferred S3 administration tool to create a private bucket and a dedicated client account. Follow [private storage setup](native-storage.md). This service has its own volume. Never point it at an existing data directory.

## Command reference

Append the arguments below to `"$td"` or an installed `tapedeck`. Use `"$td" --help` to see the options supported by your build. The read-only viewer checks the manifest identity and file sizes when opening. Run `verify` for a full byte check.

| Command | What it does |
| --- | --- |
| `setup NEW_LIBRARY` | Create a private folder in an existing parent. For an existing library, skip setup and use `list`. |
| `check-store PREFIX` | Try a fixed write and read in your configured private bucket. This sends no recordings. |
| `backup LIBRARY ID PREFIX NEW_LIBRARY` | Upload the selected revision, restore to a new local folder and verify every file. Keep the receipt. |
| `add LIBRARY TITLE MASTER [VARIANT ...]` | Make a new, private tape with up to 16 variants. Keep the printed tape ID. |
| `import-queue LIBRARY TITLE EXPORT SHA256` | Verify and import a VideoBench batch in order, including the start time on the master. |
| `open LIBRARY ID VARIANT OUTPUT [--review REVIEW_ID]` | Export the pair, cues, saved result and receipt into a new folder. Omit `--review` to open the latest result for that encode. |
| `reviews LIBRARY ID VARIANT` | List saved results for one encode in order, with IDs for `--review`. |
| `recipe LIBRARY ID OUTPUT [--variant VARIANT]` | Export a queue master and settings for one encode or the full sweep. |
| `record LIBRARY ID VARIANT PAIR` | Verify a measured VideoBench A/B pair, create a new revision and print the new ID. Preserve the original. |
| `rights-record LIBRARY ID VARIANT REVIEW_ID RULES.json` | Save a private draft or approval against the chosen review. Keep the printed rights ID independently. |
| `rights-show LIBRARY ID VARIANT RIGHTS_ID` | Verify the tape and decision and display eligibility for all four outlets. |
| `rights-check LIBRARY ID VARIANT RIGHTS_ID OUTLET` | Exit successfully only for an approved grant to broadcast, live, catch-up or vod. |
| `rights-export LIBRARY ID VARIANT RIGHTS_ID NEW_FOLDER` | Export just the verified decision into a new private folder. |
| `rights-import LIBRARY ID VARIANT RIGHTS_ID FOLDER` | Recheck the restored tape and the independently pinned decision before importing. |
| `source-link QUEUE_LIBRARY QUEUE_RIGHTS_ID SOURCE_LIBRARY SOURCE_RIGHTS_ID NEW_FOLDER` | [Verify and link the queue master to a reviewed transport copy](rights.md#verify-the-source-of-a-queue-rendition). Keep the link ID independently. |
| `source-check QUEUE_LIBRARY SOURCE_LIBRARY LINK_ID FOLDER` | Rebuild the pinned link from the two libraries without granting any outlet rights. |
| `list LIBRARY [QUERY]` | Show titles, IDs, sizes and digests. Search ignores case. |
| `serve LIBRARY [PORT]` | Serve the read-only library on loopback. Port 0 chooses a free port. |
| `verify LIBRARY ID` | Read every declared file and compare its size and SHA-256. |
| `save LIBRARY ID PREFIX` | Store a verified tape in a configured private MinIO or S3 bucket. Retry with the same ID and prefix. |
| `restore LIBRARY ID PREFIX` | Restore and verify a fresh local copy without overwriting another tape. |
