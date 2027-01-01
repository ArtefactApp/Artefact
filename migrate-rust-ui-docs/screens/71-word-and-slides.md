# 71 · Word documents and slides

Paths ending in `.kt` are relative to `android/app/src/main/java/com/chethan616/clearpdf/` (so
`engine/DocumentTypes.kt` is the Kotlin file there). Paths ending in `.rs` are the Rust engine, relative
to `D:\clearPDF_V2`. `res/...` and `AndroidManifest.xml` are relative to `android/app/src/main/`.

## 1. Purpose

Word documents, plain text and presentations are not given their own screen. They open in the same
viewer as a PDF (`ViewerScreen`), drawn as pages by their own engines (WordCraft for Word, DeckCraft for
slides), with the PDF tools swapped for office tools. Word documents can be edited paragraph by
paragraph; presentations can be shown full screen (Present) and have speaker notes.

Kinds (`engine/DocumentTypes.kt`):

| Kind | Extensions | MIME types | Source |
|---|---|---|---|
| Word | docx docm dotx dotm doc dot odt ott rtf | WORD list | `engine/DocumentTypes.kt:13-21, 65` |
| Text (read by the Word engine) | txt md markdown | text/plain, text/markdown, text/x-markdown | `:46-47, 68` |
| Slides | pptx pptm ppsx ppsm potx potm ppt pps pot | SLIDES list (incl. PowerPoint 97–2003) | `:24-31, 66` |

The engine decides the kind from the file's bytes (`engine/DocumentTypes.kt:3-8`;
`engine/mobile/src/lib.rs:612-616`, `office::file_at` and `office::open`). `OpenDocument.isOffice` is
`kind != PDF`; `isSlides` is `kind == SLIDES` (`ui/OpenDocument.kt:80-84`). A Word or text document has
`isOffice && !isSlides && !isSheets`.

Entry: any document open path (`ui/AppViewModel.kt:147-283`). `ClearApp` shows `ViewerScreen(vm, doc)` for
every non-sheet document (`ui/ClearApp.kt:316`). A `.ppt/.pps/.pot` file shows a one-time snackbar
`msg_ppt_text_only` "This PowerPoint 97–2003 file shows its slides' text. Saved as .pptx, it opens with
its pictures and layout." (`ui/AppViewModel.kt:267-268`).

Exits: same as the PDF viewer: Back circle / system Back → `vm.closeDocument()` (`ui/ClearApp.kt:162`),
which saves office edits with `saveOffice` (`ui/AppViewModel.kt:393-400`). Present mode and Word editing
have their own exits (below).

The PDF viewer chrome itself (top bar, page canvas, scrubber, search, view settings, bookmarks, read
aloud) is documented in the viewer docs. This doc lists only what differs for office documents.

## 2. Layout: what changes in the viewer

### 2.1 Pages

Pages are drawn by the same `PageCanvas` and `PageImages` as a PDF (`ui/viewer/ViewerScreen.kt:242`).
`PageImages` calls `session.renderPage` (`ui/viewer/PageImages.kt:122`); the engine routes an office
document to its own renderer (`engine/mobile/src/lib.rs:682-684`). Page sizes come from `info.pages`
(`ui/OpenDocument.kt:42`). A slide deck's pages are its slides (`ui/OpenDocument.kt:83`).

### 2.2 Bottom toolbar

`QuickToolbar` gets `QuickTool.barFor(doc, …)` (`ui/viewer/ViewerScreen.kt:470-480`):

| Document | Bar (left to right) | Source |
|---|---|---|
| Word / text | Edit, Read aloud, Export as PDF, Save as, Print | `ui/viewer/QuickTools.kt:106` |
| Slides | Present, Read aloud, Export as PDF, Save as, Print | `ui/viewer/QuickTools.kt:109` |

Tool definitions (`ui/viewer/QuickTools.kt:77-99`):

| Tool | Label id | English | Icon | Hue |
|---|---|---|---|---|
| Edit | `common_tool_edit_pdf` | "Edit PDF" (the same label as on a PDF) | `FilePenLine` | `ToolHues.edit` |
| ReadAloud | `common_tool_read_aloud` | "Read aloud" | `Speech` | `ToolHues.read` |
| Present | `office_present` | "Present" | `Presentation` | `ToolHues.read` |
| ExportPdf | `office_export_pdf` | "Export as PDF" | `FilePdf` | `ToolHues.export` |
| SaveAs | `office_save_as` | "Save as" | `SaveAs` | `ToolHues.export` |
| Print | `sheet_print` | "Print" | `Printer` | `ToolHues.export` |

