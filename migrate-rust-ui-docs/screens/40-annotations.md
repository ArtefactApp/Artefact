# 40 Annotations (Markup, Draw, Comment, Text tools)

All paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\` unless they start with `engine\`.
String ids are given with their English text from `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

The viewer has four annotation tools. Each one is a `ViewerTool` (`ui/viewer/ViewerController.kt:10-30`):

| Tool | What it does | Engine comment type |
|---|---|---|
| `Markup` | Highlight, underline or strike through text dragged across (`TextMarkup`, `ui/viewer/ViewerController.kt:33`) | `highlight`, `underline`, `strikeout` (`ui/viewer/ToolPrefs.kt:151-156`) |
| `Draw` | Freehand ink, with optional snap to line, rectangle, oval or polygon | `ink` (`ui/viewer/Tools.kt:192-200`) |
| `Comment` | A sticky note (text) or a voice note where the page is tapped (`CommentMode`, `ui/viewer/ViewerController.kt:36`) | `note` (`ui/AppViewModel.kt:1076-1082`), `sound` (`ui/AppViewModel.kt:1169-1175`) |
| `Text` | Free text typed onto the page | `textbox` (`ui/AppViewModel.kt:1101-1108`) |

What the app does NOT have (checked by search over `ui/`): no eraser, no stamp tool, no separate shape tool (shapes exist only through Snap to shape), no separate "pen" vs "highlighter" ink (the highlighter is the text Markup tool). A grep for `eraser` and `stamp` in `ui/` finds only the photo editor and the comment list's label table (`ui/viewer/CommentList.kt:79`, `:97`, `ui/viewer/CommentDrag.kt:33`).

### Entry points
- Quick toolbar or More tools tile: `runQuickTool` maps `QuickTool.Comment`, `Highlight`, `Draw`, `Text` to `enterTool` (`ui/viewer/QuickTools.kt:171-175`).
- Text selection menu: Add comment (opens a note that becomes a highlight carrying the note), Highlight, Underline, Strikethrough act at once without entering a tool (`ui/viewer/ViewerOverlays.kt:241-248`, `:216-219`; `ui/AppViewModel.kt:1066-1073`).
- Page long-press menu (empty part of a page, no tool active): `MessageSquarePlus` Add comment (`page_menu_add_comment` "Add comment") and `Type` Add text (`page_menu_add_text` "Add text") open the note bar or the text field at the pressed point without entering a tool; `Pencil` Draw (`common_tool_draw` "Draw") enters the Draw tool. All three are disabled when annotating is not allowed (`ui/viewer/PageMenu.kt:98-103`).

`enterTool` (`ui/AppViewModel.kt:472-503`):
- Tapping the active tool again leaves it (`:474-477`).
- In Reading Mode a tool is refused and `readingModeBlocked` is set (a dialog, `ui/ClearApp.kt:529`) (`:479-482`).
- Comment, Markup, Draw, Text are blocked when `!info.allowsAnnotation` (`:485`). The message is `info.readOnlyReason` or `msg_tool_blocked_security` "This tool is not available due to the document's security settings." (`:490-493`).
- Any other active tool is left first (`:494`), the text selection is cleared (`:495`), `switchTool` sets the tool, closes pickers, the Sign panel and any sheet, and shows the bars (`ui/viewer/ViewerController.kt:109-115`).
- Entering Draw with Snap to shape on shows the toast `msg_snap_to_shape_on` "Snap to shape on", only the first 3 times (`ui/AppViewModel.kt:497`, `ui/viewer/ToolPrefs.kt:94-99`).
- First time any of the four tools is entered with no author name set: the author dialog opens once (`ui/AppViewModel.kt:499-502`). It is a `GlassDialog` titled `home_author_title` "Your name on comments", icon `UserRound`, accent Sky, body `root_author_prompt_body` "Add a name to show who made each comment. You can change it later in Preferences.", a text field `common_your_name` "Your name", buttons `common_save` "Save" / `root_skip` "Skip" (`ui/ClearApp.kt:492-503`). Save writes `toolPrefs.author` (trimmed).

### Exits
- Top bar Done (candy check circle) calls `leaveTool` (`ui/viewer/ViewerScreen.kt:404-407`). For the Comment tool the top bar shows the plain glass Back instead of the check (`doneIsCheck = ctl.tool != ViewerTool.Comment`, `ui/viewer/ViewerScreen.kt:401`; `ui/viewer/ViewerBars.kt:134-138`).
- System Back while a tool is active: clears a text selection first, else closes Find, else leaves the tool (`ui/viewer/ViewerScreen.kt:218-224`).
- `leaveTool` runs `doc.commitTool` first (Draw adds its strokes, a pending text box is placed), then sets the tool to None (`ui/AppViewModel.kt:509-520`).
- The app going to background while in Draw commits the strokes, then saves (`ui/AppViewModel.kt:382-386`).

