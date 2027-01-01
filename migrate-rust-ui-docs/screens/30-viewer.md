# 30 · Document viewer (reading side)

Paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`.
Rust paths start with `engine/mobile/` (under `D:\clearPDF_V2\`). String ids are given with their
English text from `android/app/src/main/res/values/strings.xml` (cited as `strings.xml:N`).

Related docs: text selection and Find are in `31-viewer-text-selection-and-search.md`; the Pages
grid and the long-press page menu in `32-pages-screen.md`; Reading Mode and Present in
`33-reading-and-present-modes.md`; the bottom dock and More tools in `34-quick-tools.md`.
The annotation tools (Comment, Markup, Draw, Text, Fill & Sign, Edit), their sub-toolbars and the
viewer sheets (More, View settings, Bookmarks, Info, ...) belong to other docs; they are only named
here where the reading side calls them.

---

## 1. Purpose

The viewer shows one open document (PDF, Word, slides; a workbook goes to `SheetViewer` instead,
`ui/ClearApp.kt:315-316`) as rendered pages on a grey "desk", with a floating glass top row and a
floating glass bottom dock that hide and show with a tap.

### Entry points (all call `AppViewModel.open(uri, ...)`, `ui/AppViewModel.kt:147`)
| From | Call | Cite |
|---|---|---|
| Recent / Files rows | `open(Uri.parse(r.uri))` | `ui/AppViewModel.kt:3447` |
| The system Open picker | `FilePickKind.Open -> open(uris.first())` | `ui/AppViewModel.kt:2334` |
| Another app (Open with, share) | `vm.open(uri, fromOtherApp = true, copy = local, fromPreview)` | `MainActivity.kt:219-220` |
| Home screen widget (recent) | `vm.open(Uri.parse(it))` | `MainActivity.kt:209` |
| "Open" action on a saved-to-Downloads toast | `tell(saved, "Open") { open(uri) }` | `ui/AppViewModel.kt:2380` |
| Other tool results (create, duplicate, export) | `open(uri)` | `ui/AppViewModel.kt:1028, 2577, 2602, 2748, 3659` |

`open` copies the file to a working copy first (`engine/DocumentFiles.kt:34-54`) and keeps
persistable access (`engine/DocumentFiles.kt:157-161`), then `openFile` (`ui/AppViewModel.kt:226-283`).
A mind map (.opml) and an image do not open in the viewer (`ui/AppViewModel.kt:228-247`).

The document then rises over the desk with `Reveal` (`ui/ClearApp.kt:226, 439-483`):
- scale `0.3 + 0.7·v`, alpha `min(1, v·2.5)`, corner radius `(1−v)·44 dp`, clip while `v < 1`
  (`ui/ClearApp.kt:473-480`);
- transform origin = the last touch point in window pixels (`LastTouch`, set by `MainActivity`), or the
  centre when unknown (`ui/ClearApp.kt:470-472`);
- open: spring damping 1.0, stiffness `MotionSettings.stiffness(260)`, visibility threshold 0.001
  (`ui/ClearApp.kt:451`); close: `Fluid.dismiss()` = tween 260 ms × user duration, user ease curve
  (`ui/ClearApp.kt:453`, `ui/glass/Motion.kt:158`).
- While fully covering, the desk is not drawn at all (`ui/ClearApp.kt:196`).
- From Quick Preview the desk is replaced by a plain `pdfColors.desk` fill until covered
  (`ui/ClearApp.kt:216-224`).

### Exits
| Exit | What happens | Cite |
|---|---|---|
| Top-bar Back (no tool, no Find) | `vm.closeDocument()` | `ui/viewer/ViewerScreen.kt:404-408` |
| System Back with a selection | clears the selection | `ui/viewer/ViewerScreen.kt:218-220` |
| System Back while Find is open | closes Find (`closeSearch`) | `ui/viewer/ViewerScreen.kt:221, 578-581` |
| System Back with a tool | `vm.leaveTool(doc)` | `ui/viewer/ViewerScreen.kt:222` |
| System Back otherwise | `vm.closeDocument()` (app-level handler) | `ui/ClearApp.kt:162` |
| Opened by another app | after close, `leave` fires and the activity finishes back to that app | `ui/AppViewModel.kt:316, 140` |

`closeDocument` (`ui/AppViewModel.kt:302-318`): leaves any tool; if the document is dirty or not
written back and it can't be saved, shows the read-only prompt (Save a copy / Discard,
`ui/ClearApp.kt:504-510`) and stays; else saves, closes the engine document, resets Reading Mode and
refreshes Recent. There is no "save changes?" prompt.

---

## 2. Layout

### 2.1 Host
`Viewer` (`ui/ClearApp.kt:302-321`):
- Full-screen `Box` filled with `pdfColors.desk` (`ui/ClearApp.kt:305`).
- Inner box padded by horizontal insets: with "status bar in documents" on, only the navigation
  bar's horizontal inset; else `safeDrawing` horizontal, and the inner box is filled with
  `pdfColors.surface` (`ui/ClearApp.kt:306-309`).
- `ProvideScreenInk` and `LocalGlassSurface = clear.glass` so every viewer glass wears the theme's
  glass wash at the user's tint (`ui/ClearApp.kt:311-314`).

| Colour | Light | Dark | Cite |
|---|---|---|---|
| desk (behind pages) | `#DCE3EE` | `#090A18` | `ui/theme/ClearTheme.kt:135, 160` |
| surface | `#F5F7FB` | `#12132B` | `ui/Theme.kt:92` |
| page edge (1 px line round each page) | `#000000` @ 0x1F (12 %) | transparent | `ui/Theme.kt:100` |
| ink (`clear.ink`) | `#172033` | `#EEF1FF` | `ui/theme/ClearTheme.kt:87-88, 128, 153` |
| inkSoft | ink @ 64 % | ink @ 68 % | `ui/theme/ClearTheme.kt:129, 154` |
| Candy.Sky (accent, Done, dock "lit") | `#0A84FF` | same | `ui/theme/*.kt:35` |

