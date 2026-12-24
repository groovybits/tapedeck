# TapeDeck · Perception Studio

Keep a master recording and its encodes together. Reopen a tape, switch between versions at the same elapsed time and see which files went into the experiment. Use [VideoBench](https://ensomnia.net/lab/videobench/) for frame matching, transport analysis and quality measurements.

**Source 0.6.0 for macOS and Linux.** [Suite roadmap](https://github.com/groovybits/videobench/blob/main/ROADMAP.md) · [TapeDeck roadmap](ROADMAP.md)

Rust owns the catalog, disk access, streaming, verification and optional S3 transfers. Rust compiled to WebAssembly handles title search in the viewer. The browser uses its own media decoder. The library works offline.

## Start a library

For a first run, [make a disposable test tape and verify a backup](docs/native-storage.md#try-a-backup-and-open-the-recovered-tape). The browser shelf stays on this device. The native library lives in the folder you choose. Only an explicit copy to private storage sends recordings to your bucket.

With a current Rust toolchain, run the following from this checkout. Substitute your own clip paths. The command copies the inputs, so allow space for the originals and the library.

```sh
cargo build --locked
target/debug/tapedeck setup ./library
target/debug/tapedeck add ./library "Sunset test" ./reference.mp4 ./small.mp4 ./large.mp4
target/debug/tapedeck serve ./library
```

Open **http://127.0.0.1:8787/** on this computer. Select a tape and play it. Choose a variant, then switch between A and B. Press Control-C in the terminal to stop the viewer. The player preserves elapsed time where possible. Different start times, missing frames and speed changes still require alignment in VideoBench.

| Command | What it does |
| --- | --- |
| `setup NEW_LIBRARY` | Create a private folder in an existing parent. For an existing library, skip setup and use `list`. |
| `check-store PREFIX` | Try a fixed write and read in your configured private bucket. This sends no recordings. |
| `backup LIBRARY ID PREFIX NEW_LIBRARY` | Upload the selected revision, restore to a new local folder and verify every file. Keep the receipt. |
| `add LIBRARY TITLE MASTER [VARIANT ...]` | Make a new, private tape with up to 16 variants. Keep the printed tape ID. |
| `import-queue LIBRARY TITLE EXPORT SHA256` | Verify and import a VideoBench batch in order, including the start time on the master. |
| `open LIBRARY ID VB02 OUTPUT` | Write the master and second encode, their cues, the latest review for that encode and its experiment receipt into a new folder. |
| `record LIBRARY ID VB02 PAIR` | Verify a measured VideoBench A/B pair, create a new revision and print the new ID. Preserve the original. |
| `list LIBRARY [QUERY]` | Show titles, IDs, sizes and digests. Search ignores case. |
| `serve LIBRARY [PORT]` | Serve the read-only library on loopback. Port 0 chooses a free port. |
| `verify LIBRARY ID` | Read every declared file and compare its size and SHA-256. |
| `save LIBRARY ID PREFIX` | Store a verified tape in a configured private MinIO or S3 bucket. Retry with the same ID and prefix. |
| `restore LIBRARY ID PREFIX` | Restore and verify a fresh local copy without overwriting another tape. |

Choose regular MP4, MOV, WebM, MKV or TS files. An archived codec may need a different player. TapeDeck stores the supplied files unchanged and does not transcode them. The viewer checks sizes and manifest identity when opening. Run **verify** to check every byte.

## Bring in a VideoBench experiment

Start with [a five-second recording and two workers](https://github.com/groovybits/videobench/blob/main/INSTALL.md#test-a-recorded-program-on-two-workers). Keep the original transport stream and receiver report. The experiment uses a copy of the selected program. You can open the completed export directly in VideoBench to compare all four encodes. **Save review** keeps a position and numeric readings in the current browser profile or Mac app. To preserve the files in a library, import the export with the command below.

Run [VideoBench queue export](https://github.com/groovybits/videobench/blob/main/tools/QUEUE-TAPE.md) on a completed queue. Keep the SHA-256 printed at export as `PIN`. Supply that original receipt to TapeDeck. For an export folder called `take-01`, run

```sh
target/debug/tapedeck import-queue ./library "Evening color test" ./take-01 "$PIN"
target/debug/tapedeck serve ./library
```

Use a local library path such as `./library` or an absolute path. TapeDeck rejects paths containing `..`.

The importer checks the queue receipt, the sweep digest and the bytes of the master and every encode before adding a tape. A master excerpt starting at 7 seconds lines up with 0 seconds on each encode. This clock offset helps you switch versions while watching. VideoBench handles frame matching.

The library keeps the recipe, per-track worker readbacks, timing and content digests. Choose **B** in the viewer and expand its recipe to inspect the selected version. A track can show the codec, size, frame count, attempts and elapsed time. These are worker observations. A playback offset alone cannot establish a frame match.

## Reopen a measured comparison

Pick the tape ID from import or `tapedeck list ./library`. Set `ID` to that value. Choose a variant that exists on your tape. For the second encode, run

```sh
tapedeck open ./library "$ID" VB02 ./compare-second
```

On Mac, choose **File → Open Local Tape** in VideoBench and select the new folder. Choose **Analyze** for a fresh preview, **VMAF** for a full-file score, or both. Wait for the measurements you want to finish, then choose **File → Save Local Tape**. Set `MEASURED` to the new A/B folder and record it against the original tape.

```sh
tapedeck record ./library "$ID" VB02 "$MEASURED"
```

Set `REVISION` to the new ID printed by record. After restarting, use

```sh
tapedeck verify ./library "$REVISION"
tapedeck open ./library "$REVISION" VB02 ./reopened
```

Open `reopened` in VideoBench to read the saved result without rerunning analysis. In **Report**, choose **View saved graphs** when available to inspect each scored picture pair and export the values as CSV. A summary-only review still shows its scores. Another variant opens with its own latest review or its original cues. The original tape ID still opens the previous revision.

Preview measurements retain the sample map, unpaired timestamps and capture warnings. [Full-file VMAF](docs/reviews.md#full-file-vmaf) keeps the model means, scoring conditions and optional graph data independently of the preview window. The review excludes raw model reports, rendered pictures, audio samples, job logs and private paths. Portable A/B folders support MP4, MOV and WebM. TapeDeck can separately archive compatible TS or MKV recordings. Allow space for a full copy of each revision and choose a fresh output folder outside the library.

### Save from browser VideoBench

1. Load the original into **A** and the encode into **B**. **Analyze on load** inspects one clip and compares both when ready. A replacement clears the old report. To set cues first, turn off **Analyzers → Analyze on load**, then choose **Analyze**.
2. For a full-file score, choose **Add VMAF** during analysis or run **VMAF** separately. A score can be saved without a preview. Wait for scoring to finish.
3. Open **TapeDeck**, name the tape and choose **Save tape** or **Save active only**. For two encodes, **Save active only** keeps the graphs for the selected pair. Use **Load** on that shelf row to reopen it.
4. To record a browser score in the native library, choose **Tape.json ↓** on the **Saved VMAF** row. Put the file in a new folder with copies of the exact recordings named as shown, such as `A.mov` and `B.mp4`. Use this folder as `MEASURED` above. To open the resulting library export in the browser, choose **TapeDeck → Open folder…** or **Select files…** and include all four files.

Keep the downloaded JSON private. It can contain file fingerprints, preview times, scores and per-picture readings. Clearing browser storage or closing a private session can remove the shelf copy.

### Compare saved reviews

Open the newest tape, choose an encode in **B** and expand the recipe under the player. **Selected review** and **Compare with** show two measurements side by side. Check the start times, sample counts and capture warnings before comparing the pair counts. Different windows or skipped samples can change coverage without a change in picture quality. Switching to A keeps both selections.

To reopen an earlier review in VideoBench, copy its export command from the viewer. Replace `LIBRARY` with your private library path and give the export a fresh folder. From the terminal, set `REVIEW` to the full `review_id` from the first command, then run the second.

```sh
tapedeck reviews ./library "$REVISION" VB02
tapedeck open ./library "$REVISION" VB02 ./earlier --review "$REVIEW"
```

Each review ID belongs to one measurement of one encode. A parent ID identifies an earlier tape. Omitting `--review` opens the latest result for that encode. An unknown, damaged or unrelated selection stops the export. See [the file format and recovery checks](docs/reviews.md) for what the receipt proves.

### Rerun a recipe

For a tape imported from the VideoBench queue, export the verified master and the settings for one encode. Omit `--variant VB02` to export the whole sweep. TapeDeck creates a new private folder. Choose a different folder for each run.

```sh
tapedeck recipe ./library "$REVISION" ./repeat --variant VB02
```

The viewer offers the same export command for the selected recipe. The export contains `master.mp4`, `sweep.json` and `Source.json`. A single selection becomes VB01 in the next run. The source receipt links it to the original VB02 and records both sweep digests. You still need to start the encode explicitly.

For a trusted, self-contained master, use a local VideoBench checkout at `$BENCH`. With FrameAlign, FFmpeg and FFprobe on your path, run the [standalone experiment](https://github.com/groovybits/videobench/blob/main/EXPERIMENTS.md).

```sh
python3 -IB "$BENCH/tools/framealign-lab" --config ./repeat/sweep.json --out ./new-results ./repeat/master.mp4
```

Or use a fresh [worker queue](https://github.com/groovybits/videobench/blob/main/tools/VARIANT-QUEUE.md).

```sh
python3 -IB "$BENCH/tools/variant-queue.py" init ./new-queue ./repeat/master.mp4 ./repeat/sweep.json
python3 -IB "$BENCH/tools/variant-queue.py" worker ./new-queue --name repeat
python3 -IB "$BENCH/tools/variant-queue.py" status ./new-queue --verify
```

Keep the source receipt with your new results. A rerun uses the original excerpt and settings. Encoder versions can affect the output. Reimport a completed queue as a new experiment and measure it separately. Manually added tapes have no queue recipe.

## Use a container

```sh
docker build -t tapedeck:local .
docker run --rm --network none -v "$PWD/library:/library:ro" tapedeck:local list /library
```

Podman accepts the same build and run arguments. The container defaults to UID 65532. For private folders use the library owner's UID and GID, for example `--user "$(id -u):$(id -g)"`, with appropriate user namespace mapping. On Linux use host networking to serve through the host loopback interface. A forwarded port alone cannot reach a loopback listener inside an isolated container. On macOS run the viewer natively.

If a file changes during a save, verify the original tape before you retry. TapeDeck checks every part before upload and preserves any complete backup. See [backup recovery](docs/native-storage.md#integrity-and-recovery) for help with interrupted transfers and conflicting parts.

For a separate development MinIO service, follow the [private file setup](docs/native-storage.md#optional-development-minio) for `root-user` and `root-password` outside the checkout. Set `TAPEDECK_MINIO_SECRETS_DIR` to that directory. Run `docker compose -f compose.minio.yaml up -d --build`. The API binds to 127.0.0.1 on port 19070 by default. Use your preferred S3 administration tool to create a private bucket and a dedicated client account. Follow [private storage setup](docs/native-storage.md). This service has its own volume. Never point it at an existing data directory.

## Scope

The browser viewer is local. Public HLS delivery is separate. Existing libraries and browser saves stay where they are. No automatic migration runs.

[Changes](CHANGELOG.md) · [Tests and WebAssembly build](CONTRIBUTING.md) · [Privacy and security](SECURITY.md) · [MIT license](LICENSE)
