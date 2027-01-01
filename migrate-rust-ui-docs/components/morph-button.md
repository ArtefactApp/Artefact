# Morph button (a round glass button that becomes its own menu)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. The Android 13+ liquid
version of the surface is in `liquid-morph-menu.md`; this file covers the button, the anchor registry,
the routing, the menu rows and the pre-Android-13 rectangle morph.

Owner preference (project memory): keep the drip/jelly morph; an Apple-style rebuild was rejected.

## Anatomy

1. A `GlassCircle` in the layout (the button).
2. On tap, a `MorphButtonSurface` in the overlay portal that starts exactly as that circle and grows into
   a menu. While the surface is up the real circle is hidden (alpha 0 and not drawn), so there is never a
   button and a menu at once (`ui/glass/MorphButton.kt:74-80`).
3. Dismissed, the menu flows back into the circle; then the circle reappears and the surface is removed.

## `MorphButton`

`ui/glass/MorphButton.kt:81-104`.

| Param | Default | Meaning |
|---|---|---|
| `items` | required | `List<GlassMenuItem>` |
| `label` | required | a11y label of the circle |
| `modifier` | Modifier | |
| `size` | `HeaderButtonSize` 40 dp | circle size |
| `menuWidth` | 236 dp | open menu width |
| `enabled` | true | false: tap does nothing |
| `surface` | Unspecified | wash over the circle's glass |
| `icon` | required | the glyph |

State: `open` (menu wanted), `up` (surface composed), `anchor` (circle bounds in window)
(`MorphButton.kt:93-95`). Tap: if `enabled && !up` → `open = up = true` (`:97`). The circle's layer alpha is
0 while `up` (`:98`). `onDismiss` sets `open = false`; `onGone` sets `up = false` (`:103`).

`GlassMenuItem(label: String, icon: ImageVector? = null, destructive: Boolean = false, onClick)`
(`ui/glass/Overlays.kt:315-316`).

## `MorphButtonSurface`

Two overloads.

- Items overload (`MorphButton.kt:106-123`): `anchor, open, onDismiss, onGone, items, menuWidth = 236.dp,
  maxHeight = 480.dp, icon = null` → lays out one `MorphMenuRow` per item.
- Body overload (`MorphButton.kt:125-159`): `anchor, open, onDismiss, onGone, menuWidth = 236.dp,
  maxHeight = 480.dp, icon = null, ghost = false, body: ColumnScope.(shut, choose) -> Unit`. `body` lays out
  any rows; `choose(action)` closes the menu and runs `action` once the glass is back in the button;
  anything else (a star flipping in place) the body does itself.
- `ghost = true`: no real button sits at the anchor (a menu a long press opened): the glass folds back into
  a drop there that melts away (fade 110 ms) (`MorphButton.kt:128-129`; `ui/glass/LiquidMorph.kt:240-241`).
- Glyph: the `icon` given, else the glyph the `GlassCircle` registered at that anchor, else nothing
  (`MorphButton.kt:152`).
- `gone` clears `MorphAnchors.active` if it is this anchor, then calls `onGone` (`MorphButton.kt:148-151`).
- Routing: Android 13+ → `LiquidMorphSurface`; older → `RectMorphSurface` (`MorphButton.kt:153-158`).

## Who opens one

- `MorphButton` directly: `ui/home/DeskPages.kt`, `ui/viewer/ViewerBars.kt`, `ui/viewer/ViewerScreen.kt`,
  `ui/viewer/ViewerSheets.kt`.
- `GlassMenu(anchor, …)` when the anchor looks like a round glass button: `isMorphAnchor` = both sides in
  24..72 dp and `|w − h| ≤ 0.2·w` (`MorphButton.kt:161-166`; `ui/glass/Overlays.kt:357-363`). So any
  `GlassMenu` opened from a `GlassCircle` becomes a morph automatically.

## `MorphAnchors` (global registry)

`ui/glass/MorphButton.kt:168-205`. Keyed by the anchor rect's left/top divided by 4 px
(`MorphButton.kt:176`).

| Member | Purpose |
|---|---|
| `active: Rect?` (state) | The button currently being a menu (hidden) |
| `register(r, glyph)` / `unregister(r)` | Each `GlassCircle` leaves its glyph (`ui/glass/Buttons.kt:371-379`) |
| `shownAt(r)` | Called when the morph's glass is laid out over the button; from the next frame the button steps aside (avoids a blank frame) (`MorphButton.kt:182-183`) |
| `glyphAt(r)` | The glyph for the morph to draw while it is still the circle |
| `setTint/tintAt` | The button's candy tint (a blue Done), kept at both ends of the morph |
| `setSurround/surroundAt` | The button's adaptive reading, so the morph wears the same glass at the button end |
| `hides(r)` | True if `active` is within 3 px of `r` in left, top and width (`MorphButton.kt:200-204`) |

## Menu rows: `MorphMenuRow`

`ui/glass/MorphButton.kt:398-416`. Same look as `GlassMenu` rows.

- `Row(fillMaxWidth).pressable(...)` (flat press 0.97, `Feel.Tap`) with padding 16 dp horizontal, 11 dp
  vertical; centred vertically.