### 2.2 Z-order inside `ViewerScreen` (back to front, `ui/viewer/ViewerScreen.kt:231-545`)
1. **Pages layer**, recorded as `pagesBackdrop` (every glass control refracts the pages, never the
   wallpaper, `ui/viewer/ViewerScreen.kt:226-234`): `PageCanvas` (`:242-299`) or, in Reading Mode,
   `ReadingModeContent` on a `c.desk` fill (`:234-241`). No fill of its own otherwise; the canvas
   paints the desk (`:229-231`).
2. Tool layer and in-page editors: `ToolLayer`, `EditOverlay`, `TextEntry` prompts, `FieldEditor`,
   Fill & Sign drag overlay and element menu (`:304-314`).
3. Scrubber (continuous) or horizontal scrubber (single page), and the desktop zoom buttons, in a
   box padded by the horizontal cutout when the status bar shows (`:317-347`).
4. `HintToast` (tool start hint) (`:349`).
5. File-name chip (`:353-375`).
6. Top bars column (`:378-461`).
7. Bottom column: success banner + bottom dock + navigation spacer (`:464-489`).
8. `ToolSheets` (`:492`), `WordEditLayer` (`:495`).
9. Text selection handles, lens, menu (`:498-503`).
10. `SheetHost` sheets (`:506-520`), comment list (`:521`), page menu (`:522`), Add image sheet
    (`:523-530`), note / voice / mic dialogs (`:531-533`), comment panel and drag (`:534-540`),
    reply (`:541`), Read Aloud bar (`:542`), Go to page dialog (`:543`), Pages screen (`:544`).

Items 2-10 are inside `CompositionLocalProvider(LocalBackdrop provides pagesBackdrop)` (`:302`).

### 2.3 System bars and insets
- `DisposableEffect(barsVisible, statusBar, dark)` (`ui/viewer/ViewerScreen.kt:110-128`):
  - behaviour `BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE` (`:114`);
  - status bar shown only when Extra Features ▸ status bar in documents is on **and** the viewer's
    bars show; otherwise hidden (a black band at the camera) (`:118`);
  - navigation bar shown with the viewer's bars, hidden without them (`:119`);
  - light status icons only when the status bar shows and the theme is light (`:122`); light
    navigation icons when the theme is light (`:123`);
  - on dispose, all system bars shown again (`:125-127`).
- With the status bar setting on, non-page chrome keeps clear of a side camera:
  `windowInsetsPadding(displayCutout.only(Horizontal))` (`:132-134`).
- Page area padding (`:139-156`):
  - `statusPx = max(statusBars.top, displayCutout.top)`; `navPx = navigationBarsIgnoringVisibility.bottom`;
  - `TopBarHeight = 64 dp` (`ui/viewer/ViewerBars.kt:89`); `BottomBarHeight = QuickBarHeight = 76 dp`
    (`ui/viewer/ViewerBars.kt:92, 98`);
  - `doc.viewer.setPadding(top = 0, bottom = bottomPx + navPx)` (or `navPx` alone in Reading Mode).
    The first page starts at the very top under the camera; the top glass floats over it (`:150-155`).
    The padding is the same whether bars show or not, so pages never jump (`:136-138`).
  - `quickExtraPx` exists for a large-font dock but is never written in this file (only initialised
    to 0, `:143`): unclear whether anything sets it.
- Keyboard: the bottom column takes `imePadding()` only while a paragraph is being edited or a Word
  document is being typed in (`:464`). Find's field does not move the pages; Find waits 180 ms before
  focusing so the pill can morph first (`ui/viewer/ViewerBars.kt:279-283`).
- Top column: a spacer `statusPx` tall, then `GlassBars(fromTop = true)` (`:378-381`).
- Bottom column ends with a spacer the height of the navigation bar, only while bars show (`:488`).

### 2.4 Top row: `ViewerTopBar` (`ui/viewer/ViewerBars.kt:107-188`)
Row: full width, height 64 dp, horizontal padding 12 dp, items centred vertically, 8 dp apart
(`:129-133`). All glass refracts the pages (`pagesBackdrop`).

Plain viewing (no tool), left to right:

| # | Element | Spec | Tap | Cite |
|---|---|---|---|---|
| 1 | Back | `GlassBackButton`: 40 dp glass circle, `BackArrow` glyph (Material arrow_back_ios_new path) 16 dp, label `common_back`; acts a beat after the press (`rememberBeat`) | Find open → close Find; tool → leave tool; else close document | `ui/viewer/ViewerBars.kt:137`, `ui/glass/Buttons.kt:324-336`, `ui/viewer/ViewerScreen.kt:404-408` |
| 2 | Title pill | `GlassPill` height 48 dp, horizontal padding 16 dp, weight 1, spacing 8 dp | opens / closes the document Info sheet (`ViewerSheet.Info`) when `contentAlpha > 0.5` | `ui/viewer/ViewerBars.kt:140-146`, `ui/viewer/ViewerScreen.kt:412` |
| 2a | Title | `doc.title` (file name without extension, `ui/OpenDocument.kt:90`); `ClearType.Title` (weight 700, tracking −0.2 sp) at 15.5 sp / 19 sp line; ink = glass ink; 1 line, ellipsis | | `ui/viewer/ViewerBars.kt:150`, `ui/theme/ClearTheme.kt:287` |
| 2b | Subtitle | `desk_page_of` "Page %1$d of %2$d" (current page + 1, capped at count); `ClearType.Caption` (11.5 sp / 15 sp, normal) at ink 72 % alpha | | `ui/viewer/ViewerScreen.kt:398`, `ui/viewer/ViewerBars.kt:151`, `strings.xml:1315` |
| 2c | Find glyph | `BarGlyphButton` 36 dp (no glass of its own, press scale 0.88), Lucide `Search` 19 dp in ink; label `viewer_find_in_document` "Find in document"; enabled when `contentAlpha > 0.5`; absent in Reading Mode | clears selection, opens Find, closes any sheet | `ui/viewer/ViewerBars.kt:153-157`, `ui/viewer/ViewerScreen.kt:413-417`, `ui/glass/Buttons.kt:341-347` |
| 3 | Undo | only when the document can undo: `UndoMenuButton` = `GlassCircle` 40 dp, `Undo2` 20 dp, label `viewer_undo_or_redo` "Undo or redo" | opens a `GlassMenu` anchored on it: "Undo %1$s" (`viewer_undo_named`) / "Redo %1$s" (`viewer_redo_named`), or plain Undo / Redo | `ui/viewer/ViewerBars.kt:169-173, 232-257` |
| 4 | Share | `GlassCircle` 40 dp, `Share2` 19 dp, label `common_share` "Share" | `vm.share(doc)` | `ui/viewer/ViewerBars.kt:174-176`, `ui/viewer/ViewerScreen.kt:418` |
| 5 | More | `GlassCircle` 40 dp, `Ellipsis` 21 dp, label `common_more_options` "More options"; alpha 0 while its menu is morphed out of it | opens the More menu morphing out of the circle (`MorphButtonSurface`); tapped again closes it | `ui/viewer/ViewerBars.kt:177-185`, `ui/viewer/ViewerScreen.kt:419-429`, `ui/viewer/ViewerSheets.kt:133-139` |

