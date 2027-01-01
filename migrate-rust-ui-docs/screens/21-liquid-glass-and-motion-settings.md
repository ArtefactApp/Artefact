# 21 · Liquid glass & motion settings

Path conventions: Kotlin paths are relative to
`D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`. `strings.xml:N` is
`android/app/src/main/res/values/strings.xml` line N (English). Shared row/panel/section pieces
(`Section`, `Panel`, `SettingRow`, `ToggleRow`, `ScreenHeader`) are specified in `20-settings.md` §2.

---

## 1. Purpose

One sub-page of Settings where the user tunes the liquid glass (its look) and the motion (the glass
spring, the press feel, and the curve and pace of screen transitions). It opens with a live stage of
glass controls that already use the values being set (`ui/desk/GlassMotionSettings.kt:94-98`).

- **Entry:** Settings ▸ Look & feel ▸ "Liquid glass & motion" row (`ui/desk/SettingsScreen.kt:161`) sets
  Settings' page to `"glass"` (`ui/desk/SettingsScreen.kt:115`, `:122`). Its value line shows
  "<glass preset> · <motion preset>", each "Custom" when no preset matches (`ui/desk/SettingsScreen.kt:154-156`).
- **Exit:** glass Back button or system Back → Settings root (`ui/desk/SettingsScreen.kt:100`, `:115`;
  `ui/desk/GlassMotionSettings.kt:110`). Transition: Settings' sub-page `AnimatedContent` (see doc 20 §1).
- There is no separate "glass style screen" and "motion profile screen": both are sections of this one page.

Every change applies **live**: the singletons `GlassSettings.style`, `MotionSettings.style`,
`MotionSettings.curve`, `MotionSettings.duration` and `GlassSettings.adaptive` are Compose state read by
every glass component while drawing, so the whole app (including this page) redraws at once.

---

## 2. Layout (top to bottom)

`LazyColumn(fillMaxSize, contentPadding bottom = 32.dp)` (`ui/desk/GlassMotionSettings.kt:106`):

| # | Key | Element | Cite |
|---|---|---|---|
| 0 | — | status-bar spacer | `:107` |
| 1 | `title` | 14 dp + `ScreenHeader` "Liquid glass & motion" (`settings_glass_motion`, `strings.xml:1354`) | `:108-111` |
| 2 | `stage` | Preview stage | `:112`, `:224-244` |
| 3 | `glass` | Section "Glass" (`gm_glass_look`, `strings.xml:1358`), "Custom" when style ∉ presets | `:114` |
| 4 | `glasstabs` | Glass preset tiles (dimmed to α 0.4 while Adaptive is on) | `:115-121` |
| 5 | `glassvalues` | Fine-tune fold: 7 sliders + 2 toggles | `:122-134` |
| 6 | `adaptive` | 8 dp + Panel with the Adaptive luminance toggle | `:137-145` |
| 7 | `motion` | Section "Button motion" (`settings_motion`, `strings.xml:1340`), "Custom" when ∉ presets | `:147` |
| 8 | `motiontabs` | Motion preset tiles | `:148-150` |
| 9 | `spring` | Graph card "Glass spring" with live spring graph | `:151-153` |
| 10 | `motionvalues` | Fine-tune fold: 6 sliders | `:154-163` |
| 11 | `transitions` | Section "Screen transitions" (`gm_transitions`, `strings.xml:1379`), "Custom" when curve ∉ presets | `:165` |
| 12 | `curve` | Graph card (no title) with the bezier editor | `:166-170` |
| 13 | `curves` | Horizontal row of curve preset chips | `:171-182` |
| 14 | `duration` | Panel with the Duration slider | `:183-187` |
| 15 | `reset` | 18 dp + Panel with "Reset to defaults" | `:188-199` |
| 16 | — | nav-bar spacer | `:200` |

No phone/tablet branch: everything fills the width; only the bezier editor caps its square at 320 dp
(`:475`).

### 2.1 Preview stage (`ui/desk/GlassMotionSettings.kt:224-244`)
- `GlassCard`, padding horizontal 16 / vertical 12 dp, `fillMaxWidth`, shape `RoundedRectangle(30.dp)`
  (circular corners), default wash `clear.glass` (light white α 0.26, dark `#C9D2FF` α 0.11), blur 8 dp
  (`ui/glass/Surfaces.kt:99-116`, `ui/theme/ClearTheme.kt:132`, `:157`). Real backdrop glass using the user's style.
