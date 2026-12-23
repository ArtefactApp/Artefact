# 32 · Pages screen (thumbnails, organize) and the page menu

Paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`.
Strings from `android/app/src/main/res/values/strings.xml`.

---

## 1. Purpose

**Pages** covers the viewer with the document's pages as a grid of thumbnails. In viewing mode a tap goes
to that page. In organizing mode pages are ticked and then deleted, rotated, extracted, or new pages are
inserted; any page can be moved by holding and dragging it. The same grid is reused to pick pages for
Export ▸ images.

**The page menu** is the floating menu a long press on an empty part of a page opens (no word under the
finger): tools that start at that point, then page tools.

### Entry points to Pages
| Entry | Mode | Cite |
|---|---|---|
| More menu ▸ Pages (`sheet_pages` "Pages") | viewing | `ui/viewer/ViewerSheets.kt:113` |
| Dock / More tools ▸ Organize | organizing | `ui/viewer/QuickTools.kt:180-183` |
| Edit PDF sub-toolbar ▸ Organize pages | organizing | `ui/viewer/Edit.kt:186-189` |
| A file's "Organize" opened from outside the viewer (pending tool) | organizing | `ui/AppViewModel.kt:3526` |
| Export ▸ images (pick pages) | organizing + `imageExport` set | `ui/AppViewModel.kt:2517-2523` |
The screen is composed last in `ViewerScreen` when `controller.pagesOpen` (`ui/viewer/ViewerScreen.kt:544`).

### Exits
`back()` (`ui/viewer/PagesScreen.kt:102-115`), used by Back / Done and system Back (`:115`):
- picking pages for image export, or opened straight into organizing → close the screen (back to the
  document) (`:106-107`);
- organizing begun from the viewing grid → back to viewing, ticks cleared (`:108-110`);
- viewing → close (`:111-113`).
`close()` resets `vm.organizing`, `vm.imageExport` and the ticks, then `pagesOpen = false` (`:96-101`).
Tapping a page in viewing mode also closes after `goToPage` (`:216-219`). Edit PDF and Crop in the
viewing bar close first (`:265-272`). Finishing an image export closes it (`ui/AppViewModel.kt:2545-2547`).

---

## 2. Layout (`ui/viewer/PagesScreen.kt:120-276`)

Back to front:
1. `AuroraScreen` (default mood `AuroraMoods.Tools`): the app's animated wallpaper as the glass host
   (`:121`, `ui/glass/Pages.kt:27-29`). Not the document's backdrop.
2. Column, full size, top padding = status bar ∪ display cutout top inset (`safeTopPadding`,
   `ui/Components.kt:476-478`), bottom padding = navigation bar (`:122`).

### 2.1 Header row (`:123-143`)
Height 64 dp (`TopBarHeight`), horizontal padding 12 dp, centred vertically.
| Element | Spec |
|---|---|
| Leading button, viewing | `GlassBackButton`: 40 dp glass circle, 16 dp back arrow, acts 300 ms after the press (`BackBeatMillis`) (`:132`, `ui/glass/Buttons.kt:162, 324-336`) |
| Leading button, organizing | `GlassCircle` tinted `Candy.Sky` `#0A84FF`, white `Check` 18 dp, label `common_done` "Done"; same 300 ms beat (`rememberBeat`) (`:127-130`) |
| Gap | 14 dp |
| Title | `ClearType.Title` (18 sp / 22 sp, weight 700, tracking −0.2 sp), `clear.ink`, 1 line, weight 1. Text: viewing `pages_title` "Pages"; organizing with none ticked `pages_select` "Select pages"; with ticks `pages_selected_count` "Selected %1$d" (`:135-138`, `strings.xml:511-517`) |
| Undo (organizing, not exporting) | `UndoMenuButton` (40 dp glass circle, `Undo2` 20 dp; opens a GlassMenu "Undo X" / "Redo X"); shown only when the document can undo; then 6 dp (`:139-142`, `ui/viewer/ViewerBars.kt:232-257`) |

### 2.2 Grid (`:144-243`)
`BoxWithConstraints` weight 1 holding a `LazyVerticalGrid`:
| Value | Portrait | Landscape (`screenWidthDp > screenHeightDp`) | Cite |
|---|---|---|---|
| Columns | 2 | 4 | `:89-90` |
| Side padding | 24 dp | 54 dp | `:147` |
| Horizontal gap | 24 dp | 22 dp | `:148` |
| Vertical gap | 12 dp | 12 dp | `:155` |
| Content padding top / bottom | 12 / 16 dp | same | `:153` |
| Card width | `min(136 dp, (maxWidth − 2·side − gap·(cols−1)) / cols)` | same | `:149` |
| Card height | 162 dp | same | `:225` |
Initial scroll: the item of the page being read (`:91`). Item key `"<generation>-<index>"` (`:158`).

