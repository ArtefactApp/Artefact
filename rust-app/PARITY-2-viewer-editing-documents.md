# PARITY 2: viewer, editing, documents (Kotlin vs Rust)

Audit date 2026-12-24. Read-only comparison. Kotlin = `android/app/src/main/java/com/chethan616/clearpdf/` (current tree, newer than docs); docs = `migrate-rust-ui-docs/screens/`. Rust = `rust-app/app/src/screens/`. Kotlin refs are `file:line` where known, else doc section. Rust status was taken from file headers, enums, string labels and greps (stubs found as toasts like "... opens here"); a few cells say "not verified" where only the header was read.

Legend: ✅ done, 🟡 partial, ❌ missing. Rust paths are relative to `rust-app/app/src/screens/`.

## 1. Viewer shell (doc 30)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Open from Recent/Files/picker/other app/widget; password prompt on protected file (wrong password state, retry) | 30 §1, §6.3 | ✅ | viewer/mod.rs (`password_prompt`) |
| Loader only if opening takes > 0.35 s; failed/"won't open" state | 30 §6.3 | ✅ | viewer/mod.rs (`not_open`, LOADER_AFTER) |
| Top bar: Back (glass circle, acts a beat after press) | ViewerBars.kt:107-188, 30 §2.4 | ✅ | viewer/bars.rs |
| Title pill with title + "Page N of M" subtitle, swap animation, tap opens Info | ViewerBars.kt, 30 §2.4 | ✅ | viewer/bars.rs (`Swap`, `title_pill`) |
| Find glyph in pill (hidden in Reading Mode / with a tool) | ViewerBars.kt:153-157 | ✅ | viewer/bars.rs, search.rs |
| Undo button with Undo X / Redo X menu (only when doc can undo) | ViewerBars.kt, 30 §2.4 #3 | ✅ Undo X / Redo X labels from the engine in the Undo morph menu (glyph_menu) | viewer/bars.rs, mod.rs |
| Share (system share of doc) | AppViewModel.kt:592-627 | ✅ `host::hand_doc` Share | viewer/mod.rs |
| More menu morphing out of its circle (drip) | ViewerSheets.kt:83-140 | ✅ | viewer/bars.rs (`more_menu`) |
| Bars hide after 36 pt down, show after 18 pt up, always at top; tap toggles | ViewerController.kt:88-106 | ✅ | viewer/mod.rs (HIDE_TRAVEL/SHOW_TRAVEL) |
| Bars slide as one cached layer | ViewerBars.kt:195-229 | ✅ | viewer/bars.rs |
| Page indicator shows 2 s after movement | 30 §4.8 | ✅ | viewer/mod.rs (INDICATOR) |
| Vertical scrubber (continuous / two pages, >= 3 pages) | ViewerOverlays.kt:96-148 | ✅ | viewer/bars.rs (`scrubber`) |
| Horizontal scrubber (single page, >= 3 pages) | ViewerOverlays.kt:469-548 | ✅ | viewer/bars.rs (`page_scrubber`) |
| Go to page dialog (range hint, numeric only, error text, Enter submits) | ViewerOverlays.kt:150-193 | ✅ | viewer/mod.rs (`dialogs`) |
| "Back to page N" link in Go to page (30 min) | newer than doc | ✅ | viewer/mod.rs (PREVIOUS_PAGE) |
| File-name chip on open | 30 §2.7 | ✅ | viewer/bars.rs (`file_chip`) |
| Tool hint toast | 30 §2.8 | ✅ | viewer/annotate/chrome.rs (hints) |
| Layouts: Continuous / Single page / Two pages | DocLayout.kt, ViewSettingsSheet | ✅ | viewer/canvas.rs (`Mode`) |
| Zoom 0.25..10, fit = 1.0, snap-back 0.9..1.0, step 0.25 | ViewerState.kt:344-362 | ✅ | viewer/canvas.rs (consts) |
| Pinch about the fingers, drag, fling with edge give and spring | PageCanvas.kt:177-313 | ✅ | viewer/canvas.rs |
| Double tap zoom (fit, 2.5, back) | PageCanvas.kt:129-140 | ✅ | viewer/canvas.rs (`double_tap`) |
| Double tap then drag to zoom | PageCanvas.kt:184-237 | ✅ | viewer/canvas.rs |
| Ctrl + wheel zoom, Ctrl +/- | 30 §4.7 | ✅ Ctrl +/- zoom a step (also = and numpad), Ctrl P prints, Page Up/Down turn pages | viewer/desk.rs |
| Desktop / Samsung DeX on-screen zoom buttons with hover | ZoomButtons.kt | ✅ round Plus/Minus zoom buttons at the lower right on a desktop (no touch), with the bars or when the mouse nears the corner, dimmed at the ends | viewer/desk.rs |
| Mouse drag selects text (primary button, no tool) | PageCanvas.kt:189-207 | 🟡 mouse drag selection is in select.rs (selection lane), not this lane | viewer/select.rs |
| Tiled rendering: base level + detail levels, 512 px tiles, LRU budget, cancel off-screen | ViewerState.kt:285-342, PageImages.kt | ✅ | viewer/tiles.rs, source.rs |
| Half-scale render below zoom 0.6 | 30 §4.9 | ✅ base_scale halves below zoom 0.6 (tiles.rs) | viewer/tiles.rs |
| Night Mode (inverts pages / dark paper) toggled from More and View settings | ViewerSheets.kt:202-276 | ✅ | viewer/mod.rs (`night`) |
| Night Mode applied to rendered PDF pages (not just reading mode) | ViewerController nightMode | ✅ | viewer/canvas.rs, tiles.rs |
| Page links: tap internal/external link jumps or opens (AppViewModel.kt:522-572) | 30 §6.4 | ✅ tap follows a link: page jump or http/mailto via host | viewer/mod.rs (`follow_link`) |
| Page menu on long press of bare spot (Add comment, Draw, Add text, Sign, Recognize text, Crop pages, Edit PDF, Add image) | PageMenu.kt:91-111 | ✅ long press opens pages/menu.rs `PageMenu`: Add comment, Draw, Add text, Sign, Recognize text (only on pages without text), Crop pages, Edit PDF, Add image (starts Edit PDF; picking a picture happens there) | viewer/mod.rs (`page_menu`) |
| Reveal: scroll the field above the keyboard | Reveal.kt | ✅ the Text tool's box scrolls the page clear of the keyboard and bar (`reveal_scroll` ported with tests); form fields scroll to the upper part | viewer/annotate/reveal.rs, chrome.rs, forms.rs |
| PDF tabs: tabs button in the top bar, tab sheet (open documents, Open tab) | PdfTabSheet.kt, ViewerBars.kt:143-211 | ✅ count button in the top bar (from two tabs) and More row open the sheet; switch keeps each tab's page; Open tab lists library PDFs (tabs are not saved between sessions) | viewer/tabs.rs, bars.rs, `Data::pdf_tabs` |
| Reader window brightness override and restore | ReaderBrightness.kt | ✅ selection menu "Read" starts or moves the reading to the first selected word | viewer/select.rs, aloud.rs |
| Reader audio controls (volume / ducking while reading) | ReaderAudioControls.kt | ❌ needs LocalAudioService (the playlist player) which the Rust app does not have yet; belongs to the audio/Android lane | none |
| Keep screen on while reading | not in docs | ✅ `host::keep_screen_on` every frame in Reading Mode, while read aloud plays and in Present (Android window flag; untested on a device) | viewer/reading.rs, aloud.rs |
| Back order: selection, Find, tool, close | ViewerScreen.kt:218-223 | ✅ | viewer/mod.rs (`Action::Back`) |
| "Saved" green snackbar with Undo (8 s) | 30 §2.6 | 🟡 the current Kotlin tree has no "Saved" snackbar (only toasts with an action); nothing to port | viewer/mod.rs |
| Reveal animation (document rises over the desk) | ClearApp.kt:226 | 🟡 needs a scale-and-clip transition of the whole route from the last touch point: shell.rs (not the viewer) | viewer/mod.rs |