- Inner Column padding 18 dp.
- Row (gap 10 dp, centred vertically):
  - `GlassPill(tint = Candy.Sky #0A84FF)`, 48 dp tall, blur 2 dp, padding h 16 dp, blooms on long press;
    text "Press me" (`gm_press_me`, `strings.xml:1356`), `BodyStrong`, white. onClick/onLongClick no-ops
    (`ui/glass/Buttons.kt:229-256`).
  - `GlassCircle(size = 48.dp)` with `GlassIcon(Sparkles)` 22 dp; no-op click/long-click.
  - `GlassChip(height = 44.dp, bloom = true)`, text "Chip" (`gm_chip`, `strings.xml:1357`), `Body`, `ink`
    (`ui/glass/Buttons.kt:266-297`).
- 14 dp.
- Row: caption "These buttons move the way you set them below. Press and hold them." (`gm_preview_body`,
  `strings.xml:1355`), `Caption`, `inkSoft`, weight 1; 12 dp; a `GlassToggle` with local state, starts on.
- The stage is the "preview": it changes because its controls read the same global settings, not through
  any preview-only parameters.

### 2.2 Preset tiles — `PresetTiles` (`ui/desk/GlassMotionSettings.kt:246-277`)
- Row, padding horizontal 16 / vertical 4 dp, gap 10 dp, four equal columns.
- Column `pressable(pressedScale = 0.94)`.
- Tile `fillMaxWidth`, `aspectRatio(1f)`; border 2.5 dp `Candy.Sky` when selected, else 1 dp `ink` α 0.12,
  `RoundedRectangle(18.dp)`; padding 4 dp; clip `RoundedRectangle(14.dp)`; custom swatch drawn behind.
