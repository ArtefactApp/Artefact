# Glass menu, menu layout and menu card (popover menus)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

## `GlassMenuItem`

`data class GlassMenuItem(label: String, icon: ImageVector? = null, destructive: Boolean = false,
onClick: () -> Unit)` (`ui/glass/Overlays.kt:315-316`).

## `GlassMenu(anchor, onDismiss, items)`

`ui/glass/Overlays.kt:357-384`. A popover anchored to `anchor` (the trigger's window bounds).

- If `anchor` looks like a round glass button (`isMorphAnchor`: 24..72 dp square-ish), it becomes a morph
  instead: `MorphButtonSurface(anchor, open = true, onDismiss, onGone = {}, items)` (`Overlays.kt:359-363`;
  see `morph-button.md`).
- Otherwise `GlassMenuLayout(anchor, onDismiss)` containing: 6 dp spacer, one row per item, 6 dp spacer
  (`Overlays.kt:365-383`).
- Row: `Row(fillMaxWidth).pressable(...)` (flat 0.97 press, `Feel.Tap`), padding 16 dp × 11 dp, centred
  vertically. Label `ClearType.BodyStrong` (15 sp SemiBold), `Candy.Tomato` if destructive else
  `LocalGlassInk`, one line, ellipsis, weight 1. Icon (if any) 19 dp at the end, tomato if destructive else ink
  α0.65 (`Overlays.kt:368-380`).
- Tap: only the first tap counts (`closing` flag); calls `onDismiss()` then runs `item.onClick` after
  `MenuGoneMillis` = 220 ms on the main looper (`Overlays.kt:322-323`, `369-374`).

## `GlassMenuLayout(anchor, onDismiss, width = 236.dp, maxHeight = 480.dp, content)`

`ui/glass/Overlays.kt:386-470`. The same anchored frost for a custom body (used by `ui/desk/FileMenu.kt`,
`ui/viewer/ViewerSheets.kt`).

### Placement (`Overlays.kt:445-468`)

- `fromRight` = anchor centre right of the portal centre: right-align to the anchor's right edge, else
  left-align to its left edge.
- `fromBelow` = `anchor.bottom + 6 + menuH` fits above `portalH − bottomBar − 12dp`: place at
  `anchor.bottom + 6 px`, else above at `anchor.top − 6 px − menuH`.
- Clamp x into `[leftBar + 12dp, W − rightBar − width − 12dp]` and y into `[topBar + 12dp, H − bottomBar −
  menuH − 12dp]`. System bar insets count only where the portal reaches under them.

### Motion (`Overlays.kt:413-439`)

| Value | Enter | Exit |
|---|---|---|
| `appear` (width, alpha) | `GlassMotion.unfold()` = `spring(damping(0.68), stiffness(420), 0.0005)` | `GlassMotion.fold()` = `spring(1, stiffness(900), 0.0005)` |
| `lag` (height) | `GlassMotion.unfoldLag()` = `spring(damping(0.6), stiffness(340), 0.0005)` | `GlassMotion.fold()` |

Applied with `floatingLayer` (texture transform, no re-blur): `scaleX = lerp(0.5, 1, appear)` (≥ 0.2),
`scaleY = lerp(0.35, 1, lag)` (≥ 0.2), `transformOrigin` = the anchor-side corner (x 1 if fromRight else 0;
y 0 if fromBelow else 1), `alpha = (appear × 1.6).coerceIn(0, 1)`. Width leads, height a beat behind; a
little overshoot then settle; folding back is quick, no bounce (`Motion.kt:203-216`).

Dismiss: tap anywhere outside (full-screen click catcher, `Overlays.kt:423`), Back (`:409`), or a row.
While leaving, the portal eats touches (`ui/glass/Backdrops.kt:245-246`).

## `MenuCard(modifier, shape = RoundedRectangle(24.dp), content)`

`ui/glass/Overlays.kt:332-355`. The card every menu and popover is made of (desk menus, viewer selection
and page menus, More tools). One frosted glass, whatever the user's preset.

| Property | Light | Dark |
|---|---|---|
| Wash | `MenuLightWash` white α0.50 | `MenuDarkWash` `#101014` α0.54 |
| Style override | `GlassStyle.MenuFrost` (blur ×1.5, no lens, sat 1.2, bright +0.08) | `MenuFrostDark` (same, bright −0.3) |
| Blur | 16 dp × 1.5 = 24 dp | same |
| Shape | rounded rect 24 dp (circular corners) | same |

(`Overlays.kt:325-330`, `343-350`; presets `ui/glass/Style.kt:42`, `48`.)

- Built on `GlassCard` (children refract the card).
- Adaptive luminance (setting on): `rememberGlassLuminance()` reads what is behind; the card stays at alpha
  0 until the first reading (one or two frames) so it never opens in the wrong colour
  (`Overlays.kt:342-345`); its wash then is `adaptiveWash(lum)` and ink `adaptiveInk(lum)` (dark `#15171C`
  over light, white over dark).
- Provides `LocalGlassInk` and `LocalMenuInk` = that ink (else `clear.ink`) (`Overlays.kt:352-353`).
- Used by `GlassMenuLayout` and directly by `ui/viewer/PageMenu.kt`, `ui/viewer/ViewerOverlays.kt`.

## States

| State | Look |
|---|---|
| Opening | unfolding from the anchor corner, alpha rising 1.6× faster than width |
| Open | frosted card, rows |
| Row pressed | row scales to 0.97 (flat press) |
| Destructive row | tomato text and icon |
| Closing | folding into the anchor corner, input blocked |

## Accessibility

Rows are buttons (pressable) whose text is their label; the icon has no description. The click catcher has
no label. Back closes.

## Where used

`GlassMenu`: Quick Preview, File menu, Files, Desk pages, Home, Mind map, Note editor, Sheet viewer, Read
Aloud, viewer bars, viewer screen, viewer sheets.

## Rust port notes

rust-glass `widgets/menu.rs` (`MenuItem`, `MenuButton`, context menus) and `widgets/popup.rs` (grows out of
its control). Port: the 236 dp width, 480 dp max height with scroll, 6 dp spacers, 16×11 dp rows, 19 dp
trailing icon, placement rules with a 6 px gap and 12 dp margins, unfold (width leads, height lags) and
fold springs, the menu frost preset independent of the user preset, and the 220 ms delay before a row's
action. Hide-until-measured adaptive behaviour needs the luminance sampler (see `adaptive-ink.md`).
