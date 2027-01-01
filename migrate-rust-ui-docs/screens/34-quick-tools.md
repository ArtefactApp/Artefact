# 34 · Quick tools: the viewer dock, More tools, Customize toolbar, tool preferences

Paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`.
Strings from `android/app/src/main/res/values/strings.xml`.

---

## 1. Purpose

The viewer's bottom dock (`QuickToolbar`) holds the reader's chosen tools as glyphs on one glass capsule,
plus a blue "More tools" circle. The circle opens an anchored menu with every other tool and "Customize
toolbar". Customize leads to the More tools card, whose pill opens the drag-and-drop editor that arranges
which tools sit on the dock. `ToolPrefs` keeps each annotation tool's last colour, opacity, width and size.

### Entry and exit
- The dock shows whenever the viewer's bars show, no tool is active, Find is closed, Reading Mode is off,
  Read Aloud is not playing and no form-field bar is up (`ui/viewer/ViewerScreen.kt:462-481`).
- It hides with the bars (tap on the page, scrolling) (`ui/viewer/ViewerBars.kt:195-229`).
- A tool that opens a sub-toolbar replaces the dock with `ToolSubToolbar` until the tool is left
  (`ui/viewer/ViewerScreen.kt:482-484`).
- The More tools card and the customizer close with their X, a tap outside, or after a choice.

---

## 2. Every tool (`QuickTool`, `ui/viewer/QuickTools.kt:73-127`)

`label` is the dock's accessibility name (no text is visible on the dock); `title` is the name in menus and
tiles. Hues are `ToolHues` (`ui/viewer/ViewerSheets.kt:512-529`).

| # | Enum (id) | Icon (Lucide) | label → text | title → text | Hue | Action (`runQuickTool`, `:162-194`) |
|---|---|---|---|---|---|---|
| 1 | Edit (`edit`) | `FilePenLine` | `common_tool_edit_pdf` Edit PDF | same | edit `#EC5BA6` | PDF: enter Edit PDF; office: start Word editing |
| 2 | Comment (`comment`) | `MessageSquareText` | `common_tool_comment` Comment | same | comment `#F2A93B` | enter Comment tool |
| 3 | Highlight (`highlight`) | `Highlighter` | `common_tool_highlight` Highlight | same | text `#F2A93B` | enter Markup tool |
| 4 | Draw (`draw`) | `PenLine` | `common_tool_draw` Draw | same | sign `#9B7CF2` | enter Draw tool |
| 5 | FillSign (`fillsign`) | `Signature` | `common_tool_fill_sign` Fill & Sign | same | sign `#9B7CF2` | enter Fill & Sign |
| 6 | Export (`export`) | `FileOutput` | `common_tool_export` Export PDF | same | export `#F2615C` | `openExport` |
| 7 | Combine (`combine`) | `Combine` | `toolbar_label_combine` Combine | `common_tool_combine` Combine files | combine `#8F8CF5` | `openCombine` (this document first) |
| 8 | Compress (`compress`) | `FileArchive` | `toolbar_label_compress` Compress | `common_tool_compress` Compress PDF | compress `#3CC8C2` | `openCompress` |
| 9 | Protect (`protect`) | `FileLock2` | `tool_encryption` Encryption | same | protect `#8F8CF5` | `openProtect` |
| 10 | Organize (`organize`) | `LayoutGrid` | `toolbar_label_organize` Organize | `common_tool_organize` Organize pages | organize `#9FD848` | Pages screen in organizing mode (doc 32) |
| 11 | Crop (`crop`) | `Crop` | `toolbar_label_crop` Crop | `common_tool_crop` Crop pages | crop `#6E9BF2` | `openCrop` |
| 12 | Ocr (`ocr`) | `ScanText` | `toolbar_label_recognize` Recognize | `common_tool_recognize_text` Recognize text | ocr `#5BCB6B` | `recognizeText` |
| 13 | Create (`create`) | `FilePlus2` | `common_tool_create_pdf` Create PDF | same | create `#F2615C` | `openCreate` |
| 14 | Text (`text`) | `Type` | `toolbar_label_add_text` Add text | `toolbar_tool_text` Text | text `#F2A93B` | enter Text tool |
| 15 | Scan (`scan`) | `Camera` | `common_tool_scan` Scan | same | scan `#3CC8C2` | `startScan` |
| 16 | ReadAloud (`readaloud`) | `Speech` | `common_tool_read_aloud` Read aloud | same | read `#6E9BF2` | `startReadAloud` |
| 17 | Present (`present`) | `Presentation` | `office_present` Present | same | read `#6E9BF2` | `vm.presenting = doc` (doc 33) |
| 18 | ExportPdf (`exportpdf`) | `FilePdf` | `office_export_pdf` Export as PDF | same | export | `exportOffice(doc, "pdf")` |
| 19 | SaveAs (`saveas`) | `SaveAs` | `office_save_as` Save as | same | export | open the Save as sheet |
| 20 | Print (`print`) | `Printer` | `sheet_print` Print | same | export | `vm.print(doc)` |
String lines: `strings.xml:43-59, 171, 659, 788-805, 1008, 1069-1070`.
`subTools = true` is set on Comment, Highlight, Fill & Sign (`:79-82`) but nothing reads it (grep found no
use outside the enum).

