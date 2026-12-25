# TapeDeck in Perception Studio

[Suite roadmap](https://github.com/groovybits/videobench/blob/main/ROADMAP.md) · [Run TapeDeck](README.md) · [Test it](CONTRIBUTING.md)

## 0.2.3 · Save and reopen a verified comparison

- [x] Build the native Rust library, local playback server and WebAssembly title search.
- [x] Import and verify the master and all variants from one VideoBench queue export. Switch versions at the correct time for an excerpt.
- [x] Save and restore a verified tape using private MinIO or S3 storage. Resume incomplete saves.
- [x] Keep recipes, track receipts, numeric previews and review history alongside the verified media. [Reopen a selected comparison](docs/reviews.md) in VideoBench.
- [x] Recover a partially uploaded revision in isolated MinIO, verify every restored member and reopen all four variants after the source queue is gone.

## 0.3 · Connect the library and encoder workers

- [x] Show queue status, cancellation and recovery. Confirm that four variants from two workers survive a worker restart without duplicate results.
- [x] Connect the standalone library to the suite's web, desktop and container workflows. Keep existing storage intact.

## 0.4 · Frame review

Recheck the saved frame and gap positions against the fixed practical comparisons as the matcher improves. Keep presentation time separate from the alignment decision.

## 0.5 · Public readiness

Use the [native storage guide](docs/native-storage.md) to create a library, check the storage connection and restore the measured revision into a new location. Reopen the master, variants and saved review after a worker restart. Browser saves remain local to the profile unless explicitly exported.

## 0.6.0 · Resume an interrupted backup

TapeDeck checks the original part before each upload. When a recording has changed, verify the source before retrying. The [storage guide](docs/native-storage.md) covers recovery into a new library.

## One program for broadcast, streaming and on-demand viewing

Imagine a show premiering at 8 pm. The station sends the same approved version to a transmitter and to a live streaming channel. At 9 pm the episode appears in the catalog for viewers who have access. If an online license excludes one segment, the broadcast continues while online viewers get an approved replacement. Each output has its own history.

| Target | What to build | How to demonstrate it |
| --- | --- | --- |
| **0.7.0 candidate** | Link a reviewed program copy to an encode and record separate outlet decisions for each rendition. | Restore both tapes, import the decisions, verify the source link and test each outlet. A draft or an omitted grant must fail the local check. |
| **0.8.0** | Send the same program to MPEG-TS and adaptive HLS together. Keep unrelated services separate. Verify clocks, keyframes, audio, captions, ad markers and metadata. | Play a selected program through both paths. Switch rendition while monitoring the broadcast output. Recover each independently. |
| **0.9.0** | Schedule a premiere, repeats, catch-up and expiry with explicit time zones. Preview eligibility by viewer, channel, region and time. Route a blackout slate or substitute independently per output. | Rehearse a restricted segment, a schedule correction and an expired grant. Check both recordings against the as-run log and verify the online schedule after restart. |
| **1.0.0** | Prove simultaneous station and streaming operation under load. Verify access enforcement on the origin and recheck permission when playback renews. | Interrupt one destination, restart the scheduler and restore the library. Verify continuity on the other output, no duplicate events and no unauthorized access to restricted files. |
| **1.1 proposal** | Launch a viewer service with accounts, groups and subscriptions or invitations. Browse permitted series, episodes, live channels and upcoming releases. Add search, a watchlist, resume and a program guide. Deliver through an optional CDN in front of a private origin. | Two accounts see different catalogs and playback choices. Test release, expiry, revocation, cached playlists, direct segment links, subtitles and artwork. A stale URL must stop granting access within the documented policy window. |

Keep the original, private measurements, unpublished cuts and credentials outside the delivery catalog. A viewing grant is separate from edit, export or scheduling permission. Only approved renditions and metadata enter delivery. Review provider, region, cost, rights and any content protection requirements before a real launch.

## 0.7.0 · Reproduce an experiment

**Release candidate.** Compare saved reviews of the same encode, reopen a selected pair or gap and inspect the available picture, audio, packet and VMAF evidence. Export a checked recipe to repeat one encode or a full sweep. Each new review has its own ID.

The [two-encode recovery exercise](docs/recover-program.md) uses one program with stereo audio, one AAC encode and a video-only encode. Restore the source and queue tapes into fresh libraries. Check the original program and PIDs, both saved reviews and the separate decisions for broadcast, live, catch-up and on-demand viewing.

Keep decisions and source links outside the media backup. A packet review can identify one selected audio PID. Caption and artwork references are file digests only. Delivery, scheduled expiry and viewer access enforcement remain future work.

## 0.8.0 · Broadcast and streaming exchange

Keep track of the selected program and its clocks, audio, captions and cues as it moves from MPEG-TS to HLS and back.

**Planned local recording option.** Start a phone camera, desktop webcam or screen recording from either VideoBench tuner. Choose a front or rear camera, or share a supported screen, window or tab. Ask for permission when recording starts, show a preview and stop control, and leave the other tuner running if access is denied or sharing stops. Keep the finished clip local for comparison, VMAF and saving to TapeDeck. These inputs are planned for 0.8.0.

**Available today** · [Reopen a measured pair](docs/workflows.md#measure-and-record-a-pair) in VideoBench and [share an exported report](https://github.com/groovybits/videobench/blob/main/SHARING.md). TapeDeck's S3 and MinIO commands keep backups private.

**Sharing goals for 0.8.0** · Choose a saved review and prepare a static copy or a link to recreate the comparison in VideoBench. Check the selected revision, cues and measurements before sharing. Keep ratings optional and source recordings private by default. Verify a free local handoff and a post with a restricted link from the author's own file service.

## 0.9.0 · Recording and playback

Check the selected program, track timing and actual encoded file when reopening the master and its copies. Preserve the previous review on cancellation. Test two different variants and confirm their reports and ratings remain separate.

## 1.0.0 · Install and recover

Follow the illustrated README from a clean checkout. Create and reopen a test tape, compare the result with the example, and verify the wiki, bug form and developer instructions against the released build.

Verify a clean installation, an upgrade and a rollback with a populated library. Compare the media, settings and reviews after restoring from an independent backup. Follow the [Perception Studio release plan](https://ensomnia.net/lab/roadmap/#road-to-1-0).

## After 1.0.0 · Station rehearsal

Use the same tape IDs to rehearse a station schedule. Include timed starts, pre-rolls, commercial breaks, IDs, slates, live holds, return cues, a fallback for missing media and a record of what actually played. Check a recording of the rehearsal against the schedule before enabling live output.
