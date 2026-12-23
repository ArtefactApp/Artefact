# 31 · Viewer: text selection and Find

Paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`.
Rust paths start with `engine/mobile/`. Strings from `android/app/src/main/res/values/strings.xml`.
The viewer around these pieces is in `30-viewer.md`.

---

## 1. Purpose

**Text selection** lets the reader pick text on one page (long press a word, drag its handles, or drag
with a mouse) and act on it from a floating glass menu: comment, bold, highlight, underline, strike
through, Edit text, Copy, Translate, Read aloud.

**Find** searches the whole document for a phrase, highlights every hit, and steps between them.

### Entry points
| Entry | Cite |
|---|---|
| Long press on a word (no word: page menu instead, doc 32) | `ui/viewer/ViewerScreen.kt:281-288` |
| Mouse drag with the primary button, no tool | `ui/viewer/ViewerScreen.kt:274`, `ui/viewer/PageCanvas.kt:189-207` |
| Find glyph in the title pill (not in Reading Mode, not with a tool) | `ui/viewer/ViewerBars.kt:153-157`, `ui/viewer/ViewerScreen.kt:413-417` |

### Exits
| Exit | Cite |
|---|---|
| Tap anywhere on the page clears the selection | `ui/viewer/ViewerScreen.kt:254` |
| System Back clears the selection first, then closes Find | `ui/viewer/ViewerScreen.kt:218-223` |
| Any menu action clears the selection | `ui/viewer/ViewerOverlays.kt:216-263` |
| Top-bar Back while Find shows closes Find | `ui/viewer/ViewerScreen.kt:405` |
| Opening Find clears the selection | `ui/viewer/ViewerScreen.kt:414` |
| A document change (`OpenDocument.update`) clears the selection | `ui/OpenDocument.kt:95-101` |

---

## 2. Layout

### 2.1 Selection highlight (drawn in the page overlay)
`drawSelection` (`ui/viewer/ViewerScreen.kt:620-629`): for each line rectangle of the selection, a fill
`#ADE1F5` (opaque light cyan) with `BlendMode.Multiply`, so black text stays black. Drawn after search hits
(`ui/viewer/ViewerScreen.kt:295-296`).

### 2.2 Selection handles — `SelectionHandles` (`ui/viewer/ViewerOverlays.kt:421-467`)
- Two handles: start (under the first glyph) and end (under the last glyph) (`:434-435`).
- Size 20 dp each, colour `#4285F4` in both themes (`:429-431`).
- Anchor: the glyph rectangle's bottom; start at its left edge, end at its right edge (`:436-437`).
- Placement: box top-left at `(anchor.x − 10 dp, anchor.y)` (`:442`).
- Shape (Canvas, `:459-464`): a circle of radius 10 dp centred at (10 dp, 11 dp), plus a 10 × 10 dp square
  that fills the quarter toward the text: for the start handle the top-right quarter, for the end handle
  the top-left quarter. The square corner points up at the glyph (a teardrop).
- Accessibility: `viewer_selection_start` "Selection start", `viewer_selection_end` "Selection end"
  (`:432-433, 457`, `strings.xml:450-451`).

### 2.3 Magnifier lens — `SelectionLens` (`ui/viewer/ViewerScreen.kt:749-784`)
Shown only while a handle is dragged (`selection.magnifierAt != null`, `:500`).
| Property | Value | Cite |
|---|---|---|
| Size | 132 × 52 dp | `:757` |
| Position | centred horizontally on the finger target; its centre 64 dp above it | `:757, 765-768` |
| Shape | `Capsule` (circular-corner capsule) | `:771`, `ui/glass/Shapes.kt:11` |
| Material | backdrop of the pages (`pagesBackdrop`), `lens(10 dp, 18 dp)` refraction at the rim, glass highlight of the current glass style | `:769-773` |
| Content | the pages around the target point drawn at 1.4× zoom, the target point at the lens centre | `:758, 774-780` |
It replaces the platform magnifier, which cannot see the backdrop layer (`:749-753`).

