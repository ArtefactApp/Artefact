# Glass styles (presets Default / Frosted / Crystal / Lite, and the menu frost)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` unless they start with
`android/backdrop/` (the Kyant backdrop module, relative to `D:\clearPDF_V2`).

## What it is

`GlassStyle` is the user's glass tuning (Settings ▸ Liquid glass). Every glass surface multiplies its
own designed blur and lens by the style. Saturation and brightness are absolute values, not
multipliers (`ui/glass/Style.kt:17-19`). The style is global state in `GlassSettings.style`
(`ui/glass/Style.kt:109`), read while drawing, so changing it redraws every glass control.

## The data class

`ui/glass/Style.kt:21-32`

| Field | Type | Default | Meaning |
|---|---|---|---|
| `blur` | Float | 1f | Multiplies a surface's designed blur radius (`Style.kt:185`) |
| `refractionHeight` | Float | 1f | Multiplies the lens' refraction height (edge band width) (`Style.kt:187`) |
| `refractionAmount` | Float | 1f | Multiplies the lens' refraction amount (how far pixels bend) (`Style.kt:188`) |
| `depthEffect` | Boolean | false | Lens bends toward the centre too (OR'd with a surface's own flag) (`Style.kt:189`) |
| `chromaticAberration` | Boolean | false | Lens splits colours at the rim (`Style.kt:190`) |
| `saturation` | Float | 1.5f | Absolute saturation of the backdrop (`Style.kt:183-184`) |
| `brightness` | Float | 0f | Absolute brightness shift (`Style.kt:184`) |
| `tint` | Float | 1f | Multiplies the alpha of every surface wash (`Style.kt:195-196`) |
| `highlight` | Float | 1f | Alpha of the specular rim, clamped 0..1; 0 or less removes it (`Style.kt:223-224`) |

## Presets

`ui/glass/Style.kt:33-54`. Values not listed take the default above.

| Preset | Settings label (string id → English) | blur | refrH | refrA | depth | chroma | sat | bright | tint | highlight |
|---|---|---|---|---|---|---|---|---|---|---|
| `Default` (`Style.kt:34`) | `settings_glass_clear` → "Clear" | 1 | 1 | 1 | no | no | 1.5 | 0 | 1 | 1 |
| `Frosted` (`Style.kt:36`) | `settings_glass_frosted` → "Frosted" | 2.4 | 1 | 0.7 | no | no | 1.3 | 0 | 1.8 | 1 |
| `Crystal` (`Style.kt:50`) | `settings_glass_crystal` → "Crystal" | 0.3 | 1.5 | 1.6 | yes | yes | 1.7 | 0 | 0.6 | 1 |
| `Lite` (`Style.kt:52`) | `settings_glass_lite` → "Lite" | 0 | 0 | 0 | no | no | 1.5 | 0 | 1.4 | 1 |
| `MenuFrost` (`Style.kt:42`) | not user-selectable | 1.5 | 0 | 0 | no | no | 1.2 | +0.08 | 1 | 1 |
| `MenuFrostDark` (`Style.kt:48`) | not user-selectable | 1.5 | 0 | 0 | no | no | 1.2 | −0.3 | 1 | 1 |

- `Presets = listOf(Default, Frosted, Crystal, Lite)` is the order of the Settings tiles (`Style.kt:53`;
  labels at `ui/desk/GlassMotionSettings.kt:208-209`).
- Note the user-facing name of `Default` is "Clear" (string `settings_glass_clear`).
- First launch after the update that introduced it: the style is forced to `Crystal` once and the flag
  `crystal_default_v1` is written; afterwards the user's choice stands (`Style.kt:138-144`). So a fresh
  install effectively starts on **Crystal**.
- `MenuFrost` / `MenuFrostDark` are used only by `MenuCard` (see `glass-menu.md`) via `styleOverride`
  (`ui/glass/Overlays.kt:349`). They ignore the user's preset on purpose (`Style.kt:37-41`).

## The effect stack every glass surface uses

`BackdropEffectScope.glassEffects(style, blurPx, refractionHeightPx, refractionAmountPx, depthEffect)`
(`ui/glass/Style.kt:176-192`). Order matters: colour, then frost, then lens.

