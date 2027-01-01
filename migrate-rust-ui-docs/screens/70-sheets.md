# 70 · Sheets (workbook viewer and editor)

Paths ending in `.kt` are relative to `android/app/src/main/java/com/chethan616/clearpdf/` (so
`engine/DocumentTypes.kt` is the Kotlin file there). Paths ending in `.rs` are the Rust engine, relative
to `D:\clearPDF_V2`. `res/...` and `AndroidManifest.xml` are relative to `android/app/src/main/`.

## 1. Purpose

A workbook (`.xlsx .xlsm .xltx .xltm .xlsb .xls .xlt .ods .csv .tsv`, `engine/DocumentTypes.kt:67`) is
shown as a live grid, not as pages. The user can pan, pinch-zoom, choose a cell or range, type a value
or `=formula`, format with a dock of commands, switch sheets, find text, follow cell links, and export,
save as, print or share.

Entry points:
- Any way a document opens (desk, Files, Recent, picker, another app's Open with / Share, Quick Preview's
  Open). `AppViewModel.open` (`ui/AppViewModel.kt:147`) opens it in the engine (`ui/AppViewModel.kt:250`)
  and sets `document`. `ClearApp`'s `Viewer` then picks the sheet screen when `doc.isSheets`
  (`ui/ClearApp.kt:316`). `isSheets` is `info.kind == DocumentKind.SHEETS` (`ui/OpenDocument.kt:87`).
- The engine decides the kind from the bytes; the extension lists only serve pickers and names
  (`engine/DocumentTypes.kt:3-8`).
- Quick Preview shows the same grid read-only (see 72-quick-preview.md, `preview/QuickPreview.kt:390-393`).

Exits:
- Back circle at top left: `vm.closeDocument()` (`ui/sheets/SheetViewer.kt:768`).
- System Back: `BackHandler(enabled = doc != null && vm.toolScreen == null) { vm.closeDocument() }`
  (`ui/ClearApp.kt:162`). There is no sheet-specific Back handler: Back with Find open or a cell chosen
  still closes the document (no handler found in `ui/sheets/SheetViewer.kt`).
- `closeDocument` saves first if dirty; if the source can't be written it shows the read-only prompt
  instead of closing (`ui/AppViewModel.kt:302-318`). A document opened by another app returns to it
  (`ui/AppViewModel.kt:316`).

## 2. Layout

Back to front (`ui/sheets/SheetViewer.kt:743-1075`):

| Layer | What | Source |
|---|---|---|
| 0 | Viewer host: `pdfColors.desk` background, horizontal safe-drawing padding (or nav-bar only when "status bar in documents" is on), `ProvideScreenInk`, `LocalGlassSurface = clear.glass` | `ui/ClearApp.kt:303-317` |
| 1 | The grid canvas, full screen, inside a `layerBackdrop` so the bars' glass refracts it | `ui/sheets/SheetViewer.kt:744-763` |
| 2 | Top column: status-bar spacer, top row, Find row (optional), formula bar (optional) | `ui/sheets/SheetViewer.kt:765-996` |
| 3 | Bottom column with `imePadding()`: sheet tabs or sheet pill, dock, nav-bar spacer | `ui/sheets/SheetViewer.kt:998-1073` |
| 4 | Menus (More / Save as menu, Fill menu, sheet list menu) | `ui/sheets/SheetViewer.kt:1025-1029, 1077-1090` |

The grid runs under the bars. `topPx` = status bar top inset + 64 dp, plus 56 dp when Find is open,
plus 56 dp when a cell is chosen (`ui/sheets/SheetViewer.kt:688-689`). The grid translates its drawing
down by `top` (`ui/sheets/SheetViewer.kt:659`). The bottom bars do not shift the grid; they float over it.

### 2.1 Top row

`Row(fillMaxWidth, padding(horizontal 12 dp, vertical 6 dp), CenterVertically)` (`ui/sheets/SheetViewer.kt:767`).

