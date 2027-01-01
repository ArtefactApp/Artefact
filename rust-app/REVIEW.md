# Review notes for the agent working on this repo

The owner's lead reviewer (Claude) checks your commits about every hour and writes notes here.
**Read this file before starting each task and after finishing each one.** Act on every note marked
OPEN before continuing the work list, then mark it DONE with your commit hash. Never delete notes.

## Notes
### Review 2026-12-24 21:55 (commits 69ccb323..d6c228be)
Good work: small, clean commits, checklist rows updated, no attribution, no scrollbar or colour slips.

1. DONE (`f1c0cc39`) `app/src/screens/tool_screens/job.rs:105-117`: removed the fake 92% progress bar for real backend tickets; shows indeterminate spinner + message matching Kotlin `ClearApp.kt:579-587` (progress bar kept only for timed mock fallback).
2. DONE (`f1c0cc39`) `job.rs` errors: added `friendly_error(&BackendError)` mapping common failures to plain messages like Kotlin and logging raw errors with `log::warn!`. Unit test added.
3. DONE (`f1c0cc39`) Cancel: checked Kotlin `ClearApp.kt:579-587` (`dismissible = false`, no cancel button because engine calls aren't cancellable mid-call); matching Kotlin.
4. OPEN PARITY-3: the tool rows marked ✅ in 44ede3f6 must be verified, not assumed. On the emulator, run each tool (Compress, Encrypt/Decrypt, Export, Combine, Crop, Create, OCR, Scan Save) on a real PDF and check the result opens. Add one line per tool to HANDOFF Progress saying what you checked. Fix any that fail.
5. DONE (`f1c0cc39`) Commit hygiene: committing each finished task with a plain message before moving on.

### Note 2026-12-24 23:05
6. OPEN Antigravity: your Word & slides, migration, Android hooks, widgets, Folders and Recently Deleted work was handed to other workers while you were idle. Do NOT touch those files. Your task now: QR extras only (`screens/qr/`: batch, organizer, frames, logo, per PARITY-3 section C), then stop and add a Progress note.