### 2.1 Sets and order (`:101-126`)
| Set | Tools, in order | Cite |
|---|---|---|
| PDF default dock (`DEFAULT_BAR`) | Edit, Comment, Highlight, Draw, Fill & Sign | `:103` |
| Word document dock (`WORD`) | Edit, Read aloud, Export as PDF, Save as, Print | `:106` |
| Presentation dock (`SLIDES`) | Present, Read aloud, Export as PDF, Save as, Print | `:109` |
| Office-only (never on a PDF dock or in its More tools) | Present, Export as PDF, Save as | `:116` |
`barFor(doc, arranged)`: slides → SLIDES; any other office document → WORD; PDF → the user's arranged bar
(`:119-123`). An office document asked to run a tool not on its bar gets the toast `msg_word_reading_only`
"Word documents and presentations open for reading for now. Editing them is coming." (`:164-167`).

### 2.2 How many fit (`dockSlots`, `ui/viewer/ViewerBars.kt:348-353`)
| Screen width | Slots |
|---|---|
| < 460 dp | 5 |
| ≥ 460 dp | 6 |
| ≥ 768 dp | 8 |
Tools past the slot count are not shown on the dock; they move into the overflow menu (`:369-372`).

### 2.3 Running a tool
`enterTool` (`ui/AppViewModel.kt:471-503`):
- tapping the active tool again leaves it;
- Reading Mode refuses with the Reading Mode dialog (doc 33);
- blocked by document permissions → toast with `readOnlyReason` or `msg_tool_blocked_security` (Comment,
  Markup, Draw, Text need annotation rights; Fill & Sign needs form filling or annotation; Edit needs no
  read-only reason and, when encrypted, assembly rights);
- leaves any other tool, clears the selection, `switchTool` (bars shown, pickers and sheets closed,
  `ui/viewer/ViewerController.kt:108-115`);
- Draw with Snap to shape on: toast `msg_snap_to_shape_on` "Snap to shape on" the first 3 times
  (`ui/viewer/ToolPrefs.kt:94-99`);
- first comment-type tool with no author name: the author dialog once (`ui/AppViewModel.kt:498-502`,
  `ui/ClearApp.kt:492-503`).

---

## 3. Layout of the dock (`QuickToolbar`, `ui/viewer/ViewerBars.kt:355-437`)

Row: full width, height 76 dp (`BottomBarHeight`), padding 12 dp horizontal and 8 dp vertical, items centred
vertically, 10 dp apart (`:384-388`). It sits above the navigation bar spacer (`ui/viewer/ViewerScreen.kt:488`).

