# 33 · Reading Mode and Present mode

Paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`.
Strings from `android/app/src/main/res/values/strings.xml`.

---

# Part A · Reading Mode

## A1. Purpose

Reading Mode replaces the rendered pages, inside the viewer, with each page's text reflowed to the screen
width, page after page, in a scrolling list. The viewer's top row stays (a tap hides it); the bottom dock,
Find, the scrubbers and the zoom buttons go. Pinch or double tap changes the text size.
Component: `ReadingModeContent` (`ui/viewer/ReadingMode.kt:50-169`), shown by `ViewerScreen` instead of
`PageCanvas` when `vm.readingMode` (`ui/viewer/ViewerScreen.kt:234-242`).

### Entry
| Entry | Cite |
|---|---|
| View settings ▸ Reading Mode card (`sheet_reading_mode` "Reading Mode", icon `BookOpenText`) → `vm.openReadingMode(doc)`: leaves any tool, sets `readingMode = true` | `ui/viewer/ViewerSheets.kt:212-215`, `ui/AppViewModel.kt:952-955` |
| Reopening a file that was closed in Reading Mode (Recent entry `reading == true`), unless it was opened for a tool | `ui/AppViewModel.kt:263-264` |

### Exit
| Exit | Cite |
|---|---|
| View settings ▸ Continuous / Single page / Two pages → `setPageMode` sets `readingMode = false` (and drops `pendingPage` if the canvas is laid out) | `ui/viewer/ViewerSheets.kt:196-211`, `ui/AppViewModel.kt:927-933` |
| Closing the document resets it (but stores `reading = true` in Recent first) | `ui/AppViewModel.kt:314, 347, 358` |
| Back follows the viewer's rules (Back closes the document) | `ui/viewer/ViewerScreen.kt:404-408` |

## A2. Layout

- The pages layer gets a `c.desk` fill inside the backdrop (the glass refracts the desk and text)
  (`ui/viewer/ViewerScreen.kt:233-234`).
- Content padding: top `statusPx + 64 dp` (the text starts under the top row and stays put when bars hide),
  bottom `padBottom` = navigation bar height only (the viewer sets the bottom padding to `navPx` in Reading
  Mode) (`ui/viewer/ViewerScreen.kt:149-155, 238-239`).
- `LazyColumn`, full size, background `c.desk`, items spaced 3 dp (dark) / 4 dp (light)
  (`ui/viewer/ReadingMode.kt:102-104, 127-128`).
- One item per page (`:130`): a `Column`, full width, background **paper**, padding 20 dp horizontal,
  16 dp vertical (`:144`). Height: while loading it fills the list's height (so the list cannot settle on
  the wrong page); loaded, at least 120 dp (`:143-144`).

| Colour | Day | Night Mode (`controller.nightMode`) | Cite |
|---|---|---|---|
| paper | `#FFFFFF` | `#1E1E1E` | `ui/viewer/ReadingMode.kt:59` |
| ink | `#1B1B1B` | `#E6E6E6` | `ui/viewer/ReadingMode.kt:60` |
| gutter | `pdfColors.desk` (`#DCE3EE` / `#090A18` by app theme) | same | `ui/viewer/ReadingMode.kt:104` |

