# Glass buttons: pill, chip, circle, header button, Back, bar glyph, glass bar, text action, BarIcon

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Press physics are in
`press-effect.md`; the effect stack in `glass-styles.md`; adaptive ink in `adaptive-ink.md`.

## The shared core: `Modifier.glassControl` (private)

`ui/glass/Buttons.kt:58-159`. Every glass button (pill, chip, circle) is this.

| Param | Default | Meaning |
|---|---|---|
| `shape` | — | Outline (pill: `ChromeCapsule`, chip: `Capsule`, circle: `CircleShape`) |
| `onClick` | — | Tap action |
| `onLongClick` | — | Long-press action; **armed** at long-press time, **runs on finger lift** (`Buttons.kt:59-60`, `102-112`, `154`) |
| `tint` | — | Candy colour (makes it a vivid "candy" button) or Unspecified |
| `surface` | — | A wash over the glass or Unspecified |
| `blur` | — | Designed blur (all callers pass 2 dp) |
| `label` | — | Accessibility `contentDescription` (`Buttons.kt:158`) |
| `fill` | null | Lambda read at draw time: a colour drawn on top (a selected chip) (`Buttons.kt:144-146`) |
| `tap` | `Feel.Tap` | Haptic on tap; null = none |
| `bloom` | true | Long hold grows the control (`InteractiveHighlight(longPressExpand = bloom)`) |
| `tintAt` | null | Lambda read at draw time instead of `tint` (a colour that follows a pager) |
| `candyBase` | true | Draw a white α0.42 base under the candy |
| `adaptWash` | true | Under adaptive luminance, draw the milk/smoke wash |
| `aroundOut` | null | Reports the surround reading (so a morph can wear the same glass) |

### Drawing layers (back to front)

`drawBackdrop` with `shadow = null`, `layerBlock = liquidPressTransform(highlight)` (`Buttons.kt:116-148`):

1. Backdrop through effects: adaptive → `adaptiveGlassEffects(style, around.value, blur, 12dp, 24dp)`,
   else `glassEffects(style, blur, 12dp, 24dp)` (`Buttons.kt:122-125`). Style is
   `GlassSettings.style.adaptiveBase` under adaptive, else the user style (`Buttons.kt:113`).
2. `onDrawSurface` (`Buttons.kt:128-147`), `t = tintAt?.invoke() ?: tint`:
   - If `t` unspecified: `legacyFrost(style, dark)` (pre-Android-12 frost).
   - If `t` specified (candy): `candyBase` → white α0.42 rect; then `t` with `BlendMode.Hue`; then `t` at
     α0.8 (`candyBase`) or α0.75 (no base).
   - Else if adaptive and `adaptWash`: `adaptiveWash(around.value)` at 0.7× its alpha.
   - Else if `surface` unspecified and `LocalGlassSurface` specified: the screen wash × tint (viewers).
   - Then if `surface` specified: `surface.glassTint(style)`.
   - Then if `fill()` returns a colour with alpha > 0: that colour.
3. Touch light: `highlight.modifier` is an inner modifier, so it draws inside the glass node's
   `drawContent()`: over the wash, under the glyph (`Buttons.kt:156`; light rects then `drawContent()`,
   `ui/glass/Press.kt:152-170`).
