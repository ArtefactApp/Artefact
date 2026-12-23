# 14 Tools screen

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Strings are in `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

Tools lists every tool as a pastel tile in a two-column bento of uneven heights, in the desk's style: a soft serif title, category chips, and tiles with the tool's name set big in serif, its glyph turned and cropped in the corner, and (on tall tiles) a line on what it does (`ui/desk/ToolsScreen.kt:96-100`).

Route `"Tools"` = `vm.homeTab == HomeTab.Tools` (`ui/ClearApp.kt:172`, `:207`). Wallpaper mood `AuroraMoods.Tools` (`ui/ClearApp.kt:185`, `ui/glass/Backdrops.kt:92`).

Entry points:
- Desk header menu "Tools" (`ui/home/HomeScreen.kt:421`).
- Today page menu "Tools" (closes the page first) (`ui/home/DeskPages.kt:628`).

Exits:
- Header Back button: `homeTab = Home` (`ToolsScreen.kt:109`).
- System Back: the shell sets `homeTab = Home` when no document, note, Settings or tool screen is open (`ui/ClearApp.kt:163`).
- A tile: starts its tool (section 3.3). Most first open the system file picker.

Transition: the same push as Files (depth 1): slides in from 24 % of the width with a fade, `Fluid.push()` 420 ms; Back on `Fluid.pop()` 360 ms (`ui/ClearApp.kt:331-399`).

The create dock is not shown on Tools (`ui/ClearApp.kt:174`).

## 2. Layout

One `LazyColumn`, full size, bottom content padding `DockClearance` 40 dp (`ToolsScreen.kt:105`, `ui/desk/Common.kt:166`). Top to bottom:

1. Status bar height spacer (`ToolsScreen.kt:106`).
2. `"header"`: 16 dp spacer, then `ScreenHeader(eyebrow = null, "Tools", titleStyle = ToolsTitle, onBack)` (`ToolsScreen.kt:107-110`).
3. `"chips"`: the category chips (`ToolsScreen.kt:111-115`).
4. `"bento"`: the tile grid (`ToolsScreen.kt:116-143`).
5. Navigation bar height spacer (`ToolsScreen.kt:144`).

### 2.1 Header

`ScreenHeader` (`ui/desk/Common.kt:168-194`): column with 16 dp side padding. Top row (18 dp bottom padding): `GlassBackButton` (40 dp glass circle, 16 dp arrow, label `common_back`). No trailing controls. Then, 6 dp start padding, the title `home_tab_tools` "Tools" in `ClearType.ToolsTitle`: Fraunces weight 700, SOFT 100, WONK 1, optical size 72, 44 sp / 50 sp, tracking −0.8 sp, line height trimmed both ends (`ui/theme/ClearTheme.kt:348-349`, `:213-222`), colour `c.hero` (white) with the hero glow (shadow `heroGlow` at (0, 2), blur 22; light #3A527E 22 %, dark #05061A 45 %) (`Common.kt:189`, `ui/theme/ClearTheme.kt:367`). No eyebrow.

### 2.2 Category chips

`ToolsScreen.kt:58-64`, `:111-115`.

- `LazyRow` with `chipRowFade()` (edge fade over 44 dp at each end, layer extended 14 dp above and below; see `10-home-desk.md` 2.5) (`ui/home/HomeScreen.kt:519-540`).
- Content padding 20 dp horizontal, 16 dp vertical; chips 8 dp apart.
- The row spans the full screen width (the list has no side padding).
- Each chip is the desk's `DeskChip` (glass capsule 46 dp tall, 22 dp side padding, chosen = lemon #EEF27E at 94 % with #1C2433 text, tap haptic `Feel.Tick`, no long press) (`ui/home/HomeScreen.kt:546-562`).

| Key | Label |
|---|---|
| All | `home_category_all` "All" |
| Read | `home_category_read` "Read" |
| Create | `home_category_create` "Create" |
| Edit | `home_category_edit` "Edit" |
| Convert | `home_category_convert` "Convert" |

The chosen key is `rememberSaveable`, default "All" (`ToolsScreen.kt:103`).

### 2.3 The bento

`ToolsScreen.kt:116-143`.

- Box: full width, 16 dp horizontal padding.
- Two columns, each weight 1, 12 dp apart (`TileGap`); tiles in a column 12 dp apart (`ToolsScreen.kt:69`, `:132-141`).
- Tool i of the filtered list goes to column i % 2.
- Height: `Rhythm[(i / 2 + col x 3) % 6]` with `Rhythm` = [196, 144, 168, 144, 196, 144] dp (`ToolsScreen.kt:66-67`, `:137`). Column 1 starts 3 steps later, so the two columns never line up.
- Not lazy: all tiles are composed at once inside one list item.

Name size (`ToolsScreen.kt:117-131`): one size for every tile, whatever the filter. Room = (box width − 12) / 2 − 2 x 16 dp. Start at `ToolWord` 31 sp and step down 1 sp (not below 18 sp) until every single word of every tool name in `ToolCatalog.All` fits the room on one line.

Layout for "All" on any width (derived from the rules above and `ToolCatalog.All` order, `ui/desk/Common.kt:110`):

| Row | Column 0 (height) | Column 1 (height) |
|---|---|---|
| 1 | Edit PDF (196) | Fill & Sign (144) |
| 2 | New scan (144) | Combine files (196) |
| 3 | Add comment (168) | Read aloud (144) |
| 4 | Organize pages (144) | Compress PDF (196) |
| 5 | Export PDF (196) | Crop pages (144) |
| 6 | Encryption (144) | Create PDF (168) |
| 7 | Edit photo (196) | — |

Columns are independent stacks, so rows do not align; the table only shows order and heights.

### 2.4 Phone vs tablet

No width-dependent code: always two columns; tiles widen with the screen and the name size is re-fitted (`ToolsScreen.kt:120-131`). Horizontal safe-drawing insets pad the screen (`ui/ClearApp.kt:200`).

## 3. Components

### 3.1 Tool tile (`ToolTile`)

`ui/desk/ToolsScreen.kt:148-172`.

| Part | Value |
|---|---|
| Size | full column width x the rhythm height |
| Rise-in | `riseIn(index)`: each newly composed tile waits 35 ms x min(index, 8), then rises 28 dp → 0 and fades in over `tween(520 ms, Fluid.Ease)` (`ui/home/Cards.kt:114-132`). Tiles are keyed by tool key, so a tile that stays in the same column across a filter change does not rise again |
| Accessibility | content description "<label>. <about>" (`ToolsScreen.kt:155`) |
| Press | `pressable(onClick, pressedScale 0.95)`, tap haptic `Feel.Tap` (`ui/glass/Surfaces.kt:178-199`) |
| Paint | `cardPaint(tone, glow (0.15, 1.0))`: the tone's vertical gradient, a white radial light at the bottom-left (32 %, dark 10 %), a 1 dp gradient rim, 30 dp continuous corners (`ui/home/Cards.kt:93-112`) |
| Glyph | the tool's icon, 88 dp, at top-end, offset x +16 dp and y −4 dp (so it is cropped by the card), rotated −12°, tinted `tone.accent` at 26 % (dark 34 %) |
| Text column | bottom-start, padding 16 dp horizontal, 14 dp vertical |
| Name | label in `ToolWord` (DM Serif Display, 31 sp / 33, tracking −0.6) at the fitted size, `tone.accent`, up to 2 lines |
| About | only if the tile is at least 160 dp tall (`RoomForAbout`): 4 dp gap, the "about" line in `Caption` (UI font 11.5 sp / 15), `tone.ink` at 66 %, up to 3 lines, ellipsis |

So 196 and 168 dp tiles show the about line; 144 dp tiles do not.

Tones per tool (`ToolsScreen.kt:75-94`); colour values are in `10-home-desk.md` section 3 (`ui/theme/ClearTheme.kt:90-114`).

### 3.2 Every tile

`ToolCatalog` (`ui/desk/Common.kt:86-111`). Only `ToolCatalog.All` is shown (`ToolsScreen.kt:104`).

| # | Key | Label | About | Icon (Lucide → Material) | Tone | Categories |
|---|---|---|---|---|---|---|
| 1 | edit | `common_tool_edit_pdf` "Edit PDF" | `home_about_edit` "Change the text and pictures" | `FilePenLine` → Rounded.EditNote | Blush | Edit |
| 2 | sign | `common_tool_fill_sign` "Fill & Sign" | `home_about_fill_sign` "Fill in forms and sign them" | `Signature` → Rounded.Gesture | Lavender | none (All only) |
| 3 | scan | `home_new_scan` "New scan" | `home_about_scan` "Scan paper with the camera" | `Camera` → Rounded.PhotoCamera | Peach | Create |
| 4 | combine | `common_tool_combine` "Combine files" | `home_about_combine` "Join several files into one PDF" | `Combine` → AutoMirrored.Rounded.MergeType | Sky | Create, Edit |
| 5 | comment | `home_tool_add_comment` "Add comment" | `home_about_comment` "Comment, highlight and draw" | `MessageSquareText` → AutoMirrored.Rounded.Comment | Butter | none (All only) |
| 6 | read | `common_tool_read_aloud` "Read aloud" | `home_about_read_aloud` "Listen to a PDF" | `Speech` → Rounded.RecordVoiceOver | Sage | Read |
| 7 | organize | `common_tool_organize` "Organize pages" | `home_about_organize` "Reorder, rotate, delete and insert pages" | `LayoutGrid` → Rounded.GridView | Lavender | Edit |
| 8 | compress | `common_tool_compress` "Compress PDF" | `home_about_compress` "Make a PDF smaller" | `FileArchive` → Rounded.FolderZip | Peach | Convert |
| 9 | export | `common_tool_export` "Export PDF" | `home_about_export` "Save a PDF as a document, spreadsheet, slides or images" | `FileOutput` → Rounded.FileUpload | Orchid | Convert |
| 10 | crop | `common_tool_crop` "Crop pages" | `home_about_crop` "Trim margins or change page size" | `Crop` | Sky | Edit |
| 11 | protect | `tool_encryption` "Encryption" | `home_about_encryption` "Set a PDF's password, or remove it for good" | `FileLock2` → Rounded.Lock | Sage | Edit |
| 12 | create | `common_tool_create_pdf` "Create PDF" | `home_about_create` "Turn images and text into PDFs" | `FilePlus2` → AutoMirrored.Rounded.NoteAdd | Butter | Create |
| 13 | photo | `tool_edit_photo` "Edit photo" | `home_about_edit_photo` "Crop, straighten and adjust a picture" | `Images` → Rounded.PhotoLibrary | Lavender | Edit |

Icon mapping: `ui/AppIcons.kt` (e.g. `Signature` line 145, `MessageSquareText` 115, `FilePlus2` 64).

Per category: Read = Read aloud. Create = New scan, Combine files, Create PDF. Edit = Edit PDF, Combine files, Organize pages, Crop pages, Encryption, Edit photo. Convert = Compress PDF, Export PDF. Fill & Sign and Add comment appear only under All.

Defined but not tiles (`ui/desk/Common.kt:101-109`): `Photos` ("Photos to PDF"), `TextToPdf` ("Text to PDF", → `openCreateFromText()`), `PdfToText` ("PDF to text", → `toolForFile(ToText)`), `FindFields` ("Find form fields", → `toolForFile(FindFields)`). The comment says Text to PDF is a way into Create PDF and finding fields is part of Fill & Sign. None of the four is referenced outside `Common.kt` (searched for `ToolCatalog.Photos|TextToPdf|PdfToText|FindFields`). `ToolCatalog.Scan` is also used by the dock fan (`ui/home/CreateDock.kt:395`).

The Candy accent of each `ToolDef` (`Common.kt:87-106`) is not used by the tile (the tile uses its tone); the dock fan uses Scan's accent (Tomato).

### 3.3 Where each tile leads

"Pick a file, then start" tools call `vm.toolForFile(tool)`: remember the tool, then `pickFiles(Open)`, the system document picker (`ActivityResultContracts.OpenDocument`, types `DocumentTypes.PICKABLE`) (`ui/AppViewModel.kt:3502-3509`, `MainActivity.kt:111-118`). The picked file opens in the viewer; once open, `startPendingTool` starts the tool (`ui/AppViewModel.kt:3517-3536`). Cancelling the picker does nothing (`onFilesPicked` returns on an empty list, `ui/AppViewModel.kt:2317-2318`), but the remembered tool stays set until the next document opens (no reset on cancel in `toolForFile`).

| Tile | Call | Result after the file opens |
|---|---|---|
| Edit PDF | `toolForFile(Edit)` | viewer enters the Edit tool |
| Fill & Sign | `toolForFile(FillSign)` | viewer enters Fill & Sign |
| New scan | `vm.startScan()` | Scan tool screen at once, no picker (`ui/AppViewModel.kt:1268`) |
| Combine files | `vm.pickFiles(Combine)` | multi-document picker (PDF, images, text, Office); picked files are added and the Combine tool screen opens (`ui/AppViewModel.kt:2320-2324`, `MainActivity.kt:115`) |
| Add comment | `toolForFile(Comment)` | viewer enters Comment |
| Read aloud | `toolForFile(ReadAloud)` | read aloud starts |
| Organize pages | `toolForFile(Organize)` | `organizing = true`, the pages panel opens |
| Compress PDF | `toolForFile(Compress)` | Compress tool |
| Export PDF | `toolForFile(Export)` | Export tool |
| Crop pages | `toolForFile(Crop)` | Crop tool |
| Encryption | `toolForFile(Protect)` | Protect (set or remove password) tool |
| Create PDF | `vm.openCreate()` | Create PDF tool screen on its sources page, no picker (`ui/AppViewModel.kt:1257-1258`) |
| Edit photo | `vm.pickPhotoToEdit()` | system photo picker (images only); the picture is imported as a new Text note with that picture, then the photo editor opens on it; after editing a copy is saved to Downloads as "Artefact photo yyyy-MM-dd HH-mm-ss.jpg" with toast "Saved as %1$s in Downloads" (`ui/AppViewModel.kt:3131-3176`, `MainActivity.kt:75`, `:133`) |

The tool screens and viewer tools are documented in their own screen docs.

## 4. Interactions and motion

- Push in / pop out as in section 1.
- Chip tap: filter changes at once (no animation of the bento besides newly composed tiles rising in).
- Tile press: jelly press to 0.95 with `Feel.Tap`.
- No long press, drag or swipe on tiles.
- The list scrolls normally; chips scroll sideways with the edge fade.

## 5. State

| What | Where | Persisted |
|---|---|---|
| Category | `rememberSaveable` "All" | saved state (`ToolsScreen.kt:103`) |
| Pending tool | `vm.pendingTool` (private) | no (`ui/AppViewModel.kt:3503`) |
| Photo tool flags | `photoToolPending`, `photoSaveCopy` | no |
| `homeTab` | `vm.homeTab` | no |

## 6. Backend

- File picking: Android SAF via the activity (`MainActivity.kt:110-124`); failures to launch show `main_error_no_app` "No app on this phone can do that." or `main_error_not_allowed` "Android didn't allow that." (`MainActivity.kt:172-180`).
- Photo picking: `PickVisualMedia(ImageOnly)` (`MainActivity.kt:75`, `:133`).
- Opening a document: `vm.open(uri)` → Rust engine `open(path, password)` (`ui/AppViewModel.kt:250`); a password-protected PDF asks for the password before the tool starts (`ui/AppViewModel.kt:276-279`).
- The tools themselves call the engine; see their docs.

## 7. Edge cases

- Picker cancelled: nothing happens (the pending tool lingers until another document opens; see 3.3).
- Picked file is not a PDF (an image or mind map): it opens in the photo editor or map preview, and the pending tool is not started (`ui/AppViewModel.kt:226-247` returns before `startPendingTool`).
- Large font: tool names shrink together down to 18 sp; about lines ellipsise at 3 lines.
- Narrow screen: same rule; long words like "Encryption" decide the size for all tiles.
- Dark mode: dark tones; glyph tint 34 % instead of 26 %.
- Process death: category survives; a pending tool does not.

## 8. Screenshots

To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| `LazyColumn` page | `scroll` | |
| `ScreenHeader` + `GlassBackButton` | `button` (round glass) + text | Fraunces with SOFT/WONK axes (variable font support needed) |
| Category chips (`DeskChip` in a fading row) | `button` capsules in a horizontal `scroll` | edge-fade mask MISSING |
| Bento of two independent columns | custom layout | simple: two stacked columns with fixed rhythm heights |
| `ToolTile` | `press` + custom paint | gradient card, rotated cropped glyph, serif word |
| Rise-in | MISSING | staggered translate + fade on first show |
| Name fitting | text measuring | measure every word of every name; shared size |
| Pickers and tool launch | MISSING (platform) | SAF / photo picker bridges |
