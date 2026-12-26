# Save a TapeDeck recording in private MinIO or S3

**TapeDeck 1.1.0 backs up the selected tape and its reviews.** Keep exported [outlet decisions](rights.md#recover-the-decision) and [source links](recover-program.md) separately, with their IDs in a trusted record. Restoring a tape alone grants no outlet eligibility.

Local TapeDeck operations need no cloud account. An explicit save transfers the selected tape’s title, master, variants and checksums to the configured bucket. Use recordings you have permission to store there. Keep a separate copy of the **tape ID** from ingest and the prefix you choose. The ID pins the exact manifest required for restore.

The native Rust client talks directly to the S3 API using [object_store](https://docs.rs/object_store/0.12.5/object_store/aws/). No storage command-line utility is needed. The player does not receive credentials.

## Try a backup and open the recovered tape

The native TapeDeck command runs on the computer that holds your files. The browser shelf is separate. Keep storage credentials in the native process environment and out of the browser. For your first run use a short generated recording. The following commands start in the TapeDeck checkout and require Rust and FFmpeg with libx264.

### 1. Choose a new library

```sh
cargo build --locked
td="$PWD/target/debug/tapedeck"
demo=$(mktemp -d)
cd "$demo" || exit 1
pwd
"$td" setup ./library
ffmpeg -v error -n -f lavfi -i testsrc2=s=320x180:r=24:d=2 -an -c:v libx264 original.mp4
ffmpeg -v error -n -i original.mp4 -an -c:v libx264 -crf 30 small.mp4
"$td" add ./library "First tape" original.mp4 small.mp4
```

Keep the printed folder path and copy the 64-character `id` into the `ID` shell variable. For example, use `read -r ID`, paste the ID alone, then press Return. This example uses temporary storage. For permanent work choose a private folder outside a sync service. If a file changes during a read, finish syncing before trying again.

### 2. Include a measured comparison if you have one

For a recording-only test, skip this step. To keep an actual measurement, run `"$td" open ./library "$ID" VB01 ./comparison`. Open that folder in VideoBench on Mac, compare the clips and save the local tape to a **new** folder. Set `MEASURED` to the saved folder path. Then run

```sh
"$td" record ./library "$ID" VB01 "$MEASURED"
```

**Replace `ID` with the new revision ID from record.** The new revision keeps the original recordings, numeric preview, time cues, unpaired samples and review history. The original revision stays unchanged. [See what survives](reviews.md#which-evidence-survives).

### 3. Check private storage and recover a second copy

[Configure the bucket](#configure-the-destination) in the same shell. For local development you can [start isolated MinIO](#optional-development-minio) in another terminal. Use an existing private bucket and a prefix set aside for the test.

```sh
prefix=studio/first-tape
"$td" check-store "$prefix"
```

A successful check reports `marker_verified`. It conditionally creates and reads back one short, fixed marker at `PREFIX/v1/connection-check.txt`. It leaves that marker in place for retries, sends no recording and never lists the bucket. If the marker differs, choose a new prefix. A successful check establishes access to that marker. The backup verifies the actual tape.

The next command sends the selected tape and its saved measurements. Reserve enough free space for another complete copy. The destination folder must **not exist**.

```sh
"$td" backup ./library "$ID" "$prefix" ./recovered
"$td" open ./recovered "$ID" VB01 ./reopened
```

Look for `verified` set to true. Keep the tape ID, prefix, bucket and endpoint separately from the recordings. The receipt reports the new folder, number of encodes, number of saved reviews and last reviewed variant. A review count of zero means you backed up a revision without a measured preview. Open `./reopened` in VideoBench and check the selected pair and cues before relying on the backup.

If an upload stops, repeat `"$td" save ./library "$ID" "$prefix"`. If only the recovery stopped, skip that upload. Use `"$td" restore ./retry "$ID" "$prefix"` with an unused folder and check `"$td" verify ./retry "$ID"`. No existing tape needs to be removed.

## Upgrade and roll back a library

TapeDeck 1.1.0 can read earlier 1.0.0 libraries. Keep new SVT-AV1 and hardware queue imports in a separate library if you may need to return to 1.0.0. The older reader cannot validate those recipes. Restore the original IDs into a fresh folder for rollback.

1. Keep the previous TapeDeck executable. Run `tapedeck list LIBRARY` and save each revision ID you want to recover. Repeat the backup above for each ID using a fresh recovery directory. Keep the IDs and backup locations together in a separate record.
2. Use the new version to [restore](#save-and-restore) the saved IDs into an empty library. For each ID, run `tapedeck verify LIBRARY ID`. Reopen a reviewed pair and check its measurements and ratings. For an imported queue, [export the recipe](workflows.md#rerun-a-recipe) and check the settings.
3. Back up new work under its own revision IDs. To roll back, use the previous executable to restore the original IDs into another empty library. Verify that copy before resuming work. Keep the upgraded library until you have accounted for any reviews added since the upgrade.

A revision contains its recording files and recorded reviews. Back up earlier IDs individually if you need to open them as separate tapes. Browser-only ratings and saved results stay in that browser profile. [Record the reviewed pair](workflows.md#measure-and-record-a-pair) before backup to include its saved ratings.

## Optional development MinIO

Use a new, isolated store for local development. The following one-time setup creates two random credentials outside the checkout. It stops if the directory already exists, so it cannot replace an existing login.

```sh
export TAPEDECK_MINIO_SECRETS_DIR="$HOME/.config/ensomnia/tapedeck/minio"
(
  set -eu
  umask 077
  mkdir -p "$(dirname "$TAPEDECK_MINIO_SECRETS_DIR")"
  mkdir "$TAPEDECK_MINIO_SECRETS_DIR"
  cd "$TAPEDECK_MINIO_SECRETS_DIR"
  openssl rand -hex 12 > root-user
  openssl rand -hex 32 > root-password
  chmod 0444 root-user root-password
)
```

Keep the containing directory private (mode 0700). File-backed Compose secrets may retain host permissions inside the container. The two read-only files must be readable by the service account (UID 65532). The private directory prevents other host users from traversing it. Keep the files with this store and never put them in the checkout or the tape library.

From the repository root, export the same directory path in each new shell and start the service.

```sh
export TAPEDECK_MINIO_SECRETS_DIR="$HOME/.config/ensomnia/tapedeck/minio"
docker compose -f compose.minio.yaml up -d --build
```

Compose receives only the directory path. The entrypoint reads the mounted files and sets the root variables for the MinIO process. Missing, unreadable, empty or multiline inputs stop startup. Use one printable ASCII token per file, with an optional final line feed. The user needs at least three characters and the password at least eight. The generated values above exceed both limits.

The API listens on `http://127.0.0.1:19070` by default. Set `TAPEDECK_MINIO_PORT` to change the local port. Use your S3 administration tool to create a private bucket and dedicated client credentials for the steps below. Keep the root account for administration. The service uses its own named volume. Stop it with `docker compose -f compose.minio.yaml down` to retain the volume.

Run `sh scripts/test-minio.sh` with OpenSSL available for a local entrypoint check using generated files and a stub. This check starts no storage service.

## Configure the destination

Use an existing private bucket with a dedicated prefix on a trusted service. Allow object reads and conditional writes there. The client never needs to list or delete objects, modify permissions or create buckets. The provider must enforce [conditional creates with If-None-Match](https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html). The client uses path-style requests.

| Environment variable | Setting |
| --- | --- |
| `TAPEDECK_S3_ENDPOINT` | HTTPS API origin, e.g. `https://minio.example.net:9000`. For isolated development, HTTP is allowed only at `127.0.0.1` or `[::1]`. |
| `TAPEDECK_S3_BUCKET` | Existing private bucket name |
| `TAPEDECK_S3_REGION` | Signing region. Defaults to `us-east-1`. |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | Dedicated credentials provided through your secret manager |
| `AWS_SESSION_TOKEN` | Include only when using temporary credentials |

Keep keys out of command arguments, source files and tape folders. Use the API origin without a bucket, path, query or embedded login. A prefix such as `studio/experiments` identifies a folder inside that bucket. It accepts ASCII letters, digits, periods, hyphens, underscores and slash-separated components. Empty components and traversal are rejected.

## Save and restore

Set `TAPE_ID` to the 64-character lowercase ID from ingest. Replace the example directories and prefix with your own. The first command writes to the configured private bucket. The second restores into a separate local library.

```sh
tapedeck save ./library "$TAPE_ID" studio/experiments
tapedeck restore ./restored "$TAPE_ID" studio/experiments
```

## Integrity and recovery

- Save verifies the local tape first. It reads only declared recordings and [numeric reviews](reviews.md), splits each member into parts of up to 8 MiB and writes to `PREFIX/v1/TAPE_ID/media/FILE_SHA256/PART_NUMBER`. Part numbering starts at zero.
- For a member larger than 8 MiB, TapeDeck makes an extra local pass to verify the file and record a checksum at each part boundary. It checks the bytes again before sending each part. This keeps a local edit from occupying the original part’s storage key.
- Each conditional write is read back and compared. This adds download traffic. An interrupted save can resume with the same command. Identical parts are reused and a conflict stops the operation. The client leaves partial objects private for a retry. It never overwrites them.
- The final object `PREFIX/v1/TAPE_ID/tape.json` marks completion. Restore checks its digest against the requested tape ID and validates the filenames before opening a staged output. It checks the length and digest of each reconstructed member and the structure of each review before publishing the whole tape. Choose a destination library that does not already contain that ID.
- If the source changed, recover the original bytes from a trusted copy and run `tapedeck verify LIBRARY ID` before retrying. Keep edited footage as a new tape. If the store already contains a conflicting part from an earlier upload, save the verified tape under a fresh prefix. Keep the new prefix with your ID. TapeDeck never replaces an existing object.
- Keep originals until you have restored and verified a separate copy. The tape ID detects changes relative to the ID you retained. Treat an ID supplied by someone else as untrusted until you confirm its source.

Run `cargo test --locked --lib remote::` for offline tests with an in-memory object store. They cover interrupted transfers, conflicts, damaged media, forged paths, unknown files and an existing destination. They need no bucket or private recording.