## 2. More menu and viewer sheets (docs 30 §2.5, 44)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Add / Remove a star | ViewerSheets.kt:100 | ✅ | viewer/mod.rs (`MenuAction::Star`) |
| Add / Remove bookmark for the current page (toggle, label flips) | ViewerSheets.kt:101 | ✅ kept in `ViewerPrefs::bookmarks` (contents sheet lists, renames, deletes them) | viewer/mod.rs:539 |
| Read aloud | ViewerSheets.kt:103 | ✅ | viewer/mod.rs (`read_aloud`) |
| Present (slides) / Speaker notes (slides) | ViewerSheets.kt:104 | ✅ | viewer/mod.rs, bars.rs |
| Edit PDF | ViewerSheets.kt:105 | ✅ More > Edit PDF starts the Edit PDF mode (viewer/edit) | viewer/mod.rs:466 |
| Print | ViewerSheets.kt:106 | ✅ `host::hand_doc` Print | viewer/mod.rs:549 |
| View settings sheet: layout cards (Continuous, Single, Two pages, Reading Mode) | ViewerSheets.kt:202-276 | ✅ four cards with a picture of the pages (Continuous, Single page, Two pages, Reading), the chosen one in blue | viewer/sheets.rs (`layout_cards`) |
| View settings: Night Mode switch row (grape tint) | ViewerSheets.kt:202 | ✅ | viewer/mod.rs |
| Night mode on/off item in More | ViewerSheets.kt:108 | ✅ | viewer/bars.rs |
| Pages (opens Pages screen) | ViewerSheets.kt:113 | ✅ | viewer/mod.rs (`Route::Pages`) |
| Bookmarks & Table of Contents sheet: tabs Contents / Bookmarks, drill-in levels, "Up a level", page numbers, empty states, rename and delete bookmark | ViewerSheets.kt:305-475 | ✅ both tabs, drill-in, Up a level, rename and delete; bookmarks kept between sessions (`ViewerPrefs::bookmarks`) | viewer/contents.rs |
| Attachments sheet (files attached to the PDF, size, open/save) and its More item (only when PDF has attachments) | ViewerSheets.kt:477-500 | 🟡 More > Attachments (only when `doc_info` lists some) opens the sheet with name, note and size, back arrow to More; opening or saving an attached file needs an engine tool (the engine has `attachment_data` but no tool exposes it) | viewer/sheets.rs |
| Comment List (More item) | ViewerSheets.kt | ✅ | viewer/annotate/comments.rs |
| Export highlights sheet | ViewerSheets.kt:757 | ✅ More > Export highlights: "Include my notes", Save as text or Markdown (highlight words read from the page text, by page), handed to Downloads | viewer/sheets.rs |
| Signatures sheet (More item) | DigitalSign.kt:516-635 | ✅ | viewer/annotate/digital.rs |
| Export as..., Compress, Combine, Set password | ViewerSheets.kt:114-118 | ✅ routed to tool screens | viewer/mod.rs |
| Save a copy | ViewerSheets.kt | ✅ copy to Downloads (`Hand::Downloads`) | viewer/mod.rs |
| Undo X / Redo X in More | ViewerSheets.kt | ✅ "Undo X" / "Redo X" rows in More from the engine labels | viewer/bars.rs |
| Document info sheet: header glyph, type chip, size, page size name, modified date, made-by, fact badges (encrypted, tagged, etc.), tiles | ViewerSheets.kt:585-735 | ✅ sheet: title, kind and PDF version, Protected, tiles (pages/slides, size, paper name and mm, folder), About rows (title, author, subject, keywords, creator, made by), Protected/Signed/Tagged badges, form fields and attachments tiles; More > Document info and the title pill open it | viewer/sheets.rs |
| Speaker notes sheet (slide N, notes text) | ViewerSheets.kt:739 | ✅ modal (not a sheet with back arrow) | viewer/mod.rs |
| Save as sheet (format list per doc kind) | ViewerSheets.kt:776 | ✅ in office; in the PDF viewer `SaveAs` tool is a toast | office/mod.rs:63, viewer/mod.rs:603 |
| Back arrow in each sheet header returns to More | 44 §2.x | ✅ Document info, Attachments and Export highlights have a back arrow that returns to the More menu (other sheets are opened from the dock or tab, not More) | viewer/sheets.rs |
| More tools card: tile grid with gradient squares per tool group | ViewerSheets.kt:531-586 | ✅ More tools is a tile card: gradient squares in groups (Create, Pages, Convert and protect, Read and share), plus Customize toolbar | viewer/quick.rs |

