# 50 Tool screens (Compress, Encryption, Export, Create, Combine, Crop, plus the screenless tools)

All paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Kotlin files of that package's own `engine/` folder are written `engine/Engine.kt`, `engine/DocumentFiles.kt`; Rust paths always start `engine/crates/` or `engine/mobile/` (relative to `D:\clearPDF_V2`). `MainActivity.kt` is at the package root. "engine lib.rs:N" is short for `engine/crates/automation/src/lib.rs:N` (the tool-name dispatch of `Engine.tool`).
String ids are given with their English text from `android/app/src/main/res/values/strings.xml` (line numbers in brackets).

What the area holds, so nothing is looked for in vain:

| Asked-for tool | Where it is in the Kotlin app |
|---|---|
| Merge | **Combine files** screen (`CombineScreen`, ui/ToolScreens.kt:531) |
| Split | No split screen. The nearest is "Pages from…" extract in the Pages screen: `AppViewModel.extractPages` (ui/AppViewModel.kt:2610). Pages screen is another agent's area. |
| Compress | `CompressScreen` (ui/ToolScreens.kt:274) |
| Convert | `ExportScreen` (ui/ToolScreens.kt:417), Text to PDF dialog (ui/ToolScreens.kt:480), Create PDF from files (ui/AppViewModel.kt:2567), PDF to text (ui/AppViewModel.kt:3532) |
| OCR | No screen. `recognizeText` job (ui/AppViewModel.kt:1271), also run inside Save scan (ui/AppViewModel.kt:2723) |
| Crop | `CropScreen` (ui/ToolScreens.kt:631) |
| Protect | `ProtectScreen` titled "Encryption" (ui/ToolScreens.kt:349) |
| QR | Not present anywhere (see 52-qr-tools.md) |
| Scan | `ScanScreen` (ui/ToolScreens.kt:799), documented in 51-scan.md |
| Export | `ExportScreen` (ui/ToolScreens.kt:417) |

---

## 0. Shared parts

### 0.1 Routing: `ToolScreen` and `ToolScreenHost`

- `ToolScreen` is a sealed class with seven cases: `Compress(doc)`, `Combine(doc?)`, `Protect(doc)`, `Create`, `Crop(doc)`, `Export(doc)`, `Scan` (ui/ToolScreen.kt:4-11).
- `AppViewModel.toolScreen: ToolScreen?` holds the open one; null = none (ui/AppViewModel.kt:1242).
- `ToolScreenHost` maps each case to its composable (ui/ToolScreens.kt:513-523).
- It is drawn in `ClearApp` over the desk or the viewer, inside a full-size Box that takes horizontal `safeDrawing` insets and, while any over-screen is open, a `HoldsTouches` modifier so taps never fall through to the desk/document under it (ui/ClearApp.kt:227-234).
- Root Back handlers step aside while a tool screen is open (`vm.toolScreen == null` guards: ui/ClearApp.kt:162-165). Each tool screen owns its own `BackHandler`.
- Every exit is `vm.toolScreen = null` (or `discardScan()` for Scan).

### 0.2 Background: `GlassToolBackground`

- A `GlassHost` filling the screen whose paint is `Aurora(AuroraMoods.Tools)` (ui/ToolScreens.kt:130-136). `AuroraMoods.Tools` blob centres: (0.9,0.25), (0.1,0.65), (0.0,0.05), (0.8,1.05), (0.45,-0.08) (ui/glass/Backdrops.kt:92).
- All glass on a tool screen refracts this wallpaper and follows Settings ▸ Liquid glass (comment ui/ToolScreens.kt:126-129).

### 0.3 `ToolScaffold` (title-in-bar layout: Create, Crop, Scan, Scan crop)

ui/ToolScreens.kt:96-124.

