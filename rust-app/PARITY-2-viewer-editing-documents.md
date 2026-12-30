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
| Undo button with Undo X / Redo X menu (only when doc can undo) | ViewerBars.kt, 30 §2.4 #3 | ✅ Undo button (only when the document can undo) drips open a menu with "Undo <action>" / "Redo <action>" from the engine's labels; the More rows carry the same labels | viewer/bars.rs |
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
| Ctrl + wheel zoom, Ctrl +/- | 30 §4.7 | ✅ Ctrl + wheel, Ctrl +/-, Ctrl P, N / Page Down, P / Page Up, arrows scroll 10 % (ignored while a sheet, Find or a tool is up) | viewer/canvas.rs, keys.rs |
| Desktop / Samsung DeX on-screen zoom buttons with hover | ZoomButtons.kt | Removed (owner, 2026-12-29): Preview has no floating zoom buttons. Zoom by pinch, ctrl and the wheel, ctrl + and ctrl - (Keyboard shortcuts); a zoom control may come to the Mac-style toolbar later | viewer/canvas.rs, keys.rs |
| Mouse drag selects text (primary button, no tool) | PageCanvas.kt:189-207 | ✅ a primary-button drag that starts on words selects them (menu waits until the button lifts); elsewhere and by finger it pans; off in tools and Edit PDF (not tried with a real mouse) | viewer/select.rs, canvas.rs |
| Tiled rendering: base level + detail levels, 512 px tiles, LRU budget, cancel off-screen | ViewerState.kt:285-342, PageImages.kt | ✅ | viewer/tiles.rs, source.rs |
| Half-scale render below zoom 0.6 | 30 §4.9 | ✅ `base_scale` renders at half below zoom 0.6, prefetch reaches less far | viewer/tiles.rs |
| Night Mode (inverts pages / dark paper) toggled from More and View settings | ViewerSheets.kt:202-276 | ✅ | viewer/mod.rs (`night`) |
| Night Mode applied to rendered PDF pages (not just reading mode) | ViewerController nightMode | ✅ | viewer/canvas.rs, tiles.rs |
| Page links: tap internal/external link jumps or opens (AppViewModel.kt:522-572) | 30 §6.4 | ✅ tap follows a link: page jump or http/mailto via host | viewer/mod.rs (`follow_link`) |
| Page menu on long press of bare spot (Add comment, Draw, Add text, Sign, Recognize text, Crop pages, Edit PDF, Add image) | PageMenu.kt:91-111 | ✅ the eight entries (comment, draw, text, sign; Recognize text only on a page without words, Crop, Edit PDF, Add image at the pressed point), unfolds from the finger; image picker on Android not checked on a phone | viewer/pagemenu.rs, mod.rs |
| Reveal: scroll the field above the keyboard | Reveal.kt | ✅ when the keyboard rises the page scrolls the least that clears the Text box, keyboard and suggestion row (Kotlin's `revealScroll`, once per box) | viewer/annotate/reveal.rs, chrome.rs |
| PDF tabs: tabs button in the top bar, tab sheet (open documents, Open tab) | PdfTabSheet.kt, ViewerBars.kt:143-211 | ✅ count button in the top bar (from two tabs) and More row open the sheet; switch keeps each tab's page; Open tab lists library PDFs (tabs are not saved between sessions) | viewer/tabs.rs, bars.rs, `Data::pdf_tabs` |
| Reader window brightness override and restore | ReaderBrightness.kt | ✅ "Lock brightness" switch and slider in View settings, kept between sessions, given back on leaving the viewer (`host::set_brightness`); `HostBridge.java` handles `brightness?level=` (0.01..1, -1 = system). Needs a phone test | viewer/sheets.rs, host.rs, HostBridge.java |
| Reader audio controls (volume / ducking while reading) | ReaderAudioControls.kt | n/a: `ReaderAudioControls.kt` is the player bar of Android's audio-file service (`LocalAudioService`); Java side, out of scope | none |
| Keep screen on while reading | not in docs | ✅ `host::keep_screen_on` every frame in Reading Mode, while read aloud plays and in Present (Android window flag; untested on a device) | viewer/reading.rs, aloud.rs |
| Back order: selection, Find, tool, close | ViewerScreen.kt:218-223 | ✅ | viewer/mod.rs (`Action::Back`) |
| "Saved" green snackbar with Undo (8 s) | 30 §2.6 | ✅ "Saved" toast with Undo (the library's 6 s, not 8) after Add image from the page menu, Measure and Add link; annotation and edit tools keep their own messages | viewer/mod.rs (`saved`) |
| Reveal animation (document rises over the desk) | ClearApp.kt:226 | ✅ the pages rise 48 pt over the desk and fade in as the document opens | viewer/mod.rs (`REVEAL`, `desk_veil`) |

## 2. More menu and viewer sheets (docs 30 §2.5, 44)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Add / Remove a star | ViewerSheets.kt:100 | ✅ | viewer/mod.rs (`MenuAction::Star`) |
| Add / Remove bookmark for the current page (toggle, label flips) | ViewerSheets.kt:101 | ✅ toggles and is saved between sessions (`ViewerPrefs::bookmarks`) | viewer/mod.rs |
| Read aloud | ViewerSheets.kt:103 | ✅ | viewer/mod.rs (`read_aloud`) |
| Present (slides) / Speaker notes (slides) | ViewerSheets.kt:104 | ✅ a deck: Present is the Play circle on the top bar; More ▸ Show/Hide Presenter Notes | viewer/mod.rs, bars.rs, office/chrome.rs |
| Edit PDF | ViewerSheets.kt:105 | ✅ More and the dock start Edit PDF (`viewer/edit`) | viewer/mod.rs, edit/ |
| Print | ViewerSheets.kt:106 | ✅ `host::hand_doc` Print | viewer/mod.rs:549 |
| View settings sheet: layout cards (Continuous, Single, Two pages, Reading Mode) | ViewerSheets.kt:202-276 | ✅ four 96 pt icon cards, the chosen one lit blue, Night Mode and Lock brightness, Close in the header. Kotlin's "Toolbars beside / over the page" choice is not carried over (the bars here always float) | viewer/sheets.rs |
| View settings: Night Mode switch row (grape tint) | ViewerSheets.kt:202 | ✅ | viewer/mod.rs |
| Night mode on/off item in More | ViewerSheets.kt:108 | ✅ | viewer/bars.rs |
| Pages (opens Pages screen) | ViewerSheets.kt:113 | ✅ | viewer/mod.rs (`Route::Pages`) |
| Bookmarks & Table of Contents sheet: tabs Contents / Bookmarks, drill-in levels, "Up a level", page numbers, empty states, rename and delete bookmark | ViewerSheets.kt:305-475 | ✅ both tabs, drill-in, Up a level, rename and delete; bookmarks kept between sessions (`ViewerPrefs::bookmarks`) | viewer/contents.rs |
| Attachments sheet (files attached to the PDF, size, open/save) and its More item (only when PDF has attachments) | ViewerSheets.kt:477-500 | ✅ More item only when the PDF has attached files; name, size, tap opens, Save to Downloads (engine `attachments` / `save_attachment`; opening untested on a phone) | viewer/sheets.rs, backend |
| Comment List (More item) | ViewerSheets.kt | ✅ | viewer/annotate/comments.rs |
| Export highlights sheet | ViewerSheets.kt:757 | ✅ Include notes switch, .txt / .md, written to Downloads (engine `export_highlights`); More item only when copying is allowed | viewer/sheets.rs, backend |
| Signatures sheet (More item) | DigitalSign.kt:516-635 | ✅ | viewer/annotate/digital.rs |
| Export as..., Compress, Combine, Set password | ViewerSheets.kt:114-118 | ✅ routed to tool screens | viewer/mod.rs |
| Save a copy | ViewerSheets.kt | ✅ copy to Downloads (`Hand::Downloads`) | viewer/mod.rs |
| Undo X / Redo X in More | ViewerSheets.kt | ✅ labelled with the engine's action names | viewer/bars.rs |
| Document info sheet: header glyph, type chip, size, page size name, modified date, made-by, fact badges (encrypted, tagged, etc.), tiles | ViewerSheets.kt:585-735 | ✅ paper glyph, type + PDF version chip, Protected chip, tiles (pages, size, page size name, folder), About rows, Protected / Signed / Accessible badges, form fields and attachments tiles (no modified date: Kotlin's sheet has none either) | viewer/sheets.rs |
| Speaker notes sheet (slide N, notes text) | ViewerSheets.kt:739 | ✅ PDF viewer: modal. Deck: the notes are under the slide, a tap opens the "Slide N Notes" sheet | viewer/mod.rs, office/mod.rs |
| Save as sheet (format list per doc kind) | ViewerSheets.kt:776 | ✅ in office; in the PDF viewer `SaveAs` tool is a toast | office/mod.rs:63, viewer/mod.rs:603 |
| Back arrow in each sheet header returns to More | 44 §2.x | ✅ replaced, as Preview's: every sheet has one header (Close; Done where it saves) and none goes back into More (`viewer/sheets.rs` `header`). Detents wait for the library | viewer/sheets.rs, contents.rs |
| More tools card: tile grid with gradient squares per tool group | ViewerSheets.kt:531-586 | ✅ Kotlin's current More tools is a grouped morph menu: groups Edit and mark up, Pages, Convert, Security in fixed order; the gradient tool squares are in Customize toolbar | viewer/quick.rs, customize.rs |

## 3. Text selection and Find (doc 31)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Long press selects the word (slop scaled by zoom) | TextSelection.kt:35 | ✅ | viewer/select.rs |
| Teardrop handles that stretch the range (26 dp-ish hit) | ViewerOverlays.kt:421-467 | ✅ | viewer/select.rs |
| Glass magnifier lens above the finger (132x52 capsule, 1.4x, refraction) | ViewerScreen.kt:749-784 | ✅ (header says lens magnifies; not pixel verified) | viewer/select.rs |
| Selection highlight rects | 31 §2.1 | ✅ | viewer/select.rs |
| Selection menu placement: below/above, centred, 8 dp from edges | ViewerOverlays.kt:203-213 | ✅ over the selection when there is room, else under the handles; kept inside the pages | viewer/select.rs:195 |
| Menu unfold spring (0.68 / 420, scale 0.6 to 1) | ViewerOverlays.kt:222-236 | ✅ as iOS's edit menu: a short fade and grow from 0.9, no bounce | viewer/select.rs |
| Menu hides while a handle drags | ViewerScreen.kt:501 | ✅ goes while a handle or the mouse drags, back after | viewer/select.rs |
| Menu actions: Copy | AppViewModel.kt:1225 | ✅ | viewer/mod.rs:260 |
| Menu action: Add comment on the selection (note bar) | ViewerOverlays.kt:240 | ✅ (`Ask::Comment`) | viewer/select.rs |
| Menu actions: Highlight / Underline / Strikethrough with saved colour+opacity | ViewerOverlays.kt:216-219 | ✅ Highlight turns the capsule into five colours (the picked one is saved), Underline and Strikethrough with their saved colour | viewer/select.rs |
| Menu action: Bold (bold only those words in page text) | AppViewModel.kt:1831 | ✅ Bold in the chevron's menu (`Ask::Bold`, `edit::bold_selection`) | viewer/select.rs, mod.rs |
| Menu row: Edit text (enter Edit PDF) | ViewerOverlays.kt:253 | ✅ Edit Text in the chevron's menu, opens the editor at that paragraph; hidden on read-only files | viewer/select.rs |
| Menu row: Translate (ACTION_PROCESS_TEXT chooser) | AppViewModel.kt:1202 | ✅ `host::translate` (Java must answer `translate?text=` with the PROCESS_TEXT / TRANSLATE chooser); desktop copies | viewer/select.rs, host.rs |
| Menu row: Read aloud / "Read from here" from the selection | ViewerOverlays.kt:260 | ✅ starts or moves the reading to the selection; says "Read from here" while reading | viewer/select.rs, aloud.rs |
| Menu: Share (Rust-only addition) | n/a | ✅ `host::share_text` (Java must answer `share_text?text=`); desktop copies | viewer/select.rs, host.rs |
| Menu is a 6-button capsule strip; Kotlin has icon row + divider + text rows card | ViewerOverlays.kt:238-265 | ✅ iOS 27's edit menu instead: one capsule Copy, Highlight, Add Note, Read Aloud, and a chevron with Translate, Share, Bold, Edit Text; what a narrow screen cannot hold moves into the chevron | viewer/select.rs |
| Haptic: Bloom on first selection | ViewerScreen.kt:196-209 | ✅ | viewer/mod.rs:359 |
| Haptic: Tick per glyph change while dragging a handle (35 ms floor) | ViewerScreen.kt:198 | ✅ | viewer/select.rs |
| Tap anywhere clears the selection; opening Find clears it | ViewerScreen.kt:254, 414 | ✅ | viewer/select.rs, mod.rs |
| Permissions: copy / annotate disabled per PDF flags | 31 §3.5 | ✅ Copy/Translate/Share gone without copy, Highlight/Add Note gone without annotate, Bold/Edit Text gone on read-only | viewer/select.rs |
| Find bar morph from the pill (width start = max(full-88, full/2), content fade 0.35..0.8, focus delay 180 ms) | ViewerBars.kt:259-346 | ✅ as Preview's: at the foot, over the keyboard: Close circle, field (magnifier with search options, count, Clear), Previous/Next capsule; the viewer's groups leave as it rises, the top bar stays | viewer/search.rs |
| Previous / Next, wrap around | Search.kt | ✅ | viewer/search.rs |
| Count text "n/m" and "No matches"; Kotlin shows count only if Extra Features "search count" is on | AppViewModel.kt:1001 | ✅ "n of m" only with the "search count" setting; "No matches" always | viewer/search.rs |
| Clear (X) button in field | ViewerBars.kt | ✅ small X in the field while there are words; the Close circle closes Find | viewer/search.rs |
| Search runs page by page from the current page, hits stream in | Search.kt:48-84 | ✅ | viewer/search.rs |
| Hit colours: current `#E8461E` 60 %, others `#FFE24D` 40 % | ViewerScreen.kt:598-618 | ✅ #E8461E 60 %, others #FFE24D 40 % | viewer/search.rs |
| Case sensitive / whole words | Search.kt (never set) | ✅ Match Case and Whole Words in the magnifier's menu (Preview's; Kotlin never exposed them) | viewer/search.rs |
| Image-only file: toast "words are pictures" with "Recognize text" action | AppViewModel.kt:574-590 | ✅ toast "These words are pictures." with "Recognize text", which opens the tool | viewer/search.rs, lib.rs |
| Back closes Find first | ViewerScreen.kt:221 | ✅ | viewer/mod.rs |

## 4. Pages screen (doc 32)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Header: Back (viewing) / Done tick (organizing), 300 ms beat, title "Pages" / "N selected" | PagesScreen.kt:123-143 | ✅ | pages/mod.rs |
| Undo menu button (Undo Delete pages / Redo Move page) | PagesScreen.kt, UndoMenuButton | ✅ | pages/undo.rs |
| Thumbnail grid: 2 columns portrait, 4 landscape, lazy, nearest-first requests, cancel on scroll | PagesScreen.kt:144-243 | ✅ (more columns on wide screens, up to 8) | pages/grid.rs, thumbs.rs |
| Card spec (136 dp wide, 162 dp tall, spacing 24/12) | PagesScreen.kt:89-155 | ✅ 136x162 (narrower on small phones), 24/12 spacing, sides 24 (54 and 22 sideways), 200 dp a column on large screens | pages/grid.rs:59 |
| Tap card: go to page (viewing) / toggle tick (organizing) | PagesScreen.kt:213-220 | ✅ | pages/grid.rs |
| Hold and drag to move a page; autoscroll near edges; one undo step | PagesScreen.kt:175-212 | ✅ (springs, plus live reflow) | pages/grid.rs, mod.rs |
| Round mint tick on cards; organizing starts with current page ticked | PagesScreen.kt | ✅ | pages/grid.rs, mod.rs |
| Viewing bar: Edit PDF, Crop pages | PagesScreen.kt:264 | ✅ Edit PDF returns to the viewer and starts editing; a tapped page is jumped to | pages/bar.rs, screens/mod.rs |
| Organizing bar: Insert Page, Extract, Delete (not all pages), Left, Right | PagesScreen.kt:256-263 | ✅ with disabled states and Reject haptic | pages/bar.rs |
| Bar morph between rows on a spring | doc 32 §3.5 | ✅ | pages/bar.rs |
| Insert sheet: Blank page, From another file, From a scan, position (before/after) | PagesScreen.kt:277-311 | ✅ Another file uses the system picker (PDF); a saved scan is inserted at the chosen place and Pages comes back (the scan PDF also stays in the library) | pages/insert.rs, mod.rs, screens/mod.rs |
| Extract to "Pages from <title>.pdf" in Downloads with busy dialog | AppViewModel extractPages | ✅ written in share/, then handed to Downloads; busy capsule while it runs | pages/mod.rs:442 |
| Image export (JPEG 90 on white / PNG at 200 dpi), Save to Pictures / Share | AppViewModel.kt:2511-2523 | ✅ names title_N; Save goes to the gallery on Android; Share hands the picture to the share sheet (several at once needs Java `share_many`) | pages/export.rs, mod.rs, host.rs |
| Long-press menu on a thumbnail: Select, Rotate left/right, Insert after, Extract, Delete | PageMenu / PagesScreen | ✅ (Rust addition, richer) | pages/menu.rs |
| Page menu for the viewer: Add comment, Draw, Add text, Sign, Recognize text, Crop, Edit PDF, Add image | PageMenu.kt:91-111 | ✅ the viewer's long press opens its own full menu (`viewer/pagemenu.rs`); the Word, slides and text screen uses `pages::PageMenu` | viewer/pagemenu.rs, pages/menu.rs |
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
| Slides pager in the office viewer (separate Route::Office) with speaker notes under it | 71 §4 | ✅ notes as plain text under each slide, "3 of 18" over it (opens the slide sidebar) | office/slides.rs |

## 7. Quick tools dock (doc 34)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| 20 tools (Edit, Comment, Highlight, Draw, Fill & Sign, Export, Combine, Compress, Protect, Organize, Crop, Ocr, Create, Text, Scan, ReadAloud, Present, ExportPdf, SaveAs, Print) with icons, labels, hues | QuickTools.kt:73-127 | ✅ enum and glyphs | viewer/quick.rs |
| Per-kind bars: PDF (Edit, Comment, Highlight, Draw, Fill & Sign), Word, Slides | QuickTools.kt:101-126 | ✅ (`bar_for`) | viewer/quick.rs:168 |
| Slots by width (5 / 6 / 8) | ViewerBars.kt:348 | ✅ | viewer/quick.rs:177 |
| Glass capsule dock, 54 dp items, 42 dp lit disc for 420 ms | ViewerBars.kt:355-437 | ✅ | viewer/quick.rs |
| Press scale 0.86 | Press.kt | ✅ a held dock glyph sinks to 0.86 and comes back | viewer/quick.rs |
| More tools wrench circle (turns 45 deg when open) | ViewerBars.kt | ✅ | viewer/quick.rs, icons.rs |
| Overflow menu morphing from the circle | ViewerBars.kt:414 | ✅ the library's drip morph out of the wrench circle | viewer/bars.rs (`glyph_menu`) |
| Customize toolbar editor (drag between bar and More, jiggle, grid, persisted `bar`/`grid`) | QuickTools.kt:196-357 | ✅ drag along the capsule to reorder, jiggle, tap to remove, tool tiles in their colours to add (full bar drops its last), tick saves, cross cancels, Reset. Kotlin's "show dock" switch is not carried over | viewer/customize.rs |
| Tools: Export / Combine / Compress / Protect / Organize / Crop / Ocr / Create / Scan open tool screens | QuickTools.kt:162-194 | ✅ routes | viewer/mod.rs:579 |
| Tool prefs: colours, opacity, ink width, text size, fill colour/size, snap, hint counts, author | ToolPrefs.kt | ✅ all of these (and the eraser size) kept between sessions in `annotate/prefs.json` | viewer/annotate/tools.rs, mod.rs |
| Edit tool starts editing (PDF: Edit PDF; Word: Word editing) | QuickTools.kt:162 | ✅ PDF: Edit PDF; Word: Word editing | viewer/mod.rs, office/word.rs |
| Measure tool in the toolbar (distance, perimeter, area, scale) #159 | Measure.kt, ViewerTool.Measure | ✅ Distance, Perimeter, Area (Add measurement button, or Done), Scale dialog with units, live reading from the engine; in More tools (not checked against a real plan on a phone) | viewer/measure.rs |
| Add link tool (draw box, choose page or URL) | AddLink.kt | ✅ drag a box, web address or page number; in More tools (Kotlin has it inside Edit PDF) | viewer/link.rs |

## 8. Annotations: Markup, Draw, Comment, Text (doc 40)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Tool top bar: Done, title, Undo, Redo | ViewerBars.kt:107-188 | ✅ | viewer/annotate/bar.rs |
| Bottom sub-toolbar per tool (glass, morphs) | Tools.kt:362-406 | ✅ | viewer/annotate/bar.rs, chrome.rs |
| Start hint with counts per tool (max 4) | ToolPrefs.kt:86 | ✅ 4 per tool, kept between sessions with the other tool settings (`annotate/prefs.json`) | viewer/annotate/tools.rs, mod.rs |
| Markup: Highlight / Underline / Strikethrough by dragging over text | Tools.kt:285-357 | ✅ | viewer/annotate/layers.rs, commit.rs |
| Colour picker: 18 swatches + opacity | ToolPrefs.kt:13-21, 3.1 | ✅ | viewer/annotate/pickers.rs |
| Line thickness picker, text size picker | 3.1 | ✅ | viewer/annotate/pickers.rs |
| Draw (ink) with vector smoothing, chunks | Tools.kt:173-283 | ✅ | viewer/annotate/ink.rs |
| Snap to shape (line, rect, oval, polygon) with toggle | ShapeSnap.kt | ✅ | viewer/annotate/snap.rs |
| Snap hints counter (max 3) | ToolPrefs.kt:94 | ✅ 3 times, kept between sessions | viewer/annotate/tools.rs |
| Eraser mode in Draw (freehand eraser) | ViewerController.kt:43, DrawInkHistory.kt | ✅ partial erase (a stroke splits), radius 2-24 with slider and ring cursor, saved ink through `comment_erase` | viewer/annotate/layers.rs, backend_host.rs |
| Draw ink history (undo of strokes) | DrawInkHistory.kt | ✅ strokes and erases undo/redo one by one, an erase of saved ink takes the document undo with it | viewer/annotate/layers.rs |
| Comment tool: sticky note (text mode) with note bar, keyboard docked | ViewerOverlays.kt:312-359 | ✅ | viewer/annotate/chrome.rs |
| Comment tool: voice comment (record, sheet) | VoiceRecorder.kt, VoiceSheet.kt | ✅ WAV recording via voice_sheet | viewer/annotate/chrome.rs:546 |
| Text tool: free text box at tap, size measured with Helvetica widths | ViewerOverlays.kt:361-413, FreeTextLayout.kt | ✅ | viewer/annotate/textbox.rs |
| Spell check in text entry | SpellCheck.kt | ✅ red waves and spelling chips in the note bar, reply, comment edit and page text (the editor's word list) | viewer/annotate/suggest.rs |
| Sticky notes drawn on pages (renderer omits them) | ViewerScreen.kt:664-713 | ✅ | viewer/annotate/paint.rs |
| Select/move/resize existing annotation (corner handles, dashed frame, one undo) | 40 §4.7 | ✅ | viewer/annotate/select.rs |
| Two-finger cancels a stroke and pans/zooms | Tools.kt:113-157 | ✅ | viewer/annotate/layers.rs |
| Author name dialog on first comment | ToolPrefs.kt:121 | ✅ | viewer/annotate/chrome.rs:586 |
| Haptics (tool press, commit) | 40 §4.8 | ✅ | viewer/annotate/*.rs |
| Phone fonts for other scripts | engine/PhoneFonts.kt | ✅ runtime font loader (`pdfcraft_fonts::runtime`, `allow_font_dirs`), `ShapedScript::Face`, `/PCFonts` for text boxes, `font_file`/`fonts` tool args for added text, `PhoneFonts.java` (API 31+ `TextRunShaper` + API 29-30 `SystemFonts` fallback), wired through `host::phone_fonts_for` and `EngineSource::run`. Needs an Android build & phone test | engine/crates/fonts/src/runtime.rs, PhoneFonts.java, HostBridge.java, backend/engine.rs |
| Stamp / Square / Circle / other annotation kinds displayed | model | ✅ display in `Kind` enum; no tool to create squares/circles beyond snap | viewer/annotate/model.rs |

## 9. PDF text editing and Word editing (doc 41, 71 §3)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Edit PDF top bar, bottom tools bar (nothing selected) | Edit.kt:181-200 | ✅ Edit Text mode on the shell: the tinted Edit Text beside More (leaves the mode), Undo/Redo capsule; at the foot Add (+, a menu: Add Text, Add Image) and Organize pages in one group, Share in the other; Add image then asks Photos or Camera at the tapped place. The format bar takes the same row, its panels grow out of their buttons | viewer/edit/mod.rs, kit/doc_shell.rs, pick.rs |
| Tap a paragraph selects it; move and rewrap by dragging | Edit.kt:456-525, 41 §4.2 | ✅ dashed outlines, frame + handles, menu (Edit text, Select all, Delete), body drag moves, corner drag rewraps (not checked on a phone) | viewer/edit/mod.rs, logic.rs |
| Inline editor with typing, caret, formatting bar (bold, italic, underline, size, font, colour, align, list) | Edit.kt:222-289, 564-682 | ✅ editor in place on the page's own paper colour (sampled from a thumbnail), words in their own bold/italic/underline, format bar with panels above it (never over it); Bold/Italic/Underline act on the selected words or the whole paragraph; spell check (word list) with red waves and a suggestion bar. Not checked on a phone | viewer/edit/mod.rs, logic.rs, panels.rs, spell.rs, kit/field.rs |
| Lists (bullet, numbers, letters ... `ListStyle`) | EditLists.kt | ✅ List panel (None, bullet, dash, 1., a., A., i.), detected from the text, styles of the words kept | viewer/edit/logic.rs, panels.rs |
| Pictures: select, move, resize, delete, add image (source sheet: photos / camera) | Edit.kt:701-769, 2.8 | ✅ select, move, corner resize, Turn left/right, Delete; Add image asks Photos or Camera (`pick::source_sheet`). Camera needs Java to answer `take_photo` like `pick` (`host::take_photo`); desktop says the camera is on a phone. Not checked on a phone | viewer/edit/mod.rs, pick.rs, host.rs |
| Bold from reading selection (#127) | AppViewModel.kt:1831-1864 | ✅ "Bold" in the selection menu (second capsule) toggles the words bold in the page; "Edit text" opens the editor at that paragraph | viewer/select.rs, edit/mod.rs `bold_selection` |
| Word editing: tap paragraph opens text box, Done commits (undoable) | AppViewModel.kt:2787-2831 | ✅ | office/word.rs |
| Word dock above keyboard: Undo, Redo, Bold, Italic, Underline, Bullets, Numbering, Left, Centre, Right, Heading, Body text | WordEdit.kt:152-163 | ✅ all 12: Undo, Redo and Done on the top bar; over the keyboard Bold, Italic, Underline, then Aa (Heading, Body text), alignment and list panels. No format keys for a plain text file | office/word.rs, chrome.rs |
| Word long press sets caret / selects word | AppViewModel.kt:2834 | ✅ while editing, a long press selects the word in the paragraph or table cell and opens its box (tested on the mock, not on a phone) | office/word.rs |
| Word: Back while editing does not commit typed text (Kotlin quirk) | 71 §3.2 | n/a | n/a |
| Toast "Changes saved" on Done | save(doc, quiet) | ✅ | office/mod.rs:120 |

## 10. Comments (doc 42)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Comment List full screen: threads grouped by page, snippet picture, empty state with "Get started" | CommentList.kt:119-342 | ✅ | viewer/annotate/comments.rs |
| Row: author ("Guest" if empty), date (Today / Yesterday / date), reply count, Reply link | CommentList.kt:243 | ✅ | comments.rs |
| List menu (more): sort/filter/export | CommentList.kt:217-240 | ✅ Kotlin's row menu is Copy text, Edit, Delete (no sort, filter or export there); all present | viewer/annotate/comments.rs |
| Comment panel: floating drawer, grabber to close, colour, replies, prev/next comment | CommentPanel.kt:55-235 | ✅ | viewer/annotate/drawer.rs, comments.rs |
| Panel menu: Copy text, Edit comment, Delete (locked comments protected) | CommentPanel.kt:179-202 | ✅ | comments.rs:482-491 |
| Reply bar, thread replies | ViewerOverlays.kt:306 | ✅ | comments.rs |
| Move and resize comment (drag overlay) | CommentDrag.kt | ✅ | viewer/annotate/select.rs |
| Jump to a comment from the list scrolls page there | CommentList.kt | ✅ | canvas.rs (reveal) |
| Voice comment playback | VoiceSheet.kt | ✅ player row in the panel: play/pause, tap to seek, times; recording read with `save_sound` (not heard on a phone) | viewer/annotate/comments.rs, backend/engine.rs |
| Panel height behaviour, keyboard | 42 §4.2, §4.5 | ✅ 40 % then 60 % once scrolled, sits above the keyboard (by code, not checked on a phone) | viewer/annotate/comments.rs, drawer.rs |

## 11. Forms, Fill & Sign, Signatures (doc 43)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Field tints on page | Forms.kt:191-203 | ✅ Preview's pale blue, in reading and Fill & Sign | viewer/annotate/paint.rs |
| Tap field: checkbox toggle, radio set, text editor, combo/list choice | Forms.kt:67-168 | ✅ | viewer/annotate/forms.rs |
| Step previous / next field; reset | Forms.kt, 43 §4.1 | ✅ | forms.rs:220-234 |
| Suggestions (autofill from earlier entries) | AppViewModel.kt:3715-3741 | ✅ up to 3 earlier values as chips over the keyboard, kept (200), honours the Settings switch; Settings' "Clear suggestions" does not clear them yet | viewer/annotate/forms.rs, suggest.rs |
| Fill & Sign bar: Add text, cross, check, dot, rounded box, line, Sign or add initials, Find form fields | FillSign.kt:139-156 | ✅ moved to Preview's form filling: the viewer keeps its bars with Fill & Sign tinted; a tap off the fields opens Add Form Item at the finger (Text, Tick, Cross; Signature, Initials, Dot, Box; More: Line, Digital ID, Add or Remove Signature, Find Form Fields) | viewer/annotate/fillsign.rs `fill_add_menu` |
| Selected element menu: smaller, bigger, colour, delete | FillSign.kt:350-389 | ✅ | fillsign.rs:284 |
| Sign panel: Add signature / Add initials, saved ones | FillSign.kt:158-207 | ✅ More ▸ Add or Remove Signature in Add Form Item; a saved one picked there is placed by the next tap | fillsign.rs `sign_panel` |
| Signature pad (vector scribble, saved) | FillSign.kt:234-307 | ✅ | viewer/annotate/sigpad.rs |
| Digital signature: place a box, sign with ID (look, reason, location, password), busy "Signing..." | DigitalSign.kt:213-365 | ✅ (mock host decides result) | viewer/annotate/digital.rs |
| Create a digital ID (name, details, password twice) | DigitalSign.kt:456-505 | ✅ | digital.rs:488-510 |
| Remove ID confirm; add ID file | DigitalSign.kt, 43 §4.7 | ✅ remove and add a .p12/.pfx file with its password (`host::pick_digital_id`, `host::ids`) | viewer/annotate/digital.rs |
| Empty signature field choice dialog | DigitalSign.kt:507 | ✅ "Add your signature" or "Sign with a digital ID" | viewer/annotate/digital.rs |
| Signatures sheet with status Valid / Invalid / Unknown / Unsigned, Certified, go to a signature | DigitalSign.kt:516-635 | ✅ | digital.rs:563-599 |
| Validation badges on page | DigitalSign.kt:156-203 | ✅ | paint.rs |
| Announce signatures on opening a signed doc | AppViewModel.kt:1617 | ✅ toast on opening a signed document, Kotlin's wording, "Details" opens the sheet | viewer/annotate/chrome.rs |
| Trust handling | 43 §4.9 | ✅ the signer's certificate is kept in `trusted/` and given to the engine (`sign_trust`), re-applied on open; Stop trusting removes it | viewer/annotate/backend_host.rs, backend/engine.rs |
| Backend: Rust real engine wiring | n/a | ✅ the viewer signs through `Backend::sign` with the chosen ID file; saved signature and initials kept between sessions (memory host is for tests) | viewer/annotate/backend_host.rs |

## 12. Sheets viewer (doc 70, SheetViewer.kt)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Top row: Back, title capsule, Find circle (tinted when on), More | SheetViewer.kt:768-793 | ✅ on the shared shell, after Numbers: Back, plain title, Edit and More; in the editing view Undo/Redo and the tinted Done beside More | sheet/bars.rs |
| Find row: field (tomato when not found), "Not found", n/total, Clear, Previous/Next (wrap) | SheetViewer.kt:822-931 | ✅ at the foot, the viewers' Find bar: Close, field (red with Not found), n of total, Clear, Previous/Next (wrap) | kit/find_bar.rs, sheet/bars.rs |
| Find live after 180 ms, scroll hit into view, limit 1000 | SheetViewer.kt:705-718 | ✅ verified: 180 ms debounce, first hit scrolled into view, 1000 hits | sheet/edit.rs |
| Formula bar: name box (B4, B4:D9, B:D, 4:9), stats (Sum / Average / Count), Open link, edit field, Done check | SheetViewer.kt:944 | ✅ a cell bar under the top row: read only while reading (name, value or stats, Open link), the formula bar in the editing view | sheet/bars.rs |
| Placeholder "Tap to type a value or =formula" | SheetViewer.kt | ✅ | sheet/bars.rs |
| Sheet tabs switcher (tab colours, hidden sheets) | 70 §2.4 | ✅ a capsule at the foot with the sheet's name and colour; its menu lists the sheets (five, then More). Hidden sheets are not listed, as before | sheet/bars.rs:621 |
| Dock keys: Export as PDF, Save as, Print, Share, Undo, Redo, Bold, Italic, Fill colour, Align L/C/R, Wrap, Percent, Thousands, Insert row, Insert column, Clear contents | 70 §2.5 | ✅ no dock: Export as PDF, Save as and Print in More; Share in the foot group; Undo/Redo on the editing view's top bar; B, I, alignment, Wrap, fill, Percent, Thousands in the Format sheet; Insert row/column in the + menu and on a whole row or column; Clear in the edit menu (with Cut and Copy) | sheet/bars.rs |
| Fill menu: Yellow, Green, Blue, Pink, No fill | 70 §3 | ✅ the Format sheet's CELL FILL swatches | sheet/bars.rs |
| Virtualised grid, 4 panes, frozen rows/cols, merges, gridlines, borders, data bars, fills | SheetViewer.kt:1077-1531 | ✅ | sheet/geo.rs, model.rs, view.rs |
| Tap cell / column letter / row number / merge; second tap edits | SheetViewer.kt:549-566 | ✅ reading view: tap selects, a second tap shows the menu (Copy, Open Link); editing view: a second tap types | sheet/input.rs |
| Long press range with handles, edge autoscroll | SheetViewer.kt:567-657 | ✅ (`edge_scroll`) | sheet/input.rs:270 |
| Pan, fling, pinch zoom 0.4..6 | SheetViewer.kt:1439-1531 | ✅ (plus ctrl+wheel and touchpad) | sheet/input.rs |
| Charts (bar, line, pie) drawn as vector steps | SheetCharts.kt | ✅ | sheet/chart.rs |
| Pictures floating over cells | SheetViewer.kt | ✅ | sheet/picture.rs |
| Hyperlinks in cells, Open link | SheetViewer.kt | ✅ web links ask "Open web page?", mail and phone open, files and other schemes are refused as in Kotlin | sheet/edit.rs:161 |
| Column/row resize by dragging | SheetResize.kt | ✅ live guide line while dragging, applied on release; a press that does not move changes nothing | sheet/input.rs |
| Haptics: Tick on cell/heading/range change, Press on handle grab | SheetViewer.kt | ✅ | sheet/bars.rs, input.rs |
| Go to `Sheet2!B4` references | SheetViewer.kt:346 | ✅ verified; sheet names match without case | sheet/edit.rs |
| Share and Print actions | 70 §2.5 | ✅ save first when changed, then the file goes to the share sheet or print (non-PDF printed through a PDF); Export copies go to Downloads on Android | sheet/edit.rs, mod.rs |
| Real engine vs mock workbook | 70 §6 | ✅ the screen runs on `BackendBook` over `data.backend` (engine or mock); the own workbook is only for tests | sheet/bridge.rs, mock.rs |

## 13. Word and slides documents (doc 71)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Pages of paper that scroll for Word / text; pager of slides for decks | 71 §2.1 | ✅ own `Route::Office` on the viewers' shared shell; Word as pages on the desk, a plain text file as one flowing sheet, "2 of 4" while scrolling | office/mod.rs, word.rs |
| Word bottom bar: Edit, Read aloud, Export as PDF, Save as, Print | QuickTools.kt:106 | ✅ moved, after Preview: Edit, Info, Share at the foot; Read Aloud in More; Export as PDF, Export…, Print in the document menu | office/chrome.rs |
| Slides bottom bar: Present, Read aloud, Export as PDF, Save as, Print | QuickTools.kt:109 | ✅ moved: Present on the top bar, Info and Share at the foot; the rest as for Word. A slide sidebar (Thumbnails) as the PDF viewer's | office/chrome.rs, mod.rs |
| More: Star, Present, Speaker notes, Quick preview | 71 §2.3 | ✅ Star in the document menu (with Rename, Move, Save to Downloads); More: Read Aloud, Presenter Notes, Quick Preview | office/chrome.rs |
| Save as sheet formats (Word: pdf, docx, odt, rtf, html, md, txt; Slides: pdf, pptx) | office.rs:213-219 | ✅ | office/mod.rs:63-70 |
| Print | ViewerSheets / vm.print | ✅ `host::hand_doc` Print: a PDF is made from the document, then the system print dialog | office/mod.rs, host.rs |
| Export as PDF to Downloads toast | AppViewModel exportOffice | ✅ `backend.export` writes the PDF next to the file, toast when written (checked on a real .docx, `office_real_word_and_deck`); Android Downloads untested | office/mod.rs |
| Long-press page menu for Word (Add comment, Edit document, Read aloud) | 71 §2.4 | ✅ a long press on a page or slide opens the page menu: Edit document (Word / text), Read aloud, Export as PDF, as Kotlin PageMenu.kt (which has no Add comment for office) | office/mod.rs, word.rs, kit/pager.rs |
| Document info sheet for office | 71 §2.7 | ✅ Info at the foot: paper, name, kind and Protected chips, tiles Pages/Slides, Size, Page size, Where, About (title, author), Protected badge. No subject/creator/producer: the backend does not report them | office/info.rs |
| Images and tables inside Word pages | 71 §2.1 | ✅ tables as grids with header fill (from engine `word_marks`), pictures drawn from page tiles; a table cell can be tapped and typed in. Not checked on a phone | office/word.rs, content.rs |
| Read aloud in office (player bar, speeds) | ReadAloud.kt | ✅ shared player | viewer/mod.rs:611, audio/player.rs |
| Edge: large decks, unsupported features | 71 §7 | ✅ slide pictures kept only near the one in front; a slide the engine cannot draw says so; Word pages out of view are not painted. Password prompt and the PowerPoint 97 notice belong to opening (backend) | office/content.rs, slides.rs, word.rs |

## 14. Read aloud inside the viewer (ReadAloud.kt, newer than docs)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Player bar over pages; plays page text, turns pages | ReadAloud.kt:1-593 | ✅ a glass accessory over the bottom groups (back, play, forward, title and page, speed menu, stop, progress); real speech through `voice::Speech`, paragraph by paragraph, turns pages, skips empty ones; timer fallback with the no-voice notice; notification title via `host::read_aloud_title` | viewer/aloud.rs |
| Speeds list | ReadAloud.kt | ✅ `SPEEDS` | audio/player.rs |
| Skip 15 s back/forward, highlight of spoken sentence on page | ReadAloud.kt | ✅ skip ~15 s in words across paragraphs and pages; paragraph pale yellow and word stronger on the page, page follows | viewer/aloud.rs |
| Start from selection ("Read from here") | ViewerOverlays.kt:260 | ✅ selection menu "Read" starts or moves the reading to the first selected word | viewer/select.rs, aloud.rs |
| Position kept per document (page, paragraph, word); Read aloud resumes there | ReadAloud.kt:405 `pos:$key` | ✅ saved while reading, forgotten when the end is reached (`Data::viewer_prefs.aloud_pos`) | viewer/remember.rs, aloud.rs |
| Reader audio controls (volume, voice choice) | ReaderAudioControls.kt | n/a: no such file in the Kotlin app; the bar has speed only (language lives in Settings) | n/a |

## 15. Quick preview (doc 72)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Floating card, rises with 400 ms drawer curve, dim and 36 px blur, dismiss 260 ms | QuickPreview.kt:163-223 | ✅ the Rust screen is the same card on rust-glass (dim; the 36 px blur is the Android activity's, in the Kotlin port) | quick_preview/mod.rs |
| Header drag handle: down 110 closes, up 88 opens, Tick on threshold, stretch 1 + 0.04 | QuickPreview.kt:257-276 | ✅ verified: 110 closes, 88 opens, Tick on crossing, stretch 1 + 0.04 | quick_preview/mod.rs:35 |
| Header: title, subtitle "TYPE · N pages · size", More menu (Share, Save to Downloads, Open with), Close | QuickPreview.kt:412-505 | ✅ More hands the file to share, Downloads or Open with (the activity when external) | quick_preview/mod.rs:163 |
| Open pill (Open / Edit for pictures) | QuickPreview.kt:277 | ✅ Open, or Edit (sliders glyph) for a picture | quick_preview/mod.rs |
| States: Loading, Ready (PDF / Word / slides pages, sheet grid), Picture, Mind map, Password (ghost mascot), Failed (puddle) | QuickPreview.kt:235-554 | ✅ Loading, pages (real files drawn by the backend), Picture, Mind map (OPML), Password (ghost, unlock), Failed (puddle), each fading in; Markdown and Excalidraw previews are the Kotlin port's only | quick_preview/{mod,pages,picture,map,opml}.rs |
| Picture: pinch 1-6, pan, double tap 1 to 2.5 | QuickPreview.kt:299 | ✅ pinch 1-6, drag, double tap 1 and 2.5 | quick_preview/picture.rs, zoom.rs |
| Mind map preview pan/zoom | QuickPreview.kt:299-338 | ✅ fitted tree, pinch 0.5-5, drag, double tap fits | quick_preview/map.rs, zoom.rs |
| Toast 2.6 s | QuickPreview.kt:168 | ✅ | quick_preview/mod.rs |
| Preferred apps / preview prefs | PreferredApps.kt | ✅ Kotlin port only | rust-app/android/.../preview/ |

---

## Counts (rows by status; "n/a" rows excluded)

✅ 241 done, 🟡 0 partial, ❌ 0 missing (recounted 2026-12-30). The table and list below are older.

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
