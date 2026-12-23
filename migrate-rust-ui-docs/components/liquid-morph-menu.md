# Liquid morph menu (Android 13+ surface of the morph button)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. The button, anchor registry,
rows and routing are in `morph-button.md`. This is `LiquidMorphSurface`
(`ui/glass/LiquidMorph.kt:174-497`), used by `MorphButtonSurface` on Android 13+
(`ui/glass/MorphButton.kt:153-155`).

## Idea

The circle itself becomes the menu in three overlapping movements driven by **one spring**: it **drips**
(a drop of glass runs down out of the circle about 1.8 cm, joined by a liquid neck), **spreads** (the drop
widens to menu width while the circle melts into it), **pours** (down to full menu height). Past rest the
spring's overshoot is shown as the menu's own jelly stretch. Closing runs it back into the circle
(`LiquidMorph.kt:209-216`). The shape is a metaball union (smooth minimum) of a circle SDF and a
rounded-rect SDF (`LiquidMorph.kt:64-103`).

## Motion

One `Animatable p` (`LiquidMorph.kt:217`).

| Event | Animation | Source |
|---|---|---|
| Open | `p → 1` on `GlassMotion.morphOpen()` = `spring(max(damping(0.6), 0.3), stiffness(150), 0.0005)` | `LiquidMorph.kt:229-232`; `ui/glass/Motion.kt:231` |
| Close (dismissed) | `p → 0` on `GlassMotion.morphClose()` = `spring(1, stiffness(150), 0.01)` | `LiquidMorph.kt:239`; `Motion.kt:234` |
| Close (a row chosen) | `p → 0` on `GlassMotion.morphChosen()` = `spring(1, stiffness(300), 0.03)` | `LiquidMorph.kt:238`; `Motion.kt:237` |
| Close when the button's screen is gone | `fade → 0` over `tween(150)` | `LiquidMorph.kt:235` |
| Ghost | after folding, `fade → 0` over `tween(110)` | `LiquidMorph.kt:241` |
| After landing | `gone()` (button reappears), `presence.done()`, then the chosen action posted to the next main-loop frame | `LiquidMorph.kt:245-250` |

At Normal motion (bounce 0.5, speed 1) open is damping 0.6, stiffness 150; at Bouncy (default, bounce 0.75,
speed 0.92) damping = 0.6 × (1 − 0.3) = 0.42, stiffness 138; at Jelly 0.6 × 0.46 = 0.276 → floor 0.3,
stiffness 123 (formulas `Motion.kt:130-133`).

### Phases as slices of `p` (`geo()`, `LiquidMorph.kt:298-344`)

`ease(x) = smoothstep` of `x.coerceIn(0,1)` (`c²(3 − 2c)`) (`LiquidMorph.kt:255`).

| Name | Formula | Meaning |
|---|---|---|
| `pv` | `p` capped at 1; once the opening spring has reached 1 it stays 1 (`arrived`) | path position |
| `jelly` | `(p − 1).coerceIn(−0.4, 0.4)` once arrived (or p > 1) and rows measured | overshoot |
| `d` (drip) | `ease(pv / 0.38)` | 0→1 over p 0..0.38 |
| `sp` (spread) | `ease((pv − 0.16) / 0.46)` | p 0.16..0.62 |
| `po` (pour) | `ease((pv − 0.36) / 0.64)` (0 until rows measured) | p 0.36..1 |
| `liquidIn` | `smoothstep(p / 0.12)` | 0 while still the circle, 1 once liquid (`LiquidMorph.kt:254`) |
| `washIn` | `((p − 0.08) / 0.4).coerceIn(0,1)` | menu wash fading in (`LiquidMorph.kt:360`) |

### Geometry

All in overlay-local px (`local` = the button rect) (`LiquidMorph.kt:258-291`):

- `menuH` = measured rows height, or `4 × button.h` before measurement (`:262`).
- `fromRight` = button centre right of screen centre; `below` = `button.top + menuH` fits above the bottom
  system bar minus a 12 dp margin (`:272-273`).
- End rect: left = `button.right − width` (fromRight) or `button.left`, clamped to `[12dp, screenW − width
  − 12dp]`; top = `button.top` (below) or `button.bottom − menuH`, clamped between top bar + 12 dp and bottom
  bar + 12 dp (`:274-277`). The menu rests over where the button was, growing from its corner (iOS 26).
- `peek` = 1.8 cm (`ydpi / 2.54 × 1.8`), at most `menuH − button.h` (`:280`).
- Drop: width `lerp(0.5·button.w, 0.86·button.w, d)`, centred on the button (`:311`).
- Path rect (below case): left/right `lerp(drop edges, end edges, sp)`; top `lerp(button.cy − 0.25·button.h,
  endT, sp)`; bottom `lerp(button.cy + 0.25·button.h, button.bottom + peek, d) + (endB − button.bottom −
  peek)·po` (`:314-317`). Mirror for above (`:318-322`).
- Jelly: height `× (1 + 0.24·jelly)`, width `× (1 − 0.1·jelly)`, anchored at the button's corner
  (`:326-332`; constants `JellyStretch = 0.24`, `JellySqueeze = 0.1`, `JellyMax = 0.4`, `:505-512`).
- Rect radius: `min(min(w,h)/2, lerp(button radius, 24 dp, po))` (`:333`).
- Neck: `k = 22dp × smoothstep(d / 0.35) × (1 − po)` (`:284`, `336-337`).
- Circle radius: `r0 × (1 − po)` (the circle melts into the menu) (`:338`).
- `motion = sin(π × (d + sp + po)/3)`: liveliness of lens and frost along the path only (not the jelly)
  (`:339-342`).
