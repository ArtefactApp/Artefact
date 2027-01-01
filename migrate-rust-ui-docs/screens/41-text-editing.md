# 41 Text editing (Edit PDF and Word editing)

All paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\` unless they start with `engine\`.
String ids are given with their English text from `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

Two ways to change a document's own text:

1. **Edit PDF** (`ViewerTool.Edit`, `ui/viewer/ViewerController.kt:28-29`): pick a paragraph of the page, type in it where it sits, format it (bold, italic, underline, size, font, colour, alignment, lists), move it, rewrap it, delete it; also select, move, resize, turn and delete pictures, and add new text and pictures.
2. **Word editing** (office documents, `vm.wordEditing`, `ui/AppViewModel.kt:2762-2773`): a Word paragraph opens in a box over the page, typed in place, with a formatting dock run by the WordCraft engine.

### Entry points
| Entry | Code |
|---|---|
| Quick toolbar / More tools "Edit" tile | PDF → `enterTool(Edit)`; office → `startWordEdit` (`ui/viewer/QuickTools.kt:170`) |
| More menu `common_tool_edit_pdf` "Edit PDF" (PDFs only, not slides) | `ui/viewer/ViewerSheets.kt:106` |
| Text selection menu `viewer_edit_text` "Edit text" (PDF, writable) | `ui/viewer/ViewerOverlays.kt:253-256` |
| Text selection menu Bold (`edit_bold` "Bold") on selected words: bolds only those words without entering the tool (#127) | `ui/viewer/ViewerOverlays.kt:243-245`, `ui/AppViewModel.kt:1831-1864` |
| Page menu `common_tool_edit_pdf` "Edit PDF"; `page_menu_add_image` "Add image" at the pressed point | `ui/viewer/PageMenu.kt:108-109` |
| Page menu (office, not slides or sheets) `word_edit` "Edit document" | `ui/viewer/PageMenu.kt:94` |
| Long press on a picture (no tool): enters Edit PDF with that picture selected | `ui/AppViewModel.kt:1958-1974` |

`enterTool(Edit)` is refused when the document has a read-only reason, or is encrypted without the assembly permission (`ui/AppViewModel.kt:487`); message `info.readOnlyReason` or `msg_tool_blocked_security` "This tool is not available due to the document's security settings." (`:490-493`).

### Exits
- Edit PDF: top bar Done (candy check) or Back → `leaveTool`: commits the paragraph being typed, clears selection, picture and mode (`ui/AppViewModel.kt:509-520`; `ui/viewer/ViewerScreen.kt:404-407`, `:218-224`).
- Word editing: dock Done → `stopWordEdit`: commits the open paragraph, ends editing, saves quietly (`ui/viewer/WordEdit.kt:136`; `ui/AppViewModel.kt:2786-2795`).

## 2. Layout

### 2.1 Edit PDF top bar
`ViewerTopBar` with `toolTitle = common_tool_edit_pdf` "Edit PDF" (`ui/viewer/ViewerScreen.kt:399`): candy Done circle 40 dp, a title pill with a 9 dp `Candy.Sky` (#0A84FF) dot then "Edit PDF" in `ClearType.Title` 15.5 sp, then Undo / Redo glass circles when available (`ui/viewer/ViewerBars.kt:134-167`). See `40-annotations.md` §2 for exact values.

### 2.2 Edit PDF bottom bar, nothing selected (`EditToolsBar`, `ui/viewer/Edit.kt:181-200`)
The shared `SubToolbar` capsule (76 dp slot, glass capsule, `ui/viewer/ViewerBars.kt:446-457`) with three `SubTool`s (54 dp, 42 dp Sky disc when selected):

| Icon | Label | Selected when | Tap |
|---|---|---|---|
| `LayoutGrid` | `common_tool_organize` "Organize pages" | `vm.organizing` | `organizing = true`, opens the Pages screen (`:186-189`) |
| `Type` | `edit_add_text` "Add text" | mode is AddText | toggles AddText ↔ Select; entering it toasts `edit_tap_for_text` "Tap the page where the text should go" (`:190-193`) |
| `ImagePlus` | `edit_add_image` "Add image" | mode is AddImage | toggles AddImage ↔ Select; entering it toasts `edit_tap_for_image` "Tap the page where the picture should go" (`:195-198`) |

### 2.3 Edit PDF bottom bar, paragraph selected (`EditFormatBar`, `ui/viewer/Edit.kt:222-289`)
A Column: the open formatting panel (if any) on top, then the bar.

Bar: full width, height 76 dp, padding 12 dp horizontal / 8 dp vertical, `glassBar()` capsule, inner padding 8 dp, items 8 dp apart and centred (`:244-248`). The bar does not scroll. Its eight 44 dp buttons plus gaps and padding need 448 dp; on narrower screens what happens to the overflow is unclear (no clip or scroll in `:244-287`).

| # | Button | Face | Lit (`toolAccent` Sky) when | Tap |
|---|---|---|---|---|
| 1 | Bold | serif "T", 24 sp, weight Black | the selected words are all bold, else the paragraph is bold | range selected: `styleRange` toggling bold; else `styleParagraph(bold = !bold)` (`:256-259`) |
| 2 | Italic | serif "T", 24 sp, italic, weight SemiBold | the same for italic | the same for italic (`:260-263`) |
| 3 | Underline | serif "T", 24 sp, underlined | `editUnderline[page,number]` | toggles that flag and `styleParagraph(underline)` (`:264-267`) |
| 4 | Text size | serif "tT", 19 sp | Size panel open | toggles Size panel (`:268`) |
| 5 | Font | "Ag", 20 sp serif, 44 dp box | Font panel open | toggles Font panel (`:269-273`) |
| 6 | Colour | 24 dp circle of the paragraph colour (default #000000); open: a 2 dp Sky ring 3 dp outside | Colour panel open | toggles Colour panel (`:274-283`) |
| 7 | Align | Lucide align icon of the current alignment, 26 dp | always lit (`tintSelected = … || true`) | toggles Align panel (`:284`) |
| 8 | List | `List` icon, 26 dp | always lit | toggles List panel (`:286`) |

Unlit tint: `pdfColors.icon` (= `clear.ink`: light #172033, dark #EEF1FF) (`ui/Theme.kt:104`; `ui/theme/ClearTheme.kt:87-88`). `LetterButton` (`:291-312`) and `FormatButton` (`:314-321`) use plain `clickable` with `Role.Button` (Material ripple, no jelly). Labels: `edit_bold` "Bold", `edit_italic` "Italic", `edit_underline` "Underline", `edit_text_size` "Text size", `edit_font` "Font", `edit_colour` "Colour", `edit_align_text` "Align text", `edit_list` "List".

Only one panel is open at a time; its state resets when another paragraph is selected (`remember(para.page, para.number)`, `:225-228`).

Panels have no background of their own (`barTopLine()` is a no-op, `ui/viewer/ViewerBars.kt:440`); they sit directly above the bar inside the same bottom slot.

| Panel | Layout |
|---|---|
| Size (`:323-348`) | padding top 10 dp, bottom 6 dp. Line 1: `edit_text_size_pt` "Text size: %1$d pt", 15 sp, `pdfColors.label`, centred. Line 2 (8 dp side padding): "A" 13 sp `textSecondary` with 10 dp padding, a `GlassSlider` (weight 1, range 6–66), "A" 22 sp with 10 dp padding. The slider snaps to even sizes; the value is sent 300 ms after the thumb last moved. Start value = paragraph size clamped to 6–66. |
| Font (`:350-371`) | `LazyColumn` max 240 dp tall, padding 24 dp sides, 4 dp top/bottom. Rows 42 dp: `edit_font_original` "Original font" (disabled, `textSecondary`), `edit_font_sans` "Sans serif" (helvetica), `edit_font_serif` "Serif" (times), `edit_font_mono` "Monospace" (courier). Each 17 sp in its own family (SansSerif, Serif, Monospace). A 22 dp `Check` in `textSecondary` marks the chosen one; "Original font" is ticked while no font was picked. |
| Colour (`:373-388`) | padding 12 dp all round; 9 swatches, each weight 1 × 40 dp, square, edge to edge. Order and names: #ff0000 Red, #ffff00 Yellow, #0000ff Blue, #00ff00 Light green, #9900ff Purple, #00ffff Cyan, #009900 Green, #ffffff White, #000000 Black (`:160-165`). The current one shows a 22 dp check, black on white/yellow/cyan/light green, else white. Match ignores case. |
| Align (`:405-417`) | padding 8 dp top/bottom; four 40 dp buttons 4 dp apart, centred, 24 dp icons, order left, right, center, justify; current one in `toolAccent`. Labels `edit_align_left` "Align left", `edit_align_right` "Align right", `edit_align_center` "Align center", `edit_align_justify` "Align justify". |
| List (`:390-403`) | padding 8 dp top/bottom; seven buttons, 40 dp tall, at least 40 dp wide, 6 dp side padding, 4 dp apart, centred. Faces: `lists_none` "None", "•", "–", "1.", "a.", "A.", "i." at 17 sp; the current one SemiBold in `toolAccent`. Labels `edit_list_desc_*` ("List None", "List Bullet", "List Dash", "List Number", "List Lower", "List Upper", "List Roman"). |

While the paragraph is being typed in, the whole bottom slot rides above the keyboard (`imePadding` when `vm.editing != null`, `ui/viewer/ViewerScreen.kt:464`).

### 2.4 Over the pages (`EditOverlay`, `ui/viewer/Edit.kt:419-447`)
Back to front:
1. Dashed outlines of every paragraph on the visible pages, only while nothing (no paragraph, no picture) is selected: rectangle 3 px outside the paragraph box, `pdfColors.accent` (Sky) at 60 %, 1 dp stroke, dashes 8 px on 6 px off (`:432-442`).
2. The selected paragraph (§2.5) or, when it is being typed in, the inline editor (§2.6) (`:443-445`).
3. The selected picture (§2.7) (`:446`).

### 2.5 Selected paragraph (`SelectedParagraph`, `ui/viewer/Edit.kt:456-525`)
| Part | Value |
|---|---|
| Frame | rectangle 3 dp outside the paragraph box, `SelectionBlue` #448AFF, 2 dp stroke (`:158`, `:459-469`) |
| Handles | at the 4 corners: white disc radius 7 dp with a 2 dp #448AFF ring (`:470-473`) |
| Body hit area | the frame's rectangle (`:477-479`) |
| Corner hit areas | 44 dp squares centred on each corner (`:495-497`) |
| Floating menu | shown only while nothing is being dragged (`:516-524`) |

Floating menu (`FloatingMenu`, `:527-541`): a Row, height 48 dp, background #303030, corners 4 dp, shadow 6 dp. Centred over the frame horizontally (left edge at least 8 dp); placed 12 dp above the frame when that is below the top padding of the viewer, else 12 dp under it. Items (`MenuText`: white 15 sp, 14 dp side padding, 48 dp tall, `:543-548`) split by 1 × 48 dp dividers #4B4B4B (`:557-560`):
- `edit_edit_text` "Edit text" → type with the caret at the end.
- `edit_select_all` "Select all" → type with all the text selected.
- `common_delete` "Delete" → delete the paragraph.

### 2.6 Inline editor (`InlineEditor`, `ui/viewer/Edit.kt:564-682`)
| Part | Value |
|---|---|
| Box | top-left at the paragraph box − 3 dp; width = box width + 6 dp; at least box height + 6 dp, grows with the text (`:571`, `:627`) |
| Background | the page colour sampled just outside the paragraph (§6), else white (`:615-616`, `:628`) |
| Outline | 2 dp #448AFF, drawn behind the content (`:628`) |
| Inner padding | 3 dp (`:629`) |
| Text colour | the paragraph colour, else #000000 (`:639`) |
| Text size | paragraph size × pixels per point, divided by the system font scale (so it matches the page, not the user's font size) (`:618-619`) |
| Line height | 1.2 × size (`:639`) |
| Family | the font picked in the Font panel, else the nearest of the three faces to the PDF font name (`baseFont`): "courier"/"mono"/"consol" → Monospace; "times", "serif" without "sans", "georgia", "garamond", "minion" → Serif; else SansSerif (`:620-624`, `:797-805`) |
| Weight / slant | the paragraph's bold and italic (`:640-641`); per-word runs drawn bold/italic through a visual transformation (`:587-602`) |
| Underline | when the paragraph's underline flag is on (`:642`) |
| Cursor | #448AFF (`:644`) |
| Accessibility | `edit_paragraph_text` "Paragraph text" (`:617`, `:646`) |
| Initial selection | all the text for Select all, else the caret at the end (`:574-576`) |
| Focus | requested when it opens (`:577`) |

Spell check underline: misspelled words get a red wavy line #E34850, 1 dp stroke, zig-zag step 2 dp with height step/1.5, drawn at each line's bottom − 1 dp, spanning wrapped lines (`:647-658`, `:684-699`).

Suggestions bar: when the caret (no range) sits inside a misspelled word that has suggestions, a Row appears 48 dp above the box's top-left corner: background #2C2C2C, corners 4 dp, side padding 4 dp; each suggestion white 15 sp with 12 dp × 10 dp padding (`:661-680`).

### 2.7 Selected picture (`SelectedImage`, `ui/viewer/Edit.kt:701-769`)
- Frame exactly on the picture's rectangle (no padding), #448AFF 2 dp, four corner handles as for paragraphs (`:704`, `:712-718`).
- Body drag area = the frame; a 44 dp resize area centred on the lower-right corner only (`:719-760`).
- Floating menu (same dark menu) with three 48 dp icon buttons, white 24 dp glyphs (`MenuIconButton`, `:550-555`): `RotateCcw` `edit_turn_left` "Turn left", `RotateCw` `edit_turn_right` "Turn right", `Trash2` `common_delete` "Delete" (`:762-768`). No dividers between them.

### 2.8 Image source sheet
Add image (mode tap or page menu) first asks where from: a `PdfSheet` with dim, title `viewer_add_image` "Add image", rows `Images` `viewer_image_from_photos` "From photos" and `Camera` `viewer_image_from_camera` "From camera", then 12 dp (`ui/viewer/ViewerScreen.kt:523-530`).

### 2.9 Word editing
- Box over the page (`WordEditLayer`, `ui/viewer/WordEdit.kt:76-122`): top-left at the paragraph's (x0, y0) on screen, width = paragraph width + 6 dp, at least paragraph height + 6 dp; background white; outline 2 dp `Candy.Sky` #0A84FF; padding 3 dp. Text black, size = the format's `size` (default 11 pt) × pixels per point ÷ font scale, line height 1.2 ×, bold and italic from the format. Cursor Sky. Keyboard capitalises sentences. It is composed after `ToolSheets`, so it sits over the bars (`ui/viewer/ViewerScreen.kt:494-495`).
- Dock (`WordEditDock`, `ui/viewer/WordEdit.kt:124-167`): in the bottom bar slot (`ui/viewer/ViewerScreen.kt:468-469`). Row full width, 76 dp, padding 12 dp / 8 dp, items 10 dp apart. First a `GlassCircle` 48 dp tinted Sky with a 19 dp `Check`, label `common_done` "Done". Then a glass capsule (weight 1, 48 dp, `glassBar()`, scrolls horizontally, padding 8 dp, keys 2 dp apart) with ink probed from the page (`rememberGlassInk(InkOnLight)`).
- Keys (`EditKey`, `:169-189`): 40 dp, jelly `pressable`, 21 dp glyph. On: 4 dp inset glass pill with surface Sky at 28 % and Sky glyph. Disabled: glyph alpha 0.38.

| Key | Icon | Label | Lit / enabled | Command (`wordRun`) |
|---|---|---|---|---|
| Undo | `Undo2` | `word_undo` "Undo" | enabled when the doc can undo | `edit.undo` |
| Redo | `Redo2` | `word_redo` "Redo" | enabled when it can redo | `edit.redo` |
| Bold | `Bold` | `word_bold` "Bold" | format `bold` | `format.bold` |
| Italic | `Italic` | `word_italic` "Italic" | format `italic` | `format.italic` |
| Underline | `Underline` | `common_tool_underline` "Underline" | format `underline` present and not false/"none"/null | `format.underline` |
| Bullets | `List` | `word_bullets` "Bullets" | – | `para.bullets` |
| Numbering | `ListOrdered` | `word_numbering` "Numbering" | – | `para.numbering` |
| Align left | `AlignLeft` | `word_align_left` "Align left" | – | `para.alignLeft` |
| Centre | `AlignCenter` | `word_align_center` "Centre" | – | `para.alignCenter` |
| Align right | `AlignRight` | `word_align_right` "Align right" | – | `para.alignRight` |
| Heading | `Heading` | `word_heading` "Heading" | – | `para.style` with `{style: "Heading1"}` |
| Body text | `Type` | `word_body_text` "Body text" | – | `para.normal` |

(`ui/viewer/WordEdit.kt:152-163`.)

## 3. Components (behaviour summary)

| Component | Tap | Drag | Long press |
|---|---|---|---|
| Page, Edit PDF | `editTap` (§4.1) via the page canvas (gestures stay on in Edit, `ui/viewer/ViewerScreen.kt:232`, `:255`) | pans/zooms the page | word selection runs as outside tools (`ui/viewer/ViewerScreen.kt:281-288`); the page menu needs no tool, so it does not open |
| Selected paragraph body | opens the editor (caret at end) | moves the paragraph | – |
| Paragraph corner | – | changes the width (left corners from the left) | – |
| Selected picture body | – | moves it | – |
| Picture lower-right corner | – | scales it keeping its shape | – |
| Page, Word editing | `wordTap` (§4.6) | pans/zooms | `wordSelectWord` (`ui/viewer/ViewerScreen.kt:282`) |

No haptics are played by `Edit.kt` or the format bar (they use plain `clickable`). The tool bar's `SubTool`s and the Word dock keys play `Feel.Tap` through `pressable` (`ui/glass/Surfaces.kt:197`).

## 4. Interactions and motion

### 4.1 A tap in Edit PDF (`editTap`, `ui/AppViewModel.kt:1725-1748`)
1. A paragraph being typed in is committed first.
2. The selected picture is cleared.
3. Tap off any page: the paragraph selection clears.
4. AddText mode: back to Select, the text field opens at the point (`addTextPrompt`, shown by `TextEntry`, `ui/viewer/ViewerScreen.kt:308`).
5. AddImage mode: back to Select, the image source sheet opens for the point (`addImageAt`, `:2022-2025`).
6. Else: the first paragraph whose box (grown 4 pt each side) holds the point becomes selected; with none, a picture under the point is looked for (`selectImageAt`, `:1934-1953`).

### 4.2 Moving and rewrapping a paragraph (`ui/viewer/Edit.kt:461-514`)
- Body drag: the frame and handles follow the finger (`move` offset). On release, if moved more than 2 px, `moveParagraph(dx, dy)` in points (screen px ÷ pixels per point). Cancel snaps back. The menu hides while dragging.
- Corner drag: only the horizontal finger motion counts. Left corners move the left edge, right corners the right edge. On release, if the change is more than 2 px and the new width is over 12 pt: `resizeParagraph(width, shift)` with shift = the left-edge move in points (0 for right corners).
- No animation: the frame jumps back to the engine's new box after `refresh` reloads the paragraphs (`loadParagraphs` keeps the selection by number, `ui/AppViewModel.kt:1721-1722`).

### 4.3 Typing (`ui/viewer/Edit.kt:574-660`)
- Every text change is mirrored to `vm.editDraft` (`:586`). Formatting buttons pressed while typing send the typed text along (`styleParagraph`, `ui/AppViewModel.kt:1790-1794`).
- Bold/italic runs follow the typing (#127, `StyleRun.shift`, `ui/viewer/Edit.kt:127-147`): text before and after the change keeps its style; typed characters take the style of the character before them (or after, at the start).
- The selected range (when not a bare caret) is kept in `vm.editRange` so Bold and Italic act on just those characters (`:603-605`).
- Keyboard (IME): when the keyboard height changes and the box's bottom is below `viewH − keyboard − (76 dp + 64 dp)`, the page scrolls up by the difference (`:578-585`). The bottom bar (format bar and panel) moves up with `imePadding` (`ui/viewer/ViewerScreen.kt:464`). The keyboard type is the default text keyboard (no `KeyboardOptions` in `:631-659`).
- Spell check: 600 ms after typing stops (`:611-614`). Tap a suggestion: it replaces the word and the caret goes after it (`:673-676`).
- Commit: another tap on the page, leaving the tool, or Done → `commitInlineEdit` sends the text only when it changed (`ui/AppViewModel.kt:1769-1776`).
- No magnifier, handles or text-selection menu of the app's own are drawn for this field; the Compose `BasicTextField` defaults apply (unclear beyond that: no custom `TextSelectionColors` or toolbar in `ui/viewer/Edit.kt:631-659`).

### 4.4 Lists (`ListStyle`, `ui/viewer/EditLists.kt:1-76`)
- Each hard line of the paragraph becomes an item; blank lines stay blank and are not numbered (`:57-64`).
- Markers: Bullet "•", Dash "–", Number "1." "2." …, Lower "a." … "z." then "aa." "ab." …, Upper the same in capitals, Roman "i." "ii." … in small roman numerals; a space follows each marker (`:23-32`, `:66-74`).
- Detecting the current style (`of`): every non-blank line must match the style's pattern and, for numbered styles, start with the right marker for its index; tried in the order Bullet, Dash, Number, Roman, Lower, Upper (roman before letters, so "i." is roman) (`:44-54`). Patterns: `^•\s+`, `^–\s+`, `^\d{1,3}\.\s+`, `^[ivxlcdm]{1,7}\.\s+`, `^[a-z]{1,2}\.\s+`, `^[A-Z]{1,2}\.\s+` (`:35-42`).
- Applying: the old markers are removed, then the new ones added; None gives a plain paragraph (`:56-64`). The panel's current style is read from the typed draft while typing, else the paragraph text (`ui/viewer/Edit.kt:241`).
- `listParagraph` sends nothing when the text would not change, and updates the draft while typing (`ui/AppViewModel.kt:1780-1788`).

### 4.5 Pictures
- Selecting: `page_images` for the page; the topmost image (last in the list) whose `visible_rect` (else `rect`) holds the point; the selection keeps the full `rect` (`ui/AppViewModel.kt:1938-1953`).
- Move: drag, release after more than 2 px → `placeImage` with the rect shifted by the drag in points (`ui/viewer/Edit.kt:722-738`).
- Resize: lower-right drag changes a scale = (width + dx) / width, kept to 0.1–10; release with a change over 0.02 → `placeImage` with the top-left kept and width/height × scale (`:740-760`).
- `placeImage` updates the selection at once, then `image_edit` action `move` (`ui/AppViewModel.kt:1976-1980`).
- Turn left / right: `image_edit` action `rotate` with `quarters` 3 / 1; afterwards the picture is selected again at its old centre (`:1982-1987`).
- Delete: selection cleared, `image_edit` action `delete` (`:1989-1992`).

### 4.6 Word editing
- `startWordEdit`: sets `wordEditing`, clears caret, paragraph and text selection, shows the bars, toasts `word_tap_to_type` "Tap a paragraph to edit it, as in a PDF. Done puts the changes in." (`ui/AppViewModel.kt:2775-2784`).
- Tap (`wordTap`, `:2820-2831`): commits the open paragraph, asks `wordParagraphAt(page, x, y)`, refreshes caret and format, opens the box with that paragraph's text.
- Long press (`wordSelectWord`, `:2833-2846`): `caret.set` at the point then `select.word`.
- Typing updates `vm.wordDraft` (`ui/viewer/WordEdit.kt:110`). The box scrolls into view above the keyboard plus 76 dp + 24 dp (`:96-100`). The bottom slot rides on the keyboard (`ui/viewer/ViewerScreen.kt:464`).
- Commit (`commitWordPara`, `ui/AppViewModel.kt:2797-2807`): only when the text changed, `wordCommand("text.insert", {text})`, then refresh.
- Format state after every command: `wordCaret(doc)` and `wordCommand("format.state")` parsed as JSON (`:2848-2852`).
- No caret or selection is drawn by the app outside the box: `wordCaret` is fetched but not drawn by any composable (it appears only in `ui/AppViewModel.kt`).

### 4.7 Bold from the reading selection (#127) (`boldSelection`, `ui/AppViewModel.kt:1831-1864`)
The selected words are joined into a whitespace-tolerant pattern; the paragraph under the first selected rectangle's centre (± 2 pt) that contains them is used, else any paragraph of the page that does; with none, toast `viewer_bold_not_found` "Those words can't be made bold here". The first match is toggled bold (un-bold if all bold) with its italic kept, through `styleRange`.

## 5. State

| Field | Meaning | Code |
|---|---|---|
| `editMode` | Select / AddText / AddImage | `ui/AppViewModel.kt:1687`; enum `ui/viewer/Edit.kt:154-155` |
| `paragraphs` | per page (0-based) list of `Paragraph`, reloaded when the document generation changes | `ui/AppViewModel.kt:1689-1691`, `:1697-1723` |
| `editSelection`, `editing` | the outlined paragraph, and the one being typed in | `:1693-1695` |
| `editImage` | the selected picture | `:1750-1751` |
| `editFont`, `editAlign`, `editUnderline` | formatting the engine does not report back, per (page, number), kept only while editing | `:1753-1756` |
| `editSelectAll`, `editDraft` | how the editor opened, and the text typed so far | `:1758-1760` |
| `editRange`, `editRuns` | selected range in the editor; bold/italic runs following the typing | `:1796-1800` |
| `addTextPrompt`, `imageSource` | Add text field, image source sheet | `:1994-1995`, `:2027-2028` |
| `wordEditing`, `wordCaret`, `wordPara`, `wordDraft`, `wordFormat` | Word editing | `:2762-2773` |

`Paragraph` (`ui/viewer/Edit.kt:89-102`): page, number, text, box (points: x0, y0, x1, y1 from the top-left), font name, size, bold, italic, colour (`#rrggbb` or null), runs. `StyleRun(start, end, bold, italic)` in characters (`:104-149`). `EditImage(page, number, rect)` (`:151-152`).

Nothing here is persisted; all is lost with the process.

## 6. Backend

| Action | Engine call | Arguments / notes |
|---|---|---|
| Read paragraphs | `text_paragraphs` (`engine\crates\automation\src\lib.rs:599`) | `doc`, `page` (1-based). Per paragraph: `paragraph`, `edit_text` (else `text`), `rect`, `font`, `size` (default 12), `bold`/`italic` (else guessed from the font name: Bold/Black/Heavy, Italic/Oblique), `color` (only if it starts with `#`), `runs` with UTF-8 byte `range` over `editor_text` (`ui/AppViewModel.kt:1704-1719`) |
| Runs conversion | – | byte offsets → character offsets; runs are dropped when `editor_text` differs from the text other than newline↔space (`ui/AppViewModel.kt:1802-1829`) |
| Change text | `text_edit` (`engine\crates\automation\src\lib.rs:721`) | `page`, `paragraph`, `text` (`ui/AppViewModel.kt:1775`) |
| Format | `text_edit` | plus `size`, or `font`+`bold`+`italic`, or `color`, or `align` (`left`/`right`/`center`/`justify`), or `underline`, or `bold`/`italic`; `text` added when typed text differs (`:1790-1794`) |
| Format a range | `text_edit` | `text` and `ranges: [{range: [byteStart, byteEnd], font: helvetica|times|courier, bold, italic}]`; the family is the picked font, else guessed from the PDF font name ("courier"/"mono"/"consol" → courier; "times", serif-not-sans, "roman", "georgia", "garamond" → times; else helvetica) (`:1876-1902`) |
| Move | `text_edit` | `dx`, `dy` with `dy` negated (screen down → PDF up) (`:1904-1907`) |
| Rewrap | `text_edit` | `width`, and `dx` when dragged from the left (`:1909-1913`) |
| Delete | `text_edit` | `text: ""` (`:1915-1919`) |
| Paper colour | `session.renderPage(page, scale 1, tile 2×2 px at box − 4 pt)` on `eng.thumbnails`; first pixel's RGB (`:1921-1932`) |
| Pictures | `page_images` (`engine\crates\automation\src\lib.rs:515`); `image_edit` (`:535`) with `action` `move` + `rect`, `rotate` + `quarters`, `delete` (`ui/AppViewModel.kt:1938-1992`) |
| Add text | `page_add_text` (`engine\crates\automation\src\lib.rs:865`) | `page`, `text`, `at: [x, y]`, `size: 12`, `font: "helvetica"`, `fonts` from `PhoneFonts.forText` when needed (on `Dispatchers.Default`) (`ui/AppViewModel.kt:1997-2008`). Note: the `TextEntry` field shows the text in the Text tool's colour and size (`ui/viewer/ViewerOverlays.kt:371-372`) while the page gets 12 pt Helvetica. |
| Add picture | `page_add_image` (`engine\crates\automation\src\lib.rs:866`) | `page`, `path`, `rect` = a third of the page width (height by the picture's aspect, at most half the page height), centred on the tap, kept on the page (`ui/AppViewModel.kt:2049-2092`) |
| Picture source | gallery via `imagePicks` channel to the activity; camera via `cameraShots` writing `cache/camera/image-<nanos>.jpg` (`:2010-2044`) |
| Word | `wordParagraphAt`, `wordCommand(doc, command, json)`, `wordCaret` (`ui/AppViewModel.kt:2797-2852`); save on Done with `saveOffice` through `save(doc, quiet = true)` (`:393-421`) |

Spell checker (`SpellCheck`, `ui/viewer/SpellCheck.kt:14-64`): the phone's `TextServicesManager`; words = `[\p{L}][\p{L}'’]*`, at most 200; one `getSuggestions` request for all words with up to 3 suggestions each; a word is a typo when the result says "looks like typo" and not "in the dictionary" and no suggestion equals the word ignoring case; 3 s timeout; no checker or no answer → no typos. Locale = the phone's default.

Threading: engine tools in `viewModelScope` via `runTool` (`ui/AppViewModel.kt:445-456`); paragraph reads run in a `LaunchedEffect` per visible page (`ui/viewer/Edit.kt:427-428`).

Errors: engine refusals toast their message (`ui/AppViewModel.kt:452-454`). Picture errors: `msg_picture_unreadable` "The picture couldn't be read.", `msg_gif_not_supported` "GIF images can't be added." (`:2059`, `:2063-2066`). Word command failures toast their message (`:2805`, `:2816`).

## 7. Edge cases
- Read-only or encrypted without assembly: Edit refused (`ui/AppViewModel.kt:487`).
- Scanned page: no paragraphs, so no outlines; a tap may still select a picture.
- Runs that cannot be mapped (hyphen joined across rows) are dropped, so the editor shows the paragraph in one style (`ui/AppViewModel.kt:1811`).
- A paragraph narrower than 12 pt after a rewrap drag is refused (`ui/viewer/Edit.kt:505`).
- Very small or huge picture resize is clamped to 0.1×–10× (`:757`).
- GIF pictures are refused (`ui/AppViewModel.kt:2063`).
- Large system font size: the inline editor divides by the font scale so it matches the page (`ui/viewer/Edit.kt:619`; `ui/viewer/WordEdit.kt:91`).
- Dark mode: the editor's background is the sampled paper (white fallback), the format bar is glass; the floating menus are always #303030 with white text.
- Other scripts in Add text: phone fonts (`ui/AppViewModel.kt:2002`).
- Process death: the typed draft is in memory only and is lost.

## 8. Screenshots
To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| Edit tools bar | `panel` + `button` | as the sub-toolbar in 40. |
| Format bar | `panel` + `button` | serif letter faces; needs serif glyphs. Consider making it scroll (the Kotlin bar may overflow). |
| Size panel | `slider` | step 2, range 6–66, debounce 300 ms. |
| Font panel | `list` | rows in their own family. |
| Colour panel | row of `button`s | flat 40 dp swatches, no glass. |
| Align / List panels | `segmented` or `button` rows | |
| Paragraph outlines, frame, handles | MISSING | dashed and solid rectangle paint over the page. |
| Floating dark menu | `popup` / `menu` | the Kotlin one is flat #303030, not glass. |
| Inline editor | `text_edit` (multi-line) | Needs: arbitrary font size from page zoom, background colour, per-range bold/italic display (rich text spans), spell-check squiggles, IME inset scroll. Rich spans and squiggles are probably MISSING. |
| Suggestion chips | `popup` with `button`s | |
| Picture frame / handles | `drag` for the follow physics | resizing by a corner is MISSING as a widget. |
| Image source sheet | `dialog` (sheet) + `list` | |
| Word box, Word dock | `text_edit`, `panel` + `button` + `scroll` | |
| Spell checker | MISSING | needs a platform spell-check service bridge. |
