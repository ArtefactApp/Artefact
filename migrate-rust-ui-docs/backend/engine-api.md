# Engine API: every exported function, type and tool, with its Kotlin callers

Path conventions: Rust paths start at the repository root (`engine/mobile/...`, `engine/crates/...`).
Kotlin paths start at `android/app/src/main/java/com/chethan616/clearpdf/` (`ui/...`, `engine/*.kt`, `preview/...`).
Kotlin signatures are those of the generated bindings
(`android/app/build/generated/java/uniffiBindgenDebug/com/chethan616/clearpdf/core/artefact.kt:1749-1985`, `3116-3127`).
UniFFI maps `u64` to `ULong`, `u32` to `UInt`, `u16` to `UShort`, `u8` to `UByte`, `Vec<u8>` to `ByteArray`,
`Vec<f32>` to `List<Float>`, `Option<T>` to `T?`, snake_case to camelCase.

Overview, threading and errors: [engine-overview.md](engine-overview.md).

## 0. Conventions that hold everywhere

| Rule | Source |
|---|---|
| Typed methods take **0-based** pages; tools take **1-based** pages | `engine/mobile/src/lib.rs:709-711`, `engine/crates/automation/src/lib.rs:8-9` |
| Rectangles and points are in PDF points, origin at the **top-left of the displayed page** (after `/Rotate`), y down | `engine/mobile/src/lib.rs:289-309`, `378-383`, `engine/crates/automation/src/lib.rs:8-9` |
| Rectangle lists are flattened: `x0, y0, x1, y1` per rectangle | `engine/mobile/src/lib.rs:289-292`, `580-582` |
| Colours are `0xRRGGBB` integers (records) or `#RRGGBB` strings (tool args) | `engine/mobile/src/lib.rs:326-327`, `engine/crates/automation/src/tools.rs:56-58` |
| Paths given to the engine must be absolute (checked by `open`, `save_attachment`, `save_sound`) | `engine/mobile/src/lib.rs:609-611`, `819-821`, `833-835` |
| Pixels are premultiplied RGBA8, row-major | `engine/mobile/src/lib.rs:157-163` |
| `DocumentInfo.generation` changes after every edit: re-read derived data when it changes | `engine/mobile/src/lib.rs:132-133`, `ui/AppViewModel.kt:424-430` |
| The Automation has no root folder: tools may read and write any path the process can (no `with_root` call) | `engine/mobile/src/lib.rs:591`, `engine/crates/automation/src/lib.rs:150-160` |

---

## 1. Top-level functions

### `file_thumbnail(path: String, max_side: u32) -> Result<RenderedImage, MobileError>`
- Kotlin: `fileThumbnail(path: String, maxSide: UInt): RenderedImage`.
- Source: `engine/mobile/src/lib.rs:176-201`.
- Does: page 1 of a PDF, Word document or presentation at an absolute path, fitted in `max_side` px (clamped 16..2048).
  The file is read, not opened in a session. Office files go through `OfficeDoc::thumbnail` (`engine/mobile/src/office.rs:66-70`).
  PDFs: a probe render at scale 0.05 to get the aspect, then the real render with `preview: true` (`lib.rs:189-196`).
