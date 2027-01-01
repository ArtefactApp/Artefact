# 62 Mind map (editor, preview, export)

Source: `ui/notes/MindMap.kt` (1381 lines). Callers in `ui/AppViewModel.kt`, `ui/ClearApp.kt`, `ui/notes/NoteEditor.kt`,
`ui/home/Cards.kt`. Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

Three screens share one model, layout and painter:

| Screen | Function | What it is |
|---|---|---|
| Editor | `MindMapEditor(vm, id)` (`ui/notes/MindMap.kt:684-1207`) | a mind-map note (`NoteKind.Map`) to build |
| Preview of a text note | `MindMapScreen(vm, title, body, onClose)` (`:1246-1255`) | a text note's outline drawn as a map, read only |
| Preview of a file | `MindMapPreview(vm, doc, title, onMake, onClose)` (`:1257-1381`) | an OPML file opened from Files or another app |

Plus the small drawing on the desk card (`MapCard`, `ui/home/Cards.kt:276-321`).

---

## 1. Purpose and navigation

### Editor
Entry:
- Dock "+" fan ▸ Mind map (`create_mindmap` "Mind map", icon `Network`, `Candy.Grape`) -> `vm.newNote(Map)` -> `newMindMap(null)`: a map with an empty centre (`ui/home/CreateDock.kt:394`, `ui/AppViewModel.kt:2977`, `:2983-2988`).
- Desk map card tap or long-press ▸ Open (`ui/home/HomeScreen.kt:342`, `:606`).
- Preview ▸ "Make it a mind map": a new map note from the previewed doc (`:1360-1368`, `ui/ClearApp.kt:244-247`).
- `NoteEditor` routes any `Map` note here (`ui/notes/NoteEditor.kt:112-115`).

A mind map opens like Files or a PDF: the dock does **not** morph into a toolbar (`ui/ClearApp.kt:258-261`).

Exit / Back (`:867-876`):
1. typing -> finish typing;
2. an idea selected -> deselect and close the palette;
3. else `vm.closeNote()` (an empty map is pruned, `ui/AppViewModel.kt:3002`).

The glass Back button finishes typing then closes at once (`immediate = true`, no 300 ms beat) (`:1036-1039`).

### Text-note preview
Toolbar ▸ Mind map in a text note sets `mindMap = true`; the preview shows in a `GlassOverlay` over the editor
(`ui/notes/NoteEditor.kt:121-122`, `:290`). Back or the Back button closes it (`:1284`, `:1345`).

### File preview
`openFile` of a `.opml`-type name (`DocumentTypes.isMindMapName`) reads the file if it is under 8 MiB and parses it
with `mindFromOpml`; failure toasts `msg_not_opml` "This file isn't a mind map outline (OPML)." (`ui/AppViewModel.kt:227-237`,
`res/values/strings.xml:1637`). It sets `vm.previewingMap` and adds the file to Recent. `ClearApp` draws it over
everything (`ui/ClearApp.kt:240-249`). Close: `vm.closeMap()`, which also leaves the app when another app handed the
file over (`ui/AppViewModel.kt:2879-2883`).

---

## 2. Data model

`MindNode(text, id = first 12 chars of a UUID)` (`:148-189`):

| Field | Saved | Meaning |
|---|---|---|
| `text` | `t` | the idea's words |
| `id` | `id` | stable id |
| `children` | `k` (only when non-empty) | sub-ideas, in order |
| `color` | `c` (only when >= 0) | picked colour index into `BranchColors`; -1 = inherit |
| `collapsed` | `f` (only when true) | branch folded |
| `dx`, `dy` | `dx`, `dy` (only when non-zero), in **dp** | drag offset from the computed place |
| `parent, depth, tint, side, left, top, width, height, span, hidden, words, wordsKey` | no | set by `layoutMind`, in px |

`MindDoc(root, oneSided)` (`:191-198`). Saved JSON (`:223-225`):

```json
{ "v": 1, "layout": "both" | "right", "root": { "id": "...", "t": "Centre", "k": [ ... ] } }
```