## 3. Text selection and Find (doc 31)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Long press selects the word (slop scaled by zoom) | TextSelection.kt:35 | ✅ | viewer/select.rs |
| Teardrop handles that stretch the range (26 dp-ish hit) | ViewerOverlays.kt:421-467 | ✅ | viewer/select.rs |
| Glass magnifier lens above the finger (132x52 capsule, 1.4x, refraction) | ViewerScreen.kt:749-784 | ✅ (header says lens magnifies; not pixel verified) | viewer/select.rs |
| Selection highlight rects | 31 §2.1 | ✅ | viewer/select.rs |
| Selection menu placement: below/above, centred, 8 dp from edges | ViewerOverlays.kt:203-213 | ✅ | viewer/select.rs:195 |
| Menu unfold spring (0.68 / 420, scale 0.6 to 1) | ViewerOverlays.kt:222-236 | ✅ spring from the selection edge, wide first, fades in 1.6x | viewer/select.rs |
| Menu hides while a handle drags | ViewerScreen.kt:501 | ✅ (and while a mouse drag selects); unfolds afresh on release | viewer/select.rs |
| Menu actions: Copy | AppViewModel.kt:1225 | ✅ | viewer/mod.rs:260 |
| Menu action: Add comment on the selection (note bar) | ViewerOverlays.kt:240 | ✅ (`Ask::Comment`) | viewer/select.rs |
| Menu actions: Highlight / Underline / Strikethrough with saved colour+opacity | ViewerOverlays.kt:216-219 | ✅ | viewer/select.rs |
| Menu action: Bold (bold only those words in page text) | AppViewModel.kt:1831 | ✅ | viewer/select.rs |
| Menu row: Edit text (enter Edit PDF) | ViewerOverlays.kt:253 | ✅ | viewer/select.rs |
| Menu row: Translate (ACTION_PROCESS_TEXT chooser) | AppViewModel.kt:1202 | ✅ `host::translate` (chooser with ACTION_TRANSLATE first); desktop copies the text. Needs a phone test | viewer/select.rs, host.rs, HostBridge.java |
| Menu row: Read aloud / "Read from here" from the selection | ViewerOverlays.kt:260 | ✅ label follows Read aloud running | viewer/select.rs |
| Menu: Share (Rust-only addition) | n/a | ✅ `host::share_text` share sheet with the selected words. Needs a phone test | viewer/select.rs, host.rs |
| Menu is icon row + divider + text rows card (236 wide, 61 icon row, inset divider, 44 rows with glyph at the end) | ViewerOverlays.kt:238-265 | ✅ placed below the selection (29 margin), above if no room | viewer/select.rs |
| Haptic: Bloom on first selection | ViewerScreen.kt:196-209 | ✅ | viewer/mod.rs:359 |
| Haptic: Tick per glyph change while dragging a handle (35 ms floor) | ViewerScreen.kt:198 | ✅ | viewer/select.rs |
| Tap anywhere clears the selection; opening Find clears it | ViewerScreen.kt:254, 414 | ✅ | viewer/select.rs, mod.rs |
| Permissions: copy / annotate disabled per PDF flags | 31 §3.5 | ✅ copy rows hidden without copy flag, annotate icons dimmed and dead without annotate flag, Edit text/Bold only when the text can be edited | viewer/select.rs, mod.rs |
| Find bar morph from the pill (width start = max(full-88, full/2), content fade 0.35..0.8, focus delay 180 ms) | ViewerBars.kt:259-346 | ✅ | viewer/search.rs |
| Previous / Next, wrap around | Search.kt | ✅ | viewer/search.rs |
| Count text; Kotlin shows count only if Extra Features "search count" is on | AppViewModel.kt:1001 | ✅ "n of m" only with the setting; "No matches" always | viewer/search.rs |
| Clear (X) button in field | ViewerBars.kt | ✅ round X at the field end while there is a query, clears it and keeps Find open | viewer/search.rs |
| Search runs page by page from the current page, hits stream in | Search.kt:48-84 | ✅ | viewer/search.rs |
| Hit colours: current `#E8461E` 60 %, others `#FFE24D` 40 % | ViewerScreen.kt:598-618 | ✅ | viewer/search.rs |
| Case sensitive / whole words | Search.kt (never set) | ❌ not in either UI (Kotlin never exposes them) | n/a |
| Image-only file: toast "words are pictures" with "Recognize text" action | AppViewModel.kt:574-590 | ✅ toast with a Recognize text button that opens the OCR tool | viewer/mod.rs |
| Back closes Find first | ViewerScreen.kt:221 | ✅ | viewer/mod.rs |