4. Content (row/box children: glyph, label).
5. Rim: `glassHighlight(style)` (Default highlight at the user's strength). The highlight node wraps the
   backdrop node, so the rim is the topmost layer (`android/backdrop/src/main/java/com/kyant/backdrop/DrawBackdropModifier.kt:135-157`,
   `.../highlight/HighlightModifier.kt:104-111`).

### Behaviour

- Click: `combinedClickable(indication = null, role = Role.Button)` (`Buttons.kt:149-155`). Tap plays
  `tap` haptic only if `expandProgress < 0.5` (a held, bloomed button doesn't tick on release), then
  `onClick`.
- Long press: `armed = true` and `Feel.Bloom`; the action runs on `PressInteraction.Release`, cancelled on
  `Cancel` (`Buttons.kt:105-112`, `154`). With no `onLongClick` and `bloom` on, reaching the long press
  still plays `Feel.Bloom` and blooms (`Buttons.kt:91-95`).
- Any overlay appearing settles the press at once (`Buttons.kt:96-101`).
- Disabled state: there is no `enabled` parameter on the glass controls. Callers fake it (e.g.
  `GlassTextAction` swallows the click and greys the label, `GlassDialog` greys the confirm tint).

### `LocalGlassInk`

`compositionLocalOf { Color.Unspecified }` — "white on a candy tint, else the theme's ink"
(`Buttons.kt:55-56`). Each button provides it; `GlassIcon` and text inside read it.

---

## `GlassPill`

`ui/glass/Buttons.kt:226-258`. A glass capsule; with a tint it is the vivid candy button (white ink),
without it a neutral pill.

| Param | Default |
|---|---|
| `onClick` | required |
| `modifier` | Modifier |
| `tint` | Unspecified |
| `surface` | Unspecified |
| `height` | 48 dp |
| `blur` | 2 dp |
| `horizontalPadding` | 16 dp |
| `onLongClick` | null |
| `label` | null (a11y) |
| `tintAt` | null |
| `tap` | `Feel.Tap` |
| `content` | `RowScope` |

- Shape `ChromeCapsule` = kyant `Capsule` with **continuous** (squircle) ends (`Buttons.kt:298-302`).
- Candy = `tint` specified or `tintAt` given → ink white; else `rememberGlassInk(clear.ink)` (adaptive over
  documents) (`Buttons.kt:244-245`).
- Layout: `Row`, height `height`, horizontal padding, children spaced 8 dp and centred both ways
  (`Buttons.kt:247-256`). `bloom = true`. When `tintAt` is given `surface` is ignored (`Buttons.kt:250`).
- Width: wraps its content (no min width).

Typical sizes seen: 48 dp default; 46 dp dialog buttons (`ui/glass/Overlays.kt:169`, `174-178`); 42 dp
`GlassTextAction` (`ui/glass/Pages.kt:42`); 38 dp toast action with 14 dp padding (`Overlays.kt:541`).

Used in: Quick Preview, desk common, Files, glass & motion settings, desk pages, home, mind map, photo
editor, onboarding, sheet viewer, tool screens, Read Aloud, viewer bars, viewer sheets (`grep GlassPill`).

## `GlassChip`

`ui/glass/Buttons.kt:260-296`. "The very glass of GlassPill, Back and the menu buttons" in a small capsule.

| Param | Default |
|---|---|
| `onClick` | required |
| `modifier` | Modifier |
| `height` | 40 dp |
| `surface` | Unspecified (natural glass) |
| `fill` | null (draw-time colour; e.g. a chosen chip's lemon `Candy.Chip` `#EEF27E`) |
| `blur` | 2 dp |
| `contentPadding` | `PaddingValues(horizontal = 16.dp)` |
| `horizontalArrangement` | `spacedBy(8.dp, CenterHorizontally)` |
| `tap` | `Feel.Tap` |
| `bloom` | true |
| `onLongClick` | null |
| `label` | null |
| `ink` | `clear.ink` (provided as `LocalGlassInk`) |
| `content` | `RowScope` |

- Shape `Capsule` with **circular** ends (cheap clip while scrolling) (`ui/glass/Shapes.kt:6-11`).
- Never candy (tint Unspecified), `adaptWash = false` so under adaptive luminance only the glass adapts and
  the label keeps the caller's ink (`Buttons.kt:288`, comment `Buttons.kt:82-84`).
- States: idle (natural glass), selected (via `fill`), pressed (liquid press), bloomed (long hold).

Used in: desk cards, create dock (+ fan items), home, onboarding, sheet viewer, tool screens, settings
preview (`ui/desk/GlassMotionSettings.kt:233`).

## `GlassCircle`

`ui/glass/Buttons.kt:349-391`. A round glass button, usually an icon.

| Param | Default |
|---|---|
| `onClick` | required |
| `modifier` | Modifier |
| `size` | `HeaderButtonSize` = 40 dp (`Buttons.kt:304-305`) |
| `tint` | Unspecified (candy if set → ink white) |
| `surface` | Unspecified |
| `onLongClick` | null |
| `label` | null |
| `ink` | Unspecified (→ `clear.ink`, adaptive over documents) |
| `tap` | `Feel.Tap` |
| `content` | the glyph |

- `glassControl(CircleShape, …, blur 2dp, bloom = true, candyBase = false)` (`Buttons.kt:387`): a candy
  circle has no white base (tint Hue + tint α0.75).
- Ink: `InkProbe(white)` if tinted, else `rememberGlassInk(ink or clear.ink)` (`Buttons.kt:363-364`).
- **Morph registration**: it records its window bounds and registers its glyph, tint and surround reading
  in `MorphAnchors`, so a menu opened from it can grow out of it (`Buttons.kt:365-379`).
- While its glass is being a menu (`MorphAnchors.hides(bounds)`), it is **not drawn at all**
  (`drawWithContent` skips) (`Buttons.kt:384-386`).
- Content centred in the box.

## `HeaderGlassButton`

`HeaderGlassButton(onClick, label, modifier, size = 40.dp, content)` = `GlassCircle(ink = clear.ink)`
(`ui/glass/Buttons.kt:307-311`). Screen headers (Back, More, the desk's menu). Used in Files, Home, Note
editor.

## `GlassBackButton`

`ui/glass/Buttons.kt:323-335`.

| Param | Default |
|---|---|
| `onBack` | required |
| `modifier` | Modifier |
| `label` | null → string `common_back` = "Back" |
| `immediate` | false |

- A 40 dp `GlassCircle` with `GlassIcon(BackArrow, size 16 dp)`.
- Tap runs `onBack` after the 300 ms beat (`rememberBeat`) unless `immediate` (`Buttons.kt:326-329`).
- `BackArrow`: Material rounded `arrow_back_ios_new` path, 24×24 viewport, black fill tinted by ink
  (`Buttons.kt:313-321`). Not auto-mirrored (no `autoMirror` set).
- Used in desk common, desk pages, mind map, note editor, tool screens, comment list, pages, viewer bars.

## `BarGlyphButton`

`ui/glass/Buttons.kt:337-347`. An icon button **inside** a glass bar: no glass of its own (glass on
glass reads as two stacked buttons).

| Param | Default |
|---|---|
| `onClick` | required |
| `label` | required (a11y) |
| `modifier` | Modifier |
| `size` | 40 dp |
| `enabled` | true |
| `content` | glyph |

`size(size).clip(CircleShape).pressable(onClick, enabled, pressedScale = 0.88)` + contentDescription; content
centred. Flat press, `Feel.Tap`. Used only in `ui/viewer/ViewerBars.kt`.

## `Modifier.glassBar`

`ui/glass/Buttons.kt:187-224`. A glass bar or capsule holding buttons of its own (a toolbar).

| Param | Default |
|---|---|
| `shape` | `ChromeCapsule` |
| `surface` | Unspecified |
| `blur` | 2 dp |

- Same glass as the controls: effects `glassEffects(style, blur, 12dp, 24dp)` (or adaptive), rim,
  `liquidPressTransform(highlight)` — the **whole bar swells, leans and jiggles** under the finger as iOS 26
  bars do, while the inner buttons take the taps (`Buttons.kt:194-223`).
- `InteractiveHighlight(scope)` with no long-press bloom (`Buttons.kt:197`).
- Surface: `legacyFrost`; adaptive milk/smoke at 0.7× or the screen wash; then `surface` × tint
  (`Buttons.kt:214-220`).
- No click handler of its own, no semantics.
- Used in mind map, photo editor, sheet viewer, tool screens, viewer Edit, Forms, Pages, Read Aloud, viewer
  bars, viewer overlays, Word edit.

## `GlassTextAction`

`ui/glass/Pages.kt:31-55`. A worded action (Cancel, Save, Sign, Trust).

| Param | Default |
|---|---|
| `label` | required (also a11y label) |
| `onClick` | required |
| `modifier` | Modifier |
| `enabled` | true |
| `primary` | false |
| `accent` | `Candy.Sky` `#0A84FF` |

- `GlassPill(height = 42.dp, horizontalPadding = 16.dp, tint = accent if primary && enabled)`.
- Label `ClearType.BodyStrong` (15 sp SemiBold), one line; colour white (primary+enabled), `clear.ink`
  (enabled), `clear.inkFaint` (disabled).
- Disabled: click swallowed (`onClick = { if (enabled) onClick() }`), still presses visually.
- Used in comment panel, digital sign, fill & sign, voice sheet.

## `BarIcon` (viewer bars and sheets)

`ui/Components.kt:122-146`. An icon button with a jelly press and a soft candy disc when selected.

| Param | Default |
|---|---|
| `icon` | required |
| `description` | required (a11y) |
| `onClick` | required |
| `modifier` | Modifier |
| `tint` | `pdfColors.icon` (= `clear.ink`) |
| `selected` | false |
| `enabled` | true |
| `size` | 46 dp |
| `iconSize` | 24 dp |

- Layers: `size` → `pressable(onClick, enabled)` (0.97) → `clip(CircleShape)` → background
  `Candy.Sky` α0.18 if selected else transparent.
- Icon tint: disabled → `tint` α0.32; selected → `Candy.Sky`; else `tint`.
- No glass. Used across viewer screens (comment list/panel, digital sign, fill & sign, forms, pages, quick
  tools, overlays, viewer screen and sheets) and `PdfField`'s eye button.

## Accessibility summary

| Component | Role | Label |
|---|---|---|
| Glass pill/chip/circle | Button (`Buttons.kt:152`) | `label` param via contentDescription |
| Back | Button | `common_back` "Back" unless given |
| BarGlyphButton | Button (pressable) | `label` |
| BarIcon | Button | `description` |
| GlassTextAction | Button | `label` |

## Rust port notes

- `GlassPill`/`GlassChip`/`GlassCircle`/`GlassTextAction` → rust-glass `widgets/button.rs` (`Button`,
  `tinted(Material, Color)`) with `widgets/press.rs`. Check candy layering: white α0.42 base, tint with Hue
  blend, tint α0.8 (α0.75 without base) — a Hue blend mode may be MISSING in rust-glass's paint path.
- `ChromeCapsule` (continuous) vs `Capsule` (circular) distinction → rust-glass `Corner` enum in
  `material.rs:13`.
- `glassBar` (a bar that presses as a whole while children take taps) → no direct widget; build from
  `Panel` + press state. MISSING as a named widget.
- Long-press armed on hold, run on lift; tap haptic suppressed after bloom; 300 ms Back beat; hide the
  circle while its morph is open → behaviour to port by hand.
- `BarIcon`, `BarGlyphButton` → plain icon button with flat press; no glass.