Loading caps the tree at `MAX_NODES = 400` ideas (`:140-141`, `:210-221`, `:227-233`). The editor does not cap new ideas.

The note keeps: `title` = root text trimmed, `body` = outline, `map` = JSON (`:194-197`, `:729-733`).

**Outline** (`MindDoc.outline`, `:235-247`): every non-blank idea under the root, one per line, two spaces per depth,
newlines in an idea replaced by spaces, trailing whitespace trimmed. Used for search, the desk card fallback and sharing.

### Branch colours (`:143-146`)

| Index | Name | Hex |
|---|---|---|
| 0 | Sky | `#0A84FF` |
| 1 | Bubblegum | `#FF4F8B` |
| 2 | Mint | `#00BFB3` |
| 3 | Tangerine | `#FF9F0A` |
| 4 | Grape | `#5E5CE6` |
| 5 | Lemon | `#FFC21A` |
| 6 | Tomato | `#FF5B4F` |
| 7 | Lime | `#34C759` |

(`ui/theme/ClearTheme.kt:30-37`.) `branchColor(i)` = Sky for i < 0, else `BranchColors[i % 8]`.

### Text outline -> tree (`parseOutline`, `:311-349`)

Used when a note has no `map` JSON and by the text-note preview. Title = centre.
- Blank lines skipped.
- Indent: each space = 1, each tab = 2 (`:324-327`).
- `#`..`######` followed by a space: a heading at level `hashes - 1`; it also sets the base level for following lines (`base = hashes`) (`:329-334`).
- Other lines: a leading bullet `-`, `*`, `•`, `+` or `1.`/`1)` (1-3 digits) plus spaces is removed; level = `base + indent / 2` (`:336-337`).
- `**` and `__` removed; empty result skipped (`:339-340`).
- At most 400 ideas (`:341`).
- Parent = the nearest open idea with a lower level (`:342-346`).

### OPML (`:249-309`)

Write (`opml()`): OPML 2.0, head title = root text, nested `<outline text="..."/>`, escaping `& < > "` and newline as `&#10;`, two-space indent.
Read (`mindFromOpml()`): regex tokenizer, not an XML parser, so damaged files still yield what they can. Takes `text`
(or `title`) attributes, unescapes named and numeric entities, nests by open/close tags, up to 400 outlines. One top
outline becomes the centre; several hang from a centre named by `<title>`. No outline -> null.

---

## 3. Layout algorithm (`layoutMind`, `:389-495`)

All numbers below are dp multiplied by density `d`.

### 3.1 Measure (`:396-438`)

Depth-first from the root; a collapsed idea's children are not visited.

| Depth | Font size | Weight | Max text width | Pad X | Pad Y | Min box width |
|---|---|---|---|---|---|---|
| 0 (centre) | 19 | 800 | 240 | 26 | 16 | 96 |
| 1 | 16 | 700 | 210 | 18 | 11 | 56 |
| 2+ | 15 | 500 | 210 | 14 | 9 | 56 |

- Face: Outfit loaded from `R.font.outfit` (`MapType`, `:366-378`); before it loads, the default typeface.
- Text = idea text, or the hint when blank: centre `mindmap_root_hint` "Central idea", others `mindmap_node_hint` "New idea" (`:407`, `res/values/strings.xml:1470-1471`).
- `StaticLayout`, centred, no font padding, max 6 lines, ellipsis at end; width = `ceil(min(desiredWidth, max))` (`:409-420`). Cached per idea by a key of density, depth, font-loaded, blank and text (`:408`).
- Box: width = `max(text width + 2 padX, min width)`; height = `text height + 2 padY` (`:432-433`).
- `hidden` = number of ideas under a folded idea (`:434`).
- Tint: centre -1; own colour if picked; depth 1 takes its index among the root's children; deeper inherit the parent's tint (`:401-406`).

### 3.2 Spans (`:440-448`)

`span(n) = max(n.height, sum(child spans) + gap * (children - 1))`, gap = 24 between the root's children, 12 elsewhere.

