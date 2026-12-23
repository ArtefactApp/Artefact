# Adaptive ink and adaptive luminance glass

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

Three related mechanisms:

| Mechanism | What adapts | When on | Source |
|---|---|---|---|
| Per-control ink (`rememberAdaptiveInk` / `rememberGlassInk`) | A glyph's colour: dark `#15171C` or white, from the pixels around the control | Always in the document viewers and Quick Preview; on every screen while Adaptive luminance is on | `ui/glass/AdaptiveInk.kt` |
| Surround luminance (`SurroundLuminance`) | A glass control's frost, colour and milk/smoke wash, from the pixels around it | Only while Settings ▸ Liquid glass ▸ Adaptive luminance is on | `ui/glass/AdaptiveInk.kt:191-239` |
| Glass luminance (`GlassLuminance`) | A floating surface's frost/colour/wash and its ink, from its own backdrop | Menus (`MenuCard`) while Adaptive is on; the morph and toasts always | `ui/glass/AdaptiveGlass.kt` |

## 1. The window sampler: `ScreenInkSampler`

`ui/glass/AdaptiveInk.kt:46-105`.

- Runs only while at least one control uses it (`users > 0`), on Android 8+ (`PixelCopy` of the window).
- Every 140 ms (`SAMPLE_INTERVAL_MS`), and only if the view drew since last time (`OnDrawListener`), copies the
  window scaled down 6× (`SCALE_DOWN = 6`) into a reused ARGB bitmap and publishes an `InkFrame`
  (`AdaptiveInk.kt:62-104`).
- `InkFrame` (`AdaptiveInk.kt:107-167`), luminance per pixel = `(0.299 R + 0.587 G + 0.114 B) / 255`:
  - `outsideLuminance(box, gap)`: mean of 8 points `gap` px outside the box (4 edge midpoints + 4 corners)
    (`:122-138`).
  - `average()`: every 37th pixel of the frame (`:140-152`).
  - `cornerLuminance(box, inset)`: 4 points just inside the corners (inset `d = min(inset, 0.14 × minSide)`)
    plus, at double weight, 2 points `0.6 d` outside the left and right edges at mid-height; `/8`
    (`:154-166`). The corners sit outside a round/capsule glass, so the control's own ink never feeds back.
- `ProvideScreenInk(enabled = true, content)` (`AdaptiveInk.kt:171-189`): provides one sampler per window via
  `LocalScreenInk`; reuses one already provided above; `enabled = false` provides none. Below Android 8 it
  provides nothing.
  - The app provides it around everything with `enabled = GlassSettings.adaptive` (`ui/ClearApp.kt:129`), and
    again (always enabled) around the document viewers (`ui/ClearApp.kt:311`). Quick Preview provides one
    (`preview/QuickPreview.kt`).

## 2. Per-control ink: `rememberAdaptiveInk(fallback)` → `InkProbe`

`ui/glass/AdaptiveInk.kt:241-322`.

- `InkProbe(modifier, color)`: put `modifier` first on the control (records its window box); `color` is the
  ink; `soft` = color at α0.62 (`:241-244`).
- `fallback` is the ink the screen would use for the whole bar; used before the first reading, below Android 8,
  and whenever the reading agrees with it (so a screen's own dark ink keeps its exact colour) (`:259-263`,
  `313-318`).
- Each new frame: if an overlay is up (and a first reading exists), hold (`:286-287`). Else `lum =
  cornerLuminance(box, 5dp)`; smoothed `smooth += (lum − smooth) × 0.35` (`INK_SMOOTHING`) (`:288-293`).
- First reading: `onLight = smooth > 0.55`. Later, only after 700 ms since the last change (`INK_HOLD_MS`):
  `smooth > 0.66` → light (dark ink), `smooth < 0.44` → dark (white ink), between → keep (`:295-308`,
  constants `:249-257`). Fixes GitHub issue 141 (icons flickering while text scrolls under a bar).
- Colour animates with `tween(200)` (`:319`). Ink over light = `InkOnLight` `#15171C` (`:246-247`); over dark =
  white.
- `rememberGlassInk(fallback)` = `rememberAdaptiveInk` where a sampler runs, else `InkProbe(Modifier, fallback)`
  (`AdaptiveInk.kt:330-336`). Used by `GlassPill` and `GlassCircle` (non-candy) (`ui/glass/Buttons.kt:245`,
  `364`) and directly in desk cards, mind map, photo editor, sheet viewer, viewer Edit, Read Aloud, viewer bars,
  viewer overlays, Word edit.

## 3. Surround luminance (adaptive glass controls and bars)

`rememberSurroundLuminance()` (`ui/glass/AdaptiveInk.kt:208-239`): null unless `GlassSettings.adaptive` and a
sampler exists.

