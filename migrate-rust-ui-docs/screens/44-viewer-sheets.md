# 44 Viewer sheets (ViewerSheets.kt and Tools.kt)

All paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\` unless they start with `engine\`.
String ids are given with their English text from `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

Every sheet, menu and picker the viewer opens from `ui/viewer/ViewerSheets.kt` and `ui/viewer/Tools.kt`:

| Sheet | Function | Opened by |
|---|---|---|
| More | `MoreSheet` (`ui/viewer/ViewerSheets.kt:83-140`) | top bar ⋯ (`ui/viewer/ViewerScreen.kt:419-428`) |
| View settings | `ViewSettingsSheet` (`:188-233`) | More ▸ View settings |
| Bookmarks & Table of Contents | `BookmarksSheet` (`:256-373`) | More ▸ Bookmarks & Table of Contents |
| Attachments | `AttachmentsSheet` (`:428-445`) | More ▸ Attachments (only when the PDF has some) |
| More tools | `MoreToolsSheet` (`:531-586`) | the quick toolbar's More tools button (`ui/viewer/ViewerScreen.kt:477-480`) |
| Document info | `DocumentInfoSheet` (`:589-684`) | a tap on the title pill (`ui/viewer/ViewerScreen.kt:412`) |
| Speaker notes | `SlideNotesSheet` (`:748-765`) | More ▸ Speaker notes (slides) |
| Save as | `SaveAsSheet` (`:767-782`) | quick toolbar Save as (office) (`ui/viewer/QuickTools.kt:191`) |
| Colour / Line thickness / Text size pickers | `ToolSheets` + `PropertyPicker` (`ui/viewer/Tools.kt:408-473`) | sub-toolbar colour dot or property button |
| Sign panel | `SignPanel` (`ui/viewer/FillSign.kt:158-207`), hosted by `ToolSheets` (`ui/viewer/Tools.kt:424`) | Fill & Sign ▸ Sign; described in `43-forms-fill-and-sign.md` §2.5 |
| Signatures | `SignaturesSheet` (`ui/viewer/DigitalSign.kt:516`) | described in `43-forms-fill-and-sign.md` §2.13 |
| Comment List | full screen, `42-comments.md` | More ▸ Comment List |

The viewer sheets share one slot: `ctl.sheet` (`ViewerSheet` enum, `ui/viewer/ViewerController.kt:39`), shown through `SheetHost`, which keeps the last sheet composed while it animates out (`ui/viewer/ViewerScreen.kt:506-520`; `ui/Components.kt:159-173`). Opening a tool closes any sheet (`ui/viewer/ViewerController.kt:114`). While a sheet is open the bars stay shown (`barsLocked`, `ui/viewer/ViewerController.kt:81`).

