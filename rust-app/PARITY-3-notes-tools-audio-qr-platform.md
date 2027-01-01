# PARITY 3: notes, tools, audio, QR, widgets, platform

Kotlin Artefact app (current source, newer than the docs) against the Rust rebuild.
Docs: `migrate-rust-ui-docs/screens/` 50, 51, 52, 53, 54, 60, 61, 62, 63, 64, 73 and `backend/android-platform.md`.
Where the current Kotlin differs from a doc, the Kotlin wins (doc 52 says "no QR in Kotlin": wrong now; doc 62 predates six map layouts, search, outline view and text styling; doc 50 predates Split).

Legend: ✅ done, 🟡 partial, ❌ missing (includes "UI only, engine not wired").
Paths: Kotlin is under `android/app/src/main/java/com/chethan616/clearpdf/`; Rust is under `rust-app/app/src/` (`screens/...`) unless it starts with `rust-app/android`.

Big picture
- The tool screens run the real engine and deliver to Downloads and the library (`screens/tool_screens/`).
- Notes, to-do, mind map, photo editor and voice notes persist in `artefact-data.json` (`store.rs`), but they edit `mock::Data`, not the Kotlin `notes.json` model (it only imports it once on first run: notes, lists, maps, voice notes, photos, `folders.json` with which notes are in each, and My QR's contact from `shared_prefs/my_contact_qr.xml`; tested in `store.rs`).
- Note photos, the photo editor's picture and the imported audio are procedural/mock (no real image or audio file). Voice recording and TTS are real on Android (`voice/*`, `VoiceBridge.java`).
- The Rust Android shell has no widgets, no foreground service, no notifications, no QS tile, no share-in target, no biometric lock, no QR activity (the camera is Camera2 frames pushed into Rust).

---

## A. Tool screens (doc 50)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Routing: seven tool routes, Back clears, each screen owns Back, tool screen swallows touches over the desk | ToolScreens.kt:513, doc 50 §0.1 | ✅ | tool_screens/mod.rs |
| Reopen after leaving starts from a fresh state | doc 50 §0.1 | ✅ | tool_screens/mod.rs (`last_frame` gap) |
| Aurora "Tools" wallpaper behind every tool | ToolScreens.kt:130, Backdrops.kt:92 | ✅ the app wallpaper on purpose (ARCHITECTURE: looks come from rust-glass) | tool_screens/frame.rs |
| ToolScaffold (64 dp bar, glass back with 300 ms beat, title, optional trailing, full-width action pill, IME padding) | ToolScreens.kt:96 | ✅ | tool_screens/frame.rs |
| ToolPage (large white title, action pill bottom right, no IME padding) | ToolScreens.kt:175 | ✅ | tool_screens/frame.rs |
| ActionPill: Sky tinted when enabled, neutral + inkFaint text disabled, min width 110, height 50 | ToolScreens.kt:214 | ✅ | tool_screens/frame.rs |
| OutlinedFileCard: 34x40 thumbnail of page 1, name without extension, "PDF • size" | ToolScreens.kt:228 | ✅ page 1 from `file_thumbnail`, name, real file size | tool_screens/common.rs, pagepic.rs |
| ToolChoice radio rows (whole row tappable, spring-in Sky disc, description line) | ToolScreens.kt:254 | ✅ | tool_screens/common.rs |
| Busy dialog (non-dismissible loader + message, no cancel) | ClearApp.kt:535 | ✅ (progress panel) | tool_screens/job.rs |
| Result toasts: "Saved as X in Downloads (size)" with Open action, 6 s with action / 3.2 s without | AppViewModel.kt:111, 2386 | ✅ "Saved as X in Downloads (size)" with Open (PDF opens in the app, others in the system app) | tool_screens/deliver.rs |
| `deliver()`: write to MediaStore Downloads, IS_PENDING, delete temp, Open chooser | AppViewModel.kt:2386 | ✅ copy kept in the app's Documents, Downloads via `host::save_download` (Java `download`) | tool_screens/deliver.rs, host.rs |
| `copyIn(uri)` picked file to cache, "couldn't be read" message | AppViewModel.kt:2349 | ✅ pickers via `host::pick_files`; an unreadable file is skipped or reported by the job | tool_screens/create.rs, combine.rs |
| `job()` error path: exception message to a toast, busy cleared | AppViewModel.kt:2360 | ✅ | tool_screens/job.rs |

### A1. Compress
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| UI: file card, "Compression level:", three radios (High / Medium default / Low) with descriptions, "Compress" pill always enabled | ToolScreens.kt:274, doc 50 §1 | ✅ (segmented control with a note card) | tool_screens/compress.rs |
| Engine: `doc_optimize` at 72/150/300 ppi, JPEG q 40/60/80, discard thumbnails | AppViewModel.kt:2388 | ✅ | tool_screens/compress.rs |
| "This file is already as small as it can be." when no gain | msg_compress_no_gain | ✅ | tool_screens/job.rs |
| Output `<title>_compressed.pdf` to Downloads + Open action | AppViewModel.kt:2402 | ✅ | tool_screens/compress.rs |

### A2. Encryption (Set / Remove password)
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| UI: status row (Lock Grape / LockOpen), tabs "Set password" / "Remove password", default tab = encrypted ? Remove : Set | ToolScreens.kt:349 | ✅ underlined tabs | tool_screens/encryption.rs, tabs.rs |
| Password fields with lock icon, 58 dp, ring Tomato on error / Sky on focus (260 ms), 2 sp masked tracking, eye toggle (one flag for both fields) | ToolScreens.kt:290 | ✅ | tool_screens/password.rs |
| Rule: 6..128 printable ASCII, no space; mismatch message; "canSet" gating | ToolScreens.kt:358 | ✅ | tool_screens/encryption.rs:28 |
| Info button, "About passwords" dialog (AES-256, cannot be recovered) | ToolScreens.kt:366 | ✅ | tool_screens/encryption.rs |
| Remove tab: body text or "This PDF has no password to remove", pill enabled only when encrypted | ToolScreens.kt:363 | ✅ | tool_screens/encryption.rs |
| Engine: `doc_protect` / `doc_unprotect` on a second copy, save full, deliver | AppViewModel.kt:2421, 2439 | ✅ unsaved edits saved first, copy to Downloads | tool_screens/encryption.rs, backend/engine.rs |
| Certificate-secured file fails to unlock message | doc 50 §2 | ✅ "This file's protection can't be removed"; a protected PDF asks its password before any tool | tool_screens/encryption.rs, unlock.rs |
| Screenless "Unlock" tool (`FileTool.Unlock`) | AppViewModel.kt:3534 | ✅ | tool_screens/mod.rs |

### A3. Export PDF
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| UI: Document / Image tabs (underlined), format radios (docx, rtf, xlsx, pptx, txt; jpeg, png), "Export" pill | ToolScreens.kt:417 | ✅ underlined tabs | tool_screens/export.rs, tabs.rs |
| Not-allowed text when encrypted and copying disallowed | ToolScreens.kt:450 | ✅ shown when encrypted and copying is barred | tool_screens/export.rs |
| Last image format remembered (`app/imageFormat`) | AppViewModel.kt:2514 | ✅ kept in `image-format` in the data folder | tool_screens/export.rs |
| Document export engine (`doc_export_office`, txt via page text, "no text to export") | AppViewModel.kt:2486 | ✅ txt from page text with "no text to export" | tool_screens/export.rs, backend/engine.rs |
| Image tab: close tool and open Pages grid to pick pages, then `writeImages` | AppViewModel.kt:2516 | ✅ | tool_screens/export.rs, pages/export.rs |

### A4. Create PDF and Text to PDF
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| UI: "Choose files to make a PDF", rows Photos / Browse files, eyebrow "OR MAKE A NEW ONE", rows Type or paste text / Scan a document | ToolScreens.kt:463 | ✅ Photos and Browse files open the system picker | tool_screens/create.rs |
| Text dialog: name (optional), multi-line text, Create PDF enabled when not blank | ToolScreens.kt:480 | ✅ | tool_screens/create.rs:106 |
| Photo picker (`PickMultipleVisualMedia`), file picker types, 12-file cap "Only the first N files were used" | AppViewModel.kt:3705, 3908 | ✅ multi-select document picker (images for Photos), 12-file cap with notice; audio and camera capture belong to other screens | tool_screens/create.rs |
| `createFrom` (`doc_create_multiple`) and `createFromText` (md to pdf, 40-char title rule) | AppViewModel.kt:2567 | ✅ text is Markdown laid out by the Word engine; delivered then opened | tool_screens/create.rs, backend/engine.rs |
| Picker launch failures ("No app on this phone can do that.") | MainActivity.kt:172 | ✅ DocBridge and the photo pickers toast it (needs a phone test) | DocBridge.java, HostBridge.java |

### A5. Combine files
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| UI: bar title "N files" / "Combine files", Add pill, >12 warning in red, rows 62 dp with grip, size line, minus remove, "File removed" toast | ToolScreens.kt:531 | ✅ | tool_screens/combine.rs |
| Drag reorder (grip only, drag offset, 2 dp Sky border, auto-scroll near edges) | ToolScreens.kt:572 | ✅ (edge auto-scroll constant present) | tool_screens/combine.rs |
| Name dialog "Name the combined file", prefilled "Combine <long date>" | ToolScreens.kt:530 | ✅ | tool_screens/combine.rs:153 |
| Entry from Files multi-select (first 12), viewer More, quick tool, Tools tile with picker | AppViewModel.kt:3561 | ✅ Files selection, Add pill, Tools tile and viewer More open Combine with their files (needs a phone test) | tool_screens/combine.rs |
| `doc_combine` engine + safeName + deliver | AppViewModel.kt:2411 | ✅ mixed file kinds go through `doc_create_multiple`; to Downloads with Open | tool_screens/combine.rs |
| Duplicate uri skipped, PickedFile size read | AppViewModel.kt:2320 | ✅ | tool_screens/combine.rs |

### A6. Crop pages
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| UI: bar title "Current page"/"All pages", Save pill enabled when changed, page fitted with 32 dp margin | ToolScreens.kt:631 | ✅ | tool_screens/crop.rs |
| Overlay: 45 % outside dim, 2 dp Sky outline, 9 dp corner discs, 44x18 edge handles | ToolScreens.kt:716 | ✅ | tool_screens/crop.rs:255 |
| Drag modes: corners then edges then move, "near" within 0.08 | ToolScreens.kt:667 | ✅ | tool_screens/crop.rs |
| Page pill, prev/next circles when All pages, "All pages" toggle, Reset pill | ToolScreens.kt:752 | ✅ | tool_screens/crop.rs |
| Real page bitmap at 1200 px (`renderPage`) | ToolScreens.kt:640 | ✅ engine thumbnail at 1200 px, faded in; page count and shape from the document; asks "Crop this page?" | tool_screens/crop.rs, pagepic.rs |
| `page_set_box` engine call (points = fraction x page) and close | AppViewModel.kt:2476 | ✅ | tool_screens/crop.rs |

### A7. Split PDF (new since the docs)
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Split screen: file card, "How to split", radios (every page / every N pages / by bookmarks), N stepper (- / +), file-count plural line, "then" Save vs Share, one-page error, Split pill | ToolScreens.kt:463 | ✅ all of it, with stepper and Save / Share | tool_screens/split.rs |
| `splitDocument` (`doc_split`, busy "Splitting…", share result) | AppViewModel.kt:3047 | ✅ parts to Downloads or the share sheet | tool_screens/split.rs, host.rs |

### A8. Screenless tools
| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| OCR "Recognize text" (model prep, `ocr_recognize`) | AppViewModel.kt:1271 | ✅ real `ocr_recognize`; result message; opens the document after; says when recognition is not in the build (no language picker for imported models) | tool_screens/ocr.rs |
| PDF to text, Find form fields, Extract pages from the tools list | AppViewModel.kt:3532, 2609 | ✅ Kotlin reaches these from file menus and the viewer, not the tool list: text is Export ▸ Plain text, fields are Fill & Sign, extract is the Pages screen | screens/pages/, tool_screens/export.rs |
| Other catalog tiles: Rotate, Sign, Watermark, Page numbers, Redact, Compare | catalog | ✅ not in the Kotlin tool list; Organize / Rotate / Extract routes go to Pages, nothing pushes the rest | tool_screens/mod.rs |

---

## B. Scan (doc 51)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Review screen: title "Scan" / "Page N of M", "Save PDF" pill enabled with 1+ page | ToolScreens.kt:823 | ✅ after Files' scan review: page large (swipe to turn) with "Page N of M" under it, Back, the file name as title, tinted "Save PDF" top trailing | tool_screens/scan/review.rs |
| File-name row (20 dp FileText glass icon, tap for the name dialog; name dialog prefilled, OK needs non-blank) | ToolScreens.kt:832, 909 | ✅ the name is the title; its menu has Rename (same name dialog) | tool_screens/scan/review.rs, scan.rs |
| Default name "Scan yyyy-MM-dd HH.mm.ss" | AppViewModel.kt:2650 | ✅ | tool_screens/scan.rs:109 |
| Preview panel with processed page, Crossfade between looks | ToolScreens.kt:843 | ✅ processed page from the engine, looks and pages cross-fade | tool_screens/scan.rs |
| Thumbnail strip 56x72, Sky border on shown page, tap to select | ToolScreens.kt:870 | ✅ 56x72 under the page, accent border on the shown one, tap to select | tool_screens/scan/review.rs |
| Look chips: Original / Auto colour (default) / Grayscale / Whiteboard / Light text, lemon #EEF27E chosen fill | ToolScreens.kt:789 | ✅ moved to Filters in the bottom glass group: a menu of the five looks, the one in use ticked | tool_screens/scan/review.rs |
| Retake, Crop, Delete buttons (delete does not touch the file, no confirm) | ToolScreens.kt:895 | ✅ Retake, Crop, Filters in one glass group, Delete in the other | tool_screens/scan/review.rs |
| Add page tile (camera) in the strip, "Add page" label | ToolScreens.kt:861, 883 | ✅ round Add page button after the thumbnails; `host::take_photo`; desktop draws a seeded page; needs a phone test | tool_screens/scan/review.rs, scan.rs |
| Scan from gallery (multi-photo pick, non-JPEG converted to JPEG) | ToolScreens.kt:927, AppViewModel.kt:3280 | ✅ round button beside Add page, `host::pick_files`, saved as JPEG | tool_screens/scan/review.rs, scan.rs |
| Crop sub-screen: "Crop" title, Done, Auto-detect (only when engine found edges), "No crop" | ToolScreens.kt:972, 984 | ✅ Cancel and tinted Done, title "Crop", Auto-detect (only when found) and No crop | tool_screens/scan/review.rs |
| Quad drag: nearest corner within 48 dp, clamp 0..1, convex check with 1e-6 tolerance | ToolScreens.kt:978 | ✅ (`convex()`) | tool_screens/scan.rs:435 |
| Quad drawing: dim 50 %, 2 dp Sky outline, 11 dp white handle discs with Sky ring | ToolScreens.kt:1002 | ✅ dim 50 %, accent outline, white handles; a loupe magnifies the held corner | tool_screens/scan/review.rs |
| Page cap | none in Kotlin | ✅ removed | tool_screens/scan.rs
| Camera opens at once when no pages (TakePicture to FileProvider uri) | ToolScreens.kt:809, AppViewModel.kt:2618 | ✅ `take_photo` (CAMERA permission asked first, TakePicture into a FileProvider uri), answered to Rust; needs a phone test | host.rs, HostBridge.java, tool_screens/scan.rs |
| EXIF rotation of the thumbnail, quarter-size thumbs | AppViewModel.kt:2683 | ✅ (`load`, 800 px copy) | tool_screens/scan.rs
| Edge detection `photo_find_document` on each photo | AppViewModel.kt:2660 | ✅ ticket per photo; Auto-detect only when found | tool_screens/scan.rs
| Preview rebuild per (file, look, corners) with cache | AppViewModel.kt:2276 | ✅ engine `artefact_scan_preview` per page and look, cached | tool_screens/scan.rs, backend/engine.rs |
| Save: `doc_create` from images, `page_enhance_camera` per page, OCR if installed, Title info, save, close, insert-at when from Pages ▸ From a scan | AppViewModel.kt:2705 | ✅ photos go through the engine save (needs a phone test) | tool_screens/scan.rs, backend/engine.rs |
| Pages ▸ Insert ▸ "From a scan" (`insertScanAt`) | PagesScreen.kt:308 | ✅ the saved scan goes into the document where Insert said | screens/pages/mod.rs, tool_screens/scan.rs |
| Process-death restore (`ScanSession` text format, SCAN_STATE) | ScanSession.kt:19 | ✅ ScanSession text format in app files; Scan reopens at launch (needs a phone test) | tool_screens/scan.rs, lib.rs |
| Back discards pages with no confirmation | ToolScreens.kt:824 | ✅ | tool_screens/scan.rs |

---

## C. QR tools (current Kotlin ui/qr, doc 52 is stale)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Dock entries: fan "Scan QR" and "My QR code"; capsule shortcut (Voice / Scan QR / New note / None) | CreateDock.kt:109, 272, 346 | ✅ fan items; shortcut Voice / Scan QR / New note / None, saved (needs a phone test) | screens/home/dock.rs |
| QR scanner: dark viewfinder, four corner brackets, prompt "Point the camera at a QR code" | QrScannerActivity.kt | ✅ | screens/qr/scanner.rs |
| Camera permission flow, "Camera unavailable. You can still scan an image." | QrScannerActivity.kt:36, 79 | ✅ (HostBridge asks for CAMERA, Camera2 at ~640x480 / 10 fps) | rust-android HostBridge.java:382, scanner.rs |
| Scan from image (PickVisualMedia, "Scanning image…", "No QR code found. Try another image.", "Couldn't read this image.") | QrScannerActivity.kt:49, QrImageDecoder.kt | ✅ (host photo picker + `rqrr`) | scanner.rs:233, 392 |
| Torch / flashlight, zoom, beep | zxing DecoratedBarcodeView | ✅ torch and zoom in the scanner, beep on every read (needs a phone test) | HostBridge.java, host.rs |
| Scan result dialog naming the content and offering fitting actions (open link, copy) | CreateDock.kt:280 `qrResult` | ✅ | scanner.rs, payload.rs |
| Scanned codes recorded in history (100 newest, off by default, toggle in the library) | QrOrganizer.kt:23, QrLibrary.kt `record` | ✅ | scanner.rs, codes.rs |
| My QR code sheet: first-run details form (name, phone, email, profile link, max lengths 100/50/160/240), "Show my QR code", vCard, "Scan to add contact", Edit details | MyQrSheet.kt:100 | ✅ (plus a wave reveal animation) | screens/qr/my_qr.rs |
| My QR: Share image (ACTION_SEND png via FileProvider) | MyQrSheet.kt:73 | ✅ `host::share` (ACTION_SEND png through the `.share` FileProvider, vCard as text), called from my_qr.rs; needs a phone test | my_qr.rs, host.rs:57 |
| QR maker (CodeToolkit): library button, 9-type grid (Link, Text, Contact, Wi-Fi, Email, Phone, SMS, Location, Event) with tones and icons | QrTools.kt, QrDesk.kt | ✅ | screens/qr/codes.rs |
| Per-type fields and validation: URL http/https with host; Wi-Fi WPA/WEP/open; email; phone 2..15 digits; lat/lon ranges; event start/end, end after start; contact | QrContent.kt | ✅ checked rule by rule against Kotlin (`payload.rs` `Make::encode`) | payload.rs |
| Payload encoding (WIFI:, mailto:, tel:, sms:, geo:, VEVENT, vCard) with escaping | QrContent.kt | ✅ | payload.rs |
| Preview + "check that it reads" test (zxing decode of the artwork) | QrEditor.kt:151, QrArtwork.kt `readsAs` | ✅ (`reads` flag, decoded with `rqrr`) | codes.rs |
| Appearance editor: ink presets (Black / Blue / Green), custom hex ink and paper, contrast >= 4.5 rule | QrEditor.kt:122 | ✅ | editor.rs, art.rs |
| Style: rounded modules, frame, centre logo from a picked image, caption under the code | QrArtwork.kt, QrEditor.kt:133 | ✅ (CPU artwork at error level H; the logo picture is copied to `qr-logos/` in the data dir and kept with saved codes and designs) | art.rs, editor.rs |
| Resolution chips 512 / 768 / 1536 px | QrEditor.kt:142 | ✅ | editor.rs |
| Output: PNG (save) and Share | QrEditor.kt:156, 172 | ✅ Save image (Photos / Pictures) and Share, both re-checked to read at the chosen size; device test of the share sheet pending | editor.rs |
| Output: PDF at a chosen size in mm; insert the code into an existing PDF page at x/y percent (`page_add_image`), verify by rendering | QrEditor.kt:175, QrPdf.kt | ✅ PDF at mm (10..180) and stamping into a PDF of the library or one picked on the phone, drawn back and read before the copy is handed over (needs a phone test) | editor.rs, export.rs |
| Save code to library (name, 100 chars), "Choose design" saved styles, save/delete designs | QrOrganizer.kt:30, QrLibrary.kt | ✅ | codes.rs |
| Library: collection list (open, favourite chip, delete), favourites first | QrOrganizer.kt:81 | ✅ | codes.rs:350 |
| Library: scan history list with "Clear history" | QrOrganizer.kt:95 | ✅ | codes.rs |
| Library: batch tab: CSV import (label,url, max 300 rows, 1 MB, quoted fields), ZIP of PNGs or PDF contact sheets (12 per A4 page, 3x4), per-row caption, readability check | QrBatch.kt, QrOrganizer.kt:106 | ✅ paste or pick a CSV file (system picker on Android), ZIP of PNGs or PDF contact sheets (needs a phone test) | batch.rs, export.rs |
| Persistence (SQLite `qr-library.db`: codes, designs, history) | QrLibrary.kt | ✅ codes (with style), designs, history in `artefact-data.json` (`qr` block) | store.rs |
| Back steps: preview to edit to library to type grid to leave | QrTools.kt:18 | ✅ | codes.rs |

---

## D. Read aloud (doc 53)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Player bar: glass 30 dp card, voice badge, title, "Read aloud · Page N of M", speed pill | ReadAloud.kt:482 | ✅ | screens/audio/player.rs |
| Speed menu 0.5x .. 2.0x (7 items, check on current) | ReadAloud.kt:587 | ✅ (`SPEEDS`) | player.rs |
| Wavy progress bar (4 dp margin, 9 dp, tween 360 ms) | ReadAloud.kt:556 | ✅ | player.rs, waveform.rs |
| Back 15 / Play-Pause (56 dp Sky) / Forward 15 / Stop (34 dp), "Read again" when finished | ReadAloud.kt:532 | ✅ | player.rs |
| Skip math: round(15 s x 128 wpm / 60 x speed), min 1 word, across paragraphs and pages | ReadAloud.kt:332 | ✅ (`SKIP_WORDS`) | audio/read_aloud.rs:23 |
| Speech: TextToSpeech with word range events, rate = speed, re-speak on rate change | ReadAloud.kt:186 | ✅ on the Tools tile screen via `voice::Speech` / `VoiceBridge`; falls back to a timer with no voice | audio/read_aloud.rs, voice/speech.rs |
| Highlight: paragraph #FFFFBB, word #F8D904, Multiply blend, over real page lines | ReadAloud.kt:467 | ✅ multiplied into the page images over the engine line rects (PDF); Word and slides read on their own screen with tinted text | screens/viewer/aloud.rs, viewer/canvas.rs |
| Viewer integration: bar over the viewer, follow-scroll to the paragraph, page change | ReadAloud.kt:240, ViewerScreen.kt:542 | ✅ PDF read over its pages with the bar, speech, follow-scroll and page turns; needs a phone test for the voice | screens/viewer/aloud.rs |
| Tap a word on the page moves the reading (12 dp slop) | ViewerScreen.kt:259 | ✅ 12 dp slop on PDF pages and on the reading screen | screens/viewer/aloud.rs |
| Real paragraphs from `readingBlocks` / `textRects` / glyph mapping | lib.rs:1043 | ✅ PDFs use the engine page text; Word and slides hand their real paragraphs / slide text over (office `real_text`) | screens/viewer/aloud.rs, audio/read_aloud.rs |
| Resume position per doc (`pos:<key>`), "Reading on from where you stopped" + Start over | AppViewModel.kt:756 | ✅ "Reading on from where you stopped" with Start over | screens/viewer/aloud.rs, audio/read_aloud.rs |
| Speed persisted (`readAloud/speed`) | ReadAloud.kt:392 | ✅ `viewer_prefs.aloud_speed` | audio/mod.rs |
| Language preference (Settings page "Read aloud language") | SettingsScreen.kt:389 | ✅ the Settings choice is the language handed to speech; needs a phone test | audio/mod.rs |
| Encrypted document refusal toast | AppViewModel.kt:758 | ✅ | screens/viewer/aloud.rs, audio/read_aloud.rs |
| "Read aloud needs a text-to-speech voice on this phone." problem text | ReadAloud.kt:186 | ✅ on Android when no voice | audio/read_aloud.rs
| Entry points: page menu, More sheet, quick tool, selection menu "Read aloud / Read from here", Tools tile | PageMenu.kt:95 | ✅ including selection "Read aloud / Read from here" | viewer/mod.rs, viewer/select.rs |
| ReadAloudService: foreground (mediaPlayback) service, MediaSession, ongoing notification with Back 15 / Play-Pause / Forward 15 / Stop, swipe-away stops, task removed stops | ReadAloudService.kt | ✅ service and media buttons wired to the bar; needs a phone test | ReadAloudService.java, screens/viewer/aloud.rs |
| Manifest: FOREGROUND_SERVICE + FOREGROUND_SERVICE_MEDIA_PLAYBACK | AndroidManifest.xml:36 | ✅ | AndroidManifest.xml |

---

## E. Voice notes and voice comments (doc 54)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Recorder: 16 kHz mono 16-bit WAV, 50 ms level chunks, 30 min cap, 29 min warning | VoiceRecorder.kt:26 | ✅ (`voice/recorder.rs`, AudioRecord via `VoiceBridge`) | voice/recorder.rs |
| Noise suppressor when available | VoiceRecorder.kt:60 | ✅ needs a phone test | VoiceBridge.java |
| Player: play/pause, seek by fraction, 100 ms ticker, "m:ss" clock | VoiceRecorder.kt:175 | ✅ | voice/player.rs |
| RECORD_AUDIO runtime request on first record | MainActivity.kt:144 | ✅ (`requestPermissions` in VoiceBridge) | VoiceBridge.java:302 |
| Mic rationale dialog "Use the microphone?" and refusal toast "Voice comments need access to the microphone." | VoiceSheet.kt:250 | ✅ dialog with Open settings, and the refusal toasts; needs a phone test | audio/voice_sheet.rs, VoiceBridge.java |
| < 60 MB free storage guard (voice comments) | AppViewModel.kt (`startVoice`) | ✅ needs a phone test | VoiceBridge.java |
| Desk capsule recorder: Cancel, pulsing Tomato dot, clock, 22-bar live wave, white Stop; morph spring and jelly | CreateDock.kt:461 | ✅ | audio/voice_notes.rs |
| Keep rules: under 600 ms is deleted, "Too short to keep…"; Rise / Reject / Confirm haptics | CreateDock.kt:127 | ✅ | voice_notes.rs:28, 139, 165 |
| Name sheet "Name this voice note" with date and m:ss; Rename | HomeScreen.kt:617 | ✅ | voice_notes.rs:567 |
| Voice card: 92 dp, periwinkle gradient, play on tap, shared player (tap another loads it) | Cards.kt:370 | ✅ | voice_notes.rs |
| Card menu: Rename, Save to Downloads, Pin, Delete | HomeScreen.kt:591 | ✅ Save to Downloads writes the file | audio/voice_notes.rs |
| WAV to M4A encode (`wavToM4a`) and export to Downloads | AudioExport.kt, AppViewModel.kt:3084 | ✅ AAC .m4a on a phone (WAV kept with a note if it cannot encode); desktop saves the .wav; needs a phone test | AudioExport.java, DocBridge.java |
| Import audio (`GetContent audio/*`, copy into notes media) | HomeScreen.kt:422 | ✅ the picked file is copied and its length read; desktop takes WAV only | screens/home/mod.rs |
| Waveform of 48 bars from the recording | Notes.kt:228 | ✅ | voice_notes.rs:114 |
| Voice comment sheet: "Record voice comment", state subtitles, Post, 56 dp Stop, waveform with seek, Delete / Play / Record again, close-while-recording posts | VoiceSheet.kt:63 | ✅ UI | audio/voice_sheet.rs |
| 29 min "Recording stops at 30 minutes." toast, 30 min stop | VoiceSheet.kt:107 | ✅ | voice_sheet.rs:146 |
| Post as a PDF Sound annotation (`comment_add type:"sound"`) | AppViewModel.kt:1165 | ✅ from the viewer (`NewAnnotation::Sound`); the voice notes screen has no document to post to | viewer/annotate/chrome.rs |
| Voice comment playback inside the comment panel (`saveSound`, play/seek) | VoiceSheet.kt:213 | ✅ needs a phone test | viewer/annotate/comments.rs |
| Local audio playback service (notes list player: previous/next/loop, notification) | LocalAudioService.kt | ✅ background playback with Play/Pause, Stop, Previous, Next, Loop (needs a phone test) | LocalAudioService.java |

---

## F. Note editor (doc 60 + newer Kotlin)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Layout: Back (300 ms beat), More, 34 sp ExtraBold title field, date line, body 18/30, hint "Tap here to continue…" | NoteEditor.kt:142 | ✅ | screens/note/mod.rs |
| Title Next moves to body; empty note focuses title with keyboard | NoteEditor.kt:139 | ✅ | note/mod.rs:65 |
| Toolbar: Bold (primary white 56), Heading, Mind map, Take a photo, Add a photo | NoteEditor.kt:287 | ✅ | note/mod.rs:195 |
| Bold toggle: `**` around the selection, unwraps when already wrapped, caret between `****` | NoteEditor.kt:390 | ✅ | note/markdown.rs |
| Heading toggle: `# ` at line start | NoteEditor.kt:403 | ✅ | note/markdown.rs |
| MarkdownLite styling (faint markers, bold inner, 24 sp heading line) | NoteEditor.kt:366 | ✅ `#` heading lines, `**bold**`, `*italic*`, `~~struck~~`, `code` with faint marks | kit/field.rs |
| Markdown list continuation on Enter (new) | NoteListContinuation.kt | ✅ lists, numbers, tasks; fenced code left alone | note/mod.rs |
| Inline Markdown in card titles (`noteCardTitle`) | MarkdownInline.kt | ✅ `Note::display_title` strips the delimiters | mock.rs |
| Clickable web links in the body, link preview sheet (new, #243) | NoteEditor.kt:260 | ✅ links drawn blue while not writing, tap opens a sheet (Copy / Open) | note/links.rs, note/mod.rs, kit/field.rs |
| Picture row: 150x120, 22 dp corners, tap opens the photo editor, X to remove (file kept) | NoteEditor.kt:248 | ✅ 150x120, 22 pt corners, tap edits, X removes | kit/editor.rs, note/mod.rs |
| Take a photo: camera capture into notes media | AppViewModel.kt:3125 | ✅ `host::take_photo` (Android camera); desktop falls back to the file dialog | note/mod.rs, store.rs |
| Add a photo: PickVisualMedia, copy to `media/<uuid>.jpg` | AppViewModel.kt:3024 | ✅ system picker (file dialog on desktop), JPEG kept in photos/ | store.rs |
| More menu: Pin / Unpin, Share, Delete | NoteEditor.kt:297 | ✅ menu | note/mod.rs:114 |
| Share: ACTION_SEND text with title as subject, list as ☑/☐ lines, body with `**` removed | NoteEditor.kt:418 | ✅ `host::share_text` | note/mod.rs, todo/mod.rs |
| Delete: note and its media files removed | Notes.kt:119 | ✅ photo records and files removed | note/mod.rs |
| Autosave (250 ms debounce) and updated stamp; empty note pruned on close | Notes.kt:143, 129 | ✅ (1 s debounce, atomic write) | store.rs, note/mod.rs:264 |
| Dock to toolbar morph when opening a note | ClearApp.kt:254 | 🟡 owner of the dock; not verified for the note route | screens/home/dock.rs |
| Legacy "thought" notes (reading hint, delete when unedited after 700 ms) | AppViewModel.kt:2990 | ✅ "Tap here to continue…" while unedited; never-written thoughts are dropped on import | note/mod.rs, store.rs |
| Mind map overlay for a text note (Make map from the outline) | NoteEditor.kt:121 | ✅ | note/mod.rs:289 |
| Locked notes (#187): biometric/PIN lock, `lockedFace` on the desk, clipboard guard | AppLock.kt, Notes.kt:90 | 🟡 locked face (desk and widgets), Unlock gate with the phone's prompt, re-locks after a minute; the desk menu still offers Copy on a locked note (Home long-press menu) | note/mod.rs, host.rs |
| Note folders (`folder` field, Folders store) | Folders.kt | ✅ Kotlin folders.json and each item's `folder` are imported; folders list their notes | store.rs |
| Markdown file as a note (#136): open a `.md` as one flowing page of blocks (headings, lists, round task ticks, quotes, code, tables, pictures, links), tap a block to edit in place, tick tasks, save as you go to working copy and original | MarkdownNote.kt:144, MarkdownSave.kt | ✅ `.md` opens as blocks on the viewers' shell (it had been going to the plain text viewer), tap to write in place, ticks, 700 ms autosave; on Android also written back to the document it came from when the grant allows writing (needs a phone test) | note/md_file.rs, note/md_screen.rs |
| Markdown toolbar: Done, Bold, Italic, Code, Heading, Add paragraph, Add task; More: Share, "Open as pages" | MarkdownNote.kt:333 | ✅ at rest Add (Paragraph, Task, Heading) and Share at the foot; writing: Done, Bold, Italic, Code, Heading over the keyboard; More: Share, Open as pages | note/md_screen.rs |
| Quick Preview of a Markdown file (blocks as list items) | MarkdownNote.kt:376 | ✅ the card shows the blocks read-only (headings, lists, ticks, quotes, code, tables, rules, picture words), scrolling under the header, links drawn not followed | quick_preview/markdown.rs |
| Persistence format `notes.json` (id, kind, title, body, items with completedAt, images, audio, wave, pinned, map, folder, archived) | Notes.kt | ✅ own JSON; imports Kotlin `notes.json` once with `folder`, `completedAt` and `archived` items | store.rs |

---

## G. To-Do (doc 61 + newer Kotlin)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| List title hint "List name", Next focuses first item (creates one if empty) | NoteEditor.kt:165 | ✅ | screens/todo/mod.rs:248 |
| Item row: 30 dp tick area, 26 dp ring fading out, Mint fill scaling in (260 ms), check glyph, text 18/26 | NoteEditor.kt:309 | ✅ | todo/mod.rs |
| Done text: 45 % ink + strike-through | NoteEditor.kt:336 | ✅ (`.strike`) | todo/mod.rs:209 |
| Enter in a row inserts a row below and focuses it | NoteEditor.kt:329 | ✅ | todo/mod.rs |
| Backspace on an empty row removes it and focuses the one above (not the only row) | NoteEditor.kt:341 | ✅ | todo/mod.rs |
| "Add an item" row (plus, 55 % ink) and toolbar Plus | NoteEditor.kt:210 | ✅ | todo/mod.rs:379 |
| Toolbar: Add an item, Clear ticked items, Take a photo, Add a photo | NoteEditor.kt:284 | ✅ photos are real (picker; camera on Android) | todo/mod.rs |
| Clear ticked: now archives (not deletes) the done tasks, undo toast, collapsible "Archive" section with completed items by time | Notes.kt:44, NoteEditor.kt:339, 371 | ✅ archives with Undo toast, collapsible "Archive (N)" newest first with completion times, done rows show "Completed …" | todo/archive.rs, todo/mod.rs |
| `completedAt` on tick | Notes.kt:24 | ✅ kept on tick (editor and widget), imported from Kotlin `completedAt` and `archived`; a tick on the desk card leaves it unknown (home/cards.rs) | mock.rs, todo/archive.rs, store.rs |
| Tick haptics `ToggleOn` / `ToggleOff` on the desk card pill | Cards.kt:223 | ✅ | home/cards.rs:445 |
| Desk card: Sage tone, Doto title shrink, 4 pills + "N more", "Nothing on it yet" | Cards.kt:139 | ✅ | home/cards.rs |
| Long-press menu (Pin, Open, Edit picture, Delete with Reject haptic) | HomeScreen.kt:591 | ✅ | home/mod.rs |
| More menu Pin / Share / Delete; share lines `☑`/`☐` | NoteEditor.kt:418 | ✅ share sheet (`host::share_text`), delete removes its photos | todo/mod.rs |
| Close prunes an all-blank list | Notes.kt:129 | ✅ | todo/mod.rs:420 |
| Today card "N to-dos left" / "Nothing left to do", opens the To-Do shelf | DeskPages.kt:696 | ✅ | home/pages.rs:340 |
| Starter "Onboarding" list and migration | AppViewModel.kt:2956 | ✅ `store::seed_notes` puts the welcome note and the Onboarding list on an empty desk (Kotlin `seedNotes`) | store.rs, mock.rs |
| Widget tick path (`NoteFile.toggle`, flipNow) | ArtefactWidgets.kt:447 | ✅ the widget's ticks are applied to the lists (Rust side) | widgets.rs |
| Quick to-do panel (launcher shortcut, QS tile, floating translucent activity) | QuickTodo.kt, QuickTodoActivity.kt, QuickTodoTile.kt | ✅ Rust panel (`todo/quick.rs`) in the floating translucent `QuickTodoActivity`, from shortcut and tile (needs a phone test) | rust-android shortcuts.xml, launch.rs:249 |

---

## H. Mind map (doc 62 + newer Kotlin)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Canvas with pan, pinch zoom (0.2..3), dot grid | MindMap.kt:1003 | ✅ (plus wheel and +/- buttons) | screens/mind_map/mod.rs |
| Fit to screen, glide spring (0.9, 240), first fit instant | MindMap.kt:756 | ✅ | mind_map/mod.rs:165 |
| Node painting: tapered ribbons, depth styles, fold badges with count, selection ring, drop-target Mint ring | MindMap.kt:820 | ✅ | mind_map/draw.rs |
| Tap picks, tap again types; drag moves with offsets; drop on another idea reparents (not onto its own branch); drag centre pans | MindMap.kt gestures | ✅ | mind_map/mod.rs:286 |
| Typing bar (Child, Sibling, Done), select-all on start, newline to space | MindMap.kt:1074 | ✅ | mind_map/bars.rs |
| Selected bar: Child, Sibling, Edit, Colour (palette), Fold/Unfold, Delete | MindMap.kt:1136 | ✅ | mind_map/bars.rs |
| Branch colour palette (8 colours + inherit sweep swatch) | MindMap.kt:1229 | ✅ | mind_map/bars.rs, model.rs `PALETTE` |
| Undo / Redo (80 snapshots) | MindMap.kt:738 | ✅ | mind_map/model.rs (`Work`) |
| Haptics (Rise, Fall, ToggleOn/Off, Tick, Press, Confirm) | doc 62 §6 | ✅ | mind_map/mod.rs |
| More menu: Fit, branch sides, Save as image / PDF / OPML | MindMap.kt:1185 | ✅ Fit, Search, Outline, Layout, Direction, three saves (branch sides are the Balanced / Logic layouts) | mind_map/bars.rs |
| PNG export (4096 px cap), PDF export (one page), OPML write; Downloads + Open action | MindMap.kt:939 | 🟡 PNG, one-page PDF and OPML to Downloads with an Open toast; the PDF is a picture of the map, not vector as Kotlin (needs font embedding) | mind_map/export.rs, mod.rs |
| Six layouts: Balanced, Logic (right), Org, Tree, Timeline, Radial; "Layout" menu | MindMap.kt:215, 638-770 | ✅ six layouts, kept with the map, undoable | mind_map/layout.rs |
| Text direction Auto / LTR / RTL, mirrored layout | MindMap.kt:231, 268 | ✅ Auto / LTR / RTL, mirrored | mind_map/layout.rs, model.rs |
| Search ideas with match count and highlight | MindMap.kt:1522 | ✅ count, previous / next, ring on finds, opens folded branches | mind_map/bars.rs, mod.rs |
| Outline view (list of ideas with indent / outdent), "Map view" toggle | MindMap.kt:2027, 2047 | ✅ lines typed in place, Enter for a new one, Indent / Outdent, Map view (the keys sit at the foot of the screen, not tracked to the keyboard; needs a phone test) | mind_map/outline.rs |
| Per-idea text style: bold, italic, underline, strike, highlight mark, text colour, larger / smaller, alignment | MindMap.kt:158-190, 1694 | ✅ Style tool: bold, italic, underline, strike, highlight (one colour), text colour, larger / smaller, alignment | mind_map/bars.rs, layout.rs |
| Text note outline parser (`parseOutline`: headings, bullets, indent, 400 cap) | MindMap.kt:415 | ✅ headings, bullets, numbers, indentation, bold marks stripped, 400 ideas (tested) | note/mod.rs `parse_outline` |
| 400-idea load cap | MindMap.kt:296 | ✅ | mind_map/mod.rs |
| OPML read (`mindFromOpml`), file preview screen with "Make it a mind map", `msg_not_opml` | MindMap.kt:374, 1863 | ✅ Quick Preview reads `.opml` and offers "Make it a mind map"; `msg_not_opml` (needs a phone test) | mind_map/import.rs, quick_preview/mod.rs |
| Excalidraw import (`mindFromExcalidraw`), `.excalidraw` file handler | MindMap.kt:2122, manifest | ✅ Quick Preview reads `.excalidraw` and offers "Make it a mind map"; VIEW filter in (needs a phone test) | mind_map/import.rs, quick_preview/mod.rs |
| Read-only preview over a text note (`MindMapScreen`) | MindMap.kt:1851 | ✅ the note toolbar opens a read-only preview (drag, pinch, PNG, PDF, "Make it a mind map" turns it editable in place); a preview left with Back is dropped | mind_map/preview.rs, note/mod.rs |
| Desk MapCard (92 dp map well, lavender) | Cards.kt:276 | ✅ | home/cards.rs |
| Empty map pruned on close, new map starts typing the centre | AppViewModel.kt:2983 | ✅ | mind_map/mod.rs:628 |

---

## I. Photo editor (doc 63 + newer Kotlin)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Dark ground, rounded picture area, glass chrome, mode switch with sliding Sky capsule (spring 0.78 / 520) | PhotoEditor.kt:240, 1150 | ✅ replaced by iOS 27 Photos' edit mode: system light or dark ground, picture nearly square-cornered, five floating glass controls, mode bar with a marker that slides | photo_editor/mod.rs, chrome.rs |
| Cancel (X, 300 ms beat) and Done (Sky when changed) | PhotoEditor.kt:450 | ✅ Cancel and Done as glass capsules, Done tinted when changed | photo_editor/chrome.rs |
| Discard-changes dialog "Keep editing" (new) | PhotoEditor.kt:551 | ✅ a menu out of Cancel: Discard Changes / Keep Editing | photo_editor/chrome.rs |
| Adjust: 12 sliders (exposure ±3 2-dec, contrast, highlights, shadows, whites, blacks, vibrance, saturation, clarity, sharpen 0..150, vignette, texture), snap to 0 within 1.2 %, signed readout with U+2212 | PhotoEditor.kt:159, 871 | ✅ (`ADJ`) | photo_editor/develop.rs |
| Felt slider ticks every 1/40 of the range | PhotoEditor.kt:1050 | ✅ a tick ruler for every value, haptic per tick, tap at zero | photo_editor/controls.rs |
| Hold the picture to compare, "Original" capsule fade | PhotoEditor.kt:522, 808 | ✅ (`compare`) | photo_editor/mod.rs |
| Crop: frame with corner arms, Free-shape edge handles, dim 72 %, thirds grid that fades in on drag, 56 dp minimum, constrained to the straightened picture | PhotoEditor.kt:527, 740 | ✅ | photo_editor/geometry.rs, mod.rs:835 |
| Straighten dial ±45° (9 dp per degree, snap near 0, double-tap to 0, tick per degree) | PhotoEditor.kt:1209 | ✅ the same ruler, 9 pt per degree, snap near 0, double tap to 0 | photo_editor/controls.rs, foot.rs |
| Rotate (quarter turns), Mirror, shape chips Free / Original / 1:1 / 4:5 / 3:4 / 4:3 / 16:9 / 9:16 | PhotoEditor.kt:380, 193 | ✅ Rotate and Mirror buttons and the shape chips in Crop; Rotate Left / Right / Flip also in More | photo_editor/foot.rs, chrome.rs |
| EXIF orientation as the start frame (orientation 1-8) | PhotoEditor.kt:1131 | ✅ a picture stored turned is stood upright (pixels rewritten, q95) when the editor opens it | photo_editor/bake.rs |
| Blur mode: brush width 2..16 slider with size dot, Blur / Pixelate / Erase chips, Undo, brush ring under the finger | PhotoEditor.kt:916 | ✅ | photo_editor/marks.rs |
| Draw: pen width 4..40, 10 colours, Undo | PhotoEditor.kt:938 | ✅ 10 colour dots and the width ruler; Undo is the editor's own, with Redo, for every mode | photo_editor/foot.rs |
| Text: Add text, drag with centre snap guide (Lemon), two-finger size and turn, 4 fonts, 3 styles (plain, tag, outline), 10 colours, typing overlay with Done | PhotoEditor.kt:965, 650 | ✅ 4 fonts, 3 styles, 10 inks, pinch to size, two-finger turn (on screen and in the saved picture), snap guide (needs a phone test) | marks.rs, mod.rs |
| Custom font add / choose / "can't be used" (new) | PhotoEditor.kt (`photo_font_*`) | ✅ the text tool's "Aa" opens a list of fonts (4 built in, the user's own after them, the word's own ticked) with "Add a font…" through `host::pick_files` ("photo-font"); the file is copied to `label_fonts/`, checked as a font (<= 64 MB), registered with the text engine and baked in the export; else the "That file isn't a font Artefact can use" toast. Kotlin has 8 built-in faces, Rust 4. Phone: the picker needs a device test | photo_editor/fonts.rs, mod.rs |
| Reset pill (Lemon, fades in when changed) | PhotoEditor.kt:850 | ✅ More ▸ Revert to Original; More ▸ Show Original too | photo_editor/chrome.rs |
| Full-screen photo preview with pinch zoom (new `PhotoPreview`) | PhotoPreview.kt, PhotoEditor.kt:566 | ✅ `Route::PhotoPreview` as iOS 27 Preview's image viewer: Back, name, Edit, More (Save to Downloads, Full Screen); Markup and Crop, Info and Share; a tap puts the bars away; pinch 1-5, drag, double tap | photo_preview/mod.rs |
| Real image source: load the note's file, LightCraft engine `render` / `exportJpeg` (preview 1280 px, debounce 70 ms) | photo.rs (engine), PhotoEditor.kt:347 | ✅ real photos use `artefact::PhotoEditor`: 720 px while a control moves, 1280 px off the UI thread once it rests for 70 ms; mock fallback when no file on disk (needs a phone test) | photo_editor/mod.rs |
| Save: export JPEG q92, paint marks, replace the note's image, "The picture couldn't be saved." | PhotoEditor.kt:451 | ✅ LightCraft export, then blur / pixelate, pen and words painted into the JPEG (needs a phone test for the system monospace face) | photo_editor/bake.rs, mod.rs |
| Open an image file (Files, Recent, another app), save as "<name> edited.jpg" to Downloads | AppViewModel.kt:239, 2895 | 🟡 a picture opened from another app or the picker goes to the editor, Done saves "<name> edited.jpg"; images are not listed in Files / Recent (Files and Home screens) | lib.rs, photo_editor/mod.rs |
| Tools tab ▸ Edit photo (pick photo, new note with it, save copy) | Common.kt, AppViewModel.kt `pickPhotoToEdit` | ✅ Edit photo tool tile opens the picker, then the editor (7a0d9d88) | tools/mod.rs |
| Desk Images shelf and long-press "Edit picture" open the editor | HomeScreen.kt:347, 607 | ✅ | home/mod.rs:489 |

---

## J. Thought of the day (doc 64)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Today card shows quote + reflection (`**` removed, 5 lines, fading) | DeskPages.kt:650 | ✅ | home/pages.rs:264 |
| Daily rotation: `floorMod(epochDay, 30)` over 30 quotes and reflections, changes at local midnight | Thoughts.kt:13 | ✅ | mock.rs, home/pages.rs |
| Localised quotes (ar, de, es, fr, it, pt, pt-BR, ru) | strings arrays | ✅ ar, de, es, fr, it, pt, pt-BR, ru, tr, zh-CN | audio/thoughts.rs |
| Thoughts page: title, three shelves Text / Images / Audios, deck of up to three cards, empty text, "Create new" pill | DeskPages.kt:220 | ✅ | home/pages.rs |
| Deck depth transform (36 k up, scale .863, tints), spring (0.9, 420), swipe with rotation x/width x 9°, throw past quarter width or 1400 px/s with Tick | DeskPages.kt:358 | ✅ | home/pages.rs:598 |
| Front card content (title, date, lead line, pictures, voice length) and long-press menu with Rename sheet | DeskPages.kt:524 | ✅ | home/pages.rs |
| Voice playback from the deck | DeskPages.kt:245 | ✅ a tap on the front voice card plays it | home/pages.rs, home/cards.rs |
| Starter note "Thought of the day" whose card opens the page | HomeScreen.kt:341 | ✅ | home/mod.rs |
| Sky "Thoughts" aurora wallpaper (`sky_thoughts`) | ClearApp.kt:182 | ✅ `Mood::Thoughts`, light and dark | wallpaper.rs |

---

## K. Home-screen widgets (doc 73)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| To-Do widget (110x200 dp min, 2x3, resizable to 340x420), ListCard snapshot with up to 8 tickable row targets (Android 12+) | ArtefactWidgets.kt:407, widget_todo_info.xml | ✅ (hand-painted ListCard, row targets on 12+) | rust-android ArtefactWidgets.kt, WidgetCards.kt; app widgets.rs |
| Instant ticks by "twin" pixel swap, cached PNGs, TOGGLE broadcast, ToggleOn/Off haptic, writes the notes file | ArtefactWidgets.kt:447, 544 | ✅ the card and its every-item-flipped twin are kept; a tick swaps the pill's pixels (no render), click/tick haptic, `widget_ticks.txt` taken in by the app | rust-android ArtefactWidgets.kt, WidgetCards.kt; app widgets.rs |
| "Next list" circle (34 dp, top right) and NEXT_LIST broadcast | ArtefactWidgets.kt:466 | ✅ | rust-android ArtefactWidgets.kt, WidgetCards.kt; app widgets.rs |
| Notes widget (2x2 up to 250x250), starter "Thought of the day" card, "Next note" | ArtefactWidgets.kt:687 | ✅ (starter "Thought of the day" card when there are no notes) | rust-android ArtefactWidgets.kt, WidgetCards.kt; app widgets.rs |
| Recent widget (fanned first pages, opens Files ▸ Recent) and Starred widget (empty card "Star a file and it shows here", opens Files ▸ Starred) | ArtefactWidgets.kt:290 | ✅ the desk's own Recent card (fanned pages) and the first starred file's document card, rendered offscreen like the list cards (`recent.png`, `starred.png`); hand-painted cards with fanned first pages (`widget-pages/<id>.jpg`) stay as the fallback; taps open Files ▸ Recent / Starred or the document | rust-android ArtefactWidgets.kt, WidgetCards.kt; app widgets.rs |
| Configure activity `WidgetPickActivity` (pick which list/note) | WidgetPickActivity.kt | ✅ (a list dialog: the latest, or one list/note) | ArtefactWidgets.kt WidgetPickActivity |
| Compose-to-bitmap snapshot (`ComposeSnapshot` virtual display) and hand-painted fallback cards | ComposeSnapshot.kt, WidgetCards.kt | ✅ same idea, drawn by the app: `widgets.rs` renders the desk's own glass cards (`cards::draw` over the wallpaper, headless rust-glass, 3x) for each list (plus a flipped twin) and note to `widget-cards/*.png` with `index.json` (pill spots); the widget fits the picture whole, ticks swap the pill's pixels; hand-painted cards stay as the fallback until the pictures exist. Recent/Starred: hand-painted with fanned first pages. Needs a phone test (second GPU device on a thread) | widgets.rs render_cards, ArtefactWidgets.kt
| Four receivers, provider XMLs, `widget_card` RemoteViews layout, ripples | AndroidManifest.xml:66-110 | ✅ | rust-android AndroidManifest.xml, res/xml/widget_*_info.xml, layout/widget_card.xml |
| Refresh on every note save (`Widgets.refreshSoon`) | Notes.kt:150 | ✅ (widgets.json rewritten within 0.5 s of a change, then `widgets` host command) | widgets.rs, lib.rs |
| Card taps: open a note (`EXTRA_OPEN_NOTE`), Files, Starred | MainActivity.kt:291-297 | ✅ (`note:<id>`, `todo:<id>`, `doc:<id>`, `files:recent`, `files:starred`) | widgets.rs Tap, lib.rs widget_tap |

---

## L. Platform: manifest, intents, shortcuts, permissions, services (android-platform.md)

| Feature / UX detail | Kotlin ref | Rust status | Rust file |
|---|---|---|---|
| Launcher activity, singleTask, adjustResize, configChanges | AndroidManifest.xml:111 | ✅ | rust-android AndroidManifest.xml |
| Static shortcuts: Quick to-do, Files | shortcuts.xml | ✅ Quick to-do opens `QuickTodoActivity` (go `quicktodo`); Files opens the Files tab | rust-android res/xml/shortcuts.xml, launch.rs:249 |
| Dynamic shortcuts for the two newest documents (`doc:<id>`, icon per kind) | HostBridge shortcuts | ✅ (Rust-only addition) | host.rs:152, HostBridge.java:174 |
| Quick Preview activity (own process, translucent, VIEW filter for PDF / images / text / Office / Markdown / CSV) | AndroidManifest.xml:169 | ✅ | rust-android AndroidManifest.xml |
| VIEW filter on the main activity for `content://` any type (open with Artefact) | AndroidManifest.xml:7 | ✅ VIEW/SEND intents handled in code (copied into files/Documents and opened, also into a running app via onNewIntent); VIEW filters stay on Quick Preview as in Kotlin | DocBridge.java, lib.rs take_in |
| SEND / SEND_MULTIPLE share target for PDFs, Word, Excel, PPT, images, OPML, excalidraw, md, csv, txt | AndroidManifest.xml:125-165, MainActivity.kt:284 | ✅ (first file opens, the others join the library) | rust-android AndroidManifest.xml, DocBridge.java |
| VIEW filters for `.opml` and `.excalidraw` by file name | AndroidManifest.xml:187-217 | ✅ filters on the Quick Preview activity, which imports them as maps (needs a phone test) | AndroidManifest.xml |
| `WindowActivity` ("Open in new window", multi-window document task) | AndroidManifest.xml:150 | ✅ `host::open_window` > command `window` > `WindowActivity` (new document task, launch adjacent, `:window` process, opens the file); needs a phone test | WindowActivity.java, host.rs |
| `QuickTodoActivity`, `QuickTodoRelay`, `QuickTodoTile` (Quick Settings tile, ic_tile_todo) | AndroidManifest.xml:259-300 | ✅ translucent activity in its own process, Quick Settings tile, shortcut (needs a phone test) | QuickTodoTile.java, SettingsBridge.java |
| `TrashCleanup` job service (recently deleted purge) | AndroidManifest.xml:279 | ✅ daily JobService, scheduled at start (needs a phone test) | TrashCleanup.java |
| `ReadAloudService` and `LocalAudioService` (mediaPlayback foreground) | AndroidManifest.xml:291-299 | ✅ both written and wired; LocalAudioService (Rust-only, not in the Kotlin app) has Previous, Play/Pause, Next, Loop and Stop (`host::take_audio_nav`, `host::audio_loop`); needs a phone test | ReadAloudService.java, LocalAudioService.java |
| Widget receivers and `WidgetPickActivity` | AndroidManifest.xml:56-110 | ✅ | manifest |
| `QrScannerActivity` (zxing, fullSensor) | AndroidManifest.xml:50 | ✅ replaced by Camera2 + `rqrr` inside the single activity (needs a phone test) | HostBridge.java:420 |
| FileProvider `.files` / `.share` for share, print, open-in | AndroidManifest.xml:302, file_paths.xml | ✅ (`.share`, files/share/) | rust-android share_paths.xml |
| Permission CAMERA (runtime, asked when the scanner opens) | AndroidManifest.xml:32 | ✅ | HostBridge.java:382 |
| Permission RECORD_AUDIO (runtime, asked at first record) | AndroidManifest.xml:27 | ✅ | VoiceBridge.java:302 |
| Permission VIBRATE (haptics) | AndroidManifest.xml:29 | ✅ | manifest |
| Permission USE_BIOMETRIC (app lock, note lock) | AndroidManifest.xml:21 | ✅ declared and used by the app and note locks (needs a phone test) | AndroidManifest.xml |
| Permissions FOREGROUND_SERVICE, FOREGROUND_SERVICE_MEDIA_PLAYBACK | AndroidManifest.xml:36 | ✅ | manifest |
| Removed READ_PHONE_STATE / legacy storage permissions | AndroidManifest.xml:22-24 | ✅ (not requested) | manifest |
| `queries` for TTS_SERVICE and PROCESS_TEXT | android-platform.md | ✅ | rust-android AndroidManifest.xml |
| Haptic feedback through the vibrator | Feel.* | ✅ | HostBridge.java |
| Share sheet (ACTION_SEND for a file or text) | HostBridge | ✅ command `share` (My QR) and `host::hand_doc` Share/Open with/Print (Files menu); viewer and office still toast | host.rs, DocBridge.java |
| Save image to gallery / Pictures | HostBridge | ✅ (`save_image`) | host.rs:69 |
| Photo picker (single image) | MainActivity.kt:75 | ✅ single, multi-select and camera (needs a phone test) | host.rs, HostBridge.java |
| Notifications (media style, channel, PendingIntents, delete intent) | ReadAloudService.kt:93 | ✅ media style, channel, session, Back/Play-Pause/Forward/Stop, delete intent; the read aloud screen must still call `host::take_media` / `read_aloud_title` / `read_aloud_end` | ReadAloudService.java, VoiceBridge.java, host.rs |
| MediaStore Downloads writer (every export/tool output) | AppViewModel.kt:2386 | ✅ `host::hand_doc(.., Hand::Downloads)` (Files ▸ Save a copy); tool outputs still to wire | DocBridge.java download, host.rs |
| App lock / biometric prompt (`AppLock.kt`, QuickTodo unlock) | AppLock.kt | ✅ BiometricPrompt answers `host::authenticate` and `app_lock?on=` (cover + prompt after 30 s away) (needs a phone test) | HostBridge.java |
| Process-death restore of scan and notes state | AppViewModel.kt:66 | ✅ scan session restored; notes are saved as they change (needs a phone test) | tool_screens/scan.rs, store.rs |

---

## Counts (rows by status)

✅ 265 done, 🟡 4 partial, ❌ 0 missing (recounted 2026-12-30). The table and list below are older.

Total rows 269: ✅ 116 done, 🟡 47 partial, ❌ 106 missing.

---

## Prioritized "Missing / partial" list

1. Engine wiring of the tool screens: `backend.tool()` for Compress, Encryption, Export, Create/Text to PDF, Combine, Crop, Scan Save; plus the shared Downloads writer (`deliver`) and result toasts with Open. This turns seven finished UIs into working tools. (A, B)
2. Platform file plumbing in `HostBridge`: multi-photo picker, any-file picker, audio picker, still-camera capture (Scan, note photos), MediaStore Downloads save, VIEW/SEND intent filters (open-with and share-in), Open-with-chooser. Unblocks A, B, E, F, I. (L)
3. Real note photos: use `host::pick_image`/camera to store real image files, then feed them to the photo editor and its save/export (JPEG q92, replace in note). Remove the procedural-scene seeds. (F, I)
4. Missing Split PDF screen and the Unlock / OCR / Photo-to-edit / PDF-to-text tools (placeholders today). (A7, A8, I)
5. Read aloud on real documents: engine `readingBlocks`/`textRects`, viewer integration with speech and highlights (the viewer bar is a timer), saved position and speed, language wiring, encrypted refusal, then `ReadAloudService` + MediaSession notification + the two FOREGROUND_SERVICE permissions. (D, L)
6. Home-screen widgets (To-Do, Notes, Recent, Starred), the configure activity, the TOGGLE/NEXT broadcasts, and the Quick to-do panel with launcher shortcut and Quick Settings tile. (K, G, L)
7. QR maker gaps: appearance editor (hex ink/paper, contrast rule, rounded, frame, logo, caption, 512/768/1536), PNG/PDF output and insert-into-PDF (`page_add_image`), saved designs, scan history, batch CSV to ZIP/PDF sheets, torch. (C)
8. Mind map: six layouts, RTL direction, search, outline view, per-idea text styling, real PNG/PDF/OPML export, OPML and Excalidraw import and the file preview with "Make it a mind map", 400-idea cap. (H)
9. To-Do: archive on Clear ticked with undo toast and the collapsible Archive section (`completedAt`). Notes: list continuation on Enter, clickable web links with preview, real share sheet instead of copy, locked notes. (G, F)
10. Markdown file as a note (`MarkdownNote`): block editor, toolbar, open-as-pages, Quick Preview of `.md`. (F)
11. Voice: WAV to M4A export and real "Import audio", post voice comments as PDF Sound annotations with playback in the comment panel, mic rationale dialog and storage guard, `LocalAudioService`. (E)
12. Photo editor polish: discard-changes dialog, custom fonts, EXIF start frame, full-screen preview; Thought of the day 30-day rotation and localisation. (I, J)
13. Smaller UI deltas: Encryption/Export underlined tabs instead of pill segmented, Tools aurora blobs, hard-coded Scan default name date, Scan 8-page cap, Photos row on Create PDF, remembered image format. (A, B)