- The glass node is **one fixed-size node** covering button + menu + 28 dp pad + swell room
  (`swell = menuH × 0.24 × 0.4 + 6 dp`); per frame only shader uniforms and clip change (`:282`, `287-291`).

## Drawing layers (back to front)

1. **Click catcher**: full screen, tap dismisses (`LiquidMorph.kt:257`). Back dismisses while open (`:203`).
2. **Liquid glass node** (alpha `fade × liquidIn`) (`LiquidMorph.kt:371-420`), `drawBackdrop` with
   `RectangleShape`, no highlight, no shadow:
   - Effects, in order:
     1. `morphEffects(...)` (`LiquidMorph.kt:517-540`): colour controls and blur interpolated from the
        button's glass (o = 0) to a menu frost (o = `washIn`):
        - menu brightness: over light `lerp(0.08, 0.3, l)`; over dark `lerp(dark ? −0.12 : 0.04, −0.24, −l)`
          where `l = signedLum(luminance)` = `sign(2L−1)·(2L−1)²`.
        - button brightness: `style.brightness` (or the adaptive button's `lerp(0.08, 0.42, b)` /
          `lerp(0.08, −0.2, −b)` + style.brightness).
        - contrast: button 1 (adaptive over light `lerp(1, 0.25, b)`) → menu `lerp(1, 0.5, l)` over light, 1
          over dark.
        - saturation: `lerp(style.saturation, 1.25, o)`.
        - blur: `lerp(2dp × style.blur [× adaptive factor], 22dp × (light ? lerp(1, 1.35, l) : lerp(1, 0.75,
          −l)), o) + 5dp × motion`.
     2. `runtimeShaderEffect("LiquidMorphRefraction")` (`LiquidMorph.kt:385-393`, shader `:105-151`):
        refraction height `(12 + 2·motion) dp × style.refractionHeight`, amount `(24 + 4·motion) dp ×
        style.refractionAmount`, depth and dispersion from the style. Per pixel: outside the liquid SDF
        (sd > 1) transparent; antialiased `cover = clamp(0.5 − sd)`; inside deeper than the refraction height
        unbent; else `d = circleMap(1 − (−sd)/height) × amount`, bending around a centre and half-size blended
        between the circle's and the rect's across the neck; sample at `coord − d × grad`; optional
        3-tap dispersion toward the corners (0.4286 / 0.0952 / −0.6667).
   - `onDrawBackdrop`: the luminance recorder runs on every 6th frame only (`LiquidMorph.kt:397-400`).
   - Surface (`LiquidMorph.kt:401-418`, shader `:153-172`): `LiquidSurfaceShader` paints the wash and a lit
     rim on the same melted outline. Rim: `(1 − smoothstep(0, 1.8, −sd)) × rimAlpha × (0.35 + 0.65 ×
     facing)`, light from direction `normalize(−0.55, −1)` (upper left), back-facing side at 0.45.
     `rimAlpha` = (dark 0.32 / light 0.6) × `style.highlight` (`:358`). Wash:
     - menu wash = `adaptiveWash(lum)` with alpha × 1.7 capped 0.55, × user tint (`:406`);
     - tinted button: `lerp(tint α0.75, menuWash × washIn, washIn)` (`:409`);
     - adaptive on: `lerp(button's adaptiveWash × 0.7, menuWash, washIn)` (`:411`);
     - else `menuWash × washIn` (`:407`, `412`).
3. **Button-end circle** (alpha `fade × (1 − liquidIn)`) at the button's rect (`LiquidMorph.kt:422-452`):
   drawn exactly as `GlassCircle` draws itself — effects `glassEffects(style, 2dp, 12dp, 24dp)` (or adaptive),
   rim `glassHighlight`, surface tint Hue + tint α0.75 if tinted, or adaptive wash × 0.7. Its
   `onGloballyPositioned` calls `MorphAnchors.shownAt(anchor)` so the real button steps aside next frame.
4. **Content layer** (alpha `fade`) with `LocalGlassInk = LocalMenuInk = adaptiveInk(luminance, clear.ink)`
   (`LiquidMorph.kt:453-495`):
   - The glyph at the button rect, alpha `1 − p/0.22` (`:456-462`).
   - The rows at their resting place (fixed node, width `menuWidth`, height `menuH + 2·swell`), clipped each
     frame to the glass's current rect and radius (`RectClip`, `:463-476`, `499-503`); rows alpha `(p −
     0.55)/0.35` (`:485`); `Column(heightIn(max = maxHeight).verticalScroll)` with 6 dp spacers (`:487-491`).

The luminance reading is always enabled for the morph (`rememberGlassLuminance(enabled = true)`,
`LiquidMorph.kt:346`), so the menu is light with dark ink over a white page and dark with white ink over a
black one, regardless of the Adaptive setting.

## Haptics, accessibility

No haptic of its own. Rows: see `morph-button.md`. Back and tap-outside dismiss.

## Rust port notes

rust-glass has `Glass::group(shapes, material)` and `Glass::fuse(distance)`
(`D:\glass\rust-glass\crates\rust-glass\src\material.rs:594`, `621`) — that is the metaball union this needs
(circle + rounded rect with smooth-min `k`). Also needed: refraction on the fused SDF with per-part centre
blending, the rim shader with upper-left light, the luminance-driven frost/colour interpolation, one spring
with three smoothstep slices and jelly stretch past rest, and the clip of rows to the current glass rect.
`motion.rs` already lists `morph_open`, `morph_close`, `morph_chosen` with rests 0.0005 / 0.01 / 0.03
(`motion.rs:110-115`, `152-181`).