For office documents the bar has no More tools grid and no Customize (`ui/viewer/ViewerScreen.kt:474-480`).
`Present`, `ExportPdf`, `SaveAs` are office-only and filtered out of a PDF's bar and More tools
(`ui/viewer/QuickTools.kt:111-116, 145, 156-157`).

Actions (`ui/viewer/QuickTools.kt:163-193`):
- Any tool not on the office bar → snackbar `msg_word_reading_only` "Word documents and presentations open
  for reading for now. Editing them is coming." (`:164-167`).
- Edit → `startWordEdit(doc)` (`:170`).
- ReadAloud → `startReadAloud(doc)` (`:188`).
- Present → `vm.presenting = doc` (`:189`).
- ExportPdf → `exportOffice(doc, "pdf")` (`:190`).
- SaveAs → opens the Save as sheet (`ViewerSheet.SaveAs`) (`:191`).
- Print → `print(doc)` (`:192`).

### 2.3 More menu (top bar's More)

Built in `MoreSheet` (`ui/viewer/ViewerSheets.kt:88-130`). For office documents:
- Star / unstar, bookmark, Read aloud: as for PDFs (`:101-103`).
- Slides only: `Presentation` "Present" → `vm.presenting = doc`; `FileText` `office_slide_notes` "Speaker
  notes" → Slide notes sheet (`:104-105`).
- No "Edit PDF" for any office document (`:106`).
- Print, View settings, Night mode, Pages, Bookmarks & Table of Contents, Attachments (if any): as for PDFs
  (`:107-115`).
- Hidden for office: Comment list, Signatures (`:116-119`), Export as, Compress, Combine, Set password,
  Save a copy (`:123-129`). Export as PDF and Save as live on the bottom bar instead (GitHub issue 134, `:120-122`).
- Undo / redo with the engine's label when available (`:130-131`).

### 2.4 Long-press page menu

`PageMenu` (`ui/viewer/PageMenu.kt:92-96`). For office documents it shows rows instead of the PDF icons:
- Word / text only: `FilePenLine` `word_edit` "Edit document" → `startWordEdit`.
- `Speech` "Read aloud" → `startReadAloud`.
- `FilePdf` "Export as PDF" → `exportOffice(doc, "pdf")`.
The menu is 236 dp wide, scales in from 0.6/0.4 to 1 and fades with `alpha = p × 1.6` (`ui/viewer/PageMenu.kt:81-88`).
It opens from `longPressPage` when no word is under the finger (`ui/viewer/ViewerScreen.kt:281-287`,
`ui/AppViewModel.kt:1962-1974`).

### 2.5 Save as sheet

`SaveAsSheet` (`ui/viewer/ViewerSheets.kt:768-781`): `PdfSheet` with title "Save as" and one `SheetRow` per
engine format (`exportFormats`), icon `FilePdf` for pdf else `FileText`, tint `Candy.Sky`, label
`office_format` "%1$s (.%2$s)" (e.g. "Word document (.docx)"). Tap closes the sheet and runs
`exportOffice(doc, f)`.

Formats by kind (`engine/mobile/src/office.rs:213-219`): Word `pdf, docx, odt, rtf, html, md, txt`; Slides
`pdf, pptx`. Names (`ui/viewer/ViewerSheets.kt:786-800`, strings): pdf "PDF", docx "Word document", odt
"OpenDocument text", rtf "Rich text", html "Web page", md "Markdown", txt "Plain text", pptx "PowerPoint
presentation", xlsx "Excel workbook", csv "Comma-separated values", other "Other".

### 2.6 Slide notes sheet

`SlideNotesSheet` (`ui/viewer/ViewerSheets.kt:750-765`): `PdfSheet` max height 60 % of the screen. Header
"Speaker notes" with subtitle `office_slide_n` "Slide %1$d" (current page + 1) and a back arrow to the More
sheet. Body scrolls, padding 22 dp h / 8 dp v: the notes at 16 sp in `c.text`, or `office_slide_notes_none`
"This slide has no speaker notes." at 15 sp in `c.textSecondary`. 10 dp bottom spacer. Notes come from
`slideNotes(doc.id, page)` (`engine/mobile/src/lib.rs:657-660`), reloaded when the page changes.

