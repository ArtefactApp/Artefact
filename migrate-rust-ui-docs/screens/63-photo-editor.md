# 63 Photo editor

Source: `ui/notes/PhotoEditor.kt` (1331 lines), `ui/notes/PhotoMarks.kt` (486 lines), engine binding
`engine/mobile/src/photo.rs`. Callers in `ui/AppViewModel.kt` and `ui/ClearApp.kt`.
Kotlin paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

---

## 1. Purpose

A dark, full-screen picture editor. A glass mode switch at the top picks what the bars at the bottom do
(`ui/notes/PhotoEditor.kt:240-251`):

| Mode | What it does |
|---|---|
| Adjust | LightCraft light and colour, one slider at a time; hold the picture to see the original |
| Crop | frame with corner and edge handles, straighten dial ±45°, quarter turns, mirror, aspect shapes |
| Blur | paint blur or pixelation over parts of the picture; an eraser takes it back |
| Draw | freehand pen in 10 colours with a width |
| Text | tap to write words; drag to move, pinch to size and turn |

Developing (Adjust + Crop geometry) is done by the Rust LightCraft pipeline. Brush strokes, pen strokes and words
("marks") are painted on top of its output in Kotlin, the same way for the preview and the save (`:248-250`).

### Entry points

| Entry | State set | Code |
|---|---|---|
| Tap a picture in the note editor | `vm.editingPhoto = noteId to name` | `ui/notes/NoteEditor.kt:254` |
| Desk Images shelf picture card | same | `ui/home/HomeScreen.kt:347` |
| Desk long-press ▸ `photo_edit` "Edit picture" | same | `ui/home/HomeScreen.kt:607` |
| Tools tab ▸ Edit photo | `vm.pickPhotoToEdit()`: photo picker, the picture becomes a new note with that one image, `photoSaveCopy = true`, then `editingPhoto` | `ui/desk/Common.kt:100`, `ui/AppViewModel.kt:3131-3140`, `:3163-3176` |
| Open an image file (Files, Recent, another app) | `vm.editingImage = OpenedImage(uri, file, fromOtherApp)`; added to Recent | `ui/AppViewModel.kt:239-247`, `:2885-2886`, `:3914` |

`ClearApp` draws it over everything, in a box that swallows touches (`ui/ClearApp.kt:231-239`). The dock is hidden
meanwhile (`ui/ClearApp.kt:269`).

### Exits

| Exit | Behaviour | Code |
|---|---|---|
| X (Cancel) | `rememberBeat(onClose)`: closes 300 ms after the tap, discarding changes; no confirmation | `:450`, `:831-833`, `ui/glass/Buttons.kt:162-185` |
| Check (Done) | after the 300 ms beat: unchanged -> close; else save, then close | `:451-492` |
| System Back | typing -> finish typing; a label chosen -> unchoose; else the same as X | `:494-500` |
| Close for an opened file | `vm.closeImage()`: also leaves the app if another app handed the file over | `ui/AppViewModel.kt:2888-2893` |

---

## 2. Layout

Back to front (`:510-1126`):

1. Black ground `#090A0F`, full screen (`:511`).
2. A layer-backdrop Box with the **picture area**: `statusBarsPadding().navigationBarsPadding()`, then padding top 66, bottom 168, start 12, end 12 dp; size kept in `area` (`:512-519`). It holds the Canvas and the "Original" label.
3. Chrome over it, glass reading the picture layer (`:821-1050`): the top bar column and the bottom bar column.
4. The typing overlay when writing words (`:1052-1124`).

Ink on all chrome: `rememberGlassInk(Color.White)` (adapts to what is under the glass) (`:822`).

### 2.1 Picture drawing (`:723-807`)

**Non-Crop modes**: the preview bitmap fitted (centred, aspect kept) into the area (`fit`, `:213-222`), clipped to a
rounded rect of 20 dp; marks painted on top (not while comparing; the label being typed is hidden; in Text mode the
chosen label gets its dashed frame). Extra overlays:
- centre guide (Text drag snapping): vertical line `Candy.Lemon` 90 %, 1.5 dp, full picture height (`:796-798`);
- brush ring under the finger in Blur/Draw: radius = width x long side / 2; white 90 % 1.5 dp ring plus a black 25 % 1 dp ring 1.5 dp outside (`:799-804`).