Each item (a `Column`, centred horizontally, `:171-240`):
- **Card**: `cardW × 162 dp`, `washPanel()` = a wash surface with `RoundedRectangle(20 dp)` corners
  (`ui/glass/Surfaces.kt:158`). Highlighted cards get a 2 dp `Candy.Sky` border on the same 20 dp shape
  (`:225-226`). Highlighted = ticked, or (viewing) the current page, or the current drop target while
  dragging another page (`:167-169`).
- **Page**: white box fitted in 100 × 116 dp keeping the page's aspect (ratio clamped 0.2..5): width
  100 dp if wider than 100/116, else 116·ratio; height = width/ratio (`:229-232`). The thumbnail image
  fills it with `ContentScale.Fit` once rendered (`:233`). No shadow.
- **Tick** (organizing): `GlassTick` at the card's top-start with 8 dp padding (`:235`): 24 dp box; a 22 dp
  ring (white @ 55 % fill, 2 dp border ink @ 35 %), and over it a 22 dp `Candy.Mint` `#00BFB3` disc with a
  white `Check` 14 dp that scales 0→1 on `GlassMotion.morph()` (spring `damping(0.58)`, `stiffness(420)`)
  (`ui/glass/Pages.kt:73-85`).
- 8 dp, then the page number `ClearType.Label` (13 sp, Medium) in `clear.inkSoft`, then 12 dp (`:237-239`).
- While being dragged, the item is drawn at alpha 0.4 (`:173`).
- Accessibility: `pages_page` "Page %1$d" (`:170, 221`).

### 2.3 Bottom action bar (`:244-274`)
One floating glass capsule: padding 16 dp sides, 10 dp top/bottom; full width; height 60 dp;
`glassBar()` (bar glass, `ChromeCapsule`, blur 2 dp, adaptive ink); inner horizontal padding 6 dp
(`:246-249`). Each action is `OrganizeItem`: equal weight, full height, press scale 0.86, glyph 24 dp in
glass ink, alpha 1 / 0.35 when disabled, the label used only as the accessibility name (no visible text)
(`:314-323`).

| Mode | Actions (Lucide icon · label) | Enabled when | Cite |
|---|---|---|---|
| Viewing | `FilePenLine` · `common_tool_edit_pdf` "Edit PDF" → close, enter Edit PDF; `Crop` · `common_tool_crop` "Crop pages" → close, open Crop | always | `:264-273` |
| Organizing | `FilePlus` · `pages_insert_page` "Insert Page" → Insert sheet | always | `:256` |
| | `FileOutput` · `pages_extract` "Extract" → `vm.extractPages` | ≥ 1 ticked | `:257` |
| | `Trash2` · `common_delete` "Delete" → engine `page_delete`, ticks cleared | ≥ 1 ticked and not all pages | `:258-261` |
| | `RotateCcw` · `pages_rotate_left` "Left" → engine `page_rotate` −90 | ≥ 1 ticked | `:262` |
| | `RotateCw` · `pages_rotate_right` "Right" → engine `page_rotate` +90 | ≥ 1 ticked | `:263` |
| Picking for image export | `Save` · `common_save` "Save" → save images to Pictures; `Share2` · `common_share` "Share" → share images | ≥ 1 ticked | `:251-254` |
There is no confirmation before Delete. Undo is in the header.

### 2.4 Insert sheet (`:277-311`)
`PdfSheet(dim = true)`, title `pages_insert` "Insert":
- Two radio rows (`GlassRadio`, 8 dp gap, label 16 sp `c.text`, padding 12 × 2 dp, role RadioButton):
  - nothing ticked: "At the start" (`pages_at_start`) / "At the end" (`pages_at_end`);
  - else: "Before page %1$d" (first ticked + 1) / "After page %1$d" (last ticked + 1).
  Default: after / at the end (`:279`).
- Divider, then three `SheetRow`s:
  | Row | Action |
  |---|---|
  | `File` · `pages_blank_page` "Blank page" | engine `page_insert_blank` at the position |
  | `FileStack` · `pages_from_file` "From another file" | system picker; the picked file is copied into the cache and inserted with engine `page_insert_file` (`ui/AppViewModel.kt:2325-2331, 2344-2347`) |
  | `Camera` · `pages_from_scan` "From a scan" | sets `insertScanAt = doc to at`, opens Scan; its pages go in at that position (`ui/AppViewModel.kt:2308-2309`) |
