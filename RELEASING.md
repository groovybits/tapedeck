# Maintaining TapeDeck in Perception Studio

The [VideoBench release checklist](https://github.com/groovybits/videobench/blob/main/RELEASE-CHECKLIST.md) coordinates Perception Studio. Use the [roadmap](https://ensomnia.net/lab/roadmap/) to find the next milestone. For example, the 1.1.1 web player uses the 1.1.0 suite manifest. Leave the suite tags in place for a web-only patch.

Start with `git status --short --branch` and `git rev-parse HEAD`. Preserve existing work. Follow [CONTRIBUTING.md](CONTRIBUTING.md) on a focused branch from current `main`. Link related pull requests and merge to `main` after review and checks. For a backport, confirm the maintenance branch (for example `release/1.1`) and open a separate pull request linking the original commit.

## Check an upgrade

Use [the development tools](CONTRIBUTING.md#test-tapedeck) and the coordinated VideoBench checkout at `../videobench`. Work with generated clips in disposable libraries. Run these checks from the TapeDeck root.

```sh
make wasm
cargo fmt --check
make test
target/debug/tapedeck --version
python3 -IB scripts/test-review.py ../videobench
```

Review any change to `web/catalog.wasm`. Run `make browser` for viewer changes. The [exchange test](CONTRIBUTING.md#check-the-videobench-exchange) reopens saved pairs and checks a replay against all 24 decoded pictures and their presentation times. For storage changes, rehearse a restore with the previous CLI and the isolated MinIO test image described there. Record which paths you exercised.

## Coordinate a stable release

1. For a new TapeDeck version, align [VERSION](VERSION), `Cargo.toml`, `Cargo.lock` and CLI output. Update README, [storage compatibility](docs/native-storage.md#upgrade-and-roll-back-a-library), [changelog](CHANGELOG.md) and [release entry](.github/RELEASES.md).
2. Give VideoBench the tested commit and version for `components.gallery` in `suite.json`. Verify the [native checks](.github/workflows/validate.yml) on macOS and Linux. TapeDeck has `publish = false` and ships separately from the two Homebrew formulae.
3. Follow the suite checklist for authorized tagging. Verify this repository’s tag before VideoBench publishes. For 1.1.0, compare `git rev-parse "suite-v1.1.0^{commit}"` with `components.gallery.revision` in the suite manifest.

After VideoBench publishes the stable release, set [published-suite](.github/published-suite) to the exact tag in a separate change to `main`. The [notes workflow](.github/workflows/release-notes.yml) checks the existing tag and manifest pin. Verify the public [GitHub release](https://github.com/groovybits/tapedeck/releases) against [the entry for that tag](.github/RELEASES.md).

## Resume or recover

Leave the next maintainer or agent the branch, commit, pull request, suite tag, checks and results, publication links, blocker and next action. Recheck each channel before retrying a failed step. Keep published tags fixed. For [library rollback](docs/native-storage.md#upgrade-and-roll-back-a-library), restore the original revision IDs into a fresh folder with the previous executable. Verify each restored tape and reopen a reviewed pair. Preserve the upgraded library and new reviews.