**Crop mode**: the uncropped turned picture (`framePic`) fitted into the area less 22 dp all round, rotated by the
straighten angle about its centre (`:727-737`, `:506`). Over it:

| Layer | Value | Code |
|---|---|---|
| Outside dim | whole canvas minus the crop rect (even-odd), `#090A0F` at 72 % | `:740-745` |
| Thirds grid | 2 + 2 lines, white at 55 % x `gridAlpha`, 1 dp; `gridAlpha` fades 0 -> 1 while a crop drag is active (`Fluid.quick()`, 260 ms) | `:724`, `:746-753` |
| Frame | white 90 %, 1.2 dp stroke | `:754` |
| Corner arms | white, 3.5 dp round-cap lines, arm length `min(22 dp, min(w, h) / 3)`, drawn half a stroke outside the corner | `:755-764` |
| Edge handles | only with Free shape: white 3.5 dp lines, half-length `min(13 dp, min(w, h) / 6)`, centred on each edge | `:765-771` |

**"Original" label**: while comparing, a capsule at top centre, 12 dp from the top: black 58 %, padding 14 x 7 dp,
`photo_original` "Original" in `ClearType.Label` (13 sp Medium) white; fade in/out `Fluid.fade()` (200 ms, `Fluid.Soft`
`cubic(0.25, 0.1, 0.25, 1)`) (`:808-817`, `ui/glass/Motion.kt:146`, `:171`).

### 2.2 Top bar (`:824-860`)

Column: status-bar spacer, then a Row with padding horizontal 14, vertical 8, `spacedBy(8.dp)`:

| Element | Values |
|---|---|
| Cancel | `GlassCircle` 44 dp, ink white, `LucideIcons.X` 19 dp, label `common_cancel` "Cancel" |
| Mode switch | weight 1 (section 3.1) |
| Done | `GlassCircle` 44 dp, ink white, `tint = Candy.Sky` when changed (else plain glass), `Check` 20 dp, label `common_done` "Done" |

Under the row, right-aligned with 14 dp end padding, the **Reset** pill shows while anything is changed (fade in/out
`Fluid.quick()`): `GlassPill` height 32, horizontal padding 12, text `photo_reset` "Reset" in Label 12 sp `Candy.Lemon`
(`:850-859`).

### 2.3 Bottom bars (`:862-1049`)

Column at bottom centre, full width, padding horizontal 12, vertical 8, `spacedBy(8.dp)`, ending with a navigation-bar
spacer. Each bar is its own `glassBar()` (capsule glass, blur 2 dp) so only the touched one reacts (`:868-869`).
The first bar is 72 dp tall, the second 62 or 70 dp. Contents per mode in section 3.

### 2.4 Insets, phones, tablets

`statusBarsPadding`/`navigationBarsPadding` on the picture area; status spacer on top; navigation spacer at the bottom.
No IME padding on the bars (the typing overlay has its own `imePadding`, `:1073`). No phone/tablet branch in the file.

---

## 3. Components and tools

### 3.1 Mode switch (`ModeSwitch`, `:1150-1175`)

48 dp tall `glassBar()`, padding 4. A `Candy.Sky` capsule one fifth wide slides to the current mode:
`animateDpAsState` with `spring(dampingRatio = 0.78, stiffness = 520)` (`:1156-1157`). Five equal cells, each pressable
(scale 0.92, clipped capsule), icon 15 dp over label `ClearType.Label` 9.5 sp (SemiBold when on, Medium off), 1 line;
white when on, ink 80 % off.

| Mode | Icon | Label |
|---|---|---|
| Adjust | `LucideIcons.SlidersHorizontal` | `photo_adjust` "Adjust" |
| Crop | `LucideIcons.Crop` | `photo_crop` "Crop" |
| Blur | Material `Icons.Rounded.BlurOn` | `photo_blur` "Blur" |
| Draw | `LucideIcons.PenLine` | `photo_draw` "Draw" |
| Text | `LucideIcons.Type` | `photo_text` "Text" |

(`:184-191`.) Picking: finish typing if any; `Feel.Tick` if it changed; leaving Text unchooses the label (`:834-839`).

### 3.2 Shared bar pieces

