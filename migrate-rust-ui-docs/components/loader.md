# Glass loader

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

"The one loader: Material 3 Expressive's morphing indicator (its shapes turn into one another) inside a
glass circle that grows in. Every wait in the app shows this." (`ui/glass/Loader.kt:24-27`)

## API

`GlassLoader(modifier = Modifier, size = 64.dp, color = Candy.Sky, label = null)` (`ui/glass/Loader.kt:28-30`).

| Param | Default | Meaning |
|---|---|---|
| `modifier` | Modifier | placement |
| `size` | 64 dp | circle diameter |
| `color` | `Candy.Sky` `#0A84FF` | indicator colour |
| `label` | null | a11y content description |

## Anatomy (`Loader.kt:33-47`)

1. Transform: scale `0.8 + 0.2 × appear`, alpha `appear` (clamped).
2. Glass circle: `.glass(CircleShape, clear.frost, blur = 12.dp)` (lens 16/24 dp default; frost light
   `#F3F6FC` α0.82, dark `#1A1B3C` α0.90, × user tint).
3. Centred `LoadingIndicator` (Material 3 Expressive, `androidx.compose.material3`) at `size × 0.78`
   (≈ 50 dp), colour `color`, polygons `LoadingIndicatorDefaults.IndeterminateIndicatorPolygons`
   (`Loader.kt:46`). The indicator morphs through Material's rounded polygon shapes indefinitely; its timing
   is the library's (not set here).

## Motion

`appear` 0→1 on `Fluid.quick()` = `tween(260 ms × duration, user curve)` when first composed
(`Loader.kt:31-32`; `ui/glass/Motion.kt:167-168`). No exit animation.

## Accessibility

`contentDescription = label` if given (`Loader.kt:43`). No progress semantics.

## Where used

`preview/QuickPreview.kt`, `ui/ClearApp.kt`, `ui/sheets/SheetViewer.kt`, `ui/ToolScreens.kt`.

## Rust port notes

rust-glass `widgets/progress.rs` has a spinner, not the M3 Expressive morphing polygon indicator. MISSING:
a shape-morphing loader (rounded polygons cycling, as Material 3 Expressive's `LoadingIndicator` with
`IndeterminateIndicatorPolygons`; the exact shape list and timing live in the Material library, not in this
repo, so read them from the library source when porting) inside a frosted glass circle with a 0.8→1 grow-in.