## 4. Pages screen (doc 32)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Header: Back (viewing) / Done tick (organizing), 300 ms beat, title "Pages" / "N selected" | PagesScreen.kt:123-143 | ✅ | pages/mod.rs |
| Undo menu button (Undo Delete pages / Redo Move page) | PagesScreen.kt, UndoMenuButton | ✅ | pages/undo.rs |
| Thumbnail grid: 2 columns portrait, 4 landscape, lazy, nearest-first requests, cancel on scroll | PagesScreen.kt:144-243 | ✅ (more columns on wide screens, up to 8) | pages/grid.rs, thumbs.rs |
| Card spec (136 dp wide, 162 dp tall, spacing 24/12) | PagesScreen.kt:89-155 | ✅ 136 x 162 (narrower only on a narrow screen), 24 gap and sides (22 / 54 sideways), 12 between rows, columns by width on big screens | pages/grid.rs |
| Tap card: go to page (viewing) / toggle tick (organizing) | PagesScreen.kt:213-220 | ✅ | pages/grid.rs |
| Hold and drag to move a page; autoscroll near edges; one undo step | PagesScreen.kt:175-212 | ✅ (springs, plus live reflow) | pages/grid.rs, mod.rs |
| Round mint tick on cards; organizing starts with current page ticked | PagesScreen.kt | ✅ | pages/grid.rs, mod.rs |
| Viewing bar: Edit PDF, Crop pages | PagesScreen.kt:264 | ✅ Edit PDF closes Pages and the viewer enters Edit PDF (`take_follow_up` read in viewer/mod.rs); the viewer also opens Pages on the page being read and goes to a tapped page (`take_jump`) | pages/bar.rs, viewer/mod.rs |
| Organizing bar: Insert Page, Extract, Delete (not all pages), Left, Right | PagesScreen.kt:256-263 | ✅ with disabled states and Reject haptic | pages/bar.rs |
| Bar morph between rows on a spring | doc 32 §3.5 | ✅ | pages/bar.rs |
| Insert sheet: Blank page, From another file, From a scan, position (before/after) | PagesScreen.kt:277-311 | 🟡 From another file opens the host file picker (PDF) and inserts it at the chosen spot (`PageOp::InsertFile`); From a scan pushes Scan and leaves `take_insert_scan_at`, but the Scan screen (tool_screens/scan.rs, not this lane) does not read it yet | pages/insert.rs, mod.rs |
| Extract to "Pages from <title>.pdf" in Downloads with busy dialog | AppViewModel extractPages | ✅ modal glass busy dialog "Extracting…" (spinner, scrim, fades); the file goes to Downloads (staged and handed to the platform on a phone) with a toast "Saved as X in Downloads" and Open | pages/mod.rs |
| Image export (JPEG 90 on white / PNG at 200 dpi), Save to Pictures / Share | AppViewModel.kt:2511-2523 | ✅ encode off-thread; Share hands the file(s) to the share sheet (`host::share` / `share_files`, ACTION_SEND_MULTIPLE), Save puts them in Pictures/Artefact (`host::save_images`). Needs a phone test | pages/export.rs, mod.rs, host.rs, HostBridge.java |
| Long-press menu on a thumbnail: Select, Rotate left/right, Insert after, Extract, Delete | PageMenu / PagesScreen | ✅ (Rust addition, richer) | pages/menu.rs |
| Page menu for the viewer: Add comment, Draw, Add text, Sign, Recognize text, Crop, Edit PDF, Add image | PageMenu.kt:91-111 | ✅ used by the viewer's long press (`page_menu` in viewer/mod.rs) | pages/menu.rs |
| Haptics (press, tick on reorder, confirm) | Haptics.kt | ✅ | pages/grid.rs, bar.rs |
| Rotate +/- 90, delete, move, insert via engine tools | PagesScreen.kt:259-306 | ✅ via backend | pages/mod.rs |
| Page order helpers (PageOrder.kt, PageDrag.kt) | PageOrder.kt | ✅ | pages/grid.rs |

## 5. Reading Mode (doc 33 Part A)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Entry from View settings; reopen file that was closed in Reading Mode (Recent `reading`) | AppViewModel.kt:263 | ✅ entry yes; on/off per document, text size and Night kept between sessions (`Data::viewer_prefs`, saved by store.rs) | viewer/remember.rs, reading.rs |
| Paper cards `#FFFFFF` / ink `#1B1B1B`; Night `#1E1E1E` / `#E6E6E6`; desk gutter | ReadingMode.kt:59-60 | ✅ | viewer/reading.rs:138 |
| Tap toggles bars; scroll hides/shows bars (36 / 18 pt, near top always) | ReadingMode.kt:92-123 | ✅ | viewer/reading.rs |
| Double tap text size x4/3, wrap to 13 sp over 40 | ReadingMode.kt:124 | ✅ checked: start 17, x4/3, wraps to 13 past 40, range 10..40 (Kotlin start is 17 too) | viewer/reading.rs:11 |
| Pinch text size 10..40 | ReadingMode.kt:105-120 | ✅ | viewer/reading.rs:149 |
| Bottom dock, Find, scrubbers, zoom buttons removed; no page menu | ViewerScreen.kt:318-466 | ✅ (header says dock/Find/scrubbers go) | viewer/reading.rs |
| Tools blocked with dialog explaining Reading Mode | 33 A6 | ✅ | viewer/mod.rs:1066 |
| Hint toast on entering | 33 A3 | ✅ | viewer/mod.rs:1075 |
| Position kept (page <-> reading position) | 33 A4 | ✅ `enter(page)`, then scrolls to the page once it and the pages above have their text | viewer/reading.rs |
| Reflowed paragraphs with heading size/weight from the engine | 33 A5 | ✅ | viewer/reading.rs (`Para`) |
| Image-only pages in Reading Mode (empty page notice) | 33 A6 | ✅ checked: "No text on this page to reflow." at 60 % ink; text layer fallback reflows like `reflowParagraphs` (hyphen join, short sentence-end lines) | viewer/reading.rs |
| Reading settings beyond size (font family, line height, margins, brightness, theme sepia) | not in Kotlin docs or current Kotlin | n/a (Kotlin has only size and Night); line height 1.5 like Kotlin via the new `TextStyle::line_height` | viewer/reading.rs |

## 6. Present mode (doc 33 Part B)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Entry from dock Present / More Present | QuickTools.kt:109 | ✅ | viewer/mod.rs, office/slides.rs |
| Full screen on black, pager with snap, swipe | PresentMode.kt:80 | ✅ | viewer/present.rs |
| Tap right 65 % next (closes on last), left 35 % previous | PresentMode.kt:89-93 | ✅ | viewer/present.rs:109 |
| Close button (glass circle, white ink), counter, System Back | PresentMode.kt:100 | ✅ | viewer/present.rs |
| Hide system bars / keep screen on | 33 B6 | ✅ `host::set_immersive` and `keep_screen_on` called every frame from Present (needs a device check) | viewer/present.rs |
| Slides pager in the office viewer (separate Route::Office) with speaker notes under it | 71 §4 | ✅ | office/slides.rs |