The undo labels: when a tool keeps its own history (`doc.localUndo`, Draw) the label is
`viewer_undo_drawing` "Drawing"; else the engine's `doc.info.undo` / `redo` text
(`ui/viewer/ViewerScreen.kt:402-403, 431-432`).

With a tool active (`toolActive`):
- Item 1 becomes a candy `GlassCircle` tinted `Candy.Sky` with a white `Check` 18 dp, label
  `common_done` "Done", except in the Comment tool, which keeps the Back arrow (`doneIsCheck = tool
  != Comment`) (`ui/viewer/ViewerBars.kt:134-138`, `ui/viewer/ViewerScreen.kt:401`).
- Title pill shows a 9 dp `Candy.Sky` dot and the tool's title (only Edit has one: `common_tool_edit_pdf`
  "Edit PDF"); no subtitle, no Find glyph (`ui/viewer/ViewerBars.kt:148-157`, `ui/viewer/ViewerScreen.kt:399`).
- Share and More go; Undo and Redo show as two separate 40 dp circles (`Undo2` / `Redo2` 20 dp), each
  only when possible (`ui/viewer/ViewerBars.kt:159-167`).

When a form-field action bar is active (`vm.fieldActions != null`) `FieldTopBar` replaces the whole row
(`ui/viewer/ViewerScreen.kt:395-396`); see the forms doc.

`contentAlpha = 1 − searchProgress` fades the pill, Undo, Share and More while Find morphs in
(`ui/viewer/ViewerScreen.kt:430`, `ui/viewer/ViewerBars.kt:143, 171, 174, 182`).

### 2.5 The More menu (opened by item 5)
Built in `MoreSheet` (`ui/viewer/ViewerSheets.kt:87-140`), rows in order (each a `GlassMenuItem`):
Add / Remove star; Add / Remove bookmark (current page); Read aloud; Present + Slide notes (slides) or
Edit PDF (PDF); Print; View settings; Night Mode on/off; Pages; Bookmarks & contents; Attachments (only
if any); Comment list and Signatures (PDF only); Export as, Compress, Combine, Set password, Save a copy
(PDF only); "Undo …" / "Redo …" when available (`ui/viewer/ViewerSheets.kt:100-131`). The sheets
themselves are documented elsewhere.

### 2.6 Bottom dock
Inside `GlassBars(barsVisible && !searching && !readingMode, fromTop = false)` (`ui/viewer/ViewerScreen.kt:466`):
- Word document being typed: `WordEditDock` (`:468-469`).
- No tool: `QuickToolbar` (see `34-quick-tools.md`) (`:470-481`).
- A tool: `ToolSubToolbar(vm, doc)` (`:482-484`).
- The whole bottom column is absent while Read Aloud plays (its own bar takes the place) or while
  field actions show (`:462-464`).

Success banner over the dock (`SuccessBannerView`, `ui/viewer/ViewerScreen.kt:725-746`):
| Part | Value |
|---|---|
| Background | `#12805C`, full width, padding start 16, end 8, top 12, bottom 4 dp (`:732`) |
| Icon | Lucide `CircleCheck` 22 dp white, top padding 2 dp; then 14 dp gap (`:734-735`) |
| Text | white 17 sp / 22 sp line, weight 1 (`:736`) |
| Close | `BarIcon(X)` 40 dp white, label `viewer_close` "Close" (`:737`, `strings.xml:425`) |
| Undo | text `common_undo` "Undo", white 17 sp SemiBold, end-aligned, padding 24 × 12 dp; closes and runs undo (`:739-744`) |
| Auto-close | after 8000 ms (`:728-731`) |

### 2.7 File-name chip
Shown 900 ms after the document opens, for 2000 ms, only with no tool (`ui/viewer/ViewerScreen.kt:353-361`).
- Position: top centre, `statusPx + 64 dp + 10 dp` from the top (`:362`).
- Default `fadeIn()` / `fadeOut()` (`:363`).
- Row height 32 dp, corner 5 dp, fill `#FFFFFF` @ 0xCC (80 %), 0.5 dp border `#F5F5F5`, horizontal
  padding 8 dp (`:366-368`).
- Title `doc.title` minus ".pdf", `#202020`, 13 sp, 1 line; 4 dp gap; "PDF" `#202020` 11 sp (hard-coded,
  even for office files) (`:371-373`).

### 2.8 Tool hint toast
When a tool starts, `toolHint` text for 2500 ms, only the first 4 times per tool key
(`ui/viewer/ViewerScreen.kt:185-192`, `ui/viewer/ToolPrefs.kt:87-92`). Texts: `viewer_hint_highlight`
"Drag across the text to highlight it", `viewer_hint_underline`, `viewer_hint_strikethrough`,
`viewer_hint_draw` "Draw with one finger, scroll with two", `viewer_hint_comment` "Tap where the
comment goes", `viewer_hint_text` "Tap to add text", `viewer_hint_fill_sign` "Tap where you want to
fill in text" (Fill & Sign only on a document with no form fields) (`ui/viewer/ViewerScreen.kt:559-570`,
`strings.xml:410-416`).
Drawing: `HintToast` centred, `ClearType.Label` (13 sp / 18 sp, Medium) in `clear.ink`, outer horizontal
padding 24 dp, glass `Capsule` with `clear.frost`, blur 12 dp, inner padding 18 × 11 dp; enter
`fadeIn(Fluid.quick)` + `scaleIn(GlassMotion.morph, from 0.88)`; exit `fadeOut(Fluid.dismiss)` +
`scaleOut(Fluid.dismiss, to 0.96)` (`ui/Components.kt:446-464`).