### 3.3 Place (`:450-478`)

- Root centred at (0, 0).
- Root children: two-sided -> even indexes go right, odd go left; one-sided ("right") -> all right (`:469`).
- Each side's children are stacked vertically, centred on y = 0, separated by 24 (`:471-476`).
- `place(n, side, edge, centreY)`: horizontal reach from the parent's edge is 64 for depth 1, 40 deeper; right side `left = edge + reach`, left side `left = edge - reach - width`; `top = centreY - height/2`. Children stacked by span with gap 12, centred on the idea (`:450-462`).

### 3.4 Drag offsets (`:479-487`)

Each idea's `(dx, dy) * d` is added to it and to its whole visible branch, cumulatively.

### 3.5 Bounds (`:489-494`)

Union of all boxes, plus a 12-radius square for each fold badge.

### 3.6 Hit tests (`MindLayout`, `:353-364`)

- `hit(x, y, slop, skip)`: the last-drawn idea whose box grown by `slop` holds the point, ignoring `skip`'s branch.
- `badgeAt(x, y)`: a folded idea whose badge centre is within 17 of the point. The badge sits on the box's outer edge: right edge for the right side and the root, left edge for the left side (`:364`).

---

## 4. Painting (`drawMind`, `:537-624`)

Same painter for screen, PNG, PDF and the desk card. Order: all branches, then all boxes in layout order.

### 4.1 Branches (`:555-568`, `taper` `:499-535`)

- From parent to child: start x = for the root `p.cx ± 0.3 * p.width`, else the parent's facing edge; start y = parent centre. End = the child's facing edge at its centre.
- Shape: a cubic S-curve with both control points at the middle x (`mx`), sampled at 22 steps, filled as a ribbon whose width goes linearly from `w0` to `w1`, plus a round cap circle of diameter `w1` at the end.
- Widths: depth 1 = 8 -> 3; depth 2 = 3.8 -> 2; deeper = 2.6 -> 1.5.
- Colour: the child's branch colour at alpha 0.9 (dark) / 0.82 (light).

### 4.2 Boxes (`:569-623`)

| Layer | Value |
|---|---|
| Corner radius | `min(height/2, 26 / 18 / 13)` for depth 0 / 1 / 2+ |
| Shadow | same round rect offset 2.5 down, black at 30 % (dark) / 8 % (light) |
| Centre fill / text | dark: fill `#F2F4FA`, text `#14152B`; light: fill `#1E2233`, text white |
| Depth 1 fill / text | its branch colour; text `#1B1B1F` if colour luminance > 0.5, else white |
| Depth 2+ fill / text | dark `#242842` / light white; text = ink: dark `#F1F3F9`, light `#181B26`; plus a 1.6 stroke in the branch colour at 80 % |
| Hint text | same colour at 50 % alpha when the idea is blank |
| Fold badge | circle radius 11 at the badge point, fill Sky (root) or the branch colour; 2 stroke in `#14152B` (dark) / white (light); count text (`99+` above 99), 11 size, weight 800, white, centred |
| Selected ring | `Candy.Sky`, 2.5 stroke, box grown by 5, radius + 5 |
| Drop target ring | `Candy.Mint`, same size |

### 4.3 Dot grid (`dots`, `:665-680`)

Spacing 26 x zoom, doubled until at least 14; aligned with the pan; round dots of 2.4 stroke; colour white at 7 % (dark)
or `#1E2233` at 9 % (light) (`:1016`). Ground behind: dark `#14152B`, light `#F6F7FB` (`:909`).

---

## 5. Editor layout (`MindMapEditor`)

Back to front (`:910-1206`):

1. Ground colour box (full screen).
2. A layer-backdrop Box holding the `Canvas` (dots + map at `translate(pan) scale(scale)`) (`:912-1026`). The bars' glass reads this layer.
3. Top bar row (`:1030-1064`).
4. Bottom column (`:1066-1182`).
5. More menu when open (`:1185-1205`).

The bars use `rememberGlassInk(c.ink)`: ink adapts to what is under the glass (`:1029`).