## 7. Quick tools dock (doc 34)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| 20 tools (Edit, Comment, Highlight, Draw, Fill & Sign, Export, Combine, Compress, Protect, Organize, Crop, Ocr, Create, Text, Scan, ReadAloud, Present, ExportPdf, SaveAs, Print) with icons, labels, hues | QuickTools.kt:73-127 | ✅ enum and glyphs | viewer/quick.rs |
| Per-kind bars: PDF (Edit, Comment, Highlight, Draw, Fill & Sign), Word, Slides | QuickTools.kt:101-126 | ✅ (`bar_for`) | viewer/quick.rs:168 |
| Slots by width (5 / 6 / 8) | ViewerBars.kt:348 | ✅ | viewer/quick.rs:177 |
| Glass capsule dock, 54 dp items, 42 dp lit disc for 420 ms | ViewerBars.kt:355-437 | ✅ | viewer/quick.rs |
| Press scale 0.86 | Press.kt | ✅ the library press effect (rust-glass look) on every dock tool and tile; the Kotlin 0.86 factor is not copied | viewer/quick.rs |
| More tools wrench circle (turns 45 deg when open) | ViewerBars.kt | ✅ | viewer/quick.rs, icons.rs |
| Overflow menu morphing from the circle | ViewerBars.kt:414 | ✅ MenuButton drip morph out of the circle (glyph_menu) | viewer/bars.rs |
| Customize toolbar editor (drag between bar and More, jiggle, grid, persisted `bar`/`grid`) | QuickTools.kt:196-357 | ✅ sheet: drag a grip to reorder the bar, tap a row to move it between bar and More tools, other tools sway while one is carried, Reset; kept in `ViewerPrefs::bar` | viewer/customize.rs |
| Tools: Export / Combine / Compress / Protect / Organize / Crop / Ocr / Create / Scan open tool screens | QuickTools.kt:162-194 | ✅ routes | viewer/mod.rs:579 |
| Tool prefs: colours, opacity, ink width, text size, fill colour/size, snap, hint counts, author | ToolPrefs.kt | ✅ `ToolPrefs` (colours, opacity, ink width, text size, fill colour/size, snap, hint counts, author) saved as JSON in `ViewerPrefs.tools` by the store; author shared with Settings | viewer/annotate/tools.rs, mod.rs (`sync_prefs`) |
| Edit tool starts editing (PDF: Edit PDF; Word: Word editing) | QuickTools.kt:162 | ✅ Edit starts Edit PDF for a PDF, Word editing in office | viewer/mod.rs, office/word.rs |
| Measure tool in the toolbar (distance, perimeter, area, scale) #159 | Measure.kt, ViewerTool.Measure | ✅ Distance, Perimeter, Area, Scale on the engine (`measure_info` live reading, `measure_*` to add, scale dialog with units, Undo takes a point back, Finish); entry `annotate::State::start(Tool::Measure)` / `start_measure()`; phone test for touch | viewer/annotate/measure.rs |
| Add link tool (draw box, choose page or URL) | AddLink.kt | ✅ drag a box, dialog Web link or Page in this PDF, engine `link_add`; entry `State::start(Tool::AddLink)` / `start_add_link()` | viewer/annotate/link.rs |

