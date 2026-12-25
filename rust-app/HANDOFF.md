# Handoff: finishing Artefact in Rust

> New here? Read [START-HERE.md](START-HERE.md) first: every file, doc, branch and worker in one page.

You are continuing the rebuild of the Artefact Android app's UI in Rust, on the rust-glass UI library,
with the existing Rust engine. Work in `D:\Artefact-rust-ui` (git worktree, branch `rust-ui`).

## Read first (in this order)
1. `rust-app/ARCHITECTURE.md`: the crate layout, the Screen API, the **Backend contract**, and the
   **Quality rules** (non-negotiable: no scrollbars, edge fades, no ghost text, calm motion,
   controls never shrink after a press, Kotlin title fonts, reorder from the grip only).
2. `rust-app/REQUIREMENTS.md` and `rust-app/DESIGN.md`.
3. `rust-app/app/src/backend/API.md` (one page) and `backend/mod.rs`: every engine call goes through
   `data.backend` (`Backend` trait; `EngineBackend` = the real engine, `MockBackend` for tests).
4. `rust-app/CLOUD-NOTES.md` (photo editor, Word & slides, read aloud, voice, quick preview).
5. Reference for what each screen does: the CURRENT Kotlin app in `android/app/src/main/java/com/chethan616/clearpdf/`
   (git main). `migrate-rust-ui-docs/` describes an OLDER Kotlin copy (it misses QR, folders, PDF tabs,
   Recently Deleted); use it for layout detail, the Kotlin source for what exists.

## Rules
- Layout and fonts come from the Kotlin app; look, motion, haptics come from rust-glass
  (`D:\glass\rust-glass-app`, branch `app-features`; examples in `examples/showcase/src/pages/`).
- Never edit `D:\clearPDF_V2` or `D:\glass\rust-glass`. Library changes only in `D:\glass\rust-glass-app`,
  committed on `app-features`.
- Build: `cd rust-app && cargo build -j 3 -p artefact-app` (memory is tight: never more than -j 3).
  Tests: `cargo test -j 3 -p artefact-app`; headless captures: `cargo run -p artefact-app -- --capture captures --route <name>`
  or `--scenario <name>` (see `app/src/capture.rs`). Look at captures before calling a screen done.
- Android APK: `ANDROID_SERIAL=<phone> JOBS=3 bash rust-app/android/build.sh install`.
  Emulator for tests: `D:\Android\Sdk\emulator\emulator.exe -avd api34`, always `adb -s emulator-5554`.
  Don't drive the owner's phone.
- The local file `rust-app/.cargo/config.toml` points rust-glass at the local checkout; never commit it and
  never commit a `Cargo.lock` whose only change is the removed `source = "git+https://github.com/ArtefactApp/rust-glass..."` line.
- Commit in small steps with plain messages, author = the configured git user, **no AI attribution
  (no Co-Authored-By, no "Generated with")**. Push `rust-ui` when the build is green.
- One task at a time; keep the build green between tasks; short notes of what you did in this file's
  "Progress" section at the end.

## First: check what is already done
Before starting, run `git log --oneline -15` and read the "Progress" section at the end of this file.
These were being done when this handoff was written; if their commits are there, skip them:
- Voice card haptics (Feel::Tap on play/pause, Feel::Fall at the end) in screens/home/cards.rs.
- Four-dot menu: a `FourDots` icon in rust-glass and `kit/header.rs` `dots_menu` as the library's
  plain `MenuButton` (no hand-drawn dots, no flicker).
- Filter chip fusion on Home and Tools (chips fuse like the dock's + and mic while moving, look
  unchanged at rest).
- My QR sheet fully above the keyboard (rust-glass usable_area / IME inset) and the QR scanner page
  slide without lag (still preview during slides, camera stops at once when leaving).
- QUICK PREVIEW: the Kotlin Quick Preview ported as is into rust-app/android (Compose card,
  engine through its Kotlin UniFFI bindings, floats over the app that opened the file, ~84% height,
  Open hands the file to the Rust main app). If any of these is missing or half done, finish it
  first, in that order.

## Who works on what (from 2026-12-25, after the cloud runs)
One local agent owns the whole app. No other lanes are running, so there is no file ownership split.
Start from "Next steps for the local agent" in START-HERE.md. "The work, in this order" and "Known state" below
are history from 2026-12-24; the PARITY files and the newest Progress notes are current.

## APKs only at milestones (owner's rule)
Do NOT build an Android APK for each fix. Check every fix with the desktop build, the tests and headless captures.
APKs are built by Claude only: once after the small fixes, once after the medium pieces, once per big feature,
and 1-2 for the final test round. Android-only work (hooks, widgets, notifications) is checked on the emulator
with one APK when the whole piece is done, not per step.