### Shared sheet frame (`PdfSheet`, `ui/Components.kt:178-287`)
| Property | Value |
|---|---|
| Host | the app's glass overlay portal, so it refracts what is behind (`:206`) |
| Card | bottom, 8 dp from the sides and bottom, at most 620 dp wide, full width below that, height up to `maxHeightFraction` (default 0.9) of the screen (`:234-249`) |
| Shape / glass | continuous rounded rectangle 34 dp, blur 18 dp, wash dark #0D0D10 at 64 % / light white at 76 %, or a given `background` at 90 % (`:210`, `:252-254`) |
| Bottom | above the navigation bar unless `bottomBand = false` (`:244`) |
| Grabber | a 22 dp tall strip (or `handleHeight`) with a 36 × 5 dp capsule, ink at 18 % (light) / 28 % (dark) (`:257-277`) |
| Content | a Column, `weight(1, fill = fill)`, then 10 dp (`:279-281`) |
| Scrim | with `dim`: black at 20 % (light) / 42 % (dark), else transparent; either way a tap outside closes it; accessibility label `ui_close_sheet` "Close sheet" (`:226-233`) |
| Enter / exit | slides up from below its height + 40 px on `Fluid.rise()` (400 ms, the user's curve); slides down on `Fluid.dismiss()` (260 ms); scrim fades on `Fluid.quick()` / `Fluid.dismiss()` (`:226`, `:236-241`; `ui/glass/Motion.kt:157-168`) |
| Pull to close | drag the grabber; past a quarter of the card height a `Feel.Tick` plays; release past it closes, else it springs back on `Fluid.follow()` (damping 1, stiffness 520) (`:258-273`) |
| Back | closes it (`:220`) |
| Taps inside | swallowed (`:251`) |

`SheetHeader` (`ui/Components.kt:405-426`): Row padding 14 dp sides, 10 dp bottom, at least 40 dp tall. Left: a 36 dp `SheetCircleButton` `ChevronLeft` (`common_back` "Back") when there is a back action. Middle: title `ClearType.Title` 17 sp `ink`, one line, centred; optional subtitle `ClearType.Caption` `inkSoft`. Right: trailing content, else a 36 dp round × (`ui_close_sheet`). `SheetCircleButton` (`:391-403`): a soft disc (white 10 % dark / ink 6 % light), glyph half its size in `inkSoft`, jelly scale 0.88. `SheetBackHeader` = header with back (`:428-430`); `SheetTitle` = header without back (`:432-434`).

`SheetSection` (`:293-332`): one rounded 22 dp cell, 12 dp side / 5 dp vertical margin, fill white at 66 % (light) / 7.5 % (dark), 0.7 dp hairlines between rows starting at `inset` (default 58 dp), ink at 9 % / 14 %.

`SheetRow` (`:334-389`): at least 50 dp, padding 14 dp sides, 6 dp top/bottom; a 30 dp rounded (9 dp) square with a vertical gradient of the accent (86 % → 100 %) and a white 17 dp glyph; 14 dp; label `ClearType.Body` 16 sp, 2 lines, ink (Tomato when the tint is red); trailing content; a Sky tick 21 dp when checked; a 19 dp `inkFaint` chevron for drill-ins; jelly press 0.985 with `Feel.Tap`. The accent is the given tint, else per icon (`iconAccent`).

## 2. Layout of each sheet

### 2.1 More (`MoreSheet`, `ui/viewer/ViewerSheets.kt:83-140`)
Not a `PdfSheet`: a glass menu. From the ⋯ circle it is a `MorphButtonSurface`, the button's glass growing into the menu (the "drip" morph) with the ⋯ glyph 21 dp (`:133-136`); otherwise a `GlassMenu` anchored to the rectangle (`:137-139`). The ⋯ circle hides while the morph is up (`moreHidden`, `ui/viewer/ViewerScreen.kt:429`). Menu rows (`GlassMenu`, `ui/glass/Overlays.kt:357-384`): 236 dp wide frosted `MenuCard` (24 dp corners, blur 16 dp, wash white 50 % light / #101014 at 54 % dark), 6 dp top/bottom; each row padding 16 × 11 dp, label `ClearType.BodyStrong` one line, glyph 19 dp at the end at 65 % ink; destructive rows Tomato. A tap closes the menu and runs the action 220 ms later (`MenuGoneMillis`, `ui/glass/Overlays.kt:323`, `:369-374`).

Items in order (`ui/viewer/ViewerSheets.kt:100-132`):

| # | Label | Icon | Shown | Action |
|---|---|---|---|---|
| 1 | `sheet_add_star` "Add a star" / `sheet_remove_star` "Remove the star" | `Star` | always | `toggleStar` |
| 2 | `sheet_add_bookmark` "Add bookmark" / `sheet_remove_bookmark` "Remove bookmark" (for the current page) | `BookmarkPlus` / `BookmarkMinus` | always | `toggleBookmark` |
| 3 | `common_tool_read_aloud` "Read aloud" | `Speech` | always | `startReadAloud` |
| 4 | `office_present` "Present" | `Presentation` | slides | presenting |
| 5 | `office_slide_notes` "Speaker notes" | `FileText` | slides | Speaker notes sheet |
| 5′ | `common_tool_edit_pdf` "Edit PDF" | `FilePenLine` | not office | Edit tool |
| 6 | `sheet_print` "Print" | `Printer` | always | print |
| 7 | `sheet_view_settings` "View settings" | `Settings` | always | View settings sheet |
| 8 | `viewer_night_mode_on` "Night mode on" / `viewer_night_mode_off` "Night mode off" | `Check` (on) / `Moon` (off) | always | toggles Night Mode |
| 9 | `sheet_pages` "Pages" | `BookOpen` | always | Pages screen |
| 10 | `sheet_bookmarks_contents` "Bookmarks & Table of Contents" | `Bookmark` | always | Bookmarks sheet |
| 11 | `sheet_attachments` "Attachments" | `Paperclip` | PDF has attachments | Attachments sheet |
| 12 | `sheet_comment_list` "Comment List" | `MessagesSquare` | not office | Comment List |
| 13 | `sign_signatures` "Signatures" | `ShieldCheck` | not office | Signatures sheet |
| 14 | `sheet_export_as` "Export as..." | `FileOutput` | not office | export |
| 15 | `common_tool_compress` "Compress PDF" | `FileArchive` | not office | Compress |
| 16 | `common_tool_combine` "Combine files" | `Combine` | not office | Combine |
| 17 | `common_tool_set_password` "Set password" | `FileLock2` | not office | Protect |
| 18 | `common_save_copy` "Save a copy" | `Copy` | not office | save a copy |
| 19 | `sheet_undo_action` "Undo %1$s" | `Undo2` | document can undo | `undo` |
| 20 | `sheet_redo_action` "Redo %1$s" | `Redo2` | document can redo | `redo` |

(Office documents get Export as PDF and Save as on their bottom bar instead, GitHub issue 134, `:120-122`.)

Unused in this file: `DocGlyph` (`:142-156`), `ActionTile` (`:158-173`) and `modifiedLabel` (`:175-186`) are defined but `MoreSheet` does not call them.

### 2.2 View settings (`ViewSettingsSheet`, `ui/viewer/ViewerSheets.kt:188-233`)
`PdfSheet` (defaults). `SheetBackHeader` `sheet_view_settings` "View settings", back → More.
- A row of four layout cards, padding 12 dp × 4 dp, 8 dp apart (`:195-216`). `LayoutChoice` (`:235-254`): weight 1, 96 dp tall, 22 dp corners; fill Sky at 16 % (light) / 30 % (dark) when chosen, else white 66 % / 7.5 %; animated with `Fluid.quick()`; 1.5 dp Sky border when chosen; jelly 0.95; padding 8 dp; glyph 26 dp (Sky chosen, `inkSoft` else); 8 dp; label `ClearType.Label` 12.5 sp, 2 lines, centred, Sky or `ink`.

| Card | Icon | Chosen when | Tap |
|---|---|---|---|
| `sheet_continuous` "Continuous" | `GalleryVerticalEnd` | continuous, not two pages, not Reading Mode | continuous, one column, close |
| `sheet_single_page` "Single page" | `File` | single page, not Reading Mode | single page, close |
| `sheet_two_pages` "Two pages" | `Columns2` | continuous with two pages | toggles two pages (on unless already), close |
| `sheet_reading_mode` "Reading Mode" | `BookOpenText` | Reading Mode | close, open Reading Mode |

- 6 dp; a `SheetSection` with one `SheetRow` `Moon` `sheet_night_mode` "Night Mode", tint `Candy.Grape` #5E5CE6, trailing `PdfSwitch` (glass toggle, Sky accent); the row stays mounted while the pages invert (`:217-230`; `ui/Components.kt:466-470`). 14 dp.

### 2.3 Bookmarks & Table of Contents (`BookmarksSheet`, `ui/viewer/ViewerSheets.kt:256-373`)
`PdfSheet` up to 69 % tall, always full height. `SheetBackHeader` `sheet_bookmarks_contents`, back → More.
- `GlassTabs` segmented control, full width with 14 dp sides, 46 dp tall: `sheet_tab_contents` "Contents" (accent Sky), `sheet_tab_bookmarks` "Bookmarks" (accent Tangerine #FF9F0A). Starts on Contents when the PDF has an outline, else Bookmarks (`:264`, `:270-279`). 8 dp.
- **Contents** (`:281-331`): loading "…"; empty `sheet_no_contents` "This document has no table of contents." 15 sp; else a `LazyColumn` in a 22 dp rounded white cell (12 dp sides) showing one level at a time:
  - Inside a level: a first row (padding 12 dp) with a 32 dp `ChevronLeft` circle `sheet_up_level` "Up a level", 12 dp, the parent title `BodyStrong` 16 sp, 2 lines; tap goes up.
  - Entry rows: padding start 18 dp, end 10 dp, at least 50 dp; title `Body` 16 sp, 3 lines (10 dp vertical padding); page number `Label` `inkFaint` (6 dp padding); for entries with children a 32 dp `ChevronRight` circle `sheet_expand_entry` "Expand %1$s" that opens that level. Tap: remembers the page for "back to page N", goes to the entry's page, closes.
- **Bookmarks** (`:332-370`):
  - Empty: centred column (32 dp padding): 56 dp Tangerine rounded (18 dp) square with a white `Bookmark` 26 dp; 14 dp; `sheet_bookmarks_empty` "Your bookmarks show up here." `Body` `inkSoft`; 16 dp; `GlassPill` tinted Tangerine, 44 dp, `sheet_add_a_bookmark` "Add a bookmark" in white `BodyStrong` → bookmarks the current page.
  - List: same white cell; `UserBookmarkRow` (`:387-426`): padding 14 dp sides, at least 54 dp; a 30 dp Tangerine square (9 dp corners) with a white 16 dp bookmark; 14 dp; name `Body` 16 sp one line and `sheet_page` "Page %1$d" `Caption` 12 sp `inkSoft`. Tap opens the page and closes. Long press (`Feel.Bloom`) opens a `GlassMenu`: `common_rename` "Rename" (`PenLine`), `common_delete` "Delete" (`Trash2`, destructive), `sheet_delete_all` "Delete all" (`BookmarkMinus`, destructive). Rename turns the row into a `PdfField` (IME Done); a blank name toasts `sheet_bookmark_name_invalid` "That name can't be used." Delete toasts `sheet_bookmark_removed` "%1$s bookmark removed". Delete all asks first (`root_delete_bookmarks_title`, `ui/ClearApp.kt:523-528`).
- 8 dp.

### 2.4 Attachments (`AttachmentsSheet`, `ui/viewer/ViewerSheets.kt:428-445`)
`PdfSheet` up to 70 %. `SheetBackHeader` `sheet_attachments` "Attachments", back → More. A `LazyColumn` in a 22 dp white cell: one `SheetRow` per file attached to the document (not those attached to comments): `FileText`, tint Grape, chevron; tap closes and opens it (a PDF in the viewer, else another app through a chooser, `ui/AppViewModel.kt:1017-1038`). 8 dp.

### 2.5 More tools (`MoreToolsSheet`, `ui/viewer/ViewerSheets.kt:531-586`)
A `GlassMenuLayout` anchored to the button, width = screen − 24 dp clamped 236–480 dp, max height = screen − 112 dp (at least 400 dp) (`:536-547`). It unfolds width-first on `GlassMotion.unfold()` and height on `unfoldLag()` (damping 0.6, stiffness 340), scale 0.5→1 × 0.35→1, folding back on `GlassMotion.fold()` (`ui/glass/Overlays.kt:413-439`; `ui/glass/Motion.kt:203-216`). Back/outside closes the customiser first, then the menu (`:544`).
- 6 dp; header Row (start 18 dp, end 14 dp, bottom 8 dp): `common_tool_more_tools` "More tools" `ClearType.Title` 18 sp; a 36 dp `GlassCircle` × 18 dp, `ui_close_sheet`.
- Grid (10 dp sides, 2 dp vertical): 6 per row at ≥ 560 dp, 5 at ≥ 400 dp, else 4; each cell maxWidth / perRow; 10 dp between rows. Tools = the bar's tools that did not fit (`toolbarSlots`) then the grid order; none for office documents (`:539-541`, `:559-575`).
- `ToolTile` / `ToolTileFace` (`:481-507`): jelly 0.92; 6 dp vertical padding; a 54 dp square, 16 dp corners, vertical gradient from the hue mixed 18 % with white to the hue; white 27 dp glyph; 8 dp; name `Caption` 11 sp / 13 sp line, 2 lines, centred, in the menu's ink. Tap closes and runs the tool. Hues (`ToolHues`, `:512-529`): combine #8F8CF5, compress #3CC8C2, protect #8F8CF5, organize #9FD848, crop #6E9BF2, ocr #5BCB6B, create #F2615C, text #F2A93B, scan #3CC8C2, read #6E9BF2, edit #EC5BA6, export #F2615C, sign #9B7CF2, comment #F2A93B, redact #F2615C.
- `GlassPill` 48 dp full width (16 dp sides): `SlidersHorizontal` 18 dp and `sheet_customize_toolbar` "Customize toolbar" `BodyStrong` → the customiser (`CustomizeToolbar`, `ui/viewer/QuickTools.kt:196`, documented with the quick toolbar). 12 dp.

### 2.6 Document info (`DocumentInfoSheet`, `ui/viewer/ViewerSheets.kt:589-684`)
`PdfSheet` up to 86 %, content scrolls.
- Header Row (start 20 dp, end 12 dp, top 6 dp, bottom 16 dp): `PaperThumb` 66 × 86 dp turned −3°, 8 dp corners; 16 dp; title `ClearType.Title` 19 sp / 24 sp, 3 lines; 8 dp; chips 6 dp apart: the kind ("PDF 1.7", "DOCX", …, from `kindBadge`) and, when encrypted, `info_protected` "Password" in Grape; then a 38 dp glass × (`:612-626`). `InfoChip` (`:705-711`): capsule, colour at 16 %, padding 10 × 4 dp, `Label` SemiBold in the colour.
- Tiles, two per row, 8 dp apart, 14 dp sides (`:628-641`): `FileText` `info_pages` "Pages" / `info_slides` "Slides" (count); `FileArchive` `info_size` "Size" (Android short file size); `Crop` `info_page_size` "Page size" (not sheets; paper name A4/A5/A3/Letter/Legal within 3 pt plus "W × H mm", `:689-703`); `FolderOpen` `info_where` "Where" (when known). `InfoTile` (`:713-726`): 20 dp corners, text colour at 5 %, padding 14 dp; 15 dp glyph and `Caption` label in `textSecondary`; 6 dp; value `BodyStrong` 17 sp, 2 lines.
- About (only filled values) (`:642-664`): 18 dp; `info_about` "About" uppercased `ClearType.Eyebrow` `textSecondary` (22 dp sides); 6 dp; a 20 dp rounded cell (text at 5 %), rows padding 16 × 12 dp: label `Label` `textSecondary` (38 %), value `Body` right-aligned (62 %); 1 dp hairlines (text at 7 %) from 16 dp. Rows: `info_title` "Title", `info_author` "Author", `info_subject` "Subject", `info_keywords` "Keywords", `info_creator` "Made with", `info_producer` "Saved by" (a producer of "PdfCraft" reads "Artefact", `:686-687`).
- Badges (16 dp above, 8 dp apart) (`:665-673`): `FileLock2` "Password" (encrypted), and for PDFs `Signature` `info_signed` "Signed", `Accessibility` `info_tagged_short` "Accessible". `FactBadge` (`:728-746`): 18 dp corners; on: Mint #00BFB3 at 14 % fill, Mint glyph, a 14 dp Mint dot with a white 10 dp `Check` offset (6, 4) dp; off: text at 4 %, `textSecondary` glyph, dot at 50 % with `Minus`; label `Caption`.
- PDFs with fields or attachments: a further tile row `FilePenLine` `info_fields` "Form fields" and `Paperclip` `info_attachments` "Attachments" (`:674-680`). 18 dp.

### 2.7 Speaker notes (`SlideNotesSheet`, `ui/viewer/ViewerSheets.kt:748-765`)
`PdfSheet` up to 60 %. `SheetHeader` `office_slide_notes` "Speaker notes", subtitle `office_slide_n` "Slide %1$d", back → More. Scrolling text (22 dp × 8 dp padding): the notes 16 sp `text`, or `office_slide_notes_none` "This slide has no speaker notes." 15 sp `textSecondary`. 10 dp. Notes come from `slideNotes(doc, page)` for the page in view.

### 2.8 Save as (`SaveAsSheet`, `ui/viewer/ViewerSheets.kt:767-782`)
`PdfSheet`. `SheetTitle` `office_save_as` "Save as". A `SheetSection` with one `SheetRow` per format the office engine writes (`exportFormats(doc)`): icon `FilePdf` for pdf else `FileText`, tint Sky, label `office_format` "%1$s (.%2$s)" with the format name (`format_pdf` "PDF", `format_docx` "Word document", `format_odt` "OpenDocument text", `format_rtf` "Rich text", `format_html` "Web page", `format_md` "Markdown", `format_txt` "Plain text", `format_pptx` "PowerPoint presentation", `format_xlsx` "Excel workbook", `format_csv` "Comma-separated values", else `format_other` "Other") and the upper-case extension. Tap closes and exports to Downloads (`exportOffice`, `ui/AppViewModel.kt:2857-2867`). 10 dp.

### 2.9 Tool pickers (`ToolSheets` / `PropertyPicker`, `ui/viewer/Tools.kt:408-473`)
Hosted by `SheetHost(ctl.picker)` so only one shows and it slides out cleanly (`:421-423`). A `PdfSheet` with bottom padding 76 dp + 1 dp + the navigation bar and `bottomBand = false`, so it floats just above the tool's bar, which stays visible with the button shaded (`:432-433`). No header and no ×; close by tapping outside, Back, pulling down, or the button again.

**Colour** (`:435-453`):
- Title (start 20 dp, top 3 dp, bottom 18 dp), 17 sp SemiBold `text`: `toolbar_color_highlight` "Highlight color", `toolbar_color_underline` "Underline color", `toolbar_color_strikethrough` "Strikethrough color", `toolbar_color_drawing` "Drawing color", `toolbar_color_text` "Text color", `toolbar_color_comment` "Comment color".
- `ColorGrid` (`:495-533`): side padding 51 dp; 3 rows of 6 spread edge to edge (`SpaceBetween`), rows 18 dp apart; swatch 32 dp with 3 dp corners. Selected: a ring in `toolAccent` (Sky #0A84FF), 2 dp, 4 dp outside the swatch, 6 dp corners, and a 20 dp `Check` (black on light swatches, luminance > 0.5, else white). A swatch whose luminance is within 0.08 of the sheet surface gets a 1 dp `divider` outline. `Role.RadioButton`, label = colour name. Colours in `40-annotations.md` §3.2.
- Not for Text: `toolbar_opacity` "Opacity" 15 sp SemiBold (start 78 dp, top 20 dp, bottom 8 dp) and the `OpacitySlider` (`:535-583`): 78 dp sides, 35 dp tall; track clipped to 4 dp corners, a checkerboard of 12 dp squares #8A8A8A / #E6E6E6, washed with a horizontal gradient from the colour at 25 % to the colour; thumb at (value − 0.25) / 0.75 of the width: white disc radius 10.5 dp, the sheet surface colour at 9.5 dp, the colour (opaque) at 7.5 dp. Tap or horizontal drag sets 0.25–1. Label `toolbar_opacity_percent` "Opacity %1$d%%".
- 30 dp.

**Line thickness** (`:454-457`): title `toolbar_line_thickness` "Line thickness" 17 sp SemiBold (start 20 dp, bottom 12 dp); `InkWidthRow` (`:475-493`): centred row, 16 dp bottom padding, seven 48 dp cells for 1, 2, 3, 4, 6, 8, 10 pt; each a 28 dp wide bar (1 + i × 1.2) dp tall in the ink colour; the chosen one framed 1.5 dp `accent` with 4 dp corners; `Role.RadioButton`, label `toolbar_stroke_width` "Stroke width %1$d".

**Text size** (`:458-469`): title `toolbar_text_size` "Text size" (start 20 dp, bottom 4 dp); Row (20 dp × 8 dp): `toolbar_text_size_pt` "%1$d pt" 15 sp in a 56 dp column, then a `GlassSlider` (weight 1, range 6–22, rounded to steps of 2); 8 dp.

Each change is saved at once to the `tools` preferences (`ui/viewer/ToolPrefs.kt:64-74`, `:101-109`). The same `ColorGrid`, `OpacitySlider` and `InkWidthRow` are used inside the comment panel (`ui/viewer/CommentPanel.kt:133-147`).

## 3. Components (where to find their docs)
`PdfSheet`, `SheetHost`, `SheetHeader`, `SheetSection`, `SheetRow`, `SheetCircleButton` (`ui/Components.kt`); `GlassMenu`, `GlassMenuLayout`, `MenuCard` (`ui/glass/Overlays.kt`); `MorphButtonSurface` (`ui/glass/MorphButton.kt:112-132`); `GlassTabs` (`ui/glass/Tabs.kt:84`); `GlassSlider`, `GlassToggle` (`ui/glass/Controls.kt:106`, `:172`); `GlassPill`, `GlassCircle` (`ui/glass/Buttons.kt:230`, `:351`); `pressable` (`ui/glass/Surfaces.kt:178-200`, pressed scale default 0.97, `Feel.Tap` on tap and `Feel.Bloom` on long press).

## 4. Interactions and motion
- Drill-ins from More set `ctl.sheet` to the next sheet; sub-sheets' back goes to `More` (`ui/viewer/ViewerSheets.kt:193`, `:269`, `:437`, `:757`). As `SheetHost` swaps the key, the old sheet is replaced (no cross-slide between them; unclear beyond `SheetHost`'s keep-last behaviour).
- Layout cards animate their fill with `Fluid.quick()` (260 ms) (`:239-242`).
- Tap haptics on every `pressable`; long press on a bookmark plays `Feel.Bloom`.
- Night Mode switch acts at once; the sheet stays.

## 5. State
`ctl.sheet`, `ctl.picker`, `ctl.signPanel` (`ui/viewer/ViewerController.kt:55-59`); bookmarks via `vm.bookmarks` (per document); star via `vm.isStarred`/`toggleStar`; page mode `vm.setPageMode`, `vm.setTwoPages`, Reading Mode, Night Mode; tool prefs (`tools` SharedPreferences); toolbar arrangement `vm.quickToolbar` (`ui/viewer/QuickTools.kt:140-151`). Sheet-local: Contents tab index, outline level, renaming row (`ui/viewer/ViewerSheets.kt:261-267`), More tools customising flag (`:535`).

## 6. Backend
| Sheet | Call |
|---|---|
| Bookmarks | `outline(doc.id)` on each generation (`ui/AppViewModel.kt:1011`) |
| Attachments | `attachments(doc.id)`; open: `saveAttachment` to `cache/attachments/<nanos>/name` then open or share (`ui/AppViewModel.kt:1013-1038`) |
| Speaker notes | `slideNotes(doc.id, page)` (`ui/viewer/ViewerSheets.kt:755`) |
| Save as | `exportFormats(doc.id)`; `exportOffice(doc, format, out)` then delivered to Downloads (`:771`; `ui/AppViewModel.kt:2861-2867`) |
| Document info | `doc.info` fields; location from `locationOfDocument(uri)` (`ui/viewer/ViewerSheets.kt:601`) |
| Undo / redo items | `edit_undo` / `edit_redo` (`ui/AppViewModel.kt:458-469`) |

Failures of these reads give empty lists (`runCatching … orEmpty()`), so the sheet shows its empty state.

## 7. Edge cases
- Office documents: More hides PDF-only items; More tools shows no tiles (only Customize); Document info hides signed/accessible badges and fields/attachments tiles.
- No outline: Bookmarks opens on the Bookmarks tab.
- No attachments: the More item is hidden.
- Long names: one or two lines with ellipsis everywhere.
- Tablets / landscape: sheets cap at 620 dp wide; More tools grows to 5 or 6 columns.
- Dark mode: washes and cells switch as listed; colour swatches outline only when close to the sheet colour.

## 8. Screenshots
To be filled in on the second pass.

## 9. Rust port notes
| Kotlin | rust-glass | Notes |
|---|---|---|
| `PdfSheet` | `dialog` (sheet) | Needs: max height fraction, optional dim, pull-down with tick haptic, bottom offset to sit on a bar, custom wash. |
| More menu morph | `menu` / `popup` ("grows out of the control that opened it") | The drip morph from the ⋯ circle must match the approved motion. |
| `GlassMenuLayout` (More tools) | `popup` with custom content | |
| Layout cards | `segmented` or custom `button`s | |
| Night Mode row | `list` row + `toggle` | |
| Contents/Bookmarks tabs | `segmented` | per-tab accent colours. |
| Outline levels | `list` + `button` | |
| Bookmark row long-press menu | `menu` (context) | |
| Rename in place | `text_edit` | |
| Tool tiles grid | custom grid of `button`s | gradient squares. |
| Document info tiles/badges/chips | `panel` + `image` | paper thumbnail with tilt is custom. |
| Colour grid | custom (`color_picker` not used by the app) | |
| Opacity slider | `slider` | checkerboard track and ring thumb MISSING. |
| Width row | `segmented` / `button`s | |
| Text size slider | `slider` with step | |
