# Toasts: GlassToast and HintToast

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

## `GlassToast`

`ui/glass/Overlays.kt:511-546`. A glass capsule that rises in above the dock, with an optional candy action.
It always reads what is behind it and takes light glass + dark ink or dark glass + white ink, whatever the
theme and the Adaptive setting (a theme frost over a black page came out a grey slab) (`Overlays.kt:514-517`).

| Param | Default |
|---|---|
| `text` | required |
| `action` | required (nullable): action button text |
| `onAction` | required |
| `modifier` | Modifier (placement is the caller's) |

### Anatomy (`Overlays.kt:526-545`)

- Row, `widthIn(max = 520.dp)`, vertically centred.
- Glass: `.glass(Capsule, wash = clear.frost, blur = 12.dp, lensHeight = 12.dp, lensAmount = 24.dp,
  luminance = rememberGlassLuminance(enabled = true))` — the luminance path means the wash is the adaptive
  milk/smoke (`adaptiveWash`), not `clear.frost` (see `surfaces.md` path 1, `adaptive-ink.md`). Lens = the
  buttons' own 12/24 dp.
- Padding: start 20 dp, end 6 dp with an action (20 dp without), top/bottom 6 dp.
- Text: `ClearType.Label` (13 sp Medium, 18 sp line), colour `adaptiveInk` (dark `#15171C` over light, white
  over dark, 220 ms colour glide), up to 3 lines, vertical padding 8 dp, `weight(1, fill = false)`.
- Action (if any): 10 dp gap, then `GlassPill(tint = Candy.Sky, height = 38.dp, horizontalPadding = 14.dp)`
  with `ClearType.Label` white text; tap → `onAction` with `Feel.Tap`.

### Motion

`appear` 0→1 on `GlassMotion.morph()` = `spring(damping(0.58), stiffness(420), 0.0005)` when first composed
(`Overlays.kt:522-523`). `floatingLayer`: `translationY = (1 − appear) × 24dp`, `alpha = appear` (clamped)
(`Overlays.kt:528-532`). No exit animation inside the component.

### How the app shows it (`ui/ClearApp.kt`)

- One toast at a time, `toast: Message?` (`ui/ClearApp.kt:141`). Shown for 6 000 ms if it has an action,
  else 3 200 ms; then removed, then a 220 ms gap before the next (`ui/ClearApp.kt:145-148`).
- Removed instantly (no exit animation) when the time is up or the action is tapped (action runs, then
  `toast = null`) (`ui/ClearApp.kt:281`). `key(m)` restarts the entrance per message.
- Placement: bottom centre, `navigationBarsPadding()`, padding start/end 16 dp, bottom 100 dp on the desk
  (above the dock), 92 dp over a document (above the viewer's bottom bar), else 20 dp
  (`ui/ClearApp.kt:276-282`).

### Accessibility

No live-region semantics are set (`Overlays.kt:519-546`), so TalkBack does not announce it automatically.

Used in `ui/ClearApp.kt` and `preview/QuickPreview.kt`.

## `HintToast`

`ui/Components.kt:446-464`. A hint over the page ("Drag across the text to highlight it"): a frosted glass
capsule that fades in. Extension on `BoxScope`.

| Param | Default |
|---|---|
| `text` | required (nullable): null hides it |
| `modifier` | Modifier |
| `alignment` | `Alignment.Center` |
| `corner` | 4 dp (declared, not read in the body, `Components.kt:448-463`) |

- Visible while `text != null`; keeps the last text while animating out (`Components.kt:455-456`).
- Enter: `fadeIn(Fluid.quick())` (260 ms, user curve) + `scaleIn(GlassMotion.morph(), initialScale = 0.88)`.
  Exit: `fadeOut(Fluid.dismiss())` (260 ms) + `scaleOut(Fluid.dismiss(), targetScale = 0.96)`
  (`Components.kt:449-454`).
- Text `ClearType.Label` in `clear.ink`; outer padding 24 dp horizontal; glass `.glass(Capsule, clear.frost,
  blur = 12.dp)` (lens 16/24 default, normal path: frost × user tint); inner padding 18 dp × 11 dp
  (`Components.kt:457-462`).
- Not adaptive: ink is always the theme's.
- Used in `ui/viewer/ReadingMode.kt`, `ui/viewer/ViewerScreen.kt`.

## Rust port notes

rust-glass `widgets/toast.rs` says "Toasts: short messages at the top of the window" — the Kotlin
`GlassToast` sits above the dock at the bottom (caller places it) and rises 24 dp. Port the placement,
max width 520 dp, adaptive luminance ink/wash (always on), the inline Sky action pill, and the morph
spring entrance. `HintToast` is a centred, theme-ink capsule with fade+scale. Consider adding an a11y
announcement, which the Kotlin app lacks.
