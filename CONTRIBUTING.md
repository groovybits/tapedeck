# Test TapeDeck

Use stable Rust, Node.js and a macOS or Linux system. The native build embeds the viewer and the checked-in WebAssembly search module.

```sh
rustup target add wasm32-unknown-unknown
make wasm
cargo fmt --check
make test
make
```

The Rust tests use temporary files and an in-memory object store. They cover corrupt data, undeclared members, interrupted writes, conflicting content, retries, byte ranges and loopback origin checks. The Node test verifies the import-free search module, Unicode and invalid inputs.

For playback checks, put FFmpeg with libx264 on PATH. Install Playwright with Chromium and WebKit in a separate development environment. Set NODE_PATH to its node_modules directory and CHROME_PATH to an H.264-capable Chromium executable if needed. Run `make browser`. The test generates silent clips, starts the server on a free local port, checks range responses, switches variants and inspects decoded pictures in desktop and mobile layouts.

Use generated fixtures for development. Keep private inputs, storage, credentials and test outputs outside Git.

## Check the VideoBench exchange

Build the CLI first. Use Python 3.10+, FFmpeg with libx264, FFprobe and a trusted VideoBench checkout. This check creates a synthetic two-second master, encodes four variants, saves a numeric preview fixture with a gap, removes the temporary inputs, then opens each pair in a separate process.

```sh
python3 -IB scripts/test-review.py /path/to/videobench
```

On macOS add `--native` to compile the actual VideoBench tape reader with Swift and check the saved cues and sample map. Use `--minio-image LOCAL_IMAGE` for the optional isolated storage check. Supply a trusted, locally built test image containing `/usr/local/bin/minio`, `/usr/bin/python3` and boto3. It runs with Podman by default or `--engine docker`, an empty in-memory data mount and fresh credentials. It preloads the first part only, checks that incomplete restore fails and confirms a retry preserved the first part's metadata. The resulting restored tape must match the local original, including every review. No live bucket or archive is needed.
