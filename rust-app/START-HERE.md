# Start here: continuing the Rust Artefact app

This page is the entry point for any agent or person picking up the work. Read it first, then follow the links.

**Last updated:** 2026-12-25 10:54 IST.

## Current status (2026-12-25 10:54 IST)
| Checklist | ✅ done | 🟡 partial | ❌ missing |
|---|---|---|---|
| PARITY-1 | 216 | 18 | 4 |
| PARITY-2 | 239 | 3 | 1 |
| PARITY-3 | 233 | 32 | 4 |
| **Total** | **688** | **53** | **9** |

**Lanes running:**
- Claude (Sonnet) lane 1: PARITY-1 remaining rows incl. languages on every screen - screens/home, files, tools, settings, onboarding, glass_motion, shell.rs, wallpaper.rs, i18n
- Claude (Sonnet) lane 2: PARITY-3 app rows (tool screens, scan, QR, read aloud, voice, to-do, mind map, notes, photo editor, thought of the day) + last PARITY-2 rows - those screens, viewer for PARITY-2 only
- Claude (Sonnet) lane 3: PARITY-3 K/L (widgets, platform) + Android leftovers - rust-app/android/**, host.rs, widgets.rs
- Rules: compile only when needed, final build+test at the end, no APK until the owner says, docs with every piece. Codex is out of usage.

**Landed in the last 15 minutes:**
- f143d71c Android: Quick to-do floating activity for the shortcut and the tile, quick_todo_close
- c6e95381 Widgets: show the app's rendered glass cards, tick by pixel swap
- d29ea883 Widgets: desk cards rendered offscreen to PNG; fix test placement
- ea81d9f6 Quick to-do panel in Rust; stale parity rows closed
- 1e886716 Saved links screen (desk menu), PARITY-1 rows brought up to date
- a2cacc72 Docs: Android lane status, PARITY K and L rows
- 8b3d7816 Android: Recent widget fanned first pages, To-Do twin pixel-swap ticks, host test with portable paths, platform rows
- 0a3f6cd5 Mind map: read-only preview over a text note
- fb992e47 START-HERE: current status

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
| Cloud session branches | `cloud-pdf-edit`, `cloud-viewer`, `cloud-desk`, `cloud-morning`: all merged into `rust-ui`; nothing left to merge |

**Never edit:**
- `D:\clearPDF_V2`: the owner's working Kotlin tree.
- `D:\glass\rust-glass`: another session's checkout.

## Read, in this order
1. **[HANDOFF.md](HANDOFF.md):**
   - the rules
   - **who works on what** (now one local agent)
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
2. Count the backlog: the 🟡 and ❌ rows in the three PARITY files. Start with "Next steps for the local agent" above.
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
- Worker: **one local agent** (Sonnet preferred for speed and usage).
- Memory is tight: use at most `-j 2` or `-j 3` per build.

## Parked (owner decided later)
- **The stutter on the phone** needs a frame trace. On the phone, the file `Android/data/com.chethan616.artefact.rustui/files/trace-on` turns the trace on, writing `trace.txt`.
- **App size** (about 76 MB library, about 80 MB installed). Measured:
  - office engines about 9 MB
  - unwinding tables about 9.5 MB
  - the PDF JavaScript engine (`boa`) 2.3 MB
  - OCR 1.2 MB

  `panic = "abort"` and dropping the JavaScript engine were both declined for now.
