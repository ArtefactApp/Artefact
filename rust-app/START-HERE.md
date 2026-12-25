# Start here: continuing the Rust Artefact app

This page is the entry point for any agent or person picking up the work. Read it first, then follow the links.

**Last updated:** 2026-12-25 11:31 IST.

## Current status (2026-12-25 11:31 IST)
| Checklist | ✅ done | 🟡 partial | ❌ missing |
|---|---|---|---|
| PARITY-1 | 221 | 17 | 0 |
| PARITY-2 | 240 | 2 | 0 |
| PARITY-3 | 241 | 28 | 0 |
| **Total** | **702** | **47** | **0** |

**Lanes running:**
- Claude (Sonnet): right-to-left layout, tilted cards and rotated text (rust-glass-app), const-table strings, link chooser - screens/home, tools, settings, glass_motion, photo_editor gesture
- Claude (Sonnet): translate the remaining English strings on every other screen (12 languages)
- Left after these: the partial rows below, mostly waiting on a phone test. No APK until the owner says. Codex is out of usage.

**Landed in the last 15 minutes:**
- fe67d5db PARITY: four stale missing rows corrected (PDF tabs, To-do tile, widgets built; search options n/a)
- 9a29c3e0 Open with chooser for links answered in Java; Edit photo tile row done
- 22140179 i18n: const-table strings (tools, dock, credits) looked up at draw time
- 7f410317 START-HERE: current status
- 062638e3 Quick Preview: make a mind map from an OPML or Excalidraw file
- 98091a60 Photo preview from a note with an Edit menu, photo editor custom fonts, i18n for notes/tools/QR/audio/mind map screens

## Partial rows still open (47, 0 missing)

- PARITY-1: Open in new window (split screen / tablet)
- PARITY-1: Quick Settings To-do tile
- PARITY-1: Home-screen widgets (To-Do, Notes, Recent, Starred)
- PARITY-1: Open-with / share intents into the app, Quick Preview card
- PARITY-1: RTL, TalkBack labels, large font
- PARITY-1: Tilted cards
- PARITY-1: Results title with count, matches starting with the query first, newest first
- PARITY-1: Selection header: close, "n files selected", Share, Combine (>= 2), Remove from recent (Recent tab), Delete
- PARITY-1: Look & feel: To-do tile in Quick Settings
- PARITY-1: Personalization: App lock
- PARITY-1: Reading: Read aloud language
- PARITY-1: Reading: Preferred apps for Quick Preview
- PARITY-1: Reading: Separate PDF cards in Android Recents
- PARITY-1: 12 shipped translations (ar, de, es, fr, it, pt, pt-BR, ru, tr, vi, zh-CN, night resources)
- PARITY-1: Read aloud language page
- PARITY-1: Plurals ("n files", "Delete n files?"), date formats per locale, RTL
- PARITY-1: Screen
- PARITY-2: Reader window brightness override and restore
- PARITY-2: Phone fonts for other scripts
- PARITY-3: Picker launch failures ("No app on this phone can do that.")
- PARITY-3: Entry from Files multi-select (first 12), viewer More, quick tool, Tools tile with picker
- PARITY-3: Save: `doc_create` from images, `page_enhance_camera` per page, OCR if installed, Title info, save, close, ins
- PARITY-3: Process-death restore (`ScanSession` text format, SCAN_STATE)
- PARITY-3: Dock entries: fan "Scan QR" and "My QR code"; capsule shortcut (Voice / Scan QR / New note / None)
- PARITY-3: Torch / flashlight, zoom, beep
- PARITY-3: Output: PDF at a chosen size in mm; insert the code into an existing PDF page at x/y percent (`page_add_image`
- PARITY-3: Library: batch tab: CSV import (label,url, max 300 rows, 1 MB, quoted fields), ZIP of PNGs or PDF contact shee
- PARITY-3: Local audio playback service (notes list player: previous/next/loop, notification)
- PARITY-3: Dock to toolbar morph when opening a note
- PARITY-3: Locked notes (#187): biometric/PIN lock, `lockedFace` on the desk, clipboard guard
- PARITY-3: Markdown file as a note (#136): open a `.md` as one flowing page of blocks (headings, lists, round task ticks,
- PARITY-3: Quick to-do panel (launcher shortcut, QS tile, floating translucent activity)
- PARITY-3: PNG export (4096 px cap), PDF export (one page), OPML write; Downloads + Open action
- PARITY-3: OPML read (`mindFromOpml`), file preview screen with "Make it a mind map", `msg_not_opml`
- PARITY-3: Excalidraw import (`mindFromExcalidraw`), `.excalidraw` file handler
- PARITY-3: Text: Add text, drag with centre snap guide (Lemon), two-finger size and turn, 4 fonts, 3 styles (plain, tag, 
- PARITY-3: Real image source: load the note's file, LightCraft engine `render` / `exportJpeg` (preview 1280 px, debounce 
- PARITY-3: Open an image file (Files, Recent, another app), save as "<name> edited.jpg" to Downloads
- PARITY-3: Sky "Thoughts" aurora wallpaper (`sky_thoughts`)
- PARITY-3: VIEW filters for `.opml` and `.excalidraw` by file name
- PARITY-3: `QuickTodoActivity`, `QuickTodoRelay`, `QuickTodoTile` (Quick Settings tile, ic_tile_todo)
- PARITY-3: `TrashCleanup` job service (recently deleted purge)
- PARITY-3: `QrScannerActivity` (zxing, fullSensor)
- PARITY-3: Permission USE_BIOMETRIC (app lock, note lock)
- PARITY-3: Photo picker (single image)
- PARITY-3: App lock / biometric prompt (`AppLock.kt`, QuickTodo unlock)
- PARITY-3: Process-death restore of scan and notes state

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