- Label: `ClearType.BodyStrong` (15 sp / 22 sp line, SemiBold), colour `Candy.Tomato` `#FF5B4F` if
  destructive else `LocalGlassInk` (the morph's adaptive ink); one line, ellipsis; weight 1.
- Trailing icon (if any): 19 dp, tint tomato if destructive else ink α0.65.
- Tap: once only, and not while shutting → `close()` which records the action and dismisses; the action
  runs after the fold (`MorphButton.kt:404-409`).
- The rows sit in `Column(heightIn(max = maxHeight).verticalScroll)` with a 6 dp spacer above and below
  (`MorphButton.kt:349-353`; `ui/glass/LiquidMorph.kt:487-491`).

## `RectMorphSurface` (Android 12 and older)

`ui/glass/MorphButton.kt:207-396`. One rounded rectangle growing out of the button, in three gated
movements.

### Motion

| Phase | Animatable | Spring (designed, scaled by Settings ▸ Motion) | Starts when | Source |
|---|---|---|---|---|
| drop (open) | `drop` 0→1 | `spring(max(damping(0.62), 0.3), stiffness(318), 0.0005)` | at once | `MorphButton.kt:254` |
| spread | `wide` 0→1 | `spring(max(damping(0.58), 0.3), stiffness(272), 0.0005)` | `drop ≥ 0.45` | `:255-258` |
| pour | `tall` 0→1 | `spring(max(damping(0.6), 0.3), stiffness(181), 0.0005)` | `wide ≥ 0.45` | `:259-262` |
| drain (close) | `tall` →0 | `spring(1, stiffness(469), 0.0005)` | at once | `:271` |
| draw in | `wide` →0 | `spring(1, stiffness(393), 0.0005)` | `tall ≤ 0.4` | `:272-275` |
| rise back | `drop` →0 | `spring(1, stiffness(423), 0.0005)` | `tall ≤ 0.05 && wide ≤ 0.4` | `:276-279` |

- If the button's glyph is no longer registered (its screen left), closing just fades out in 150 ms
  instead of folding (`MorphButton.kt:264-268`).
- After the close: (ghost → fade 110 ms), `gone()`, `presence.done()`, then the chosen action
  (`MorphButton.kt:281-284`).

### Geometry

- `peekPx` = 1 cm on this screen = `ydpi / 2.54` (`MorphButton.kt:287-288`).
- Width `lerp(button.w, menuWidth, min(wide, 1.05))` (`MorphButton.kt:301`, `430`).
- Height `morphHeight(button.h, menuH, peek, drop, tall)`: `first = min(peek, menuH − button.h)`, `rest =
  menuH − button.h − first`, `h = button.h + first·min(drop, 1.15) + rest·min(tall, 1.12)`
  (`MorphButton.kt:418-427`, `431`).
- Corner radius: `min(min(w,h)/2, lerp(min(button)/2, 24dp, grown))` where `grown` is how far the height
  has grown (`MorphButton.kt:303-305`, `68-69`). Circle → capsule → menu is one continuous curve.
- Position: opens from the button's corner. `fromRight` if the button centre is right of screen centre;
  `fromBelow` if `button.top + menuH` fits above the bottom bar minus a 12 dp margin. End rect is clamped
  inside system bars + 12 dp. The height grows away from the button edge (`MorphButton.kt:359-394`).

### Drawing

- A full-screen click catcher behind (tap outside dismisses) (`MorphButton.kt:290`).
- The glass: `.glass(shape, wash = Transparent, blur = lerp(2, 14, tall) dp, lensHeight = (12 + 7·flow) dp,
  lensAmount = (24 + 18·flow) dp, luminance = rememberGlassLuminance(enabled = true))` then `clip(shape)`
  (`MorphButton.kt:316-329`). `flow = sin(π·tall) + 0.6·sin(π·wide) + 0.4·sin(π·drop)` — the lens bends more
  while moving (`:306-309`). Wash comes from the luminance reading (`adaptiveWash`), so ink is dark over light
  and white over dark (`:318-321`).
- Inside: the glyph at the button's corner, alpha `1 − drop/0.5` (`:331-338`); the rows pinned to the
  corner at full menu width, alpha `(tall − 0.25)/0.5` (`:339-354`).
- `LocalGlassInk` and `LocalMenuInk` = `adaptiveInk(luminance, clear.ink)` (`:321-324`).
- Back closes while open (`BackHandler(enabled = !shut)`, `:226`).

## Haptics

The circle's tap plays `Feel.Tap` (`ui/glass/Buttons.kt:153`). Rows play `Feel.Tap` (pressable default).
The morph itself plays none.

## Accessibility

The circle has `Role.Button` and `label`. Rows are pressables with `Role.Button`; their text is the label;
icons have no description. Back dismisses. Tap outside dismisses (no a11y label on the scrim here).

## Where used

Desk pages header menu, viewer bars (More), viewer screen, viewer sheets; plus every `GlassMenu` anchored on
a round button (Files, Home, Note editor, Mind map, Quick Preview, Read Aloud, Sheet viewer, File menu).

## Rust port notes

rust-glass `widgets/popup.rs` says "A popup grows out of the control that opened it" and has
`over_morph` / `hand_over` (`D:\glass\rust-glass\crates\rust-glass\src\widgets\popup.rs`); `motion.rs`
has `morph_open`, `morph_close`, `morph_chosen`, `morph_unfold` tunings. Check that it hides the source
button until the glass lands, runs the chosen action only after the fold, folds a ghost into a melting drop,
and dissolves (150 ms) when the source button's screen is gone. The pre-13 rectangle morph is only needed
if a non-shader fallback is wanted (wgpu always has shaders, so the liquid version can be the only one).