### 5.1 Top bar

Row: full width, `statusBarsPadding`, padding horizontal 14, vertical 10, `spacedBy(8.dp)`, centred.

| Element | Values |
|---|---|
| Back | `GlassBackButton`, 40 dp, immediate |
| Name capsule | weight 1, height 44, `glassBar()` (capsule glass, blur 2 dp, `ui/glass/Buttons.kt:194`), padding horizontal 16; `LucideIcons.Network` 17 dp in `Candy.Grape`, 8 dp gap, root text or `mindmap_title` "Mind map" in `ClearType.Title` 15 sp (Outfit 700), 1 line ellipsis |
| Undo | `GlassCircle` 44 dp, `Undo2` 19 dp, label `common_undo` "Undo"; alpha 0.4 when the undo stack is empty (still tappable; does nothing) |
| Redo | same, `Redo2`, `common_redo` "Redo" |
| More | `GlassCircle` 44 dp, `Ellipsis` 19 dp, "More options"; anchor for the menu |

### 5.2 Bottom column

`Alignment.BottomCenter`, full width, `navigationBarsPadding().imePadding()`, padding horizontal 12, vertical 10,
centred, `spacedBy(8.dp)`. One of three states:

**A. Typing** (an idea is being edited) (`:1074-1135`)

Row: full width, `heightIn(min = 58.dp)`, `glassBar(RoundedCornerShape(29.dp))`, padding start 18, end 7, top/bottom 7, `spacedBy(6.dp)`.

| Element | Values |
|---|---|
| Field | its own `TextFieldState` per idea (keyed by idea id), starts with the whole text selected; `ClearType.Body` (15/22) in bar ink; cursor Sky; up to 3 lines; capitalization Sentences; IME action Done -> finish. Has its own graphics layer so the caret blink doesn't redraw the glass (GitHub issue 135) (`:1084-1111`) |
| Hint | "Central idea" or "New idea", Body, ink 45 %, shown when the field is empty |
| Child | `GlassCircle` 44, `Plus` 19, `mindmap_child` "Child": finish, then add a child of this idea |
| Sibling | `GlassCircle` 44, `RowsAdd` 19, `mindmap_sibling` "Sibling" (not for the centre): finish, then add a sibling after it |
| Done | `GlassCircle` 44 with `tint = Candy.Sky`, `Check` 20, `common_done` "Done" |

Live typing: every text change replaces newlines with spaces, writes the idea text, bumps the layout and saves (`:1089-1099`).

**B. An idea selected** (`:1136-1164`)

Palette row (only when `palette` is on and the idea is not the centre), `AnimatedVisibility` enter `fadeIn() + expandVertically()`,
exit `fadeOut() + shrinkVertically()` (Compose default specs): `glassBar()`, padding horizontal 12, vertical 10, `spacedBy(10.dp)`:
- first swatch: a sweep gradient of all 8 colours (closing on Sky), "on" when the idea inherits (`color < 0`), label `mindmap_branch_colour` "Branch colour"; picks -1;
- then 8 solid swatches, no labels.
- `Swatch` (`:1229-1242`): 32 dp, 2 dp ring in bar ink when on, 4 dp inner padding, circle fill, pressable scale 0.85.

Tool row: `glassBar()`, padding horizontal 6, vertical 4. `MapTool` (`:1211-1227`): 58 x 58, pressable scale 0.88, padding vertical 5,
`spacedBy(3.dp)`; 30 dp circle (Sky when lit) with a 19 dp icon (white when lit, else tint); label `ClearType.Label` 10 sp Medium in tint at 80 %, 1 line.

| Tool | Icon | Label | Shown when | Action |
|---|---|---|---|---|
| Child | `Plus` | "Child" | always | `addChild` |
| Sibling | `RowsAdd` | "Sibling" | not centre | `addSibling` |
| Edit | `Pencil` | `mindmap_edit` "Edit" | always | `startEdit` |
| Colour | `Palette` | `mindmap_colour` "Colour" | not centre | toggle palette (lit while open) |
| Fold / Unfold | `EyeOff` / `Eye` | `mindmap_fold` "Fold" / `mindmap_unfold` "Unfold" | has children | `fold` |
| Delete | `Trash2` in `Candy.Tomato` | "Delete" | not centre | `delete` |