| Layer / element | Value | Cite |
|---|---|---|
| BackHandler | calls `onBack` | :108 |
| Column insets | `safeTopPadding()` (status bars ∪ display cutout, top only) + `navigationBarsPadding()` + `imePadding()` | :110, ui/Components.kt:476-478 |
| Top bar | height `TopBarHeight` = 64 dp, horizontal padding 12 dp, items vertically centred | :112, ui/viewer/ViewerBars.kt:89 |
| Back | `GlassBackButton` (40 dp glass circle, 16 dp back arrow, fires 300 ms after the tap) | :115, :138-142, ui/glass/Buttons.kt:162, :325-335 |
| Gap | 14 dp | :116 |
| Title | `ClearType.Title` (weight 700, 18 sp, line 22 sp, tracking -0.2 sp), colour `clear.ink` (light #172033, dark #EEF1FF), 1 line, ellipsis, weight 1 | :117, ui/theme/ClearTheme.kt:287, :87-88 |
| Trailing | optional slot at the bar's end | :118 |
| Content | `Column(weight 1, fillMaxWidth)` | :120 |
| Action | if `action != null`: `ActionPill` full width, 16 dp padding all round | :121 |

`viewerBands` parameter is declared (ui/ToolScreens.kt:104-105) but not read anywhere in the function body (lines 107-124). Unclear whether it still does anything.

### 0.4 `ToolPage` (large-title layout: Compress, Encryption, Export)

ui/ToolScreens.kt:175-201.

| Element | Value | Cite |
|---|---|---|
| BackHandler | `onBack` | :185 |
| Insets | `safeTopPadding()` + `navigationBarsPadding()`. **No** `imePadding`: the keyboard covers the pill | :186-188 |
| Top bar | 64 dp tall, 12 dp horizontal padding: `GlassBackButton`, flexible spacer, optional trailing | :189-193 |
| Title | `ClearType.Headline` (700, 26 sp, line 30 sp, tracking -0.5 sp), colour `clear.hero` (#FFFFFF both themes), padding start 24, top 12, bottom 14 dp | :194, ui/theme/ClearTheme.kt:286, :126, :151 |
| Content | Column weight 1 | :195 |
| Action row | full width, padding end 24, bottom 16, top 8 dp, `Arrangement.End`: `ActionPill` at lower right | :196-198 |

### 0.5 `ActionPill`

ui/ToolScreens.kt:214-226. A `GlassPill` (see components doc for GlassPill):

- min width 110 dp, height 50 dp, horizontal padding 24 dp (:220-223).
- Enabled: tint `Candy.Sky` #0A84FF (vivid candy glass), text white. Disabled: no tint (neutral glass), text `clear.inkFaint` (light #172033 @ 40 %, dark #EEF1FF @ 44 %) (:221, :225, ui/theme/ClearTheme.kt:130, :155).
- Text style `ClearType.BodyStrong` (SemiBold 15 sp, line 22 sp), 1 line (:225, ui/theme/ClearTheme.kt:293-294).
- A disabled pill still receives the tap (glass still presses) but `onClick` is skipped (:219).
- Accessibility label = the label text (`label = label`, :224).
- Haptic: GlassPill default `tap = Feel.Tap` (ui/glass/Buttons.kt:241).

### 0.6 `GlassTextButton` (Scan and Scan crop's small actions)

ui/ToolScreens.kt:203-212: `GlassChip` height 42 dp, content padding 12 dp horizontal, alpha 0.5 when disabled (tap ignored), content laid out in a Row with 8 dp spacing (GlassChip default, ui/glass/Buttons.kt:277).

### 0.7 File cards

**`OutlinedFileCard`** (used by Compress and Encryption) ui/ToolScreens.kt:228-252:
- Row, horizontal padding 24 dp outside, then `washPanel()` (wash with 20 dp continuous corners, ui/glass/Surfaces.kt:156-158), inner padding 12 dp all round.
- Thumbnail box 34 × 40 dp, white background; first page rendered at scale `120 / max(w,h)` on the engine's `thumbnails` dispatcher (`Dispatchers.Default.limitedParallelism(1)`, engine/Engine.kt:30) via `session.renderPage(doc, 0, scale, null)`, cropped to fill (:233-238, :243-245). Re-rendered when `doc.info.generation` changes.
- 14 dp gap; name without extension: 16 sp, `pdfColors.label` (= `clear.ink`), 1 line, ellipsis; second line "PDF • <size>" 13 sp `pdfColors.text` (= `clear.ink`) (:247-250, ui/Theme.kt:101, :114).
- No tap action.

**`FileCard`** and **`PdfBadge`** (ui/ToolScreens.kt:144-169) are declared public. `FileCard`: padding 16/6 dp outside, wash panel, 12 dp inside, `PdfBadge` (36 × 43.2 dp, 4 dp corners, `pdfColors.red` = Tomato #FF5B4F, "PDF" white bold at size/3.6 sp, 3 dp bottom padding), name 15 sp, "EXT  •  size" 13 sp `textSecondary`. No caller in the files of this area; unclear whether other screens use them.

### 0.8 `ToolChoice` (radio rows)

ui/ToolScreens.kt:254-271.
- Row, whole row clickable (plain `clickable`, default indication), padding start 8, end 16; with a description: top 6, bottom 8 dp, items top-aligned; without: 0 and centred.
- `GlassRadio` (36 dp touch box, press scale 0.85, role RadioButton; 24 dp ring 2 dp `ink @ 40 %` that fades as a 24 dp Sky disc with 9 dp white dot springs in on `GlassMotion.morph()` = spring damping 0.58 × setting, stiffness 420 × setting) (ui/glass/Pages.kt:57-69, ui/glass/Motion.kt:210). With a description the radio gets 4 dp top padding.
- Name: 16 sp, `pdfColors.label`, SemiBold when there is a description, Normal otherwise. Description: 6 dp gap, 14 sp, `pdfColors.text`. Text column padding start 6, top 10 dp (with description).

### 0.9 Underlined tabs (Encryption and Export)

Same code twice: ui/ToolScreens.kt:381-393 and :436-448.
- Box with 8 dp horizontal padding; a 1 dp full-width line in `pdfColors.divider` (= `clear.line`: light #172033 @ 8 %, dark #EEF1FF @ 10 %) at the bottom (ui/theme/ClearTheme.kt:131, :156).
- Each tab: Column, clickable, 8 dp horizontal padding, width = intrinsic max of its label. Label 16 sp, vertical padding 12 dp, colour `label` when selected else `text` (both are `clear.ink`, so no colour difference in practice, ui/Theme.kt:101, :114). Under it a 2 dp bar, `label` colour when selected, transparent otherwise.
- 14 dp spacer between tab 0 and tab 1.
- No animation of the underline (it switches instantly).

### 0.10 Running a job: busy dialog, messages, delivery

- `job(message, block)` sets `vm.busy = message`, runs the block on `viewModelScope` (main thread; engine calls hop to their own dispatchers), catches any exception and shows `e.userMessage` via `tell`, then clears `busy` (ui/AppViewModel.kt:2360-2373).
- `busy` is drawn as a non-dismissible `GlassDialog` with no title: a 48 dp `GlassLoader` (Sky), 16 dp gap, the message in `BodyStrong` `clear.ink`, start aligned (ui/ClearApp.kt:535-543). There is **no cancel** for any tool job.
- `tell(text, actionLabel?, action?)` queues a message (ui/AppViewModel.kt:111-113). ClearApp shows each as a toast for 6 000 ms when it has an action, else 3 200 ms, then 220 ms gap (ui/ClearApp.kt:143-150).
- `deliver(file, name, mime)` copies the temp file into MediaStore Downloads (`IS_PENDING` 1 then 0; deleted again on failure) and deletes the temp file; then reads the size and tells "Saved as %1$s in Downloads (%2$s)" (`msg_saved_downloads_size` [1140]) or, if size unknown, "Saved as %1$s in Downloads" (`msg_saved_downloads` [1139]), with action "Open" (`common_open` [25]). For a PDF, Open opens it in the app; for other types it fires an `ACTION_VIEW` chooser with read grant (ui/AppViewModel.kt:2375-2384, engine/DocumentFiles.kt:201-221).
- Temp files: `cacheDir/out-<nanoTime>.<ext>` (ui/AppViewModel.kt:2386).
- `copyIn(uri)`: copies a picked file to `cacheDir/picked/<nanoTime>/<display name>`; unreadable → "%1$s couldn't be read." (`msg_named_file_unreadable` [1222]) (ui/AppViewModel.kt:2349-2358).
- `runTool(doc, name, args, onDone)`: calls `eng.tool(name, args + doc)`, refreshes the document, then `onDone`; `MobileException` → toast (ui/AppViewModel.kt:445-456). No busy dialog.
- `Engine.tool` runs on `commands` = `Dispatchers.IO.limitedParallelism(1)` (one engine command at a time) (engine/Engine.kt:24, :33, :40).

---

## 1. Compress PDF

### 1. Purpose
Makes a smaller copy of the open PDF in Downloads at one of three levels.
Entry points: viewer ▸ More sheet "Compress PDF" (ui/viewer/ViewerSheets.kt:125); viewer quick tool `QuickTool.Compress` (ui/viewer/QuickTools.kt:178); Tools tab tile `ToolCatalog.Compress` → pick a PDF → opens it → `openCompress` (ui/desk/Common.kt:96, ui/AppViewModel.kt:3505-3509, :3527). All go through `openCompress(doc)` (ui/AppViewModel.kt:1247).
Exits: Back (glass Back or system Back) → `toolScreen = null` (ui/ToolScreens.kt:283); the job closes it on finish (ui/AppViewModel.kt:2401).

### 2. Layout
`ToolPage` (0.4). Title "Compress PDF" (`common_tool_compress` [49]). Top to bottom (ui/ToolScreens.kt:283-287):
1. `OutlinedFileCard` (0.7).
2. "Compression level:" (`tools_compression_level` [232]) 15 sp `pdfColors.label`, padding start 24, top 28, bottom 4 dp.
3. Three `ToolChoice` rows with descriptions:

| Index | Name | Description |
|---|---|---|
| 0 | "High compression" (`tools_compress_high` [233]) | "Smallest file, images softer" [234] |
| 1 (default) | "Medium compression" [235] | "Balanced file size and quality" [236] |
| 2 | "Low compression" [237] | "Bigger file, images sharpest" [238] |

4. Action pill "Compress" (`tools_compress_action` [231]), always enabled.

Content does not scroll (plain Column). On a short landscape screen the rows can be cut off (no scroll: ui/ToolScreens.kt:283-287).

### 3. Components
File card (no action); three radio rows (tap anywhere on the row selects; `level` state, default 1, ui/ToolScreens.kt:277); action pill → `vm.compress(doc, level)`.

### 5. State
`level` in `remember` (lost on rotation / process death). Reads `doc.info.fileSize`, `doc.title`.

### 6. Backend
`compress(doc, level)` (ui/AppViewModel.kt:2388-2409), busy "Compressing…" (`msg_busy_compressing` [1226]):

| level | ppi | above_ppi | JPEG quality |
|---|---|---|---|
| 0 | 72 | 108 | 40 |
| 1 | 150 | 225 | 60 |
| 2 | 300 | 450 | 80 |

Engine call: `doc_optimize` with `doc`, `path` = temp file, `color` and `gray` both `{downsample:true, ppi, above_ppi, compression:"jpeg", quality}`, `discard_thumbnails:true`, `remove_unreferenced_dests:true` (ui/AppViewModel.kt:2395-2400; dispatcher engine/crates/automation/src/lib.rs:475).
Then `toolScreen = null`. If the output is not smaller than `doc.info.fileSize`, it is deleted and the toast "This file is already as small as it can be." (`msg_compress_no_gain` [1227]) shows. Otherwise delivered as `<title>_compressed.pdf` (ui/AppViewModel.kt:2402-2408).

### 7. Edge cases
Engine error → toast with the error text, screen stays open (the `toolScreen = null` line is after the engine call). Password PDFs: the open document is already unlocked in the engine; the optimized copy's protection is engine behaviour (unclear from the Kotlin).

---

## 2. Encryption (Set password / Remove password)

### 1. Purpose
Saves a password-protected copy, or an unlocked copy of a protected PDF.
Entry points: viewer More sheet "Set password" (`common_tool_set_password` [46]) (ui/viewer/ViewerSheets.kt:127); `QuickTool.Protect` (ui/viewer/QuickTools.kt:179); Tools tile "Encryption" (`tool_encryption` [171]) via pick-a-file (ui/desk/Common.kt:99, ui/AppViewModel.kt:3529). All call `openProtect` (ui/AppViewModel.kt:1256).
Related screenless entry: `FileTool.Unlock` runs `removePassword` directly, or tells "This PDF has no password to remove" (`msg_no_password` [184]) (ui/AppViewModel.kt:3534).
Exits: Back → `toolScreen = null` (ui/ToolScreens.kt:362); success closes it (ui/AppViewModel.kt:2435, :2448).

### 2. Layout
`ToolPage`, title "Encryption". Trailing: `GlassCircle` (40 dp) with a 20 dp `LucideIcons.Info` glyph, label "About passwords" (`tools_about_passwords` [241]) (ui/ToolScreens.kt:366-370).
Content is a vertically scrolling Column (weight 1, `verticalScroll`) (ui/ToolScreens.kt:372):
1. `OutlinedFileCard`.
2. Status row, padding start 26, end 24, top 12 dp: 15 dp icon (`Lock` tinted `Candy.Grape` #5E5CE6 when locked; `LockOpen` tinted `pdfColors.text` otherwise), 8 dp gap, 13 sp text: "This PDF is password-protected" (`tools_unlock_title` [243]) or "This PDF has no password" (`msg_no_password_yet` [174]) (:375-379).
3. 16 dp spacer, then the tabs (0.9): "Set password" | "Remove password" (`tools_unlock_action` [245]) (:381-393).
4. Tab 0 (Set):
   - "Save a copy that asks for a password before it opens" (`tools_set_password_body` [173]) 14 sp, padding 24/24, top 16, bottom 10 (:395).
   - `PasswordField` "New password *" (`tools_new_password` [247]) (:396).
   - If bad: "Use 6 to 128 characters: letters, numbers and symbols, no spaces." (`tools_password_rule` [250]) `ClearType.Caption` (11.5 sp) Tomato #FF5B4F, padding 30/2 dp (:397).
   - `PasswordField` "Repeat the password *" (`tools_repeat_password` [249]) (:398).
   - If mismatch: "The passwords don't match." (`tools_password_mismatch` [251]) same style (:399).
5. Tab 1 (Remove): 14 sp text, padding 24/24, top 16: "Save a copy that opens without its password, for good. Its restrictions on printing, copying and editing are lifted too." (`tools_unlock_body` [244]) if locked, else "This PDF has no password to remove" (:401-404).
6. 16 dp spacer.

Action pill: tab 0 "Set password", enabled when `canSet`; tab 1 "Remove password", enabled when the file is encrypted (:363-365).

### 3. Components

**`PasswordField`** (ui/ToolScreens.kt:290-341):
- Row: horizontal padding 24, vertical 6 dp; height 58 dp; `washPanel()`; 2 dp border on `RoundedRectangle(20.dp)` in the ring colour; inner padding start 16, end 6.
- Ring colour animates (`animateColorAsState`, `Fluid.quick()` = tween 260 ms × Settings duration, Settings easing): error → Tomato; focused → Sky; else transparent (:299-306, ui/glass/Motion.kt:148, :168).
- 18 dp `Lock` icon, Tomato on error else `clear.inkSoft` (light ink @ 64 %, dark @ 68 %); 12 dp gap.
- Placeholder = label with trailing `*` and spaces trimmed, `ClearType.Body` (15 sp), `inkSoft @ 80 %`, shown only while empty (:308, :319).
- `BasicTextField`: single line, `Body` 17 sp `clear.ink`, letter spacing 0 sp when shown / 2 sp when masked; cursor Sky; `PasswordVisualTransformation` when hidden; keyboard type Password; content description = name (:320-328).
- Eye button: 44 dp circle, `pressable` with press scale 0.88; icon 20 dp `Eye` (visible, tinted Sky) / `EyeOff` (hidden, `inkSoft`); label "Hide password" / "Show password" (`ui_hide_password` [379], `ui_show_password` [378]) (:330-339). One `visible` flag is shared by both fields (:356, :396-398).

**Validation** (ui/ToolScreens.kt:358-360):
- `bad` = not empty and (length not in 6..128 or any char < `!` (0x21) or > `~` (0x7E)): printable ASCII, no space.
- `mismatch` = confirm not empty and ≠ pw.
- `canSet` = both non-empty, not bad, not mismatch.

**Tab default**: tab 1 if `doc.info.encrypted`, else 0 (:352-353).

**Info dialog** `PdfDialog` (centred glass alert) title "About passwords", body "The copy is encrypted with AES-256. Keep the password safe: it can't be recovered. To remove the password later, open the copy with it and choose Remove password." (`tools_about_passwords_body` [253]) 14 sp, one button "OK"; dismiss button none (`dismiss = null`) (:409-413).

### 5. State
`tab`, `pw`, `confirm`, `visible`, `info` in `remember` (lost on rotation). Passwords are never stored.

### 6. Backend
**Set**: `protect(doc, password)`, busy "Setting password…" [1229] (ui/AppViewModel.kt:2421-2437): `save(doc)`; `doc_open` a second engine copy of `doc.file` with `doc.password`; `doc_protect {doc: copy, open_password}`; `doc_save {path: temp, full: true}`; always `doc_close {discard_changes: true}`; `toolScreen = null`; deliver `<title>_protected.pdf`. Engine dispatch: engine/crates/automation/src/lib.rs:214, :435, :223, :222.
**Remove**: `removePassword(doc)`, busy "Removing password…" [1230] (ui/AppViewModel.kt:2439-2450): `save(doc)`; `unlockedCopy(doc)` = `doc_open` copy → `doc_unprotect` → `doc_save full` → `doc_close` (ui/AppViewModel.kt:678-692; engine lib.rs:828). Null → error "This file's protection can't be removed" (`msg_unlock_failed` [1231]) shown as a toast. Success → deliver `<title>_unlocked.pdf`.

### 7. Edge cases
Keyboard covers the action pill (ToolPage has no IME padding, ui/ToolScreens.kt:186); the scroll column lets fields move. Certificate-secured files fail to unlock with the message above.

---

## 3. Export PDF

### 1. Purpose
Export the open PDF to an Office/text document, or pick pages to export as images.
Entry points: viewer More sheet "Export as..." (`sheet_export_as` [669]) (ui/viewer/ViewerSheets.kt:124); `QuickTool.Export` (ui/viewer/QuickTools.kt:176); Tools tile "Export PDF" (ui/desk/Common.kt:97, ui/AppViewModel.kt:3528). `openExport` (ui/AppViewModel.kt:729-731).
Exits: Back → null (ui/ToolScreens.kt:432). Export closes it.

### 2. Layout
`ToolPage` "Export PDF" (`common_tool_export` [50]), action "Export" (`tools_export_action` [256]) always enabled (ui/ToolScreens.kt:432-435). Content (no scroll):
1. Tabs "Document" (`tools_export_document` [258]) | "Image" (`tools_export_image` [260]) (:436-448).
2. 12 dp spacer.
3. Only on Document tab when `doc.info.encrypted && !doc.info.allowsCopying`: "This document's security settings don't allow exporting its text. Export images of its pages instead." (`tools_export_not_allowed` [261]) 14 sp `pdfColors.red`, 20 dp padding (:450-452). Export stays enabled (unclear what the engine then does; ui/ToolScreens.kt:432 has no guard).
4. `ToolChoice` rows without descriptions (:453):

| Tab | Rows (label → ext) |
|---|---|
| Document | "Word (docx)" [263] → docx; "Rich Text Format (rtf)" [264] → rtf; "Excel (xlsx)" [265] → xlsx; "PowerPoint (pptx)" [266] → pptx; "Plain text (txt)" [267] → txt |
| Image | "JPEG (jpeg)" [269] → jpg; "PNG (png)" [270] → png |

`format` resets when `tab` changes; on the Image tab it starts at PNG if `vm.lastImageFormat == "png"` (pref `app/imageFormat`, default "jpg") (ui/ToolScreens.kt:421-422, ui/AppViewModel.kt:2514).

### 6. Backend
**Document**: `exportDocument(doc, ext)` busy "Exporting to %1$s…" [1235] with ext upper-cased (ui/AppViewModel.kt:2486-2507).
- txt: every page's `session.pagePlainText` (engine/mobile/src/lib.rs:1070) trimmed, joined with a blank line; all empty → error "This PDF has no text to export. Recognize its text first." (`msg_no_text_to_export` [268]).
- others: `doc_export_office {doc, path}` (engine lib.rs:926).
- MIME: txt text/plain; docx/rtf/xlsx/pptx the OOXML / application/rtf types; fallback text/html (ui/AppViewModel.kt:2498-2505). Delivered as `<title>.<ext>`, toast Open → ACTION_VIEW chooser.

**Image**: `exportImages(doc, ext)` stores `imageFormat`, closes the tool, sets `imageExport = ext`, `organizing = true`, `doc.controller.pagesOpen = true` → the Pages grid opens for picking pages (ui/AppViewModel.kt:2516-2523). From there `writeImages(doc, ext, pages, share)` (ui/AppViewModel.kt:2525-2564): busy "Exporting images…" [1236] then per page "Exporting page %1$d of %2$d…" [1238]; renders each page at 200/72 scale on `renders` dispatcher (2 threads, engine/Engine.kt:27); JPEG flattened on white; compress quality 90; names `<title>_<n>.<ext>`. Share → `ACTION_SEND(_MULTIPLE)` chooser; Save → MediaStore `Pictures/Artefact` and toast "%1$d image(s) saved to Pictures/Artefact" (`msg_images_saved` [1240]) (engine/DocumentFiles.kt:224-236).

---

## 4. Create PDF: "Choose files to make a PDF"

### 1. Purpose
Source picker for making a new PDF.
Entry points: Tools tile "Create PDF" → `openCreate` (ui/desk/Common.kt:92, ui/AppViewModel.kt:1258); Tools "Text to PDF" → `openCreateFromText` sets `createTyping = true` first so the text dialog opens immediately (ui/desk/Common.kt:104, ui/AppViewModel.kt:1261-1266; consumed once at ui/ToolScreens.kt:464).
Exits: Back → null (ui/ToolScreens.kt:463-465); each row closes the screen before acting.

### 2. Layout
`ToolScaffold` title "Choose files to make a PDF" (`tools_create_title` [273]), no action pill (ui/ToolScreens.kt:465).
1. 8 dp spacer.
2. `WashPanel` (28 dp continuous corners, ui/glass/Surfaces.kt:160-164), horizontal padding 16 dp, rows (`GlassRow` with icon and accent, ui/ToolScreens.kt:506-509):
   - `Images` "Photos" (`home_photos` [136]) accent Tangerine #FF9F0A → close, `pickPhotosToPdf()`.
   - `FolderOpen` "Browse files" (`tools_browse_files` [274]) accent Grape #5E5CE6 → close, `pickFiles(Create)`.
3. Eyebrow "OR MAKE A NEW ONE" (`tools_or_make_new` [275] upper-cased), `ClearType.Eyebrow` (SemiBold 11.5 sp, line 14, tracking 1.4 sp), `clear.inkSoft`, padding start 26, top 24, bottom 8 (:471-474, ui/theme/ClearTheme.kt:292).
4. Second `WashPanel`:
   - `Type` "Type or paste text" (`tools_create_from_text` [277]) accent Sky → `typing = true`.
   - `Camera` "Scan a document" (`tools_scan_document` [276]) accent Tomato → close, `startScan()`.

### 3. Text to PDF dialog
`GlassDialog` (ui/ToolScreens.kt:480-503): title "Type or paste text", confirm "Create PDF" (`tools_create_action` [278]) enabled when text not blank, dismiss "Cancel". Content: `GlassTextField` "Name (optional)" (`tools_text_name` [279]); 10 dp; multi-line `GlassTextField` "Write or paste the text here" (`tools_text_hint` [280]) min height 160 dp. Confirm → close dialog, close screen, `createFromText(name, words)`.

### 6. Backend
- Photos: `photoPicks` → activity launches `PickMultipleVisualMedia(ImageOnly)` → `onPhotosPicked` → `onFilesPicked(Create, uris)` (ui/AppViewModel.kt:3705-3713, MainActivity.kt:72, :132).
- Browse: `filePicks` → `OpenMultipleDocuments` with types image/*, text/plain, application/pdf + Office types (MainActivity.kt:65, :116, :253-257).
- `createFrom(uris)` busy "Creating PDF…" [1244]: max 12 files (`MAX_CREATE_FILES`, ui/AppViewModel.kt:3908); more → toast "Only the first %1$d files were used." (`msg_create_first_files` [1246]); copies in, `doc_create_multiple {paths, out, mode:"combine"}` (engine lib.rs:327); saves to Downloads as `<first file name>.pdf`, toast "Saved as … in Downloads", then opens it (ui/AppViewModel.kt:2566-2578).
- `createFromText(name, words)` busy "Creating PDF…": title = name, else first non-blank line with leading `#`/spaces trimmed, max 40 chars, else "Text"; writes `cacheDir/text-<nano>/text.md`; `session.open(md)` then `session.exportOffice(id, "pdf", out)` then `close(id, true)` (Markdown headings/lists/emphasis honoured by the engine); save `<title>.pdf` to Downloads, toast, open; temp files removed in `finally` (ui/AppViewModel.kt:2580-2607; engine/mobile/src/lib.rs:608, :903, :629).
- Picker launch failures: "No app on this phone can do that." [1298] / "Android didn't allow that." [1299] (MainActivity.kt:172-180).

---

## 5. Combine files

### 1. Purpose
Joins 2 to 12 files (PDF, images, text, Office) into one PDF in Downloads.
Entry points:
- Viewer More "Combine files" and `QuickTool.Combine` → `openCombine(doc)`: if the list is empty, the open document is added first (ui/viewer/ViewerSheets.kt:126, ui/viewer/QuickTools.kt:177, ui/AppViewModel.kt:1248-1255).
- Tools tile "Combine files" → file picker first (`pickFiles(Combine)`), screen opens when files come back (ui/desk/Common.kt:93, ui/AppViewModel.kt:2320-2324).
- Files list multi-select ≥ 2 → Combine circle (Grape) → `combineSelected(rows)` (first 12) (ui/desk/FilesScreen.kt:313, ui/AppViewModel.kt:3561-3565).
Exits: Back (glass or system) → `toolScreen = null` and the list is cleared (ui/ToolScreens.kt:540, :543). Success clears both (ui/AppViewModel.kt:2416-2417).

### 2. Layout
Own layout (not ToolScaffold), on `GlassToolBackground`, Column with `safeTopPadding` + `navigationBarsPadding` (no IME padding) (ui/ToolScreens.kt:545-546).
1. Top bar 64 dp, padding 12 dp (:547-561): `GlassBackButton`; 14 dp; title = "%d files" (`tools_file_count` plural [284]) when > 1 file else "Combine files", `ClearType.Title` `clear.ink`, 1 line; trailing `GlassPill` height 44 dp (default 16 dp padding, 8 dp spacing) with an 18 dp `Plus` glyph and "Add files" (`tools_add_files` [288]) in `BodyStrong` → `pickFiles(Combine)`.
2. If > 12 files: "Remove some files: up to 12 can be combined." (`tools_combine_too_many` [289]) 13 sp red, padding 20/8 (:562).
3. `LazyColumn` weight 1, horizontal padding 16 dp, 8 dp spacing, content padding 8 dp vertical (:563). Each row (key = uri) (:564-601):
   - Height 62 dp, `washPanel()`; while dragged, offset by the drag and a 2 dp Sky border on `RoundedRectangle(20.dp)`.
   - Grip: 44 dp box, 20 dp `GripVertical` `inkSoft`, content description "Drag to reorder" (`tools_drag_to_reorder` [290]).
   - Text column weight 1: name without extension `BodyStrong` `ink` 1 line ellipsis; "EXT • size" `Caption` `inkSoft`.
   - Remove: `GlassCircle` 38 dp, 18 dp `Minus` tinted Tomato, label "Remove %1$s" (`tools_remove_file` [292]) → remove + toast "File removed" (`tools_file_removed` [293]). No undo.
   - 10 dp end spacer.
4. `ActionPill` "Combine as PDF" (`tools_combine_as_pdf` [294]) full width, 16 dp padding, enabled when 2..12 files (:539, :604).

### 4. Interactions: drag to reorder
ui/ToolScreens.kt:572-590. Only the grip starts a drag (`detectDragGestures`, starts after touch slop, no long press). Row step `rowPx` = 58 dp (note: rows are 62 dp + 8 dp gap, so the step is shorter than a row pitch, :538). On each move: offset += dy; `steps = offset / rowPx` (truncated); target clamped to list bounds; if changed, the item moves in the list immediately and the offset is reduced by `(to-from)·rowPx`. End/cancel → offset 0, no settle animation. No haptics. No auto-scroll at list edges. Other rows have no placement animation (`LazyColumn` items have no `animateItem`).

### Name dialog
`PdfDialog` "Name the combined file" (`tools_combine_name_title` [295]), confirm "Save" (enabled when not blank), Cancel; `PdfField` with placeholder "File name" (`common_file_name` [38]) prefilled "Combine " + long date (`DateFormat.LONG`, device locale) (ui/ToolScreens.kt:605-613). A `FocusRequester` is passed but never asked for focus in this file (unclear if the field focuses). Confirm → `vm.combine(name.trim() or "Combine")`.

### 6. Backend
`onFilesPicked(Combine)`: names and sizes read on IO; duplicates (same uri) skipped (ui/AppViewModel.kt:2320-2324). Picker types: application/pdf, image/*, text/plain + Office (MainActivity.kt:115).
`combine(name)` busy "Combining…" [1228]: copy every file in, `doc_combine {paths, out}` (engine lib.rs:326), close screen, clear, deliver `safeName(name)` (adds `.pdf`, replaces `\/:*?"<>|` and control chars with `_`) (ui/AppViewModel.kt:2411-2419, engine/DocumentFiles.kt:260-263).

### 5. State
`vm.combineFiles` (SnapshotStateList of `PickedFile(uri, name, size?)`, ui/ToolScreens.kt:619-620, ui/AppViewModel.kt:2224) survives rotation (ViewModel) but not process death. `naming`, drag state in `remember`.

---

## 6. Crop pages

### 1. Purpose
Crop the current page or all pages to a rectangle.
Entry points: viewer page long-press menu "Crop pages" (`common_tool_crop` [51]) (ui/viewer/PageMenu.kt:107); `QuickTool.Crop` (ui/viewer/QuickTools.kt:184); Tools tile via pick-a-file (ui/desk/Common.kt:95, ui/AppViewModel.kt:3530). `openCrop` (ui/AppViewModel.kt:1267). Starts on `doc.viewer.currentPage` (ui/ToolScreens.kt:634).
Exits: Back → null (:647). Save success closes it (ui/AppViewModel.kt:2481).

### 2. Layout
`ToolScaffold`, title "Current page" (`tools_current_page` [299]) or "All pages" (`tools_all_pages` [298]) following the switch; no bottom action; trailing `ActionPill` "Save" (`common_save` [20]) enabled only when the rect changed (ui/ToolScreens.kt:646-654).
1. **Page area**: `BoxWithConstraints` weight 1, padding 16/8 dp, `washPanel()`, centred (:655).
   - Page box fitted with a 32 dp margin on every side: `boxW = min(maxW - 64, (maxH - 64) · ratio)`, `boxH = boxW / ratio`. Touch box is page + 32 dp margin all round (:658-667).
   - White page background, bitmap rendered at `1200 / max(w,h)` scale on `thumbnails` dispatcher, `FillBounds` (:640-645, :713-715).
   - Canvas overlay (:716-746): outside the crop, four rects of black @ 45 %; crop outline 2 dp `pdfColors.toolAccent` (Sky); corner handles = 9 dp radius disc in `pdfColors.menu` (light #F5F7FB, dark #12132B) with a 2 dp Sky ring; edge handles = 44 × 18 dp pills (vertical edges 18 × 44) with 9 dp corner radius, fill `menu`, 2 dp Sky stroke.
2. **Page pill row**, height 76 dp, centred, 12 dp spacing (:752-763): when All pages is on, `GlassCircle` 40 dp `ChevronLeft` 20 dp (alpha 0.35 at first page) "Previous page" [300]; a `glassBar()` capsule min width 110, height 40, padding 18 dp with "Page %1$d" (`tools_page_number` [303]) `BodyStrong`; `ChevronRight` "Next page" [301] (alpha 0.35 on last page).
3. **Controls panel** `WashPanel` padding 16/6 (:764-773): Row height 58, padding start 18, end 10: "All pages" `BodyStrong` weight 1; `GlassToggle` (default accent Mint #00BFB3, ui/glass/Controls.kt:106); 10 dp; `GlassPill` height 40, padding 14: "Reset" (`tools_reset` [305]) `ink` when changed else `inkFaint`; resets to full page (no-op if unchanged).

### 4. Interactions: crop drag
ui/ToolScreens.kt:667-711. On drag start, converts the touch to page fractions; "near" = within 0.08 of an edge (fraction of the page side). Mode: corners first (TL 0, TR 1, BR 2, BL 3), then edges (L 4, T 5, R 6, B 7), then inside → move (8), else nothing. Drag deltas are divided by page size. Move mode clamps so the rect stays in the page. After each step: min size 0.1 of the page in each axis, all edges clamped to 0..1. No haptics, no snapping, no animation. Changing page (arrows) keeps the same fractional rect.

### 5. State
`page`, `allPages`, `rect` (`floatArrayOf(l, t, r, b)` fractions), `bitmap` in `remember` (lost on rotation).

### 6. Backend
Save: rect in points = fraction × page width/height of the shown page (:651-652) → `crop(doc, page or null, rect)` → `runTool(doc, "page_set_box", {rect, pages:[page+1]?})` (no `pages` = all) (ui/AppViewModel.kt:2476-2484; engine lib.rs:452). Then close and toast "The page is cropped." [1233] or "Every page is cropped." [1232]. Undoable through the viewer's undo (engine edit). No busy dialog.

### 7. Edge cases
With All pages on, the rectangle measured on the shown page is applied to every page in points, so pages of different sizes get the same point box (ui/ToolScreens.kt:652).

---

## 7. Screenless document tools in this area

| Tool | Entry | What happens | Cite |
|---|---|---|---|
| Recognize text (OCR) | viewer page menu "Recognize text" (only when the page has no text), `QuickTool.Ocr`, Tools `FileTool.Ocr`, search toast action | busy "Preparing text recognition…" [1166] while `eng.prepareOcrModels` (IO); `ocr_status.available` false → "Text recognition isn't installed in this build." [1167]; busy "Recognizing text…" [1168]; `ocr_recognize {doc}`; refresh; if any page not skipped → `SuccessBanner` "Text recognized (English). It can now be selected, copied, searched and highlighted." [1169] with undo; else "No pages needed recognizing" [1170] | ui/AppViewModel.kt:1270-1299, ui/AppViewModel.kt:584 (search toast action), ui/viewer/PageMenu.kt:106, ui/viewer/QuickTools.kt:185; engine/crates/automation/src/lib.rs:913, :940 |
| PDF to text | Tools "PDF to text" | `exportDocument(doc, "txt")` (section 3) | ui/desk/Common.kt:105, ui/AppViewModel.kt:3532 |
| Find form fields | Tools "Find fields" | blocked if read-only or no form/annotation rights → reason or "This tool is not available due to the document's security settings." [1004]; busy "Looking for places to fill in…" [796]; `form_detect_fields`; "No places to fill in were found on this document" [797] or plural `msg_fields_found` | ui/AppViewModel.kt:2452-2469 |
| Photos to PDF | Tools tile, desk fan, Files "Photos" | photo picker → `createFrom` (section 4) | ui/desk/Common.kt:101, ui/home/CreateDock.kt:397, ui/desk/FilesScreen.kt:327 |
| Extract pages | Pages screen | busy "Extracting…" [1250]; `page_extract {doc, pages 1-based, out}`; deliver "Pages from <title>.pdf" | ui/AppViewModel.kt:2609-2614; engine lib.rs:325 |

`SuccessBanner` is drawn by the viewer (ui/viewer/ViewerScreen.kt:465).

---

## 8. Screenshots
To be filled on the second pass (../screenshots/ holds only `motion/` today).

## 9. Rust port notes

| Kotlin piece | rust-glass widget | Gap |
|---|---|---|
| Glass Back, GlassCircle, GlassPill, ActionPill, GlassChip | `button` (`Button::icon_only`, `.tinted(Sky)`, `.back_beat()` for the 300 ms beat, `.min_width(110)`) | button.rs:84, :110, :147, :132 |
| Aurora Tools wallpaper + GlassHost | `window` / `panel` backdrop | No Aurora mood painter listed in widgets: MISSING (check rust-glass outside widgets) |
| washPanel / WashPanel | `panel` | wash recipe (tint + 1 dp top-to-bottom rim) must match |
| ToolChoice + GlassRadio | `list` rows + custom radio | No radio widget: MISSING (`checkbox` is the closest) |
| Underlined tabs | `segmented` is a pill segmented control | Underline tab style MISSING: draw by hand |
| PasswordField | `text_edit` `.password()` `.icon(Lock)` | animated focus/error ring and 2 sp masked letter spacing: check/extend |
| GlassToggle | `toggle` (`.tint(Mint)`) | |
| Combine list drag | `drag_drop::reorder` | grip-only start and the 58 dp step logic differ |
| Crop overlay and handles | custom painter over `image` | MISSING widget: hand-drawn |
| Busy dialog | `dialog::modal` + `progress` spinner | no cancel needed |
| Toasts with action | `toast` | 3.2 s / 6 s timing |
| GlassDialog / PdfDialog | `dialog::alert` / `modal` | |
| Text to PDF multi-line field | `text_edit` `.rows(n)` | |
| File pickers, MediaStore Downloads, share sheet | none (platform layer) | MISSING in rust-glass; needs a platform bridge |
