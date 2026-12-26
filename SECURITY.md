# Using a private library

Use a dedicated directory on a trusted computer. The viewer is read-only and bound to IPv4 loopback. Other local users and processes can still contact it while it runs. Stop it when finished. Do not expose it through a public proxy or publish a media directory.

TapeDeck checks the manifest against the tape ID, restricts playback to declared files and rejects links and parent traversal. Run `verify` for a full content check. A digest identifies bytes. It does not establish provenance or make untrusted media safe to decode.

Four commands use the configured S3 endpoint. `check-store` writes and reads a test marker without media. `save` uploads the selected revision. `restore` downloads it. `backup` uploads, restores into a new local folder and verifies that copy.

Keep secrets outside the repository, build context, recordings and support messages. Use the [storage guide](docs/native-storage.md). Report problems privately to the repository maintainer with a minimal synthetic example. Avoid including private media or account details.