| Piece | Values | Code |
|---|---|---|
| `ValueReadout` | 76 dp wide column: label `ClearType.Label` ink 66 %, 1 line; value `ClearType.Title` 21 sp, `Candy.Lemon` when lit else ink | `:1177-1183` |
| `FeltSlider` | Material3 `Slider`; thumb and active track `Candy.Sky`, inactive track ink 22 %. Haptic every 1/40 of the range: `Feel.Tick`, or `Feel.Tap` when the value crosses or lands on zero (ranges below zero only) | `:1185-1207` |
| `ToolTab` | 68 x 62, pressable 0.9, padding vertical 4, `spacedBy(2.dp)`; 34 dp capsule (Sky when selected) with 19 dp icon (white when selected); a 7 dp `Candy.Lemon` dot at top-end when the value is non-zero and not selected; label 10 sp (SemiBold selected / Normal), ink or ink 62 % | `:1265-1289` |
| `Chip` | 38 dp capsule, Sky when on else ink 8 %, pressable 0.92, padding horizontal 13; optional 16 dp icon + 6 dp; label 12 sp (SemiBold on / Medium), white when on | `:1291-1306` |
| `RoundTool` | 42 dp circle, pressable 0.88; 19 dp icon at 35 % when disabled; the tap does nothing when disabled | `:1308-1317` |

### 3.3 Adjust (`:871-889`)

Bar 1 (72 dp, padding horizontal 16, `spacedBy(12.dp)`): readout of the selected adjustment + slider for it.
The slider snaps to exactly 0 within 1.2 % of the range around 0 (`:876`).

Bar 2 (70 dp): `LazyRow` of `ToolTab`s, content padding 8, `spacedBy(2.dp)`; tap selects.

| Adjustment | JSON section.field | Range | Readout | Icon | Label |
|---|---|---|---|---|---|
| Exposure | `light.exposure` | -3..3 | 2 decimals | `LucideIcons.Sun` | "Exposure" |
| Contrast | `light.contrast` | -100..100 | integer | `LucideIcons.Contrast` | "Contrast" |
| Highlights | `light.highlights` | -100..100 | integer | `LucideIcons.Highlights` | "Highlights" |
| Shadows | `light.shadows` | -100..100 | integer | `LucideIcons.Shadows` | "Shadows" |
| Whites | `light.whites` | -100..100 | integer | `Icons.Rounded.WbSunny` | "Whites" |
| Blacks | `light.blacks` | -100..100 | integer | `LucideIcons.Moon` | "Blacks" |
| Vibrance | `color.vibrance` | -100..100 | integer | `LucideIcons.Palette` | "Vibrance" |
| Saturation | `color.saturation` | -100..100 | integer | `LucideIcons.Droplet` | "Saturation" |
| Clarity | `effects.clarity` | -100..100 | integer | `LucideIcons.Sparkles` | "Clarity" |
| Sharpen | `detail.sharpen_amount` | 0..150 | integer | `Icons.Rounded.Details` | "Sharpen" |
| Vignette | `vignette.amount` | -100..100 | integer | `Icons.Rounded.Vignette` | "Vignette" |
| Texture | `effects.texture` | -100..100 | integer | `LucideIcons.Droplet` | `photo_texture` "Soften / Texture" |

(`:159-182`, `res/values/strings.xml:177`, `:1091-1103`.) Readout format: "0" near zero, else `+` or `−` (U+2212) and
the absolute value (`shown`, `:201-206`).

**Compare**: in Adjust mode, pressing and holding the picture shows `original` (no adjustments, same orientation and crop,
no marks) and the "Original" label; release shows the edit again (`:522-526`, `:775`, `:785`).

### 3.4 Crop (`:890-915`)

Bar 1 (72 dp, padding start 16 end 8, `spacedBy(10.dp)`): readout `photo_straighten` "Straighten" with the angle
(`+1.5°` / `−1.5°` / `0°`, one decimal, `degrees`, `:208-211`) and the straighten dial.

Bar 2 (62 dp, padding horizontal 6): `RoundTool` `LucideIcons.RotateCw` "Rotate"; `RoundTool` `Icons.Rounded.Flip` "Mirror";
a 1 x 28 dp divider in ink 20 % (horizontal padding 4); a `LazyRow` of shape chips (`spacedBy(6.dp)`).