### 2.4 Selection menu — `SelectionMenu` (`ui/viewer/ViewerOverlays.kt:195-266`)
Hidden while a handle is dragged; it returns when the drag ends (`ui/viewer/ViewerScreen.kt:501-502`).
- Material: `MenuCard` = frosted `GlassCard`, corner `RoundedRectangle(24 dp)`, blur 16 dp, menu
  frost style (light / dark), adaptive ink from what is behind; invisible for the frame or two it takes
  to measure luminance (`ui/glass/Overlays.kt:340-356`).
- Width 236 dp (`:229`).
- Position (`:203-213`):
  - below the selection's last line + 29 dp when it fits above `viewH − padBottom`;
  - else above the first line − 29 dp − menu height, not above `padTop`;
  - x centred on the selection, kept 8 dp from both screen edges.
- Entry motion: `appear` 0→1 on `GlassMotion.unfold()` (spring damping `damping(0.68)`, stiffness
  `stiffness(420)`); `scaleX = 0.6 + 0.4p`, `scaleY = 0.4 + 0.6p`, origin top-centre when opening
  down or bottom-centre when opening up, `alpha = min(1, 1.6p)`; drawn as a floating layer
  (`:220-236`). No exit animation (it disappears with the selection).

Contents top to bottom (`:238-265`):
1. 6 dp spacer.
2. PDF only (not office documents): a row 61 dp tall, icons spaced evenly (`:240-249`). Each icon is
   `MenuIcon`: 44 dp touch box, 24 dp glyph in the menu ink, 35 % alpha when disabled, role Button
   (`:273-282`).
   | Icon (Lucide) | Label (string id: text) | Enabled when | Action |
   |---|---|---|---|
   | `MessageSquarePlus` | `viewer_add_comment`: "Add comment" | annotations allowed | open the note bar for the selection (`NotePrompt(doc, null, sel)`) |
   | `Bold` | `edit_bold`: "Bold" | shown only if the file is writable or has no source | `vm.boldSelection` (bold / un-bold just those words in the page's text) |
   | `Highlighter` | `common_tool_highlight`: "Highlight" | annotations allowed | add highlight with the tool's saved colour and opacity |
   | `Underline` | `common_tool_underline`: "Underline" | annotations allowed | add underline |
   | `Strikethrough` | `viewer_strikethrough`: "Strikethrough" | annotations allowed | add strike-out |
3. PDF only: an inset divider, 16 dp from each side, 1 dp, menu ink @ 12 %; then 4 dp (`:251-252`).
4. Rows, each `MenuRow`: full width, press feedback (`pressable`), padding 16 × 11 dp, label
   `ClearType.BodyStrong` (15 sp / 22 sp, SemiBold) in ink, weight 1, then the glyph 19 dp at ink 65 % on the
   right (`:284-292`):
   | Row | Shown when | Action | Cite |
   |---|---|---|---|
   | `FilePenLine` "Edit text" (`viewer_edit_text`) | PDF, and writable or no source | clear selection, enter Edit PDF | `:253-256` |
   | `Copy` "Copy text" (`viewer_copy_text`) | copying allowed | `vm.copySelection` | `:257` |
   | `Languages` "Translate" (`viewer_translate`) | copying allowed | `vm.translateSelection` | `:258` |
   | `Speech` "Read aloud" (`common_tool_read_aloud`), or "Read from here" (`viewer_read_from_here`) while reading aloud | always | start Read Aloud from the selection's first glyph, clear selection | `:260-263` |
5. 6 dp spacer.

### 2.5 Find bar — `SearchBar` (`ui/viewer/ViewerBars.kt:259-346`)
Replaces the top row in place (same 64 dp row, 12 dp side padding, 8 dp spacing) (`:286-290`).
- A 40 dp empty spacer where Back is: the real Back circle of `ViewerTopBar` stays underneath, unchanged,
  so there is only one glass lens there (`:291-293`, `ui/viewer/ViewerScreen.kt:393-458`).
- The field capsule, weight 1, height 48 dp (`:295`):
  - Width grows with progress `p` from `start = max(full − 88 dp, full/2)` to `full` (it covers where
    Share and More were), measured each frame (`:296-303`).
  - Material `glassBar()` (the bar glass, `ChromeCapsule`, blur 2 dp, adaptive ink), padding start
    16 dp, end 4 dp (`:304-305`).
  - Content alpha `clamp((p − 0.35)/0.45, 0, 1)`: words come in once there is room and leave first (`:306`).
- Inside, left to right (`:309-335`):
  | Element | Spec |
  |---|---|
  | Search glyph | Lucide `Search` 18 dp, ink 70 %; then 10 dp |
  | Field | `BasicTextField`, single line, `ClearType.Body` (15 sp / 22 sp) in ink, cursor brush `Candy.Tomato` `#FF5B4F`, IME action Search; placeholder `viewer_find_in_document` "Find in document" at ink 48 %; accessibility label the same; weight 1 |
  | Count | only with Extra Features ▸ search count on and hits present: `viewer_search_count` "%1$d of %2$d", `ClearType.Label` (13 sp, Medium) ink 68 %, padding 4 dp each side (`ui/viewer/ViewerScreen.kt:452-456`, `strings.xml:443`) |
  | Clear | only when the query is not empty: `StepButton(X)`, label `common_clear` "Clear" |
  | Previous | `StepButton(ChevronUp)`, label `viewer_find_previous` "Previous" |
  | Next | `StepButton(ChevronDown)`, label `viewer_find_next` "Next" |
  `StepButton`: 38 dp box, press feedback, 19 dp glyph, ink 82 % enabled / 30 % disabled (`:340-346`).
  Previous / Next are enabled only with more than one hit (`ui/viewer/ViewerScreen.kt:444`).

### 2.6 Search hit highlight — `drawSearchHits` (`ui/viewer/ViewerScreen.kt:598-618`)
Only for hits on visible pages; every line rectangle, grown by 1 px on each side:
| Hit | Colour |
|---|---|
| current | `#E8461E` @ 0x99 (60 %) |
| others | `#FFE24D` @ 0x66 (40 %) |
Plain fill, normal blend.

---

## 3. Components and behaviour

### 3.1 Starting a selection by long press
`TextSelectionState.selectWordAt` (`ui/viewer/TextSelection.kt:33-39`):
- Slop = 12 dp converted to points at the page's current scale (`ui/viewer/ViewerScreen.kt:284`).
- Engine `word_at(doc, page, x, y, slop)`: nearest glyph; outside its rectangle grown by slop → none;
  else the word around it (`engine/mobile/src/lib.rs:1021-1031`).
- No word → page menu (doc 32). A word → that word is selected; the anchor is its first glyph.

### 3.2 Dragging a handle
`ui/viewer/ViewerOverlays.kt:439-456`, `ui/viewer/TextSelection.kt:77-89`:
- Drag offset accumulates from the handle's anchor; the target point is the middle of the handle's
  line (`anchor.y − lineHeight/2`) plus the drag (`:451-452`).
- `magnifierAt` = target (shows the lens); on drag end / cancel it resets to null (`:446-447, 453`).
- Target → page point with `screenToPage(target, nearest = true)` → `dragHandle(start, p)` (`:454`).
- `dragHandle` ignores points on another page; engine `nearest_glyph`; the other end stays fixed; new
  range = min..max + 1 (`ui/viewer/TextSelection.kt:78-88`). The selection never spans pages (`:17-21`).
- The selection is redrawn from engine `text_rects` (one rectangle per line) and `glyph_rect` of the
  first and last glyph (`ui/viewer/TextSelection.kt:91-101`, `engine/mobile/src/lib.rs:1044-1054`).

### 3.3 Mouse drag selection
`selectSpan(from, to)` (`ui/viewer/TextSelection.kt:45-65`): the drag must pass touch slop
(`ui/viewer/PageCanvas.kt:201`); the "to" point is held to the starting page (`screenToPageOf`). Moves
arrive faster than the engine answers, so only the latest pending span is processed; one job at a time.
Selection = nearest glyph of each end, min..max + 1.

### 3.4 Haptics
`ui/viewer/ViewerScreen.kt:196-209`:
- Selection first appears (long press takes a word): `Feel.Bloom` = primitive QUICK_RISE 0.8 then
  CLICK 1.0 after 20 ms; fallback `GESTURE_START` (API 30+) or `LONG_PRESS`
  (`ui/glass/Haptics.kt:110, 123`).
- Each later range change (a handle takes or drops a glyph): `Feel.Tick` (primitive TICK 0.8, fallback
  `CLOCK_TICK`) (`ui/glass/Haptics.kt:97, 118`).
- The haptics layer drops ticks closer than 35 ms (comment at `ui/viewer/ViewerScreen.kt:198-199`).
- Clearing is silent.

### 3.5 Copy, Translate, Bold, markup, comment
- **Copy** (`ui/AppViewModel.kt:1225-1236`): refused with `msg_copy_not_allowed` "This document doesn't
  allow copying its text." when copying isn't allowed; else engine `text_of(range)` (text with spaces and
  line breaks, `engine/mobile/src/lib.rs:1056-1059`) → `ClipboardManager.setPrimaryClip` with label
  `msg_clip_pdf_text` "PDF text"; clears the selection; on Android < 13 (SDK < 33) also tells `msg_copied`
  "Copied" (Android 13+ shows its own clipboard confirmation).
