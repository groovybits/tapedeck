# VideoBench experiment exchange

A tape ID identifies an immutable manifest. Its SHA-256 covers the title, original and variant digests, recipe, worker readbacks and review index. The review index pins each report by digest and length. Keep that ID separately. Anyone with write access can create a different report and a new ID. A hash alone cannot certify who ran a measurement.

## From a queue to a tape

[Import the complete batch](../README.md#bring-in-a-videobench-experiment) using the separately retained export pin. Each track has an ID in source order, size and SHA-256. The queue also carries the original sweep, master offset and duration. Where supplied, track receipts retain the codec, dimensions, picture count, worker manifest digest, elapsed milliseconds and number of attempts. TapeDeck accepts the declarative fields in a VideoBench sweep. It never executes settings or follows a manifest-provided path. Older tapes without recipes reopen with their existing cues. Manually added tapes have no encoder recipe.

## Browser transport selections

VideoBench can save a selected program and video PID on its private browser shelf. A saved video-only selection contains the isolated picture stream. It cannot reproduce the full multiplex. Keep the original recording in the native library for later transport analysis. Portable review folders still require MP4, MOV or WebM.

## What opens in VideoBench

The [open command](../README.md#reopen-a-measured-comparison) creates a new private folder atomically. It writes four regular files. Choose a location with enough free space for the master and selected rendition. Keep the entire folder together.

| Member | Contents |
| --- | --- |
| `A.mp4` | Verified master, including any material before the encoded excerpt |
| `B.mp4` | Verified selected encode |
| `Tape.json` | VideoBench A/B manifest, deck SHA-256 and sizes, start milliseconds, optional length, saved preview, readings, ratings, audio levels and drift, VMAF scores, graph rows and viewing selections when available |
| `Review.json` | `ensomnia.review.v2` receipt with the source tape ID, selected variant ID, selected review ID when present, SHA-256 of the exact Tape.json bytes, recipe, all track readbacks and review history |

The actual extensions follow the library files. The supported set is MP4, MOV and WebM. The browser pair reader has a 256 MiB limit per recording. The manifest uses the existing VideoBench `groovy-tape/1` interchange format. No background service or upload is needed.

## Which review opens

`tapedeck reviews` lists one variant’s saved results in recording order. The read-only viewer requests the same summaries when you expand that track. This avoids loading every report when opening the library. A summary gives cue times and length, plus any preview sample totals, capture warnings and full-file VMAF scores. The loopback endpoint omits raw pair arrays, graph rows and private paths. The viewer hides the export command if verification fails. A null summary means the selected report could not be verified. Run `tapedeck verify` before relying on that library.

`review_id` identifies a recording event. It binds the parent tape ID, position in history, variant, master and encode digests and saved report digest. Two successive saves of the same readings have distinct IDs. IDs stay stable when a later revision is restored into a new library. Selection uses the entire ID and checks the requested tape and track. A review with zero pairs remains a measurement. The selected ID appears in both the hashed `Tape.json` and the v2 receipt. The two values must agree, even if two reviews have the same pair count. `selected_review_id` is null only for a pair with no recorded review. Earlier v1 exports used the most recent review of the chosen variant.

[Export a recipe](../README.md#rerun-a-recipe) to reproduce settings without carrying earlier measurements into the next run. `Source.json` records the original tape ID, master digest, original sweep digest, exported sweep digest and the mapping from each output to the source variant and its digest. Rewriting JSON or choosing a subset can change the sweep digest. The exporter verifies the copied master and checks the archived recipe structure. It never launches a worker or executes instructions from the tape.

## Which evidence survives

`tapedeck record` takes a saved, measured A/B folder. It rehashes both clips and compares their lengths and hashes against the selected library members. It rejects inconsistent deck order, a different recording, invalid indices or a folder without a preview, a supported packet report or a full-file score. See [Save from browser VideoBench](../README.md#save-from-browser-videobench) for the automatic and manual analysis controls.

A preview retains both ordered arrays of microsecond timestamps and the index pairs into those arrays. A timestamp absent from a pair stays unpaired. This alone cannot tell whether a picture was lost on the network. The seek, skipped, partial and truncated flags remain part of the record. A two-rate experiment, if present, retains its selected pair, rates, distance and measured error.

The new revision includes the complete recordings, previous reviews, new review and parent ID. Select the new ID to reopen the latest result. Each variant retains a separate last review. The prior revision is unchanged. A revision supports up to 64 reviews, each with up to 16,000 samples per side and 16,000 ordered pairs. Each stored review and each exported `Tape.json` is limited to 4 MiB including any graph. The library index and exchange receipt each fit within 64 KiB.

The read-only local viewer shows summary counts and recipe details. It never serves the numeric report files through the media endpoint. Run `tapedeck verify` for full integrity checks and [save a private copy](native-storage.md) to keep a revision off the local disk. A remote save of one revision includes its declared reports and recording bytes. Keep separate backups of any previous revision IDs you plan to reopen independently.

## Preview readings and ratings

A measured preview with at least one matched pair can save `settings.readings`, `settings.ratings` or both. They work independently of the selected viewing position and the two-rate experiment. Omit either field when unavailable. TapeDeck keeps these details in each review’s report and leaves the history summary unchanged.

| Field | Saved values |
| --- | --- |
| `readings` | One `[distance, mse]` array per matched pair, in the same order as `preview.pairs`. Hash distance is an integer from 0 through 64. Mean squared error is a finite number from 0 through 65,025. |
| `ratings` | An array of 1–128 objects. Each object has exactly three keys. The `type` is `overall`, `detail`, `motion`, `banding`, `audio` or `sync`. The `score` is an integer from 1 through 5. The required `pair` is either a one-based pair number within the preview or an explicit `null` for an unassigned rating. |

For example, with two matched pairs, the detail rating below refers to the second pair. A viewing position of `previewPair: 1` selects that same pair.

```json
{
  "readings": [[0, 0], [4, 2.5]],
  "ratings": [
    {"type": "overall", "score": 4, "pair": null},
    {"type": "detail", "score": 3, "pair": 2}
  ]
}
```

Save numbers as JSON numbers. Only a rating’s `pair` may be null. An empty array, a missing pair key or an out-of-range value fails validation.

## Preview audio levels and drift

An individual review with at least one matched preview pair may include `settings.audio` even when there are no picture readings. Omit the field when unavailable. An explicit `null` is invalid. This example saves one channel from A and leaves B unmeasured.

```json
{
  "audio": {
    "decks": [
      {"sampleRate":48000,"frames":48000,"binFrames":24000,"channels":[[[-0.8,0.65,0.3],[-0.5,0.5,0.27]]]},
      null
    ],
    "driftUs": []
  }
}
```

- The only audio keys are `decks` and `driftUs`. Save exactly two deck entries in A/B order. At most one may be `null`. Each measured deck requires exactly the four keys above. Raw samples, envelopes and other fields are invalid.
- `sampleRate` is an integer from 8,000 to 192,000 Hz. Both `frames` and `binFrames` are integers from 1 through 9,007,199,254,740,991. Each of the one or two channels has exactly `ceil(frames / binFrames)` bins, from 1 through 160. A shorter final bin counts.
- Each bin holds three finite numbers `[min, max, rms]` with `-16 ≤ min ≤ max ≤ 16` and `0 ≤ rms ≤ 16`. RMS cannot exceed the bin’s peak magnitude beyond the rounding tolerance of `rms ≤ max(abs(min), abs(max)) × 1.000001 + 1e-9`.
- Use `driftUs: []` when drift is unavailable. A nonempty array requires measurements from both decks, `seek: false` and `partial: [false, false]`. Keep at most 21,000 entries and at most `ceil(4 × A.frames / A.sampleRate)`. Each entry is an integer from −2,000,000 to 2,000,000 microseconds or a `null` gap. At least two entries must be numbers. The first measured value sets the baseline and must be zero, even after initial gaps, as in `[null, 0, 23, -12]`.

Reopening or restoring a revision keeps its audio values and gaps. History summaries, receipts and worker recipes omit them. A rerun starts with no saved reviews.

## Saved viewing positions

Each measured review can include `settings.selection` in `Tape.json`. For example, the following selection opens the second matched preview pair and the first graph row with the `v1` metric.

```json
{"previewPair":1,"quality":{"row":0,"metric":"v1"}}
```

Save one preview position (`previewPair` or `gapStep`), a quality position, or both a preview and quality position. Omit `selection` when none is available. Empty objects, extra fields and null values are invalid.

- `previewPair` is a zero-based integer index into this review’s `preview.pairs`. A preview with zero matches has no selectable pair. The two-rate experiment keeps its own `pairIndex`.
- `gapStep` is a zero-based display position that must land on an unpaired step. The viewer counts each confirmed pair once. Before, between and after those pairs, it advances both decks together until one runs out, then advances the remaining deck. A preview with no matches can still save a gap. Both decks need at least one sample.
- `quality` requires exactly `row` and `metric`. The row is a zero-based integer index into this review’s `vmaf_graph.rows`, even when the source frame numbers have gaps. The metric must exactly match a string in this graph’s `columns`. A score summary alone cannot support a graph selection.

`tapedeck open LIBRARY ID VARIANT OUTPUT --review REVIEW_ID` restores the positions saved with the requested review. Omitting `--review` restores the latest review for the chosen track. Earlier reviews without positions reopen unchanged. The history summary and receipt omit the positions.

## Likely neighbors

VideoBench can mark two visually similar neighbors for inspection. With confirmed pairs `[[0,0],[3,3]]`, these settings reopen the second unpaired step. The review still has two matches.

```json
{
  "selection": {"gapStep": 2},
  "likely": {"reason": "similar-neighbors", "starts": [1]}
}
```

The optional `settings.likely` object takes only the two keys shown. Each zero-based start `i` marks pictures `i` and `i+1` on both decks. Their surrounding pairs `[i-1,i-1]` and `[i+2,i+2]` must be consecutive rows in the confirmed pair list. Save a nonempty, strictly increasing list of starts. All confirmed rows must use the same index on both sides. The two ordered clocks must have equal sample counts and differ by at most two microseconds at each index. A seek or a partial, skipped or truncated capture disqualifies these hints.

TapeDeck checks the saved positions and clocks. It does not repeat the visual comparison. Hints add no matches or scores. Pair readings and numbered ratings still refer only to confirmed pairs.

TapeDeck verifies positions, hints, readings, ratings and audio with the rest of the report during recording, reading and restore. A non-null `review_id` supplied with these fields must belong to this tape and track. Queue imports reject `selection`, `likely`, `readings`, `ratings` and `audio` on the queue, source or any variant, including each direct `settings` object.

## Compare two reviews in VideoBench

Open a verified A/B export and expand its TapeDeck heading in **Report**. On the web choose **Pin for comparison** before loading a second export. On the Mac use **Compare with tape…** to choose the second folder. Check the reference, saved pair, capture warnings and cues before comparing scores. Recipe fields appear when the receipt includes them. [Read the walkthrough](https://github.com/groovybits/videobench/blob/main/tools/QUEUE-TAPE.md#compare-two-saved-reviews).

## Picture and transport graphs

In VideoBench, open a measured review, expand **Saved picture** in **Report** and choose a deck and metric. Moving to a paired sample also moves the preview cursor. An unpaired sample shows its own timestamp without creating a score.

The optional `settings.picture` object records `side` (0 or 1), `metric` and two arrays under `decks`. Each source sample has a row in its own preview clock order, including samples outside the pair map. Columns hold whole-picture and peak regional hash distances, mean luma and contrast in thousandths of a code value, near-black percentage in thousandths of a percent, still duration in microseconds and a gap code. Gap codes 0, 1 and 2 mean continuous, capture gap and clock gap. The first row and gap rows have null distances and zero still duration.

Mac TS remuxes can carry `settings.packets` on either or both decks. Each graph describes the chosen program, video PID, PCR PID, original recording size and packet boundaries. Its 96 sections show the video packet count, total packet count, mux errors and maximum PCR spacing in milliseconds. A Mac remux with a saved audio selection also carries the original `audioPID` and an `audio` array of 96 packet counts. They describe the same sections as the video graph. Older saves and video-only copies omit both. Packet counts measure traffic. See the audio levels for loudness. Null spacing means no measured interval. PCR describes the stream clock. Measuring network arrivals requires a separate capture.

Record the original Mac tape folder to add packet measurements. The selected MP4 can travel with the report while the original TS stays with you. Reopening the report uses the selected revision, even for a packet-only review with zero pairs. Keep the TS to switch programs, run another scan or capture a new graph. Queue imports and full-file VMAF reviews exclude these packet graphs. If a reviewed program copy becomes the queue master, [link it to the chosen rendition](recover-program.md) to preserve the connection across restores.

## Full-file VMAF

A measured VideoBench pair can include `settings.vmaf` with schema `videobench.vmaf.v1`. Save a completed VMAF result directly, or include a preview with samples from both decks. For a VMAF-only review, `preview` can be absent or null. The history index counts preview pairs only, so its count is zero. The viewer distinguishes **Preview not run** from a completed preview with zero matches. A pair-specific experiment still requires its preview. The offline run covers the complete A and B files, including any master material outside the preview cues. For example, a two-second preview can accompany a much longer offline measurement. Its frame counts and scores say nothing about preview coverage or the timestamp of a particular picture.

The viewer shows the full-file frame counts, scored frame count, target size, signal and mean scores for NEG, v1 and legacy. Each mean is stored as an integer in thousandths and covers only scored frames. Check which sides assumed BT.709. **HLG code values are diagnostic only. They cannot predict HDR viewing quality.** A dash means that review has no saved value. Older reviews keep their existing preview and omit this section when neither column has scores.

An `identity` kernel means the Mac command-line tool scored the files without scaling. TapeDeck accepts this only for `videobench-mac-vmaf/2` at 1920 × 1080 in `yuv420p`, with at most 64 frames per file. Both inputs must declare BT.709 explicitly.

TapeDeck checks the two ordered source digests against the master and selected variant at record, read, verification and restore. An optional non-null `review_id` must belong to that track on this tape. Only complete file decks qualify. A queue, a live input, a proxy or a selected transport-stream program cannot carry the measurement. Omit `vmaf` when absent. Explicit null, unexpected fields and mismatched media fail validation. The local summary omits VMAF source digests, model identifiers and software versions. The archived summary retains the exact models, versions, pixel format and scaling kernel. Queue imports reject `vmaf` and `vmaf_graph` on the queue, source or variant, including their direct `settings` objects.

### Saved quality graphs

A review may store `settings.vmaf_graph` alongside a valid `settings.vmaf`. In VideoBench, open the saved tape and choose **View saved graphs** in **Report** to inspect the scored pairs or export CSV. A review without graph rows still opens with its saved summary. The TapeDeck viewer shows summaries only.

The graph object has exactly three fields.

| Field | Required content |
| --- | --- |
| `schema` | `videobench.vmaf-graph.v1` |
| `columns` | Metric names in the order below. Exclude frame indices and hash distance. |
| `rows` | One array per scored pair, in order. Each array is `[a, b, distance, ...metrics]` with one number per column after the first three entries. |

The first ten columns in order are `neg`, `v1`, `legacy`, `psnr_y`, `psnr_cb`, `psnr_cr`, `float_ssim`, `cambi_full_reference`, `cambi_source` and `cambi`. Append any subset of these diagnostics in order, without repeats — `integer_adm2`, `integer_aim`, `integer_vif_scale0`, `integer_vif_scale1`, `integer_vif_scale2`, `integer_vif_scale3`, `integer_motion2`, `integer_motion3`.

TapeDeck checks the following before accepting the graph.

- Each file has 1–4,096 frames. Row count equals `vmaf.scored`, from one through the smaller file count. Zero-based frame indices are integers below the respective `vmaf.counts` values and increase strictly on each side. Gaps stay unscored. Hash distance is an integer from 0 to 64.
- Every metric is finite and has magnitude at most 10,000. The three VMAF scores must each lie between 0 and 100. For each model, sum in row order, divide by row count and multiply by 1,000. Round to the nearest integer, with ties up. This must equal its `mean_milli` value.
- Target dimensions are even and each is 180–1,920 pixels. The shorter side is at most 1,080 and the longer side at least 320. Width × height × the larger frame count cannot exceed 943,718,400. The stricter `identity` limits above still apply.

These are archive validation limits. The scorer may have tighter limits. Omit `vmaf_graph` if unavailable. A null, malformed or inconsistent graph fails validation. TapeDeck checks the saved values and their means without decoding the videos or running VMAF again.

[Reproduce the integration test](../CONTRIBUTING.md#check-the-videobench-exchange)