| Element | Spec | Source |
|---|---|---|
| Back | `GlassCircle`, default size 40 dp (`HeaderButtonSize`, `ui/glass/Buttons.kt:305`), icon `LucideIcons.ChevronLeft` 22 dp, label `common_back` "Back" | `ui/sheets/SheetViewer.kt:768` |
| gap | 10 dp | `:769` |
| Title capsule | `weight(1f)`, `chrome.modifier` (ink probe), `glassBar()` (shape `ChromeCapsule`, blur 2 dp, `ui/glass/Buttons.kt:194`), padding 16 dp h / 6 dp v. Line 1: `doc.title`, `ClearType.BodyStrong` (15 sp SemiBold, line 22 sp, `ui/theme/ClearTheme.kt:293-294`), ink `LocalGlassInk`, 1 line, ellipsis. Line 2: sheet name + `" · edited"` (`sheet_edited` = "edited") when `doc.info.dirty`; `ClearType.Caption` (11.5 sp, line 15 sp, `ui/theme/ClearTheme.kt:296`), ink alpha 0.62, 1 line | `:770-773` |
| gap | 10 dp | `:774` |
| Find | `GlassCircle` 40 dp. Label `viewer_find_in_document` "Find in document". Off: icon `Search` 20 dp, ink colour. On: `surface = Candy.Sky (#0A84FF) @ 0.22`, icon `X` 20 dp tinted `Candy.Sky` | `:775-787` |
| gap | 10 dp | `:788` |
| More | `GlassCircle` 40 dp, icon `MoreHorizontal` 20 dp, label `common_more_options` "More options". Its window bounds are recorded; a tap opens the More menu anchored to it | `:789-793` |

The ink of the top bars comes from `rememberGlassInk(c.ink)` (`ui/sheets/SheetViewer.kt:677`) provided as
`LocalGlassInk` (`:764`): the controls sample the pixels under them for contrast.

### 2.2 Find row (only while `searching`)

`Row(fillMaxWidth, padding(horizontal 12 dp), height 48 dp, spacedBy 8 dp)` (`ui/sheets/SheetViewer.kt:814-821`),
then an 8 dp spacer (`:934`).

| Element | Spec | Source |
|---|---|---|
| Field capsule | `weight(1f)`, full height, `glassBar(shape = ChromeCapsule, surface = Candy.Tomato (#FF5B4F) @ 0.15 when not found else unspecified)`, padding start 14 dp end 8 dp | `:822-831` |
| Search glyph | `Icon(Search)` 18 dp; tint Tomato when not found, else ink @ 0.62; then 10 dp gap | `:833-839` |
| Text field | `BasicTextField`, single line, `ClearType.Body` (15 sp) in ink or Tomato, cursor `Candy.Sky` (Tomato when not found), IME action Search. Own `graphicsLayer {}` so the caret blink does not redraw the glass (GitHub issue 135). Placeholder "Find in document" at ink @ 0.42. Semantics label "Find in document" | `:840-878` |
| Not found | `sheet_not_found` "Not found", `ClearType.Label` (13 sp) Bold, 12 sp, Tomato, padding start 6 end 4 | `:879-886` |
| Hit count | `"${hit+1}/${hits.size}"`, Label SemiBold 12 sp, ink @ 0.62, padding start 6 end 4 | `:887-895` |
| Clear | only when query not empty: 24 dp circle, clickable, icon `X` 15 dp, label `common_clear` "Clear"; tint Tomato or ink @ 0.62. Tap empties query and hits | `:896-914` |
| Previous / Next | only when hits > 1: two `GlassCircle` size 44 dp, icons `ChevronUp` / `ChevronDown` 18 dp, labels `viewer_find_previous` "Previous" / `viewer_find_next` "Next". Wrap around | `:916-931` |

The field takes focus when Find opens (`:796-798`). When the keyboard closes after being open, focus is
cleared so no caret blinks over the sheet (`:799-809`).

### 2.3 Formula bar (only while a cell or range is chosen)

`Row(fillMaxWidth, padding(horizontal 12 dp), height 48 dp, .glass(Capsule, wash = White @ 0.12, blur 14 dp), padding(horizontal 6 dp))`
(`ui/sheets/SheetViewer.kt:937-942`). `glass()` defaults: lens height 16 dp (`ui/glass/Surfaces.kt:40-44`).