### 2.9 Phone vs tablet / landscape / desktop
- The dock holds 5 / 6 / 8 tools at width < 460 / ≥ 460 / ≥ 768 dp (`ui/viewer/ViewerBars.kt:349-353`).
- Single-page mode on a wide viewport (`viewW > viewH·1.15`) fits pages by width and scrolls down them
  (`ui/viewer/DocLayout.kt:86-95`).
- Desktop (Samsung DeX, `FEATURE_PC`, ChromeOS ARC) shows zoom buttons (`ui/viewer/ZoomButtons.kt:55-65`), §3.6.
- No other tablet-specific layout in these files.

---

## 3. Components

### 3.1 `GlassBars` (show / hide of both bars) — `ui/viewer/ViewerBars.kt:195-229`
- Progress `p` animates to 1 with `GlassMotion.unfold()` (spring damping `damping(0.68)`, stiffness
  `stiffness(420)`, rest 0.0005; both scaled by Settings ▸ Motion) and to 0 with `Fluid.dismiss()`
  (tween 260 ms × duration, user ease) (`:198-200`, `ui/glass/Motion.kt:204, 158`).
- Drawn in a `floatingLayer` (moves as a finished texture, glass not re-blurred per frame) (`:207-219`):
  - `translationY = ±(away·height·0.8 − over)`, `away = max(0, 1−p)`, `over = max(0, p−1)·10 dp`
    (overshoot only toward the screen middle); top bar moves up (−), bottom bar down (+);
  - `scale = 0.94 + 0.06·clamp(p)`, origin top-centre (top bar) / bottom-centre (bottom bar);
  - `alpha = clamp(p, 0, 1)`.
- Removed from composition once `!visible && p ≤ 0.002` (`:204-206`).
- While leaving, a full-size overlay consumes every pointer event so it takes no taps (`:222-227`).

### 3.2 Page canvas — `PageCanvas` (`ui/viewer/PageCanvas.kt:79-288`)
Parameters set by the viewer (`ui/viewer/ViewerScreen.kt:242-299`):
- `gap` = 4 device pixels (light) or 3 (dark) between pages (`:247`; note `3f.toDp()` is 3 px);
- `margin` = 0 (default, `ui/viewer/PageCanvas.kt:87`);
- `gesturesEnabled` only with no tool or the Edit tool (`ui/viewer/ViewerScreen.kt:232, 248`);
- `look = CanvasLook(background = desk, pageShadow = pageEdge, invert = nightMode)` (`:216`).

Draw order per frame (`ui/viewer/PageCanvas.kt:278-286, 315-342`):
1. fill the whole canvas with the desk colour;
2. for every visible page: a 1 px outset rectangle in `pageShadow`, then the paper (white, or black in
   Night Mode), then the base image, then the ready tiles of the current detail level;
3. the overlay lambda (§3.7).
Images use `FilterQuality.Medium`, destination rounded to whole pixels (`:357-369`).
Night Mode colour matrix: each channel = 255 − (R+G+B)/3 (inverted grey), alpha unchanged (`:344-355`).
The canvas is keyed on `look` so a Night Mode change replaces the draw block (`:276-279`).

### 3.3 Scrubber (continuous / two pages, ≥ 3 pages) — `ui/viewer/ViewerOverlays.kt:96-148`
- Shown when `indicatorVisible && !searching` or while dragging; not in Reading Mode
  (`ui/viewer/ViewerScreen.kt:318-336`).
- Fade in tween 150 ms, fade out tween 300 ms, aligned top-end (`ui/viewer/ViewerOverlays.kt:106`).
- Track: full height minus `top = statusPx + 64 dp` and `bottom = padBottom`, plus 8 dp each end (`:107`).
- Pill: height 32 dp, min width 40 dp (52 dp for 3+ digit numbers); shape rounded on the left only
  (top-start and bottom-start 16 dp, right edge flush with the screen); `glass` with wash
  `#0D0D10` @ 64 % (dark) or white @ 76 % (light), blur 2 dp (`:115-125`).
- Y = `scrollY / maxScroll · (track − 32 dp)` (`:110-112, 118`).
- Label: current page + 1, `c.text`, 15 sp, padding start 12 / end 10 dp (`:113, 144`).
- Accessibility: `viewer_page_of` "Page %1$d of %2$d" (`:114, 141`, `strings.xml:429`).
- Tap → Go to page dialog (`:126-128`, `ui/viewer/ViewerScreen.kt:335`).
- Drag: new fraction = old + dy/(track − pill), scroll set to fraction·maxScroll; each drag refreshes
  `lastMoved` so it stays (`ui/viewer/ViewerOverlays.kt:129-140`, `ui/viewer/ViewerScreen.kt:334`).
- No haptics on this one.

### 3.4 Horizontal scrubber (single-page mode, ≥ 3 pages) — `ui/viewer/ViewerOverlays.kt:469-548`
- Same visibility rule (`ui/viewer/ViewerScreen.kt:320-327`); enter `fadeIn(Fluid.quick)` (260 ms),
  exit `fadeOut(Fluid.fade)` (200 ms, Soft ease) (`ui/viewer/ViewerOverlays.kt:487-490`).
- Box: padding start/end 24 dp, bottom `padBottom + 12 dp`, height 36 dp, aligned bottom-centre (`:491`).
- Hairline track: full width, 2 dp tall, `ChromeCapsule`, ink @ 22 % (`:502-504`).
- Pill: 52 × 32 dp, `glassBar(ChromeCapsule)` with adaptive ink; x = `currentPage/(n−1)·(track−52 dp)`
  (`:493-495, 505-515`). Label: page + 1, `ClearType.Label` SemiBold, glass ink (`:540-544`).
- Lifts to scale 1.12 while dragged on `GlassMotion.pop()` (damping `damping(0.45)`, stiffness
  `stiffness(500)`) (`:483-486, 509-512`).