- 12 dp bottom space.
- Position (1-based, engine counts before insertion): nothing ticked → `pageCount + 1` or 1; after →
  last ticked + 2; before → first ticked + 1 (`:282-286`).

---

## 3. Interactions

### 3.1 Tap a card (`:213-220`)
- Organizing: toggle its tick.
- Viewing: `goToPage(i)` then close.
Feedback is the default `clickable` indication (ripple); no haptic in this file.

### 3.2 Hold and drag to move (`:175-212`)
- Allowed when the document permits assembly and has more than one page (`canDrag`, `:119`), in both
  viewing and organizing.
- `detectDragGesturesAfterLongPress`: long press starts (`dragFrom = dragTo = i`); while dragging, the
  pointer's grid position is hit-tested against the visible items' bounds; the item under it becomes
  `dragTo` (shown with the blue border). Items do not shift aside; there is no floating copy of the card:
  the source just dims to 40 % (`:173`).
- Drop: if `to != from`, engine `page_move` with `pages = [from+1]` and `to = to+2` when moving later,
  `to+1` when moving earlier (engine positions count before the move) (`:183-193`).
- Cancel resets.
- No auto-scroll when dragging near the grid's edge (none in the code).

### 3.3 Organizing starts with the current page ticked
When organizing turns on with nothing ticked, the page being read is ticked (`:116-117`).

### 3.4 Thumbnails
`LaunchedEffect(i, generation)` per item (`:159-166`): if not cached, render on `engine.thumbnails`
(Default, parallelism 1) with `renderPage(doc, i, scale = 300 / max(width, height), tile = null)`, i.e.
the long side 300 px; failures are ignored (white box stays). Cache is a map per document generation
(`:87`): any edit re-renders every thumbnail as it comes into view.

### 3.5 Motion
Only the tick spring (§2.2) and the glass press of buttons; no enter/exit transition for the screen itself
(it appears and disappears with `pagesOpen`).

---

## 4. State
| State | Where |
|---|---|
| `controller.pagesOpen` | `ui/viewer/ViewerController.kt:70-71` |
| `vm.organizing` | `ui/AppViewModel.kt:1245` |
| `vm.imageExport` (format being exported, "jpg"/"png") | `ui/AppViewModel.kt:2511` |
| ticks `selected: Map<Int, Boolean>`, `thumbs`, `insertMenu`, `dragFrom`, `dragTo` | local, `ui/viewer/PagesScreen.kt:86-94` |
| `openedOrganizing` (opened straight into organizing) | `ui/viewer/PagesScreen.kt:104` |
Nothing is persisted.

## 5. Backend
| Action | Call | Cite |
|---|---|---|
| Delete | `runTool(doc, "page_delete", {pages:[1-based]})` | `ui/viewer/PagesScreen.kt:259` |
| Rotate | `runTool(doc, "page_rotate", {pages, degrees: ±90})` | `:262-263` |
| Move | `runTool(doc, "page_move", {pages:[from+1], to})` | `:191` |
| Insert blank | `runTool(doc, "page_insert_blank", {at})` | `:306` |
| Insert file | `runTool(doc, "page_insert_file", {path, at})` | `ui/AppViewModel.kt:2330` |
| Extract | busy dialog `msg_busy_extracting` "Extracting…"; tool `page_extract` {doc, pages, out} to a temp file, then saved to Downloads as "Pages from <title>.pdf" with an Open action | `ui/AppViewModel.kt:2610-2614, 2373-2380` |
| Export images | per page `renderPage(scale = 200/72)` (200 dpi), JPEG 90 on white or PNG; Save → `Pictures/Artefact` via MediaStore; Share → FileProvider copies + `ACTION_SEND(_MULTIPLE)` chooser; busy text per page | `ui/AppViewModel.kt:2526-2560`, `engine/DocumentFiles.kt:223-236, 171-186` |
`runTool` runs on the commands thread, refreshes the document (new generation → new thumbnails and page
images), and shows any refusal as a toast (`ui/AppViewModel.kt:445-456`).

## 6. Edge cases
- One-page document: no dragging; Delete disabled (cannot delete all pages).
- Assembly forbidden: no dragging; the other tools still call the engine, which refuses with a message
  shown as a toast (`ui/AppViewModel.kt:452-454`).
- Landscape: 4 columns, wider side padding.
- Huge documents: thumbnails render lazily as items appear, one at a time.
- Thumbnail render failure: plain white page.