## The parity checklists (nothing may be missed)
`rust-app/PARITY-1-home-files-settings.md`, `PARITY-2-viewer-editing-documents.md` and
`PARITY-3-notes-tools-audio-qr-platform.md` list every feature and UX detail of the Kotlin app
(docs + the newer Kotlin source) with its Rust status (✅ / 🟡 / ❌) and file references, each ending
with a prioritized "Missing / partial" list. They ARE the backlog: the work list below sets the order
of the big pieces; inside each piece, close every 🟡/❌ row it covers. When you finish a row, change
its status in the checklist in the same commit. Rows marked "not verified" must be checked, not
assumed. Before calling the app prerelease-ready, every row must be ✅ or explicitly deferred by the
owner.

## Quality rule the owner repeats most
FADES EVERYWHERE: nothing pops in or out; every element that appears, disappears or changes fades
with a short rust-glass transition; content scrolling under bars dissolves with edge fades; no
scrollbars; no ghost text. Scrub open/close/change captures frame by frame before calling anything done.

## The work, in this order
1. **Engine wiring** (UI exists, uses mock data):
   - Word & slides (`screens/office/`): use backend `paragraphs`, `set_paragraph_text`, `word_command`,
     `slides`, `slide_notes`, `save`, `save_as`, `export` instead of `mock_office.rs`.
   - Tool screens (`screens/tool_screens/`): Compress, Encryption, Export, Combine, Crop, OCR, Scan-to-PDF must
     call the real engine tools (`data.backend.tool(name, json)` or typed methods; see `migrate-rust-ui-docs/backend/engine-api.md`
     for tool names/args), with real progress and results; Scan's Save must open the scanned PDF, not DocId(2).
   - Photo editor (`screens/photo_editor/`): real photos via the engine's photo editor
     (`engine/mobile/src/photo.rs`), not the procedural mock picture.
2. **Saving to disk**: notes, to-do lists, mind maps, photos, folders, contact (My QR) persist in the app's data
   dir and load at start; migrate the Kotlin app's data (`notes.json` etc.; see Kotlin `notes/Notes.kt`) on first run.
3. **Android hooks** via the existing Java bridge (`rust-app/android/android/src/main/java/.../rustui/HostBridge.java`,
   `VoiceBridge.java`, `app/src/host.rs`, `android/src/lib.rs`): system file picker (open files into the app),
   "Open with" into the main app (handing a file to an already-running app too), file share, save to Downloads,
   Read aloud media notification + background service, print, create/import digital IDs (.p12) for signing.
   Test on the emulator.
4. **Home-screen widgets** (To-Do, Notes, Recent, Starred) as Android AppWidgets fed by the app's saved data;
   see Kotlin `widget/` and `migrate-rust-ui-docs/screens/73-home-screen-widgets.md`.
5. **Remaining UI**: Folders page + folder desk card, Recently Deleted page (backend has `recently_deleted`,
   `restore`, `purge`), PDF tabs (several open documents), QR editor extras (batch, organizer, frames, logo).
6. **Edit PDF text**: tap a paragraph in a PDF, edit it in a text box with the format bar (font, size, colour,
   bold, italic, align), saved through the engine's edit calls; see `migrate-rust-ui-docs/screens/41-text-editing.md`
   and Kotlin `ui/viewer/Edit.kt`, `WordEdit.kt`. Reuse `app/src/kit/field.rs`.
7. **Polish** (after everything works): rotation in rust-glass's renderer (tilted cards, rotated cell text;
   needs `gpu/` changes in rust-glass-app), one shared icon set in rust-glass (the Lucide SVGs are in
   `engine/assets/icons/`), translations (Kotlin `res/values-*`), TalkBack labels, tablet/desktop layouts.

## Known state (end of 2026-12-24)
- Built and working on mock or engine: home desk + dock + 10-item create fan, Today/Thoughts, Settings + Liquid
  glass & motion (incl. Advanced liquid glass), Files, Tools + tool screens (mock), onboarding, notes, to-do,
  mind map, photo editor (mock), viewer (canvas, Find, selection, reading, present), annotations (on backend),
  Pages, Sheets (on backend), Word & slides (mock), read aloud + voice (real on desktop; Android hooks just added),
  QR scanner / My QR / maker, quick preview (own process on Android; untested on a phone).
- Desktop works: `cargo run --release -p artefact-app` (real engine on Documents/Downloads).

