# Check a cut for an outlet

The 0.7.0 release candidate keeps a private decision for **one reviewed rendition**. It works offline. The decision records what an operator approved for broadcast, live streaming, catch-up and on-demand viewing. It never publishes, schedules, grants viewer access or enforces DRM.

A successful `rights-check` requires the exact tape ID, variant, saved decision ID and outlet. **Treat any error or nonzero exit as ineligible.** A draft, an omitted outlet, a different cut or missing evidence cannot pass. A successful `rights-show` only means the decision could be verified.

## Choose the evidence

[Record a measured pair](workflows.md#measure-and-record-a-pair) first. Set `td` to the TapeDeck binary and `ID` to the resulting tape ID. Pick the specific review you examined, even when the same encode has several results.

```sh
td="$PWD/target/debug/tapedeck"
ID='paste-the-reviewed-tape-id'
"$td" reviews ./library "$ID" VB01
REVIEW='paste-the-full-review-id'
"$td" open ./library "$ID" VB01 ./inspect-cut --review "$REVIEW"
```

Inspect the saved result and warnings before deciding. TapeDeck checks file identity and review consistency. The operator judges quality and confirms the underlying permissions.

## Record and check

Save this example as `rules.json` in a private working folder. Use stable catalog IDs you control for the title and episode. Use the same IDs for both cuts of one episode. Each ID starts with an ASCII letter or digit, permits letters, digits, periods, hyphens and underscores and has at most 64 characters.

```json
{
  "title_id": "evening-show",
  "episode_id": "s01e01",
  "status": "approved",
  "grants": ["broadcast", "catch-up"]
}
```

Choose `draft` while preparing a decision. All four outlets then remain ineligible even if listed. Use `approved` only after the permissions have been confirmed. Each of `broadcast`, `live`, `catch-up` and `vod` may appear once. An empty list denies every outlet.

```sh
"$td" rights-record ./library "$ID" VB01 "$REVIEW" ./rules.json
RIGHTS='paste-the-printed-rights_id'
"$td" rights-show ./library "$ID" VB01 "$RIGHTS"
"$td" rights-check ./library "$ID" VB01 "$RIGHTS" broadcast
```

For this example, `record.eligible` shows broadcast and catch-up as true. Replacing `broadcast` with `live` or `vod` in the last command must exit with status 1. Try a second measured cut with `"grants": ["live", "vod"]`. Keep its separate tape, review and rights IDs. The first decision cannot be used on that cut, even if the variant is also called VB01.

### Optional settings

* TapeDeck copies the original transport program, video PID and available audio PID from the selected **deck B** packet review. For example, to require program 101 and audio PID 257, add `"program": 101, "audio_pids": [257]` to the rules. An unproven or mismatched selection fails. Current packet reports establish at most one audio PID. Leave these fields out for ordinary files without packet measurements. The numbers describe the original transport used for the reviewed copy.
* To identify externally approved captions or artwork, add `captions_sha256` or `art_sha256` with the exact file's 64 lowercase hexadecimal SHA-256 characters. Keep those assets privately and verify their bytes separately before use. TapeDeck records their identities only.
* Use a JSON object no larger than 64 KiB. Unknown fields, duplicate properties, duplicate grants and unsupported outlets fail.

## Recover the decision

Export into a new folder outside the tape. Keep the exported `rights.json` private. Save the expected tape, variant and **rights ID independently** in a trusted record. The rights ID is the SHA-256 of the exact exported bytes. It verifies integrity against your saved ID. It cannot authenticate the person who created the decision.

```sh
"$td" rights-export ./library "$ID" VB01 "$RIGHTS" ./approved-cut
```

Tape backups carry the recordings and reviews. Keep a separate copy of the decision folder. After [restoring the exact tape](native-storage.md) to a fresh library, the following first check must fail. Import only the decision selected by your trusted ID.

```sh
"$td" rights-check ./restored "$ID" VB01 "$RIGHTS" broadcast
```

```sh
"$td" rights-import ./restored "$ID" VB01 "$RIGHTS" ./approved-cut
"$td" rights-show ./restored "$ID" VB01 "$RIGHTS"
"$td" rights-check ./restored "$ID" VB01 "$RIGHTS" broadcast
```

The local copy lives at `LIBRARY/rights/RIGHTS_ID/rights.json`, outside every tape. Operations verify the complete tape, including all media and review bytes. TapeDeck rebuilds the decision against the exact selected review and compares the result with the pinned record. It reports the title, tape ID, rendition ID (tape ID plus variant), media and review digests, rules and all four results.

Existing records are never overwritten. A new review creates a new tape revision and needs its own decision. Changing rules for the same cut also creates a new rights ID. There is no automatic choice of the latest decision, revocation, expiry or legal clearance check. Keep control of which ID is currently authorized. Earlier IDs remain verifiable historical records.

## Verify the source of a queue rendition

For a complete example with separate decisions, [recover a program and two encodes](recover-program.md).

Use this check when a reviewed copy of one transport program on deck B became the queue master. Keep the two rights IDs from the decisions for those exact reviews. The title and episode IDs must match. Display titles may differ. TapeDeck checks the verified lengths and SHA-256 digests of source B and the queue master and keeps the program and PIDs on the source side only.

```sh
"$td" source-link ./library "$QUEUE_RIGHTS" ./library "$SOURCE_RIGHTS" ./program-link
LINK='paste-the-printed-link_id'
```

Retain the private `program-link/source-link.json` file separately from the trusted link ID. After restoring each tape and importing its own rights record, run the following command. Use the same library twice if both tapes are together.

```sh
"$td" source-check ./restored-queue ./restored-source "$LINK" ./program-link
```

A successful check reproduces the same record from both verified reviews. It confirms the saved media match. Drafts can be linked. The check grants no permission, copies no packet measurements to the encode and makes no claim about the original multiplex beyond the saved review. Run `rights-check` for each rendition and outlet independently.