---

## 7. The page menu (`ui/viewer/PageMenu.kt`)

### 7.1 When
Long press on a page with no word under the finger, no tool, not in Reading Mode
(`ui/viewer/ViewerScreen.kt:283-287`). `vm.longPressPage` first checks for an image under the point: if
there is one it enters Edit PDF with that image selected instead. Otherwise it counts the page's glyphs
and opens `PageMenu(doc, at, screen, pageHasText = glyphs > 0)` (`ui/AppViewModel.kt:1956-1974`).

### 7.2 Layout
- A full-screen transparent layer; a tap anywhere outside the menu closes it (`:67`). No dim.
- `MenuCard` (frosted glass card, corner 24 dp, blur 16 dp, adaptive ink; `ui/glass/Overlays.kt:340-356`),
  width 236 dp (`:77-81`); taps inside are swallowed so they don't close it (`:89`).
- Position: x centred on the finger, kept 8 dp from the edges; y = finger + 24 dp below when it fits
  above `viewH − padBottom`, else above the finger by 24 dp + its height, not above `padTop` (`:68-72`).
- Entry: same unfold as the selection menu: `GlassMotion.unfold()`, scaleX 0.6→1, scaleY 0.4→1, origin top
  (opening down) or bottom (opening up), alpha ×1.6, floating layer (`:73-88`).

### 7.3 Contents (`:91-111`)
6 dp, then:

**PDF:**
- Icon row 56 dp tall, spaced evenly; `MenuIcon` 44 dp boxes with 24 dp glyphs, disabled at 35 %
  (`:98-103`, `ui/viewer/ViewerOverlays.kt:273-282`):
  | Icon | Label | Enabled | Action |
  |---|---|---|---|
  | `MessageSquarePlus` | `page_menu_add_comment` "Add comment" | annotations allowed | note bar at that point (`NotePrompt(doc, at)`) |
  | `Pencil` | `common_tool_draw` "Draw" | annotations allowed | enter Draw |
  | `Type` | `page_menu_add_text` "Add text" | annotations allowed | free-text field at that point (`TextPrompt`) |
  | `Signature` | `common_sign` "Sign" | shown only if form filling or annotation allowed | enter Fill & Sign |
- Inset divider (16 dp sides, 1 dp, ink @ 12 %), 4 dp (`:104-105`).
- `MenuRow`s (16 × 11 dp padding, label BodyStrong, glyph 19 dp at 65 % on the right):
  | Row | Shown | Action |
  |---|---|---|
  | `ScanText` · `common_tool_recognize_text` "Recognize text" | page has no text | OCR |
  | `Crop` · `common_tool_crop` "Crop pages" | always | open Crop |
  | `FilePenLine` · `common_tool_edit_pdf` "Edit PDF" | always | enter Edit PDF |
  | `ImagePlus` · `page_menu_add_image` "Add image" | always | ask photos / camera ("Add image" sheet, `ui/viewer/ViewerScreen.kt:523-530`), placed at that point (`ui/AppViewModel.kt:2023-2028`) |

**Office document (Word, slides, sheet):** rows only (`:92-96`): Edit document (`word_edit`, Word only),
Read aloud, Export as PDF (`office_export_pdf`).

6 dp at the end. Every action first closes the menu.

### 7.4 State
`vm.pageMenu: PageMenu?` (`ui/AppViewModel.kt:1956`); shown only for the matching document
(`ui/viewer/ViewerScreen.kt:522`). No Back handler of its own: system Back goes to the viewer's handlers
(unclear whether that was meant; only the outside tap closes it, `ui/viewer/PageMenu.kt:67`).

---

## 8. Screenshots
To be filled on the second pass.

## 9. Rust port notes
| Kotlin piece | rust-glass widget | Notes |
|---|---|---|
| Wallpaper host | `window` / `panel` | Aurora wallpaper is app code |
| Header Back / Done / Undo | `button` (+ `menu`) | |
| Thumbnail grid | `scroll` + `list` (grid) + `image` | MISSING: a lazy grid with per-item async image loading |
| Hold-and-drag reorder | `drag_drop` | Kotlin has no live reflow; a port may add it |
| Tick | `checkbox` (round, mint) | |
| Action bar | `panel` (glass capsule) + `button` | icon-only buttons with accessibility names |
| Insert sheet | `dialog` / `panel` (sheet) + radio rows + `list` rows | MISSING: radio button (could be `segmented`) |
| Page menu | `menu` / `popup` | icon row + rows, flip above/below, unfold spring |