## Progress
- 2026-12-24: Files quick wins — Copy filename row, Reverse order toggle in `⋯` menu, per-kind empty states with "Show all types" button; verified file size in menu header and starts-with-first search ordering.
- 2026-12-24: Home, Scan & Thoughts quick wins — Copy text and Feel::Reject haptic on Delete in note long-press menu; real local date in Scan default name; 30-day Thought of the day rotation ported from Kotlin.
- 2026-12-24: Viewer quick wins — Tick haptic (35 ms floor) on selection handle drag, Bookmark toggle with label flip, and copy-permission check on selection Copy.
- 2026-12-24: Tool screens wired to the real engine — Compress (`doc_optimize` + no-gain check), Encryption (`doc_protect`/`doc_unprotect` on copy), Export (`backend.export` + Image tab opens Pages), Combine (`doc_combine`), Crop (`page_set_box`), Create Text-to-PDF (`artefact_text_to_pdf`), Scan Save (`artefact_scan_save`, opens real DocId instead of DocId(2)), OCR screen (`ocr_recognize`). Ticket-driven progress modal with error handling in `job.rs`.
- 2026-12-24: Photo editor wired to LightCraft (`artefact::PhotoEditor`) for real note photos — renders with `DevelopSettings` JSON, exports JPEG q92 and invalidates cached thumbnail on Done, keeps procedural fallback for mock photos; added "Discard changes?" / "Keep editing" dialog on Cancel.
- 2026-12-24: Fixed `doc_unprotect` / `doc_protect` on already-opened password-protected PDFs (`EngineSource` now keeps the unlock password per `DocId` to open the temp copy); verified tool round-trips against the real engine (`tests/backend.rs::engine_tools_round_trip`):
  - Compress (`doc_optimize`): wrote non-empty PDF, reopens with >= 1 page.
  - Encrypt (`doc_protect`): wrote PDF, reopen returns `NeedsPassword`, unlocks with password.
  - Decrypt (`doc_unprotect`): fixed missing password on temp copy; wrote PDF that reopens with no password.
  - Export (`backend.export` docx): wrote non-empty `.docx`.
  - Combine (`doc_combine`): joined 2 PDFs into >= 2 pages.
  - Crop (`page_set_box`): cropped page 1 (`[0.1, 0.1, 0.9, 0.9]`).
  - Create Text-to-PDF (`artefact_text_to_pdf`): wrote PDF, reopens with >= 1 page.
  - Scan Save (`artefact_scan_save`): converted JPEG to 1-page PDF, reopens with 1 page.
  - OCR (`ocr_status`): returned `available: true` with English model on desktop. (Emulator UI check still pending.)