**C. Nothing selected** (`:1165-1180`)

- Hint text `mindmap_hint` "Tap an idea to pick it, tap it again to type. Drag it to move it, or drop it on another idea.", `ClearType.Caption`, `c.inkSoft`, centred, padding horizontal 24.
- Row `spacedBy(10.dp)`: `GlassPill` tint Sky, height 48, label `mindmap_add_idea` "Add idea": `Plus` 18 white + 8 dp + text BodyStrong white -> `addChild(root)`; `GlassCircle` 48, `Maximize` 19, `mindmap_fit` "Fit to screen" -> `fit()`.

### 5.3 More menu (`:1185-1205`)

`GlassMenu` from the More button:

| Item | Icon | Action |
|---|---|---|
| `mindmap_fit` "Fit to screen" | `Maximize` | `fit()` |
| `mindmap_one_side` "Branches to the right" / `mindmap_both_sides` "Branches on both sides" | `Network` | undo step, flip `oneSided`, save, then `fit()` after 30 ms |
| `mindmap_save_image` "Save as image" | `ImagePlus` | export PNG |
| `mindmap_save_pdf` "Save as PDF" | `FilePdf` | export PDF |
| `mindmap_save_opml` "Export as OPML" | `FileOutput` | export OPML |

---

## 6. Gestures and motion (editor)

One `awaitEachGesture` loop on the canvas (`:917-1014`). Positions are converted to map space with
`(p - pan) / scale`. On touch down any running glide is cancelled.

| Gesture | Result |
|---|---|
| Down on a fold badge, release without moving | `fold(badge)` |
| Down on an idea (slop 4 dp), release without moving | if typing in that idea: nothing; if typing in another: finish it and select this; if it is already selected: start typing in it; else select it (`Feel.Tick`) (`:991-1006`). The palette closes |
| Down on empty paper, release | finish typing if any, deselect, close palette (`:1007-1011`) |
| Drag beyond touch slop on a non-root idea | finish typing, undo step, select it, close palette, `Feel.Press` (`:947-956`). The idea follows the finger: `dx/dy += delta / scale / density` (dp). Under the finger, another idea (not in its own branch, not its current parent) becomes the drop target with a mint ring; each new target plays `Feel.Tick` (`:957-967`) |
| Release after dragging an idea | over a target (and not pinched): reparent as the target's last child, reset `dx/dy`, unfold the target, `Feel.Confirm`. Else it stays where dropped (its offset kept). Save (`:976-988`) |
| Drag on paper or on the centre | pans the view (the centre never moves) (`:925-926`, `:969`) |
| Two fingers | pinch zoom around the centroid plus pan; scale clamped 0.2..3; clears the drop target; the gesture can't turn into an idea drag afterwards (`:933-942`) |

No fling/inertia on pan, no double-tap zoom, no rotation, no mouse-wheel or keyboard handling.

### Camera motion

| Motion | Spec | Code |
|---|---|---|
| `glideTo(scale, pan)` | `animate(0..1)` with `spring(dampingRatio = 0.9, stiffness = 240)`, lerping scale and pan | `:745-755` |
| `fit()` | bounds into the view less 92 dp top, 130 dp bottom, 20 dp each side; scale clamped 0.25..1.25; first fit on size is instant | `:756-769`, `:877-882` |
| `show(idea)` while typing | scale clamped 0.85..1.6; idea centre to (width/2, 30 % of height) | `:770-773`, `:900-906` |

### Editing flow

