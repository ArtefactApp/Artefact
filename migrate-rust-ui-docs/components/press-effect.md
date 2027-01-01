# Press effects: liquid glass press, flat "jelly" press, drag physics, stretch

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. All springs are Compose
springs (mass 1): `spring(dampingRatio, stiffness, visibilityThreshold)`. `MotionSettings.damping(d)` and
`.stiffness(s)` scale designed values by the user's motion style (formulas in `motion-profiles.md`).

There are two press families:

| Family | Used by | Feel |
|---|---|---|
| Liquid glass press (`InteractiveHighlight` + `liquidPressTransform`) | Every glass control: `GlassPill`, `GlassChip`, `GlassCircle` (so Back, header buttons, `MorphButton`), `glassBar`, `GlassTabs` light | Swell, lean toward a dragging finger, one-swing jiggle on release, a light under the finger, bloom on long hold |
| Flat press (`JellyPress` via `Modifier.pressable`) | Rows, tiles, cards, `BarIcon`, `BarGlyphButton`, `SheetRow`, `GlassRow`, `GlassRadio`, menu rows | Sinks to 0.97 scale, eases back, never overshoots |

## 1. `InteractiveHighlight` (liquid glass press state)

`ui/glass/Press.kt:108-275`. Constructor: `animationScope`, `position: (size, offset) -> Offset`
(default: the touch point), `longPressExpand = false`, `onLongPressExpand: (() -> Unit)? = null`
(`Press.kt:112-117`).

### Animated values

| Value | Range | Read as | Source |
|---|---|---|---|
| `pressProgress` | 0..1 (spring may overshoot) | swell | `Press.kt:128`, `141` |
| `offset` | px from the down point | lean | `Press.kt:129`, `142` |
| `expandProgress` | 0..1 | bloom (long hold) | `Press.kt:130`, `143` |
| `wobble` | signed | release jiggle | `Press.kt:131`, `144` |
| glow | 0..1 | touch light | `Press.kt:132` |
| bloomGlow | 0..1 | extra light during bloom | `Press.kt:133` |

### Springs

`Press.kt:118-126`

| Spec | damping (designed) | stiffness (designed) | threshold |
|---|---|---|---|
| pressIn | damping(0.66) | stiffness(620) | 0.001 |
| pressOut | damping(0.5) | stiffness(380) | 0.001 |
| position | damping(0.52) | stiffness(360) | Offset threshold |
| wobble | damping(0.42) | stiffness(420) | 0.001 |
| expandIn (bloom) | damping(0.52) | stiffness(340) | 0.001 |
| expandOut | damping(0.46) | stiffness(420) | 0.001 |
| glowIn | 1 (never bounces) | stiffness(900) | 0.001 |
| glowOut | 1 | stiffness(380) | 0.001 |

### Gesture timeline

Gesture detector: `inspectDragGestures` watches without consuming, so the control under it still gets
its click (`Press.kt:61-76`, `240-274`).

- **Down** (`Press.kt:244-255`): remember `startPosition` and `downAt`; cancel running jobs; animate
  press → 1 (pressIn), glow → 1 (glowIn), snap position to the down point, kick wobble with initial
  velocity `−PressKick` = −10 (`Press.kt:104-106`) toward 0 on the wobble spring.
- **Long press** (only if `longPressExpand`): after `viewConfiguration.longPressTimeoutMillis`, call
  `onLongPressExpand` (glass controls play `Feel.Bloom` there if they have no long-click), bloomGlow → 1
  (glowIn), expand → 1 (expandIn) (`Press.kt:256-263`). Moving beyond touch slop before it fires cancels
  it (`Press.kt:268-270`).
- **Move**: snap position to the finger each event (`Press.kt:271-272`).
- **Up / cancel → `release()`** (`Press.kt:202-219`): wait so the press lasts at least
  `GlassMotion.MinPressMillis` = 90 ms (`ui/glass/Motion.kt:241-242`); then in parallel: wobble → 0 with
  initial velocity `kick = 34 × wobble(0..3) × pressProgress(0..1.1)` on the wobble spring; press → 0
  (pressOut); glow → 0 (glowOut); position → start (position spring); if bloomed, expand → 0 (expandOut)
  and bloomGlow → 0 (glowOut).
- **`settle()`** (`Press.kt:221-238`): all values to rest on `spring(1, 1400, 0.004)` (~150 ms, critically
  damped), position snapped. Glass controls call it the moment any overlay opens
  (`ui/glass/Buttons.kt:96-101`) so the scene below stops changing.