- 2026-12-24: Recently Deleted UI — Home header menu entry with count badge, modal listing deleted files with expiry countdown, Restore (syncing real or mock library), Erase with permanent-confirm alert, empty state, and "Move to Recently Deleted" delete wording with `Feel::Reject` haptic.
- 2026-12-24: Edit PDF (PARITY-2 §9, PDF part) in `screens/viewer/edit/` (mod.rs state + overlay + bars, logic.rs pure logic with tests, panels.rs format panels, capture.rs). Backend: `Backend::edit_paragraph(doc, page, index, &ParagraphEdit)` (backend/edit.rs; engine `text_edit` with text, font helvetica/times/courier, bold, italic, size, color, align, dx/dy, width; mock stores text + style; tests `mock_edits_pdf_paragraphs`, `engine_edits_pdf_paragraphs`), `Paragraph.font`. Viewer hooks: Edit tile / More "Edit PDF" start it (refused with the read-only reason), Back/Done leave it, bars hidden while on. Works (desktop capture `--scenario edit-pdf`): dashed outlines, tap picks a paragraph (frame, handles, glass menu Edit text / Select all / Delete), body drag moves, corner drag rewraps, format bar Bold, Italic, Text size (6-66 slider), Font (Original/Sans/Serif/Mono), Colour (9 Kotlin swatches), Align (4) with morph panels, Undo/Redo, Add text (engine `page_add_text` at the tap), keyboard scroll-up. Last change: a tap on the picked frame also opens the editor through the canvas tap (the frame's own click didn't fire in the capture) — not yet compiled or captured: the shared tree was broken by qr/folders work at the time (two build attempts), so build first; run `--scenario edit-pdf` first (it now fails with "the editor did not open" if it doesn't). Left: Add image + picture select/move/resize/turn/delete (`page_images`, `image_edit`, `page_add_image`), Underline, List panel (EditLists), per-word bold/italic runs and range styling, Bold from reading selection (#127), "Edit text" in the selection menu (`EditPdf::edit_at` is ready, select.rs belongs to the read-aloud work now), spell check, sampled paper colour behind the editor (white now), Size panel sits over the format bar (popup anchor), phone check.
- 2026-12-24: Viewer Reading, Present, Read aloud — Read aloud now speaks through `voice::Speech` (`viewer/aloud.rs`): paragraph by paragraph, paragraph and word marked on the page, page follows and turns, empty pages skipped, timer fallback with the no-voice notice, notification title via `host`; selection menu has "Read" (Read from here). Reading Mode text-layer fallback reflows like Kotlin `reflowParagraphs`; reading/present rows verified against the Kotlin code. Left: Reading Mode remembered across sessions (needs a store.rs field), line height 1.5 (rust-glass TextStyle has no line height), Present immersive/keep-awake (needs Java hook in android/**), saved read-aloud position between sessions. Headless captures of the viewer (`viewer_captures`, 19b-read-aloud) were not run if the shared build was broken by other workers' files; re-run when green.
- 2026-12-24: QR tools (agent QR). Done: `screens/qr/art.rs` (CPU artwork: ink/paper hex with the 4.5 contrast rule, rounded modules, frame, centre logo, caption in Outfit, error level H, `reads_as` check), `editor.rs` (the Kotlin editor: design chooser, live "Reads correctly", presets, hex fields, Rounded/Frame/Logo chips, caption, 512/768/1536 px, Save image (Photos), Share, Save to library, Save design, PDF at mm, stamp into a library PDF via `page_add_image` + `save_as`), `export.rs` (hand-written PDF with PNG data, stored ZIP, CSV parser with the Kotlin rules), `batch.rs` (library Batch tab: CSV paste or desktop file, ZIP of PNGs or 12-up PDF sheets, per-row caption and read check, worker thread), library designs list and scan history with a keep toggle and Clear history, scans recorded (100 newest). Codes, designs and history now persist in `artefact-data.json` (`qr` block). Left: torch/zoom (needs Camera2 calls in rust-android HostBridge.java); Android system document picker for the CSV and for choosing a PDF outside the app's own files; logo is not saved with codes/designs; the stamped PDF is not rendered back to verify (the artwork is checked). Needs a device test: share sheet and Save image on the phone, the Batch PDF/ZIP hand-over, logo picker, stamping into a PDF.
- 2026-12-24 (home/files/tools pass): Tools columns follow the width (2 to 6, max 1100) and the Files list is centred (max 760); desk swipe sideways changes the shelf (Tick); desk empty states show the shelf's bot (Idle/Happy only); Open file (dock fan, Files, empty desk) calls `host::pick_documents` instead of a toast; Rename for voice cards; onboarding page-change Tick and Continue Tap. Checked against Kotlin and closed as n/a: What's new (no such screen in the Kotlin tree), Files kind chips (only in the menu), Files empty hero (papers, not mascots). Left in sections 1 to 7: Split PDF tile (needs a screen in tool_screens), Tools tiles still use the newest PDF instead of a picker, Home shortcut options QR / New note / None and Customize dock (Settings), Locked note card, Export voice note, Edit photo menu row, toast action buttons ("Name it", rust-glass has none), document reveal, PDF tabs, mascot moods and blink, Clean appearance, Gallery wallpaper picker, Open in new window (Android only), Import audio picker, saved links, RTL. Android-only rows: launcher shortcuts, Quick Settings tile, widgets, app lock, open-with intents, new window. Build and tests were not run green at this point: the build lock was held by other agents for over 10 minutes.
- 2026-12-24 (viewer read aloud follow-up): `TextStyle::line_height` added to rust-glass-app (branch app-features, default 1.28 unchanged); Reading Mode uses 1.5. New `screens/viewer/remember.rs`: Reading Mode on/off per document, text size and Night kept globally, Read aloud's place (page, paragraph, word) per document, in `Data::viewer_prefs` saved by store.rs (additive, optional field). Reading Mode, playing read aloud and Present call `host::keep_screen_on`; Present calls `host::set_immersive`. Needs a device check: window flags, resume position, and that the f53508c5 read-aloud code compiles with the shared tree (build-status was red from other files when this was written).
- 2026-12-24: QR leftovers. The logo picture is copied to `qr-logos/` in the data dir and its path is saved with codes and designs (`Style::logo_path`, `hydrate`). Stamping into a PDF now renders the stamped page back (backend tile of the code's rect) and reads the code before saving the copy; a failed read refuses with a toast. The "Save to library" test scrolls the button into view (`tap_scrolled`). Not run by me (shared builder): build/test status of these edits, the Batch/editor/library captures. Android pickers and torch/zoom belong to the Android agent.
- 2026-12-24: Antigravity's lane (agent "office/folders"). Done: Word & slides were already on the engine; checked with real files made by python-docx/pptx (`OFFICE_DOCS=<dir> cargo test -p artefact-app office_real -- --ignored`): paragraphs load, edit + Done saves to the .docx and a reopen reads it, Export as PDF writes the PDF; fixed the Word page sitting against the left edge and headings from the engine's font size (>= 1.25x the page's body size). Kotlin migration (`store.rs`): besides notes/lists/maps/voices/photos it now imports `notes/folders.json` (which notes are in each folder, documents by name/uri/size, emoji icon; own-picture icons fall back to the folder icon) and My QR's contact from `shared_prefs/my_contact_qr.xml`; test `imports_kotlin_folders_and_contact`. Folders: `mock::Folder` has icon, notes (desk card keys) and files; desk folder card (pastel, line icon for the emoji, serif name, "N items") at slot 2 on All, notes in a folder leave All; `Route::Folder` page (`screens/folders/`): Back, ⋯ (New note/list/map in it, Rename, Change icon, Delete folder), fitted Outfit title, cards fade in, long press Open / Move to folder / Take out, square mascot empty state with New note; dialogs from any page (`folders::overlays`): New/Rename, icon sheet (16), Delete alert, picker sheet (Add/Move to folder, New folder…, Take out). Recently Deleted matched to the Kotlin dialog (it is a dialog there too): "Recoverable until Jan 23, 2027", Restore + Delete permanently buttons, "Delete permanently" confirm, "No recently deleted files", Done; also in the Today and Thoughts menus. Left: Folders chip on the desk (needs a `Category::Folders`), "Add to folder" in the Files file menu (files/menu.rs), folder icon from an own picture, drag-to-reorder inside a folder, Word tables drawn as grids and images in Word pages, Read aloud of a real Word file reads the mock text (`mock_office`, audio/read_aloud.rs). The shared build was red in other workers' files while I worked, so `folders::tests`, `store` tests and `folder_captures` (`cargo test -p artefact-app folder_captures -- --ignored`) were not seen green by me; check them first. Device test: Kotlin data import on a phone that had the Kotlin app (the Rust app reads `files/notes/notes.json` next to its own data dir only, or `ARTEFACT_KOTLIN_NOTES`), folder dialogs with the keyboard.
- 2026-12-24: Android hooks and home-screen widgets (Antigravity's Android lane, taken over). Code in `host.rs`
  (`hand_doc`/`hand_file` with `Hand::{Share, OpenWith, Downloads, Print}`, non-PDF printed through a PDF export;
  `pick_files(tag, mimes, many)` / `take_files`, `pick_documents`, `pick_digital_id` / `take_digital_id`; `ids::{create,
  import, info, list, remove}` for .p12 digital IDs on the engine; `take_media` / `read_aloud_title` / `read_aloud_end`
  for the read aloud notification; `set_immersive` / `keep_screen_on` (call every frame wanted, applied once a frame);
  `torch` / `zoom` for the QR camera), `widgets.rs` (widgets.json export, widget ticks, taps), `lib.rs` (`take_in`
  files that came in, start and running app), Java `DocBridge` (SEND/VIEW in, onNewIntent, picker, MediaStore Downloads,
  PrintManager, open with), `ReadAloudService` (mediaPlayback foreground, MediaSession; VoiceBridge keeps TTS going in
  the background and pauses/resumes from the notification), `ArtefactWidgets.kt` + `WidgetCards.kt` (To-Do, Notes,
  Recent, Starred, pick activity). Wired: Files menu Share/Print/Open with/Save a copy, Files "Look in other folders",
  Present (immersive + screen on). Left for screen owners: viewer/office Share/Print/Downloads toasts -> `host::hand_doc`;
  viewer digital ID "Add a digital ID file"/"Create" -> `host::pick_digital_id` + `host::ids`; read aloud screen ->
  `take_media`, `read_aloud_title`, `read_aloud_end`, `keep_screen_on`; QR scanner torch/zoom buttons and batch CSV
  via `pick_files("qr-csv", &["text/csv"], false)`. Not done: LocalAudioService, widget twin-pixel ticks, fanned pages
  on Recent, reading across paragraphs in the background (Rust gets no frames without a surface). Needs a phone test:
  share target from another app, open with into a running app, print dialog, Downloads, notification buttons with the
  screen off, widgets on a real launcher. (My files went in with the Folders commit f16f9b39: shared index race.)
- 2026-12-24 (viewer lane, Claude): Done in `screens/viewer/` and `screens/sheet/`: Bookmarks & contents sheet (`contents.rs`: Contents with drill-in and Up a level, Bookmarks with rename and delete, kept in `ViewerPrefs::bookmarks`); PDF tabs (`tabs.rs`, `Data::pdf_tabs`, count button in the top bar from two tabs, More row, each tab keeps its page); link taps (page jump, http/mailto through the host); Share, Print and Save a copy through `host::hand_doc`; Customize toolbar sheet (`customize.rs`, `ViewerPrefs::bar`, move between bar and More, Up/Down, Reset); eraser in Draw (removes pending strokes it crosses); "words are pictures" notice when Find finds nothing on pages without text; sheet column and row resize by dragging a heading edge (applied on release via `home.columnWidth`/`home.rowHeight`, `Command::ColumnWidth/RowHeight`). PARITY-2 rows updated. Left: Customize drag and jiggle, tabs not kept between sessions, no tab close, eraser removes whole strokes only, resize has no live guide, Measure tool, Add link tool, spell check, Find/selection rows in select.rs (other agent), desktop zoom buttons and Ctrl +/-, mouse-drag selection, rich page menu, Info sheet facts, Attachments and Export highlights sheets, sheet-to-sheet back arrows in More sheets. Not captured or run yet: new sheets (contents, tabs, customize), eraser, resize, because the shared build was red for most of the session; run captures when green.
- 2026-12-24 23:58 (deadline push, ed9dff90): everything in the tree was committed, including unfinished work. Incomplete at this point:
  PDF editing (screens/viewer/edit: images, lists, underline, partial styles, spell check in progress);
  viewer gaps (digital IDs in signing, Find/selection, Pages, annotations, forms, comments, sheets in progress);
  read aloud / reading mode (built, captures not yet run); office (tables, images, share/print in progress);
  home/files/tools leftovers (Split PDF, pickers, Customize dock, locked notes, toast actions, mascot, RTL in progress);
  scan / read-aloud player / voice notes / thought of the day (in progress); QR captures not yet run;
  Android emulator check pending (after the owner's APK); Codex on note, mind map, to-do (codex-minor 197eef88).
  Check rust-app/target/build-status.txt (shared builder) before building on top of it.

- 2026-12-25 (audio/scan lane): Scan takes gallery photos (EXIF turn, `photo_find_document`, looks on the real picture, no page cap; camera still capture and process-death restore remain: Android). Read aloud screen handles notification buttons (`host::take_media`), sets the title, ends it on close/stop, keeps the screen on, shows the no-voice problem on Android. Not done here: resume position and speed persistence (need store.rs), localised quotes, M4A export, audio import, sound annotation post, LocalAudioService.
- 2026-12-25 (home/files/tools pass 2): Split PDF tile and screen (`tool_screens/split.rs`: every page, every N, at bookmarks; engine `doc_split`, parts saved beside the file). Tools tiles that work on one PDF open the system picker (`host::pick_files` tag `tool`, then `Data.tool_doc`; tests skip the picker). Locked note card (`Note.locked`, menu Lock/Unlock, card shows title and "Locked"; no biometric gate yet), Edit photo and Export voice note rows in the card menu, toast action buttons (rust-glass `toast_with_action` / `toast_taken`, app-features 0a4949f) used for "Voice note saved - Name it", Home shortcut setting (Voice, Scan QR, New note, None; row cycles on tap; None leaves an empty glass button; not persisted), Import audio through the picker (copied to the voice note path, duration unknown), mascot moods Thinking/Working/NeedsYou/Sad/Sleeping with the Kotlin empty-shelf moods. Left: Customize dock, document reveal, blink and look-around (the face is a cached texture, needs an animated layer), Clean appearance, gallery wallpaper picker, saved links, RTL, Split "Share" choice, hidden mic for shortcut None.

- 2026-12-25 00:30 Settings (Sonnet): PARITY-1 section 8 closed as far as the app can: App appearance (Clean = solid), Toolbar labels, App lock, OCR language page, Open button, Recents cards, Preferred apps, Export library (ZIP to Downloads), What's new page; all kept in `Data.prefs` (`SettingsPrefs`, saved by store.rs). Android host commands to answer in Java: `quick_todo_tile`, `app_lock?on=`, `pdf_recents_cards?on=`, `preferred_apps`, `voice_settings`. Not done: translations (section 10), real voice list, the viewer/bars reading toolbar_labels and open_button, wallpaper.rs drawing the Gallery picture, engine using the OCR model. `settings_taps` (ignored GPU test) click positions shifted by the new rows.
- 2026-12-25 (viewer shell lane A, cloud): `viewer/sheets.rs` (Document info, Attachments, Export highlights sheets with a back arrow to More, layout cards of View settings), `viewer/desk.rs` (Ctrl +/-, Ctrl P, Page Up/Down, desktop zoom buttons), `viewer/measure.rs` (Measure and Add link tools, `measure_*`/`link_add` engine tools), the long-press page menu is now pages/menu.rs `PageMenu`, More tools is a tile card (quick.rs), Customize toolbar drags by a grip. Not compiled by me (the lead builds): check errors for viewer/{sheets,desk,measure,quick,customize,mod}.rs first. Left: opening/saving an attached file (needs an engine tool), reader audio controls (LocalAudioService), document reveal (shell.rs). Needs a phone test: page menu, tile card, Customize drag, Measure and Add link on a real PDF, Export highlights to Downloads.

- 2026-12-25 (cloud-viewer, 4 lanes, lead built it): PARITY-2 now 229 done, 13 partial, 2 missing. Viewer shell (Undo labels, desk shortcuts and zoom buttons, page menu, view cards, Attachments list, Export highlights, Document info, back arrows, More tools tiles, Customize drag, Measure, Add link), Find and selection (Kotlin card menu, Translate, Share, Read from here, permissions, mouse drag select, clear X, hit colours, Recognize text action), Pages (card spec, jump and Edit PDF follow-up, insert from file, extract dialog, image Share and Save), annotations (tool prefs saved, reveal, spell check, voice playback, form suggestions, signature announcement), sheets (resize guide, Share and Print, Go to), quick preview states (picture, map, password, failed).
  Build fixes: rust-ui did not compile (Category::Folders, desk_categories and Data.aloud_screen were missing from mock.rs, Rect::from_min_max not in the pinned rust-glass); fixed. Needs apt packages libasound2-dev and libspeechd-dev in the cloud. Examples (`cargo test` without --lib) do not compile: annotate_dev uses `crate::host`/`voice`/`viewer::edit` that the lib no longer exports; not fixed. Lib tests: 260 pass; `qr::tests::a_made_code_is_checked_and_goes_into_the_library` fails ("no Save on screen"), the QR lane's.
  Left: Insert sheet "From a scan" (scan.rs must call `pages::take_insert_scan_at`), attachment open/save (needs an engine tool exposing `attachment_data`), ctrl-reader audio controls (LocalAudioService), document reveal (shell.rs transition), Word/slides office rows 296-302. Nothing here was run on a phone. Phone tests: page menu, Customize drag, Measure and Add link writing to the PDF, Export highlights to Downloads, Translate/Share text, insert from file, extract to Downloads, image Share/Save, selection card unfold, sheet Share/Print and resize guide, picture/map pinch in quick preview, voice comment playback, form suggestions, signed-document toast.

- 2026-12-25 10:20 IST (cloud-morning, lead): merged cloud-pdf-edit and cloud-desk into cloud-morning (cloud-viewer had nothing new). rust-ui and cloud-pdf-edit had built the same viewer/Pages/Sheet/Quick preview work twice; the conflicted files take the cloud-pdf-edit side (it closed more PARITY-2 rows), and rust-ui-only duplicates (annotate/measure.rs, annotate/link.rs, reveal.rs, service.rs, spellbar.rs, voiceplay.rs, viewer/desk.rs, quick_preview/states.rs) were removed. Lost from rust-ui and to redo: the Text tool's keyboard reveal scroll (PARITY-2 Reveal row), case-insensitive sheet refs, spell suggestion order. cloud-desk referenced `screens/home/links.rs` (Saved links) that was never committed: a `LinkLibrary` store type was added; the Saved links screen is still missing (PARITY-1). cloud-desk's `Data::viewer_keys` queue is filled but not read by the viewer. Build green, 297 lib tests pass. Cloud needs `apt-get install libasound2-dev libspeechd-dev`. Then four PARITY-3 lanes (mind map; notes/to-do/photo editor; read aloud/voice; scan/QR/Android platform), moved to Sonnet because the weekly usage is nearly gone; see their own notes and commits below. Phone tests: everything merged today (see the cloud-viewer and desk notes above).

- 2026-12-25 (cloud-morning, end of run): four lanes landed (mind map 7ccfe25, notes/photo 93a5c98, read aloud/voice f4c964c, scan/platform d20164f). Build green, 328 lib tests pass, 62 ignored. No new screen was checked in captures and no Java was compiled.
  Left: QR torch/zoom/beep, My QR share PNG, batch CSV, PDF placement; quick to-do panel and QS tile; widget polish; Word/slides Read aloud on real paragraphs; mind map import has readers (mind_map/import.rs) but no file handler or preview screen; mind map PDF is a picture, not vector; Markdown Quick Preview; custom photo font; Edit photo tile; Starter Onboarding list; Saved links screen; Text tool keyboard reveal, case-insensitive sheet refs and spell suggestion order (lost in the merge); languages.
  Phone tests: camera scan and Insert from a scan, biometric lock, pickers, Open in new window, background audio, speech and its notifications, mic dialog, .m4a export, voice comments, Markdown save, opening an image from another app, mind map Downloads and outline with keyboard, plus everything merged from the overnight branches.

- 2026-12-25 (local agent): merged the local swarm work (commit d1c112e9, stopped at the usage limit) with origin/rust-ui a39916da; merge 66335638. The local side had CRLF line endings, so conflicts were redone on LF text. Where both sides built the same feature (Saved links, to-do archive, Settings prefs, thoughts, folders screen, wallpaper, voice/read-aloud, scan, quick preview, viewer bars, store fields) the cloud version was kept and the local duplicate dropped; local-only files and non-conflicting hunks (Android Java services, AudioExport, TrashCleanup, others) were kept. Build green. Tests: 330 passed, 1 failed (host::tests::files_that_came_in_are_read_by_purpose, a Windows-only test: it feeds Unix paths like /data/Documents/a.pdf that are not absolute on Windows; passes on Linux), 62 ignored. Not run on a phone.
- 2026-12-25 (notes/tools lane): mind map read-only preview over a text note (`mind_map/preview.rs`, `Data.map_preview`), PARITY-3 rows for outline parser and preview closed.
- 2026-12-25 (Android lane): Java answers exist for the Settings commands (SettingsBridge: app_lock, quick_todo_tile, preferred_apps, pdf_recents_cards, voice_settings), `host::tts_voices`, `take_photo`/`take_photo_file` (Scan still capture), LocalAudioService wired in VoiceBridge. New: Recent/Starred widget fans the first pages of the 3 newest documents (widgets.rs writes `widget-pages/<id>.jpg` via `file_thumbnail`, WidgetCards.fan), To-Do ticks swap the pill's pixels with a cached twin card (ArtefactWidgets.kt). Fixed the Windows host test (paths from temp_dir). Left: Quick to-do floating panel (screens lane: shortcut/tile only open the To-Do shelf), Compose snapshot cards. Not compiled: Java/Kotlin; the Rust build currently fails in home/links.rs, shell.rs Route::SavedLinks, kit/mascot (other lanes), not in my files.
- 2026-12-25 (notes/tools lane): Quick to-do panel in Rust (`screens/todo/quick.rs`, `Data.quick_todo`, go value `quicktodo` in launch.rs): the Android lane points the launcher shortcut and QS tile at `RUST_GLASS_ARTEFACT_GO=quicktodo`, shows the activity as a floating translucent window, and finishes it on host command `quick_todo_close` (sent when Close is tapped with no page behind). Stale PARITY rows closed (Word/slides read aloud real text, Onboarding seed). Left for the Android lane / other files: QR torch, My QR share, Edit photo tile (tools), Markdown Quick Preview (quick_preview), local audio prev/next/loop, custom photo font (not in the Kotlin tree).

- 2026-12-25 (local agent, PARITY-1 lane): Saved links screen (`Route::SavedLinks`, desk menu; folders, add/edit/move/delete, copy, empty mascot); app lock cover at start (`settings/app_lock.rs`); What's new mascot; Tools Edit photo opens the picker then the editor; Files menu "Add files" (several documents join the library, none opens); desk and Files menu texts, buttons and hints now go through the i18n table (`tools/route_i18n` pass over home, files, tools, onboarding, settings; keys regenerated). PARITY rows for lock/export/edit photo/import audio were already built and are marked. Left: document reveal, PDF tabs, widgets/QS tile and open-with (Java side), RTL mirroring and dates, many screen texts still English.
- 2026-12-25 (Android lane 2): widgets now show the app's own glass cards (`widgets.rs render_cards`, headless rust-glass on a thread, PNGs in `widget-cards/`, ticks swap pixels); Quick to-do is a floating `QuickTodoActivity` (shortcut + tile, go `quicktodo`, closed by `quick_todo_close`); `host::beep(ctx)`, `host::take_audio_nav()` (Previous/Next from the voice note notification), `host::audio_loop(on)`, Loop/Previous/Next buttons in LocalAudioService. For screen lanes: the QR scanner should call `host::beep` on a read; the voice notes screen should drain `take_audio_nav` (play the note before/after) and call `audio_loop` with its loop toggle. Not run: the GPU render test (`cargo test widgets -- --include-ignored`) because the crate did not build (photo_preview/mod.rs:81 E0382, another lane).

- 2026-12-25 (lane 2b): PhotoPreview screen (`Route::PhotoPreview`, `screens/photo_preview`); Markdown files in Quick Preview (`quick_preview/markdown.rs`); Reveal for the annotate Text box (`annotate/reveal.rs`); QR scanner beeps on a read; voice notes follow the notification's Previous/Next and a loop toggle. Custom photo font stays open: Kotlin has it, the photo editor is another lane's.
- 2026-12-25 (Android lane 3): Recent and Starred widgets are rendered offscreen too (Card::Recent, and the document card of the first starred file; hand-painted fallback kept). Per-app language: `host::follow_language` (called each frame from lib.rs) sends `app_language?tag=` when Settings changes the choice; SettingsBridge sets Android 13+ `LocaleManager` application locales (earlier: kept and applied to the activity's base context at the next start); the activity hands the phone's language to Rust as `ARTEFACT_LOCALE` at the start (it was never set before, so System default always read English). Open in new window was already wired (`host::open_window`, WindowActivity); row updated. Needs phone tests.

- 2026-12-25 (PARITY-1 lane 2): document reveal in shell.rs (viewer, office, sheet rise out of the last touch with scale, rounded corners and fade; Back falls into the spot) using new rust-glass `Context::cached_layer_scaled` (app-features ded98d9: scaled cached layers with rounded corners; bump the rust-glass rev in Cargo.lock to use it in CI). Saved links: row menu Preview link (dialog: address, Copy link, Open in browser) and Open with (host command `openurl?choose=1&url=` on Android, to be answered in Java: ACTION_VIEW through Intent.createChooser; plain open on desktop).
