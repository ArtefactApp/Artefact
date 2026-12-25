# Start here: continuing the Rust Artefact app

This page is the entry point for any agent or person picking up the work. Read it first, then follow the links.

**Last updated:** 2026-12-25 (cloud-morning run: overnight branches merged, four PARITY-3 lanes landed).

## Current status (2026-12-25, cloud-morning, counted by table row)
| Checklist | ✅ done | 🟡 partial | ❌ missing |
|---|---|---|---|
| PARITY-1 | 207 | 20 | 11 |
| PARITY-2 | 239 | 3 | 1 |
| PARITY-3 | 224 | 38 | 7 |
| **Total** | **670** | **61** | **19** |

No cloud or local lanes are running. One local agent takes over from here; `rust-ui` holds everything.

## Next steps for the local agent (in this order)
1. `git pull` on `rust-ui`. Build: `cargo build -j 3 -p artefact-app`; test: `cargo test -j 3 -p artefact-app --lib`
   (328 pass, 62 ignored in the cloud). Examples/`cargo test` without `--lib` did not compile at the last check (annotate_dev).
2. Build the Android APK (`rust-app/android/build.sh`). **None of the new Java has ever been compiled**
   (DocBridge, HostBridge, VoiceBridge, AudioExport, LocalAudioService, TrashCleanup, WindowActivity, manifest); fix errors first.
3. Phone/emulator test the list at the end of HANDOFF.md, and take captures of the new screens (none were checked).
4. Restore what the merge dropped: Text tool scrolls clear of the keyboard, sheet references in any letter case,
   spelling-suggestion order (old code: `git show 52a6622`, and `855c54b` for `viewer/annotate/reveal.rs`).
5. Finish the remaining PARITY 🟡/❌ rows (HANDOFF.md, newest Progress note), languages last.