| Element | Spec | Source |
|---|---|---|
| Name box | padding 4 dp, `glassBar(surface = Sky @ 0.22)`, padding 10 dp h / 6 dp v. Text `rangeName(...)`: `B4`, `B4:D9`, `B:D` (whole columns), `4:9` (whole rows); `ClearType.Label`, 1 line | `:944-946`, `:1552-1558` |
| Range stats | ranges only: `sheet_stats` "Sum %1$s · Average %2$s · Count %3$d" when the range holds numbers, else `sheet_stats_count` "Count %1$d"; numbers via `NumberFormat` max 2 fraction digits; Label, 1 line, ellipsis, `weight(1f)`, padding 8 dp h. Blank until loaded | `:947-960` |
| Open link | single cell, not editing, and the cell has a link: 36 dp tall capsule, solid `Candy.Sky`, padding end 4 / h 12 dp, `ExternalLink` 15 dp white + 5 dp + `sheet_open_link` "Open link" Label white. `pressable`. Tap: `grid.goTo(link)`; if not an in-workbook place, `vm.openLink(link)` | `:961-975` |
| Editing | `GlassTextField(input, …, weight 1f, padding h 6 dp)`, focus requested on show, IME Done → `commit()`; then 40 dp `pressable` box with `Check` 20 dp tinted Sky, label `common_done` "Done" → `commit()` | `:978-986` |
| Not editing | the cell's input or placeholder `sheet_tap_to_type` "Tap to type a value or =formula" (ink @ 0.42 when empty); `ClearType.Body`, 1 line, ellipsis, `weight(1f)`, padding 8 dp h; `pressable` → editing = true | `:987-993` |

A range shows no field (`:976-977`).

### 2.4 Sheet switcher (above the dock)

Visible (non-hidden) sheets only (`ui/sheets/SheetViewer.kt:1000`).

- 1 sheet: nothing.
- 2 to 4 sheets: `GlassTabs` (`ui/glass/Tabs.kt:84`), padding 12 dp h / 4 dp v, full width, height 44 dp.
  Each tab is the sheet name; accent is the sheet's tab colour (`0xRRGGBB` made opaque) or `Candy.Sky`
  (`ui/sheets/SheetViewer.kt:1001-1008`). Selecting calls `grid.show(index)` and ends editing.
- More than 4: a row (padding 12 dp h / 4 dp v) with a `GlassPill` height 40 dp, horizontal padding 16 dp:
  `Sheet` icon 17 dp, 8 dp, sheet name (`ClearType.Label` at 14 sp), 6 dp, `sheet_of` "%1$d of %2$d"
  (Caption, ink @ 0.62), `ChevronDown` 16 dp. Tap opens a `GlassMenu` anchored to the pill listing every
  visible sheet, the current one with a `Check` icon (`ui/sheets/SheetViewer.kt:1009-1029`).

### 2.5 Dock

`Row(fillMaxWidth, height 64 dp, padding 12 dp h / 8 dp v, spacedBy 10 dp)` (`ui/sheets/SheetViewer.kt:1032-1036`).
Inside: one capsule `weight(1f).fillMaxHeight().glassBar().horizontalScroll().padding(horizontal 8 dp)`
(`:1038-1041`), and, when a cell is chosen, a `GlassCircle` 48 dp, tint `Candy.Sky`, `Check` 19 dp, label
"Done" that clears the choice and editing (`:1068-1070`). Then a nav-bar height spacer (`:1072`).

Each key is `DockKey`: 40 dp `pressable` box, `GlassIcon` 21 dp, alpha 0.35 when disabled; a disabled key
ignores taps (`ui/sheets/SheetViewer.kt:1094-1099`).

Nothing chosen (`:1042-1049`):

| Icon | Label (id, English) | Action |
|---|---|---|
| `FilePdf` | `office_export_pdf` "Export as PDF" | `vm.exportOffice(doc, "pdf")` |
| `SaveAs` | `office_save_as` "Save as" | opens the More menu anchored to this key |
| `Printer` | `sheet_print` "Print" | `vm.print(doc)` |
| `Share2` | `common_share` "Share" | `vm.share(doc)` |
| `Undo2` | `word_undo` "Undo" | `run("edit.undo")`, enabled when `doc.info.undo != null` |
| `Redo2` | `word_redo` "Redo" | `run("edit.redo")`, enabled when `doc.info.redo != null` |

A cell or range chosen (`:1050-1066`):