- Errors: `Open` (unreadable, "the file has no pages"), `Render`. A protected file is an error (`lib.rs:177-178`).
- Callers: `engine/LocalFiles.kt:159` (`Thumbnails.of`, a path) and `engine/LocalFiles.kt:246` (`Thumbnails.ofContent`, a temp copy).
  `Thumbnails.of` is called from `ui/desk/Common.kt:121` (file rows on Home, Files, widgets' rows) on `Dispatchers.IO`.

### `digital_id_info(path: String, password: String) -> Result<DigitalIdInfo, MobileError>`
- Kotlin: `digitalIdInfo(path: String, password: String): DigitalIdInfo`.
- Source: `engine/mobile/src/lib.rs:223-248`.
- Does: opens a .p12/.pfx with `pkcs12::open`; returns the certificate's name, issuer, email, validity (Unix seconds),
  self-signed flag, SHA-256 fingerprint (hex) and `problem` (why it can't sign).
- Errors: `Command` if over 1 MB ("this is not a digital ID file (it is too large)") or unreadable; `WrongPassword`.
- Callers: `ui/AppViewModel.kt:1502` (`answerIdImport`: importing a picked ID), `ui/AppViewModel.kt:1533`
  (`createDigitalId`: reading the ID the `sign_id_create` tool just wrote). Both on `Dispatchers.IO`.

### `allow_font_dirs(dirs: Vec<String>)`
- Kotlin: `allowFontDirs(dirs: List<String>)`.
- Source: `engine/mobile/src/lib.rs:250-257` → `pdfcraft_fonts::runtime::allow_font_dirs`.
- Does: the only folders added text may load font files from. "Call at start-up."
- Caller: `engine/PhoneFonts.kt:29-32` with `/system/fonts`, `/product/fonts`, `/system_ext/fonts`, `/vendor/fonts`,
  `/data/fonts` and `filesDir/fonts`; called once from `ArtefactApplication.kt:21`.

### `engine_version() -> String`
- Kotlin: `engineVersion(): String`. Source: `engine/mobile/src/lib.rs:259-263` (`CARGO_PKG_VERSION`, now `0.14.0`).
- Caller: `ui/desk/SettingsScreen.kt:427` (version line, string `home_version`).

### `init_logging()`
- Kotlin: `initLogging()`. Source: `engine/mobile/src/lib.rs:265-270`. Android logger, level Info, tag `PdfCraft`. Safe to repeat.
- Caller: `engine/Engine.kt:68`.

---

## 2. `MobileSession` (UniFFI object, `engine/mobile/src/lib.rs:468-1090`)

Kotlin: `open class MobileSession : Disposable, AutoCloseable` (generated `artefact.kt:1994`). The app makes one,
in `Engine.open()` (`engine/Engine.kt:70`), and never closes it.

### 2.1 Lifecycle and documents

| Rust signature | Kotlin | Source | What it does | Errors | Kotlin callers |
|---|---|---|---|---|---|
| `new() -> Arc<Self>` (constructor) | `MobileSession()` | `lib.rs:586-598` | Empty session | none | `engine/Engine.kt:70` |
| `set_locale(tag: String)` | `setLocale(tag)` | `lib.rs:600-604` | Paper size region for formats without one (text, Markdown, HTML) | none | `engine/Engine.kt:70` with `Locale.getDefault().toLanguageTag()` |
| `open(path: String, password: Option<String>) -> Result<DocumentInfo>` | `open(path, password): DocumentInfo` | `lib.rs:606-626` | Opens PDF, Word (.docx .docm .dotx .dotm .doc .dot .odt .ott .rtf .txt .md), slides (.pptx family, .ppt) or sheets (.xlsx .xlsm .xltx .xltm .xlsb .xls .xlt .ods .csv .tsv), told apart by bytes (`office.rs:90-168`) | `Open` (relative path, unreadable, > 2 GB office file), `NeedsPassword`, `WrongPassword` | `ui/AppViewModel.kt:250` (`openFile`), `ui/AppViewModel.kt:2592` (`createFromText`, opens a temp `text.md`), `preview/QuickPreviewActivity.kt:175` |
| `close(doc: u64, discard_changes: bool) -> Result<()>` | `close(doc, discardChanges)` | `lib.rs:628-637` | Office: removes from map. PDF: `doc_close` tool, then drops its renderers and text layers. Unsaved edits refused unless `discard_changes` | `Command` | `ui/AppViewModel.kt:371` (`closeQuietly`, always `true`), `ui/AppViewModel.kt:2596` (`createFromText`) |
| `documents() -> Vec<u64>` | `documents()` | `lib.rs:639-646` | Ids of open PDFs then office docs | none | not called |
| `document(doc: u64) -> Result<DocumentInfo>` | `document(doc)` | `lib.rs:648-654` | Current state | `NoDocument` | `ui/AppViewModel.kt:426` (`refresh`, after every edit/save) |
| `release_memory()` | `releaseMemory()` | `lib.rs:1009-1017` | Drops idle renderers, text layers, office caches | none | `engine/Engine.kt:45` ← `ArtefactApplication.kt:35` |

Notes on closing (observed, not a documented contract):
- Quick Preview closes its document with the **tool** `doc_close`, not `close` (`preview/QuickPreviewActivity.kt:333-336`).
  For a PDF that skips the renderer/text cache cleanup in `close` (`lib.rs:634-635`). For an office document the tool
  fails (office ids are not in the Automation session) and the error is swallowed by `runCatching`, so the office
  document stays in the `office` map.
- Temporary PDFs opened with the `doc_open` tool (print copy, protect copy, scan, scan preview) are also closed with the
  `doc_close` tool (`ui/AppViewModel.kt:688`, `2302`, `2433`, `2751`).

### 2.2 Reading document structure

| Rust signature | Kotlin | Source | What it does | Errors | Kotlin callers |
|---|---|---|---|---|---|
| `slide_notes(doc, page: u32) -> Result<String>` | `slideNotes(doc, page)` | `lib.rs:656-660`; `slides.rs:105-108` | Speaker notes of a slide, trimmed; "" when none or not a deck | `NoDocument` (not an office doc) | `ui/viewer/ViewerSheets.kt:755` (`SlideNotesSheet`) |
| `outline(doc) -> Result<Vec<OutlineEntry>>` | `outline(doc)` | `lib.rs:662-672`, `1154-1170` | PDF bookmarks flattened in reading order, depth ≤ 32; Word: headings (`word.rs:273-277`); others empty | `NoDocument` | `ui/AppViewModel.kt:1011` ← `ui/viewer/ViewerSheets.kt:262` (`BookmarksSheet`) |
| `links(doc, page) -> Result<Vec<LinkInfo>>` | `links(doc, page)` | `lib.rs:734-763` | URI links and page links (with target `top` in view points when the destination is XYZ or FitH). Other link kinds are dropped. Office: web/mail links only (`office.rs:257-262`) | `NoDocument` | `ui/AppViewModel.kt:436` (`loadLinks`: every page, in one `command`) |
| `comments(doc) -> Result<Vec<CommentInfo>>` | `comments(doc)` | `lib.rs:765-795` | Every annotation except `Link`, `Widget`, `Popup`, page by page, replies included. Office: empty | `NoDocument` | `ui/AppViewModel.kt:434` (`loadLinks`), `ui/AppViewModel.kt:1015` ← `ui/viewer/CommentList.kt:130` (`CommentListScreen`) |
| `attachments(doc) -> Result<Vec<AttachmentInfo>>` | `attachments(doc)` | `lib.rs:797-814` | Embedded files (document-level and on comments). Office: empty | `NoDocument` | `ui/AppViewModel.kt:1013` ← `ui/viewer/ViewerSheets.kt:433` (`AttachmentsSheet`); `ui/AppViewModel.kt:1022` (`openAttachment`) |
| `save_attachment(doc, index: u32, path: String) -> Result<String>` | `saveAttachment(doc, index, path): String` | `lib.rs:816-828` | Writes embedded file `index` (order of `attachments`) to `path`; returns its name | `Command` (relative path, no such attachment, I/O) | `ui/AppViewModel.kt:1026` (`openAttachment`: into `cacheDir/attachments/<nanoTime>/`; a `.pdf` then opens in the viewer, anything else goes to `ACTION_VIEW` via FileProvider) |
| `save_sound(doc, page, index, path) -> Result<()>` | `saveSound(doc, page, index, path)` | `lib.rs:830-839` | Writes a voice comment's recording as WAV | `Command` | `ui/AppViewModel.kt:1183` (`voiceRecording`, to `cacheDir/voice-play.wav`) ← `ui/viewer/VoiceSheet.kt:221` (`VoiceCommentPlayer`) |
| `signer_certificate(doc, field: String) -> Result<Option<Vec<u8>>>` | `signerCertificate(doc, field): ByteArray?` | `lib.rs:841-848` | DER certificate of a signed signature field | `NoDocument` | `ui/AppViewModel.kt:1655` (`trustSigner`) |
| `widgets(doc) -> Result<Vec<WidgetInfo>>` | `widgets(doc)` | `lib.rs:850-899` | Every visible widget of every form field, with kind, rect, value, options, flags | `NoDocument` | `ui/AppViewModel.kt:433` (`loadLinks`) |

### 2.3 Rendering

#### `render_page(doc: u64, page: u32, scale: f32, tile: Option<TileRect>) -> Result<RenderedImage>`
- Kotlin: `renderPage(doc: ULong, page: UInt, scale: Float, tile: TileRect?): RenderedImage`.
- Source: `engine/mobile/src/lib.rs:674-707`.
- `scale` = device pixels per point. Must be finite and > 0, else `Render("the scale must be a positive number, not …")`.
  The engine caps the scale to stay within the renderer's size limits (`lib.rs:675-676`).
- `tile` = a sub-rectangle in device pixels at that scale; `None` = the whole page.
- PDFs render the `display` bytes with the document's password, `hide_comments` when the user hid comments, and
  **`hide_notes: true` always**: the app draws sticky notes itself as fixed-size icons (`lib.rs:686-692`).
- Office: Word `word.rs:212-225`; slides `slides.rs:148-160` (2 threads); sheets draw a simple grid picture, scale
  clamped 0.01..4, at most 2048 px per side (`sheets.rs:651-713`).
- Errors: `NoDocument`; `Render("page N is out of range: the document has M pages")`; `Render("page N could not be drawn: …")`.
- Kotlin callers:

| Caller | Purpose | Scale | Thread |
|---|---|---|---|
| `ui/viewer/PageImages.kt:122` | the viewer's pages and 512 px tiles | from `ViewerState.requests` (`ui/viewer/ViewerState.kt:289-341`) | `engine.renders` |
| `ui/AppViewModel.kt:1927` (`paperColor`) | colour just outside a paragraph (2×2 px tile at scale 1) | 1 | `eng.thumbnails` |
| `ui/AppViewModel.kt:2299` (`scanPreview`) | preview of a scan filter on a throwaway document | `900 / max(w,h)`, clamped 0.2..4 | `eng.renders` |
| `ui/AppViewModel.kt:2531` (`writeImages`) | export pages as images | 200/72 (200 dpi) | `eng.renders` |
| `ui/ToolScreens.kt:237` (`OutlinedFileCard`) | file card thumbnail in tool screens | `120 / max(w,h)` | `eng.thumbnails` |
| `ui/ToolScreens.kt:644` (`CropScreen`) | the page being cropped | `1200 / max(w,h)` | `eng.thumbnails` |
| `ui/viewer/CommentList.kt:309` (`CommentRow`) | snippet of the marked text, rendered 30 dp tall | `30.dp / rect height`, clamped 0.2..12, with a tile | `eng.thumbnails` |
| `ui/viewer/PagesScreen.kt:163` | page grid thumbnails | `300 / max(w,h)` | `eng.thumbnails` |
| `ui/viewer/PresentMode.kt:86` | full-screen slide | fit to screen | `eng.command` |

### 2.4 Running tools

| Rust signature | Kotlin | Source | What it does | Errors | Kotlin callers |
|---|---|---|---|---|---|
| `execute(name: String, args_json: String) -> Result<String>` | `execute(name, argsJson): String` | `lib.rs:709-718`, `491-494`, `1092-1100` | Runs tool `name` with JSON args (`""` = none). Returns the first JSON content as a string (`"null"` if none). PNG contents are dropped | `Command` (bad JSON: "`name`: the arguments are not valid JSON: …"; unknown tool; invalid args; tool failure) | only `engine/Engine.kt:41` (`Engine.tool`), used everywhere (section 4) |
| `tools() -> Vec<ToolInfo>` | `tools()` | `lib.rs:720-732` | The tool table with JSON schemas | none | not called |

### 2.5 Text layer (PDF, Word, slides; sheets have none)

All of these go through `page_text`, which extracts a page's text once per document version and caches it
(`engine/mobile/src/lib.rs:536-569`). For office documents the text layer is built from the engines' glyphs
(`office.rs:5-8`); sheets return an empty layer (`sheets.rs:715-718`).
Page out of range: `Command("page N is out of range: the document has M pages")` (`lib.rs:543-545`).

| Rust signature | Kotlin | Source | What it does | Kotlin callers |
|---|---|---|---|---|
| `word_at(doc, page, x, y, slop: f32) -> Result<Option<TextRange>>` | `wordAt(...)` | `lib.rs:1019-1031` | The word under the point, or the nearest within `slop` points; `None` if none | `ui/viewer/TextSelection.kt:35` (long-press select), `ui/AppViewModel.kt:796` (`readAloudAt`) |
| `nearest_glyph(doc, page, x, y) -> Result<Option<u32>>` | `nearestGlyph(...)` | `lib.rs:1033-1036` | Glyph index nearest a point (selection handles) | `ui/viewer/TextSelection.kt:58`, `82`; `ui/viewer/Tools.kt:302`, `322` (markup drag) |
| `glyph_count(doc, page) -> Result<u32>` | `glyphCount(...)` | `lib.rs:1038-1041` | 0 = no text (a scan without OCR) | `ui/AppViewModel.kt:581` (`whenSearchDone`: first 5 pages), `ui/AppViewModel.kt:1971` (`longPressPage`), `ui/viewer/TextSelection.kt:70`, `ui/viewer/Tools.kt:317` |
| `text_rects(doc, range: TextRange) -> Result<Vec<f32>>` | `textRects(...)` | `lib.rs:1043-1047` | One rectangle per line covering the range | `ui/viewer/TextSelection.kt:94`, `ui/viewer/Tools.kt:306`, `ui/viewer/ReadAloud.kt:287`, `301` |
| `glyph_rect(doc, page, index) -> Result<Vec<f32>>` | `glyphRect(...)` | `lib.rs:1049-1053` | One glyph's rect (empty if out of range) | `ui/viewer/TextSelection.kt:95-96` |
| `text_of(doc, range) -> Result<String>` | `textOf(...)` | `lib.rs:1055-1059` | Text with spaces and line breaks | `ui/viewer/TextSelection.kt:105` (copy, translate) |
| `reading_blocks(doc, page) -> Result<Vec<ReadingBlock>>` | `readingBlocks(...)` | `lib.rs:1061-1067`, `385-447` | Paragraphs in reading order for Read Aloud. New paragraph when the gap is over half a line, the line goes back up (new column), or the height changes by more than 30 % (`lib.rs:434`) | `ui/viewer/ReadAloud.kt:244` |
| `page_plain_text(doc, page) -> Result<String>` | `pagePlainText(...)` | `lib.rs:1069-1072` | All the page's text | `ui/AppViewModel.kt:2491` (export .txt), `ui/AppViewModel.kt:3828` (`reflowParagraphs`, Reading Mode), `ui/viewer/ReadAloud.kt:210` (word count) |
| `find_in_page(doc, page, query, case_sensitive, whole_words) -> Result<Vec<SearchHit>>` | `findInPage(...)` | `lib.rs:1074-1089` | Hits on one page with line rects and the line's text as context; blank query → empty | `ui/viewer/Search.kt:67` (page by page from the current page, wrapping) |

### 2.6 Office documents (Word, slides, sheets)

| Rust signature | Kotlin | Source | What it does | Errors | Kotlin callers |
|---|---|---|---|---|---|
| `export_office(doc, format: String, path: String) -> Result<()>` | `exportOffice(...)` | `lib.rs:901-907` | Writes the document as `format` (lower-cased) | `NoDocument`; `Command` (format refused: "a Word document can't be written as x: it can be …", I/O) | `ui/AppViewModel.kt:666` (print an office doc as PDF), `ui/AppViewModel.kt:2594` (`createFromText`), `ui/AppViewModel.kt:2866` (`exportOffice` ← Save as / Export PDF: `ui/sheets/SheetViewer.kt:1043`, `1081-1082`, `ui/viewer/PageMenu.kt:96`, `ui/viewer/QuickTools.kt:190`, `ui/viewer/ViewerSheets.kt:777`) |
| `export_formats(doc) -> Vec<String>` | `exportFormats(doc)` | `lib.rs:909-912`, `office.rs:213-220` | Word: pdf, docx, odt, rtf, html, md, txt. Slides: pdf, pptx. Sheets: pdf, xlsx, csv. PDF: empty | none | `ui/sheets/SheetViewer.kt:1079`, `ui/viewer/ViewerSheets.kt:771` (`SaveAsSheet`) |
| `save_office(doc, path) -> Result<()>` | `saveOffice(doc, path)` | `lib.rs:914-917` | Saves edits in the document's own format (Word `word.rs:264-271` keeps its password and clears `dirty`; sheets `sheets.rs:746`). Slides: "this document can't be edited yet, so there is nothing to save" (`office.rs:41-43`) | `NoDocument`, `Command` | `ui/AppViewModel.kt:399` (`save`, into the working copy) |

Slides are read-only: `read_only_reason = "Presentations open for viewing in this version"` (`engine/mobile/src/slides.rs:130`).
Word and sheets have no read-only reason (`word.rs:194`, `sheets.rs:631`).

#### Word editing

| Rust signature | Kotlin | Source | What it does | Kotlin callers |
|---|---|---|---|---|
| `word_command(doc, command: String, params_json: String) -> Result<String>` | `wordCommand(...)` | `lib.rs:932-945`, `word.rs:119-128` | Runs a WordCraft command; bumps the generation unless it only moves the caret or reads (`caret.*`, `select.*`, `format.state`, `list.get`: `word.rs:42-44`) | `ui/AppViewModel.kt:2804` (`text.insert` on commit), `2814` (`wordRun`), `2840-2841` (`caret.set` + `select.word`), `2851` (`format.state`) |
| `word_paragraph_at(doc, page, x, y) -> Result<Option<WordParagraph>>` | `wordParagraphAt(...)` | `lib.rs:947-951`, `word.rs:130-152` | Puts the caret at the point, selects the paragraph without its mark, returns its text and box | `ui/AppViewModel.kt:2826` (`wordTap`) |
| `word_caret(doc) -> Option<WordCaret>` | `wordCaret(doc)` | `lib.rs:953-956`, `word.rs:154-171` | Caret position and selection rects (5 numbers each: page, x0, y0, x1, y1) | `ui/AppViewModel.kt:2850` (`refreshWordCaret`) |

WordCraft commands the app sends (all via `vm.wordRun` except where noted):

| Command | Params | Caller |
|---|---|---|
| `edit.undo`, `edit.redo` | none | `ui/viewer/WordEdit.kt:152-153` |
| `format.bold`, `format.italic`, `format.underline` | none | `ui/viewer/WordEdit.kt:154-156` |
| `para.bullets`, `para.numbering` | none | `ui/viewer/WordEdit.kt:157-158` |
| `para.alignLeft`, `para.alignCenter`, `para.alignRight` | none | `ui/viewer/WordEdit.kt:159-161` |
| `para.style` | `{"style": "Heading1"}` | `ui/viewer/WordEdit.kt:162` |
| `para.normal` | none | `ui/viewer/WordEdit.kt:163` |
| `text.insert` | `{"text": …}` (replaces the selected paragraph text) | `ui/AppViewModel.kt:2804` |
| `caret.set` | `{"page", "x", "y"}` | `ui/AppViewModel.kt:2838-2840` |
| `select.word` | none | `ui/AppViewModel.kt:2841` |
| `format.state` | none; result read for `bold`, `italic`, `underline` | `ui/AppViewModel.kt:2851`, `ui/viewer/WordEdit.kt:154-156` |

#### Sheets (workbooks)

| Rust signature | Kotlin | Source | What it does | Kotlin callers (`ui/sheets/SheetViewer.kt`) |
|---|---|---|---|---|
| `sheets(doc) -> Result<Vec<SheetInfo>>` | `sheets(doc)` | `lib.rs:969-972` | Sheets in tab order | `:252` (`loadSheets`) |
| `sheet_axes(doc, sheet, row0, rows, col0, cols) -> Result<SheetAxes>` | `sheetAxes(...)` | `lib.rs:974-977` | Column widths and row heights in points (0 = hidden) | `:274` (`loadLayout`: rows = used + 40 ≤ 20 000, cols = used + 8 ≤ 2 000, `:268-269`) |
| `sheet_merges(doc, sheet) -> Result<Vec<CellSpan>>` | `sheetMerges(...)` | `lib.rs:999-1002` | Merged areas | `:277` |
| `sheet_cells(doc, sheet, row0, rows, col0, cols) -> Result<Vec<CellView>>` | `sheetCells(...)` | `lib.rs:979-982` | Non-empty cells of a window with their looks (≤ 20 000 cells, `sheets.rs:19`) | `:312` (`loadBlock`: blocks of 50 rows × 20 cols, `:131-132`) |
| `sheet_pictures(doc, sheet) -> Result<Vec<SheetPicture>>` | `sheetPictures(...)` | `lib.rs:984-987` | Floating pictures with encoded bytes | `:288` (decoded with `inSampleSize` so the long side ≤ 1600 px) |
| `sheet_charts(doc, sheet) -> Result<Vec<SheetChart>>` | `sheetCharts(...)` | `lib.rs:994-997` | Charts as GridCraft drawing steps (JSON `prims`) | `:296` (painted at 3×) |
| `sheet_input(doc, sheet, row, col) -> Result<String>` | `sheetInput(...)` | `lib.rs:964-967`, `sheets.rs:256-264` | Formula bar text: `=formula`, else the value as typed | `:694` |
| `sheet_set_cell(doc, sheet, row, col, input) -> Result<()>` | `sheetSetCell(...)` | `lib.rs:958-962` | `cell.set` with `{"input"}` | `:735` (`commit`) |
| `sheet_stats(doc, sheet, area: CellSpan) -> Result<SheetStats>` | `sheetStats(...)` | `lib.rs:989-992`, `sheets.rs:217-254` | filled, numbers, sum, min, max | `:703` (range selected, after 120 ms) |
| `sheet_find(doc, sheet, query, case_sensitive, limit) -> Result<Vec<CellSpan>>` | `sheetFind(...)` | `lib.rs:1004-1007`, `sheets.rs:562` | Cells showing `query`, reading order | `:714` (live, 180 ms debounce, limit 1000, case-insensitive), `:852` (Search key) |
| `sheet_command(doc, sheet, area, command, params_json) -> Result<String>` | `sheetCommand(...)` | `lib.rs:919-930`, `sheets.rs:204-216` | Activates the sheet, selects `area`, runs a GridCraft command | `:726` (`run`) |

Errors for all sheet calls: `NoDocument` when `doc` is not a workbook (`lib.rs:525-528`); `Command` from GridCraft.

GridCraft commands the app sends (`ui/sheets/SheetViewer.kt`): `edit.undo` (`:1048`, `:1051`), `edit.redo` (`:1049`, `:1052`),
`home.bold` (`:1053`), `home.italic` (`:1054`), `home.alignLeft` (`:1057`), `home.alignCenter` (`:1058`), `home.alignRight` (`:1059`),
`home.wrapText` (`:1060`), `home.percent` (`:1061`), `home.comma` (`:1062`), `home.insertRows` (`:1063`), `home.insertColumns` (`:1064`),
`edit.clearContents` (`:1065`), `home.fillColor` with `{"color": "#FFF2A8" | "#C9F2D0" | "#CFE3FF" | "#FFD3E0" | "none"}` (`:1088-1089`).
After each, the grid re-fetches (`grid.changed()`) and the document is refreshed (`:719-722`).

---

## 3. `PhotoEditor` (UniFFI object, `engine/mobile/src/photo.rs`)

Kotlin: `open class PhotoEditor : Disposable, AutoCloseable` (generated `artefact.kt:3135`).

| Rust signature | Kotlin | Source | What it does | Errors | Kotlin callers (`ui/notes/PhotoEditor.kt`) |
|---|---|---|---|---|---|
| `new() -> Arc<Self>` | `PhotoEditor()` | `photo.rs:58-62` | Empty | none | `:285` (one per picture, `remember(name)`) |
| `render(path, settings_json, max_side: u32) -> Result<RenderedImage>` | `render(...)` | `photo.rs:64-73` | Decodes the picture once at ≤ 2048 px (kept for the next call), develops it with LightCraft `DevelopSettings` JSON (empty = as shot), fits in `max_side` (16..2048) | `Open` (decode), `Command` ("the develop settings are not valid: …") | `:353`, `:365` (1280), `:370` (1536), `:377` (1280); all on `Dispatchers.Default` |
| `export_jpeg(path, settings_json, out_path, quality: u8) -> Result<()>` | `exportJpeg(...)` | `photo.rs:75-90` | Decodes full size, develops, writes JPEG (quality clamped 1..100) | `Open`, `Command` | `:468` (quality 92), `:472` (quality 100) |
| `release()` | `release()` | `photo.rs:92-95` | Drops the decoded picture | none | `:286` (`onDispose`, then `close()`) |

---

## 4. Records and enums

All are `uniffi::Record` / `uniffi::Enum` data classes in Kotlin.

### `PageInfo` (`engine/mobile/src/lib.rs:69-79`)
`width: f32`, `height: f32` (displayed size in points, after `/Rotate`), `label: String` (page label, else 1-based number),
`rotation: u16` (0, 90, 180, 270).

### `DocumentKind` (`lib.rs:81-92`)
`Pdf`, `Word`, `Slides`, `Sheets` (Kotlin `PDF`, `WORD`, `SLIDES`, `SHEETS`; used in `ui/OpenDocument.kt:81-87`).

### `DocumentInfo` (`lib.rs:94-134`, filled for PDFs by `document_info` at `lib.rs:1114-1152`)

| Field | Type | Meaning |
|---|---|---|
| `id` | u64 | document id |
| `kind` | DocumentKind | |
| `name`, `path` | String, Option<String> | file name, path |
| `pages` | Vec<PageInfo> | |
| `title`, `author`, `subject`, `keywords`, `creator`, `producer` | Option<String> | metadata |
| `pdf_version` | String | |
| `file_size` | u64 | bytes |
| `encrypted`, `tagged` | bool | |
| `read_only_reason` | Option<String> | why it can't be edited |
| `allows_printing`, `allows_copying`, `allows_annotation`, `allows_form_filling`, `allows_assembly` | bool | permissions |
| `dirty` | bool | unsaved edits |
| `undo`, `redo` | Option<String> | labels of what Undo/Redo would do |
| `fields` | u32 | form fields |
| `has_outline` | bool | |
| `attachments` | u32 | document-level attachments only (`lib.rs:1143-1147`) |
| `signed`, `comments_hidden` | bool | |
| `generation` | u64 | bumped by every change |

### `OutlineEntry` (`lib.rs:136-146`)
`title`, `level` (0 = top), `page: Option<u32>` (0-based), `children: u32`.

### `TileRect` (`lib.rs:148-155`)
`x`, `y`, `width`, `height` (u32 device pixels at the render scale).

### `RenderedImage` (`lib.rs:157-163`)
`width`, `height`, `rgba: Vec<u8>` (premultiplied RGBA8, row-major).

### `ToolInfo` (`lib.rs:165-174`)
`name`, `title`, `description`, `input_schema` (JSON schema string), `read_only`.

### `DigitalIdInfo` (`lib.rs:203-218`)
`name`, `issuer`, `email: Option`, `valid_from`, `valid_to` (i64 Unix seconds), `self_signed`, `sha256` (hex), `problem: Option<String>`.

### `TextRange` (`lib.rs:272-278`)
`page`, `start`, `end` (glyph indices, end exclusive).

### `ReadingBlock` (`lib.rs:280-287`)
`text`, `range: TextRange`, `glyph_of_char: Vec<u32>` (for each character of `text`, its glyph).

### `SearchHit` (`lib.rs:289-297`)
`range`, `rects` (flattened, one per line), `context` (the line's text).

### `LinkInfo` (`lib.rs:299-309`)
`rect` (x0,y0,x1,y1), `uri: Option` (web or mail), `page: Option<u32>` (0-based), `top: Option<f32>` (points from the page top).

### `CommentInfo` (`lib.rs:311-340`)
`page`, `index` (0-based; tools take them 1-based), `subtype` (PDF subtype), `kind` (display name), `author`, `contents`,
`modified` (raw PDF date), `rect`, `color: Option<u32>`, `name` (`/NM`), `reply_to`, `state`, `locked`, `fill_sign`,
`opacity` (0..1), `width: Option<f32>`.

### `WidgetInfo` (`lib.rs:342-366`)
`field` (full name for `form_fill`), `kind` (`text|checkbox|radio|button|combo|list|signature`), `page`, `rect`,
`export: Option` (check/radio value), `on`, `value: Option`, `options` (export, label pairs flattened), `read_only`,
`multiline`, `password`, `max_length: Option<u32>`, `editable`, `multi_select`.

### `AttachmentInfo` (`lib.rs:368-376`)
`name`, `description: Option`, `size: Option<u64>`, `on_page` (attached to a comment).

### Sheets records (`engine/mobile/src/sheets.rs`)

| Record | Fields | Lines |
|---|---|---|
| `SheetInfo` | `name`, `rows`, `cols` (used area from A1), `frozen_rows`, `frozen_cols`, `gridlines`, `hidden`, `tab_color: Option<u32>` | `sheets.rs:21-35` |
| `SheetAxes` | `col_widths: Vec<f32>`, `row_heights: Vec<f32>` (points; 0 hidden) | `sheets.rs:37-43` |
| `CellEdge` | `weight: u8` (0 none, 1 thin, 2 medium, 3 thick), `color: u32`, `line: u8` (0 solid, 1 dashed, 2 dotted, 3 double, 4 hair) | `sheets.rs:45-51` |
| `SheetPicture` | `x`, `y`, `width`, `height` (points from A1), `data` (PNG/JPEG bytes) | `sheets.rs:53-61` |
| `SheetChart` | `x`, `y`, `width`, `height`, `chart_width`, `chart_height`, `prims` (JSON drawing steps) | `sheets.rs:63-75` |
| `SheetStats` | `filled`, `numbers`, `sum`, `min`, `max` | `sheets.rs:97-105` |
| `CellView` | `row`, `col`, `text`, `fill: Option<u32>`, `ink`, `bold`, `italic`, `underline`, `strike`, `size` (pt), `align` (`l`/`c`/`r`), `valign` (`t`/`c`/`b`), `wrap`, `face` (0 sans, 1 serif, 2 mono), `indent`, `rotation` (-90..90; 255 stacked), `bar`, `bar_color`, `link: Option`, `left`/`top`/`right`/`bottom: CellEdge` | `sheets.rs:107-141` |
| `CellSpan` | `row0`, `col0`, `row1`, `col1` (inclusive) | `sheets.rs:143-150` |

### Word records (`engine/mobile/src/word.rs`)

| Record | Fields | Lines |
|---|---|---|
| `WordCaret` | `page`, `x`, `top`, `height`, `selection: Vec<f32>` (5 per rect: page, x0, y0, x1, y1) | `word.rs:19-28` |
| `WordParagraph` | `text`, `page`, `x0`, `y0`, `x1`, `y1` | `word.rs:30-39` |

### `MobileError` (`lib.rs:46-67`)
See [engine-overview.md](engine-overview.md) section 8.

---

## 5. Tools the app runs (45 of 180)

All go through `Engine.tool(name, args)` (`engine/Engine.kt:40-43`) or `AppViewModel.runTool(doc, name, args, onDone)`
(`ui/AppViewModel.kt:445-457`), which adds `"doc"`, runs the tool, calls `refresh(doc)`, then `onDone(result)`; a
`MobileException` goes to a snackbar via `tell(e.userMessage)`.
Pages below are 1-based (the Kotlin adds 1 to its 0-based pages).

### 5.1 Documents

| Tool | Args the app sends | Result the app reads | Call sites |
|---|---|---|---|
| `doc_open` | `path`, `password` | `doc` (id) | `ui/AppViewModel.kt:683` (`unlockedCopy`), `ui/AppViewModel.kt:2428` (`protect`) |
| `doc_close` | `doc`, `discard_changes: true` | none | `preview/QuickPreviewActivity.kt:335`, `ui/AppViewModel.kt:688`, `2302`, `2433`, `2751` |
| `doc_save` | `doc` (save into its own file, incremental); or `doc`, `path`, `full: true` (full rewrite to a new file) | none | `ui/AppViewModel.kt:399` (`save`), `717` (`copyTo`); `686` (`unlockedCopy`), `2431` (`protect`), `2733` (`saveScan`) |
| `doc_info` | `doc` | `pages[].width`, `pages[].height` | `ui/AppViewModel.kt:2292` (`scanPreview`), `2714` (`saveScan`) |
| `doc_set_info` | `doc`, `key: "Title"`, `value` | none | `ui/AppViewModel.kt:2731` (`saveScan`) |
| `doc_create` | `from: "images"`, `paths`, `name` (`"Preview"` / `"Scan"`) | `doc` | `ui/AppViewModel.kt:2290` (`scanPreview`), `2709` (`saveScan`) |
| `doc_create_multiple` | `paths`, `out`, `mode: "combine"` | none | `ui/AppViewModel.kt:2573` (`createFrom`, ≤ `MAX_CREATE_FILES` = 12 files) |
| `doc_combine` | `paths`, `out` | none | `ui/AppViewModel.kt:2415` (`combine`) |
| `doc_optimize` | `doc`, `path`, `color` and `gray` = `{downsample: true, ppi, above_ppi, compression: "jpeg", quality}`, `discard_thumbnails: true`, `remove_unreferenced_dests: true`; level 0 → (72, 108, 40), 1 → (150, 225, 60), 2 → (300, 450, 80) | none (output size compared to `fileSize`) | `ui/AppViewModel.kt:2389-2410` (`compress`) |
| `doc_protect` | `doc`, `open_password` | none | `ui/AppViewModel.kt:2430` (`protect`, on a temporary copy) |
| `doc_unprotect` | `doc` | none | `ui/AppViewModel.kt:685` (`unlockedCopy`: print an encrypted doc, Remove password) |
| `doc_export_office` | `doc`, `path` (format from the extension: docx, rtf, xlsx, pptx, html) | none | `ui/AppViewModel.kt:2495` (`exportDocument`) |

### 5.2 Pages

| Tool | Args | Call sites |
|---|---|---|
| `page_rotate` | `pages`, `degrees: -90 \| 90` | `ui/viewer/PagesScreen.kt:262-263` |
| `page_delete` | `pages` | `ui/viewer/PagesScreen.kt:259` |
| `page_move` | `pages: [from+1]`, `to` (positions count before the move: dropping after a later page uses `to + 2`) | `ui/viewer/PagesScreen.kt:189-191` |
| `page_insert_blank` | `at` | `ui/viewer/PagesScreen.kt:306` |
| `page_insert_file` | `path`, `at` | `ui/AppViewModel.kt:2331` (insert from file), `2742` (insert a scan) |
| `page_extract` | `doc`, `pages`, `out` | `ui/AppViewModel.kt:2612` (`extractPages`) |
| `page_set_box` | `rect`, optional `pages: [page+1]` (all pages when absent) | `ui/AppViewModel.kt:2477-2485` (`crop`) |
| `page_add_text` | `page`, `text`, `at: [x, y]`, `size: 12.0`, `font: "helvetica"`, `fonts` (phone fonts, see `engine/PhoneFonts.kt:46-74`) | `ui/AppViewModel.kt:2003` (`postAddText`) |
| `page_add_image` | `doc`, `page`, `path`, optional `rect` (centred on the tap, a third of the page wide, at most half its height) | `ui/AppViewModel.kt:2069-2086` (`addImage`) |
| `page_images` | `doc`, `page` → reads `images[].image`, `rect`, `visible_rect` | `ui/AppViewModel.kt:1941` (`imageUnder`) |
| `image_edit` | `page`, `image`, `action: "move"` + `rect` / `"rotate"` + `quarters` / `"delete"` | `ui/AppViewModel.kt:1979`, `1983`, `1991` |
| `page_enhance_camera` | `doc`, `page`, `corners` (8 numbers in points), `mode` (`original` / `colour` / `greyscale` / `bw`), `level` (0 / 50 / 40 / 85 / 60, `ui/ToolScreens.kt:790-796`) | `ui/AppViewModel.kt:2296`, `2721` |
| `photo_find_document` | `path` → reads `found`, `corners` (8) | `ui/AppViewModel.kt:2675` (`onScanPhoto`) |

### 5.3 Text editing (Edit PDF)

| Tool | Args | Result read | Call sites |
|---|---|---|---|
| `text_paragraphs` | `doc`, `page` | `paragraphs[]`: `paragraph`, `edit_text`, `text`, `rect`, `font`, `size`, `bold`, `italic`, `color`, `runs[].range/bold/italic`, `editor_text` | `ui/AppViewModel.kt:1704` (`loadParagraphs`), parsing at `1705-1720`, `1807-1830` |
| `text_edit` | `page`, `paragraph`, plus one of: `text` (`""` deletes), style keys, `ranges` (`[{range: [byteStart, byteEnd], font, bold, italic}]`), `dx`/`dy` (move; dy sent negated), `width` (+ optional `dx`) | none | `ui/AppViewModel.kt:1775`, `1787`, `1793`, `1901`, `1906`, `1912`, `1918` |

### 5.4 Comments and Fill & Sign

| Tool | Args | Call sites |
|---|---|---|
| `comment_add` | markup: `page`, `type: highlight \| underline \| strikeout`, `quads`, `color`, `opacity`, `author`, `contents` (`ui/AppViewModel.kt:1054-1063`); note: `type: "note"`, `at`, `contents`, `color`, `author` (`1077`); text box: `type: "textbox"`, `rect`, `contents`, `color`, `font_size`, `author`, `fonts` (`1102`); voice: `type: "sound"`, `at`, `path` (WAV), `color`, `author` (`1170`); ink: `type: "ink"`, `strokes`, `color`, `opacity`, `width`, `author` (`ui/viewer/Tools.kt:193`); Fill & Sign box as one ink stroke, width 1.5 (`ui/AppViewModel.kt:1331`) | as listed |
| `comment_reply` | `page`, `index`, `text`, `author` | `ui/AppViewModel.kt:1190` |
| `comment_edit` | `page`, `index`, plus `color` / style keys (opacity, width) / `contents` / `move: [dx, dy]` / `rect` | `ui/AppViewModel.kt:3767`, `3772`, `3776`, `3780`, `3785`, `3790`, `3796`, `3817` |
| `comment_delete` | `page`, `index` | `ui/AppViewModel.kt:3763` |
| `fill_sign_add` | `page`, `type` (`text`, `cross`, `check`, `dot`, `line`, `signature`, `initials`; `ui/viewer/FillSign.kt:71-80`), `at`, `author`, plus `text` or `path` (signature PNG) | `ui/AppViewModel.kt:1346`, `1385` |

### 5.5 Forms and scripts

| Tool | Args | Result read | Call sites |
|---|---|---|---|
| `form_fill` | `doc`, `values: {field: value}` (bool for check boxes, export value for radios, text) | `error`, `alerts[]`, `requests[]` (`page`, `url`, `print`, `submit`) | `ui/AppViewModel.kt:2161`; output handling `2188-2203` |
| `form_reset` | optional `fields` | none | `ui/AppViewModel.kt:2147` |
| `form_actions` | `doc`, `field` | `actions[]`: `trigger`, `reset`, `url`, `page`, `submit`, `javascript` | `ui/AppViewModel.kt:2140` |
| `js_run` | `field`, `script` | as `form_fill` | `ui/AppViewModel.kt:2152` |
| `form_detect_fields` | none | `fields[]` (count) | `ui/AppViewModel.kt:2463` |

### 5.6 Signatures

| Tool | Args | Result read | Call sites |
|---|---|---|---|
| `sign_list` | `doc` | `signatures[]`: `field`, `signed`, `page`, `rect`, `certify`, `certificate{...self_signed...}` (parsed by `ui/viewer/DigitalSign.kt` `parseSignatures`) | `ui/AppViewModel.kt:1614` |
| `sign_id_create` | `name`, `email`, `organization`, `password`, `path` | none | `ui/AppViewModel.kt:1529` |
| `sign_document` | `doc`, `id` (p12 path), `password`, `out` (= working file), `reason`, `location`, `field` or `page` + `rect`, optional `graphic: {text}` / `{image}` | none | `ui/AppViewModel.kt:1583` |
| `sign_trust` | `clear: true`, `paths` (trusted `.cer` files) | none | `ui/AppViewModel.kt:1679` |

### 5.7 OCR

| Tool | Args | Result read | Call sites |
|---|---|---|---|
| `ocr_status` | none | `available` | `ui/AppViewModel.kt:1277`, `2725` |
| `ocr_recognize` | `doc` | `pages[]` (a page with `skipped` was not recognised) | `ui/AppViewModel.kt:1284`, `2727` |

Before both, `Engine.prepareOcrModels` copies the models and sets `PDFCRAFT_MODELS` (`engine/Engine.kt:51-64`),
which the OCR crate reads first (`engine/crates/ocr/src/lib.rs:57-66`).

### 5.8 Undo

| Tool | Call sites |
|---|---|
| `edit_undo` | `ui/AppViewModel.kt:462` (`undo`; snackbar `msg_undone` with the label from `DocumentInfo.undo`) |
| `edit_redo` | `ui/AppViewModel.kt:468` (`redo`) |

---

## 6. The full tool catalogue

Every tool in `engine/crates/automation/src/tools.rs` (`tools()` at `tools.rs:120`), in table order. "Read-only" and
"Destructive" are the table's `.ro()` / `.destructive()` flags. Each tool's JSON schema and long description are in
`tools.rs` at the line given; `MobileSession.tools()` returns them at run time. "App call sites" lists the Kotlin
lines whose string literal names the tool.

| Tool | Title | Defined at | Read-only | Destructive | App call sites |
|---|---|---|---|---|---|
| `doc_batch` | Process files and folders | `engine/crates/automation/src/tools.rs:124` | no | no | not called |
| `attachment_add` | Attach a file | `engine/crates/automation/src/tools.rs:135` | no | no | not called |
| `attachment_delete` | Delete an attachment | `engine/crates/automation/src/tools.rs:138` | no | yes | not called |
| `doc_open` | Open a PDF | `engine/crates/automation/src/tools.rs:141` | no | no | `ui/AppViewModel.kt:683`, `ui/AppViewModel.kt:2428` |
| `doc_list` | List open documents | `engine/crates/automation/src/tools.rs:144` | yes | no | not called |
| `doc_info` | Inspect a document | `engine/crates/automation/src/tools.rs:145` | yes | no | `ui/AppViewModel.kt:2292`, `ui/AppViewModel.kt:2714` |
| `doc_close` | Close a document | `engine/crates/automation/src/tools.rs:149` | no | no | `preview/QuickPreviewActivity.kt:335`, `ui/AppViewModel.kt:688`, `ui/AppViewModel.kt:2302`, `ui/AppViewModel.kt:2433`, `ui/AppViewModel.kt:2751` |
| `doc_save` | Save a document | `engine/crates/automation/src/tools.rs:152` | no | yes | `ui/AppViewModel.kt:399`, `ui/AppViewModel.kt:686`, `ui/AppViewModel.kt:717`, `ui/AppViewModel.kt:2431`, `ui/AppViewModel.kt:2733` |
| `doc_set_info` | Set document metadata | `engine/crates/automation/src/tools.rs:168` | no | no | `ui/AppViewModel.kt:2731` |
| `page_render` | Render a page | `engine/crates/automation/src/tools.rs:170` | yes | no | not called |
| `object_list` | List editable objects | `engine/crates/automation/src/tools.rs:176` | yes | no | not called |
| `object_move` | Move objects together | `engine/crates/automation/src/tools.rs:178` | no | no | not called |
| `text_word_count` | Word count | `engine/crates/automation/src/tools.rs:184` | yes | no | not called |
| `text_extract` | Extract text | `engine/crates/automation/src/tools.rs:190` | yes | no | not called |
| `text_find` | Find text | `engine/crates/automation/src/tools.rs:200` | yes | no | not called |
| `page_rotate` | Rotate pages | `engine/crates/automation/src/tools.rs:206` | no | no | `ui/viewer/PagesScreen.kt:262`, `ui/viewer/PagesScreen.kt:263` |
| `page_enhance_camera` | Enhance camera image | `engine/crates/automation/src/tools.rs:216` | no | no | `ui/AppViewModel.kt:2296`, `ui/AppViewModel.kt:2721` |
| `photo_find_document` | Find a document in a photo | `engine/crates/automation/src/tools.rs:228` | yes | no | `ui/AppViewModel.kt:2675` |
| `page_delete` | Delete pages | `engine/crates/automation/src/tools.rs:231` | no | yes | `ui/viewer/PagesScreen.kt:259` |
| `page_move` | Move pages | `engine/crates/automation/src/tools.rs:235` | no | no | `ui/viewer/PagesScreen.kt:191` |
| `page_reverse` | Reverse pages | `engine/crates/automation/src/tools.rs:239` | no | no | not called |
| `page_insert_blank` | Insert a blank page | `engine/crates/automation/src/tools.rs:242` | no | no | `ui/viewer/PagesScreen.kt:306` |
| `page_insert_file` | Insert pages from a file | `engine/crates/automation/src/tools.rs:248` | no | no | `ui/AppViewModel.kt:2331`, `ui/AppViewModel.kt:2742` |
| `page_extract` | Extract pages | `engine/crates/automation/src/tools.rs:251` | no | no | `ui/AppViewModel.kt:2612` |
| `doc_combine` | Combine files | `engine/crates/automation/src/tools.rs:257` | no | no | `ui/AppViewModel.kt:2415` |
| `doc_create_multiple` | Create PDF from multiple files | `engine/crates/automation/src/tools.rs:271` | no | no | `ui/AppViewModel.kt:2573` |
| `doc_split` | Split a document | `engine/crates/automation/src/tools.rs:284` | no | no | not called |
| `bookmark_list` | List bookmarks | `engine/crates/automation/src/tools.rs:290` | yes | no | not called |
| `bookmark_add` | Add a bookmark | `engine/crates/automation/src/tools.rs:304` | no | no | not called |
| `bookmark_rename` | Rename a bookmark | `engine/crates/automation/src/tools.rs:321` | no | no | not called |
| `bookmark_delete` | Delete a bookmark | `engine/crates/automation/src/tools.rs:323` | no | yes | not called |
| `bookmark_move` | Move a bookmark | `engine/crates/automation/src/tools.rs:326` | no | no | not called |
| `bookmark_set_page` | Set a bookmark's page | `engine/crates/automation/src/tools.rs:330` | no | no | not called |
| `bookmark_set_style` | Set a bookmark's style and colour | `engine/crates/automation/src/tools.rs:332` | no | no | not called |
| `bookmark_from_structure` | New bookmarks from structure | `engine/crates/automation/src/tools.rs:347` | no | no | not called |
| `page_number` | Number pages | `engine/crates/automation/src/tools.rs:353` | no | no | not called |
| `form_fields` | List form fields | `engine/crates/automation/src/tools.rs:364` | yes | no | not called |
| `form_fill` | Fill in form fields | `engine/crates/automation/src/tools.rs:367` | no | no | `ui/AppViewModel.kt:2161` |
| `form_reset` | Clear form | `engine/crates/automation/src/tools.rs:373` | no | yes | `ui/AppViewModel.kt:2147` |
| `form_add_field` | Prepare form: add a field | `engine/crates/automation/src/tools.rs:376` | no | no | not called |
| `form_add_field_table` | Prepare form: add a table of text fields | `engine/crates/automation/src/tools.rs:398` | no | no | not called |
| `stamp_custom` | Add a custom stamp | `engine/crates/automation/src/tools.rs:419` | no | no | not called |
| `form_set_image` | Set an image field's picture | `engine/crates/automation/src/tools.rs:434` | no | no | not called |
| `form_set_props` | Field properties | `engine/crates/automation/src/tools.rs:436` | no | no | not called |
| `form_tab_order` | Set the tab order | `engine/crates/automation/src/tools.rs:470` | no | no | not called |
| `form_calculation_order` | Read or set the calculation order | `engine/crates/automation/src/tools.rs:475` | no | no | not called |
| `doc_export_data` | Export comments or form data | `engine/crates/automation/src/tools.rs:481` | no | yes | not called |
| `doc_import_data` | Import comments or form data | `engine/crates/automation/src/tools.rs:484` | no | no | not called |
| `form_delete_field` | Delete a field | `engine/crates/automation/src/tools.rs:486` | no | yes | not called |
| `redact_mark` | Mark for redaction | `engine/crates/automation/src/tools.rs:489` | no | no | not called |
| `redact_apply` | Apply redactions | `engine/crates/automation/src/tools.rs:514` | no | yes | not called |
| `redact_clear` | Remove redaction marks | `engine/crates/automation/src/tools.rs:521` | no | yes | not called |
| `doc_hidden_info` | Find hidden information | `engine/crates/automation/src/tools.rs:524` | yes | no | not called |
| `doc_remove_hidden` | Remove hidden information / Sanitize | `engine/crates/automation/src/tools.rs:531` | no | yes | not called |
| `doc_audit_redactions` | Audit faux redactions | `engine/crates/automation/src/tools.rs:544` | yes | no | not called |
| `printers` | List printers | `engine/crates/automation/src/tools.rs:551` | yes | no | not called |
| `printer_options` | List printer options | `engine/crates/automation/src/tools.rs:552` | yes | no | not called |
| `doc_print` | Print | `engine/crates/automation/src/tools.rs:555` | no | no | not called |
| `content_list` | List added content | `engine/crates/automation/src/tools.rs:591` | yes | no | not called |
| `page_add_text` | Add text to a page | `engine/crates/automation/src/tools.rs:594` | no | no | `ui/AppViewModel.kt:2003` |
| `page_add_image` | Add an image to a page | `engine/crates/automation/src/tools.rs:615` | no | no | `ui/AppViewModel.kt:2086` |
| `content_update` | Edit added content | `engine/crates/automation/src/tools.rs:625` | no | no | not called |
| `content_copy` | Copy and paste added content | `engine/crates/automation/src/tools.rs:642` | no | no | not called |
| `content_delete` | Delete added content | `engine/crates/automation/src/tools.rs:656` | no | yes | not called |
| `link_list` | List links | `engine/crates/automation/src/tools.rs:659` | yes | no | not called |
| `link_open` | Open a linked PDF | `engine/crates/automation/src/tools.rs:662` | no | no | not called |
| `link_add` | Add a link | `engine/crates/automation/src/tools.rs:667` | no | no | not called |
| `link_edit` | Edit a link | `engine/crates/automation/src/tools.rs:677` | no | no | not called |
| `link_delete` | Delete a link | `engine/crates/automation/src/tools.rs:687` | no | yes | not called |
| `links_from_urls` | Create links from URLs | `engine/crates/automation/src/tools.rs:690` | no | no | not called |
| `links_remove` | Remove all links | `engine/crates/automation/src/tools.rs:693` | no | yes | not called |
| `measure_distance` | Measure distance | `engine/crates/automation/src/tools.rs:697` | no | no | not called |
| `measure_perimeter` | Measure perimeter | `engine/crates/automation/src/tools.rs:699` | no | no | not called |
| `measure_area` | Measure area | `engine/crates/automation/src/tools.rs:701` | no | no | not called |
| `measure_info` | Read a measurement | `engine/crates/automation/src/tools.rs:703` | yes | no | not called |
| `measure_list` | List measurements | `engine/crates/automation/src/tools.rs:705` | yes | no | not called |
| `measure_scale` | Set or read a measurement scale | `engine/crates/automation/src/tools.rs:707` | no | no | not called |
| `measure_snap` | Snap a measurement vertex | `engine/crates/automation/src/tools.rs:709` | yes | no | not called |
| `measure_export` | Export measurements as CSV | `engine/crates/automation/src/tools.rs:711` | no | no | not called |
| `comment_list` | List comments | `engine/crates/automation/src/tools.rs:713` | yes | no | not called |
| `comment_add` | Add a comment | `engine/crates/automation/src/tools.rs:716` | no | no | `ui/AppViewModel.kt:1057`, `ui/AppViewModel.kt:1077`, `ui/AppViewModel.kt:1102`, `ui/AppViewModel.kt:1170`, `ui/AppViewModel.kt:1331`, `ui/viewer/Tools.kt:193` |
| `comment_reply` | Reply to a comment | `engine/crates/automation/src/tools.rs:755` | no | no | `ui/AppViewModel.kt:1190` |
| `comment_set_status` | Set a comment's status | `engine/crates/automation/src/tools.rs:759` | no | no | not called |
| `sign_list` | List and validate signatures | `engine/crates/automation/src/tools.rs:763` | yes | no | `ui/AppViewModel.kt:1614` |
| `sign_id_create` | Create a digital ID | `engine/crates/automation/src/tools.rs:766` | no | no | `ui/AppViewModel.kt:1529`, `ui/AppViewModel.kt:1538` |
| `sign_windows_ids` | List Windows store digital IDs | `engine/crates/automation/src/tools.rs:780` | yes | no | not called |
| `sign_keychain_ids` | List Keychain digital IDs | `engine/crates/automation/src/tools.rs:784` | yes | no | not called |
| `sign_document` | Sign a document | `engine/crates/automation/src/tools.rs:788` | no | no | `ui/AppViewModel.kt:1583`, `ui/AppViewModel.kt:1596` |
| `sign_trust` | Trust certificates | `engine/crates/automation/src/tools.rs:842` | no | no | `ui/AppViewModel.kt:1679` |
| `comment_mark` | Mark a comment with a checkmark | `engine/crates/automation/src/tools.rs:846` | no | no | not called |
| `comment_lock` | Lock a comment | `engine/crates/automation/src/tools.rs:850` | no | no | not called |
| `layer_set` | Show or hide a layer | `engine/crates/automation/src/tools.rs:854` | no | no | not called |
| `comments_hide` | Hide all comments | `engine/crates/automation/src/tools.rs:859` | no | no | not called |
| `view_reading_colors` | Set reading colours | `engine/crates/automation/src/tools.rs:862` | no | no | not called |
| `comments_summarize` | Summarize comments | `engine/crates/automation/src/tools.rs:875` | no | no | not called |
| `comment_edit` | Edit a comment | `engine/crates/automation/src/tools.rs:881` | no | no | `ui/AppViewModel.kt:3767`, `ui/AppViewModel.kt:3772`, `ui/AppViewModel.kt:3776`, `ui/AppViewModel.kt:3780`, `ui/AppViewModel.kt:3785`, `ui/AppViewModel.kt:3790`, `ui/AppViewModel.kt:3796`, `ui/AppViewModel.kt:3817` |
| `comment_image_preview` | Preview image signature layers | `engine/crates/automation/src/tools.rs:895` | yes | no | not called |
| `comment_delete` | Delete a comment | `engine/crates/automation/src/tools.rs:897` | no | yes | `ui/AppViewModel.kt:3763` |
| `doc_protect` | Protect with passwords | `engine/crates/automation/src/tools.rs:898` | no | no | `ui/AppViewModel.kt:2430` |
| `doc_unprotect` | Remove security | `engine/crates/automation/src/tools.rs:918` | no | yes | `ui/AppViewModel.kt:685` |
| `page_replace` | Replace pages | `engine/crates/automation/src/tools.rs:922` | no | no | not called |
| `page_duplicate` | Duplicate pages | `engine/crates/automation/src/tools.rs:925` | no | no | not called |
| `page_transition_set` | Set page transitions | `engine/crates/automation/src/tools.rs:928` | no | no | not called |
| `page_set_box` | Set page boxes / crop | `engine/crates/automation/src/tools.rs:948` | no | no | `ui/AppViewModel.kt:2480` |
| `doc_header_footer` | Add header and footer | `engine/crates/automation/src/tools.rs:964` | no | no | not called |
| `doc_watermark` | Add watermark | `engine/crates/automation/src/tools.rs:986` | no | no | not called |
| `doc_background` | Add background | `engine/crates/automation/src/tools.rs:1007` | no | no | not called |
| `doc_remove_marks` | Remove header & footer, watermark or background | `engine/crates/automation/src/tools.rs:1013` | no | yes | not called |
| `doc_export_images` | Export pages as images | `engine/crates/automation/src/tools.rs:1016` | no | no | not called |
| `accessibility_autotag_preview` | Preview automatic tags | `engine/crates/automation/src/tools.rs:1029` | yes | no | not called |
| `accessibility_autotag_apply` | Automatically tag text-only PDF | `engine/crates/automation/src/tools.rs:1032` | no | no | not called |
| `accessibility_autotag_form_fields` | Tag form fields | `engine/crates/automation/src/tools.rs:1034` | no | no | not called |
| `accessibility_check` | Check for accessibility | `engine/crates/automation/src/tools.rs:1037` | yes | no | not called |
| `accessibility_find_untagged` | Find untagged content | `engine/crates/automation/src/tools.rs:1050` | yes | no | not called |
| `accessibility_report` | Accessibility report | `engine/crates/automation/src/tools.rs:1054` | no | yes | not called |
| `accessibility_review_record` | Accessibility review record | `engine/crates/automation/src/tools.rs:1068` | no | yes | not called |
| `accessibility_review_save` | Save accessibility review decisions | `engine/crates/automation/src/tools.rs:1079` | no | yes | not called |
| `accessibility_review_load` | Open accessibility review decisions | `engine/crates/automation/src/tools.rs:1082` | yes | no | not called |
| `accessibility_review_html` | Accessibility review summary | `engine/crates/automation/src/tools.rs:1085` | no | yes | not called |
| `accessibility_fix` | Fix an accessibility problem | `engine/crates/automation/src/tools.rs:1096` | no | no | not called |
| `accessibility_figures` | List figures | `engine/crates/automation/src/tools.rs:1098` | yes | no | not called |
| `accessibility_set_alt` | Set alternate text | `engine/crates/automation/src/tools.rs:1102` | no | no | not called |
| `accessibility_tags` | List structure tags | `engine/crates/automation/src/tools.rs:1105` | yes | no | not called |
| `accessibility_tag_content` | List tag content | `engine/crates/automation/src/tools.rs:1119` | yes | no | not called |
| `accessibility_set_tag_property` | Edit tag property | `engine/crates/automation/src/tools.rs:1123` | no | no | not called |
| `accessibility_mark_tag_artifact` | Mark tag content as artifact | `engine/crates/automation/src/tools.rs:1130` | no | no | not called |
| `accessibility_move_tag` | Move structure tag | `engine/crates/automation/src/tools.rs:1135` | no | no | not called |
| `form_merge_data` | Merge data files into spreadsheet | `engine/crates/automation/src/tools.rs:1143` | no | no | not called |
| `js_run` | Run JavaScript | `engine/crates/automation/src/tools.rs:1146` | no | no | `ui/AppViewModel.kt:2152` |
| `js_document_scripts` | Document JavaScripts | `engine/crates/automation/src/tools.rs:1152` | yes | no | not called |
| `js_set_document_script` | Edit a document JavaScript | `engine/crates/automation/src/tools.rs:1156` | no | no | not called |
| `form_set_script` | Set a field's JavaScript | `engine/crates/automation/src/tools.rs:1159` | no | no | not called |
| `doc_export_office` | Export to Word, Excel, PowerPoint, HTML or RTF | `engine/crates/automation/src/tools.rs:1165` | no | no | `ui/AppViewModel.kt:2495` |
| `pdfa_verify` | Verify PDF/A | `engine/crates/automation/src/tools.rs:1168` | yes | no | not called |
| `print_readiness` | Print readiness | `engine/crates/automation/src/tools.rs:1172` | yes | no | not called |
| `pdfa_convert` | Save as PDF/A | `engine/crates/automation/src/tools.rs:1175` | no | no | not called |
| `standards_remove_id` | Remove PDF/A or PDF/X identification | `engine/crates/automation/src/tools.rs:1178` | no | no | not called |
| `action_list` | List actions | `engine/crates/automation/src/tools.rs:1180` | yes | no | not called |
| `action_run` | Run an action | `engine/crates/automation/src/tools.rs:1184` | no | no | not called |
| `doc_compare` | Compare files | `engine/crates/automation/src/tools.rs:1195` | yes | no | not called |
| `doc_compare_report` | Compare report | `engine/crates/automation/src/tools.rs:1199` | no | no | not called |
| `doc_compare_mark` | Mark differences as comments | `engine/crates/automation/src/tools.rs:1202` | no | no | not called |
| `form_detect_fields` | Detect form fields | `engine/crates/automation/src/tools.rs:1205` | no | no | `ui/AppViewModel.kt:2463` |
| `form_actions` | Field actions | `engine/crates/automation/src/tools.rs:1208` | yes | no | `ui/AppViewModel.kt:2140` |
| `form_set_actions` | Set field actions | `engine/crates/automation/src/tools.rs:1212` | no | no | not called |
| `js_enabled` | JavaScript on or off | `engine/crates/automation/src/tools.rs:1222` | no | no | not called |
| `ocr_recognize` | Recognize text (OCR) | `engine/crates/automation/src/tools.rs:1224` | no | no | `ui/AppViewModel.kt:1284`, `ui/AppViewModel.kt:2727` |
| `ocr_recognize_files` | Recognize text in multiple files | `engine/crates/automation/src/tools.rs:1236` | no | no | not called |
| `ocr_status` | OCR status | `engine/crates/automation/src/tools.rs:1248` | yes | no | `ui/AppViewModel.kt:1277`, `ui/AppViewModel.kt:2725` |
| `doc_export_all_images` | Export all images | `engine/crates/automation/src/tools.rs:1252` | no | no | not called |
| `doc_export_text` | Export text | `engine/crates/automation/src/tools.rs:1263` | no | no | not called |
| `fill_sign_add` | Fill & Sign: type text or place a mark | `engine/crates/automation/src/tools.rs:1266` | no | no | `ui/AppViewModel.kt:1346`, `ui/AppViewModel.kt:1385` |
| `fill_sign_date_format` | Date format for Fill & Sign | `engine/crates/automation/src/tools.rs:1289` | no | no | not called |
| `doc_create` | Create a PDF | `engine/crates/automation/src/tools.rs:1291` | no | no | `ui/AppViewModel.kt:2290`, `ui/AppViewModel.kt:2709` |
| `doc_reduce` | Reduce file size | `engine/crates/automation/src/tools.rs:1310` | no | no | not called |
| `doc_initial_view` | Initial view | `engine/crates/automation/src/tools.rs:1313` | no | no | not called |
| `doc_audit_space` | Audit space usage | `engine/crates/automation/src/tools.rs:1332` | yes | no | not called |
| `text_lines` | List text lines | `engine/crates/automation/src/tools.rs:1336` | yes | no | not called |
| `image_hit` | Hit test page artwork | `engine/crates/automation/src/tools.rs:1340` | yes | no | not called |
| `page_images` | List page images | `engine/crates/automation/src/tools.rs:1344` | yes | no | `ui/AppViewModel.kt:1941` |
| `image_edit` | Edit an image | `engine/crates/automation/src/tools.rs:1348` | no | no | `ui/AppViewModel.kt:1979`, `ui/AppViewModel.kt:1983`, `ui/AppViewModel.kt:1991` |
| `image_save` | Save image as | `engine/crates/automation/src/tools.rs:1363` | no | yes | not called |
| `text_font_files` | List installed document fonts | `engine/crates/automation/src/tools.rs:1367` | yes | no | not called |
| `text_font_import` | Load document font | `engine/crates/automation/src/tools.rs:1370` | no | no | not called |
| `text_fonts` | List document fonts | `engine/crates/automation/src/tools.rs:1373` | yes | no | not called |
| `text_paragraphs` | List paragraphs | `engine/crates/automation/src/tools.rs:1376` | yes | no | `ui/AppViewModel.kt:1704` |
| `text_edit_layout` | Measure text draft | `engine/crates/automation/src/tools.rs:1380` | yes | no | not called |
| `text_edit` | Edit text | `engine/crates/automation/src/tools.rs:1384` | no | no | `ui/AppViewModel.kt:1775`, `ui/AppViewModel.kt:1787`, `ui/AppViewModel.kt:1793`, `ui/AppViewModel.kt:1901`, `ui/AppViewModel.kt:1906`, `ui/AppViewModel.kt:1912`, `ui/AppViewModel.kt:1918` |
| `doc_revisions` | List revisions | `engine/crates/automation/src/tools.rs:1407` | no | no | not called |
| `doc_open_revision` | Open a revision | `engine/crates/automation/src/tools.rs:1409` | no | no | not called |
| `doc_optimize` | Optimize PDF | `engine/crates/automation/src/tools.rs:1411` | no | no | `ui/AppViewModel.kt:2397` |
| `doc_flatten` | Flatten | `engine/crates/automation/src/tools.rs:1435` | no | yes | not called |
| `xfa_to_static` | Convert an XFA form to a static form | `engine/crates/automation/src/tools.rs:1438` | no | yes | not called |
| `edit_undo` | Undo | `engine/crates/automation/src/tools.rs:1445` | no | no | `ui/AppViewModel.kt:462` |
| `edit_redo` | Redo | `engine/crates/automation/src/tools.rs:1446` | no | no | `ui/AppViewModel.kt:468` |
| `command_list` | List commands | `engine/crates/automation/src/tools.rs:1447` | yes | no | not called |
| `command_run` | Run a command | `engine/crates/automation/src/tools.rs:1450` | no | yes | not called |
| `command_batch` | Run several commands | `engine/crates/automation/src/tools.rs:1452` | no | yes | not called |
| `doc_inspect` | Inspect open documents | `engine/crates/automation/src/tools.rs:1454` | yes | no | not called |
| `render_preview` | Render a preview | `engine/crates/automation/src/tools.rs:1456` | yes | no | not called |

Counts: 180 tools, 49 read-only; 45 named by the app.
