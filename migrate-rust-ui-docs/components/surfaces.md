# Surfaces: glass, glass card, glass host, wash panels, glass icon

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.
See `glass-styles.md` for the effect stack and `backdrops.md` for how `drawBackdrop` paints.

## `Modifier.glass` — a still glass surface

`ui/glass/Surfaces.kt:35-93`. Bars, the dock body, panels, sheets. "No shadow, ever" (`Surfaces.kt:35-37`).

| Param | Default | Meaning |
|---|---|---|
| `shape` | required | Outline (also the lens' SDF) |
| `wash` | `clear.glass` (light white α0.26, dark `#C9D2FF` α0.11) | Colour over the backdrop, × user tint |
| `blur` | 8 dp | Designed blur |
| `lensHeight` | 16 dp | Designed refraction height |
| `lensAmount` | 24 dp | Designed refraction amount |
| `styleOverride` | null | A fixed style instead of the user's |
| `luminance` | null | A `GlassLuminance` reading (adaptive glass, see `adaptive-ink.md`) |

Three paths, picked in order:

1. **`luminance != null`** (`Surfaces.kt:53-64`): effects `adaptiveGlassEffects(style, luminance.value, …)`;
   rim `glassHighlight(style)`; `onDrawBackdrop = luminance.recorder` (samples what is behind);
   surface: `legacyFrost`, then `adaptiveWash(luminance.value).glassTint(style)` (the `wash` parameter is
   ignored).
2. **Adaptive luminance setting on, no `styleOverride`** (`Surfaces.kt:65-81`): uses
   `rememberSurroundLuminance()`; style = `style.adaptiveBase`; effects `adaptiveGlassEffects(base,
   around.value, …)`; surface: `legacyFrost(base)`, then `wash` **untinted** (the text on it keeps theme ink).
3. **Normal** (`Surfaces.kt:82-92`): effects `glassEffects(style, blur, lensHeight, lensAmount)`; rim
   `glassHighlight(style)`; surface: `legacyFrost(style)`, then `wash.glassTint(style)` if specified.

Layers, back to front: backdrop (colour → blur → lens) → legacy frost (pre-12 only) → wash rect →
content → rim highlight. No shadow.

## `GlassCard` — a glass card whose children refract the card

`ui/glass/Surfaces.kt:95-116`.

| Param | Default |
|---|---|
| `modifier` | Modifier |
| `shape` | `RoundedRectangle(28.dp)` (circular corners) |
| `wash` | `clear.glass` |
| `blur` | 8 dp |
| `styleOverride` | null |
| `luminance` | null |
| `content` | `ColumnScope` |

Structure: a `Box(modifier)` holding (a) a match-parent box that records itself into a new layer and
wears `.glass(shape, wash, blur, styleOverride, luminance)`, and (b) a `Column(content)` with
`LocalBackdrop = combined(below, cardLayer)` (`Surfaces.kt:109-115`). So a glass button inside a card
bends the card's frost, not a hole to the wallpaper. Used by `GlassDialog`, `GlassSheet`, `MenuCard`,
`PdfSheet`, Settings and Read Aloud (`ui/glass/Overlays.kt:127`, `220`, `343`; `ui/Components.kt:242`;
`ui/desk/SettingsScreen.kt`, `ui/desk/GlassMotionSettings.kt`, `ui/viewer/ReadAloud.kt`).

## `GlassHost` — a painted surface glass can sit on

`ui/glass/Surfaces.kt:118-139`. `paint` is drawn as a sibling layer under `content`, so a `GlassChip` on
a desk card refracts the card's colour.

| Param | Default | Meaning |
|---|---|---|
| `paint` | required | The painted background (`BoxScope`) |
| `opaque` | false | If true, children sample only the paint layer (nothing to re-blur when the host scrolls) |
| `content` | required | Glass children |

Used by desk cards (`ui/home/Cards.kt`), onboarding (`ui/onboarding/Onboarding.kt`), tool screens
(`ui/ToolScreens.kt`) and `AuroraScreen`.

## `AuroraScreen(mood = AuroraMoods.Tools, content)`

`ui/glass/Pages.kt:22-29`. A full-screen `GlassHost` whose paint is `Aurora(mood)`. Used for screens of
their own (Comment list, Digital sign, Fill & Sign, Pages: `ui/viewer/CommentList.kt`,
`ui/viewer/DigitalSign.kt`, `ui/viewer/FillSign.kt`, `ui/viewer/PagesScreen.kt`).

## `Modifier.wash` — glass look without a backdrop pass

`ui/glass/Surfaces.kt:141-154`. For panels inside scrolling lists: re-blurring every panel per scrolled
frame is costly and over the aurora a blur changes little (`Surfaces.kt:141-145`).

| Param | Default |
|---|---|
| `shape` | `RoundedRectangle(28.dp)` |
| `tint` | `clear.glass` |

Layers: `clip(shape)` → `background(tint.glassTint(style))` → 1 dp border with a vertical gradient
from `rimTop` to `rimBottom`:

| | Light | Dark |
|---|---|---|
| rimTop | white α0.70 | white α0.16 |
| rimBottom | white α0.18 | white α0.03 |

(`Surfaces.kt:148-153`.)

- `washPanel()` = `Modifier.wash(RoundedRectangle(20.dp))` — a file card or row group
  (`Surfaces.kt:156-158`). Used in `ui/ToolScreens.kt`, `ui/viewer/PagesScreen.kt`.
- `WashPanel(modifier, shape = RoundedRectangle(28.dp), content)` = a `Column` with `.wash(shape)`
  (`Surfaces.kt:160-164`). Used in `ui/desk/FilesScreen.kt`, `ui/desk/SettingsScreen.kt`,
  `ui/ToolScreens.kt`.

## `GlassPanel`

`GlassPanel(modifier, shape = RoundedRectangle(28.dp), wash = clear.glass, content)` = a `Column` with
`.glass(shape, wash)` (`ui/glass/Surfaces.kt:166-170`). Not referenced outside `ui/glass/` (grep found no
call sites).

## `GlassIcon` — an icon in the ink of its glass

`ui/glass/Surfaces.kt:202-211`. `Icon(icon, contentDescription, modifier, tint = ink)` where ink is, in
order: the explicit `tint` if specified; else `LocalGlassInk` if specified; else `clear.ink`. Used
everywhere a glyph sits on glass (24 files, e.g. `ui/viewer/ViewerBars.kt`, `ui/home/CreateDock.kt`).

## Accessibility

Surfaces carry no semantics of their own. `GlassIcon` passes `contentDescription` through
(`Surfaces.kt:204`, `210`).

## Rust port notes

- `glass` / `GlassCard` / `GlassPanel` → rust-glass `widgets/panel.rs` (`Panel`) with a `Material` from
  `material.rs`; children that refract the card require the card to be a sampled layer (rust-glass
  `Glass::group` / layered sampling).
- `wash` / `WashPanel` → a plain painted rounded rect with a 1 dp vertical-gradient border; rust-glass
  `paint.rs` can draw it; no named widget exists for it (MISSING as a named helper).
- `GlassHost` (glass over a painted card) → needs a layer that records the paint for children to sample.