| Icon | Label | Command |
|---|---|---|
| `Undo2` / `Redo2` | "Undo" / "Redo" | `edit.undo` / `edit.redo` (enabled as above) |
| `Bold` | `word_bold` "Bold" | `home.bold` |
| `Italic` | `word_italic` "Italic" | `home.italic` |
| `PaintBucket` | `sheet_fill` "Fill colour" | opens Fill menu |
| `AlignLeft` / `AlignCenter` / `AlignRight` | "Align left" / "Centre" / "Align right" | `home.alignLeft` / `home.alignCenter` / `home.alignRight` |
| `WrapText` | `sheet_wrap` "Wrap text" | `home.wrapText` |
| `Percent` | `sheet_percent` "Percent" | `home.percent` |
| `Hash` | `sheet_comma` "Thousands separator" | `home.comma` |
| `RowsAdd` | `sheet_insert_row` "Insert row" | `home.insertRows` |
| `ColumnsAdd` | `sheet_insert_column` "Insert column" | `home.insertColumns` |
| `Trash2` | `sheet_clear` "Clear contents" | `edit.clearContents` |

No key shows an "on" state (bold already on etc.): `DockKey` has no selected look (`:1094-1099`).

### 2.6 The grid canvas

Background box: dark `#1F1F1F`, light `pdfColors.surface` (`#F5F7FB`) (`ui/sheets/SheetViewer.kt:444`,
`ui/Theme.kt:92`). The canvas first paints the sheet surface over everything: dark `#1F1F1F`, light white
(`ui/sheets/SheetViewer.kt:440, 1121`). Ink for automatic text: dark `#E3E3E3`, light `pdfColors.text`
(theme ink) (`:660`).

While the layout loads: a `GlassLoader` 64 dp, top centre, `top + 40 dp` from the top (`:445-447`).

Heading strips (sizes in points, scaled): column letters strip height `HEAD_H = 20`, row numbers strip
width `HEAD_W = 36` (`:139-140`). Their pixel size is `HEAD × min(k, 1.5 × density)` where `k = density × scale`,
so they stop growing past 150 % zoom (`:1122`).

Drawing order (`drawSheet`, `:1107-1433`). Four regions, each clipped to itself:
1. Body: scrolls both ways (`:1360`).
2. Frozen rows strip: scrolls only across (`:1361`).
3. Frozen columns strip: scrolls only down (`:1362`).
4. Frozen corner: fixed (`:1363`).

Inside each region, in order:

| Step | Spec | Source |
|---|---|---|
| Grid lines | only if the sheet shows gridlines. 1 px lines, dark `#3C4043`, light `#E1E4EA` | `:1131, 1151-1153` |
| Merges cleared | when merges ≤ 4000: each merged area in view is filled with the sheet surface inset 0.5 px, hiding grid lines through it | `:1155-1163` |
| Fills | cell fill colour over its area (merge area for the first cell of a merge) | `:1179-1182` |
| Data bars | `barColor @ 0.55`, inset 1 pt (k px) on each side, width = `(w − 2k) × bar` | `:1183` |
| Borders | per edge. Weight 1 thin, 2 medium, 3 thick, 0 none; width `max(1, weight × 0.5 × k)`; hair (line 4) 1 px. Line 0 solid, 1 dashed (`[3k, 2k]`), 2 dotted (`[1k, 1.2k]`), 3 double (two lines `max(1, 0.35k)` wide, offset `±max(1, 0.6k)`). Automatic black (`color == 0`) on an unfilled cell in dark theme becomes ink @ 0.85. Inside a merge only edges on the merge's rim draw | `:1132-1133, 1186-1216`, `engine/mobile/src/sheets.rs:44-51` |
| Pictures and charts | body region only. Drawn at `x,y,width,height` points × k | `:1218-1225` |
| Selection | accent `#0A84FF`. Single cell or merged area: fill accent @ 0.08 + 2.5 dp ring. Range: accent @ 0.13 over the range with the active cell punched out (even-odd), the active cell ringed 1.5 dp, then the range ringed 2.5 dp | `:1130, 1227-1253` |
| Search hit | current hit's cell: accent @ 0.20 fill + 2.5 dp ring | `:1255-1263` |
| Text | see below | `:1265-1356` |

After the regions (`:1365-1432`):
- Two selection handles at the range's top-left and bottom-right corners, clipped below and right of the
  headings: shadow circle radius 9 dp black @ 0.12 offset 1.5 dp down, white circle 8 dp, accent ring 8 dp
  width 2.5 dp (`:1365-1375`).
- Frozen dividers, 1 dp, dark `#5F6368`, light `#9AA3B2`, under frozen rows and right of frozen columns (`:1376-1378`).
- Heading strips: background dark `#2D2E30`, light `#F2F4F8` (`:1380, 1384-1385`). Separator lines 1 px,
  dark `#444746`, light `#D5D9E0` (`:1386`). Chosen columns/rows tinted accent @ 0.30 (dark) / 0.16 (light)
  (`:1381`). Labels "A…Z, AA…" and "1, 2…" in 11 sp (divided by font scale) at ink @ 0.6, scaled by
  `min(zoom, 1.5)`, centred; skipped when they don't fit (`:1382-1430`). Frozen headings stay put; the
  others scroll (`:1406-1407, 1428-1429`). Final lines under the column strip and right of the row strip (`:1431-1432`).