| Part | Spec | Cite |
|---|---|---|
| Capsule | weight 1, full height (60 dp), `glassBar()` (bar glass over the pages, `ChromeCapsule`, blur 2 dp, adaptive ink from what is behind), inner horizontal padding 6 dp; tools `SpaceEvenly` | `:390-394`, `ui/glass/Buttons.kt:193-224` |
| Tool (`DockItem`) | 54 dp wide, full height; press scale 0.86 (`pressable`); a 42 dp circle behind the glyph, transparent normally, `Candy.Sky` `#0A84FF` while "lit"; glyph 23 dp in the bar ink, white while lit; colour changes animate with `GlassMotion.settle()` (spring damping 1, stiffness Medium); accessibility = the tool's label | `:424-437` |
| Lit | the tool just tapped stays lit for 420 ms | `:376-383, 396-399` |
| More tools circle | `GlassCircle` 48 dp, candy tint `Candy.Sky` (white ink), glyph `Wrench` 22 dp, label `common_tool_more_tools` "More tools"; the wrench turns 45° while its menu is open on `GlassMotion.morph()` (spring `damping(0.58)`, `stiffness(420)`) | `:404-412, 375` |
The circle shows when there is overflow or customizing is possible (always for a PDF; for an office
document only if its bar overflows, since `moreTools` and `onCustomize` are empty / null there)
(`:404`, `ui/viewer/ViewerScreen.kt:474-480`).

Light and dark: the capsule and ink adapt to the page under them (`rememberGlassInk(clear.ink)`); the lit
disc and the wrench circle are Sky in both themes.

### 3.1 The overflow menu (wrench tap) (`:414-419`)
`GlassMenu(anchor = the wrench's window bounds)`:
- Items: every tool past the slots, then every tool in the saved More tools order (`grid`), without
  duplicates (`:372`), each as a row "title + icon"; then "Customize toolbar" (`toolbar_customize`, icon
  `SlidersHorizontal`) for PDFs (`:415-418`).
- Because the anchor is a square 24-72 dp button, the menu grows out of the circle itself
  (`MorphButtonSurface`, the drip morph) (`ui/glass/Overlays.kt:358-363`, `ui/glass/MorphButton.kt:162-166`).
- Each row: padding 16 × 11 dp, label `ClearType.BodyStrong` in glass ink (1 line, ellipsis), icon 19 dp at
  65 % on the right; tapping dismisses the menu and runs the action 220 ms later (`MenuGoneMillis`)
  (`ui/glass/Overlays.kt:323, 364-383`).
- "Customize toolbar" sets `sheet = MoreTools` with the same anchor (`ui/viewer/ViewerScreen.kt:477-480`).

---

## 4. More tools card (`MoreToolsSheet`, `ui/viewer/ViewerSheets.kt:531-586`)

`GlassMenuLayout` anchored on the wrench (frosted menu glass), width `screenWidth − 24 dp` clamped to
236..480 dp, max height `screenHeight − 112 dp` (at least 400 dp) (`:536-547`). A tap outside closes it (or,
while customizing, returns to the grid) (`:544`).

Contents:
1. 6 dp; header row (padding start 18, end 14, bottom 8 dp): "More tools" (`ClearType.Title` at 18 sp, menu
   ink, weight 1) and a 36 dp glass circle with `X` 18 dp, label `ui_close_sheet` "Close sheet" (`:551-557`).
2. Tile grid (padding 10 dp horizontal, 2 dp vertical): 4 per row, 5 if the card is ≥ 400 dp wide, 6 if
   ≥ 560 dp; each cell `width / perRow`; rows 10 dp apart (`:559-574`). Tools: the bar's tools past the slot
   count, then `grid` (`:541`). Office documents: none.
3. `ToolTile` (`:484-507`): press scale 0.92; a 54 dp square with 16 dp continuous corners filled with a
   vertical gradient from the hue lightened 18 % toward white (top) to the hue (bottom); white glyph 27 dp;
   8 dp; the title in `ClearType.Caption` at 11 sp / 13 sp, menu ink, centred, up to 2 lines, 2 dp side
   padding; 6 dp vertical padding around the tile. Tap: close the card, run the tool.
4. "Customize toolbar" pill: `GlassPill` height 48 dp, full width minus 16 dp each side, `SlidersHorizontal`
   18 dp + `sheet_customize_toolbar` "Customize toolbar" in `ClearType.BodyStrong`, menu ink (`:576-582`).
5. 12 dp.

---

## 5. Customize toolbar (`CustomizeToolbar`, `ui/viewer/QuickTools.kt:196-357`)

Shown inside the same More tools card (`ui/viewer/ViewerSheets.kt:548-549`).

