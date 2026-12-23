# Glass radio and glass tick (selection marks)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

## `GlassRadio`

`ui/glass/Pages.kt:57-69`. "A ring that springs into a candy disc with a white dot when chosen."

| Param | Default |
|---|---|
| `selected` | required |
| `onClick` | required |
| `modifier` | Modifier |
| `accent` | `Candy.Sky` `#0A84FF` |

- `on` = `animateFloatAsState(selected ? 1 : 0, GlassMotion.morph())` — `spring(damping(0.58),
  stiffness(420), 0.0005)`, so it overshoots a little (`Pages.kt:61`; `ui/glass/Motion.kt:209-210`).
- Touch target 36 dp box, `pressable(onClick, pressedScale = 0.85, role = Role.RadioButton)` (flat press,
  `Feel.Tap`) (`Pages.kt:62`).
- Layers (centred):
  1. Ring 24 dp, 2 dp border, `clear.ink` α`0.4 × (1 − on)` (fades as it fills) (`Pages.kt:63`).
  2. Disc 24 dp, scaled by `max(on, 0)`, circle clip, `accent` fill (`Pages.kt:64-65`).
  3. White dot 9 dp inside the disc (`Pages.kt:67`).
- Accessibility: role RadioButton (no `selected` state is set in semantics; unclear whether callers add it).
- Used in `ui/ToolScreens.kt`, `ui/viewer/Forms.kt`, `ui/viewer/PagesScreen.kt`.

## `GlassTick`

`ui/glass/Pages.kt:71-85`. "A round tick for picking things (pages, files): a faint ring, springing into a
mint disc with a check." Display only: **no click handler** (the caller makes the row/tile clickable).

| Param | Default |
|---|---|
| `selected` | required |
| `modifier` | Modifier |
| `accent` | `Candy.Mint` `#00BFB3` |

- `on` animated on `GlassMotion.morph()` (`Pages.kt:75`).
- Box 24 dp (`Pages.kt:76`). Layers:
  1. Base 22 dp circle: white α0.55 fill, 2 dp border `clear.ink` α0.35 (always shown) (`Pages.kt:77`).
  2. Disc 22 dp scaled by `max(on, 0)`, `accent` fill (`Pages.kt:78-79`).
  3. `LucideIcons.Check` (Material Rounded `Check`) 14 dp, white (`Pages.kt:82`).
- No semantics.
- Used in `ui/viewer/PagesScreen.kt`.

## Rust port notes

rust-glass `widgets/checkbox.rs` has `Checkbox` and `Radio`. Port the exact look (ring fading as the disc
scales in on the morph spring, 9 dp dot; tick base white α0.55 with ink α0.35 ring, 14 dp check) and add the
selected state to accessibility.