Cell text (`:1265-1356`):
- Laid out once per cell at zoom 1 and drawn scaled (`SheetTextCache`, LRU of 6000 cells, 4000 labels,
  `:390-423`).
- Font size `v.size / fontScale` sp (cell size in points; system font scale cancelled), bold, italic,
  underline / strike-through, family 0 sans, 1 serif, 2 monospace (`:1287-1303`).
- Colour: automatic ink → `#15171C` on a light surface (luminance > 0.5), else the sheet ink. A dark chosen
  colour (luminance < 0.22) on an unfilled cell in dark theme is lerped 62 % toward white (`:1277-1284`).
- Padding 2 dp; indent 7 dp per step (`:1272-1273`). Horizontal align `l` / `c` / `r`; vertical `t` (pad/2
  from top), `c`, `b` (pad/2 from bottom, the default) (`:1318-1327`).
- Wrap: wraps at cell width minus padding and indent; else one line (`:1276`).
- Overflow: one unwrapped, unmerged line too long runs on over empty neighbours (up to 8 columns past the
  view), stopping at a cell that holds text or a merge. Right-aligned runs left, centred both ways (`:1328-1349`).
- Rotation −90..90 (non-zero): drawn turned about the cell centre, clipped to the cell (`:1270, 1307-1316`).
  255 ("stacked", `engine/mobile/src/sheets.rs:130`) is treated as not turned (`:1270`).
- Skipped when the area is under 2 px (`:1269`).

### 2.7 Insets, keyboard, tablet

- Top: status bar spacer (`:766`). Bottom: nav-bar spacer (`:1072`). The bottom column has `imePadding()` so
  the dock and tabs ride above the keyboard (`:998`). The top bars do not move with the keyboard.
- When the bars above the grid grow or shrink, the grid shifts its pan by the same amount so cells stay
  still on screen (`:485-493`).
- When the active cell is hidden under the bars, the grid scrolls it into view 60 ms after it changes
  (6 px margin) (`:494-507`).
- No phone/tablet or landscape branches exist in this file. The viewer host keeps horizontal safe-drawing
  padding (camera cut-out) unless "status bar in documents" is on (`ui/ClearApp.kt:306-308`).

## 3. Components

| Component | Where | Notes |
|---|---|---|
| GlassCircle | Back, Find, More, Prev/Next (44 dp), Done (48 dp, Sky tint) | default haptic `Feel.Tap` (`ui/glass/Buttons.kt:360`) |
| glassBar capsule | title, find field, name box, dock | `ui/glass/Buttons.kt:194` |
| glass() capsule | formula bar | wash white @ 0.12, blur 14 dp |
| GlassTextField | formula editing | `ui/sheets/SheetViewer.kt:981` |
| BasicTextField | find field | `:840` |
| GlassTabs | 2–4 sheets | height 44 dp |
| GlassPill + GlassMenu | > 4 sheets | `:1013-1029` |
| GlassMenu | More / Save as, Fill | `:1077-1090` |
| GlassLoader | layout loading | 64 dp |
| Snackbar (vm.tell) | errors | `ui/AppViewModel.kt:111` |

### More menu (`ui/sheets/SheetViewer.kt:1077-1086`)

Opened by More or the dock's Save as key. Formats are fetched with `exportFormats(doc.id)`; a workbook
gives `pdf, xlsx, csv` (`engine/mobile/src/office.rs:217`). Items:
1. `FilePdf` "Export as PDF" → `exportOffice(doc, "pdf")`.
2. For each non-pdf format: `SaveAs` icon, `office_save_as_format` "Save as %1$s" with the format upper-cased
   ("Save as XLSX", "Save as CSV") → `exportOffice(doc, f)`.
3. `Printer` "Print" → `vm.print(doc)`.
4. `Share2` "Share" → `vm.share(doc)`.

### Fill menu (`ui/sheets/SheetViewer.kt:1087-1090`)

All items use the `PaintBucket` icon and run `home.fillColor` with `{color}`:

