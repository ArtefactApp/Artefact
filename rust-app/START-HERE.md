# Start here: continuing the Rust Artefact app

This page is the entry point for any agent or person picking up the work. Read it first, then follow the links.

**Last updated:** 2026-12-24 23:58 IST.

## Current status (2026-12-24 23:58 IST)
| Checklist | ✅ done | 🟡 partial | ❌ missing |
|---|---|---|---|
| PARITY-1 | 171 | 39 | 28 |
| PARITY-2 | 161 | 61 | 22 |
| PARITY-3 | 147 | 54 | 68 |
| **Total** | **479** | **154** | **118** |

**Lanes running:**
- Claude (Sonnet): PDF text editing, all remaining (images, lists, underline, partial styles, spell check, paper colour) - screens/viewer/edit/**
- Claude (Sonnet): viewer gaps, PDF tabs, bookmarks, digital IDs in signing - screens/viewer (not edit/aloud/reading/present), pages, sheet
- Claude (Sonnet): read aloud + reading mode checks, line height, remembered state - viewer/aloud.rs, reading.rs, present.rs, select.rs
- Claude (Sonnet): Word tables/images, office share/print, Folders chip, Add to folder, own-picture icons, reorder - screens/office, folders
- Claude (Sonnet): home, Files, Tools leftovers (Split PDF, pickers, Customize dock, locked notes, toast actions, mascot, RTL) - screens/home, files, tools, onboarding
- Claude (Sonnet): QR torch/zoom buttons, QR checks - screens/qr
- Claude (Sonnet): Scan, read-aloud player + notification, voice notes, thought of the day - scan.rs, screens/audio, voice
- Claude (Opus): Android - paused until the owner's APK is installed, then emulator check, background voice notes, widget polish - rust-app/android/**, host.rs
- Codex: note, mind map, to-do, then Settings small rows (D:\Artefact-codex, branch codex-minor, merged by Claude)

**Landed in the last 15 minutes:**
- ed9dff90 Rust app: work in progress at 23:58 (some code may be incomplete)
- 73848f4d Viewer selection menu: Edit text opens the editor at that paragraph, Bold toggles the words bold in the page
- 0acf678b Home, Files, Tools: adaptive columns, shelf swipe, document picker, Split PDF, locked notes, Edit photo and Export voice rows, Name it toast action, Home shortcut, audio import
- 16066158 QR scanner: torch button and zoom slider while the camera is on
- cec84956 START-HERE: current status
- cacb1a77 Scan: gallery photos (EXIF turn, edge detection, looks on the real picture), Auto-detect only when edges found, no page cap
- 47488301 Handoff: viewer lane progress
- 86f2bd4c Edit PDF: pictures, underline, lists, partial styles, spell check, paper colour, Bold from selection
- ff0b6991 Android: read aloud's idle checks as method references (javac)
- 38cd0494 Viewer: tab count button, saved and renamable bookmarks, Customize toolbar, eraser in Draw, image-only Find notice; sheet column and row resize
- 73c2781c Viewer: Reading Mode and read aloud remembered (remember.rs), line height 1.5, keep screen on; PARITY-2 rows 5, 6, 14
- 2a4cfa65 Handoff: Android hooks and home-screen widgets
- 274d7cf4 Handoff: office, Kotlin import, folders and Recently Deleted progress
- 8c62737d Recently Deleted: Kotlin dialog layout (Recoverable until date, Restore and Delete permanently, Delete permanently confirm, No recently deleted files); in the Today and Thoughts menus too
- f16f9b39 Folders: desk card, folder page (Route::Folder) with its menu, name, cards and empty state; New/Rename, icon and Delete dialogs; Add/Move to folder for notes; PARITY-1 rows
- 6b3dc877 Office: Word page centred, headings from the engine's font size; real-file capture taps the bar and checks Export as PDF
- fea1ba76 QR: keep the logo with codes and designs, read the stamped PDF page back, scroll the library test
- fc5ea114 Viewer: bookmarks and contents sheet, PDF tabs sheet, link taps, Share/Print/Save a copy through the host
- 97b13aa5 Store: the viewer's Reading Mode and read-aloud place are kept (ViewerPrefs)
- 40578537 QR tools: styled artwork, editor, PDF and stamp output, batch tab, designs, scan history, persisted library

## What this is
The Android app **Artefact** (Kotlin/Compose, in `android/`) is being rebuilt in **Rust** on the **rust-glass**
UI library, with the existing Rust **engine** (`engine/`) behind it.
- **Layout and fonts** come from the Kotlin app.
- **Look, motion and haptics** come from rust-glass.
- **The bar:** premium, Apple-HIG-level polish, and nothing from the Kotlin app may be missed.

## Where things are
| What | Where |
|---|---|
| Rust app (this work) | `D:\Artefact-rust-ui` — git worktree, branch **`rust-ui`**, remote `origin` = github.com/ArtefactApp/Artefact |
| App crate | [`rust-app/app/`](app/) (`artefact-app`): `src/lib.rs` app, `src/shell.rs` routes and back stack, `src/screens/<screen>/`, `src/kit/` shared widgets |
| Android crate + Gradle project | [`rust-app/android/`](android/) (`artefact-android`); Java bridge in `android/android/src/main/java/com/chethan616/artefact/rustui/`; Kotlin Quick Preview port in `.../com/chethan616/clearpdf/` |
| Engine | [`engine/`](../engine/) (crate `artefact-mobile` in `engine/mobile`); the app reaches it only through [`app/src/backend/`](app/src/backend/) |
| UI library (rust-glass) | `D:\glass\rust-glass-app` — worktree, branch **`app-features`**, remote `artefact`; showcase examples in `examples/showcase/src/pages/` |
| Kotlin app (reference, read-only) | [`android/app/src/main/java/com/chethan616/clearpdf/`](../android/app/src/main/java/com/chethan616/clearpdf/) |
| Kotlin docs and screenshots (older copy) | [`migrate-rust-ui-docs/`](../migrate-rust-ui-docs/): `_BRIEF.md`, `screens/` (35 screen docs), `components/`, `backend/` (engine API), `screenshots/` (`INDEX.md`) |
| Codex's copy | `D:\Artefact-codex` — worktree, branch **`codex-minor`**, merged into `rust-ui` by Claude after review |
| Cloud session branches | `cloud-pdf-edit`, `cloud-viewer`, `cloud-desk` (runs at 4:10, 4:20, 4:30 AM IST on Dec 25); merge into `rust-ui` |

**Never edit:**
- `D:\clearPDF_V2`: the owner's working Kotlin tree.
- `D:\glass\rust-glass`: another session's checkout.

## Read, in this order
1. **[HANDOFF.md](HANDOFF.md):**
   - the rules
   - **who works on what** (file ownership)
   - **APKs only at milestones**
   - the work list
   - the **Progress** log (the newest state is at the end)
2. **[REVIEW.md](REVIEW.md):** open review notes. Fix every OPEN note before new work.
3. **[ARCHITECTURE.md](ARCHITECTURE.md):** the crate layout, the Screen API, the Backend contract and the **Quality rules**, which are non-negotiable.
4. **[REQUIREMENTS.md](REQUIREMENTS.md)** and **[DESIGN.md](DESIGN.md):** contribution rules, look and motion.
5. **[app/src/backend/API.md](app/src/backend/API.md):** the one-page Backend trait. Also `backend/mod.rs`, `engine.rs` (real engine) and `mock.rs`.
6. **[CLOUD-NOTES.md](CLOUD-NOTES.md):** notes on the photo editor, Word & slides, read aloud, voice and quick preview.
7. **The backlog, as parity checklists:** every Kotlin feature and UX detail with its Rust status (✅ / 🟡 / ❌) and file references.
   - [PARITY-1-home-files-settings.md](PARITY-1-home-files-settings.md): app shell, onboarding, mascot, home desk, create dock, Files, Tools, Settings, Liquid glass, languages
   - [PARITY-2-viewer-editing-documents.md](PARITY-2-viewer-editing-documents.md): viewer, More menu, Find and selection, Pages, reading mode, present, quick tools, annotations, PDF text editing, comments, forms, sheets, Word & slides, read aloud in the viewer, quick preview
   - [PARITY-3-notes-tools-audio-qr-platform.md](PARITY-3-notes-tools-audio-qr-platform.md): tool screens, scan, QR, read aloud, voice notes, to-do, mind map, note editor, photo editor, thought of the day, widgets, Android platform
8. **[AGENTS.local.md](AGENTS.local.md):** local agent notes, if any.

## How to continue
1. Run `git log --oneline -20` and read the end of HANDOFF "Progress" to see what was just done.
2. Count the backlog: the 🟡 and ❌ rows in the three PARITY files. Pick rows in **files no other worker owns** (HANDOFF "Who works on what").
3. Match each row to the Kotlin source and the docs, and build it with rust-glass components (see the showcase).
4. Check it:
   - `cd rust-app && cargo build -j 2 -p artefact-app`
   - `cargo test -j 2 -p artefact-app`
   - headless captures with `cargo run -p artefact-app -- --capture captures --route <name>` or `--scenario <name>` (see `app/src/capture.rs`). Look at them.
5. Commit only your paths, with a plain message and **no AI attribution**. Update the PARITY row in the same commit. **Push `rust-ui` after every green step.**
6. At the end, add a dated note to HANDOFF "Progress": what's done, what's left, and what needs a device test.

## Building and testing
- **Desktop:** `cargo run --release -p artefact-app`, using the real engine on Documents/Downloads.
- **Android APK:** `JOBS=3 bash rust-app/android/build.sh`.
  - It holds a lock, so builds run one at a time.
  - It deletes unused ABIs and strips the library.
  - R8 is on, and the native library is stored uncompressed.
  - **Build APKs only at milestones.**
- **Emulator:** `D:\Android\Sdk\emulator\emulator.exe -avd api34`, always `adb -s emulator-5554`. **Never drive the owner's phone.**
- **Local library override:** `rust-app/.cargo/config.toml` points rust-glass at `D:\glass\rust-glass-app`. Never commit it, and never commit a `Cargo.lock` whose only change is a dropped rust-glass `source =` line.

## Owner's standing rules (short)
- Premium UI:
  - **fades everywhere**
  - edge fades
  - no scrollbars
  - no ghost text
  - calm motion
  - haptics
  - controls never shrink after a press
  - Kotlin title fonts
- Exact Kotlin layout. Look, motion and haptics from rust-glass.
- Commits are authored by the configured git user, **with no AI attribution of any kind**.
- **Push every green step** of the Rust port (`rust-ui`, `codex-minor`, `app-features`). Pushing to `main`, opening PRs and replying to issues need the owner's OK.
- Workers: **Claude agents (Sonnet preferred for speed and usage) plus Codex.** Antigravity is out.
- Memory is tight: use at most `-j 2` or `-j 3` per build.

## Parked (owner decided later)
- **The stutter on the phone** needs a frame trace. On the phone, the file `Android/data/com.chethan616.artefact.rustui/files/trace-on` turns the trace on, writing `trace.txt`.
- **App size** (about 76 MB library, about 80 MB installed). Measured:
  - office engines about 9 MB
  - unwinding tables about 9.5 MB
  - the PDF JavaScript engine (`boa`) 2.3 MB
  - OCR 1.2 MB

  `panic = "abort"` and dropping the JavaScript engine were both declined for now.
