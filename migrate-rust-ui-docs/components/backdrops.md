# Backdrops, the glass stack, the overlay portal and the wallpaper

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` unless they start with
`android/backdrop/` (relative to `D:\clearPDF_V2`).

## 1. The Kyant backdrop library

- The app depends on a local module `:backdrop` and on `io.github.kyant0:shapes:1.0.0`
  (`android/app/build.gradle.kts:382-383`, `android/gradle/libs.versions.toml:16-17,27`,
  `android/settings.gradle.kts:26`).
- The module is "the backdrop library of AndroidLiquidGlass by Kyant0 (Apache-2.0), as ClearPDF adapted
  it" (`android/backdrop/build.gradle.kts:1-2`), minSdk 29 (`android/backdrop/build.gradle.kts:14`).

### Core concepts

| Concept | What it is | Source |
|---|---|---|
| `Backdrop` | Something a glass surface can draw behind itself | `android/backdrop/src/main/java/com/kyant/backdrop/Backdrop.kt` |
| `LayerBackdrop` | A recorded `GraphicsLayer` of some content; `drawBackdrop` draws that layer translated so the part under the glass lines up (`layerCoordinates.localPositionOf(coordinates)`) and inverts the glass's own `layerBlock` transform | `android/backdrop/.../backdrops/LayerBackdrop.kt:40-74` |
| `Modifier.layerBackdrop(layer)` | Records the content it is on into `layer` | `android/backdrop/.../backdrops/LayerBackdropModifier.kt` |
| `rememberCombinedBackdrop(a, b[, c])` | Draws `a` then `b` (then `c`): "everything below" | `android/backdrop/.../backdrops/CombinedBackdrop.kt:18-66` |
| `rememberBackdrop(backdrop) { draw -> … }` | Wraps a backdrop with a custom draw (used by the thumb to scale the track) | `android/backdrop/.../backdrops/Backdrop.kt:18-45` |
| `emptyBackdrop()` | Draws nothing (default of `LocalBackdrop`) | `android/backdrop/.../backdrops/EmptyBackdrop.kt` |
| `Modifier.drawBackdrop(...)` | The glass itself (below) | `android/backdrop/.../DrawBackdropModifier.kt:92-158` |
| `Modifier.floatingLayer { }` | Draw-time transform of a recorded texture (below) | `android/backdrop/.../FloatingLayer.kt:27-136` |
| `Modifier.throttleBackdrops { moving }` | Throttles re-recording while things move (below) | `android/backdrop/.../BackdropThrottle.kt:9-51` |

### `drawBackdrop` — exact drawing order

Parameters: `backdrop`, `shape: () -> Shape`, `effects: BackdropEffectScope.() -> Unit`,
`highlight: (() -> Highlight?)?` (default `Highlight.Default`), `shadow: (() -> Shadow?)?` (default
`Shadow.Default`), `innerShadow` (default none), `layerBlock`, `exportedBackdrop`, `onDrawBehind`,
`onDrawBackdrop`, `onDrawSurface`, `onDrawFront` (`DrawBackdropModifier.kt:92-105`).

Modifier chain, outer to inner (`DrawBackdropModifier.kt:106-157`):
1. `graphicsLayer(layerBlock)` if given (press transform lives here).
2. Inner shadow node (if `innerShadow`).
3. Shadow node (if `shadow`). **The app passes `shadow = null` everywhere: glass never has a drop
   shadow** (e.g. `ui/glass/Surfaces.kt:56`, `ui/glass/Buttons.kt:121`, comment `Surfaces.kt:35-37`).
4. Highlight node (the rim).
5. The backdrop node, laid out in its own layer with `clip = true`, `shape`, and
   `CompositingStrategy.Offscreen` (`DrawBackdropModifier.kt:266-270`).

Inside the backdrop node, `draw()` paints (`DrawBackdropModifier.kt:328-347`):
1. `onDrawBehind`
2. The backdrop layer: the backdrop recorded into a `GraphicsLayer` the size of the node plus
   `padding` on each side, with the effect chain as its `RenderEffect` (`DrawBackdropModifier.kt:297-316`,
   `416-421`). `onDrawBackdrop` wraps the record call (used for luminance sampling and to skip it).
3. `onDrawSurface` (the wash / tint rects)
4. The node's own content (glyph, label)
5. `onDrawFront`

Effects are rebuilt whenever state they read changes (`observeReads`, `DrawBackdropModifier.kt:404-422`),
so effects that read animated values update per frame without recomposition.

Position publishing is throttled to 100 ms while an ancestor `throttleBackdrops` says it is moving, then
once more when it stops (`DrawBackdropModifier.kt:51`, `356-389`). A glass node that moved but not
relative to what it samples (quarter-pixel position key) does not re-record (`DrawBackdropModifier.kt:357-360`,
`android/backdrop/.../backdrops/LayerBackdrop.kt:76-86`).

### The lens shader (refraction)

`RoundedRectRefractionShaderString` (`android/backdrop/src/main/java/com/kyant/backdrop/Shaders.kt:56-90`),
fed by `lens()` (`android/backdrop/.../effects/Lens.kt:21-65`):

- Uniforms: `size`, `offset = −padding`, `cornerRadii` (TL, TR, BR, BL, each clamped to half the min
  side), `refractionHeight`, `refractionAmount` passed **negated**, `depthEffect` 0/1 (`Lens.kt:49-58`).
- Per pixel: signed distance `sd` to the rounded rect. If `-sd >= refractionHeight` (deep inside) the
  pixel is unbent. Else `d = circleMap(1 − (−sd)/refractionHeight) × refractionAmount` with
  `circleMap(x) = 1 − sqrt(1 − x²)`; gradient of the SDF computed with a radius `min(r × 1.5, min half
  size)`; plus `depthEffect × normalize(centered)`; sample at `coord + d × grad` (`Shaders.kt:73-90`).
- Only rounded-rect-like shapes are supported (`Lens.kt:67-104`).
- Dispersion variant (`chromaticAberration`): intensity `(x·y)/(hx·hy)` (so only toward corners);
  under 0.5 px spread one tap, under 2 px three taps at 0.4286 / 0.0952 / −0.6667 for R/G/B, else seven
  taps red…purple with fixed weights (`Shaders.kt:92-178`).
- `lens()` reduces the effect padding by `refractionHeight` (`Lens.kt:30-32`); `blur()` grows padding to
  its radius when chained (`android/backdrop/.../effects/Blur.kt:23-27`).

### The rim highlight

`HighlightNode` draws after content (`android/backdrop/.../highlight/HighlightModifier.kt:104-169`):
a stroke of the shape's outline, stroke width `ceil(min(width, minDim/2)) × 2` clipped to the inside
(so the visible width is `width`), blurred with `BlurMaskFilter(blurRadius, NORMAL)`, painted with the
style's shader and colour, layer alpha = highlight alpha, blend = style blend
(`HighlightModifier.kt:143-155`, `187-206`).

| Style | Colour | Blend | Shader | Source |
|---|---|---|---|---|
| `Default` | white α0.5 | Plus | `intensity = |dot(grad, (cos45°, sin45°))|^falloff` (falloff 1): bright on the two edges facing 45° and 225° | `HighlightStyle.kt:54-96`, `Shaders.kt:180-201` |
| `Ambient` | white α0.38 | SrcOver | same, but white only where `dot ≥ 0`, black elsewhere | `HighlightStyle.kt:98-126`, `Shaders.kt:203-224` |
| `Plain` | white α0.38 | Plus | none | `HighlightStyle.kt:41-52` |

`Highlight` defaults: width 0.5 dp, blurRadius = width/2 (0.25 dp), alpha 1
(`android/backdrop/.../highlight/Highlight.kt:15-21`).

### Inner shadow

`InnerShadow(radius = 24 dp, offset = (0, radius), color = black α0.15, alpha = 1)` defaults
(`android/backdrop/.../shadow/InnerShadow.kt:22-29`). Drawn by filling the outline, punching out the
outline shifted by `offset` (BlendMode.Clear), blurring by `radius` (Decal), clipped to the outline
(`android/backdrop/.../shadow/InnerShadowModifier.kt:84-139`). Android 12+ only (`:87`). Used only by the
slider/toggle thumb and the tab blob, scaled by press progress (see `toggle.md`, `tabs.md`).

### `floatingLayer`

Like `graphicsLayer` but applied to an offscreen texture recorded once: alpha, scale, translation,
rotationZ, transformOrigin, optional clip outline animate without re-recording or re-blurring the glass
inside. The texture has a 32 dp margin on every side so swelling glass is not cut off. Touches land where
content rests (`android/backdrop/src/main/java/com/kyant/backdrop/FloatingLayer.kt:27-136`). Used for dialog,
sheet, menu, toast entrances (`ui/glass/Overlays.kt:132`, `228`, `433`, `528`).

### `throttleBackdrops`

Marks a subtree "in flight": glass under it re-records about 10× a second and once at rest
(`android/backdrop/.../BackdropThrottle.kt:9-15`). Used on the desk grid while it scrolls
(`ui/home/HomeScreen.kt:294`) and onboarding (`ui/onboarding/Onboarding.kt:291`).

## 2. `LocalBackdrop` and layering

`LocalBackdrop` (static composition local, default `emptyBackdrop()`) is "everything drawn beneath"
the surface being composed. It is always provided by the layer below and never passed by hand
(`ui/glass/Backdrops.kt:47-51`). Rule: **glass cannot refract the layer it is drawn in**, so anything that
floats is composed in a layer above (`Backdrops.kt:176-180`).

### `GlassLayer(modifier, content, above)`

`ui/glass/Backdrops.kt:53-73`. Draws `content` into a new `LayerBackdrop`, then `above` over it with
`LocalBackdrop = combined(below, layer)`. Glass in `above` refracts the content and everything beneath;
glass in `content` refracts only what is beneath. Used in Quick Preview (`preview/QuickPreview.kt`).

### `GlassStage(wallpaper, screens, chrome)` — the app's stack

`ui/glass/Backdrops.kt:290-335`. Bottom to top:

| z | Layer | Records into | Its children see as `LocalBackdrop` |
|---|---|---|---|
| 0 | `wallpaper` (`Aurora`) | `wall` (`Backdrops.kt:318`) | — |
| 1 | `screens` | `screensLayer` (`:320`) | `wall` (`:319`) |
| 2 | `chrome` (the dock) | `chromeLayer` (`:329`) | `wall + screens` (`:306`, `:328`) |
| 3 | overlay portal (`GlassOverlayLayer`) | — | `wall + screens + chrome` (`:307`, `:332`) |

- Layers 0–1 are in one box whose compositing strategy becomes `Offscreen` while any overlay is shown or
  `stillHolds > 0` (the + fan, the recorder), so the still scene is one texture
  (`Backdrops.kt:310-317`, `192`; `ui/home/CreateDock.kt:248`).
- Layer 2 goes `Offscreen` while any overlay is shown (`Backdrops.kt:323-326`).
- If `LocalGlassOverlayHost` is already provided above it, that host is used so app-level dialogs land
  in the same portal (`Backdrops.kt:290-302`). `ClearApp` provides one (`ui/ClearApp.kt:124`, `130`) and
  calls `GlassStage` at `ui/ClearApp.kt:197`.

## 3. The overlay portal

| API | Behaviour | Source |
|---|---|---|
| `GlassOverlayHost` | Holds `entries`, `originInWindow`, `size`, `stillHolds` | `ui/glass/Backdrops.kt:176-211` |
| `register(entry)` | Replaces an entry with the same key, adds at the end (top) | `Backdrops.kt:194-197` |
| `unregister(key)` | If the entry `animatesOut`, mark `leaving = true` (stays until `done()`); else remove | `Backdrops.kt:199-203` |
| `windowToLocal(p)` | `p − originInWindow` | `Backdrops.kt:209-210` |
| `GlassOverlayLayer(host)` | Full-size box; records origin and size; draws every entry in order (later = on top); a leaving entry gets a full-size touch-eater so nothing is chosen twice | `Backdrops.kt:233-250` |
| `GlassOverlay(animatesOut, content)` | Registers `content` while the caller is composed; unregisters on dispose. Does nothing if no host | `Backdrops.kt:252-265` |
| `OverlayPresence` / `LocalOverlayPresence` | `leaving` flag and `done()` for the entry being composed | `Backdrops.kt:217-229` |
| `rememberOverlayAppear(enter = Fluid.rise(), exit = Fluid.dismiss())` | `Animatable` 0→1 on enter; when `leaving` goes true, 1→0 then `done()` | `Backdrops.kt:267-288` |

Every dialog, sheet, menu, morph and `PdfSheet` lives in this portal (see `sheets-and-overlays.md`).

## 4. The wallpaper (`Aurora`)

`enum class Wallpaper { Aurora, Liquid, Custom }`, default `Aurora` (`ui/glass/Style.kt:57-61`, `67`).

`Aurora(mood, modifier)` (`ui/glass/Backdrops.kt:103-174`):

- **Liquid** or **Custom** (with a decoded picture): one `Image`, `ContentScale.Crop`,
  `FilterQuality.Low`. Liquid uses `R.drawable.wallpaper_liquid_dark` / `wallpaper_liquid_light` by theme
  (`Backdrops.kt:112-126`).
- **Aurora** (procedural):
  - A bitmap 1/8 of the screen each way (`Backdrops.kt:137-141`), redrawn only while blooms move.
  - Fill: vertical gradient of `clear.wall` (3 colours, `theme.md`) (`Backdrops.kt:146`).
  - Five blooms, colours/strengths from `clear.blooms` (`Backdrops.kt:147-158`). Each is a radial gradient
    circle at `(blob.x × w, blob.y × h)`, radius `max(w,h) × mood.radius`, stops `strength`,
    `strength × 0.55`, `strength × 0.18`, transparent (`Backdrops.kt:150-158`).
  - Drawn scaled to full size with `FilterQuality.Low` (`Backdrops.kt:161`).
  - Moods glide: each bloom animates to its new place with `tween(900, Fluid.Ease)` (`Backdrops.kt:128-134`).
  - Light theme only: if the mood has a `painting`, that drawable crossfades over the aurora
    (`tween(700)`), drawn `FillBounds`, `FilterQuality.High` (`Backdrops.kt:164-173`).

### Moods

`AuroraMood(blobs: List<Offset>, radius = 0.62f, painting: Int? = null)` (`Backdrops.kt:75-80`). Bloom order:
aqua, lilac, pink, periwinkle, haze (`Backdrops.kt:83`).

| Mood | Blobs (x, y as screen fractions) | radius | painting (light) | Source |
|---|---|---|---|---|
| Desk | (0,0.58) (0.98,0.44) (1,0.1) (0.5,1.08) (0.2,−0.05) | 0.62 | `sky_desk` | `Backdrops.kt:84` |
| Thoughts | (0.05,0.85) (0.6,0.35) (0.95,0.2) (0.4,1.1) (0.1,0) | 0.68 | `sky_thoughts` | `Backdrops.kt:87` |
| Today | (0,0.35) (0.9,0.6) (0.95,0.15) (0.3,1.05) (0.5,0) | 0.7 | `sky_today` | `Backdrops.kt:90` |
| Files | (0.1,0.3) (0.9,0.7) (0.85,0) (0.2,1.05) (0.6,−0.1) | 0.58 | none | `Backdrops.kt:91` |
| Tools | (0.9,0.25) (0.1,0.65) (0,0.05) (0.8,1.05) (0.45,−0.08) | 0.62 | none | `Backdrops.kt:92` |
| Settings | (0.15,0.15) (0.95,0.85) (1,0.3) (0.1,1) (0.6,0) | 0.55 | none | `Backdrops.kt:93` |
| Note | same as Thoughts | 0.68 | none | `Backdrops.kt:94` |
| Welcome | same as Today | 0.7 | none | `Backdrops.kt:95` |

### Custom wallpaper

`GlassSettings.setCustomWallpaper(context, uri)`: decodes on IO with `ImageDecoder`, longest side ≤ 1600 px,
software allocator, saves JPEG q90 to `filesDir/wallpaper_custom.jpg`, then sets `Wallpaper.Custom`
(`ui/glass/Style.kt:78-100`). On load, Custom with a missing file falls back to Aurora (`Style.kt:147-149`).

## Rust port notes

rust-glass has its own GPU backdrop sampling (`material.rs` `Glass`, `Glass::group`, `fuse`) so the Kyant
plumbing (`LayerBackdrop`, combined backdrops) maps to its layer system, not 1:1. Needed: (1) a strict
z-stack wallpaper → screens → chrome → overlay where each layer samples only what is below; (2) an
overlay portal with "animates out after the caller is gone" semantics and a touch-eater while leaving;
(3) the Aurora painter (gradient + 5 radial blooms, 1/8 resolution, 900 ms glide) and the light-theme
painted skies; (4) the lens SDF refraction with depth and dispersion; (5) the Default rim highlight
(45° two-edge rim); (6) inner shadow for thumbs. No drop shadows anywhere.