- Selected badge: 18 dp Sky circle at bottom-end, padding 5 dp, white `Check` 12 dp.
- 6 dp, then name: selected `BodyStrong` `ink`; else `Label` (Medium 13 sp) `inkSoft`; 1 line.
- No a11y description is set on these tiles (unlike Settings' theme tiles). Selected index is
  `Presets.indexOf(current)`; a hand-tuned style matches none, so no tile is ringed.

**Glass swatch** `drawGlassSwatch(i)` (`:279-307`): diagonal candy stripes — band = width/6, k = −2..8,
parallelograms slanted by the tile height, colours cycling [Sky, Bubblegum, Lemon, Mint]; then a disc at
the centre, radius 0.34 × min side:
| i | Preset | Disc fill | Rim |
|---|---|---|---|
| 0 | Clear | white α 0.28 | white α 0.8, 1.5 dp stroke |
| 1 | Frosted | white α 0.62 | white α 0.9, 1.5 dp |
| 2 | Crystal | white α 0.10 | sweep gradient `#FF6B9A → #FFD84D → #5BE3B0 → #5AA9FF → #B36BFF → #FF6B9A`, 2.5 dp |
| 3 | Lite | `#EDEAF7` α 0.85 | none |

**Spring swatch** `drawSpringSwatch(bounce)` (`:309-333`): background vertical gradient `#2A2350 → #1A1636`;
rest line white α 0.18, 1 dp, at y = 0.32 h from x 0.08 w to 0.92 w; a curve from y = 0.82 h towards rest,
61 samples over x 0.08 w..0.92 w, ω = 14, damping d = clamp(1 − bounce, 0.12, 1), standard damped
step response; stroke `Candy.Bubblegum #FF4F8B`, 2.5 dp, round cap.

### 2.3 Fine-tune fold — `FineTune` (`ui/desk/GlassMotionSettings.kt:335-360`)
- 8 dp spacer, then a Panel.
- Header row: `pressable` toggles `open` (starts closed, plain `remember`), min 52 dp, padding 16/8 dp;
  30 dp Grape tile r8 with white `SlidersHorizontal` 17 dp; 14 dp; "Fine-tune" (`gm_fine_tune`,
  `strings.xml:1353`) `Body` `ink`; `ChevronDown` 18 dp `inkFaint` rotated 0°→180° on
  `GlassMotion.settle()` (spring damping 1, stiffness Medium = 1500).
- Content: `AnimatedVisibility` enter `expandVertically(settle) + fadeIn()`, exit
  `shrinkVertically(settle) + fadeOut()` (default fade specs).

### 2.4 Slider row — `SliderRow` (`ui/desk/GlassMotionSettings.kt:362-381`)
- Column `fillMaxWidth`, padding horizontal 18 / vertical 8 dp.
- Row: label `Body` `ink` (weight 1); value text `Label` in `FontFamily.Monospace`, `inkSoft`.
  Default format `"%.2f"` (Locale.ROOT); motion sliders use `times` = `"×%.2f"` (`:204`).
- 6 dp, then `GlassSlider(value, onChange, range, accent)`.
- `GlassSlider` (`ui/glass/Controls.kt:171-260`): track 6 dp capsule (light `#787878` α 0.2, dark
  `#787880` α 0.36), accent fill to the thumb, thumb 40 × 24 dp glass only while held (thumb glass uses
  `GlassStyle.Default`, `ui/glass/Controls.kt:66`). Drag changes value continuously (every frame calls
  onChange → persists); tap on the track animates to that point. No step snapping. RTL mirrored.

### 2.5 Graph card — `GraphCard` (`ui/desk/GlassMotionSettings.kt:383-394`)
`GlassCard` padding horizontal 16 / vertical 10 dp, `RoundedRectangle(28.dp)`, wash `clear.frost`
(light `#F3F6FC` α 0.82, dark `#1A1B3C` α 0.90: `ui/theme/ClearTheme.kt:134`, `:159`), blur 12 dp.
Inner padding 18 dp. Optional title `ClearType.Title` (700, 18 sp / 22 sp) `ink`; body `Caption` `inkSoft`,
padding top 2 / bottom 12 dp; then the graph.

---

## 3. Every control

### 3.1 Glass presets (`GlassStyle`, `ui/glass/Style.kt:21-55`)
Labels: Clear, Frosted, Crystal, Lite (`settings_glass_clear/_frosted/_crystal/_lite`, `strings.xml:1336-1339`;
order from `ui/desk/GlassMotionSettings.kt:206-210`). `Presets = [Default, Frosted, Crystal, Lite]` (`Style.kt:53`).

| Field | Clear (Default) | Frosted | Crystal | Lite |
|---|---|---|---|---|
| blur | 1 | 2.4 | 0.3 | 0 |
| refractionHeight | 1 | 1 | 1.5 | 0 |
| refractionAmount | 1 | 0.7 | 1.6 | 0 |
| depthEffect | false | false | true | false |
| chromaticAberration | false | false | true | false |
| saturation | 1.5 | 1.3 | 1.7 | 1.5 |
| brightness | 0 | 0 | 0 | 0 |
| tint | 1 | 1.8 | 0.6 | 1.4 |
| highlight | 1 | 1 | 1 | 1 |

Cites: `ui/glass/Style.kt:22-32` (defaults), `:36` Frosted, `:50` Crystal, `:52` Lite.

Tap a tile: `GlassSettings.update(context, preset)` — **ignored while Adaptive luminance is on**
(`ui/desk/GlassMotionSettings.kt:119`); the tile row is drawn at α 0.4 then (`:118`).

**Effective default:** the in-memory default is Clear (`Style.kt:109`), but on first `load` a one-time
migration flag `glass/crystal_default_v1` switches the style to **Crystal** and saves it
(`ui/glass/Style.kt:138-144`). So a fresh install shows Crystal selected. "Reset to defaults" sets
**Clear** (`GlassStyle.Default`) (`ui/desk/GlassMotionSettings.kt:192`).

Not user presets (used internally, never shown): `MenuFrost` and `MenuFrostDark` for menu cards
(`ui/glass/Style.kt:42-48`, `ui/glass/Overlays.kt:349`).

### 3.2 Glass fine-tune (`ui/desk/GlassMotionSettings.kt:122-134`)
Each slider writes `g.copy(field = value)` via `GlassSettings.update` → prefs file `glass`
(`ui/glass/Style.kt:154-167`).

| Label (id, English) | Field / pref key | Range | Default (Clear) | Accent | Format | Cite |
|---|---|---|---|---|---|---|
| `gm_blur` "Frost" | `blur` | 0 – 3 | 1.00 | Sky | %.2f | `:124`, `strings.xml:1359` |
| `gm_lens_height` "Lens depth" | `refractionHeight` | 0 – 2.5 | 1.00 | Grape | %.2f | `:125`, `strings.xml:1360` |
| `gm_lens_amount` "Lens strength" | `refractionAmount` | 0 – 2.5 | 1.00 | Grape | %.2f | `:126`, `strings.xml:1361` |
| `gm_tint` "Tint" | `tint` | 0 – 2.5 | 1.00 | Mint | %.2f | `:127`, `strings.xml:1362` |
| `gm_saturation` "Colour" | `saturation` | 0.5 – 2.5 | 1.50 | Bubblegum | %.2f | `:128`, `strings.xml:1363` |
| `gm_brightness` "Brightness" | `brightness` | −0.3 – 0.3 | 0.00 | Lemon | %.2f | `:129`, `strings.xml:1364` |
| `gm_highlight` "Rim light" | `highlight` | 0 – 2 | 1.00 | Tangerine | %.2f | `:130`, `strings.xml:1365` |

Toggles (`ToggleRow`, accent of the toggle Mint, no body):
| Label | Icon / tile | Field / pref | Default | Cite |
|---|---|---|---|---|
| `gm_depth` "Depth" | `Layers`, Sky | `depthEffect` | false | `:131`, `strings.xml:1366` |
| `gm_chromatic` "Prism edge" | `Sparkles`, Grape | `chromaticAberration` | false | `:132`, `strings.xml:1367` |

The glass sliders stay active while Adaptive is on (only the preset tiles are gated).

### 3.3 Adaptive luminance (`ui/desk/GlassMotionSettings.kt:136-145`)
`ToggleRow(Sparkles, Candy.Lemon)`, label "Adaptive luminance" (`gm_adaptive`), body "Glass turns light or
dark to suit what is behind it. The presets above rest while it is on" (`gm_adaptive_body`)
(`strings.xml:1368-1369`). Pref `glass/adaptive`, default false (`ui/glass/Style.kt:116-122`, `:146`).

### 3.4 Motion presets (`MotionStyle`, `ui/glass/Motion.kt:28-45`)
Labels in order: Calm, Normal, Bouncy, Jelly (`settings_motion_*`, `strings.xml:1341-1344`;
`ui/desk/GlassMotionSettings.kt:212-216`). Tiles use `drawSpringSwatch(preset.bounce)`.

| Field | Calm | Normal | Bouncy (Default) | Jelly |
|---|---|---|---|---|
| bounce | 0.2 | 0.5 | 0.75 | 0.95 |
| speed | 1.45 | 1 | 0.92 | 0.82 |
| press | 0.6 | 1 | 1.3 | 1.6 |
| wobble | 0 | 1 | 1.6 | 2.2 |
| stretch | 0.5 | 1 | 1.2 | 1.5 |
| bloom | 0.5 | 1 | 1.2 | 1.5 |

`MotionStyle.Default = Bouncy` (`ui/glass/Motion.kt:43`); it is both the first-run value (`Motion.kt:66`,
`:107-115`) and the Reset value. Tap a tile: `MotionSettings.update(context, preset)` (`Motion.kt:118-128`).

### 3.5 Glass spring graph (`ui/desk/GlassMotionSettings.kt:410-459`)
Card title "Glass spring" (`gm_spring`), body "How glass swells, springs past and settles. Tap the graph to
pause it." (`gm_spring_body`) (`strings.xml:1370-1371`).
- Physics shown: the `GlassMotion.morph()` spring — ζ = `MotionSettings.damping(0.58)`,
  k = `MotionSettings.stiffness(420)`, unit mass: ω0 = √k, ωd = ω0·√(1−ζ²) (`:418-421`).
  x(t) = 1 − e^(−ζω0t)(cos ωd t + ζω0/ωd · sin ωd t) (`:424`).
- Time span `settle = clamp(ln(2000) / (ζ·ω0), 0.3, 4)` seconds (time to 0.05 % from rest) (`:423`).
- Vertical range: lo = −0.08; hi = max(1, peak over 161 samples) + 0.08 (`:425-426`).
- Canvas `fillMaxWidth`, height 170 dp, inner pad 10 dp (`:429-431`).
  - Rest line at x = 1: `inkFaint` α 0.5, 1.5 dp, dashed 6 dp on / 5 dp off (`:435-436`).
  - Zero line: same colour, 1 dp solid (`:437`).
  - Full curve: 161 points, `ink` α 0.8, 2.5 dp round (`:447`).
  - Played part: `Candy.Bubblegum`, 3.5 dp round (`:448`).
  - Dot: Bubblegum circle radius 9 dp at the current time (`:449-450`).
- Loop `rememberLoop(playing, settle·1000 ms)` (`:396-408`): linear 0→1 tween over the remaining time,
  then a 500 ms pause, repeat; tap the canvas toggles `playing` (pauses where it is).
- Stats line under it: "Damping %1$s · stiffness %2$s · settles in %3$s s" (`gm_spring_stats`,
  `strings.xml:1372`) with ζ "%.2f", k "%.0f", settle "%.1f"; `Caption` monospace, `inkSoft`, padding top 8 dp (`:452-458`).
- Example at Bouncy (bounce 0.75, speed 0.92): ζ = 0.58·(1 + (0.5−0.75)·1.2) = 0.406, k = 386.4.

### 3.6 Motion fine-tune (`ui/desk/GlassMotionSettings.kt:154-163`)
All write `m.copy(...)` through `MotionSettings.update` → prefs `glass/motion_*` (`ui/glass/Motion.kt:118-128`).

| Label (id, English) | Field / pref key | Range | Default (Bouncy) | Accent | Format | Cite |
|---|---|---|---|---|---|---|
| `gm_bounce` "Bounce" | `bounce` / `motion_bounce` | 0 – 1 | 0.75 | Bubblegum | %.2f | `:156`, `strings.xml:1373` |
| `gm_speed` "Speed" | `speed` / `motion_speed` | 0.4 – 2.5 | 0.92 | Sky | ×%.2f | `:157`, `strings.xml:1374` |
| `gm_press` "Press" | `press` / `motion_press` | 0 – 2.5 | 1.30 | Grape | ×%.2f | `:158`, `strings.xml:1375` |
| `gm_wobble` "Wobble" | `wobble` / `motion_wobble` | 0 – 3 | 1.60 | Tomato | ×%.2f | `:159`, `strings.xml:1376` |
| `gm_stretch` "Stretch" | `stretch` / `motion_stretch` | 0 – 1.6 | 1.20 | Mint | ×%.2f | `:160`, `strings.xml:1377` |
| `gm_bloom` "Bloom" | `bloom` / `motion_bloom` | 0 – 2.5 | 1.20 | Tangerine | ×%.2f | `:161`, `strings.xml:1378` |

### 3.7 Screen-transition curve — `BezierEditor` (`ui/desk/GlassMotionSettings.kt:461-553`)
Card body (no title): "Drag the two handles to draw the curve screens, sheets and fades travel on. Tap the
graph to pause it." (`gm_curve_body`, `strings.xml:1380`).
- Square canvas, side = min(available width, 320 dp), centred (`:474-477`).
- Mapping: pad 22 dp, span = side − 2·pad; point (x, y) → (pad + x·span, height − pad − (y + 0.25)/1.5·span).
  So y is shown from −0.25 to 1.25 (`:483`, `:512`).
- Drawing (`:509-543`):
  - Unit box (0,0)–(1,1): `ink` α 0.55, 1.5 dp stroke.
  - Arms p0→h1 and p3→h2: `inkSoft`, 1.5 dp, dotted 4 dp / 4 dp.
  - Curve: cubic p0, h1, h2, p3 in `ink`, 3 dp round.
  - Played part: 81 samples of the real easing up to the loop progress, Bubblegum 3.5 dp; dot Bubblegum
    radius 10 dp at (p, easing(p)).
  - Handles: 16 dp rounded square (r 3 dp) in `ink`, with an 8 dp inner square (r 1 dp) in white (light) or
    `#1C2433` (dark) — a hollow square.
- Loop: `rememberLoop(playing, 900 · duration ms)` + 500 ms rest; tap toggles play (`:472-473`, `:478`).
- Drag (`:479-508`): on drag start pick the nearer handle within 56 dp (h1 wins ties), else nothing. While
  dragging: x clamped 0..1, y clamped −0.25..1.25, both rounded to 0.01; calls
  `MotionSettings.updateCurve(ctx, curve, save = false)` (live, not persisted). On drag end or cancel:
  `updateCurve(..., save = true)` → pref `glass/motion_curve` = "x1,y1,x2,y2" (`ui/glass/Motion.kt:90-94`).
- Numbers row under the canvas (`:545-552`): x1, y1, x2, y2, `SpaceEvenly`, padding top 10 dp; each
  "%.2f" with trailing zeros and dot trimmed ("0.32", "1", "0"); `Body` monospace 17 sp, `inkSoft`.

### 3.8 Curve presets (`ui/desk/GlassMotionSettings.kt:171-182`)
`LazyRow` with `chipRowFade()` (44 dp edge fade, offscreen layer, 14 dp vertical overflow room:
`ui/home/HomeScreen.kt:519-538`), padding vertical 4 dp, content padding horizontal 20 dp, gap 10 dp.
Each is a `DeskChip` (glass chip 46 dp tall, padding h 22 dp, lemon `Candy.Chip #EEF27E` α 0.94 fill when
chosen animating on `Fluid.quick()`, text `Body` 16 sp, chosen ink `#1C2433`; haptic `Feel.Tick`:
`ui/home/HomeScreen.kt:540-560`). Chosen = `MotionSettings.curve == preset` (exact equality).

| Label (id, English) | Curve (x1, y1, x2, y2) | Cite |
|---|---|---|
| `gm_curve_drawer` "Drawer" (default) | 0.32, 0.72, 0, 1 | `ui/glass/Motion.kt:54` |
| `gm_curve_standard` "Standard" | 0.4, 0, 0.2, 1 | `:55` |
| `gm_curve_emphasized` "Emphasized" | 0.05, 0.7, 0.1, 1 | `:56` |
| `gm_curve_ease` "Ease in-out" | 0.42, 0, 0.58, 1 | `:57` |
| `gm_curve_linear` "Linear" | 0, 0, 1, 1 | `:58` |

Strings `strings.xml:1382-1386`. Tap: `MotionSettings.updateCurve(context, curve)` (saved).

### 3.9 Duration (`ui/desk/GlassMotionSettings.kt:183-187`)
Panel with `SliderRow("Duration" (gm_duration, strings.xml:1381), MotionSettings.duration, 0.5..2, Sky, ×%.2f)`.
Default 1.0. `MotionSettings.updateDuration` → pref `glass/motion_duration` on every drag frame
(`ui/glass/Motion.kt:96-99`).

### 3.10 Reset to defaults (`ui/desk/GlassMotionSettings.kt:188-199`)
18 dp, Panel, `SettingRow(RotateCcw, Tomato, "Reset to defaults" (gm_reset, strings.xml:1387), first = true)`.
No confirmation. Sets: glass = `GlassStyle.Default` (Clear), adaptive = false, motion = `MotionStyle.Default`
(Bouncy), curve = Drawer, duration = 1.

---

## 4. How the values flow into components

### Glass values
| Value | Where it acts | Cite |
|---|---|---|
| saturation, brightness | If exactly 1.5 and 0: Kyant `vibrancy()`; else `colorControls(brightness, saturation)` | `ui/glass/Style.kt:183-184` |
| blur | `blur(designedBlurPx × blur)` | `ui/glass/Style.kt:185` |
| refractionHeight / refractionAmount | `lens(designedHeight × h, designedAmount × a, …)` | `ui/glass/Style.kt:186-191` |
| depthEffect | lens `depthEffect = component's own || style.depthEffect` | `ui/glass/Style.kt:189` |
| chromaticAberration | lens `chromaticAberration` | `ui/glass/Style.kt:190` |
| tint | surface wash alpha × tint, clamped 0..1 (`glassTint`) | `ui/glass/Style.kt:195-196` |
| highlight | specular rim `Highlight.alpha = clamp(highlight, 0, 1)`; ≤ 0 removes the rim. Values 1..2 change nothing more for the rim (clamp) — except the morph menu rim alpha also clamps (`LiquidMorph.kt:358`) | `ui/glass/Style.kt:223-224` |
| blur (pre-Android 12) | `legacyFrost`: surface-colour rect α = clamp(0.30 + 0.22 × blur, 0, 0.85); ground light `#F5F7FB`, dark `#12132B` | `ui/glass/Style.kt:205-220` |

Designed values per component (multiplied by the user's): `Modifier.glass` default blur 8 dp, lens 16 / 24 dp
(`ui/glass/Surfaces.kt:40-48`, `:86`); glass controls (pill/circle/chip) lens 12 / 24 dp with their own
blur (2 dp for pill/chip) (`ui/glass/Buttons.kt:124`, `:210`); tab bar blur 4 dp, lens 24 / 24 dp
(`ui/glass/Tabs.kt:179`); morph menus blur 2 dp, lens 12 / 24 dp (`ui/glass/LiquidMorph.kt:438`).
Wash panels (Settings' panels, lists) use only `tint` (`ui/glass/Surfaces.kt:152`).

Exceptions that ignore the user's style:
- Slider and toggle thumbs: always `GlassStyle.Default` (`ui/glass/Controls.kt:66`).
- Menu cards: `MenuFrost` / `MenuFrostDark` override (`ui/glass/Overlays.kt:349`).

### Adaptive luminance on
- `ClearApp` provides one window sampler `ProvideScreenInk(enabled = GlassSettings.adaptive)` (`ui/ClearApp.kt:129`).
- Still surfaces and controls use `style.adaptiveBase` = style with blur 1, saturation 1.5, brightness 0,
  tint 1 (lens, depth, prism and rim stay the user's) (`ui/glass/AdaptiveGlass.kt:192-197`,
  `ui/glass/Surfaces.kt:66-80`, `ui/glass/Buttons.kt:113`, `:199`).
- Effect stack becomes `adaptiveGlassEffects`: brightness/contrast/blur driven by the luminance behind
  (`ui/glass/AdaptiveGlass.kt:164-190`, function at `:170`); menus/popovers/toasts take light glass + dark ink or dark glass +
  white ink, ink animating over 220 ms (`ui/glass/AdaptiveGlass.kt:153-160`).
- That is why the preset tiles are dimmed and disabled while it is on.

### Motion values
- **bounce** → `MotionSettings.damping(d) = clamp(d × (1 + (0.5 − bounce) × 1.2), 0.12, 0.98)`
  (`ui/glass/Motion.kt:130-131`).
- **speed** → `MotionSettings.stiffness(k) = k × clamp(speed, 0.4, 2.5)` (`ui/glass/Motion.kt:133`).
- Springs that use both: every `GlassMotion` spring (`ui/glass/Motion.kt:192-243`: unfold 0.68/420,
  unfoldLag 0.6/340, morph 0.58/420, pop 0.45/500, fold 1/900, shape max(0.6→, 0.46)/105,
  shapeBack max(0.62→, 0.46)/125, morphOpen max(0.6→, 0.3)/150, morphClose 1/150, morphChosen 1/300;
  rest threshold 0.0005); press highlight springs (`ui/glass/Press.kt:118-126`); morph button
  (`ui/glass/MorphButton.kt:254-278`); sheet drag return (`ui/glass/Overlays.kt:255`); stretch states
  (`ui/glass/Press.kt:372`, `:451`).
- **press** → glass press swell: scale = lerp(1, 1 + 4 dp × clamp(press, 0, 2.5) / height, pressProgress)
  (`ui/glass/Press.kt:289`).
- **bloom** → long-hold growth: + expandProgress × min(14 dp × bloom / maxDim, 0.12 × bloom), bloom clamped 0..2.5
  (`ui/glass/Press.kt:287-288`).
- **stretch** → lean toward a dragging finger: k = 0.05 × stretch, translation = maxOffset·tanh(k·offset/maxOffset),
  extra drag scale 4 dp × stretch / height (`ui/glass/Press.kt:290-297`, `:301-302`); velocity squash of thumbs
  (`ui/glass/Press.kt:402`); the dock's swell (`ui/home/CreateDock.kt:304`).
- **wobble** → release kick velocity = 34 × clamp(wobble, 0, 3) × pressProgress (`ui/glass/Press.kt:105`, `:209`),
  jiggle X/Y out of phase, ≤ 2.5 dp / 4.5 % (`ui/glass/Press.kt:298-302`; X adds, Y subtracts).
- Flat pressables (rows, tiles) do **not** use these: `Fluid.pressIn/pressOut` are fixed critically damped
  springs (`ui/glass/Motion.kt:176-183`).

### Curve and duration
- `Fluid.Ease` = the user's curve (cached `CubicBezierEasing`) (`ui/glass/Motion.kt:77-88`, `:143`).
- `Fluid.ms(designed) = round(designed × clamp(duration, 0.3, 3))` (`ui/glass/Motion.kt:148`).
- Tweens: push 420, pop 360, rise 400, dismiss 260, quick 260 on the user's curve; sheetLeave 240 on a
  fixed (0.3, 0, 0.8, 0.5); fade 200 on fixed `Soft` (0.25, 0.1, 0.25, 1) — all ms × duration
  (`ui/glass/Motion.kt:150-171`).
- Route pushes/pops in `RouteHost` use `Fluid.push()/pop()` (`ui/ClearApp.kt:362`).

---

## 5. State

| Pref (file `glass`) | Type | Default | Writer | Cite |
|---|---|---|---|---|
| `blur`, `refractionHeight`, `refractionAmount`, `saturation`, `brightness`, `tint`, `highlight` | Float | Clear values (but see migration → Crystal) | `GlassSettings.update` | `ui/glass/Style.kt:124-167` |
| `depthEffect`, `chromaticAberration` | Boolean | false | same | same |
| `crystal_default_v1` | Boolean | false → set true on first load | `GlassSettings.load` | `ui/glass/Style.kt:140-144` |
| `adaptive` | Boolean | false | `updateAdaptive` | `ui/glass/Style.kt:119-122` |
| `motion_bounce`, `motion_speed`, `motion_press`, `motion_wobble`, `motion_stretch`, `motion_bloom` | Float | Bouncy | `MotionSettings.update` | `ui/glass/Motion.kt:101-128` |
| `motion_curve` | String "x1,y1,x2,y2" | absent → Drawer | `updateCurve(save = true)` | `ui/glass/Motion.kt:90-94`, `:103-105` |
| `motion_duration` | Float | 1 | `updateDuration` | `ui/glass/Motion.kt:96-99`, `:106` |

- Local UI state: Fine-tune open/closed (each fold separately), graph `playing` flags, the stage toggle —
  all plain `remember`, lost on leaving the page.
- Load happens in every entry point via `GlassSettings.load` (which calls `MotionSettings.load` and
  `AppFont.load`) (`ui/glass/Style.kt:150-151`).
- Sliders persist on every drag frame (`SharedPreferences.apply()` each frame).

---

## 6. Backend
None. No engine calls; only SharedPreferences.

---

## 7. Edge cases
- Pre-Android 12 (`GlassCanBlur` false, `ui/glass/Style.kt:206`): blur, lens and colour are not drawn;
  `legacyFrost` stands in, thicker with higher Frost. Presets still differ by frost thickness.
- A value from prefs outside a slider's range: `GlassSlider` clamps for display (`ui/glass/Controls.kt:184`).
- Bounce at 1 with ζ floor 0.12 never reaches ζ ≥ 1, so the spring graph formula (underdamped) is always valid
  (damping max 0.98, `ui/glass/Motion.kt:131`).
- Curve handles: x locked to 0..1 (CubicBezierEasing requires it); y may go −0.25..1.25 (overshoot curves).
- A hand-drawn curve equal to a preset re-selects that chip (data-class equality).
- RTL: slider and toggle mirror; canvas graphs do not mirror.

---

## 8. Screenshots
To be filled on the second pass (`../screenshots/motion/` exists, currently empty).

---

## 9. Rust port notes

| Kotlin piece | rust-glass | Notes |
|---|---|---|
| Preview stage card + pill/circle/chip/toggle | `panel` (glass), `button`, `press`, `toggle` | must read the same live settings as the app |
| Preset tiles | MISSING: picker tile with custom swatch painter + selection ring/tick | build from `press` + custom paint |
| Fine-tune fold | `collapsing` | chevron rotates 180°, expand/shrink with settle spring |
| SliderRow | `slider` | monospace value text; continuous; tap-to-jump animates |
| Spring graph | MISSING: a canvas/plot widget with dashed lines, path stroke and a looping animated dot | |
| Bezier editor | MISSING: interactive two-handle cubic-bezier editor (hit radius 56 dp, rounding 0.01, live vs commit-on-release) | |
| Curve preset chips | `segmented` is not a fit (scrolling row); use a scrollable row of chip `button`s + edge fade (MISSING: edge fade mask) | |
| Reset row | `list` row + `press` | |
| GlassStyle / MotionStyle / EaseCurve / duration | rust-glass needs global, observable style objects with exactly these fields, multipliers and formulas (`damping`, `stiffness`, `ms`) | check rust-glass's own theme/motion config; anything not there is MISSING |
| Adaptive luminance | needs a backdrop luminance sampler and `adaptiveBase` behaviour | likely MISSING |