- **Translate** (`ui/AppViewModel.kt:1202-1223`): same permission check; trimmed text sent as
  `ACTION_PROCESS_TEXT` (read-only) in a chooser titled "Translate", with `ACTION_TRANSLATE` offered
  first as an initial intent. No network use by the app.
- **Bold** (`ui/AppViewModel.kt:1831-1845` onward): finds the paragraph under the first rectangle and bolds
  or un-bolds just the selected words in the page's own text.
- **Highlight / Underline / Strikethrough** (`ui/viewer/ViewerOverlays.kt:216-219`): `vm.addMarkup` with
  `toolPrefs.color` and `toolPrefs.opacity` of that markup (defaults: Highlight `#FFD100`, Underline
  `#C5FB72`, Strikethrough `#E52237`, opacity 1.0, `ui/viewer/ToolPrefs.kt:30-37, 47-48`) → engine tool
  `comment_add` with `type` highlight / underline / strikeout, quads from the line rectangles, colour
  `#RRGGBB`, author (`ui/AppViewModel.kt:1054-1063`, `ui/viewer/ToolPrefs.kt:150-156`).
- **Add comment** on a selection: the inline note bar (`NoteSheet` → `InlineNoteBar`,
  `ui/viewer/ViewerOverlays.kt:294-359`); posting adds a highlight that carries the note text
  (`ui/AppViewModel.kt:1065-1074`). The note bar: glass sheet with top corners 28 dp, wash `#0D0D10` @ 64 %
  (dark) / white @ 76 % (light), blur 18 dp, above the keyboard; field 17 sp up to 3 lines, hint
  `viewer_write_note` "Write a note"; Send (`Send` icon, `common_post` "Post", Sky) enabled with text;
  no microphone for a selection note; a tap above or Back cancels.