- Drag start: haptic `Feel.Press` (primitive tick 0.45, fallback `VIRTUAL_KEY`) (`:519-523`,
  `ui/glass/Haptics.kt:96, 117`). Each page change during the drag: `goToPage` + `Feel.Tick`
  (primitive tick 0.8, fallback `CLOCK_TICK`) (`:528-533`, `ui/glass/Haptics.kt:97, 118`).
- Tap → Go to page. Accessibility `viewer_page_of`.

### 3.5 Go to page dialog — `GoToPageDialog` (`ui/viewer/ViewerOverlays.kt:150-193`)
- `PdfDialog`, title `viewer_go_to_page` "Go to page", confirm `common_ok` "OK", enabled when text is
  not empty (`:170`).
- Caption `viewer_go_to_page_range` "1 - %1$d" in `textSecondary` 14 sp, then 10 dp (`:172-173`).
- `PdfField` placeholder `viewer_enter_page_number` "Enter page number"; digits only, max 6 chars;
  number keyboard, IME action Go; focused on show (`:154-157, 174-178`).
- Invalid number (not 1..N): field turns error state and clears (`:159-165`).
- Valid: remembers the jump (`rememberJump`), `goToPage(n−1)`, dismiss (`:166-168`).
- "Back to page %1$d" (`viewer_back_to_page`) link in accent colour, 4 dp vertical padding, shown when a
  jump happened in the last 30 minutes (`PREVIOUS_PAGE_MS`); tap goes back and forgets it
  (`:158, 179-190`, `ui/viewer/ViewerController.kt:117-123, 131`).

### 3.6 Desktop zoom buttons — `ui/viewer/ZoomButtons.kt`
- Only on a desktop (`isDesktop`: DeX via `SEM_DESKTOP_MODE_ENABLED` reflection, `FEATURE_PC`, or
  `org.chromium.arc.device_management`) and not in Reading Mode (`:55-65`, `ui/viewer/ViewerScreen.kt:339`).
- Visible with no tool, no Find, and either bars visible or a recent "poke" (`ui/viewer/ViewerScreen.kt:341`).
- Pokes: mouse hovering within 100 dp of the right and 172 dp of the bottom; Ctrl+wheel zoom; hovering
  the buttons. Each poke shows them for 2500 ms (`:44-49, 69-88`, `ui/viewer/ViewerScreen.kt:275-280, 344`).
  Bars hiding hides them at once (`ui/viewer/ViewerScreen.kt:215`).
- Column, padding end 50 dp, bottom `max(122 dp, padBottom + 12 dp)`, 9 dp apart, default fade (`:96-109`,
  `ui/viewer/ViewerScreen.kt:343`).
- Each: `GlassCircle` 40 dp, glyph 22 dp at alpha 1 or 0.38 when at the end of the range; Material plain
  tooltip with the label. Zoom in (`Plus`, `viewer_zoom_in` "Zoom in"), Zoom out (`Minus`, `viewer_zoom_out`)
  (`:110-136`). Each zooms one step (0.25) about the top-left `Offset.Zero` (`:111, 114`).

### 3.7 Things drawn over the pages (overlay) — `ui/viewer/ViewerScreen.kt:289-298`
In this order: form-field tints (no tool or Fill & Sign), signature badges (no tool), sticky notes (unless
comments hidden), the selected comment's ring, Read Aloud word, search hits, text selection, link flash.
- Search hits and selection: see doc 31.
- Link flash: rectangle `#B36B2E` @ 0x66 for 300 ms after a link tap (`:715-720`, `ui/AppViewModel.kt:531-535`).
- Sticky notes (`:664-713`): 21 dp bubble at any zoom (19 dp when selected); three round corners
  (radius w/2) and a tight lower-right corner (radius w·0.21). Rest: shadow `#000000` @ 0x33 offset
  (0.6, 1.2) dp, white edge 1.5 dp out, pale fill = colour·0.45 + 0.55, 2 dp outline in the note colour.
  Selected: filled with the colour plus two white 1.5 dp round-cap lines at 40 % and 60 % height.
  Colour: the note's, default `#FAD900`; in Night Mode `#212121`.
- Selected comment ring (`:631-662`): markup types none; Text notes three bubble outlines (white 1.4 dp,
  `#2680EB` 1.4 dp, white 0.7 dp); Sound three circles; others a 2 dp `#448AFF` rectangle 2 dp outside.

---

## 4. Interactions and motion

### 4.1 Tap dispatch on the page (`ui/viewer/ViewerScreen.kt:251-270`)
First match wins:
1. Word editing this document and a page point → place the caret (`vm.wordTap`).
2. A text selection exists → clear it.
3. Edit tool → `vm.editTap`.
4. A form field there → `vm.tapField`.
5. A comment there → `vm.tapComment`.
6. A link there → `vm.tapLink` (§6.4).
7. Read Aloud running, no tool → move the reading to the word there (slop 12 dp in points); if no word,
   toggle bars.
8. Single-page mode at zoom ≤ 1.01 and the tap in an edge strip (18 % of width, at most 150 px,
   `edgeTap`, `:549-557`) → previous / next page and hide the bars.
9. Else toggle the bars (`ctl.toggleBars()`; no-op while a tool, Find or a sheet is up,
   `ui/viewer/ViewerController.kt:80-86`).

### 4.2 Long press (`ui/viewer/ViewerScreen.kt:281-288`)
- Word editing → select the word.
- Else select the word under the finger (slop 12 dp converted to points). If there is no word, no tool
  and not Reading Mode → `vm.longPressPage`: an image there opens Edit PDF with the image selected;
  otherwise the page menu (`ui/AppViewModel.kt:1962-1974`, doc 32).
- Long-press timeout is the platform's (`detectTapGestures`, `ui/viewer/PageCanvas.kt:128-144`).

### 4.3 Double tap zoom (`ui/viewer/PageCanvas.kt:129-140`)
- Target: zoom < 0.99 → 1 (fit width); zoom < 1.6 → 2.5; else → 1.
- Animated `tween(250 ms)` (`DOUBLE_TAP_MS`, `:371`, default FastOutSlowIn easing), zooming about the tap point.
- Single page back at ≤ 1 re-centres on its page slot.
- The viewer hides the bars on a double tap (no tool, no Find) (`ui/viewer/ViewerScreen.kt:272`).

