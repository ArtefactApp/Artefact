# Glass toggle (switch) and the shared thumb

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

## The shared thumb (`Modifier.thumb`, private)

`ui/glass/Controls.kt:59-102`. Used by the toggle and the slider. "An opaque white capsule at rest, a
refracting lens while held." It **always uses `GlassStyle.Default`**, whatever Settings ▸ Liquid glass says
(`Controls.kt:60-61`, `66`) (owner rule: thumbs are always Default).

Params: `drag: DampedDragAnimation`, `track: LayerBackdrop` (the track recorded), `lensHeight`, `lensAmount`
(dp numbers), `trackScale`.

Let `p = drag.pressProgress` (0 at rest, 1 held).

| Layer | Formula | Source |
|---|---|---|
| Backdrop | `combined(LocalBackdrop, track drawn scaled by (lerp(2/3, trackScale, p), lerp(0, trackScale, p)))` — at rest the track sample is squashed to nothing vertically | `Controls.kt:68-74` |
| Blur | if `p > 0`: `8dp × (1 − p) × style.blur` (blur fades out as it is pressed) | `Controls.kt:78` |
| Lens | `lens(lensHeight dp × p, lensAmount dp × p, chromaticAberration = true)` | `Controls.kt:79-82` |
| Rim | none at rest; else `Highlight.Ambient` with width/1.5 (0.333 dp), blur/1.5, alpha `p` | `Controls.kt:84-88` |
| Shadow | none | `Controls.kt:89` |
| Inner shadow | none at rest; else `InnerShadow(radius = 4dp × p, alpha = p)` (black α0.15, offset (0, radius)) | `Controls.kt:90-93` |
| Backdrop recording | skipped entirely while `p == 0` (hidden by the white anyway) | `Controls.kt:94-95` |
| Transform | `scaleX = drag.scaleX`, `scaleY = drag.scaleY` | `Controls.kt:96-99` |
| Surface | white at alpha `1 − p` (opaque white at rest, gone when held) | `Controls.kt:100` |

Shape: `Capsule` (circular ends). Size given by the caller: 40 × 24 dp for both controls.

## `GlassToggle`

`ui/glass/Controls.kt:104-168`.

| Param | Default |
|---|---|
| `checked` | required |
| `onChange(Boolean)` | required |
| `modifier` | Modifier |
| `accent` | `Candy.Mint` `#00BFB3` |

### Anatomy

| Part | Size | Look | Source |
|---|---|---|---|
| Track | 64 × 28 dp, capsule | colour `lerp(trackOff, accent, drag.value)`; recorded as `trackLayer` for the thumb | `Controls.kt:156` |
| Track off colour | — | dark `#787880` α0.36; light `#787878` α0.20 | `Controls.kt:108` |
| Thumb | 40 × 24 dp | `thumb(drag, trackLayer, lensHeight 5, lensAmount 10, trackScale 0.75)` | `Controls.kt:157-166` |
| Thumb x | — | LTR `lerp(2dp, 2dp + 20dp, value)`; RTL negated | `Controls.kt:159-162` |

The container is `clip(Capsule)` with the drag gesture; contents start-aligned (`Controls.kt:148-155`).
Thumb travel `dragWidth` = 20 dp (`Controls.kt:112`). Note the thumb (24 dp tall) sits in a 28 dp track
with 2 dp inset; at rest it is a white capsule 40 dp wide, wider than tall.

### Physics

`DampedDragAnimation(scope, fraction, 0..1, threshold 0.001, initialScale 1, pressedScale 1.5)`
(`Controls.kt:118-136`): the thumb grows to 1.5× while touched (scaleX spring damping(0.6)/stiffness(250),
scaleY damping(0.7)/stiffness(250)). Value follows on `spring(1, 1000)`.

- Drag: `fraction += dx / 20dp` (RTL inverted), clamped 0..1; `didDrag` becomes true on any x movement
  (`Controls.kt:130-134`).
- Release (`onDragStopped`, `Controls.kt:122-129`): if dragged, snap to `targetValue ≥ 0.5 ? 1 : 0`; if it was
  a tap (no drag), flip (`checked ? 0 : 1`). If the result differs from `checked`: play `Feel.ToggleOn` or
  `Feel.ToggleOff`, then `onChange`.
- `fraction` changes stream to `drag.updateValue` (`Controls.kt:137`).
- External `checked` change: `animateToValue(target)` (thumb lifts into glass, travels, drops)
  (`Controls.kt:138-144`).
- Liquid stretch: `rememberLiquidStretchState(0.4, 0.85, 1.2)` fed `value × 20dp` positions; applied to the
  thumb (`Controls.kt:146-147`, `163`).

### States

| State | Look |
|---|---|
| Off | grey track, white thumb at left |
| On | accent track (mint default; Sky for `PdfSwitch`), white thumb at right |
| Pressed / dragging | thumb grows 1.5×, turns from white to clear lens showing the track magnified, inner shadow, ambient rim |
| Mid-drag | track colour lerps with position |
| Disabled | not supported (no parameter) |

### Haptics

`Feel.ToggleOn` (click 0.8 + tick 0.5 after 40 ms) or `Feel.ToggleOff` (tick 0.7) (`Controls.kt:126`; see
`haptics.md`).

### Accessibility

Semantics on the container: `role = Role.Switch`, `toggleableState = ToggleableState(checked)`, `onClick` →
`onChange(!checked)` (`Controls.kt:149-153`). No label of its own; the row next to it carries the text.

## `PdfSwitch`

`PdfSwitch(checked, onChange, modifier)` = `GlassToggle(…, accent = Candy.Sky)` (`ui/Components.kt:466-470`).
Used in viewer sheets.

## Where used

`GlassToggle`: Settings, Glass & motion settings, tool screens, Fill & Sign, via `PdfSwitch` in viewer sheets
(`ui/desk/SettingsScreen.kt`, `ui/desk/GlassMotionSettings.kt`, `ui/ToolScreens.kt`, `ui/viewer/FillSign.kt`,
`ui/viewer/ViewerSheets.kt`).

## Rust port notes

rust-glass `widgets/toggle.rs` (`Toggle`) and `widgets/thumb.rs` (`Thumb`). Check: 64×28 track, 40×24 thumb,
2 dp inset, 20 dp travel, Mint default accent, track off colours, thumb pressed scale 1.5, white → lens
cross-fade, Ambient rim, inner shadow 4 dp × p, lens 5/10 dp with dispersion, track sample squashed at rest,
tap-flips vs drag-snaps-at-half rule, ToggleOn/Off haptics, Default glass regardless of preset.
