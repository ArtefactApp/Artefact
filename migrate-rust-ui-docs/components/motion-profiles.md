# Motion profiles: MotionStyle presets, curves, Fluid and GlassMotion specs

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Springs are Compose springs
(mass 1, `dampingRatio`, `stiffness` in 1/s², `visibilityThreshold`). Tweens are `tween(ms, easing)`.

## `MotionStyle` (Settings ▸ Liquid glass & motion ▸ "Button motion")

`ui/glass/Motion.kt:22-45`. Multipliers on the designed physics; `Normal` is the design exactly.

| Field | Meaning | Default (Normal) |
|---|---|---|
| `bounce` | 0.5 = design; higher overshoots more | 0.5 |
| `speed` | scales stiffness | 1 |
| `press` | how far a control swells under the finger | 1 |
| `wobble` | release jiggle | 1 |
| `stretch` | lean toward a dragging finger (also liquid stretch) | 1 |
| `bloom` | long-press growth | 1 |

### Presets

`ui/glass/Motion.kt:37-44`; labels `ui/desk/GlassMotionSettings.kt:214-215`.

| Preset | Label (id → English) | bounce | speed | press | wobble | stretch | bloom |
|---|---|---|---|---|---|---|---|
| `Calm` | `settings_motion_calm` → "Calm" | 0.2 | 1.45 | 0.6 | 0 | 0.5 | 0.5 |
| `Normal` | `settings_motion_normal` → "Normal" | 0.5 | 1 | 1 | 1 | 1 | 1 |
| `Bouncy` | `settings_motion_bouncy` → "Bouncy" | 0.75 | 0.92 | 1.3 | 1.6 | 1.2 | 1.2 |
| `Jelly` | `settings_motion_jelly` → "Jelly" | 0.95 | 0.82 | 1.6 | 2.2 | 1.5 | 1.5 |

- Order in Settings: Calm, Normal, Bouncy, Jelly (`Motion.kt:42`).
- **Default is `Bouncy`** (`Motion.kt:43`, `66`), used when no pref is saved (`Motion.kt:107-115`).

### Scaling formulas

- `damping(designed) = (designed × (1 + (0.5 − bounce) × 1.2)).coerceIn(0.12, 0.98)` (`Motion.kt:130-131`).
  bounce 0 → ×1.6, 0.5 → ×1, 1 → ×0.4.
- `stiffness(designed) = designed × speed.coerceIn(0.4, 2.5)` (`Motion.kt:133`).

| Preset | damping factor | stiffness factor |
|---|---|---|
| Calm | 1.36 | 1.45 |
| Normal | 1.0 | 1.0 |
| Bouncy | 0.70 | 0.92 |
| Jelly | 0.46 | 0.82 |

### Settings sliders

`ui/desk/GlassMotionSettings.kt:156-161`

| Row (id → English) | Field | Range | Accent |
|---|---|---|---|
| `gm_bounce` → "Bounce" | bounce | 0..1 | Bubblegum |
| `gm_speed` → "Speed" | speed | 0.4..2.5 | Sky |
| `gm_press` → "Press" | press | 0..2.5 | Grape |
| `gm_wobble` → "Wobble" | wobble | 0..3 | Tomato |
| `gm_stretch` → "Stretch" | stretch | 0..1.6 | Mint |
| `gm_bloom` → "Bloom" | bloom | 0..2.5 | Tangerine |

## `EaseCurve` (Screen transitions)

`ui/glass/Motion.kt:47-61`. Cubic bezier (x1, y1, x2, y2).

| Preset | Label (id → English) | x1 | y1 | x2 | y2 |
|---|---|---|---|---|---|
| `Drawer` (default) | `gm_curve_drawer` → "Drawer" | 0.32 | 0.72 | 0 | 1 |
| `Standard` | `gm_curve_standard` → "Standard" | 0.4 | 0 | 0.2 | 1 |
| `Emphasized` | `gm_curve_emphasized` → "Emphasized" | 0.05 | 0.7 | 0.1 | 1 |
| `EaseInOut` | `gm_curve_ease` → "Ease in-out" | 0.42 | 0 | 0.58 | 1 |
| `Linear` | `gm_curve_linear` → "Linear" | 0 | 0 | 1 | 1 |

The user can also drag two handles to draw any curve (`gm_curve_body`, `ui/desk/GlassMotionSettings.kt:167`).
`MotionSettings.duration` multiplies every `Fluid` tween (slider `gm_duration` "Duration", 0.5..2,
`GlassMotionSettings.kt:185`); `Fluid.ms` clamps it to 0.3..3 (`Motion.kt:148`).

## Persistence

SharedPreferences `"glass"` (`Motion.kt:64`): `motion_curve` as `"x1,y1,x2,y2"`, `motion_duration`,
`motion_bounce`, `motion_speed`, `motion_press`, `motion_wobble`, `motion_stretch`, `motion_bloom`
(`Motion.kt:90-128`).

## `Fluid` — everything that is not a liquid glass control

`ui/glass/Motion.kt:136-184`. Screens, sheets, dialogs exits, fades, cards. Quick start, long soft landing,
never past the target. `Ease` = the user's curve (Drawer by default); `Soft` = `cubic(0.25, 0.1, 0.25, 1)`.