### 4.4 Double tap and drag zoom (`ui/viewer/PageCanvas.kt:184-237`)
A second down within the double-tap timeout and `scaledDoubleTapSlop` of the last short tap, then a
one-finger move past touch slop → zoom by `exp(dy·5/height)` about the first down point; also hides bars.
No fling after it (`:261`).

### 4.5 Pinch, drag, fling (`ui/viewer/PageCanvas.kt:177-274, 290-313`)
- Gesture starts after the pan exceeds touch slop or the pinch changes span by more than touch slop
  (`abs(1−zoom)·width/2 > slop`) (`:226`).
- Two or more fingers: zoom by the frame's zoom change about the centroid; pan applies too (`:238-245`).
- One finger: scroll; `onScroll` gets only what the page really moved (drives bar hide/show) (`:244-248`).
- Moved pointer changes are consumed once started (`:249`).
- After release:
  - after a pinch: no fling; if continuous zoom ended between 0.9 and 1.0 (`SNAP_TO_FIT`), animate to
    1.0 with tween 250 ms about the last centroid (`:263-268`, `ui/viewer/ViewerState.kt:82, 352`);
  - single page at zoom ≤ 1.01: spring (stiffness 600, default damping 1.0) to `snapTarget(vx)`;
    `|vx| > 400 px/s` (`SNAP_VELOCITY`) always turns a page; else the nearest page. Vertical scroll kept
    while settling; a new page starts at its top (`:291-301`, `ui/viewer/ViewerState.kt:210-220, 361`);
  - else fling with `splineBasedDecay` if speed ≥ 50 px/s; it stops when both axes hit an edge
    (`abs(left.x) > 0.5 && abs(left.y) > 0.5`) (`:302-312`).
- Any new press cancels a running fling or zoom animation (`:143, 188`).
- No overscroll effect: scroll is clamped (`ui/viewer/ViewerState.kt:229-237`).

### 4.6 Bars follow scrolling (`ui/viewer/ViewerController.kt:88-106`)
- Finger-direction dp: steady scroll of 36 dp toward the end hides the bars (`HIDE_TRAVEL_DP`); 18 dp
  back shows them (`SHOW_TRAVEL_DP`); a change of direction resets the count.
- At the top (`scrollY ≤ 8 px`) the bars always show (`ui/viewer/ViewerScreen.kt:250`).
- Locked (no change) while a tool, Find or a sheet is open (`:81, 96`).

### 4.7 Mouse, wheel, keyboard
- Wheel (`ui/viewer/PageCanvas.kt:146-176`): 100 px per notch (`WHEEL_STEP`); Ctrl + wheel = one zoom
  step about the pointer and pokes the zoom buttons; in single-page mode the wheel scrolls and, at the
  page's end, turns the page, at most once every 800 ms (`WHEEL_TURN_MS`).
- Mouse primary-button drag with no tool selects text (doc 31); secondary / middle buttons still pan
  (`:189-207`).
- Hover → zoom-button corner check (`:154`).
- Keyboard (only when Settings ▸ keyboard shortcuts is on, not in Reading Mode or a tool screen;
  `MainActivity.kt:165`, `ui/AppViewModel.kt:629-653`): Ctrl+P print; Ctrl + `=`/`+`/numpad + zoom in
  about the centre; Ctrl + `-`/numpad − zoom out; N or Page Down next page; P or Page Up previous page;
  arrows scroll 10 % of the viewport.

### 4.8 Page indicator timing
Any change of scrollX, scrollY or zoom sets `lastMoved` (`ui/viewer/ViewerScreen.kt:170-175`); the
scrubber shows for `INDICATOR_MS = 2000 ms` after it (`:176-182`, `ui/viewer/ViewerController.kt:127`).
The first emission on opening also shows it.

### 4.9 Zoom levels and limits (`ui/viewer/ViewerState.kt:344-362`)
| Value | Meaning |
|---|---|
| 1.0 | fit width (`MIN_ZOOM`); single-page minimum |
| 0.25 | continuous minimum (`ZOOM_OUT_LIMIT`) |
| 10 | maximum (`MAX_ZOOM`) |
| 0.25 | zoom step (buttons, Ctrl+wheel, Ctrl +/−) |
| 0.9 | pinch end between this and 1.0 springs back to 1.0 |
| 0.6 | below this whole pages use half-scale renders (`LOWRES_BELOW`, level −1) |
`zoomTo` keeps the focus point fixed and clamps (`:164-172`). Changing column count resets continuous
zoom to 1 (`:63-72`); switching mode resets zoom to 1 and keeps the page (`:131-137`).

---

## 5. Page geometry (`ui/viewer/DocLayout.kt`, `ui/viewer/ViewerState.kt`)

- Screen = layout × zoom − scroll (`ui/viewer/ViewerState.kt:22-25`).
- **Continuous** (`ui/viewer/DocLayout.kt:56-82`): one column (or two, "open book"); all pages share
  one scale so the widest fills `viewW − 2·margin` (two columns: each gets `(viewW − gap)/2`). Rows are
  centred horizontally; rows separated by `gap`; first row at `padTop`; total height ends with `padBottom`.
- **Single page** (`:83-106`): each page in its own slot one viewport wide, fitted whole into
  `viewW × (viewH − padTop − padBottom)` and centred; on a wide viewport (`viewW > viewH·1.15`) fitted
  by width instead and scrollable vertically.
- `clamp` centres the document on an axis where it is smaller than the viewport, else keeps scroll in
  range; a fitting single page stays at scrollY 0 (`ui/viewer/ViewerState.kt:229-237`).
- Current page: continuous = the page under 33 % of the viewport height; single = the slot under the
  centre (`:85-97`).
- Viewport resize (rotation, multi-window) keeps the same fraction of the anchor page in view
  (`:100-119`); single page resets zoom to 1.
- `goToPage` (continuous) puts the page top just under `padTop` (scaled by `min(zoom,1)`), or a given y
  in points (link targets) (`:175-192`).
- `showSpot(page, x, y, zoom)` restores a saved spot at the top-left (`:195-208`).

---

## 6. Rendering pipeline and backend