### 5.1 Layout (top to bottom, `:274-340`)
| Part | Spec |
|---|---|
| Header | 6 dp; row padding start 18 / end 14 dp: `toolbar_customize` "Customize toolbar" (`ClearType.Title` 18 sp, menu ink, weight 1); 36 dp glass circle `X` 18 dp, label `common_cancel` "Cancel" (leaves unchanged); 8 dp; 36 dp candy `Candy.Sky` circle `Check` 18 dp, label `toolbar_save` "Save toolbar" (saves, then closes) (`:278-291`) |
| Hint | `toolbar_customize_hint` "Drag tools between the toolbar and More tools. The toolbar holds %1$d." (slots), `ClearType.Label`, ink 62 %, padding 18 dp sides, 6 dp top (`:292-296`, `strings.xml:811-814`) |
| Eyebrow | "TOOLBAR" (`toolbar_section_toolbar` uppercased), `ClearType.Eyebrow` (11.5 sp SemiBold, 1.4 sp tracking), ink 55 %, padding start 20, top 18, bottom 8 dp (`:297-300`) |
| Bar preview | row 60 dp tall, 12 dp side padding (`:302-305`): a capsule weight 1, 56 dp tall, fill white @ 8 % (dark) or @ 60 % (light), 1 dp border white @ 18 % (dark) / 80 % (light), 6 dp inner padding, glyphs `SpaceEvenly` (`:306-314`). Each bar tool: 44 dp box, 24 dp glyph in ink (`BarGlyph`, `:353-357`). Free slots: 44 dp boxes with an 8 dp dot at ink 18 % (`:316-317`). Then 10 dp and a 52 dp `Candy.Sky` circle with a white `Wrench` 24 dp (not interactive) (`:319-323`) |
| Eyebrow | "MORE TOOLS", same style, bottom 4 dp (`:325-328`) |
| Grid | padding 10 dp sides, min height 96 dp; 4 tiles per row (`ToolTileFace`, same as More tools tiles, no press), 6 dp between rows (`:330-338`) |
| Bottom | 14 dp |

### 5.2 Interactions
- **Jiggle**: while nothing is dragged every tile rotates −1.5°..+1.5°, infinite, tween 140 ms, reversing
  (`:241, 251`).
- **Tap** a tile: on the bar → moves to the start of More tools; in More tools → appended to the bar (`:269`).
- **Drag** a tile (`detectDragGestures`, starts after touch slop) (`:252-268`):
  - the source dims to 30 %; a floating copy (`ToolTileFace`, 72 dp wide, scale 1.08) follows the finger,
    centred 36 dp from its top-left (`:250, 341-349`);
  - drop inside the bar area → inserted before the first bar tool whose centre is right of the finger
    (`:230`); if the bar is then over the slot count its last tool is pushed to the start of More tools
    (`:215-220`);
  - drop inside the grid area → before the nearest tile, or after it when dropped on its right half
    (`:231-237`);
  - drop elsewhere → no change.
- **Save** (`QuickToolbarPrefs.save`, `:147-151`): the bar and the grid are written; the grid is completed so
  every PDF tool not on the bar appears (`complete`, `:155-158`).
- Accessibility: each tile says "%1$s, on the toolbar" (`toolbar_tool_on_bar`) or "%1$s, in More tools"
  (`toolbar_tool_in_more_tools`), role Button (`:245-246, 269-270`).
- The editor starts with `prefs.bar.take(slots)`; tools beyond the slots go to the front of the grid list
  (`:206-207`).
- No haptics in this editor.

---

## 6. State and storage

### 6.1 Dock arrangement (`QuickToolbarPrefs`, `ui/viewer/QuickTools.kt:132-160`)
SharedPreferences file `"quick_toolbar"`:
| Key | Value | Default |
|---|---|---|
| `bar` | comma-separated tool ids | `DEFAULT_BAR` |
| `grid` | comma-separated tool ids | every non-office tool not on the bar, in enum order |
Reading drops blanks, unknown ids, office-only tools and duplicates (`:144-145`). Held by
`vm.quickToolbar` (`ui/AppViewModel.kt:808`). The arranged bar is shared by every PDF.

### 6.2 Tool preferences (`ToolPrefs`, `ui/viewer/ToolPrefs.kt`)
SharedPreferences file `"tools"`, held by `vm.toolPrefs` (`ui/AppViewModel.kt:805`).