- **Read aloud / Read from here**: `vm.startReadAloud(doc, fromSelection = true)` starts at the
  selection's first glyph; refused for encrypted files (`msg_read_aloud_encrypted`)
  (`ui/AppViewModel.kt:756-767`).

### 3.6 Find: opening and closing
- Open: `searching = true`, selection cleared, sheet closed (`ui/viewer/ViewerScreen.kt:413-417`). The
  bottom dock hides (`GlassBars(... && !searching ...)`, `:466`), the scrubber hides (`:323, 331`), the
  zoom buttons hide (`:341`). Bars are locked visible while searching (`ui/viewer/ViewerController.kt:81`).
- Morph progress `sp` animates with `GlassMotion.settle()` = spring damping 1.0, stiffness
  `Spring.StiffnessMedium` (no overshoot so neither bar flashes back mid-transition)
  (`ui/viewer/ViewerScreen.kt:383-391`, `ui/glass/Motion.kt:194`).
- The top row's pill, Undo, Share and More fade with `1 − sp` (`:430`); the Find bar is composed while
  `searching || sp > 0.002` (`:392, 435`).
- The field focuses 180 ms after opening (lets the morph run before the keyboard resizes things)
  (`ui/viewer/ViewerBars.kt:279-283`). The page viewport does not change while Find opens
  (`ui/viewer/ViewerScreen.kt:147-148`).