### 6.1 Requests (`ui/viewer/ViewerState.kt:285-342`)
Every change of zoom, scroll or layout recomputes the wanted list (`ui/viewer/PageCanvas.kt:115-120`),
most wanted first:
1. each visible page whole (base image);
2. when zoomed in (detail level > 0), the visible 512 px tiles of each visible page;
3. pages within 1.5 viewports beyond (0.5 when zoom < 0.6), whole.

| Item | Formula |
|---|---|
| Base scale (px per point) | `min(layoutScale·f, cap)`, f = 0.5 at zoom < 0.6 (level −1) else 1 |
| Cap | `maxScale·4 = 16 dp in px` per point (`ui/viewer/PageCanvas.kt:108-109, 118`) |
| Detail level | 0 if zoom < 1.2, else `ceil(ln zoom / ln √2)`, at least 1 |
| Tile scale | `min(layoutScale·√2^level, cap)` |
| Tile size | 512 × 512 device pixels (`TILE`), edge tiles cropped |
| Tile key | `ImageKey(page, gen, level, row·cols + col)` |
`gen` = `doc.info.generation`, so any edit asks for new pixels (`ui/viewer/PageImages.kt:19-25`).

### 6.2 Workers and cache (`ui/viewer/PageImages.kt`)
- 2 coroutine workers (`:47, 66`) on `engine.renders` = `Dispatchers.Default.limitedParallelism(2)`
  (`engine/Engine.kt:27`).
- Each takes the first wanted key not cached, not in flight, not failed (`:107-111`), calls
  `session.renderPage(doc, page, scale, tile)` (`:122`) and converts premultiplied RGBA to an
  `ARGB_8888` bitmap (`engine/Engine.kt:90-95`).
- Engine: `render_page(doc, page, scale, tile)` rejects non-positive scale, delegates office documents
  to their engine, hides sticky notes (the app draws them) and hidden comments
  (`engine/mobile/src/lib.rs:678-700`); `TileRect {x, y, width, height}` in device pixels at that scale
  (`engine/mobile/src/lib.rs:148-155`).
- LRU cache (`LinkedHashMap` access order) up to `budgetBytes` (`:50, 149-161`); never evicts keys
  wanted now. Budget = `largeMemoryClass/4` MB clamped to 32..192 MB (`ui/AppViewModel.kt:104-109`;
  the comment says "an eighth" but the code divides by 4).
- A page's newest whole-page image is kept as a stand-in while a newer generation renders; draw falls
  back base(level) → base(0) → latest base (`:83-84, 136-139`, `ui/viewer/PageCanvas.kt:322`).
- Every arrival bumps `version`, which the canvas reads to redraw (`:58-60, 142`, `ui/viewer/PageCanvas.kt:281`).
- A failed render is logged (`Log.w("Artefact", ...)`) and put in `failed`; it is not retried until
  `clear()` (`:125-128`). Nothing is shown to the user; the page stays blank paper.
- `trim(keep)` exists but no caller was found in the app (grep for `images.trim` found none): unclear.
- Closing the document cancels the workers and drops images (`:69-73`, `ui/AppViewModel.kt:372`).

### 6.3 Opening, password, loading, errors
- Loader: only if opening takes more than 350 ms, a `GlassOverlay` with a 76 dp `GlassLoader`
  centred (`ui/ClearApp.kt:288-297, 323-329`).
- `openFile` (`ui/AppViewModel.kt:248-283`): saves and closes any open document, `session.open(path,
  password)`, builds `PageImages`, works out `writable` (`DocumentFiles.canWrite`,
  `engine/DocumentFiles.kt:136-143`), loads widgets, comments, links of every page and signatures
  (`:432-439`), applies saved Night Mode, page mode and two-pages, restores Reading Mode for a file left in
  it, announces signatures, tells "PPT text only" for .ppt/.pps/.pot, then records Recent.
- **Password prompt** (`ui/ClearApp.kt:546-576`): `NeedsPassword` → dialog; `WrongPassword` → dialog in
  the wrong state (`ui/AppViewModel.kt:276-279`).
  - `GlassDialog`, title `root_enter_password` "Enter password", icon Lucide `LockOpen`, accent
    `Candy.Grape` `#5E5CE6`, confirm `common_ok` "OK", dismiss `common_cancel` "Cancel".
  - Body `root_password_body` "%1$s is protected. Please enter the password to open the document." with
    the file name in italics; `ClearType.Body`, `inkSoft`; then 14 dp.
  - `GlassTextField` label `common_password` "Password", masked, password keyboard, IME Done (submits if
    not empty), auto-focused; error (tomato) when wrong and still empty.
  - OK with an empty field re-shows the dialog in the wrong state (`ui/AppViewModel.kt:210-214`).
  - Cancel: nothing opens (`:209`).
- **Errors** go to the snackbar / toast channel (`tell`, `ui/AppViewModel.kt:111-113`), shown as a
  `GlassToast` 92 dp above the bottom over a document (`ui/ClearApp.kt:276-282`):
  - file moved/deleted: opens the app's own copy if one exists ("msg_opened_own_copy"), else removes it
    from Recent and tells `msg_file_moved` (`ui/AppViewModel.kt:164-176`);
  - access revoked (`SecurityException`): same with `msg_file_access_lost` (`:177-191`);
  - other: `userMessage` (`files_error_needs_password` "This document is protected by a password.",
    `common_wrong_password` "The password is incorrect.", else the message or `files_error_generic`
    "Something went wrong.") (`engine/Engine.kt:97-103`, `strings.xml:64, 1268-1269`).
  - engine not started: `msg_engine_not_started` (`ui/AppViewModel.kt:155`).