### The touch light (draw layer)

`InteractiveHighlight.modifier` draws **before** the content (`Press.kt:152-170`):

- Android 13+: a full rect white α`(0.08 × glow + 0.05 × bloom)` with `BlendMode.Plus`, then a radial
  shader rect (Plus): colour white α`(0.15 × glow + 0.10 × bloom)`, radius `minDim × (1.5 + 0.5 × bloom)`,
  centre = `position(size, touch)` clamped into the box. Shader: `intensity = smoothstep(radius,
  radius × 0.5, distance)`; `color × intensity` (`Press.kt:172-200`). One shader compiled once and shared
  by every button (`Press.kt:174-190`).
- Older: a flat white α`(0.25 × glow)` rect, Plus (`Press.kt:165-167`).

### The press transform: `liquidPressTransform(h)`

Applied as the glass's `layerBlock` (so the glass and its content transform together)
(`ui/glass/Press.kt:277-303`). Let `w,h` be the size, `m = MotionSettings.style`:

| Quantity | Formula |
|---|---|
| bloomAmount | `m.bloom.coerceIn(0, 2.5)` |
| bloom | `expand × min(14dp × bloomAmount / maxDim, 0.12 × bloomAmount)` |
| scale | `lerp(1, 1 + 4dp × m.press(0..2.5) / h, press) + bloom` |
| stretch | `m.stretch.coerceIn(0, 2.5)`; `k = 0.05 × stretch` |
| translationX / Y | `minDim × tanh(k × offset.x / minDim)` / same with y |
| maxDragScale | `4dp × stretch / h` |
| wobbleX / wobbleY | `wobble × min(2.5dp / w, 0.045)` / `wobble × min(2.5dp / h, 0.045)` |
| scaleX | `scale + maxDragScale × |cos(angle) × offset.x / maxDim| × min(w/h, 1) + wobbleX` |
| scaleY | `scale + maxDragScale × |sin(angle) × offset.y / maxDim| × min(h/w, 1) − wobbleY` |

`angle = atan2(offset.y, offset.x)`. X and Y jiggle out of phase (one grows while the other shrinks).
So at Normal motion a control swells about 4 dp in height, leans up to ~5 % of its size toward the finger,
and blooms up to 14 dp (capped at 12 %).

## 2. Flat press: `JellyPress` and `Modifier.pressable`

`JellyPress` (`ui/glass/Press.kt:305-343`):

- `press()`: animate scale → `pressedScale` on `Fluid.pressIn()` = `spring(1, 1800)` (`ui/glass/Motion.kt:176-177`).
- `release()`: hold until 90 ms since down (`MinPressMillis`), then scale → 1 on `Fluid.pressOut()` =
  `spring(1, 420)` (`Motion.kt:179-180`). Never past rest.
- `rest()`: snap to 1 (used when a long press opens a sheet over it).
- `progress` = 0 at rest, 1 fully pressed (`Press.kt:317-318`). Visibility threshold 0.0005.
- `rememberJellyPress(interaction, pressedScale = 0.97)` drives it from `PressInteraction`s
  (`Press.kt:345-358`).

`Modifier.pressable(onClick, onLongClick = null, pressedScale = Fluid.PressedScale (0.97), role =
Role.Button, enabled = true, feel = Feel.Tap)` (`ui/glass/Surfaces.kt:172-200`):

- `graphicsLayer { scaleX = scaleY = jelly.scale }` then `combinedClickable` with **no indication
  (no ripple)**.
- Tap: plays `feel` (default `Feel.Tap`; `null` = silent), then `onClick` (`Surfaces.kt:197`).
- Long press: plays `Feel.Bloom`, snaps the jelly to rest, then `onLongClick` (`Surfaces.kt:198`).
- Semantics: role from `role` (Button by default), enabled flag.

Pressed scales used around the app: 0.97 default; 0.88 (`BarGlyphButton` `ui/glass/Buttons.kt:344`,
`SheetCircleButton` `ui/Components.kt:400`); 0.85 (`GlassRadio` `ui/glass/Pages.kt:62`); 0.985
(`SheetRow` `ui/Components.kt:361`, `368`).

## 3. `DampedDragAnimation` (a finger-dragged value)

`ui/glass/Press.kt:435-524`. Used by the toggle, slider and tab blob.

Constructor: `animationScope, initialValue, valueRange, visibilityThreshold, initialScale, pressedScale,
onDragStarted, onDragStopped, onDrag` (`Press.kt:439-449`).

