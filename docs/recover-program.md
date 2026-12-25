# Recover a program and two encodes

Use this 0.7.0 candidate workflow to answer two questions after a restore. Did both encodes use the reviewed program? Which outlets did the operator approve for each encode?

The **source tape** holds two MP4 copies from a transport recording. Deck B is the selected program. The **queue tape** uses that exact B file as master A and keeps the two encodes as VB01 and VB02. A source link connects each reviewed encode to the original program without putting packet readings on the derivative.

## Save the program review

Use a private working folder outside both checkouts. [Build TapeDeck](../README.md#start-a-library), set `td` to the absolute path to the binary and set `BENCH` to the matching VideoBench checkout. Use new output folders. If you already have a library, skip `setup`.

Start with a [measured Mac transport pair](reviews.md#picture-and-transport-graphs) saved as `./source`. Its original `Tape.json` must contain deck B's packet report. Keep the original multiplex separately if you may need to choose another program.

```sh
"$td" setup ./library
"$td" add ./library "Program copies" ./source/A.mp4 ./source/B.mp4
```

Set `BASE` to the printed `id`. After `record`, set `SOURCE` to the new `id`. Choose the full `review_id` from `reviews` as `SOURCE_REVIEW`. Each command uses the ID from the preceding step.

```sh
"$td" record ./library "$BASE" VB01 ./source
"$td" reviews ./library "$SOURCE" VB01
"$td" open ./library "$SOURCE" VB01 ./selected --review "$SOURCE_REVIEW"
```

Check the saved program and packet identifiers (PIDs) in the reopened review. In this example program 202 uses video PID 512 and audio PID 513. Use the actual selection from your recording.

## Encode and review both versions

Save this example as `sweep.json` for a master that includes audio. VB01 requests AAC at 128 kb/s. VB02 omits audio.

```json
{
  "schema": "videobench.sweep.v1",
  "seconds": "end",
  "variants": [
    {"preset": "slow", "crf": 18, "audio_kbps": 128},
    {"preset": "medium", "crf": 30}
  ]
}
```

With FFmpeg and FFprobe on your path, initialize the queue once. Run each worker in its own terminal in the same working folder with `BENCH` set in both.

```sh
python3 -IB "$BENCH/tools/variant-queue.py" init ./jobs ./selected/B.mp4 ./sweep.json
python3 -IB "$BENCH/tools/variant-queue.py" worker ./jobs --name red
python3 -IB "$BENCH/tools/variant-queue.py" worker ./jobs --name blue
```

If a worker stops mid-encode, restart it on the same queue. After the lease expires, a worker can retry the unfinished encode from the master. Verify both outputs before exporting.

```sh
python3 -IB "$BENCH/tools/variant-queue.py" status ./jobs --verify
python3 -IB "$BENCH/tools/queue-tape.py" export ./jobs ./batch
```

Set `PIN` to the printed `sha256`. Import the batch, then [measure and record](workflows.md#measure-and-record-a-pair) VB01 against the imported ID. Record VB02 against the **new revision from VB01** so both reviews stay together.

```sh
"$td" import-queue ./library "Two encodes" ./batch "$PIN"
```

Set `QUEUE` to the final revision ID returned by the second `record`. Use `"$td" reviews ./library "$QUEUE" VB01` and the same command for VB02 to choose each review. Save both IDs with the corresponding variant.

## Keep decisions and links separately

[Record a decision](rights.md#record-and-check) for the source and one for each reviewed encode. Use the same `title_id` and `episode_id` for all three. Only the source decision can carry the original program and PIDs. A draft can establish the source while all outlets remain ineligible.

For a private exercise with generated clips, these different decisions make it easy to spot a mix-up.

| Decision | Broadcast | Live | Catch-up | On demand |
| --- | --- | --- | --- | --- |
| Source copy | Deny | Deny | Allow | Deny |
| VB01 | Allow | Allow | Deny | Deny |
| VB02 | Deny | Allow | Deny | Allow |
| Draft | Deny | Deny | Deny | Deny |

Use the [rules file format](rights.md#record-and-check) to prepare `source-rules.json`, `VB01-rules.json` and `VB02-rules.json`. For the example source, include `"program": 202` and `"audio_pids": [513]` to require that exact original selection. The encode rules omit both fields, even when the encode has audio.

Record the source decision once. Set `SOURCE_RIGHTS` to its printed `rights_id` before exporting it.

```sh
"$td" rights-record ./library "$SOURCE" VB01 "$SOURCE_REVIEW" ./source-rules.json
"$td" rights-export ./library "$SOURCE" VB01 "$SOURCE_RIGHTS" ./source-decision
```

Run the next sequence for each encode. Set `VARIANT` to VB01 or VB02 and `REVIEW` to its selected review ID. Set `RIGHTS` to the returned `rights_id` before running the last two commands. Keep each returned `link_id` with its variant.

```sh
"$td" rights-record ./library "$QUEUE" "$VARIANT" "$REVIEW" "./$VARIANT-rules.json"
"$td" rights-export ./library "$QUEUE" "$VARIANT" "$RIGHTS" "./$VARIANT-decision"
"$td" source-link ./library "$RIGHTS" ./library "$SOURCE_RIGHTS" "./$VARIANT-link"
```

**Keep three things for recovery.**

1. Back up the source and final queue revisions, including their recordings and reviews.
2. Store the decision folders containing `rights.json` and the link folders containing `source-link.json` in private backup storage. The tape backup omits those folders.
3. Keep the storage location, prefix, tape IDs, variant names, review IDs, rights IDs and link IDs in a trusted record independent of those files.

## Restore and verify

[Configure a private bucket](native-storage.md#configure-the-destination) and choose a dedicated `prefix`. The two backup checks need fresh directories. Look for `verified` set to true on each receipt before relying on the backup.

```sh
"$td" backup ./library "$SOURCE" "$prefix" ./source-check-copy
"$td" backup ./library "$QUEUE" "$prefix" ./queue-check-copy
```

On the recovery machine, configure the same private store, restore the saved variables and retrieve the exported folders. Restore the two tape IDs to fresh libraries.

```sh
"$td" setup ./restored-source
"$td" setup ./restored-queue
"$td" restore ./restored-source "$SOURCE" "$prefix"
"$td" restore ./restored-queue "$QUEUE" "$prefix"
"$td" verify ./restored-source "$SOURCE"
"$td" verify ./restored-queue "$QUEUE"
"$td" rights-import ./restored-source "$SOURCE" VB01 "$SOURCE_RIGHTS" ./source-decision
```

For each encode, set `VARIANT`, `REVIEW`, `RIGHTS` and `LINK` from the trusted record. Before importing the matching decision, the outlet check should fail. After import, use the following checks with `OUTLET` set to `broadcast`, `live`, `catch-up` or `vod`.

```sh
"$td" rights-import ./restored-queue "$QUEUE" "$VARIANT" "$RIGHTS" "./$VARIANT-decision"
"$td" source-check ./restored-queue ./restored-source "$LINK" "./$VARIANT-link"
"$td" open ./restored-queue "$QUEUE" "$VARIANT" "./inspect-$VARIANT" --review "$REVIEW"
"$td" rights-check ./restored-queue "$QUEUE" "$VARIANT" "$RIGHTS" "$OUTLET"
```

Check that the selected pair, ratings and audio match the chosen review. The source check verifies the two reviews, matching catalog IDs and identical master bytes. A different recording of the same program must fail. Only `rights-check` tests the operator's decision for that outlet. Treat any error as ineligible. TapeDeck does not publish, schedule delivery or enforce viewer access.