1. Colour: if `saturation == 1.5 && brightness == 0` → `vibrancy()` (a colour matrix with saturation 1.5,
   `android/backdrop/src/main/java/com/kyant/backdrop/effects/ColorFilter.kt:60-64`), otherwise
   `colorControls(brightness, saturation)` (`Style.kt:183-184`). The colour matrix is built at
   `android/backdrop/.../effects/ColorFilter.kt:88-116` (luma weights 0.213 / 0.715 / 0.072,
   offset `t = (0.5 − c·0.5 + brightness)·255`).
2. Frost: `blur(blurPx × style.blur)` — a Gaussian `RenderEffect`, clamp edges, Android 12+ only
   (`Style.kt:185`; `android/backdrop/.../effects/Blur.kt:16-45`).
3. Lens: `lens(refractionHeightPx × style.refractionHeight, refractionAmountPx × style.refractionAmount,
   depthEffect = depthEffect || style.depthEffect, chromaticAberration = style.chromaticAberration)`
   (`Style.kt:186-191`). Android 13+ only; skipped when either value is 0
   (`android/backdrop/.../effects/Lens.kt:27-28`). Shader described in `backdrops.md`.

### Designed values per surface (px given as dp, before the style multiplies them)

| Surface | blur | lens height | lens amount | Source |
|---|---|---|---|---|
| `Modifier.glass` default | 8 dp | 16 dp | 24 dp | `ui/glass/Surfaces.kt:43-45` |
| `GlassCard` default | 8 dp | 16 dp | 24 dp | `Surfaces.kt:104`, passes to `glass` `Surfaces.kt:113` |
| Glass controls (pill, chip, circle) | 2 dp | 12 dp | 24 dp | `ui/glass/Buttons.kt:123-124`, `236`, `275`, `387` |
| `glassBar` | 2 dp | 12 dp | 24 dp | `Buttons.kt:194`, `209-210` |
| `GlassTabs` container | 4 dp | 24 dp | 24 dp | `ui/glass/Tabs.kt:179` |
| `GlassDialog` / `GlassSheet` | 16 dp | 16 dp | 24 dp | `ui/glass/Overlays.kt:141`, `261` |
| `MenuCard` | 16 dp (× MenuFrost 1.5) | 16 × 0 | 24 × 0 | `Overlays.kt:348-349` |
| `GlassToast` | 12 dp | 12 dp | 24 dp | `Overlays.kt:534` |
| `GlassLoader` | 12 dp | 16 dp | 24 dp | `ui/glass/Loader.kt:42` |
| `PdfSheet` | 18 dp | 16 dp | 24 dp | `ui/Components.kt:254` |
| `HintToast` | 12 dp | 16 dp | 24 dp | `ui/Components.kt:461` |

## Tint (wash) scaling

`Color.glassTint(style)`: if `style.tint == 1` the colour is unchanged; else its alpha becomes
`(alpha × style.tint).coerceIn(0, 1)` (`ui/glass/Style.kt:195-196`). Every wash a glass surface paints
goes through this (e.g. `Surfaces.kt:90`, `Buttons.kt:141-143`, `Tabs.kt:186`).

## Specular rim (highlight)

`glassHighlight(style, base = Highlight.Default)`: `null` (no rim) when `style.highlight <= 0`, else
`base.copy(alpha = style.highlight.coerceIn(0, 1))` (`ui/glass/Style.kt:223-224`). `Highlight.Default` is a
0.5 dp stroke, blur radius 0.25 dp, colour white α0.5, blend Plus, light angle 45°, falloff 1
(`android/backdrop/.../highlight/Highlight.kt:15-26`, `.../highlight/HighlightStyle.kt:54-60`). Drawing
detail in `backdrops.md`.

## Pre-Android-12 fallback (`legacyFrost`)

Below Android 12 there is no RenderEffect, so no blur, lens or colour (`ui/glass/Style.kt:205-206`).
`DrawScope.legacyFrost(style, dark)` then draws a rect of the theme's surface colour over the backdrop,
alpha `(0.30 + 0.22 × style.blur).coerceIn(0, 0.85)` (`Style.kt:217-220`). Ground colour
`frostGround(dark)`: dark `#12132B`, light `#F5F7FB` (`Style.kt:209`). On Android 12+ it draws nothing.

