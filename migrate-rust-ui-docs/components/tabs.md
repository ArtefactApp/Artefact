# Glass tabs (the dock and the segmented controls)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

`GlassTabs` is a glass capsule of choices with a jelly blob over the chosen one. Drag the blob or tap a
choice. The blob is a lens; under it the choices are drawn in the chosen tab's candy. "The dock and the
segmented controls are both this" (`ui/glass/Tabs.kt:78-82`).

## API

`data class GlassTab(label: String, icon: ImageVector? = null, accent: Color)` (`ui/glass/Tabs.kt:75-76`).

`GlassTabs(tabs, selected, onSelect, modifier = Modifier, height = 64.dp, textStyle = ClearType.Label)`
(`ui/glass/Tabs.kt:83-91`).

| Param | Meaning |
|---|---|
| `tabs` | The choices |
| `selected` | Index chosen by the caller |
| `onSelect(i)` | Called only for changes made in the control (tap/drag) |
| `height` | Capsule height (blob = height − 8 dp) |
| `textStyle` | Label style; default `ClearType.Label` (13 sp Medium, 18 sp line) |

## Anatomy (three stacked layers inside a `BoxWithConstraints`)

Let `W` = width, `count` = tabs, `tabWidth = (W − 8dp) / count` (`Tabs.kt:105`), `inner = height − 8dp`
(`Tabs.kt:97`).

### Layer 1 — the visible capsule (`Tabs.kt:172-193`)

- `drawBackdrop(Capsule)`: effects `glassEffects(style, 4dp, 24dp, 24dp)`; rim `glassHighlight(style)`; surface
  `clear.glass.glassTint(style)` (light white α0.26, dark `#C9D2FF` α0.11); no shadow.
- `layerBlock`: scale `lerp(1, 1 + 16dp/width, drag.pressProgress)` — the whole capsule swells ~16 dp wider
  while the blob is held (`Tabs.kt:181-185`).
- `translationX = panelOffset`: the capsule shifts up to ±4 dp following a drag,
  `4dp × sign(f) × EaseOut(|f|)` with `f = dragOffset / W` (`Tabs.kt:106-112`, `174`).
- Touch light of an `InteractiveHighlight` whose light position follows the blob centre, not the finger
  (`Tabs.kt:143-150`, `188`).
- Height `height`, full width, padding 4 dp; cells in a `Row`.

### Cells (`Tabs.kt:153-170`)

Each `Column(weight 1, fillMaxHeight)`, centred:
- Icon (if any): tint `clear.ink`, size 24 dp if the label is empty, else 22 dp.
- 3 dp gap if icon and label.
- Label (if not empty): `textStyle`, `clear.ink`, one line, ellipsis.
- Scale `lerp(1, 1.18, drag.pressProgress)` — every cell grows 18 % while the blob is held (`Tabs.kt:151`, `160`).
- Untinted layer only: `clickable(role = Role.Tab, no indication) { current = i }` and semantics
  `selected = (i == current)`, `contentDescription = label`, `role = Tab` (`Tabs.kt:158-159`).

### Layer 2 — the tinted copy (recorded, not shown) (`Tabs.kt:195-221`)

The same cells at alpha 0 (`.alpha(0f)`), recorded into `tabsLayer`, with a colour filter tint of the
animated `accent` (the selected tab's `accent`, `animateColorAsState(GlassMotion.settle())`, `Tabs.kt:98`).
Its own backdrop: `vibrancy()`, `blur(8dp × style.blur)`, `lens(24dp × press × refrH, 24dp × press × refrA)`,
rim `Highlight.Default` α `press × style.highlight`, surface `clear.glass` (untinted). Height `inner`,
horizontal padding 4 dp. Semantics cleared. This is what the blob's lens reveals: under the blob the icons
and labels appear in the accent colour.

### Layer 3 — the blob (`Tabs.kt:223-261`)

- Size: `fillMaxWidth(1/count)` inside 4 dp horizontal padding, height `inner`.
- Position: `translationX = drag.value × tabWidth + panelOffset` (LTR); RTL mirrored (`Tabs.kt:226-228`).
- `drawBackdrop` over `combined(LocalBackdrop, tabsLayer)`, shape `Capsule`:
  - effects: `lens(10dp × press × refrH, 14dp × press × refrA, chromaticAberration = true)` — no lens at rest,
    a prismatic lens while held (`Tabs.kt:234-238`).
  - rim: `Highlight.Default` with α `press × style.highlight` (none at rest).
  - inner shadow: `InnerShadow(radius = 8dp × press, alpha = press)` (default colour black α0.15, offset
    (0, radius)) (`Tabs.kt:241-244`).
  - layerBlock: `scaleX = drag.scaleX / (1 − clamp(v × 0.75, ±0.2))`, `scaleY = drag.scaleY × (1 − clamp(v ×
    0.25, ±0.2))` with `v = drag.velocity / 10` — stretches along travel (`Tabs.kt:245-251`).
  - surface at rest (fades out as pressed): light white α0.14 / dark white α0.08, then `accent` at light α0.12 /
    dark α0.20, both × `(1 − press)`; plus white α`0.04 × press` (`Tabs.kt:252-257`).

## Drag physics

`DampedDragAnimation(scope, selected, 0..count−1, threshold 0.001, initialScale 1, pressedScale 78/56 ≈
1.393)` (`Tabs.kt:116-131`) — the blob grows ~39 % while held (springs in `press-effect.md`).

- Drag: value += `dx / tabWidth` (sign flipped in RTL), clamped; `dragOffset += dx` (`Tabs.kt:126-129`).
- Release: target = round(value) clamped; `current = target`; `animateToValue(target)`; `dragOffset → 0` on
  `spring(1, 300, 0.5)` (`Tabs.kt:120-125`).
- Tap on a cell: `current = i` (`Tabs.kt:158`).
- On `current` change: if the blob isn't heading there, `animateToValue(i)` (blob lifts, glides, drops);
  if `i != selected`, play `Feel.Tick` and call `onSelect(i)` (`Tabs.kt:134-142`).
- External `selected` change: `current = selected` (no haptic, no callback) (`Tabs.kt:132-133`).
- Gesture modifiers on the blob: highlight gesture (light) and drag (`Tabs.kt:229-230`).

## Haptics

`Feel.Tick` on every user-made selection change (`Tabs.kt:138`).

## Accessibility

Each cell: `Role.Tab`, `selected`, `contentDescription = label` (`Tabs.kt:159`). The tinted copy is hidden
from semantics (`Tabs.kt:198`). Icon-only tabs need a non-empty label for a11y but then show it; there is no
separate a11y label parameter.

## Where used

`ui/ClearApp.kt` (the dock), `ui/desk/FilesScreen.kt`, `ui/desk/SettingsScreen.kt`,
`ui/desk/GlassMotionSettings.kt`, `ui/sheets/SheetViewer.kt`, `ui/viewer/ViewerSheets.kt`.

## Rust port notes

rust-glass `widgets/tab_bar.rs` (floating tab bar), `widgets/segmented.rs`, `widgets/thumb.rs` ("opaque knob
that lifts into a clear lens and changes shape with acceleration"), `material.rs` `BLOB` / `BLOB_LABELS`
materials. Port details to check: the hidden accent-tinted copy revealed only through the blob's lens; the
capsule swell (+16 dp) and ±4 dp drag offset; cells growing 18 % while held; blob pressed scale 78/56;
velocity stretch `/ (1 − 0.075·v)` and `× (1 − 0.025·v)` clamped ±0.2; inner shadow scaling with press; Tick
haptic only for user changes.