- Initial value: the screen's `average()`, else 0.14 (dark theme) / 0.86 (light) (`:214`).
- Each frame: hold while an overlay is up (after the first reading); `lum = outsideLuminance(box, 7dp)`; first
  reading snaps; later changes > 0.1 animate with `tween(360)` (`:221-236`).
- `SurroundLuminance.modifier` must be first on the control (`:204-205`).
- Consumers: `glassControl` (pill, chip, circle), `glassBar`, `Modifier.glass` (still surfaces) — they switch to
  `GlassStyle.adaptiveBase` and `adaptiveGlassEffects`, and wash `adaptiveWash × 0.7` (controls) or their own
  wash (still surfaces) (`ui/glass/Buttons.kt:85`, `113`, `123`, `137-138`; `ui/glass/Surfaces.kt:65-81`).

## 4. Glass luminance (a surface reads its own backdrop)

`GlassLuminance` (`ui/glass/AdaptiveGlass.kt:33-128`), made by `rememberGlassLuminance(enabled =
GlassSettings.adaptive)` (`:130-145`).

- The glass records its backdrop a second time at 1/8 size (`DOWN = 8`) into a `GraphicsLayer`
  (`recorder`, `:61-70`); every 220 ms (`SAMPLE_INTERVAL_MS`) that is read back on a background thread,
  scaled to 6 × 6 (`SAMPLES`), and averaged with Rec. 709 weights `0.2126 R + 0.7152 G + 0.0722 B`,
  ignoring pixels with alpha < 8 (`:72-121`).
- If nothing is recorded after ~12 tries (≈ 200 ms at 16 ms), it marks itself measured anyway (`:76-80`, `99`).
- First reading: snap to it, `onLight = lum > 0.5`, `measured = true` (the surface is kept invisible until then,
  see `MenuCard`) (`:101-113`).
- Later: `onLight` flips with hysteresis (> 0.56 light, < 0.44 dark); the value animates with `tween(420)` only
  if it changed by more than 0.07 (`:101-117`).
- Initial guess: the screen sampler's `average()`, else 0.14 / 0.86 by theme (`:139-142`).
- `adaptiveInk(luminance, fallback)`: `InkOnLight` (`#15171C`) when `onLight`, else white, animated `tween(220)`;
  `fallback` when there is no reading (`:153-160`).
- `LocalMenuInk` (`compositionLocalOf`, default Unspecified): the ink of the menu being composed
  (`:147-151`).

### Adaptive effect stack

`adaptiveGlassEffects(style, luminance, blurPx, refractionHeightPx, refractionAmountPx)`
(`ui/glass/AdaptiveGlass.kt:165-190`), with `l = signed(L) = sign(2L − 1) × (2L − 1)²` (`:162-163`):

| Effect | Over light (l > 0) | Over dark (l ≤ 0) |
|---|---|---|
| brightness | `lerp(0.08, 0.42, l) + style.brightness` | `lerp(0.08, −0.2, −l) + style.brightness` |
| contrast | `lerp(1, 0.25, l)` | 1 |
| saturation | `style.saturation` | same |
| blur | `blurPx × style.blur × lerp(1, 1.5, l)` | `blurPx × style.blur × lerp(1, 0.6, −l)` |
| lens | height × style.refractionHeight, amount × style.refractionAmount, style depth & dispersion | same |

### Adaptive wash

`adaptiveWash(L)` (`ui/glass/AdaptiveGlass.kt:199-203`): over light white at α`lerp(0.10, 0.30, l)` ("milk");
over dark black at α`lerp(0.10, 0.34, −l)` ("smoke").

| L behind | l | wash |
|---|---|---|
| 1.0 (white) | 1 | white α0.30 |
| 0.75 | 0.25 | white α0.15 |
| 0.5 | 0 | white α0.10 |
| 0.25 | −0.25 | black α0.16 |
| 0.0 (black) | −1 | black α0.34 |

`GlassStyle.adaptiveBase` = style with blur 1, saturation 1.5, brightness 0, tint 1 (`:192-197`).

## Settings

Toggle `gm_adaptive` "Adaptive luminance", body `gm_adaptive_body` "Glass turns light or dark to suit what is
behind it. The presets above rest while it is on" (`ui/desk/GlassMotionSettings.kt:141`; pref key `adaptive` in
`"glass"`, `ui/glass/Style.kt:112-122`).

## Rust port notes

rust-glass has a `darkness` parameter on `Glass` (`material.rs:626`) but no window sampler. MISSING: a cheap
GPU readback (or downsampled sample of the composed frame) giving (a) per-control corner/outside luminance with
smoothing 0.35, hysteresis 0.44/0.66 and 700 ms hold for ink, (b) surround luminance for adaptive controls
(0.1 change threshold, 360 ms glide), (c) per-surface backdrop luminance (0.44/0.56 hysteresis, 0.07 threshold,
420 ms glide, hidden until first reading). On a GPU renderer the backdrop texture is already available, so the
reading can be a mip-level sample instead of PixelCopy.