Text in a page item (`:145-163`):
- Loading: nothing.
- No text: `viewer_reading_no_text` "No text on this page to reflow." at ink 60 %, font size = current size.
- Paragraphs:
  - body size = the median of the page's paragraph sizes (at least 1) (`:149`);
  - a paragraph is a heading when its size > 1.25 × body (`:152`);
  - between paragraphs a spacer `size × 0.8` dp (`:153`);
  - text with newlines replaced by spaces (`:155`), colour ink;
  - font size `size × min(p.size/body, 1.8)` for headings, `size` otherwise (`:157`);
  - line height `size × 1.5 × 1.3` for headings, `size × 1.5` otherwise (`:158`);
  - weight SemiBold for headings or bold paragraphs, else Normal (`:159`);
  - no font family is set (Compose's default text style).
- `size` starts at 17 sp (`:64`); it is not saved (reset each time).

Hint toast: 400 ms after opening, `viewer_reading_hint` "Pinch or double-tap to make the text bigger." for
3000 ms (`:65-72`, `strings.xml:460`), at the bottom centre with padding 16 dp sides and `bottom + 48 dp`
(`:167`). It is `HintToast` (Label 13 sp ink on a frosted glass capsule, blur 12 dp, padding 18 × 11 dp; fade
+ scale 0.88 in, fade + scale 0.96 out; `ui/Components.kt:446-464`). The `corner = 10.dp` argument is passed
but `HintToast` does not use it (`ui/Components.kt:448-461`).

What the viewer hides in Reading Mode:
| Element | Cite |
|---|---|
| Bottom dock (`GlassBars(... && !readingMode)`) | `ui/viewer/ViewerScreen.kt:466` |
| Find glyph (`onSearch = null`) | `ui/viewer/ViewerScreen.kt:413` |
| Scrubber / horizontal scrubber | `ui/viewer/ViewerScreen.kt:318-319` |
| Desktop zoom buttons | `ui/viewer/ViewerScreen.kt:339` |
| Page menu on long press (no long press handler on the list at all) | `ui/viewer/ReadingMode.kt:121-126` |
| Keyboard shortcuts | `ui/AppViewModel.kt:636` |
The top row (Back, title pill with "Page N of M", Undo, Share, More) stays.

## A3. Interactions

| Gesture | Effect | Cite |
|---|---|---|
| Tap | toggle the bars (`ctl.toggleBars`) | `ui/viewer/ReadingMode.kt:122-123`, `ui/viewer/ViewerScreen.kt:240` |
| Double tap | size × 4/3; if that would pass 40 sp, back to 13 sp | `ui/viewer/ReadingMode.kt:124` |
| Pinch (2+ fingers) | size × pinch zoom, clamped 10..40 sp; changes consumed so the list doesn't scroll | `ui/viewer/ReadingMode.kt:105-120` |
| One-finger drag / fling | normal `LazyColumn` scroll and fling | `ui/viewer/ReadingMode.kt:102` |
| Scroll | bars follow the scroll (hide after 36 dp down, show after 18 dp up, always shown near the top: first item and offset < 24 px) | `ui/viewer/ReadingMode.kt:92-101`, `ui/viewer/ViewerScreen.kt:241`, `ui/viewer/ViewerController.kt:95-106` |
Size changes are immediate (no animation).

Trying a tool in Reading Mode: `enterTool` refuses and sets `readingModeBlocked` (`ui/AppViewModel.kt:478-482`),
which shows a `GlassDialog` titled `root_reading_mode_title` "Reading Mode", icon `BookOpenText`, accent
`Candy.Sky`, body `root_reading_mode_body` "Tools work on the page itself. Choose Continuous or Single page in
View settings to use this one.", OK button (`ui/ClearApp.kt:529-534`, `strings.xml:349-351`).

## A4. State and position
- `vm.readingMode` (`ui/AppViewModel.kt:907`), in Recent as `reading` per file (`ui/AppViewModel.kt:358`).
- Start page: `vm.pendingPage` (a reopen) or the viewer's current page (`ui/viewer/ReadingMode.kt:63`).
- Settling: the list waits until the start page and its neighbours have loaded their text, waits a frame,
  then `scrollToItem(start)` (pages above grow as text arrives) (`:74-84`).
- After settling, the first visible item is written to `vm.pendingPage` and the page canvas is moved
  there too (`doc.viewer.goToPage`), so leaving Reading Mode or closing reopens on the same page (`:85-91`).

## A5. Backend
Per page as it comes into view (`:131-141`):
1. `vm.loadParagraphs(doc, page)` → engine tool `text_paragraphs` {doc, page (1-based)} → `Paragraph`
   objects (text from `edit_text` or `text`, box, font, size, bold, italic, colour, style runs)
   (`ui/AppViewModel.kt:1697-1720`, `ui/viewer/Edit.kt:89-102`). Cached per document generation.
2. If that gave none: `vm.reflowParagraphs(doc, page)` → engine `page_plain_text(doc, page)`, lines
   joined into paragraphs: a blank line ends one; a trailing hyphen joins the word; a line shorter than
   60 % of the longest that ends in `.!?:` or is shorter than 35 % ends a paragraph; all at size 12, not
   bold (`ui/AppViewModel.kt:3822-3851`).
A page scrolled away mid-load is cancelled and nothing is stored, so it loads again later (`:137-140`).
Threads: tools on the commands dispatcher (IO, one at a time) (`engine/Engine.kt:24, 33`).

## A6. Edge cases
- Scanned pages without text: "No text on this page to reflow."
- Long documents: pages load lazily; a loading page holds a full screen so scrolling can't jump.
- Night Mode switches paper and ink live.
- Bold-run styling (`runs`) is not applied in Reading Mode: only paragraph-level bold.

---

# Part B · Present mode (slides)

## B1. Purpose
A presentation shown slide by slide, full screen on black. Swipe, or tap the right or left part of the
screen, to go on or back. Component: `PresentMode` (`ui/viewer/PresentMode.kt:54-110`).

### Entry
`vm.presenting = doc` from:
| Entry | Cite |
|---|---|
| Slides dock ▸ Present (first tool on a presentation's dock) | `ui/viewer/QuickTools.kt:109, 189` |
| More menu ▸ Present (slides only, `office_present` "Present", icon `Presentation`) | `ui/viewer/ViewerSheets.kt:104` |
It is drawn over all screens (the tool-screen layer), and that layer holds every touch
(`ui/ClearApp.kt:231-237`). The desk's create dock is hidden meanwhile (`ui/ClearApp.kt:174, 269`).

### Exit
| Exit | Cite |
|---|---|
| Close button | `ui/viewer/PresentMode.kt:100` |
| System Back | `ui/viewer/PresentMode.kt:65` |
| Tapping forward on the last slide | `ui/viewer/PresentMode.kt:91-92` |
All call `onClose` → `vm.presenting = null` (`ui/ClearApp.kt:237`).

## B2. Layout (`ui/viewer/PresentMode.kt:76-109`)
Back to front:
1. Full-screen black (`#000000`) box (`:76`).
2. The slides layer, recorded as a backdrop (`layerBackdrop`) for the glass button (`:75-77`):
   `HorizontalPager` full size, starting on the viewer's current page, one page kept beyond the viewport
   each side (`:63, 80`). Each slide image is centred with `ContentScale.Fit` (`:88-96`). Empty (black) until
   rendered.
3. Close: `GlassCircle` (40 dp default size), top-start, below the status bar inset + 14 dp padding,
   ink white, glyph `X` 20 dp, label `viewer_close` "Close"; refracts the slide behind it
   (`:99-102`, `ui/glass/Buttons.kt:350-355`).
4. Counter: `office_slide_of` "%1$d of %2$d", `ClearType.Caption` at 13 sp, white @ 70 %, bottom centre,
   18 dp from the bottom (`:103-107`, `strings.xml:1072`).

System bars: status and navigation bars hidden while it shows, behaviour show-transient-by-swipe; shown
again on dispose (`:66-74`). No status-bar inset is applied to the counter (it sits 18 dp from the bottom of
the full screen).

## B3. Interactions
| Gesture | Effect | Cite |
|---|---|---|
| Horizontal swipe | pager page change (Compose pager default snapping and fling) | `ui/viewer/PresentMode.kt:80` |
| Tap at x > 35 % of the width | next slide (`animateScrollToPage`, default spec); on the last slide, close | `ui/viewer/PresentMode.kt:89-93` |
| Tap at x ≤ 35 % | previous slide (nothing on the first) | same |
| Close / Back | close | above |
No keyboard handling (arrow keys, space) in this file; the viewer's shortcuts don't run because a tool
screen covers it (`ui/AppViewModel.kt:636` checks `toolScreen`, not `presenting`: unclear whether viewer keys
still reach the hidden viewer).

## B4. Backend
- Each slide: scale = `min(screenW / slideW, screenH / slideH)` in pixels per point; `eng.command {
  renderPage(doc.id, i, scale, null) }` (the commands dispatcher, one at a time), wrapped in
  `Dispatchers.Default`; converted to a bitmap; failures leave the slide black (`:82-87`).
- Re-rendered when the screen size changes (keys `i, maxPx, maxPy`) (`:82`).
- Slides are drawn by the slides engine (DeckCraft) inside `render_page` for office documents
  (`engine/mobile/src/lib.rs:682-684`).
- Requires `vm.engine`; with none the composable shows nothing (`:61`).

## B5. State
`vm.presenting: OpenDocument?` (`ui/AppViewModel.kt:2855`). Pager position is local; it does not move the
viewer when closing (the viewer stays on the page it was on).

## B6. Edge cases
- Rotation re-renders slides at the new size.
- A failed slide render shows black.
- Speaker notes are a separate sheet in the viewer (More ▸ Speaker notes, `office_slide_notes`), not shown
  while presenting.

---

## Screenshots
To be filled on the second pass.

## Rust port notes
| Kotlin piece | rust-glass widget | Notes |
|---|---|---|
| Reading Mode list | `scroll` + `list` | MISSING: lazy list with variable-height async items and "scroll to item after load" |
| Reflowed text | text rendering (labels) | needs wrapping paragraphs with per-paragraph size/weight/line height |
| Pinch / double-tap text size | none | MISSING: pinch gesture recogniser |
| Hint | `toast` | |
| Reading Mode blocked dialog | `dialog` | |
| Present pager | `scroll` (paged) / `drag` | MISSING: a horizontal pager with snap |
| Close button over slide | `button` (glass circle, white ink) | refracts the slide layer |
| Counter | label | |
| Full-screen / hide system bars | `window` | platform layer |
