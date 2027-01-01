# 51 Scan (camera, review, crop, save)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Rust paths start `engine/` (relative to `D:\clearPDF_V2`). Kotlin `engine/Engine.kt` is the app's engine bridge. Strings: `android/app/src/main/res/values/strings.xml` [line].

## 1. Purpose

Scan turns photos taken with the **phone's own camera app** into a PDF. There is no in-app camera preview: each page is an `ACTION_IMAGE_CAPTURE` round trip (MainActivity.kt:69, :125-130). After each photo the app shows a review screen: the page as it will be saved (cropped, straightened, filtered), a strip of thumbnails, five looks, Retake / Crop / Delete, and Save PDF. The scan can also be inserted into an open document instead of making a new file.

Entry points (all call `vm.startScan()` = `toolScreen = ToolScreen.Scan`, ui/AppViewModel.kt:1268):

| Entry | Cite |
|---|---|
| Tools tab tile "New scan" (`home_new_scan` [83]) | ui/desk/Common.kt:87 |
| Create PDF screen row "Scan a document" [276] | ui/ToolScreens.kt:477 |
| Viewer quick tool `QuickTool.Scan` | ui/viewer/QuickTools.kt:187 |
| Pages screen ▸ Insert ▸ "From a scan" (`pages_from_scan` [537]): sets `vm.insertScanAt = doc to at` first | ui/viewer/PagesScreen.kt:308 |
| Process restore with pages (see 5) | ui/AppViewModel.kt:2266 |

Exits:
- Back (glass Back or system Back) → `vm.discardScan()`: deletes every page file, clears pages and name, clears `insertScanAt`, closes the screen. **No confirmation** (ui/ToolScreens.kt:824, ui/AppViewModel.kt:2697-2703).
- Camera cancelled with no pages yet → screen closes (ui/AppViewModel.kt:2655-2660).
- Save PDF → job closes the screen and opens the new PDF (or inserts into the document) (ui/AppViewModel.kt:2740-2749).

## 2. Layout: review screen (`ScanScreen`, ui/ToolScreens.kt:798-918)

`ToolScaffold` (see 50-tool-screens.md §0.3: 64 dp bar, glass Back, `ClearType.Title`, IME padding, action pill at the bottom full width with 16 dp padding).

- Title: "Scan" (`common_tool_scan` [53]) with no pages; else "Page %1$d of %2$d" (`tools_page_of` [313]) for the shown page (:823).
- Action: "Save PDF" (`tools_save_pdf` [314]), enabled when there is at least one page (:825).

Content, top to bottom:

| # | Element | Values | Cite |
|---|---|---|---|
| 1 | File-name row (only when not inserting and a name exists) | Row padding 16/4 dp, `washPanel()` (20 dp corners), clickable, inner padding 16/12 dp; 20 dp `FileText` glass icon; 12 dp; name `BodyStrong` `clear.ink` 1 line ellipsis weight 1; 12 dp; 18 dp `Pencil`. Content description "File name: %1$s. Change" (`tools_scan_name_description` [316]) | :827-842 |
| 2 | Preview panel | Box weight 1, padding 16/8 dp, `washPanel()`, centred | :843 |
| 2a | Ready preview | the processed page image, `Fit`, 16 dp padding | :855-857 |
| 2b | Not ready | the raw thumbnail with its corner outline (`ScanPhoto`, no handles) and a `GlassLoader` (64 dp, Sky) centred | :858-862 |
| 2c | No pages | "Take a photo of each page" (`tools_scan_empty` [317]) `pdfColors.textSecondary` | :866 |
| 3 | Thumbnail strip | horizontally scrolling Row, padding 16/8, 10 dp spacing, centred vertically. Each page: `Image` 56 × 72 dp, `RoundedRectangle(12.dp)` clip, 2.5 dp border Sky on the shown page else transparent, `Crop` scale, tap → show it; content description "Page %1$d" [303]. After them a `GlassCircle` 48 dp with a 24 dp `Plus`, label "Add page" (`tools_add_page` [318]) → `takeScanPhoto()` | :870-886 |
| 4 | Look chips | Row `chipRowFade()` (currently a no-op, ui/home/HomeScreen.kt:520) + horizontal scroll, padding 20/4, 10 dp spacing: one `DeskChip` per `ScanFilter` | :887-893 |
| 5 | Actions row | padding 16/8, 10 dp spacing, centred: three `GlassTextButton`s each weight 1 (height 42 dp, 12 dp padding, alpha 0.5 when no pages): Camera 18 dp + "Retake" (`tools_retake` [320]); Crop 18 dp + "Crop" (`tools_crop` [307]); Trash2 18 dp tinted Tomato + "Delete" (`common_delete` [22]). Labels 1 line, no wrap, ellipsis, colour `clear.ink` | :894-907 |