## 2. Layout

### Z-order (back to front) inside the viewer (`ui/viewer/ViewerScreen.kt:231-545`)
1. Page canvas with its draw overlay: field tints (no tool or Fill & Sign), signature badges (no tool), sticky notes `drawNotes`, the selected comment's frame `drawCommentSelection`, read-aloud, search hits, text selection, link flash (`:289-298`).
2. `ToolLayer` (the active tool's touch layer and its live drawing) (`:304`).
3. `EditOverlay` (Edit tool only) (`:305`).
4. `TextEntry` for the Text tool, Fill & Sign text, Edit add text (`:306-308`).
5. Field editor, Fill & Sign selection (`:309-314`).
6. Scrubber, zoom buttons (`:317-347`).
7. `HintToast`, the tool's start hint (`:349`).
8. File name chip (only with no tool) (`:360-375`).
9. Top bar (`:378-461`).
10. Bottom bar: success banner, then `ToolSubToolbar` in the `GlassBars` slot; rises with the keyboard only while Edit text or Word editing (`:464-489`).
11. `ToolSheets` (colour / thickness / text size pickers, Fill & Sign Sign panel) "over everything" (`:491-492`).
12. Viewer sheets, comment list, page menu, image source sheet (`:506-530`).
13. `NoteSheet` (note bar), `VoiceSheet`, mic dialog (`:531-533`).
14. `CommentPanel` and the comment drag overlay (`:534-540`).
15. `ReplySheet` (`:541`).

### Top bar while a tool is active (`ui/viewer/ViewerBars.kt:107-188`)
| Element | Value |
|---|---|
| Row | full width, height `TopBarHeight` = 64 dp (`ui/viewer/ViewerBars.kt:89`), horizontal padding 12 dp, items 8 dp apart (`:129-133`) |
| Done | `GlassCircle` 40 dp (`HeaderButtonSize`, `ui/glass/Buttons.kt:305`), tint `Candy.Sky` #0A84FF, `Check` glyph 18 dp, label `common_done` "Done" (`:134-135`). Comment tool: `GlassBackButton` 40 dp with a 16 dp back arrow, label `common_back` "Back" (`ui/glass/Buttons.kt:325-335`) |
| Title pill | `GlassPill` height 48 dp, padding 16 dp, weight 1 (`:140-146`). With `toolTitle` (only Edit PDF sets one, `ui/viewer/ViewerScreen.kt:399`) a 9 dp Sky dot comes first (`:148`). Text `ClearType.Title` 15.5 sp / 19 sp line, ink from the glass (`:150`). The page subtitle shows only when there is no tool title (`:151`). Find is hidden while a tool is active (`:153`) |
| Undo / Redo | each a `GlassCircle` 40 dp, glyph `Undo2` / `Redo2` 20 dp, labels `common_undo` "Undo", `common_redo` "Redo"; each shows only when it can act (`:159-167`) |

`canUndo` / `canRedo` come from the tool's local history when it has one (Draw), else from the document (`ui/viewer/ViewerScreen.kt:402-403`).

### Bottom sub-toolbar (`SubToolbar`, `ui/viewer/ViewerBars.kt:446-457`)
| Property | Value |
|---|---|
| Outer box | full width, height `BottomBarHeight` = 76 dp (`ui/viewer/ViewerBars.kt:92`), padding 12 dp horizontal, 8 dp vertical, centred |
| Capsule | width up to the box, full height (60 dp), `glassBar()` (the liquid glass capsule, `ui/glass/Buttons.kt:193-224`), scrolls horizontally, inner padding 8 dp, items centred |
| Ink | `rememberGlassInk(clear.ink)`: dark or light ink picked from the page under the glass (`:450`) |
| Position | at the bottom of the screen above the gesture bar; a spacer of the navigation bar height under it (`ui/viewer/ViewerScreen.kt:488`) |
| Show/hide | `GlassBars(fromTop = false)`: springs in with `GlassMotion.unfold()` (damping 0.68, stiffness 420, scaled by Settings ▸ Motion), leaves with `Fluid.dismiss()` (260 ms tween); translation 80 % of its height, scale 0.94→1, alpha 0→1, a 10 dp overshoot towards the screen middle (`ui/viewer/ViewerBars.kt:195-229`; `ui/glass/Motion.kt:160`, `:204`). While a tool is active the bars cannot hide (`barsLocked`, `ui/viewer/ViewerController.kt:81`) |

Sub-toolbar items (`ui/viewer/ViewerBars.kt:475-556`):

| Item | Width | Face |
|---|---|---|
| `SubTool` | 54 dp | 42 dp disc behind a 22 dp glyph; selected: disc `Candy.Sky` #0A84FF and white glyph; else transparent disc and glass ink (`:477-479`, `:510-536`) |
| `SubProperty` | 46 dp | as SubTool but "shaded": selected disc is the ink at 10 % alpha, glyph stays ink (`:505-508`, `:519-524`) |
| `ColorDot` | 46 dp | 26 dp circle of the colour with a 2 dp white (85 % alpha) border; when its picker is open a 38 dp ring, 2 dp, ink at 50 % (`:545-556`). Label `viewer_colour` "Colour" |
| `SubDivider` | 1 x 28 dp, 6 dp side padding | `clear.line` (light #172033 at 8 %, dark #EEF1FF at 10 %) (`:539-542`; `ui/theme/ClearTheme.kt:131`, `:156`) |

Press: `pressable` jelly with pressed scale 0.86, one `Feel.Tap` haptic per tap (`ui/viewer/ViewerBars.kt:529`, `:550`; `ui/glass/Surfaces.kt:178-200`). Disabled glyph: ink at 38 % (`:534`). The disc colour animates with `GlassMotion.settle()` = spring damping 1, stiffness Medium (`:520-527`; `ui/glass/Motion.kt:194`). A tool that becomes selected scrolls the bar so it comes to the start (`animateScrollTo`) (`:462-473`).

### Each tool's sub-toolbar (`ToolSubToolbar`, `ui/viewer/Tools.kt:362-406`)

| Tool | Items in order |
|---|---|
| Markup | `Highlighter` "Highlight" (`common_tool_highlight`); `Underline` "Underline" (`common_tool_underline`); `Strikethrough` "Strikethrough" (`toolbar_strikethrough`); divider; ColorDot of the current sub-tool's colour (`:372-378`) |
| Draw | `PenLine` "Draw freeform" (`toolbar_draw_freeform`), always selected, tap does nothing; divider; SubProperty `Menu` glyph "Line thickness" (`toolbar_line_thickness`); ColorDot of Ink; divider; `Shapes` "Snap to shape" (`toolbar_snap_to_shape`), selected while on (`:379-391`) |
| Comment | `MessageSquareText` "Text comment" (`toolbar_text_comment`); `MicAudioLines` "Voice comment" (`toolbar_voice_comment`) (`:392-395`) |
| Text | `Type` "Text" (`toolbar_tool_text`), always selected, tap does nothing; divider; SubProperty `ALargeSmall` "Text size" (`toolbar_text_size`); ColorDot of FreeText (`:396-401`) |

Tapping a property or colour opens its picker; tapping it again closes it (`toggle`, `ui/viewer/Tools.kt:368-370`). Snap to shape toggles the pref and toasts `toolbar_snap_on` "Snap to shape on" or `toolbar_snap_off` "Snap to shape off" (`:387-390`).

### Start hint
On every tool change a hint shows in the centre for 2500 ms, at most 4 times per tool (and per markup sub-tool) (`ui/viewer/ViewerScreen.kt:184-192`; `ui/viewer/ToolPrefs.kt:87-92`). Texts (`ui/viewer/ViewerScreen.kt:559-570`):

| Tool | String |
|---|---|
| Highlight | `viewer_hint_highlight` "Drag across the text to highlight it" |
| Underline | `viewer_hint_underline` "Drag across the text to underline it" |
| Strikethrough | `viewer_hint_strikethrough` "Drag across the text to strike it through" |
| Draw | `viewer_hint_draw` "Draw with one finger, scroll with two" |
| Comment | `viewer_hint_comment` "Tap where the comment goes" |
| Text | `viewer_hint_text` "Tap to add text" |

`HintToast`: `ClearType.Label` text in `clear.ink`, 24 dp outer side padding, a frosted glass capsule (`clear.frost`, blur 12 dp), inner padding 18 x 11 dp. Enter: fade `Fluid.quick()` (260 ms) plus scale from 0.88 on `GlassMotion.morph()` (damping 0.58, stiffness 420). Exit: fade and scale to 0.96 on `Fluid.dismiss()` (260 ms) (`ui/Components.kt:446-464`).

## 3. Components

### 3.1 Property pickers (sheets above the sub-toolbar)
`ToolSheets` hosts one picker at a time with `SheetHost` (keeps it composed while it slides out) (`ui/viewer/Tools.kt:412-425`; `ui/Components.kt:163-173`). Which tool's style: Markup → the current markup's `StyledTool`; Draw → `Ink`; Text → `FreeText` (`ui/viewer/Tools.kt:415-420`). Full detail of each picker is in `44-viewer-sheets.md` §Tool pickers. Summary:

- Colour picker: title by tool (`toolbar_color_highlight` "Highlight color", `toolbar_color_underline` "Underline color", `toolbar_color_strikethrough` "Strikethrough color", `toolbar_color_drawing` "Drawing color", `toolbar_color_text` "Text color", `toolbar_color_comment` "Comment color"), an 18-swatch grid, then (not for Text) an "Opacity" slider 25 %–100 % (`ui/viewer/Tools.kt:435-453`).
- Line thickness: 7 bars (1, 2, 3, 4, 6, 8, 10 pt) (`ui/viewer/Tools.kt:454-457`; `ui/viewer/ToolPrefs.kt:24`).
- Text size: "N pt" and a glass slider 6–22 pt in steps of 2 (`ui/viewer/Tools.kt:458-469`).

Each choice is saved at once to the tool prefs (`ui/viewer/ToolPrefs.kt:64-74`, `:101-109`). The sheet stays over the bar, which remains visible with the picker's button shaded.

### 3.2 Colour palette (`CommentPalette`, `ui/viewer/ToolPrefs.kt:13-21`)
Three rows of six, in this order:

| Row | Swatches (hex, name string) |
|---|---|
| 1 strong | #0000FF Blue, #6AD928 Green, #FFD100 Yellow, #FF7002 Orange, #E52237 Red, #A33086 Purple |
| 2 light | #38E5FF Light blue, #C5FB72 Light green, #FCF485 Light yellow, #FFC09E Light orange, #FF809D Pink, #FB88FF Light purple |
| 3 greys | #FFFFFF White, #CCCCCC Pale grey, #AAAAAA Light grey, #777777 Medium grey, #444444 Dark grey, #000000 Black |

Names are `prefs_color_*` strings.

### 3.3 Per-tool defaults (`StyledTool`, `ui/viewer/ToolPrefs.kt:29-37`)
| Tool | Pref key | Default colour | Default opacity |
|---|---|---|---|
| Highlight | `highlight` | #FFD100 | 1.0 |
| Underline | `underline` | #C5FB72 | 1.0 |
| Strikethrough | `strikethrough` | #E52237 | 1.0 |
| Ink | `ink` | #E52237 | 1.0 |
| FreeText | `freetext` | #0000FF | 1.0 |
| Note | `note` | #FFD800 | 1.0 |

Other prefs: ink width default 1 pt (`ink.width`), text size default 16 pt (`freetext.size`), snap to shape default on (`ink.snap`) (`ui/viewer/ToolPrefs.kt:50-53`, `:77`). Opacity is clamped to 0.25–1 (`:70-74`).

### 3.4 Note bar (Comment tool, text mode) (`InlineNoteBar`, `ui/viewer/ViewerOverlays.kt:312-359`)
Opened by `NoteSheet` with hint `viewer_write_note` "Write a note" (`:294-304`).

| Part | Value |
|---|---|
| Tap catcher | full screen, transparent; a tap anywhere above the bar cancels (`:325`) |
| Panel | bottom, full width, above the keyboard (`imePadding`), then above the navigation bar (`:327-335`) |
| Glass | top corners 28 dp, wash dark #0D0D10 at 64 % / light white at 76 %, blur 18 dp (`:328-332`) |
| Field | `BasicTextField`, up to 3 lines, 17 sp, `pdfColors.text`, cursor `toolAccent` (Sky), padding 16 dp sides, 15 dp top/bottom; hint in `textSecondary` 17 sp; focused at once (`:337-349`) |
| Action row | 48 dp tall, 8 dp side padding (`:350`) |
| Mic | `BarIcon` `Mic`, label `voice_record_comment` "Record voice comment", enabled only while the field is blank; present only for a tap point (not for a selection) (`:351`; `:302`) |
| Divider | 1 x 21 dp, `pdfColors.divider`, then 4 dp (`:353-354`) |
| Send | `BarIcon` `Send`, label `common_post` "Post", tint `toolAccent`, enabled when the text is not blank (`:355`) |

`BarIcon` default: 46 dp target, 24 dp glyph, disabled tint at 32 % alpha, jelly press (`ui/Components.kt:123-146`). Back cancels (`:323`).

Mic tap: closes the bar and starts recording at the same point (`:302`). Post: `postNote` (§6).

### 3.5 Text tool field (`TextEntry`, `ui/viewer/ViewerOverlays.kt:361-413`)
| Part | Value |
|---|---|
| Tap catcher | full screen; a tap anywhere places the text and hides the keyboard (`:388-393`) |
| Field position | its top-left at the tapped page point on screen (`:369`, `:394`), lifted by `imePadding` |
| Field | width 80–320 dp, background white at 60 %, padding 4 dp (`:401-403`) |
| Text | colour = FreeText tool colour; size = text size pt × pixels per point, as sp (`:371-372`, `:398`) |
| Cursor | `pdfColors.accent` (Sky) (`:399`) |
| Placeholder | `viewer_add_text` "Add text", tool colour at 50 % (`:375`, `:407`) |
| Focus | requested at once (`:367`) |

Done in the top bar also places the text: `TextEntry` chains itself into `doc.commitTool` and restores the previous one when it leaves (`:376-386`).

### 3.6 Sticky notes on the page (`drawNotes`, `ui/viewer/ViewerScreen.kt:664-713`)
The renderer leaves note icons out; the app draws them at a fixed screen size:
- Size: 21 dp icon (`NOTE_ICON_DP`), 19 dp when selected (`NOTE_SELECTED_DP`) (`:665-666`).
- Shape: a square bubble with three corners of radius w/2 and the lower-right corner w × 0.21 (`noteBubble`, `:706-713`).
- Colour: the note's colour, else #FAD900; in Night Mode #212121 (`:687`).
- At rest: shadow #000000 at 20 % offset (0.6 dp, 1.2 dp) and 0.5 dp bigger; white edge 1.5 dp bigger; pale fill = colour × 0.45 + 0.55; 2 dp outline of the colour inset 1 dp (`:695-702`).
- Selected: filled with the colour, two white lines 1.5 dp round-capped at 40 % and 60 % of the height (`:688-694`).
- Selection ring (`drawCommentSelection`, `:640-649`): white 1.4 dp, then #2680EB 1.4 dp, then white 0.7 dp, each following the bubble. Voice notes get the same three rings as circles (`:650-656`). Other comments get a 2 dp #448AFF rectangle 2 dp outside; marked text gets none (`:637-661`).

## 4. Interactions and motion

### 4.1 Shared gesture split (`toolGestures`, `ui/viewer/Tools.kt:113-157`)
- One finger: `onDown`, `onMove` for each position change (the change is consumed), `onUp(last, moved)`. `moved` is true once the finger went further than the platform touch slop from where it went down (`:149`).
- A second finger: the one-finger gesture is cancelled (`onCancel`) once, then two fingers pinch-zoom (`viewer.zoomBy(zoom, centroid)`) and pan (`viewer.scrollBy`) until all fingers lift (`:134-145`).
- The page canvas's own gestures are off while a tool other than Edit is active (`ui/viewer/ViewerScreen.kt:232`, `:248`).
- `TapLayer` (Comment, Text): `onUp` with `!moved` and a point on a page calls the tool's tap (`ui/viewer/Tools.kt:159-171`). A tap off any page does nothing.

### 4.2 Draw (`DrawLayer`, `ui/viewer/Tools.kt:173-283`)
- Down on a page: a new `InkStroke(page)` with the first point in page points; it is added to `strokes`; the redo list is cleared (`:231-237`). Down off a page: nothing.
- Move: points are added only while on the same page (`screenToPage(p, nearest = true)`) (`:245-246`).
- Live drawing: every stroke is a polyline through its points mapped to the screen, in the CURRENT tool colour × opacity, width = ink width × pixels per point, round cap and join (`:267-281`). (All strokes redraw in the current colour; colour is applied per page at commit.)
- Second finger: the stroke in progress is removed (`:261-264`).
- Snap by holding (`:215-227`, `:238-244`, `:86-88`): while drawing, a loop wakes every 50 ms; when the finger has stayed within 8 dp (`SNAP_SLOP`) for 500 ms (`SNAP_HOLD_MS`), the stroke's `preview` becomes the recognised shape's outline and is drawn instead of the stroke. Moving more than 8 dp clears the preview and restarts the timer.
- Up: a held preview always snaps; otherwise, with Snap to shape on, the whole stroke is recognised and replaced by the shape if one is found (`:248-260`).
- Undo / Redo inside Draw act on the strokes not yet committed: `doc.localUndo` (`ui/viewer/Tools.kt:205-210`; `ui/OpenDocument.kt:105`). The top bar undo/redo use it first (`ui/AppViewModel.kt:459-469`); the undo label is `viewer_undo_drawing` "Drawing" (`ui/viewer/ViewerScreen.kt:431-432`).
- Commit (leaving Draw, or the app pausing): strokes with at least 2 points are grouped by page; each page gets one `comment_add` of type `ink` with all its strokes, the colour, opacity and width current at commit time, and the author (`ui/viewer/Tools.kt:183-204`).

### 4.3 Shape recognition (`ShapeSnap.recognise`, `ui/viewer/ShapeSnap.kt:47-91`)
All values are in page points.
1. Fewer than 2 points: none. Bounding box diagonal under 8: none (`:53-60`).
2. Line: if the chord (first to last point) is more than 0.85 × the path length, it is a line from first to last point when no point is further than max(3, 0.06 × chord) from it; else none (`:66-70`).
3. Closed shapes need the ends within 0.2 × the path length and the length at least 1.5 × the diagonal; width and height at least 4 (`:72-77`).
4. The stroke is resampled to 64 evenly spaced points (`:74`, `:107-133`). Corners: Douglas–Peucker at tolerance 0.08 × diagonal on the closed loop, then corners closer than 0.12 × diagonal merged (`:79-81`, `:135-165`).
5. Errors: rectangle error = mean distance to the nearest box edge / the box's longer side; oval error = mean |normalised radius − 1| for the inscribed ellipse; polygon error = mean distance to the polygon's edges (`:167-187`).
6. Decision, in order (`:85-89`):
   - 4 corners and rect error < 0.05 and rect error < oval error → Rectangle (the bounding box).
   - oval error < 0.09 and (corners > 4 or corners < 3 or oval error < 0.7 × rect error) → Oval (inscribed in the bounding box).
   - 3–6 corners and polygon error < 0.045 × diagonal → Polygon (the corners).
   - else none (stays freehand).
7. Outline points (`:17-45`): straight edges get a point every 1.5 pt (`EDGE_STEP`, so the smooth ink curve does not bow); a rectangle runs left-top → right-top → right-bottom → left-bottom → left-top; an oval is 49 points (0..48) around the ellipse; a polygon is closed back to its first corner.

### 4.4 Markup (`MarkupLayer`, `ui/viewer/Tools.kt:285-357`)
- Down on a page: on the engine command thread, `glyphCount(page)`; if 0 the toast `toolbar_no_text_to_mark` "This page has no text to mark. Recognize text first (More tools ▸ Recognize text)." shows and nothing else happens (`:314-321`). Else the nearest glyph becomes the anchor (`:322-323`).
- Move: on the same page only, the previous lookup is cancelled and a new one runs: `nearestGlyph` at the finger, range = min..max+1 of anchor and finger glyphs, then `textRects(range)` (4 floats per rectangle) (`:296-309`).
- Live preview per rectangle (`:343-355`):

| Sub-tool | Drawing |
|---|---|
| Highlight | filled rect, colour at alpha 0.4 × opacity |
| Underline | 2 dp line at the rect bottom − 1 px, colour at opacity |
| Strikethrough | 2 dp line through the rect's vertical middle, colour at opacity |

- Up: if there are rectangles, `addMarkup` with the sub-tool and its colour and opacity read NOW (not when the layer was made) (`:327-336`).
- Second finger: the drag is dropped (`:337-340`).

### 4.5 Comment tool
- Text mode tap: `notePrompt = NotePrompt(doc, point)` → note bar (`ui/viewer/Tools.kt:104-106`).
- Voice mode tap: `startVoice` (`ui/AppViewModel.kt:1124-1138`): if the cache has less than 60 MB free the toast `msg_voice_no_storage` "Not enough free storage to record. Free up some space and try again." shows; with the microphone allowed the recorder sheet opens (`VoiceSheet`, `ui/viewer/VoiceSheet.kt:64`); else the permission is asked through `micRequests`. Refused: toast `msg_voice_no_mic` "Voice comments need access to the microphone." (`ui/AppViewModel.kt:1141-1151`).

### 4.6 Text tool
- Tap: `textPrompt = TextPrompt(doc, point)` → `TextEntry` (`ui/viewer/Tools.kt:107`).
- Commit: a tap anywhere, or Done (§3.5). Blank text is dropped (`ui/AppViewModel.kt:1088`).

### 4.7 Moving and resizing an existing annotation
After leaving the tool, a tap on an annotation selects it and opens the comment panel. With no tool active and annotations allowed, it can be dragged to move, and squares, circles, text boxes and stamps can be resized by corner handles (`ui/viewer/ViewerScreen.kt:534-540`). Details in `42-comments.md` §Drag.

### 4.8 Haptics
Every sub-toolbar button, colour dot and `BarIcon` plays `Feel.Tap` through `pressable` (`ui/glass/Surfaces.kt:197`). The drawing and marking layers play no haptics (no haptic calls in `ui/viewer/Tools.kt`).

## 5. State

| What | Where | Persisted |
|---|---|---|
| Active tool, markup sub-tool, comment mode, open picker | `ViewerController.tool`, `markup`, `commentMode`, `picker` (`ui/viewer/ViewerController.kt:51-58`) | no (in memory, per open document) |
| Strokes not yet committed, redo list | `remember` lists in `DrawLayer` (`ui/viewer/Tools.kt:175-178`) | no |
| Markup drag | `remember` in `MarkupLayer` (`ui/viewer/Tools.kt:288-290`) | no |
| Prompts | `vm.notePrompt`, `vm.textPrompt`, `vm.replyPrompt` (`ui/AppViewModel.kt:1042-1049`), `vm.voicePrompt` (`:1115`) | no |
| Tool commit hook, local undo | `doc.commitTool`, `doc.localUndo` (`ui/viewer/Tools.kt:186`, `:205`) | no |
| Colours, opacities, ink width, text size, snap, hints, author | SharedPreferences file `tools` (`ui/viewer/ToolPrefs.kt:44-130`) | yes |

Pref keys in `tools`: `<key>.color` (ARGB int), `<key>.opacity` (float), `ink.width`, `freetext.size`, `ink.snap`, `hint.<Tool>.<Markup>` (count, max 4), `ink.snapHints` (count, max 3), `author`, `authorAsked`, `fill.color`, `fill.size` (`ui/viewer/ToolPrefs.kt:47-129`).

Colours go to the engine as `#RRGGBB` (`Color.hex()`, `ui/viewer/ToolPrefs.kt:132-133`).

## 6. Backend

All engine tools go through `runTool(doc, name, args)`: runs `eng.tool(name, args + doc)` in `viewModelScope`, then `refresh(doc)` (re-reads document info, and on a new generation re-reads widgets, comments, links, signatures), then the callback; an engine refusal (`MobileException`) is shown as a toast (`ui/AppViewModel.kt:441-456`, `:423-439`). Each successful tool is one undo step in the engine.

| Action | Call | Arguments |
|---|---|---|
| Ink commit | `comment_add` (`engine\crates\automation\src\lib.rs:903`) | `page` (1-based), `type: "ink"`, `strokes: [[[x,y],…],…]`, `color`, `opacity`, `width`, `author` (null when blank) (`ui/viewer/Tools.kt:192-200`) |
| Markup | `comment_add` | `page`, `type`, `quads` (per rect `x0,y0,x1,y0,x0,y1,x1,y1`), `color`, `opacity`, `author`, `contents` (`ui/AppViewModel.kt:1053-1063`) |
| Note | `comment_add` | `page`, `type: "note"`, `at: [x,y]`, `contents`, `color` (Note colour), `author` (`ui/AppViewModel.kt:1075-1082`) |
| Note from a selection | a highlight with `contents` = the note, then the selection is cleared (`ui/AppViewModel.kt:1069-1073`) |
| Voice | `comment_add` | `page`, `type: "sound"`, `at`, `path` (WAV in cache), `color` (Note), `author`; the WAV is deleted after (`ui/AppViewModel.kt:1165-1176`) |
| Text box | `comment_add` | `page`, `type: "textbox"`, `rect: [x0,y0,x1,y1]`, `contents` (wrapped lines joined by `\n`), `color`, `font_size`, `author`, `fonts` (only when needed) (`ui/AppViewModel.kt:1085-1110`) |
| Glyph lookup | `session.glyphCount`, `session.nearestGlyph`, `session.textRects` on `eng.commands` (`ui/viewer/Tools.kt:302-317`) |
| Undo / redo | `edit_undo` / `edit_redo` (`engine\crates\automation\src\lib.rs:329`, `:334`), toast `msg_undone` "%1$s undone" / `msg_redone` "%1$s redone" with the engine's label (`ui/AppViewModel.kt:458-469`) |

### Text box size (`FreeTextLayout`, `ui/FreeTextLayout.kt:1-97`)
The app measures the text the way the engine draws the box so it never wraps again:
- Padding 2 pt inside the edge (`PAD`) (`:12`).
- Character widths in 1/1000 em: the engine's Helvetica table for code points below U+0590 (`:26-37`): 260 for space i j l ' ! | . , : ; I; 333 for f t r ( ) [ ] / - "; 833 m M; 722 w; 944 W; 500 J c k s v x y z; 556 digits, other a–z, $ # ? _; 680 A–Z; 1015 @; other whitespace 260; anything else 584. Beyond U+0590: marks 0, spacing marks 500, CJK and full-width 1000, else 750 (`:15-23`, `:39-41`).
- Wrap at spaces; a word too long breaks between grapheme clusters (`BreakIterator`) (`:55-82`).
- `layout(text, size, room)`: wrap width = room − 4 (at least size); width = longest line + 4 + 1 (at least 2 × size); height = 4 + 0.9 × size + (lines − 1) × 1.2 × size + 0.3 × size (`:89-96`).
- `postText` uses room = page width − tap x − 6 (at least 4 × size) and clamps the box to the page (`ui/AppViewModel.kt:1094-1097`).

### Phone fonts for other scripts (`engine/PhoneFonts.kt`)
- `allowFolders` tells the engine it may read fonts only from `/system/fonts`, `/product/fonts`, `/system_ext/fonts`, `/vendor/fonts`, `/data/fonts` and the app's `files/fonts` (`engine/PhoneFonts.kt:25-32`).
- `forText(text)` returns `{path, index}` font files for characters beyond the bundled fonts (`beyondBundled`: from U+0590, excluding U+1E00–1FFF, U+2000–206F, U+20A0–20CF, U+FE00–FE0F, U+FEFF) (`:34-74`). On Android 12+ it shapes the text with `TextRunShaper` in the phone's locale and takes each glyph's font; on 10–11 it takes, per character, the first regular upright system font that has the glyph (sans before serif) (`:56-84`). Emoji fonts are skipped (`:52-53`). It runs on `Dispatchers.Default` (`ui/AppViewModel.kt:1100`).

### Threading
Gestures and drawing run on the main thread. Engine glyph lookups switch to `eng.commands` (`ui/viewer/Tools.kt:302`). Tool calls run in `viewModelScope` coroutines (`ui/AppViewModel.kt:447`).

## 7. Edge cases
- Document forbids annotations: the four tools refuse with the security message (`ui/AppViewModel.kt:485-493`). The selection menu's markup icons show at 35 % alpha and do nothing (`ui/viewer/ViewerOverlays.kt:214`, `:274-282`).
- Office documents: no markup in the selection menu (`ui/viewer/ViewerOverlays.kt:240`); tools outside the office bar toast `msg_word_reading_only` (`ui/viewer/QuickTools.kt:164-167`).
- Reading Mode: tools refused with a dialog (`ui/AppViewModel.kt:479-482`).
- Scanned page with no text: Markup toast (§4.4).
- A stroke crossing onto another page: points off its page are dropped (`ui/viewer/Tools.kt:246`).
- Dots and ticks (diagonal < 8 pt) never snap (`ui/viewer/ShapeSnap.kt:60`).
- Strokes of one point are not committed (`ui/viewer/Tools.kt:190`).
- Blank note or text: nothing is added (`ui/AppViewModel.kt:1088`, `:1189`; send button disabled).
- No author: `author` is sent as null (`ui/AppViewModel.kt:1051`).
- Other scripts in a text box: phone fonts (above).
- Rotation / process death: strokes not yet committed live in `remember` inside `DrawLayer` (`ui/viewer/Tools.kt:175`); whether they survive a configuration change depends on the activity's config handling, which is outside these files (unclear). The app pausing commits them (`ui/AppViewModel.kt:384`).
- Dark mode: sheet and bar colours follow the theme; sticky notes follow Night Mode only (`ui/viewer/ViewerScreen.kt:687`).
- RTL: the sub-toolbar is a plain `Row`, so it mirrors with layout direction; drawing is in page coordinates and does not mirror.

## 8. Screenshots
To be filled in on the second pass (`../screenshots/` is empty now).

## 9. Rust port notes

| Kotlin component | rust-glass widget | Notes |
|---|---|---|
| Sub-toolbar capsule (`SubToolbar`) | `panel` (glass) + `scroll` (horizontal) | Needs ink probing (dark/light ink from what is under the glass). |
| `SubTool` / `SubProperty` | `button` + `press` | Needs the 42 dp candy disc selected state and the "shaded" variant. |
| `ColorDot` | `button` | Custom face (bead with white rim, outer ring when open). |
| Colour picker sheet | `dialog` (sheet) + custom grid | `color_picker` exists but the app uses a fixed 18-swatch grid; build the grid from `button`s. |
| Opacity slider | `slider` | MISSING: checkerboard track with colour gradient and a three-ring thumb. Custom paint needed. |
| Line thickness row | `segmented` or a row of `button`s | Bars of growing height; selected framed 1.5 dp. |
| Text size slider | `slider` | Step 2, range 6–22. |
| Note bar | `panel` + `text_edit` (multi-line, max 3 lines) + `button` | Must ride on the keyboard inset. |
| Text tool field | `text_edit` placed at a page point | Needs a transparent field with placeholder over the page. |
| Hint toast | `toast` | rust-glass toasts are "at the top of the window" (`toast.rs` doc comment); the app's hint is centred. Position option may be MISSING. |
| Author dialog | `dialog` + `text_edit` | |
| Draw / Markup / Tap layers | MISSING | A raw pointer layer: one-finger tool gesture vs two-finger pan/zoom, touch slop, cancellation when a second finger lands. |
| Ink rendering | MISSING | Polyline with round caps/joins in page space, scaled by zoom. |
| Shape snap | not UI | Port `ShapeSnap.kt` as plain Rust (pure maths). |
| Sticky note icons, selection rings | MISSING | Custom vector paint over the page. |
| `FreeTextLayout`, `PhoneFonts` | not UI | Port the width table as is; font lookup needs a platform font query in Rust. |