| Preset | legacy frost alpha |
|---|---|
| Default (blur 1) | 0.52 |
| Frosted (2.4) | 0.828 |
| Crystal (0.3) | 0.366 |
| Lite (0) | 0.30 |

## Screen-level wash: `LocalGlassSurface`

`LocalGlassSurface` (static composition local, default `Color.Unspecified`) is a wash glass controls
wear when their caller gives none (`ui/glass/Style.kt:198-203`). The document viewers provide the theme's
`clear.glass` (light: white α0.26; dark: `#C9D2FF` α0.11, see `theme.md`) so bars and buttons over pages
follow the tint preset (`ui/ClearApp.kt:311-314`). Elsewhere it is unspecified: glass stays natural.

## Adaptive luminance overrides

When Settings ▸ Liquid glass ▸ "Adaptive luminance" (`gm_adaptive`) is on, `GlassStyle.adaptiveBase`
is used: the style with `blur = 1, saturation = 1.5, brightness = 0, tint = 1` (lens and rim kept)
(`ui/glass/AdaptiveGlass.kt:192-197`). The Settings preset tiles do nothing while adaptive is on
(`ui/desk/GlassMotionSettings.kt:119`). Full detail in `adaptive-ink.md`.

## Settings sliders (where the user tunes it)

`ui/desk/GlassMotionSettings.kt:124-132`

| Row (string id → English) | Field | Range | Accent |
|---|---|---|---|
| `gm_blur` → "Frost" | blur | 0..3 | Candy.Sky |
| `gm_lens_height` → "Lens depth" | refractionHeight | 0..2.5 | Candy.Grape |
| `gm_lens_amount` → "Lens strength" | refractionAmount | 0..2.5 | Candy.Grape |
| `gm_tint` → "Tint" | tint | 0..2.5 | Candy.Mint |
| `gm_saturation` → "Colour" | saturation | 0.5..2.5 | Candy.Bubblegum |
| `gm_brightness` → "Brightness" | brightness | −0.3..0.3 | Candy.Lemon |
| `gm_highlight` → "Rim light" | highlight | 0..2 | Candy.Tangerine |
| `gm_depth` → "Depth" (toggle) | depthEffect | on/off | Candy.Sky |
| `gm_chromatic` → "Prism edge" (toggle) | chromaticAberration | on/off | Candy.Grape |

## Persistence

SharedPreferences file `"glass"` (`ui/glass/Style.kt:64`). Keys: `blur`, `refractionHeight`,
`refractionAmount`, `depthEffect`, `chromaticAberration`, `saturation`, `brightness`, `tint`, `highlight`
(written `Style.kt:154-167`, read `Style.kt:124-137`), `crystal_default_v1` (`Style.kt:140-142`),
`haptics` (`Style.kt:145`, `169-172`), `adaptive` (`Style.kt:119-122`, `146`), `wallpaper`
(`Style.kt:73-76`, `147`). `GlassSettings.load` also loads `MotionSettings` and `AppFont`
(`Style.kt:150-151`). It is called from `MainActivity.kt:91`, `preview/QuickPreviewActivity.kt:79`,
`widget/WidgetPickActivity.kt:99` and the widgets (`widget/ArtefactWidgets.kt:349` and others).

## Where used

Every glass component reads `GlassSettings.style`: surfaces (`surfaces.md`), buttons (`glass-button.md`),
tabs, menus, sheets, toasts, loader, morph. Exceptions: the slider/toggle thumbs always use
`GlassStyle.Default` (`ui/glass/Controls.kt:59-66`); `MenuCard` uses `MenuFrost`/`MenuFrostDark`.

## Rust port notes

rust-glass already has `GlassStyle` with `DEFAULT`, `FROSTED`, `CRYSTAL`, `LITE` and `PRESETS`
(`D:\glass\rust-glass\crates\rust-glass\src\material.rs:401-467`) and `GlassStyle::apply(&Material)`.
Check its numbers against the table above. Missing in rust-glass as far as the module list shows:
`MenuFrost`/`MenuFrostDark` as named presets, the one-time Crystal default migration, the legacy frost
(not needed on wgpu), and the `LocalGlassSurface` screen wash concept (needs a context value).