Shapes (`SHAPES`, `:193-194`): Free (`photo_free`), Original (`photo_shape_original`, the picture's own ratio), 1:1, 4:5, 3:4, 4:3, 16:9, 9:16.

**Straighten dial** (`StraightenDial`, `:1209-1263`): a ruler sliding under a fixed needle.
- 9 dp per degree; ticks from −45 to 45; faded towards the ends (`1 - |x - cx| / cx`).
- Minor tick: 8 dp tall, 1.1 dp, ink at 45 %. Major (every 5°): 15 dp, 1.6 dp, ink 85 %. Zero: 22 dp, `Candy.Lemon`.
- Needle: `Candy.Sky` line 30 dp tall, 3 dp, round cap, plus a 3 dp radius dot 18 dp above centre.
- Horizontal drag: `angle -= dx / 9dp`, clamped ±45; snaps to 0 inside ±0.6°, else rounded to 0.1°. Haptic each whole degree crossed: `Feel.Tick`, or `Feel.Tap` when reaching or leaving 0.
- Double tap: back to 0 (`Feel.Tap` if it was not 0).

**Frame gestures** in the picture area (`:527-597`). Positions are in the fitted frame box; the crop is normalised 0..1.

| Touch starts | Handle | Drag does |
|---|---|---|
| within 30 dp of a corner | 0-3 | moves that corner, the opposite corner fixed; min size 56 dp x 56 dp; with a shape, the ratio is kept |
| within 22 dp of an edge (Free only) | 4-7 | moves that edge, min 56 dp |
| inside the frame | 8 | moves the frame, x then y, so it slides along an edge it meets |
| elsewhere | — | nothing |

Every step is limited by `constrain` so all four corners stay on the straightened picture (bisection, 18 steps,
`ui/notes/PhotoMarks.kt:84-95`; `fits`, `:67-82`). The first moment a resize is blocked plays `Feel.Tick` (`:588-591`).
The grid shows while dragging. `baseCrop` remembers the hand-set crop.

**Actions** (`:380-429`):

| Action | Effect | Haptic |
|---|---|---|
| Straighten | `crop = fitInside(baseCrop, angle)`: shrinks the hand-set crop towards the centre until it fits (bisection 20 steps, `ui/notes/PhotoMarks.kt:97-112`) | dial's |
| Shape | `aspect` set (Free -> none, Original -> width/height); crop = largest crop of that ratio about the current crop's centre, kept on the picture (`ui/notes/PhotoMarks.kt:114-132`) | `Tick` |
| Rotate | turns + 1 (clockwise); crop, base crop, aspect, frame size and every mark turned with the picture | `Spin` |
| Mirror | turns = `(4 - turns) mod 4`, mirror flipped, angle negated; crop and marks mirrored | `Tap` |
| Reset | adjustments cleared; frame back to the EXIF frame; shape Free; marks cleared | `Fall` |

The start frame follows the file's EXIF orientation 1-8 as (mirror, quarter turns) (`exifFrame`, `:1131-1148`).

### 3.5 Blur (`:916-937`)

Bar 1: readout `photo_brush` "Brush" with `brush x 100` (2..16), slider 0.02..0.16 (share of the picture's long side,
default 0.06, `:302`), and a dot preview in a 34 dp box: diameter `10 + (brush - 0.02) / 0.14 x 24` dp, ink 85 %, animated
`Fluid.quick()`.

Bar 2 (62 dp, padding horizontal 8, `spacedBy(6.dp)`): chips Blur (`BlurOn`), `photo_pixelate` "Pixelate" (`GridOn`),
`photo_erase` "Erase" (`LucideIcons.BrushCleaning`); spacer; `RoundTool` `Undo2` "Undo", enabled while any blur stroke
exists: removes the last `Smudge`, `Feel.Tick`.

Painting: a finger down inside the picture starts a `Smudge(kind, width)`; points are added each time the finger moves
more than 2.5 dp; positions are stored normalised to the turned picture (`:598-623`).

### 3.6 Draw (`:938-964`)

Bar 1: readout `photo_pen` "Pen" with `penWidth x 1000` (4..40), slider 0.004..0.04 (default 0.012, `:303`), dot preview
diameter `6 + (penWidth - 0.004) / 0.036 x 26` dp in the pen colour.

Bar 2: 10 colour dots (24 dp, 30 dp when selected; border 1 dp black 25 % or 2 dp white when selected; pressable 0.88;
`Feel.Tick`); spacer; Undo (last `Pen`). Default colour `Candy.Tomato` (`:304`).

Points added every 2 dp of travel (`:624-649`).

Colours (`INKS`, `:196-199`): white, `#141414`, Lemon `#FFC21A`, Tangerine `#FF9F0A`, Tomato `#FF5B4F`, Bubblegum `#FF4F8B`,
Grape `#5E5CE6`, Sky `#0A84FF`, Mint `#00BFB3`, Lime `#34C759`.

### 3.7 Text (`:965-1045`)

Bar 1 (72 dp): with no label chosen, help text `photo_text_help` "Tap the picture to write on it. Drag words to move them,
pinch to size and turn them." (Label, ink 72 %, centred). With a label chosen: a `LazyRow` of the 10 colours (34 dp,
ring 2 dp white when on else 1 dp white 25 %, 4 dp inset; `Feel.Tick`); picking also sets the colour for the next label.