### 2.7 Document info sheet

Same sheet as PDFs (`ui/viewer/ViewerSheets.kt:598-680`) with: the kind badge is the file's own type without
a PDF version (`:604`); the first tile says `info_slides` "Slides" instead of "Pages" for decks (`:629`);
no Signed / Accessible badges and no fields/attachments tiles for office documents (`:669-680`).

## 3. Word editing

Entered from the bar's Edit, the long-press menu's "Edit document" (`ui/viewer/PageMenu.kt:94`), or
`runQuickTool(Edit)` (`ui/viewer/QuickTools.kt:170`).

`startWordEdit(doc)` (`ui/AppViewModel.kt:2776-2784`): sets `wordEditing = doc`, clears caret, open paragraph
and text selection, forces the bars visible, and shows the snackbar `word_tap_to_type` "Tap a paragraph to
edit it, as in a PDF. Done puts the changes in."

### 3.1 Layout while editing

- The bottom bar becomes `WordEditDock` (`ui/viewer/ViewerScreen.kt:468-469`), and the bottom column gets
  `imePadding()` so it rides above the keyboard (`ui/viewer/ViewerScreen.kt:464`).
- `WordEditLayer` draws the open paragraph's box over the page (`ui/viewer/ViewerScreen.kt:495`).

`WordEditDock` (`ui/viewer/WordEdit.kt:128-167`): `Row(fillMaxWidth, height BottomBarHeight = 76 dp
(`ui/viewer/ViewerBars.kt:92`), padding 12 dp h / 8 dp v, spacedBy 10 dp)`.

| Element | Spec | Source |
|---|---|---|
| Done | `GlassCircle` 48 dp, tint `Candy.Sky`, `Check` 19 dp, label `common_done` "Done" → `stopWordEdit()` | `:136-138` |
| Capsule | `weight(1f)`, height 48 dp, ink probe (`rememberGlassInk(InkOnLight)`), `glassBar()`, horizontal scroll, padding 8 dp h, keys spaced 2 dp | `:139-151` |

Keys (`EditKey`, `:170-189`): 40 dp `pressable` box; icon 21 dp; ink = `Candy.Sky` when on, else
`LocalGlassInk` (fallback `InkOnLight`); when on, the key gets padding 4 dp and `glassBar(surface = Sky @ 0.28)`;
disabled alpha 0.38 and taps ignored.

| Icon | Label id / English | Command | "On" when | Source |
|---|---|---|---|---|
| `Undo2` | `word_undo` "Undo" | `edit.undo` (enabled if `info.undo`) | | `:152` |
| `Redo2` | `word_redo` "Redo" | `edit.redo` (enabled if `info.redo`) | | `:153` |
| `Bold` | `word_bold` "Bold" | `format.bold` | `format.state.bold` | `:154` |
| `Italic` | `word_italic` "Italic" | `format.italic` | `format.state.italic` | `:155` |
| `Underline` | `common_tool_underline` "Underline" | `format.underline` | `underline` not null/false/"none" | `:156` |
| `List` | `word_bullets` "Bullets" | `para.bullets` | | `:157` |
| `ListOrdered` | `word_numbering` "Numbering" | `para.numbering` | | `:158` |
| `AlignLeft` | `word_align_left` "Align left" | `para.alignLeft` | | `:159` |
| `AlignCenter` | `word_align_center` "Centre" | `para.alignCenter` | | `:160` |
| `AlignRight` | `word_align_right` "Align right" | `para.alignRight` | | `:161` |
| `Heading` | `word_heading` "Heading" | `para.style {style: "Heading1"}` | | `:162` |
| `Type` | `word_body_text` "Body text" | `para.normal` | | `:163` |

`WordEditLayer` (`ui/viewer/WordEdit.kt:81-122`), shown only while a paragraph is open (`wordPara`):
- Position: the paragraph's page box (points) mapped to screen with `pageToScreen` (`:86-87`); offset to its
  top-left.
- Size: width = box width + 6 dp; min height = box height + 6 dp (`:104`).
- Look: solid white background, 2 dp `Candy.Sky` stroke drawn behind, padding 3 dp (`:105-106`).
- Text: `BasicTextField`, black, font size = engine's `format.state.size` (default 11 pt) × pixels per
  point, divided by font scale; line height 1.2 × size; bold / italic from the format state; caret
  `Candy.Sky`; keyboard capitalises sentences (`:88-91, 108-119`).