`DeskChip` (ui/home/HomeScreen.kt:546-562): `GlassChip` height 46 dp, padding 22 dp horizontal; chosen fill `Candy.Chip` #EEF27E @ 94 % fading in over `Fluid.quick()` (260 ms tween); text `Body` 16 sp, `#1C2433` when chosen else `clear.ink`; haptic `Feel.Tick`.

### Looks (`ScanFilter`, ui/ToolScreens.kt:789-796)

| Look | Label | engine mode | level |
|---|---|---|---|
| Original | "Original" [322] | original | 0 |
| AutoColor (default, :803) | "Auto colour" [323] | colour | 50 |
| Grayscale | "Grayscale" [324] | greyscale | 40 |
| Whiteboard | "Whiteboard" [325] | colour | 85 |
| LightText | "Light text" [326] | bw | 60 |

The look applies to **every page** of the scan (one `filter` for the whole screen, :803, :825).

### Name dialog (ui/ToolScreens.kt:909-917)
`PdfDialog` title "File name" (`common_file_name` [38]), confirm "OK" enabled when not blank, Cancel; `PdfField` prefilled with `vm.scanName`. OK → `vm.scanName = name.trim()`.

## 2b. Layout: crop one page (`ScanCrop`, ui/ToolScreens.kt:920-944)

Replaces the review screen while `cropping` names a page file (the review returns early, :816-820). `ToolScaffold` titled "Crop", action "Done" (`common_done` [19]) always enabled → write corners back to that page; Back → cancel (no change).

1. Photo panel: Box weight 1, padding 16/8, `washPanel()`; `ScanPhoto` with drag handles.
2. Row padding 16/8, 10 dp spacing, centred: `GlassTextButton` Sparkles 18 dp + "Auto-detect" (`tools_auto_detect` [308]), enabled only when the engine found edges (`page.found != null`) → corners = found; `GlassTextButton` Maximize 18 dp + "No crop" (`tools_no_crop` [309]) → whole photo.