Bar 2 (62 dp):
- `GlassPill` tint Sky, height 42, padding 14: `Plus` 16 + 6 dp + `photo_add_text` "Add text" -> a new label at the picture centre, typing at once.
- With a label chosen: font button (42 dp circle, shows `photo_font_sample` "Aa" in that font, Bold 17 sp; cycles 4 fonts, `Feel.Tick`), style button (42 dp, `StyleGlyph`, cycles 3 styles, `Feel.Tick`), `RoundTool` `Pencil` "Edit" (start typing), `RoundTool` `Trash2` in Tomato "Delete" (`Feel.Fall`).

Fonts (`:224-229`, `ui/notes/PhotoMarks.kt:292-297`): 0 sans-serif, 1 serif, 2 monospace, 3 cursive, all bold.
Styles (`StyleGlyph`, `:1319-1331`): 0 plain "A" 18 sp Black weight; 1 filled 24 x 20 dp tag, 6 dp corners, "A" 13 sp dark; 2 outlined tag, 1.5 dp border.

Text gestures (`:650-720`):

| Gesture | Result |
|---|---|
| Tap a label (box + 10 dp slop) | first tap chooses it (`Feel.Tick`); tap on the chosen label starts typing |
| Tap empty picture with a label chosen | unchoose |
| Tap empty picture with none chosen | new label there, rotation `-angle` (reads level), last used colour/style/font; typing starts |
| Drag a label (beyond touch slop) | moves it, keeping the grab offset; snaps to the vertical centre line within 9 dp, showing the Lemon guide; `Feel.Tick` on snapping |
| Two fingers with a label chosen | size x zoom (clamped 0.015..0.45 of the long side), rotation + twist, centre + pan |

**Typing overlay** (`:1052-1124`): full screen black 64 %; a tap on it finishes; `navigationBarsPadding().imePadding()`.
- Top-right: `GlassPill` tint Sky, height 42, `common_done` "Done" (BodyStrong white).
- Centre: `BasicTextField`, padding horizontal 28, 30 sp / 36 sp, bold, centred, in the label's colour and font; cursor Sky; hint `photo_text_hint` "Type here" in white 45 %. Multi-line (newlines kept; trailing whitespace trimmed on finish).
- Bottom: a centred row of 32 dp colour dots (border 2.5 dp white when on, else 1.5 dp white 40 %; 3 dp inset), 14 dp above the keyboard.
- Focus and keyboard 60 ms after it opens; hiding the keyboard finishes typing (`:1056-1071`).
- Finish: blank text removes the label; else it is kept and chosen (`:437-448`).

---

## 4. Marks and how they are drawn (`ui/notes/PhotoMarks.kt`)

All marks live in the **turned** picture's coordinates (after quarter turns and mirror, before straighten and crop),
normalised 0..1. Widths and sizes are shares of the turned picture's long side (`:140-168`).