- It takes focus when it opens; the caret starts at the end of the text (`:92-94`).
- If the box's bottom would sit under the keyboard plus the dock (76 dp + 24 dp), the page scrolls up by the
  difference (`:95-100`).

The engine's caret (`wordCaret`, `engine/mobile/src/word.rs:21-28`) is fetched (`ui/AppViewModel.kt:2848-2852`)
but not drawn anywhere: no reader outside `AppViewModel` (search for `wordCaret` found none).

### 3.2 Interactions while editing

| Gesture | Effect | Source |
|---|---|---|
| Tap on a page | the open paragraph is committed, then `wordParagraphAt(page, x, y)` opens the tapped paragraph in the box with its text as draft | `ui/viewer/ViewerScreen.kt:253`, `ui/AppViewModel.kt:2821-2831` |
| Long press | `caret.set {page,x,y}` then `select.word`; refreshes caret and format | `ui/viewer/ViewerScreen.kt:282`, `ui/AppViewModel.kt:2834-2846` |
| Dock key | `wordCommand(doc, command, json)`, then `refresh(doc)` and caret/format refresh; error → snackbar | `ui/AppViewModel.kt:2810-2818` |
| Done | commit the open paragraph, leave editing, `save(doc, quiet = true)` | `ui/AppViewModel.kt:2787-2795` |

Commit (`ui/AppViewModel.kt:2798-2807`): if the draft differs from the paragraph's text, runs
`text.insert {text: draft}` (the paragraph was selected by `wordParagraphAt`, `engine/mobile/src/lib.rs:948-951`),
one undoable change; then `refresh(doc)`.

System Back while editing closes the document (`ui/ClearApp.kt:162`; the viewer's own Back handler covers only
search, tools and text selection, `ui/viewer/ViewerScreen.kt:218`). `commitWordPara` is called only from
`stopWordEdit` and `wordTap` (`ui/AppViewModel.kt:2790, 2825`), so an open paragraph's typed text is not
committed by Back. `wordEditing` is not cleared by `closeDocument` (`ui/AppViewModel.kt:302-318`).

## 4. Present mode (slides)

Opened by the bar's Present, More ▸ Present (`ui/viewer/QuickTools.kt:189`, `ui/viewer/ViewerSheets.kt:104`).
`vm.presenting` (`ui/AppViewModel.kt:2855`) makes `ClearApp` compose `PresentMode` over everything, in a box
that holds all touches (`ui/ClearApp.kt:231-237`). The desk dock is hidden meanwhile (`ui/ClearApp.kt:269`).

`PresentMode` (`ui/viewer/PresentMode.kt:59-110`):

| Part | Spec | Source |
|---|---|---|
| Ground | full screen, black | `:76` |
| System bars | hidden on enter (`systemBars`), shown again on exit; behaviour "show transient bars by swipe" | `:66-74` |
| Pager | `HorizontalPager`, starts at the viewer's current page, one page kept beyond view | `:63, 80` |
| Slide | rendered per page with `renderPage(doc, i, scale, null)` at the scale that fits the screen (`min(w/pw, h/ph)`), on `Dispatchers.Default`, shown `ContentScale.Fit` | `:81-96` |
| Close | `GlassCircle` (40 dp default) top-left, status-bar padding + 14 dp, ink white, `X` 20 dp, label `viewer_close` "Close" | `:100-102` |
| Counter | `office_slide_of` "%1$d of %2$d", `ClearType.Caption` at 13 sp, white @ 0.7, bottom centre, 18 dp from the bottom | `:103-107` |

The slides layer is a `layerBackdrop` so the Close glass refracts the slide (`:75-77, 99`).

Interactions:
- Swipe: pager paging (platform default fling).
- Tap: right 65 % of the screen (`x > 0.35 × width`) → next slide, left 35 % → previous, animated with
  `animateScrollToPage`. A tap past the last slide closes the show (`:89-94`).
- Back or Close → `vm.presenting = null` (`:65`, `ui/ClearApp.kt:237`).

## 5. State