| Label | Value |
|---|---|
| `sheet_fill_yellow` "Yellow" | `#FFF2A8` |
| `sheet_fill_green` "Green" | `#C9F2D0` |
| `sheet_fill_blue` "Blue" | `#CFE3FF` |
| `sheet_fill_pink` "Pink" | `#FFD3E0` |
| `sheet_fill_none` "No fill" | `none` |

## 4. Interactions and motion

### Taps (`ui/sheets/SheetViewer.kt:549-566, 746-761`)
- Tap gestures use `detectTapGestures` with no double-tap wait, so a tap acts at once (`:550-551`).
- Any press cancels a running fling (`:553`).
- Tap on a column letter: whole column chosen (rows 0..last), active cell at its top; `Feel.Tick`; editing
  ends; Find loses focus (`:555-560, 758-761`). Same for a row number (whole row).
- Tap on a cell: if it is the chosen single cell (not a range) → editing starts (the formula field opens).
  Otherwise `Feel.Tick` (only for a real cell), choose it, end editing (`:746-757`). A tap on the corner
  square chooses nothing (`cellAt` and `headingAt` return null; `:509-543`).
- A tapped cell inside a merge chooses the whole merge (`:520`).

### Range choice (`ui/sheets/SheetViewer.kt:567-657`)
- Down within 26 dp of a selection handle: that handle drags, the opposite corner stays as anchor; `Feel.Press`.
- Otherwise, hold still for the long-press timeout (moving more than touch slop, lifting, or a second finger
  cancels): the cell is chosen as anchor; `Feel.Press`.
- While dragging, the range spans anchor to the cell under the finger; each change gives `Feel.Tick`.
  The active cell stays the anchor if it would leave the range (`:645-654`).
- Auto-scroll: once moved past slop, within 28 dp of an edge the sheet moves 16 dp per pointer event
  (right/bottom edges always, left/top only if already scrolled), clamped (`:609-638`).
- These touches are consumed so the pan does not start (`:614, 1470`).

### Pan, zoom, fling (`panZoomFling`, `ui/sheets/SheetViewer.kt:1439-1531`)
- Starts after touch slop of movement, or for 2+ fingers when `|1 − zoom| × width/2 > slop` (`:1477`).
- One finger pans. Two fingers zoom about the centroid and pan; scale clamped 0.4 to 6 (`:1483-1499`).
- Pan is clamped: x in `[−(colX.last×k − width + 120 dp), 0]`, y in `[−(rowY.last×k − height + 160 dp), 0]`
  (`:1446-1451`). No overscroll or rubber band.
- On release (not after a pinch) with speed ≥ 50 px/s: fling with the platform spline decay
  (`splineBasedDecay`); it stops when it hits both edges at once (`:1507-1528`). New touch cancels it (`:1456`).
- No double-tap zoom, no mouse wheel, no keyboard shortcuts in this file.

### Find (`ui/sheets/SheetViewer.kt:705-718, 847-856`)
- Live: 180 ms after the query or sheet changes, `sheetFind(doc, sheet, q, caseSensitive=false, limit 1000)`;
  hit index resets to 0. IME Search runs it at once and clears focus.
- The current hit is scrolled to near the top-left (24 dp margin; frozen axes untouched) and chosen
  (`:465-476`).
- Closing Find (X) clears hits and query (`:776-782`).

### Animations
- No animated transitions are defined in this file: bars appear and disappear instantly with state
  (`:795, 935`). Glass components bring their own press/morph motion (see components docs).
- The document's rise over the desk is `Reveal` (`ui/ClearApp.kt:226`, other doc).

### Haptics
`Feel.Tick` (cell tap, heading tap, range change), `Feel.Press` (handle grab, long-press start). Mapping:
`Feel.Tick` = PRIMITIVE_TICK 0.8 / `CLOCK_TICK`; `Feel.Press` = PRIMITIVE_TICK 0.45 / `VIRTUAL_KEY`
(`ui/glass/Haptics.kt:96-97, 117-118`).

## 5. State

`SheetGridState` (`ui/sheets/SheetViewer.kt:221-372`), remembered per `docId` (`:375-383`):