### `ScanPhoto` drawing (ui/ToolScreens.kt:961-1014)
- The thumbnail is fitted inside the box with padding 24 dp (with handles) or 16 dp (without), centred (:972-975).
- Outside the quad: black @ 50 % (drawn with a `ClipOp.Difference` clip of the quad) (:1002-1004).
- Quad outline: 2 dp, `pdfColors.accent` (Sky #0A84FF) (:1005).
- Handles (crop mode only): white disc radius 11 dp with a 2.5 dp Sky ring at each corner (:1006-1011).

### Corner drag (ui/ToolScreens.kt:978-995)
- Drag start picks the nearest corner within 48 dp; none → the drag is ignored.
- Each move adds `dx/iw`, `dy/ih`, clamped 0..1.
- The new quad is accepted only if it stays a **convex** quadrilateral with consistent winding (`convexQuad`, cross products with 1e-6 tolerance, :946-959); otherwise the move is dropped.
- No haptics, no magnifier, no snapping.

Corner order everywhere: x1,y1 … x4,y4 = top-left, top-right, bottom-right, bottom-left, as fractions of the photo as taken (ui/ToolScreens.kt:778-787; engine doc: engine/crates/automation/src/tools.rs:228). `WHOLE` = 0,0, 1,0, 1,1, 0,1.

## 3. Components and their actions

| Control | Action | Cite |
|---|---|---|
| Back | `discardScan()` | ui/ToolScreens.kt:824 |
| Name row | opens name dialog | :832 |
| Thumbnail | `current = i` | :879 |
| Add page | `takeScanPhoto()` → camera | :883 |
| Look chip | `filter = f` (preview rebuilt) | :892 |
| Retake | `retakeScan(current)` → camera; the result replaces that page | :895, ui/AppViewModel.kt:2626, :2669 |
| Crop | opens ScanCrop for the shown page | :899 |
| Delete | removes the shown page, `current -= 1` (min 0); file is **not** deleted until discard/save. No undo, no confirm | :903 |
| Save PDF | `saveScan(filter)` | :825 |

## 4. Interactions and motion

- On first composition with no pages, the camera opens at once (`LaunchedEffect(Unit) { if (pages.isEmpty()) vm.takeScanPhoto() }`, :809).
- When a page is added, the newest one becomes the shown page (`seen` counter, :811-815). A retake does not change `current`.
- Preview: key = `"<file>|<look>|<corners hash>"`; cached per key in a `HashMap` for the screen's life; built by `vm.scanPreview` off the main thread; `Crossfade` (default Compose crossfade, 300 ms tween, unclear beyond the default) between "photo + loader" and the processed image (:846-864).
- Both rows scroll horizontally with normal fling; no snapping.

## 5. State

| State | Where | Survives |
|---|---|---|
| `scanPages: SnapshotStateList<ScanPage(file, thumb, corners, found)>` | ui/AppViewModel.kt:2227, ui/ToolScreens.kt:783 | rotation; process death via saved state |
| `scanName` | ui/AppViewModel.kt:2230 | same |
| `shotFile`, `retakeIndex`, `imageShot` | ui/AppViewModel.kt:2231-2232, :2047 | same |
| `insertScanAt: Pair<OpenDocument, Int>?` (1-based position) | ui/AppViewModel.kt:2309 | not saved |
| `filter`, `current`, `cropping`, `naming`, preview cache | `remember` in ScanScreen | lost on rotation |

**Process death (#38)**: Android often kills the app while the camera app is in front. The ViewModel registers a saved-state provider under key `"scan"` (`SCAN_STATE`, ui/AppViewModel.kt:66) that writes `ScanSession.encode()` (ui/AppViewModel.kt:2241-2251). On restart it decodes and restores (ui/AppViewModel.kt:2234-2239, :2253-2268): files re-read as thumbnails on IO; if pages exist and no tool is open, the Scan screen opens again. `onScanPhoto` waits for this restore before adding the new photo, so earlier pages stay first (ui/AppViewModel.kt:2657, :2664).

`ScanSession` text format (ui/ScanSession.kt:19-29), one record per line, tab-separated:
```
pdfcraft-scan 1
shot\t<camera output path or empty>
retake\t<index or empty>
image\t<1 if the photo is for Add image, else 0>
name\t<name, newlines and tabs replaced by spaces>
page\t<path>\t<8 corners comma-separated>\t<8 found corners or empty>
```
Decoding rejects a wrong header; drops a page whose corners are not exactly 8 finite numbers or whose path is empty (ui/ScanSession.kt:34-65). The same session carries the viewer's Add image ▸ Camera photo (`forImage`) (ui/AppViewModel.kt:2030-2044, :2632-2653).

## 6. Backend

### Taking a photo
1. `takeScanPhoto(retake?)`: file `cacheDir/camera/scan-<nanoTime>.jpg`; stores `shotFile`, `retakeIndex`; sends it on `cameraShots` (ui/AppViewModel.kt:2618-2624).
2. MainActivity turns it into a `FileProvider` uri (`<package>.files`, path `cache/camera/`) and launches `ActivityResultContracts.TakePicture` (MainActivity.kt:125-130, res/xml/file_paths.xml). No CAMERA permission is declared on purpose (declaring it without granting it makes Android refuse IMAGE_CAPTURE) (AndroidManifest.xml:23-25). No camera app → toast "No app on this phone can do that." [1298] (MainActivity.kt:172-180).
3. `onScanPhoto(ok)` (ui/AppViewModel.kt:2628-2681):
   - cancelled / empty file → if no pages, close the screen.
   - thumbnail: `BitmapFactory` with `inSampleSize = 4`, rotated by EXIF orientation 90/180/270 (ui/AppViewModel.kt:2270-2274, :2683-2695).
   - add or replace (retake) the page with corners = WHOLE; if the name is blank, name = `"Scan yyyy-MM-dd HH.mm.ss"` (Locale.US); open the Scan screen if not open.
   - edge detection: `photo_find_document {path}` (engine/crates/automation/src/lib.rs:296-306 → `camera::find_document_in_photo`), waiting for the engine if it is still starting. If `found` and 8 corners, the page's `corners` and `found` are set to them. Failures are silent (whole photo kept).

### Preview (`scanPreview`, ui/AppViewModel.kt:2276-2306)
On IO: writes the quarter-size thumbnail once to `cacheDir/camera/preview-<photo name>.jpg` (JPEG 92); `doc_create {from:"images", paths:[it], name:"Preview"}`; `doc_info` page size; unless (Original and WHOLE) runs `page_enhance_camera {doc, page:1, corners: fractions × page w/h, mode, level}`; renders at `900/max(w,h)` clamped 0.2..4 on `renders`; always `doc_close {discard_changes:true}`. Null on any failure (loader keeps spinning: the "not ready" branch stays, ui/ToolScreens.kt:850-854).

### Save (`saveScan(filter)`, ui/AppViewModel.kt:2705-2753)
Busy dialog "Saving scan…" (`msg_busy_saving_scan` [1253]); no cancel.
1. `doc_create {from:"images", paths: full photos, name:"Scan"}` (engine lib.rs:454).
2. For each page unless (WHOLE and Original): busy "Cleaning up page %1$d of %2$d…" [1254]; `page_enhance_camera` with corners × that page's size (engine lib.rs:264-295: corners converted from view to user space; level 0..100; mode original/colour/greyscale/bw). Per-page failures are ignored (`runCatching`).
3. OCR if installed: `prepareOcrModels` (IO), `ocr_status.available` → busy "Recognizing text…" [1168], `ocr_recognize {doc}`; failures ignored.
4. `doc_set_info {key:"Title", value: name or "Scan <stamp>"}`.
5. `doc_save {path: temp, full: true}`.
6. Clears pages (deleting their files), name, `insertScanAt`; closes the screen.
7. Inserting: `runTool(target doc, "page_insert_file", {path, at})` (engine lib.rs:324). New file: `safeName(name or "Scan <stamp>")` (adds `.pdf`) to Downloads, toast "Saved as %1$s in Downloads" [1139], then opens it.
8. `finally`: `doc_close {discard_changes:true}` on the scan document.
Errors (engine or IO) → toast with the message; pages are kept if it failed before step 6.

## 7. Edge cases

- Many pages: all thumbnails are held in memory (quarter-size bitmaps) and the strip is a plain Row (not lazy) (ui/ToolScreens.kt:870-882).
- Rotation: look and shown page reset to defaults (`remember`), pages kept.
- Retake index out of range (page deleted meanwhile) → the new photo is appended (ui/AppViewModel.kt:2669).
- Restored session for Add image whose document is no longer open: the photo is deleted (ui/AppViewModel.kt:2635-2640).
- Dark mode: preview panel and chips are glass; the dim overlays are fixed black alphas.
- Large font: action labels ellipsize (1 line) (ui/ToolScreens.kt:897-905).

## 8. Screenshots
To be filled on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Gap |
|---|---|---|
| ToolScaffold bar, Back, Save PDF pill | `button` (`back_beat`, `tinted`) | |
| Preview panel image + crossfade | `image` | crossfade animation: check, else MISSING |
| GlassLoader | `progress` spinner | |
| Thumbnail strip | `scroll` horizontal + `image` with corner 12 and selected border | border ring state: hand-drawn |
| Look chips | `button` chip style with `.selected()` | lemon `#EEF27E` fill |
| Retake / Crop / Delete chips | `button` small | |
| ScanPhoto quad, dim, handles, convex drag | custom painter + `drag` | MISSING: quad crop widget |
| Name dialog | `dialog::alert` + `text_edit` | |
| Camera capture | none | MISSING: platform camera intent / or an in-app camera; FileProvider equivalent |
| Saved-state restore | none | app-level: persist `ScanSession` text before launching the camera |