| Spec | Value | Source |
|---|---|---|
| value | `spring(1, 1000, threshold)` (fixed) | `Press.kt:450` |
| velocity | `spring(damping(0.5), stiffness(300), threshold × 10)` | `Press.kt:451` |
| press | `spring(1, 1000, 0.001)` (fixed) | `Press.kt:452` |
| scaleX | `spring(damping(0.6), stiffness(250), 0.001)` | `Press.kt:453` |
| scaleY | `spring(damping(0.7), stiffness(250), 0.001)` | `Press.kt:454` |

- `modifier`: `inspectDragGestures`: down → `onDragStarted(pos)` + `press()`; drag → `onDrag(size, delta)`;
  up/cancel → `onDragStopped()` + `release()` (`Press.kt:472-478`).
- `press()`: press → 1, scaleX/Y → `pressedScale` (`Press.kt:480-487`).
- `release()`: wait one frame; if the value is still travelling, wait until it is within 2.5 % of the range
  of its target; then press → 0 and scales → `initialScale` (`Press.kt:489-500`).
- `updateValue(v)`: animate value → v (clamped), tracking velocity on each frame (`Press.kt:502-505`,
  `519-523`; velocity is in range-units per second).
- `animateToValue(v)`: under a mutex: `press()`, animate to v, settle velocity → 0, `release()`
  (`Press.kt:507-517`). This is what a tap does: the thumb lifts into glass, travels, and drops back.

## 4. `LiquidStretchState` (velocity squash and stretch)

`ui/glass/Press.kt:360-433`. After "LiquidTracker in AndroidLiquidGlassView by Donny Yale (QmDeve, MIT)".

- `onPositionSample(x, y=0)`: computes velocity in px/ms from the last sample; samples more than 100 ms
  apart reset (`Press.kt:383-397`).
- `onVelocity(vx, vy)`: `k = stretchFactor × MotionSettings.style.stretch`; along the dominant axis scale
  `1 + |v|·k`, across it `1 − |v|·k·0.5`, clamped to `[minScale, maxScale]`; animated on
  `spring(damping(0.35), stiffness(180), 0.0005)`; after `settleDelayMs` of no new samples, back to 1
  (`Press.kt:372`, `399-421`).
- `rememberLiquidStretchState(stretchFactor = 0.5, minScale = 0.6, maxScale = 1.4, settleDelayMs = 200)`
  (`Press.kt:424-428`). Toggle and slider pass `0.4, 0.85, 1.2` (`ui/glass/Controls.kt:146`, `204`).
- `Modifier.liquidStretch(state)` = `graphicsLayer { scaleX, scaleY }` (`Press.kt:430-433`).

## 5. `rememberBeat` (Back's delay)

`ui/glass/Buttons.kt:161-185`. Wraps an action so it runs `BackBeatMillis` = 300 ms after the tap, so the
press and spring-back are seen before the screen leaves. A second tap during the beat is ignored. Used by
`GlassBackButton` (unless `immediate`), `ui/notes/PhotoEditor.kt`, `ui/viewer/PagesScreen.kt`.

## Haptics summary

| Moment | Feel | Source |
|---|---|---|
| Glass control tap (unless bloomed past 0.5) | `tap` param, default `Feel.Tap` | `ui/glass/Buttons.kt:153` |
| Glass control long-press reached, with `onLongClick` | `Feel.Bloom` (action runs on finger lift) | `Buttons.kt:154`, `105-112` |
| Glass control long-press reached, no `onLongClick`, bloom on | `Feel.Bloom` | `Buttons.kt:91-95` |
| Flat pressable tap | `feel`, default `Feel.Tap` | `ui/glass/Surfaces.kt:197` |
| Flat pressable long press | `Feel.Bloom` | `Surfaces.kt:198` |

## Rust port notes

rust-glass `widgets/press.rs` ("swells, leans, jiggles, lights up, blooms; flat surfaces sink") and
`widgets/drag.rs` ("follower on a stiff spring… squash and stretch by velocity") are written after the same
AndroidLiquidGlass behaviour. Verify their constants against the tables above: pressIn 0.66/620,
pressOut 0.5/380, wobble 0.42/420 with kicks −10 and 34, glow 1/900 and 1/380, bloom 14 dp cap 12 %,
lean `tanh(0.05·stretch·d/minDim)`, swell 4 dp, 90 ms minimum press, settle `spring(1,1400)`, flat press
0.97 with `spring(1,1800)` in and `spring(1,420)` out. MISSING to check: the 300 ms Back beat helper and
"settle all presses when an overlay opens".