### 6.4 Links (`ui/AppViewModel.kt:522-572`)
- Hit test in points against `doc.links[page]`; flash 300 ms.
- Internal: remember the jump (for "Back to page"), `goToPage(target, top)`.
- `mailto:` / `tel:` → `ACTION_VIEW` intent at once; any other URI → "Open web page" dialog
  (`root_open_link_title` "Open web page", body `root_open_link_body` "Do you want to open the page at
  %1$s?" with scheme://host[:port], icon `Link`, accent Sky; Open / Cancel) (`ui/ClearApp.kt:511-517`).

### 6.5 Share (`ui/AppViewModel.kt:592-627`)
Commits pending ink, refreshes, saves, copies the file into `cache/share/<nanotime>/` through the
FileProvider authority `<package>.files` (`engine/DocumentFiles.kt:163-186`), sends `ACTION_SEND` with
the document's MIME (`DocumentTypes.mimeOf`), subject `msg_share_subject` "Emailing %1$s", through
`Intent.createChooser`. A full phone gives `files_error_share_no_space`.

### 6.6 Saving and closing
`save` (`ui/AppViewModel.kt:393-421`): engine `doc_save` (or `saveOffice`) into the working copy, then
`writeBack` over the `content://` source (`engine/DocumentFiles.kt:151-154`) or a file copy. Saved on
pause (`ui/AppViewModel.kt:382-386`) and on close. `saveAndClose` stores the reading spot first
(`:346-368`); `closeQuietly` closes the engine doc, workers, Find, and drops the working copy
(`:370-379`).

### 6.7 Threading
| Work | Dispatcher | Cite |
|---|---|---|
| tools, open, word/glyph lookups | `commands` = IO, parallelism 1 (in order) | `engine/Engine.kt:24, 33` |
| page renders and tiles | `renders` = Default, parallelism 2 | `engine/Engine.kt:27` |
| Find, thumbnails | `thumbnails` = Default, parallelism 1 | `engine/Engine.kt:30` |

---

## 7. State

| Field | Where | Meaning |
|---|---|---|
| `barsVisible`, `tool`, `sheet`, `searching`, `nightMode`, `lastMoved`, `pagesOpen`, `goToPage`, `previousPage/At` | `ui/viewer/ViewerController.kt:46-78` | per-document viewer state |
| `zoom`, `scrollX/Y`, `mode`, `columns`, `padTop/Bottom`, `viewW/H` | `ui/viewer/ViewerState.kt:27-60` | page view |
| `vm.document` | `ui/AppViewModel.kt:83` | the open document |
| `vm.readingMode` | `ui/AppViewModel.kt:907` | Reading Mode showing |
| `vm.pendingPage`, `vm.pendingSpot` | `ui/AppViewModel.kt:286-289` | page / (x, y, zoom) to restore once laid out; consumed when `viewW > 0` (`ui/viewer/ViewerScreen.kt:158-168`) |
| Recent entry `lastPage`, `lastX`, `lastY`, `lastZoom`, `reading` | written `ui/AppViewModel.kt:353-360`, read `:264, 270-271` | reopen where left (top-left spot and zoom, continuous only) |

SharedPreferences `"app"` (`ui/AppViewModel.kt:809`): `pageMode` ("continuous"/"single"), `nightMode`,
`twoPages`, `statusBarInDocuments`, `searchCount`, `keepScreenOn`, `keyboardShortcuts`
(`ui/AppViewModel.kt:910-1006`). SharedPreferences `"tools"`: per-tool hint counters `hint.<tool>`
(`ui/viewer/ToolPrefs.kt:87-92`).

Process death: the open document lives only in the ViewModel; the `SavedStateHandle` keeps only the scan
in progress (`ui/AppViewModel.kt:65-72`). After process death the viewer is not restored (no other saved
state found).

Keep screen on: while a document is open and touched in the last 30 minutes, if the preference is on
(`MainActivity.kt:154`).

---

## 8. Edge cases
- **Password PDFs**: dialog above; printing uses an unlocked temporary copy (`ui/AppViewModel.kt:672-692`).
- **Read-only source**: changes stay in the working copy; on close, Save a copy / Discard (`ui/ClearApp.kt:504-510`).
- **Permissions**: tools refuse with `doc.info.readOnlyReason` or `msg_tool_blocked_security` "This tool
  is not available due to the document's security settings." (`ui/AppViewModel.kt:483-493`).
- **Office documents**: open for reading; dock shows the Word or Slides set (doc 34); workbooks go to
  `SheetViewer`.
- **Fewer than 3 pages**: no scrubber (`ui/viewer/ViewerScreen.kt:320, 328`).
- **Huge files**: only visible pages and a small margin render; the cache is budgeted; the Find search is
  incremental (doc 31). Every page's links are loaded at open in one engine call loop (`ui/AppViewModel.kt:435-437`),
  which grows with page count.
- **Rotation / multi-window**: `setViewport` keeps the anchor spot; single page resets to zoom 1.
- **Render failure**: page shows blank white paper, logged only.
- **Dark mode**: desk and page edge change; the page itself is white unless Night Mode inverts it.
- **RTL**: nothing in these files mirrors the layout (no RTL handling found).
- **Large font**: top-bar texts are single-line with ellipsis; `quickExtraPx` hook is unused (see §2.3).

## 9. Screenshots
To be filled on the second pass.

## 10. Rust port notes
| Kotlin piece | rust-glass widget | Notes |
|---|---|---|
| Page canvas, pinch/fling/double-tap | none (custom) | MISSING: a zoomable tiled-image canvas with gesture recogniser (pinch, double-tap, double-tap-drag, decay fling, page snap spring). `scroll` covers one-axis scrolling only. |
| Tile cache / workers | none | Port `PageImages` logic as app code over `engine::render_page`. |
| Back / Share / More / Undo circles | `button` (round glass) | needs adaptive ink and the "beat" delay on Back |
| Title pill | `button` (capsule) + text | |
| More menu morphing out of its circle | `menu` + `popup` | MISSING: the button-to-menu morph (`MorphButtonSurface`) unless `menu` provides it |
| Undo menu | `menu` | |
| GlassBars slide | `panel` + animation | needs a cached-texture transform (floating layer) to avoid re-blur per frame |
| Bottom dock | `tab_bar` or `panel` with buttons | see doc 34 |
| Scrubbers | `slider` / `drag` | right-edge pill has a one-side-rounded shape |
| Go to page | `dialog` + `text_edit` | numeric filter |
| Password dialog | `dialog` + `text_edit` (password mode) | |
| Zoom buttons + tooltip | `button` | MISSING: tooltip |
| Hint toast, toasts | `toast` | |
| Success banner | `panel` (solid) | |
| Loader | `progress` | |
| Night Mode invert | none | needs a colour-matrix image filter in the renderer |
| System bar hide/show | `window` | platform layer |