`Placement(w, h, angle, crop, outW, outH)` maps them to a developed output of `outW x outH` px and back
(`out`, `back`; LightCraft's `output_to_source` inverted) (`:199-230`): rotate about the centre by `angle`, subtract the
crop origin, scale by `outW / (crop.w x w)`. `long` = long side in output px.

### 4.1 Blur and pixelate (`paintMarks`, `:389-455`; `fxOf`, `:232-251`)

- `fxOf(picture)`: a blurred copy at 320 px long side (three box-blur passes of radius 7, across and down, approximating a Gaussian, `:253-290`) and a pixel copy at 44 px long side.
- For each kind present (blur, then pixels): `saveLayer` over just the bounding box of all strokes; draw every stroke of that kind as a black round-cap path (a single point as a dot), and Erase strokes with `CLEAR` in their order; then draw the fx bitmap stretched over the whole output with `SRC_IN` (bitmap filtering on for blur, off for pixels so blocks stay sharp); restore.
- The preview and the save use the same code; the save computes `fxOf` from the full developed picture.

### 4.2 Pen (`:456-484`)

Round cap and join stroked paths in the pen colour, width = share x long side; one point -> a dot. Drawn over the blur, under the words.

### 4.3 Words (`drawLabel`, `:339-387`)

`size = label.size x long`; skipped under 1 px. `StaticLayout`, centred, width of the widest line; pad = 0.34 size; box =
layout grown by pad horizontally and 0.6 pad vertically. Drawn at the label centre, rotated `rotation + angle`.
`light(colour)` = luma `0.299 r + 0.587 g + 0.114 b > 165`.

| Style | Drawing |
|---|---|
| 0 plain | text in colour with a shadow: radius 0.12 size, dy 0.04 size, colour black 50 % on light text else white 35 % (`0x59FFFFFF`) |
| 1 tag | rounded rect radius 0.36 size in the colour; text `#141414` on light colours, else white |
| 2 outline | stroke 0.14 size, round join, in `#141414` / white; then fill in the colour |
| chosen | dashed white frame: stroke `max(long x 0.003, 1.5)`, dash `long x 0.012` on / `long x 0.008` off, shadow `long x 0.004` black 60 %; box grown by 0.4 pad, radius 0.4 size |

Hit box: `labelBox` with the same pad, rotated test (`:319-337`).

---

## 5. Interactions summary and motion

| Motion | Spec | Code |
|---|---|---|
| Mode capsule slide | spring damping 0.78, stiffness 520 | `:1156` |
| Thirds grid fade | `Fluid.quick()` 260 ms | `:724` |
| Original label | `Fluid.fade()` 200 ms | `:810-811` |
| Reset pill | `Fluid.quick()` fade | `:852-853` |
| Brush / pen dot size | `animateDpAsState` `Fluid.quick()` | `:921`, `:943` |
| Buttons | glass press of `GlassCircle`/`GlassPill`; `pressable` jelly scale | shared components |

No pinch-zoom of the picture itself, no pan, no keyboard shortcuts, no stylus pressure.

---

## 6. State

| State | Notes | Code |
|---|---|---|
| `values: Map<Adjust, Float>`, `selected`, `mode` | `remember(name)` | `:290-292` |
| `frame: PhotoFrame(turns, mirror, angle, crop)` | start = EXIF frame | `:294-295`, `ui/notes/PhotoMarks.kt:50-65` |
| `baseCrop`, `shape`, `aspect` | crop helpers | `:297-299` |
| `marks` list, `marksVersion` | redraw counter | `:300-301` |
| `brush`, `penWidth`, `penInk`, `smudgeKind` | tool settings, defaults 0.06, 0.012, Tomato, Blur | `:302-305` |
| `chosen`, `typing`, `typed`, `lastInk/lastStyle/lastFont` | text | `:307-314` |
| `preview`, `fx`, `original`, `framePic`, `frameSize` | rendered bitmaps | `:317-323` |
| `changed` | any non-zero adjustment, frame differs from EXIF, or any mark | `:328` |

Nothing is saved until Done. No undo for adjustments, crop or text (only Reset); per-tool undo for blur and pen strokes; no redo.
Process death loses the edit.

### Develop settings JSON (`settings()`, `:330-345`)

```json
{ "light": { "exposure": 0.5, "contrast": 20 }, "color": { "vibrance": 10 },
  "effects": { "clarity": 5 }, "detail": { "sharpen_amount": 40 }, "vignette": { "amount": -30 },
  "orientation": "Rotate90",
  "crop": { "geometry": { "rect": { "x0": 0.1, "y0": 0.0, "x1": 0.9, "y1": 1.0 }, "angle": 2.5 } } }
```

Only non-zero values are written. Orientation names: `Normal`, `FlipH`, `Rotate90`, `Transverse`, `Rotate180`, `FlipV`,
`Rotate270`, `Transpose` (`ui/notes/PhotoMarks.kt:55-62`). `crop` is written when the angle is non-zero or the crop is not whole.

---

## 7. Backend

Rust object `PhotoEditor` (UniFFI) (`engine/mobile/src/photo.rs:22-96`):

| Call | Kotlin use | Engine behaviour |
|---|---|---|
| `PhotoEditor()` | one per screen, `remember(name)` (`:285`) | holds the last decoded source |
| `render(path, json, maxSide)` | preview 1280, frame picture 1280, frame size 1536, original 1280 | decodes at most 2048 px for previews and keeps it; `max_side` clamped 16..2048; returns RGBA (`photo.rs:15-17`, `:64-73`) |
| `exportJpeg(path, json, out, quality)` | save | decodes the full picture, develops, JPEG at quality 1..100 (`photo.rs:75-90`) |
| `release()`, `close()` | on dispose (`:286`) | drops the decoded source |

Render pipelines, all on `Dispatchers.Default` (`:347-378`):

| Flow | Trigger | Settings | Size |
|---|---|---|---|
| Preview | settings change, `distinctUntilChanged`, debounce 70 ms, `collectLatest` | all | 1280; also computes `fx` |
| Frame picture | only in Crop mode, debounce 40 ms | no crop | 1280 |
| Frame size | turns or mirror change | no adjust, no crop | 1536 (only its size is used) |
| Original | frame change, after 120 ms | no adjust | 1280 |

### Save (`:451-492`)

1. No marks: `exportJpeg(source, json, outputDir/edited-<ms>.jpg, 92)`.
2. With marks: export at quality 100 to `cacheDir/developed-<ms>.jpg`, decode mutable (half size on out-of-memory, `:231-238`), paint the marks with a `Placement` of the developed size (and `fxOf` if any blur), compress JPEG 92 to the output, delete the temp.
3. Success -> `onSaved(output)`; failure -> toast `photo_not_saved` "The picture couldn't be saved.". Then close.

Where the result goes:

| Opened from | `outputDir` | `onSaved` |
|---|---|---|
| A note picture | the notes media folder (`source.parentFile`) | replaces the name in `note.images` (old file kept on disk); if opened as the Edit photo tool, also copies to Downloads as "Artefact photo yyyy-MM-dd HH-mm-ss.jpg" with toast "Saved as %1$s in Downloads" (`:252-262`, `ui/AppViewModel.kt:3142-3161`) |
| An image file | `cacheDir` | saved to Downloads as "<name> edited.jpg" (original untouched), toast, temp deleted (`:264-271`, `ui/AppViewModel.kt:2895-2905`) |

There is no progress indicator during save; `saving` only blocks a second Done (`:452`, `:457`, `:489`).

---

## 8. Edge cases

| Case | Behaviour |
|---|---|
| Decode or render fails | preview stays empty or keeps the last good image (`?: return@collectLatest`, `?: framePic`, `?: original`) |
| Huge picture | previews decode at 2048 px; save decodes full; marks path halves on OOM |
| EXIF-rotated photo | starts upright; Reset returns to EXIF, not to raw |
| Done with no change | closes without writing |
| Cancel with changes | discarded without asking |
| Label text blank on finish | label removed |
| Dark mode | the editor is always dark (`#090A0F`, white ink) |
| Tablet / landscape | same layout; picture area just grows |
| Another app opened the image | closing returns to that app (`ui/AppViewModel.kt:2892`) |

---

## 9. Screenshots

To be filled in on the second pass.

---

## 10. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| Mode switch | `segmented` (thumb slides) | needs icon-over-label segments and spring 0.78 / 520 |
| Cancel / Done | `button` (round glass, tint when changed) | |
| Reset pill, Add text, Done pills | `button` (capsule) | |
| `FeltSlider` | `slider` | needs a notch haptic every 1/40 and a stronger one through zero, snap-to-zero band |
| `ToolTab` strip | `list` / `scroll` horizontal + `button` | changed dot |
| Shape and blur chips | `segmented` or chip buttons | |
| Straighten dial | — | **Missing**: a ruler dial (drag, snap, double-tap reset) |
| Crop frame | — | **Missing**: crop overlay widget with handles, dim, grid; the constraint maths is in `PhotoMarks.kt` |
| Blur / pixelate / pen painting | `drag` for pointer tracking | **Missing**: offscreen layer compositing (`saveLayer`, `CLEAR`, `SRC_IN`), box blur; could move into the engine next to LightCraft |
| Text labels | — | **Missing**: transformable text object (drag, pinch scale, rotate) and outlined / tag text rendering |
| Typing overlay | `text_edit` multi-line + dim `panel` | needs IME-hidden callback |
| Compare on hold | `press` | long hold state |
| Colour dots | `color_picker` or buttons | fixed palette of 10 |
| Develop | engine `PhotoEditor` already in Rust | call directly, no FFI hop |