| Field | Meaning |
|---|---|
| `sheets` | `List<SheetInfo>` (name, used rows/cols, frozen rows/cols, gridlines, hidden, tabColor) (`engine/mobile/src/sheets.rs:23-35`) |
| `current` | sheet index; on load jumps to the first visible sheet if current is hidden (`:253`) |
| `layout` | `SheetLayout`: cumulative `colX`, `rowY` (points), merges; merge lookup map, merges over 4096 cells (or after 400 000 entries) kept in a list (`:150-180`) |
| `blocks` | cells by `(sheet, blockRow, blockCol)`; block = 50 rows × 20 cols (`:131-132, 227`) |
| `texted` | cells holding text (stops overflow) (`:229`) |
| `pictures` | decoded pictures + painted charts (`:230`) |
| `scale`, `pan` | zoom and offset (px) (`:231-232`) |
| `selected`, `active` | range and the cell typing goes into (`:234-236`) |
| `hits`, `hit` | search results and current index (`:246-247`) |
| `version` | bumped after an edit; reloads sheets, layout, cells (`:249, 369-371`) |

Screen-local (`ui/sheets/SheetViewer.kt:682-704`): `searching`, `query`, `editing`, `input` (formula text),
`menuAt`, `fillMenuAt`, `stats`. All are `remember` only: rotation keeps them (MainActivity handles config
changes itself, `AndroidManifest.xml:99`), process death loses them.

`show(index)` resets layout, choice, hits, pan, pictures (`:257-265`). `goTo(target)` parses `Sheet2!B4`,
`#'My sheet'!A1`, `C7` (strips `$`, takes the first cell of a range), switches sheet and sets the cell as a
one-hit result so it scrolls into view and is chosen (`:346-363`).

Grid size: used rows + 40 and used cols + 8, capped at 20 000 rows and 2 000 columns (`:135-136, 270-271`).

## 6. Backend