| Spec | Value (× duration) | Use | Source |
|---|---|---|---|
| `push()` | tween 420 ms, Ease | a screen pushed in | `Motion.kt:150-151` |
| `pop()` | tween 360 ms, Ease | Back | `Motion.kt:153-154` |
| `rise()` | tween 400 ms, Ease | a sheet, dialog, document rising; `PdfSheet` enter | `Motion.kt:156-157` |
| `dismiss()` | tween 260 ms, Ease | anything going away; dialog exit, `PdfSheet` exit | `Motion.kt:159-160` |
| `sheetLeave()` | tween 240 ms, `cubic(0.3, 0, 0.8, 0.5)` | a sheet accelerating off the edge | `Motion.kt:162-165` |
| `quick()` | tween 260 ms, Ease | small changes; loader grow-in, scrim fades | `Motion.kt:167-168` |
| `fade()` | tween 200 ms, Soft | fades | `Motion.kt:170-171` |
| `follow()` | spring(1, 520) | values that follow (drag release) | `Motion.kt:173-174` |
| `pressIn()` | spring(1, 1800) | flat press sinking | `Motion.kt:176-177` |
| `pressOut()` | spring(1, 420) | flat press returning | `Motion.kt:179-180` |
| `PressedScale` | 0.97 | flat press depth | `Motion.kt:182-183` |

## `GlassMotion` — liquid glass motion (scaled by Settings ▸ Motion)

`ui/glass/Motion.kt:186-243`. Overshoot only on draw-time properties (scale, translation, rotation), never on
alpha; layout values may swing only if clamped (`Motion.kt:188-190`). Rest threshold 0.0005 (`Motion.kt:196-201`).

| Spec | damping | stiffness | threshold | Use | Source |
|---|---|---|---|---|---|
| `settle()` | 1 | `Spring.StiffnessMedium` (1500) | default | alpha, colour (tab accent) | `Motion.kt:193-194` |
| `unfold()` | damping(0.68) | stiffness(420) | 0.0005 | menu width / appear | `Motion.kt:203-204` |
| `unfoldLag()` | damping(0.6) | stiffness(340) | 0.0005 | menu height | `Motion.kt:206-207` |
| `morph()` | damping(0.58) | stiffness(420) | 0.0005 | capsules, chevrons, thumbs, dialogs, toasts, radio/tick | `Motion.kt:209-210` |
| `pop()` | damping(0.45) | stiffness(500) | 0.0005 | fan chips, the + glyph | `Motion.kt:212-213` |
| `fold()` | 1 | stiffness(900) | 0.0005 | popover folding back | `Motion.kt:215-216` |
| `shape()` | max(damping(0.6), 0.46) | stiffness(105) | 0.0005 | recorder pill growing | `Motion.kt:218-219`, `224` |
| `shapeBack()` | max(damping(0.62), 0.46) | stiffness(125) | 0.0005 | recorder pill shrinking | `Motion.kt:221-222` |
| `morphOpen()` | max(damping(0.6), 0.3) | stiffness(150) | 0.0005 | morph button opening | `Motion.kt:226-231`, `239` |
| `morphClose()` | 1 | stiffness(150) | 0.01 | morph dismissed | `Motion.kt:233-234` |
| `morphChosen()` | 1 | stiffness(300) | 0.03 | morph after a row chosen | `Motion.kt:236-237` |
| `MinPressMillis` | — | — | — | 90 ms minimum visible press | `Motion.kt:241-242` |

Specs with fixed values regardless of the motion setting: `GlassSheet` enter `spring(0.74, 380)` and exit
`spring(1, 600)` (`ui/glass/Overlays.kt:280-283`); `DampedDragAnimation` value and press springs
`spring(1, 1000)` (`ui/glass/Press.kt:450`, `452`); `settle()` of a press `spring(1, 1400, 0.004)`
(`Press.kt:229`).

All press-specific springs are in `press-effect.md`; morph phases in `morph-button.md` and
`liquid-morph-menu.md`.

## Other durations in this component set

| Where | Value | Source |
|---|---|---|
| Aurora bloom glide | tween 900 ms, Fluid.Ease | `ui/glass/Backdrops.kt:132` |
| Light-theme sky crossfade | tween 700 ms | `Backdrops.kt:166` |
| Adaptive ink colour | tween 200 ms | `ui/glass/AdaptiveInk.kt:319` |
| Surround luminance glide | tween 360 ms | `AdaptiveInk.kt:234` |
| Glass luminance glide | tween 420 ms | `ui/glass/AdaptiveGlass.kt:116` |
| Adaptive glass ink | tween 220 ms | `AdaptiveGlass.kt:158` |
| Menu row action delay | 220 ms | `ui/glass/Overlays.kt:323` |
| Back beat | 300 ms | `ui/glass/Buttons.kt:162` |
| Morph dissolve / ghost melt | tween 150 / 110 ms | `ui/glass/LiquidMorph.kt:235`, `241` |

## Rust port notes

rust-glass `motion.rs` already has `MotionStyle` with `CALM/NORMAL/BOUNCY/JELLY/PRESETS`, `damping`,
`stiffness`, the named glass springs (`settle, unfold, unfold_lag, morph, pop, fold, shape, shape_back,
morph_open, morph_close, morph_chosen`), `REST = 0.0005`, `MIN_PRESS = 0.090`, Fluid tween durations and the
`SHEET_LEAVE_CURVE` / `FADE_CURVE` (`D:\glass\rust-glass\crates\rust-glass\src\motion.rs:16-230`). Verify: the
default preset must be **Bouncy**; the damping/stiffness clamps (0.12..0.98, 0.4..2.5); the EaseCurve presets
and a user-drawn curve; the duration multiplier 0.3..3.
