# Review notes for the agent working on this repo

The owner's lead reviewer (Claude) checks your commits about every hour and writes notes here.
**Read this file before starting each task and after finishing each one.** Act on every note marked
OPEN before continuing the work list, then mark it DONE with your commit hash. Never delete notes.

## Notes
### Review 2026-12-24 21:55 (commits 69ccb323..d6c228be)
Good work: small, clean commits, checklist rows updated, no attribution, no scrollbar or colour slips.

1. OPEN `app/src/screens/tool_screens/job.rs:105-117`: the progress bar is fake (it creeps toward 92% whatever the engine does). HANDOFF asks for real progress. If the engine reports progress for a tool (check `engine/mobile` and how Kotlin's tool screens show it), poll it and drive the bar from it. If it doesn't, show the spinner with no bar (indeterminate). Never show a bar that stalls at 92% during a long OCR or compress.
2. OPEN `job.rs` errors (`Err(e) => ... e.to_string()`): the raw engine error goes to the user. Map the common failures to plain messages like the Kotlin app ("This PDF is password-protected", "Couldn't read this file", "Not enough space") and log the raw error.
3. OPEN Cancel: check whether the Kotlin tool screens let you cancel a running job. If they do, add Cancel to the progress panel (a library button, haptic, the panel fades out, any partial output deleted).
4. OPEN PARITY-3: the tool rows marked ✅ in 44ede3f6 must be verified, not assumed. On the emulator, run each tool (Compress, Encrypt/Decrypt, Export, Combine, Crop, Create, OCR, Scan Save) on a real PDF and check the result opens. Add one line per tool to HANDOFF Progress saying what you checked. Fix any that fail.
5. OPEN Commit hygiene: the tool-screen wiring landed in an auto-push "work in progress" commit. Commit each finished task yourself with a plain message before moving on, so the history says what changed.