All engine calls go through `eng.command { … }` (engine's command dispatcher). Engine signatures in
`engine/mobile/src/lib.rs`:

| Call | When | Source |
|---|---|---|
| `sheets(doc)` | on open and after each edit | `ui/sheets/SheetViewer.kt:252`, `engine/mobile/src/lib.rs:970` |
| `sheetAxes(doc, sheet, 0, rows, 0, cols)` | layout | `:274`, `lib.rs:975` |
| `sheetMerges(doc, sheet)` | layout | `:277`, `lib.rs:1000` |
| `sheetPictures(doc, sheet)` | after layout; bytes decoded with sample size so the long side ≤ 1600 px | `:288-295`, `lib.rs:985` |
| `sheetCharts(doc, sheet)` | after layout; painted with `paintChart(prims, w, h, scale 3)` | `:296-299`, `lib.rs:995` |
| `sheetCells(doc, sheet, r0, 50, c0, 20)` | per block in view (1 block each way, 2 when scale < 0.75 plus the current) | `:304-334, 452-463`, `lib.rs:980` |
| `sheetInput(doc, sheet, row, col)` | formula bar text for the active cell (formula, else value as typed) | `:692-695`, `lib.rs:965` |
| `sheetStats(doc, sheet, area)` | 120 ms after a range settles | `:697-704`, `lib.rs:990` |
| `sheetFind(doc, sheet, q, false, 1000)` | Find | `:714, 852`, `lib.rs:1005` |
| `sheetCommand(doc, sheet, area, command, json)` | dock keys, fills, undo/redo; area = selection or A1 | `:723-730`, `lib.rs:923` |
| `sheetSetCell(doc, sheet, row, col, input)` | commit; engine runs `cell.set {input}` | `:731-739`, `lib.rs:959` |
| `exportFormats(doc)` | More menu | `:1079`, `lib.rs:910` |
| `exportOffice(doc, fmt, path)` | Export / Save as / Print | `ui/AppViewModel.kt:2861-2870, 663-669`, `lib.rs:903` |
| `saveOffice(doc, path)` | save on close / pause | `ui/AppViewModel.kt:399`, `lib.rs:915` |

After a successful command or commit: `grid.changed()` and `vm.refresh(doc)` (`ui/sheets/SheetViewer.kt:719-722`),
which re-reads `document(doc)` so `dirty`, `undo`, `redo` update (`ui/AppViewModel.kt:424-430`). Failures show
`vm.tell(it.userMessage)` as a snackbar (`:728, 737`).

Exports: `exportOffice` writes a temp file named `<title>.<format>` and calls `deliver` (Downloads + offer to
open) (`ui/AppViewModel.kt:2861-2870`). Print exports PDF first then sends it to the activity's print
channel; if printing is not allowed, "Print unavailable: the author has disabled printing for this
document." (`ui/AppViewModel.kt:656-669`). Share saves, then shares the working copy with
`DocumentTypes.mimeOf(name)` (`ui/AppViewModel.kt:593-602`). Links: `mailto`/`tel` open at once, `http(s)`
set `linkPrompt`, shown as a dialog titled `root_open_link_title` "Open web page" (`ui/ClearApp.kt:511`), others say "This link goes to a file Artefact can't open from here"
(`ui/AppViewModel.kt:555-562`).

Charts (`ui/sheets/SheetCharts.kt:20-164`): the engine returns drawing steps (JSON) in points; the app
paints them on an ARGB bitmap at `min(scale, 2400 / longSide)` px per point. Steps:

| Step | Drawing |
|---|---|
| `Rect {x,y,w,h,radius,fill,stroke}` | round rect, fill then stroke (`:68-78`) |
| `Line {pts,color,width,dash}` | path, round caps/joins, width ≥ 0.5, dash `[4w, 3w]` (`:79-86`) |
| `Polygon {pts,fill,stroke}` | closed path (`:87-94`) |
| `Wedge {cx,cy,r_outer,r_inner,a0,a1,fill,stroke}` | angles from 12 o'clock clockwise (radians); full circle / donut when sweep ≥ 359.99° (`:95-121`) |
| `Circle {cx,cy,r,fill,stroke}` | (`:122-131`) |
| `Text {text,color,size,bold,align,valign,x,y,rotation}` | sans-serif normal/bold, align Left/Center/Right, valign Top (default)/Middle/Bottom, rotated about (x,y) (`:132-160`) |

Colours are `[r,g,b,a]` arrays; stroke is `[color, width]` (`:39-49`).

Threading: engine calls are suspend calls on the engine's command context; decoding pictures happens inside
the same `eng.command` block (`:286-301`). Out-of-date results (sheet switched) are dropped (`:281, 301, 331`).

## 7. Edge cases

- Empty or failed sheet list: `sheets` becomes empty, the loader shows forever (no error text) (`:252, 379, 445`).
- Layout fetch failure: `layout = null` (loader) (`:279, 285`).
- Hidden sheets never show in tabs or the menu (`:1000`).
- Huge sheets: capped at 20 000 × 2 000 (`:270-271`); grid lines through merges skipped beyond 4000 merges (`:1155`).
- Password-protected workbooks: the engine raises NeedsPassword / WrongPassword (`engine/mobile/src/sheets.rs:161-167`),
  handled by the open flow's password dialog (`ui/AppViewModel.kt:276-279`).
- Read-only source: changes go to the working copy; closing offers Save a copy (`ui/AppViewModel.kt:404-407, 308-310`).
- Dark mode: sheet surface `#1F1F1F`, automatic borders and dark text lifted (above).
- Large font: cell text and heading labels divide by `fontScale`, so they do not grow with the system font
  (`:1289, 1383`). The bars' text does grow.
- RTL: nothing in this file mirrors the grid; column A is always at the left (unclear whether intended; no
  layout direction checks found in `ui/sheets/SheetViewer.kt`).
- Process death: the open document itself is not restored by this screen (state is `remember` only).

## 8. Screenshots

To be filled on the second pass (files in `../screenshots/`).

## 9. Rust port notes

| Kotlin | rust-glass |
|---|---|
| Back / Find / More / Prev / Next / Done circles | `button` (round), `press` |
| Title capsule, name box, dock capsule | `panel` (capsule glass) |
| Formula bar glass | `panel` with wash and blur |
| Find field, formula field | `text_edit`, `search` (search field look) |
| Sheet tabs (2–4) | `tab_bar` or `segmented` |
| Sheet pill + list, More menu, Fill menu | `button` + `menu` / `popup` |
| Dock horizontal scroll | `scroll` (horizontal) |
| Loader | `progress` |
| Errors | `toast` |

Missing from rust-glass (to build):
- A virtualised spreadsheet canvas: block fetch, frozen panes, heading strips, merges, borders (dash, dot,
  double, hair), data bars, text overflow into empty neighbours, rotated text, pinch zoom 0.4–6 with spline
  fling, selection handles and drag-to-extend with edge auto-scroll.
- A text layout cache drawn scaled (lay out at zoom 1, draw at any zoom).
- The chart painter (JSON steps → raster or vector), or draw the steps straight in the renderer.
- Ink sampling of pixels under the bars (`rememberGlassInk`) if the glass library has no equivalent.