- Close (Back, top-bar Back): `search.clear()` and `searching = false` (`ui/viewer/ViewerScreen.kt:578-581`).
- The query text in the field is local state seeded from `search.query` (`:436`). Emptying the field
  clears the hits (`:441-443`); Clear empties both (`:446-449`).

### 3.7 Find: running
`runSearch` on IME Search (keyboard hides first) (`ui/viewer/ViewerBars.kt:319-322`,
`ui/viewer/ViewerScreen.kt:572-576`):
- Trimmed query; empty does nothing.
- `SearchState.run(text, pageCount, fromPage = current page)` (`ui/viewer/Search.kt:48-84`):
  - cancels the previous search; clears hits;
  - searches page by page starting at the current page and wrapping round, on `engine.thumbnails`
    (Default, parallelism 1), with engine `find_in_page(doc, page, query, caseSensitive, wholeWords)`
    (`engine/mobile/src/lib.rs:1074-1089`); a failing page counts as no hits;
  - keeps hits in page order by inserting each page's hits where they belong; keeps `current` pointing at
    the same hit;
  - the first hit found becomes current and is shown at once (`onFirst → showHit`);
  - `searched` counts pages done; `running` false at the end.
  - `caseSensitive` and `wholeWords` exist on the state but nothing in the app sets them (grep found no
    writer outside `ui/viewer/Search.kt`): always false.
- Each hit: `SearchHit { range, rects (x0,y0,x1,y1 per line, points), context }`
  (`engine/mobile/src/lib.rs:290-297`). `context` is unused by the viewer.
- When the search ends (`vm.whenSearchDone`, `ui/AppViewModel.kt:574-590`):
  - no hits and the first up to 5 pages have no glyphs → toast `msg_search_image_only` "This file's words
    are pictures, so they can't be searched yet." with action `common_tool_recognize_text` "Recognize text"
    (runs OCR);
  - no hits otherwise → `msg_search_no_matches` "No matches for “%1$s”".
- The count "3 of 12" keeps growing while the rest of a long document is searched
  (`ui/viewer/ViewerScreen.kt:452-453`).

### 3.8 Find: next / previous and showing a hit
- `step(forward)` wraps round; from no current it goes to index 0 (`ui/viewer/Search.kt:86-91`).
- `showHit` (`ui/viewer/ViewerScreen.kt:583-596`):
  - single-page mode: go to the hit's page if not on it;
  - continuous: if the hit's first rectangle is above `padTop`, below `viewH − padBottom − 40 px`, or on
    another page and off screen, scroll so it sits a third of the way down the screen; horizontally
    centre it only when zoomed in (> 1). The move is instant (no animation).

---

## 4. Interactions and motion summary
| Motion | Spec | Cite |
|---|---|---|
| Find morph in/out | spring damping 1, stiffness Medium (1500) | `ui/viewer/ViewerScreen.kt:383-391`, `ui/glass/Motion.kt:194` |
| Find field width | `start + (full − start)·p`, start = max(full − 88 dp, full/2) | `ui/viewer/ViewerBars.kt:296-303` |
| Find content fade | `(p − 0.35)/0.45` | `ui/viewer/ViewerBars.kt:306` |
| Focus delay | 180 ms | `ui/viewer/ViewerBars.kt:281` |
| Selection menu unfold | spring `damping(0.68)`, `stiffness(420)`, scale 0.6→1 × 0.4→1, alpha ×1.6 | `ui/viewer/ViewerOverlays.kt:222-236` |
| Lens | follows the finger, no animation | `ui/viewer/ViewerScreen.kt:765-768` |
| Text cursor (Find) | Compose default caret, brush `#FF5B4F` | `ui/viewer/ViewerBars.kt:317` |