## 8. Annotations: Markup, Draw, Comment, Text (doc 40)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Tool top bar: Done, title, Undo, Redo | ViewerBars.kt:107-188 | ✅ | viewer/annotate/bar.rs |
| Bottom sub-toolbar per tool (glass, morphs) | Tools.kt:362-406 | ✅ | viewer/annotate/bar.rs, chrome.rs |
| Start hint with counts per tool (max 4) | ToolPrefs.kt:86 | ✅ counts are saved with the tool prefs | viewer/annotate/tools.rs |
| Markup: Highlight / Underline / Strikethrough by dragging over text | Tools.kt:285-357 | ✅ | viewer/annotate/layers.rs, commit.rs |
| Colour picker: 18 swatches + opacity | ToolPrefs.kt:13-21, 3.1 | ✅ | viewer/annotate/pickers.rs |
| Line thickness picker, text size picker | 3.1 | ✅ | viewer/annotate/pickers.rs |
| Draw (ink) with vector smoothing, chunks | Tools.kt:173-283 | ✅ | viewer/annotate/ink.rs |
| Snap to shape (line, rect, oval, polygon) with toggle | ShapeSnap.kt | ✅ | viewer/annotate/snap.rs |
| Snap hints counter (max 3) | ToolPrefs.kt:94 | ✅ counter (max 3) saved with the tool prefs | viewer/annotate/tools.rs |
| Eraser mode in Draw (freehand eraser) | ViewerController.kt:43, DrawInkHistory.kt | ✅ eraser button in the Draw bar removes the pending strokes it crosses | viewer/annotate/layers.rs |
| Draw ink history (undo of strokes) | DrawInkHistory.kt | ✅ Undo/Redo step stroke by stroke while Draw is open | viewer/annotate/layers.rs |
| Comment tool: sticky note (text mode) with note bar, keyboard docked | ViewerOverlays.kt:312-359 | ✅ | viewer/annotate/chrome.rs |
| Comment tool: voice comment (record, sheet) | VoiceRecorder.kt, VoiceSheet.kt | ✅ WAV recording via voice_sheet | viewer/annotate/chrome.rs:546 |
| Text tool: free text box at tap, size measured with Helvetica widths | ViewerOverlays.kt:361-413, FreeTextLayout.kt | ✅ | viewer/annotate/textbox.rs |
| Spell check in text entry | SpellCheck.kt | ✅ wavy lines after a pause and up to 3 suggestions on a capsule for the Text tool and the note bar (Edit PDF's word list) | viewer/annotate/spellbar.rs |
| Sticky notes drawn on pages (renderer omits them) | ViewerScreen.kt:664-713 | ✅ | viewer/annotate/paint.rs |
| Select/move/resize existing annotation (corner handles, dashed frame, one undo) | 40 §4.7 | ✅ | viewer/annotate/select.rs |
| Two-finger cancels a stroke and pans/zooms | Tools.kt:113-157 | ✅ | viewer/annotate/layers.rs |
| Author name dialog on first comment | ToolPrefs.kt:121 | ✅ | viewer/annotate/chrome.rs:586 |
| Haptics (tool press, commit) | 40 §4.8 | ✅ | viewer/annotate/*.rs |
| Phone fonts for other scripts | engine/PhoneFonts.kt | 🟡 engine side, not UI | n/a |
| Stamp / Square / Circle / other annotation kinds displayed | model | ✅ display in `Kind` enum; no tool to create squares/circles beyond snap | viewer/annotate/model.rs |

## 9. PDF text editing and Word editing (doc 41, 71 §3)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Edit PDF top bar, bottom tools bar (nothing selected) | Edit.kt:181-200 | ✅ top bar (Done, title, Undo/Redo), tools bar Organize pages, Add text (engine `page_add_text`), Add image (picker, then `page_add_image` at the tap) | viewer/edit/mod.rs, pick.rs |
| Tap a paragraph selects it; move and rewrap by dragging | Edit.kt:456-525, 41 §4.2 | ✅ dashed outlines, frame + handles, menu (Edit text, Select all, Delete), body drag moves, corner drag rewraps (not checked on a phone) | viewer/edit/mod.rs, logic.rs |
| Inline editor with typing, caret, formatting bar (bold, italic, underline, size, font, colour, align, list) | Edit.kt:222-289, 564-682 | ✅ editor in place on the page's own paper colour (sampled from a thumbnail), words in their own bold/italic/underline, format bar with panels above it (never over it); Bold/Italic/Underline act on the selected words or the whole paragraph; spell check (word list) with red waves and a suggestion bar. Not checked on a phone | viewer/edit/mod.rs, logic.rs, panels.rs, spell.rs, kit/field.rs |
| Lists (bullet, numbers, letters ... `ListStyle`) | EditLists.kt | ✅ List panel (None, bullet, dash, 1., a., A., i.), detected from the text, styles of the words kept | viewer/edit/logic.rs, panels.rs |
| Pictures: select, move, resize, delete, add image (source sheet: photos / camera) | Edit.kt:701-769, 2.8 | 🟡 select by tap, move, resize from any corner, Turn left/right, Delete, Add image from the photo picker or a file; no camera source | viewer/edit/mod.rs, pick.rs |
| Bold from reading selection (#127) | AppViewModel.kt:1831-1864 | ✅ "Bold" in the selection menu (second capsule) toggles the words bold in the page; "Edit text" opens the editor at that paragraph | viewer/select.rs, edit/mod.rs `bold_selection` |
| Word editing: tap paragraph opens text box, Done commits (undoable) | AppViewModel.kt:2787-2831 | ✅ | office/word.rs |
| Word dock above keyboard: Undo, Redo, Bold, Italic, Underline, Bullets, Numbering, Left, Centre, Right, Heading, Body text | WordEdit.kt:152-163 | ✅ all 12 keys | office/word.rs:60-71 |
| Word long press sets caret / selects word | AppViewModel.kt:2834 | 🟡 not verified | office/word.rs |
| Word: Back while editing does not commit typed text (Kotlin quirk) | 71 §3.2 | n/a | n/a |
| Toast "Changes saved" on Done | save(doc, quiet) | ✅ | office/mod.rs:120 |

## 10. Comments (doc 42)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Comment List full screen: threads grouped by page, snippet picture, empty state with "Get started" | CommentList.kt:119-342 | ✅ | viewer/annotate/comments.rs |
| Row: author ("Guest" if empty), date (Today / Yesterday / date), reply count, Reply link | CommentList.kt:243 | ✅ | comments.rs |
| List menu (more): sort/filter/export | CommentList.kt:217-240 | ✅ row ⋮ menu: Copy text, Edit comment, Delete (checked) | comments.rs |
| Comment panel: floating drawer, grabber to close, colour, replies, prev/next comment | CommentPanel.kt:55-235 | ✅ | viewer/annotate/drawer.rs, comments.rs |
| Panel menu: Copy text, Edit comment, Delete (locked comments protected) | CommentPanel.kt:179-202 | ✅ | comments.rs:482-491 |
| Reply bar, thread replies | ViewerOverlays.kt:306 | ✅ | comments.rs |
| Move and resize comment (drag overlay) | CommentDrag.kt | ✅ | viewer/annotate/select.rs |
| Jump to a comment from the list scrolls page there | CommentList.kt | ✅ | canvas.rs (reveal) |
| Voice comment playback | VoiceSheet.kt | ✅ the panel shows play/pause, a seek line and clock under a voice comment; engine tool `annotation_sound` takes the WAV out; phone test for sound | viewer/annotate/voiceplay.rs, backend/engine.rs |
| Panel height behaviour, keyboard | 42 §4.2, §4.5 | ✅ 40 percent (50 landscape), 60 percent after the first scroll and it stays; rises with the keyboard | drawer.rs, comments.rs |

## 11. Forms, Fill & Sign, Signatures (doc 43)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Field tints on page | Forms.kt:191-203 | ✅ | viewer/annotate/paint.rs |
| Tap field: checkbox toggle, radio set, text editor, combo/list choice | Forms.kt:67-168 | ✅ | viewer/annotate/forms.rs |
| Step previous / next field; reset | Forms.kt, 43 §4.1 | ✅ | forms.rs:220-234 |
| Suggestions (autofill from earlier entries) | AppViewModel.kt:3715-3741 | ✅ up to 3 earlier entries over the keyboard while a form field is typed (kept in `ViewerPrefs.suggestions`, off with Settings) | viewer/annotate/forms.rs, spellbar.rs |
| Fill & Sign bar: Add text, cross, check, dot, rounded box, line, Sign or add initials, Find form fields | FillSign.kt:139-156 | ✅ | viewer/annotate/fillsign.rs:41-91 |
| Selected element menu: smaller, bigger, colour, delete | FillSign.kt:350-389 | ✅ | fillsign.rs:284 |
| Sign panel: Add signature / Add initials, saved ones | FillSign.kt:158-207 | ✅ | fillsign.rs:376 |
| Signature pad (vector scribble, saved) | FillSign.kt:234-307 | ✅ | viewer/annotate/sigpad.rs |
| Digital signature: place a box, sign with ID (look, reason, location, password), busy "Signing..." | DigitalSign.kt:213-365 | ✅ (mock host decides result) | viewer/annotate/digital.rs |
| Create a digital ID (name, details, password twice) | DigitalSign.kt:456-505 | ✅ | digital.rs:488-510 |
| Remove ID confirm; add ID file | DigitalSign.kt, 43 §4.7 | ✅ remove asks first; add ID file picks a .p12 and asks its password (checked) | digital.rs |
| Empty signature field choice dialog | DigitalSign.kt:507 | ✅ Add your signature / Sign with a digital ID (checked) | digital.rs |
| Signatures sheet with status Valid / Invalid / Unknown / Unsigned, Certified, go to a signature | DigitalSign.kt:516-635 | ✅ | digital.rs:563-599 |
| Validation badges on page | DigitalSign.kt:156-203 | ✅ | paint.rs |
| Announce signatures on opening a signed doc | AppViewModel.kt:1617 | ✅ toast with a Details button (valid, invalid, unverified, count), once on opening | viewer/annotate/digital.rs |
| Trust handling | 43 §4.9 | ✅ Trust this signer / Stop trusting in the Signatures sheet (checked) | digital.rs |
| Backend: Rust real engine wiring | n/a | ✅ `BackendHost` runs on the backend: engine `sign_document` / `sign_list`, annotations, forms, digital IDs through `host::ids`; the memory host is only for the mock and tests (signing on a phone: device test) | annotate/backend_host.rs, memory.rs |

## 12. Sheets viewer (doc 70, SheetViewer.kt)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Top row: Back, title capsule, Find circle (tinted when on), More | SheetViewer.kt:768-793 | ✅ | sheet/bars.rs |
| Find row: field (tomato when not found), "Not found", n/total, Clear, Previous/Next (wrap) | SheetViewer.kt:822-931 | ✅ (labels verified) | sheet/bars.rs, edit.rs |
| Find live after 180 ms, scroll hit into view, limit 1000 | SheetViewer.kt:705-718 | ✅ read through: FIND_WAIT 0.18 s, MAX_HITS 1000, the first hit is chosen and revealed (`go_to_hit` -> `want_cell`), an edit re-runs it keeping the place | sheet/edit.rs |
| Formula bar: name box (B4, B4:D9, B:D, 4:9), stats (Sum / Average / Count), Open link, edit field, Done check | SheetViewer.kt:944 | ✅ | sheet/bars.rs |
| Placeholder "Tap to type a value or =formula" | SheetViewer.kt | ✅ | sheet/bars.rs |
| Sheet tabs switcher (tab colours, hidden sheets) | 70 §2.4 | ✅ | sheet/bars.rs:621 |
| Dock keys: Export as PDF, Save as, Print, Share, Undo, Redo, Bold, Italic, Fill colour, Align L/C/R, Wrap, Percent, Thousands, Insert row, Insert column, Clear contents | 70 §2.5 | ✅ | sheet/bars.rs |
| Fill menu: Yellow, Green, Blue, Pink, No fill | 70 §3 | ✅ | sheet/bars.rs |
| Virtualised grid, 4 panes, frozen rows/cols, merges, gridlines, borders, data bars, fills | SheetViewer.kt:1077-1531 | ✅ | sheet/geo.rs, model.rs, view.rs |
| Tap cell / column letter / row number / merge; second tap edits | SheetViewer.kt:549-566 | ✅ | sheet/input.rs |
| Long press range with handles, edge autoscroll | SheetViewer.kt:567-657 | ✅ (`edge_scroll`) | sheet/input.rs:270 |
| Pan, fling, pinch zoom 0.4..6 | SheetViewer.kt:1439-1531 | ✅ (plus ctrl+wheel and touchpad) | sheet/input.rs |
| Charts (bar, line, pie) drawn as vector steps | SheetCharts.kt | ✅ | sheet/chart.rs |
| Pictures floating over cells | SheetViewer.kt | ✅ | sheet/picture.rs |
| Hyperlinks in cells, Open link | SheetViewer.kt | ✅ workbook places go there, http / mailto / tel go to the host, other (file) links toast "can't open from here" as Kotlin's "link not followed" | sheet/edit.rs |
| Column/row resize by dragging | SheetResize.kt | ✅ drag a heading edge: a live guide (band and line in the accent) follows the finger, applied on release via `home.columnWidth`/`home.rowHeight` | sheet/input.rs, sheet/mod.rs |
| Haptics: Tick on cell/heading/range change, Press on handle grab | SheetViewer.kt | ✅ | sheet/bars.rs, input.rs |
| Go to `Sheet2!B4` references | SheetViewer.kt:346 | ✅ `parse_ref` handles `$`, ranges, `#'My sheet'!A1`, any letter case (tested); sheet names match without case; a missing sheet falls through to the link rules | sheet/edit.rs, sheet/data.rs |
| Share and Print actions | 70 §2.5 | ✅ the workbook is saved (Share) or exported to PDF (Print), then the file goes to the host's share sheet / print dialog (`host::hand_file`); a stand-in workbook toasts what would open. Needs a phone to see the real sheets | sheet/edit.rs, sheet/bridge.rs |
| Real engine vs mock workbook | 70 §6 | ✅ `BackendBook` over the backend whenever a document is open; `MockBook` only for captures, tests and stand-in documents | sheet/bridge.rs, mock.rs |

## 13. Word and slides documents (doc 71)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Pages of paper that scroll for Word / text; pager of slides for decks | 71 §2.1 | ✅ (own `Route::Office`, text laid out by Rust rather than engine-rendered pages) | office/mod.rs, word.rs |
| Word bottom bar: Edit, Read aloud, Export as PDF, Save as, Print | QuickTools.kt:106 | ✅ | office/mod.rs:139-143 |
| Slides bottom bar: Present, Read aloud, Export as PDF, Save as, Print | QuickTools.kt:109 | ✅ | office/mod.rs |
| More: Star, Present, Speaker notes, Quick preview | 71 §2.3 | ✅ | office/mod.rs:172-179 |
| Save as sheet formats (Word: pdf, docx, odt, rtf, html, md, txt; Slides: pdf, pptx) | office.rs:213-219 | ✅ | office/mod.rs:63-70 |
| Print | ViewerSheets / vm.print | 🟡 toast "Sent to the printer" | office/mod.rs:171 |
| Export as PDF to Downloads toast | AppViewModel exportOffice | ✅ `backend.export` writes the PDF next to the file, toast when written (checked on a real .docx, `office_real_word_and_deck`); Android Downloads untested | office/mod.rs |
| Long-press page menu for Word (Add comment, Edit document, Read aloud) | 71 §2.4 | 🟡 in pages/menu.rs (`word`), wiring not verified | pages/menu.rs:185 |
| Document info sheet for office | 71 §2.7 | 🟡 as the viewer's plain modal | viewer/mod.rs |
| Images and tables inside Word pages | 71 §2.1 | 🟡 checked on a real .docx: a table reads as one paragraph per row ("A B"), no grid; images not drawn; headings now from the engine's font size | office/word.rs, content.rs |
| Read aloud in office (player bar, speeds) | ReadAloud.kt | ✅ shared player | viewer/mod.rs:611, audio/player.rs |
| Edge: large decks, unsupported features | 71 §7 | 🟡 not verified | office/mod.rs |

## 14. Read aloud inside the viewer (ReadAloud.kt, newer than docs)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Player bar over pages; plays page text, turns pages | ReadAloud.kt:1-593 | ✅ real speech through `voice::Speech`, paragraph by paragraph, turns pages, skips empty ones; timer fallback with the no-voice notice; notification title via `host::read_aloud_title` | viewer/aloud.rs |
| Speeds list | ReadAloud.kt | ✅ `SPEEDS` | audio/player.rs |
| Skip 15 s back/forward, highlight of spoken sentence on page | ReadAloud.kt | ✅ skip ~15 s in words across paragraphs and pages; paragraph pale yellow and word stronger on the page, page follows | viewer/aloud.rs |
| Start from selection ("Read from here") | ViewerOverlays.kt:260 | ✅ selection menu "Read" starts or moves the reading to the first selected word | viewer/select.rs, aloud.rs |
| Position kept per document (page, paragraph, word); Read aloud resumes there | ReadAloud.kt:405 `pos:$key` | ✅ saved while reading, forgotten when the end is reached (`Data::viewer_prefs.aloud_pos`) | viewer/remember.rs, aloud.rs |
| Reader audio controls (volume, voice choice) | ReaderAudioControls.kt | n/a: no such file in the Kotlin app; the bar has speed only (language lives in Settings) | n/a |

## 15. Quick preview (doc 72)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Floating card, rises with 400 ms drawer curve, dim and 36 px blur, dismiss 260 ms | QuickPreview.kt:163-223 | ✅ in the Kotlin port (`rust-app/android/.../QuickPreview.kt`, 563 lines, same file); the Rust screen is a mock card | rust-app/android/.../preview/QuickPreview.kt, quick_preview/mod.rs |
| Header drag handle: down 110 closes, up 88 opens, Tick on threshold, stretch 1 + 0.04 | QuickPreview.kt:257-276 | ✅ handle, drag, thresholds 110 / 88, Tick, stretch; the drag eases back on a spring-like decay | quick_preview/mod.rs |
| Header: title, subtitle "TYPE · N pages · size", More menu (Share, Save to Downloads, Open with), Close | QuickPreview.kt:412-505 | ✅ in Rust screen, actions are toasts | quick_preview/mod.rs:163 |
| Open pill (Open / Edit for pictures) | QuickPreview.kt:277 | ✅ Open, and Edit with the sliders icon for a picture (goes to the photo editor); hidden while locked or failed | quick_preview/mod.rs |
| States: Loading, Ready (PDF / Word / slides pages, sheet grid), Picture, Mind map, Password (ghost mascot), Failed (puddle) | QuickPreview.kt:235-554 | ✅ Ready, Picture, Map, Password (ghost needs you, sad when wrong, Unlock, Enter), Failed (puddle, reason, Close); a change of state fades in from the paper. The state of a stand-in file comes from its name (picture extensions, .mm, "locked", "corrupt"); password 1234. Real pixels / engine errors need the backend handing them over | quick_preview/states.rs |
| Picture: pinch 1-6, pan, double tap 1 to 2.5 | QuickPreview.kt:299 | ✅ pinch 1-6 about the fingers, pan inside the picture, double tap 1 / 2.5 with Tap haptic, rounded 22; a stand-in sunset is drawn until the file's pixels are handed over | quick_preview/states.rs |
| Mind map preview pan/zoom | QuickPreview.kt:299-338 | ✅ fitted on dotted paper, pan, pinch 0.5-5, double tap fits again | quick_preview/states.rs |
| Toast 2.6 s | QuickPreview.kt:168 | ✅ | quick_preview/mod.rs |
| Preferred apps / preview prefs | PreferredApps.kt | ✅ Kotlin port only | rust-app/android/.../preview/ |

---

## Counts (rows by status; "n/a" rows excluded)

Counted from the Rust status column of the tables above:

Done ✅ 140, partial 🟡 65, missing ❌ 39, n/a 17 (counted by the Rust status column; 261 rows).

## Prioritized Missing / partial list

P0 (core viewer actions that are stubs):
1. Edit PDF (whole section 9: paragraph select/move/retype, formatting bar, lists, pictures, "Edit text" from selection). Toast only.
2. Bookmarks and Table of Contents sheet (Contents drill-in, user bookmarks list, rename, delete, toggle remove). Add-bookmark is memory-only.
3. Selection menu parity: Translate, Bold, Edit text, Read from here, copy permission check and real clipboard; Tick haptic per glyph.
4. Share, Print, Save a copy, Save as (PDF viewer) are toasts.
5. Customize toolbar editor and persistence of the dock arrangement and tool prefs.
6. Link taps (internal jump, external URL) and Attachments sheet.

P1 (new Kotlin features since the docs):
7. Measure tool (Distance, Perimeter, Area, Scale) and Add link tool.
8. PDF tabs (button in top bar, tab sheet).
9. Eraser mode for Draw.
10. Export highlights sheet.
11. Reader brightness override, audio controls, keep screen on; spell check in text entry.
12. Image-only file notice with Recognize text action.

P2 (partial fidelity):
13. Viewer page menu: use the full `PageMenu` (Draw, Sign, Recognize text, Crop, Edit PDF, Add image).
14. Document info sheet content (page size name, modified date, producer, fact badges, tiles).
15. View settings as 96 dp icon cards; sheets with back arrow to More; More tools tile card with groups.
16. Desktop zoom buttons, Ctrl +/- and other keyboard shortcuts, mouse drag selection.
17. Extra Features "search count" setting; Undo/Redo menu action names; Share from Pages image export; file picker for Insert from another file.
18. Quick preview Rust screen: Picture, Mind map, Password, Failed states and Edit pill (exist in the Kotlin port).
19. Sheet column/row resize; sheet Share/Print wiring; Go to reference.
20. Real read-aloud TTS progress and page highlight in the viewer bar; Reading Mode memory across sessions.