Per styled tool (`StyledTool`, `:29-37`): keys `<key>.color` (ARGB int) and `<key>.opacity` (float,
default 1.0, stored clamped to 0.25..1.0) (`:47-48, 61-74`).
| Tool | key | Default colour |
|---|---|---|
| Highlight | `highlight` | `#FFD100` |
| Underline | `underline` | `#C5FB72` |
| Strikethrough | `strikethrough` | `#E52237` |
| Ink (Draw) | `ink` | `#E52237` |
| FreeText | `freetext` | `#0000FF` |
| Note | `note` | `#FFD800` |

Other keys:
| Key | Meaning | Default | Cite |
|---|---|---|---|
| `ink.width` | Draw width, points | 1.0 | `:50-51, 101-104` |
| `freetext.size` | free text size, points | 16 | `:52-53, 106-109` |
| `fill.color` | Fill & Sign colour | `#000000` | `:56-57, 111-114` |
| `fill.size` | Fill & Sign text size, clamped 3..100 | 12 | `:58-59, 116-119` |
| `ink.snap` | Draw ▸ Snap to shape | true | `:76-83` |
| `ink.snapHints` | how many snap hints shown (max 3) | 0 | `:94-99` |
| `hint.<tool>.<markup>` | start-hint count per tool (max 4) | 0 | `:86-92` |
| `author` | name on comments | "" | `:121-124` |
| `authorAsked` | asked once | false | `:126-129` |

Choices offered by the pickers:
- Comment palette: 18 swatches in three rows of six (`:13-21`):
  | Row | Colours (hex · string id) |
  |---|---|
  | strong | `#0000FF` blue · `#6AD928` green · `#FFD100` yellow · `#FF7002` orange · `#E52237` red · `#A33086` purple |
  | light | `#38E5FF` light blue · `#C5FB72` light green · `#FCF485` light yellow · `#FFC09E` light orange · `#FF809D` pink · `#FB88FF` light purple |
  | greys | `#FFFFFF` white · `#CCCCCC` pale grey · `#AAAAAA` light grey · `#777777` medium grey · `#444444` dark grey · `#000000` black |
  Names: `prefs_color_*` (`strings.xml:858-875`).
- Ink widths: 1, 2, 3, 4, 6, 8, 10 pt (`:23-24`).
- Free text sizes: 6, 8, 10, 12, 14, 16, 18, 20, 22 pt (`:26-27`).
- Colours go to the engine as `#RRGGBB` (`Color.hex`, `:132-133`); markup engine types highlight /
  underline / strikeout (`:150-156`).

Nothing here is in saved state; all is in SharedPreferences, applied with `apply()` (async write).

---

## 7. Backend
The dock itself calls no engine function. Each tool's action is in `runQuickTool` (§2); see the tool docs.
`vm.print` (`ui/AppViewModel.kt:655-676`): refused with `msg_print_disabled` when printing is forbidden;
office documents print the PDF their engine exports; encrypted PDFs print an unlocked temporary copy;
the file is sent to the activity's print channel.

## 8. Edge cases
- Narrow phone: 5 tools; the default bar exactly fills it. More than 5 arranged on a wider screen show only
  the first 5 on a phone; the rest go to the overflow.
- Office documents: fixed bars; no customizing; More tools card empty.
- Tool blocked by permissions: toast, the dock stays.
- Large font: the dock height is fixed at 76 dp (`quickExtraPx` is never set; see doc 30 §2.3).
- RTL: the row follows layout direction (Compose `Row`); no explicit handling.

## 9. Screenshots
To be filled on the second pass.

## 10. Rust port notes
| Kotlin piece | rust-glass widget | Notes |
|---|---|---|
| Dock capsule + glyph tools | `tab_bar` or `panel` + `button` | needs the 420 ms "lit" disc and adaptive ink |
| More tools circle (rotating wrench) | `button` (candy round) | |
| Overflow menu morphing from the circle | `menu` | MISSING unless `menu` has the button-to-menu morph |
| More tools card + tile grid | `popup` / `panel` + grid of `button`s | MISSING: grid layout helper |
| Tool tile (gradient square) | custom drawing | gradient fill needed |
| Customize editor | `drag_drop` | jiggle animation, floating drag copy, drop index rules above |
| Save / Cancel circles | `button` | |
| Colour palette, width, size pickers | `color_picker`, `segmented` / `slider` | used by the tools' sub-toolbars (other docs) |
| Preferences | none (app storage) | port as a small key-value store with the keys above |