Hardware keyboard: the Find field submits on IME Search / Enter. There are no Ctrl+F or F3 shortcuts
(`ui/AppViewModel.kt:633-653` lists the only viewer keys).

---

## 5. State
| State | Where |
|---|---|
| `selection: Selection?` (range, line rects, start / end glyph rects) | `ui/viewer/TextSelection.kt:14-25` |
| `magnifierAt: Offset?` | `ui/viewer/TextSelection.kt:27-28` |
| anchor glyph | `ui/viewer/TextSelection.kt:30-31` |
| `query`, `hits`, `current`, `searched`, `running`, `caseSensitive`, `wholeWords` | `ui/viewer/Search.kt:23-40` |
| `controller.searching` | `ui/viewer/ViewerController.kt:61-62` |
| Extra Features ▸ search count (`"app"` prefs key `searchCount`, default false) | `ui/AppViewModel.kt:1001-1006` |
Nothing here survives closing the document (`closeQuietly` clears Find, `ui/AppViewModel.kt:373`).

## 6. Backend
| Engine call | Thread | Used for | Cite |
|---|---|---|---|
| `word_at(doc, page, x, y, slop)` | commands | long press | `ui/viewer/TextSelection.kt:35` |
| `nearest_glyph(doc, page, x, y)` | commands | handles, mouse drag | `ui/viewer/TextSelection.kt:58, 82` |
| `text_rects(doc, range)` | commands | highlight rects | `ui/viewer/TextSelection.kt:94` |
| `glyph_rect(doc, page, i)` | commands | handle anchors | `ui/viewer/TextSelection.kt:95-96` |
| `text_of(doc, range)` | commands | copy, translate, bold | `ui/viewer/TextSelection.kt:103-106` |
| `glyph_count(doc, page)` | commands | "words are pictures" check; select page | `ui/AppViewModel.kt:581`, `ui/viewer/TextSelection.kt:70` |
| `find_in_page(doc, page, q, case, whole)` | thumbnails | Find | `ui/viewer/Search.kt:67` |
| tool `comment_add` | commands | markup | `ui/AppViewModel.kt:1054-1063` |
Android: `ClipboardManager`, `ACTION_PROCESS_TEXT`, `ACTION_TRANSLATE` intents.

## 7. Edge cases
- Image-only PDF: long press finds no word → page menu with Recognize text (doc 32); Find → the
  "words are pictures" toast with OCR action.
- Copying forbidden: Copy and Translate rows hidden; direct calls are refused with a toast.
- Annotation forbidden: markup and Add comment icons shown disabled (35 %).
- Office documents: no icon row, no Edit text; Copy / Translate / Read aloud still there.
- A selection never spans pages; dragging a handle onto another page does nothing.
- Selection menu near the bottom bar flips above the selection.
- `selectPage` (select all of a page) and `search.select(index)` exist but have no callers (grep): unused.
- RTL: no mirroring of handles or menu found.

## 8. Screenshots
To be filled on the second pass.

## 9. Rust port notes
| Kotlin piece | rust-glass widget | Notes |
|---|---|---|
| Find bar | `search` (+ `text_edit`) | needs the width morph from the title pill and the delayed focus |
| Previous / Next / Clear | `button` (glyph only) | |
| Count | label | |
| Selection highlight, hits | custom canvas drawing | needs multiply blend for the cyan |
| Handles | `drag` + custom shape | MISSING: teardrop selection handles |
| Magnifier lens | none | MISSING: a backdrop-lens magnifier (refraction + 1.4× zoom of the layer under it) |
| Selection menu | `menu` / `popup` | needs the icon row + rows layout, flip above/below, unfold spring |
| Note bar | `panel` + `text_edit` + `button` | keyboard-docked |
| Haptics | none | MISSING: haptics API in rust-glass (platform layer) |