| Field | Where | Notes |
|---|---|---|
| `wordEditing: OpenDocument?` | `ui/AppViewModel.kt:2763` | editing on |
| `wordCaret: WordCaret?` | `:2766` | page, x, top, height, selection rects |
| `wordPara: WordParagraph?`, `wordDraft` | `:2769-2770` | open paragraph box (page, x0..y1 points) and typed text |
| `wordFormat: JSONObject` | `:2773` | result of `format.state` (`bold`, `italic`, `underline`, `size`, …) |
| `presenting: OpenDocument?` | `:2855` | Present mode |
| `doc.controller.sheet` | `ui/viewer/ViewerController.kt:39` | `SaveAs`, `SlideNotes` |

Nothing here is persisted. The edits live in the engine and are written with `saveOffice` on Done, close,
or app pause (`ui/AppViewModel.kt:382-386, 393-400`).

## 6. Backend

| Call | Use | Source |
|---|---|---|
| `open(path, password)` | office kinds detected by bytes | `ui/AppViewModel.kt:250`, `engine/mobile/src/lib.rs:612-616` |
| `renderPage(doc, page, scale, tile)` | pages and slides | `engine/mobile/src/lib.rs:678-684` |
| `wordCommand(doc, command, json)` | formatting, `text.insert`, `caret.set`, `select.word`, `format.state`, undo/redo | `engine/mobile/src/lib.rs:936-946` |
| `wordParagraphAt(doc, page, x, y)` | tap to edit | `engine/mobile/src/lib.rs:948-951` |
| `wordCaret(doc)` | caret | `engine/mobile/src/lib.rs:954-956` |
| `slideNotes(doc, page)` | speaker notes | `engine/mobile/src/lib.rs:657-660` |
| `exportFormats(doc)` | Save as list | `engine/mobile/src/lib.rs:910-912` |
| `exportOffice(doc, format, path)` | Export / Save as / Print | `engine/mobile/src/lib.rs:903-907` |
| `saveOffice(doc, path)` | save edits into the working copy | `engine/mobile/src/lib.rs:915-917` |

`exportOffice` in the app writes to a temp file `<title>.<format>` and calls `deliver` (Downloads, offer to
open) (`ui/AppViewModel.kt:2861-2870`). Print exports a PDF and hands it to the print framework; blocked when
`allowsPrinting` is false (`ui/AppViewModel.kt:656-669`). Share sends the saved working copy with the
right MIME (`ui/AppViewModel.kt:593-602`, `engine/DocumentTypes.kt:120-144`). All failures → snackbar
`userMessage`.

Commands that only move the caret or read do not bump the document version (`engine/mobile/src/word.rs:41-44`).

## 7. Edge cases

- PowerPoint 97–2003: text only, snackbar on open (`ui/AppViewModel.kt:267-268`).
- Read-only source: edits stay in the working copy; closing offers Save a copy (`ui/AppViewModel.kt:404-407`).
- Password-protected office files: NeedsPassword / WrongPassword go to the password dialog (`ui/AppViewModel.kt:276-279`).
- Printing disabled by the author: snackbar `msg_print_disabled` (`ui/AppViewModel.kt:657-660`).
- Present on a deck with 0 slides: pager count 0, initial page clamped to 0 (`ui/viewer/PresentMode.kt:63`).
- Present rendering failure: the slide stays black (null bitmap, `ui/viewer/PresentMode.kt:86, 96`).
- Large font: the edit box's text divides by font scale, so it matches the page (`ui/viewer/WordEdit.kt:91`).
- Rotation: Present re-renders at the new size (`LaunchedEffect(i, maxPx, maxPy)`, `ui/viewer/PresentMode.kt:82`).

## 8. Screenshots

To be filled on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass |
|---|---|
| Office bottom bar (5 tools) | same widget as the PDF bar (`tab_bar`/`button` row) |
| Save as sheet, Slide notes sheet | `panel` sheet + `list` |
| More menu items | `menu` |
| Word edit dock (Done + scrolling keys with on state) | `button`, `scroll`, `panel`; on state = tinted capsule |
| Edit box over the page | `text_edit` positioned in page space |
| Present: pager | `drag` + custom pager (not in the list) |
| Close circle | `button` |
| Snackbars | `toast` |

Missing from rust-glass: a horizontal pager with snap and `animateScrollToPage`; hiding system bars
(platform); a text field placed over a zoomable page that follows page-to-screen mapping and scrolls above
the keyboard; a caret/selection overlay (the Kotlin app does not draw one either).