- `startEdit(n, isNew)`: an undo step unless new, closes the palette, selects and edits `n`, selection = whole text (`:774-781`). The field takes focus, the keyboard shows, the map glides to it (`:900-906`).
- `finishEdit()`: trims; an empty non-root idea is removed and its parent selected; save; if nothing changed, the undo step is dropped (`:782-799`).
- Keyboard hidden by the user: after a 350 ms grace (so moving to the next idea doesn't end it), typing finishes (`:887-899`).
- A new map with an empty centre starts typing the centre at once (`:883-886`).

### Undo / redo

Snapshots of the whole doc JSON. `keep()` pushes before a change, max 80, clears redo (`:738-744`). `step(from, to)`
finishes typing, swaps the current doc for the popped snapshot, drops a selection that no longer exists, saves,
`Feel.Tick` (`:840-849`). Steps recorded: add child/sibling, delete, fold, colour, drag, layout side, edit of an existing idea.

### Haptics summary

| Action | Feel |
|---|---|
| Add child / sibling | `Rise` (`:807`, `:816`) |
| Delete | `Fall` (`:824`) |
| Fold / unfold | `ToggleOff` / `ToggleOn` (`:831`) |
| Pick colour | `Tick` (`:838`) |
| Undo / redo | `Tick` (`:848`) |
| Select | `Tick` (`:1003`) |
| Drag lift | `Press` (`:954`) |
| New drop target | `Tick` (`:966`) |
| Drop into target | `Confirm` (`:984`) |
| Buttons | GlassCircle / GlassPill default `Tap` (`ui/glass/Buttons.kt:241`, `:360`); MapTool and Swatch via `pressable` `Tap` (`ui/glass/Surfaces.kt:184`) |

---

## 7. Previews (`MindMapPreview`, `:1257-1381`)

- Ground: dark `#14152B`, light `#F6F7FB` (`:1300`).
- Initial fit on first size: scale = `min(0.9 w / bounds w, 0.7 h / bounds h)` clamped 0.25..1.2, centred (`:1302-1310`).
- Gestures: `detectTransformGestures` pan + pinch, scale 0.2..3 (`:1319-1325`). No tap actions.
- Empty map (root has no children): centred text `mindmap_empty` "Write the note as an outline: one idea a line, indented under the idea it belongs to. It is drawn here as a map.", Body, `inkSoft`, padding 40 (`:1312-1316`).
- Top row: `statusBarsPadding`, padding horizontal 16, vertical 10, `spacedBy(10.dp)`: Back (immediate); title (`ClearType.Title` 18 sp, `c.ink`, 1 line, weight 1, 6 dp start); when not empty, two `GlassCircle` (40 dp) with 20 dp icons: `ImagePlus` "Save as image", `FilePdf` "Save as PDF" (`:1340-1358`). No OPML export here.
- Bottom (not empty): `GlassPill` tint `Candy.Grape`, height 50, at bottom centre, `navigationBarsPadding`, 18 dp bottom; `Network` 18 white + 8 dp + `mindmap_make` "Make it a mind map" BodyStrong white (`:1359-1378`). Default action closes the preview and opens a new map note; for OPML files `ClearApp` passes `onMake` that does the same (`ui/ClearApp.kt:244-247`).
- `MindMapScreen` uses the note title or "Mind map" as the centre (`:1252-1253`).

---

## 8. Desk card (`MapCard`, `ui/home/Cards.kt:276-321`)

Lavender tone paper, min height 156, padding 18, pressable scale 0.96. Top: `Network` 14 dp + "Mind map" caption 11 sp at
tone ink 75 %; 6 dp; the centre idea as `CardTitle` (800, 27/29) in tone accent, 3 lines; 10 dp; a 92 dp tall well
(rounded 16 dp, dark `#14152B` 55 % / white 55 %) with the whole map drawn at `min(fit, 0.6)` scale; the updated date
bottom-right (Caption 10.5 sp, ink 55 %). The doc comes from `map` JSON, else `parseOutline(title, body)`.

---

## 9. State

| State | Kind | Code |
|---|---|---|
| `doc` | `remember(id)`; from `note.map` or the outline | `:707` |
| `version` | Int bumped to re-layout after in-place mutation | `:708`, `:724` |
| `undo`, `redo` | `ArrayList<String>` per note | `:709-710` |
| `selected`, `editing`, `palette`, `target`, `menuAt` | `remember` | `:712-718` |
| `scale`, `pan`, `view`, `fitted` | camera | `:720-723` |

Saving: `save()` writes `title`, `body` (outline) and `map` when the JSON changed (`:729-733`); called on every change
and while typing. File write follows `Notes.save` (250 ms debounce, `notes/Notes.kt:143-152`). Camera position, selection
and undo history are not saved; reopening fits the map again.

---

## 10. Backend and export

No Rust engine call. Export (`export`, `:850-865`; preview `save`, `:1286-1297`):

1. Deep copy the doc through JSON.
2. On `Dispatchers.Default`, write `cacheDir/map-<nanoTime>.<kind>` with `writeMind` (`:626-660`):
   - `opml`: the OPML text;
   - `pdf`: Android `PdfDocument`, one page sized to the bounds + 36 dp padding with 1 dp = 1 pt, white background, light-theme drawing;
   - `png`: bounds + 36 dp padding, scaled down so the long side is at most 4096 px, ARGB_8888, background dark `#14152B` / light `#F8F9FC`, current theme drawing, PNG quality 100.
3. File name: root text (preview: title) with `\ / : * ? " < > |` and newlines turned to spaces, trimmed, at most 60 chars, else "Mind map" (`:662-663`).
4. Mime: `application/pdf`, `image/png`, `text/x-opml`.
5. `vm.deliverFile` saves to Downloads (MediaStore), deletes the temp file, and toasts "Saved as %1$s in Downloads (%2$s)" with an Open action that sends `ACTION_VIEW` (`ui/AppViewModel.kt:2376-2384`, `:2472-2474`).
6. Failure to write: toast `common_file_unreadable` "The file couldn't be read."; save failure: the error's message.

---

## 11. Edge cases

| Case | Behaviour |
|---|---|
| More than 400 ideas in a file or outline | extra ideas dropped on load (`:217`, `:300`, `:341`) |
| More than 400 added in the editor | allowed; trimmed on the next load |
| Long idea text | wraps at 210/240 dp, max 6 lines, ellipsis |
| Blank idea left after typing | removed (centre stays, shows the hint) |
| Dragging the centre | pans instead |
| Dropping an idea on its own child | impossible: its branch is skipped by the hit test (`:963`) |
| OPML over 8 MiB | refused with "This file isn't a mind map outline (OPML)." (`ui/AppViewModel.kt:230-231`) |
| Dark mode | ground, inks and box fills switch (section 4); PDF export always light |
| Process death | camera, selection and undo lost; map on disk |
| Tablet / landscape | no special layout; fit uses the view size |

---

## 12. Screenshots

To be filled in on the second pass.

---

## 13. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| Canvas with pan/zoom | — | **Missing**: a zoomable canvas widget with a pinch/pan gesture recogniser and a single-gesture state machine (tap, drag idea, pan, pinch) |
| `StaticLayout` boxed text | text layout | needs centred wrap at max width, max lines with ellipsis |
| Tapered branch ribbons | paint paths | needs filled path drawing |
| Bars with `glassBar` | `panel` (glass capsule) | |
| Name capsule, Undo/Redo/More circles | `button` (glass round) | |
| Typing bar field | `text_edit` with `rows(3)` | needs IME Done action, select-all on focus, programmatic focus, IME-hidden callback |
| `MapTool` | `button` (icon over label) | |
| Palette swatches | `color_picker` or custom buttons | sweep-gradient swatch needed |
| Palette show/hide | `collapsing` | fade + expand vertically |
| More menu | `menu` | morph from the button |
| `GlassPill` Add idea / Make it a mind map | `button` (tinted capsule) | |
| `glideTo` spring | animation `Spring` (damping 0.9, stiffness 240) | |
| PNG / PDF / OPML export | — | **Missing**: offscreen raster target and PDF writing; the engine could own these (it already writes PDFs) |
| Downloads save + toast with Open | `toast` + host command | MediaStore is host-side |
