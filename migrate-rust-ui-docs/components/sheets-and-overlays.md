# Sheets, dialogs and overlay rows

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. All of these are composed in
the overlay portal (`GlassOverlay(animatesOut = true)`, see `backdrops.md` §3), so they refract the whole
live screen and keep playing their exit after the caller leaves. Menus are in `glass-menu.md`, toasts in
`toast.md`, text fields in `text-fields.md`.

There are two families:

| Family | Components | Used by |
|---|---|---|
| Glass (desk / app screens) | `GlassDialog`, `GlassSheet`, `GlassRow` | desk, Files, Settings, Home, tool screens, ClearApp dialogs |
| Viewer (iOS-style, neutral wash) | `PdfSheet`, `SheetHost`, `SheetSection`, `SheetRow`, `SheetCircleButton`, `SheetHeader`, `SheetBackHeader`, `SheetTitle`, `SheetDivider`, `GroupDivider`, `PdfDialog` | document viewer and its screens |

---

## Scrim (private)

`ui/glass/Overlays.kt:84-94`. Full-screen black at α0.42 (dark) / α0.22 (light), layer alpha = `appear`
(clamped), tap → `onDismiss`. No ripple. Used by `GlassDialog` and `GlassSheet`.

## `GlassDialog`

`ui/glass/Overlays.kt:96-187`. A frosted card that springs in from 90 % and fades quickly away.

| Param | Default | Meaning |
|---|---|---|
| `onDismiss` | required | Scrim tap / Back |
| `title` | required (nullable) | Big title |
| `confirm` | null | Confirm button text |
| `onConfirm` | {} | |
| `dismiss` | null | Dismiss button text |
| `onDismissButton` | null | Defaults to `onDismiss` |
| `confirmEnabled` | true | false: confirm greyed and inert |
| `destructive` | false | Confirm tinted tomato |
| `icon` | null | Candy icon blob above the title |
| `accent` | `Candy.Sky` | Confirm and blob colour (unless destructive) |
| `dismissible` | true | false: scrim and Back do nothing |
| `centered` | false | Alert layout: everything centred, buttons side by side, equal width |
| `content` | {} | Body (`ColumnScope`) |

### Layout (`Overlays.kt:125-185`)

- Full-screen box with `imePadding()`, content centred (the card rises above the keyboard).
- Card: `GlassCard`, padding 24 dp from the screen, `widthIn(max = 380.dp)`, fill width, shape
  `RoundedRectangle(34.dp)`, wash `clear.frost` (light `#F3F6FC` α0.82, dark `#1A1B3C` α0.90), blur 16 dp
  (lens 16/24 dp default). A no-op `clickable` stops taps falling through to the scrim.
- Inner column padding: start 22, end 22, top 22, bottom 18 dp; alignment start, or centre if `centered`.
- Icon blob: 46 dp circle of `tint`, white icon 24 dp; then 14 dp gap.
- Title: `centered` → `ClearType.Title` at 19 sp / 24 sp line (700 weight); else `ClearType.Headline` (26 sp /
  30 sp, 700, −0.5 sp). Colour `clear.ink`. Then 10 dp gap.
- Content: `Column(heightIn(max = 420.dp).verticalScroll)`.
- Buttons (if any): 20 dp gap, then a full-width row spaced 10 dp, aligned end (or centre); with `centered`
  each button gets weight 1.
  - Dismiss: `GlassPill(height = 46.dp)`, text `ClearType.BodyStrong` in `clear.ink`, one line.
  - Confirm: `GlassPill(height = 46.dp, tint = confirmEnabled ? tint : clear.inkFaint)`, text BodyStrong white.
    Disabled: tap ignored.

### Motion

`rememberOverlayAppear(enter = GlassMotion.morph(), exit = Fluid.dismiss())` (`Overlays.kt:124`):
enter `spring(damping(0.58), stiffness(420), 0.0005)` (a little past full size then settles), exit
`tween(260 ms × duration, MotionSettings.easing)`. Card `floatingLayer`: scale `lerp(0.9, 1, appear)`,
alpha `appear` (`Overlays.kt:132-137`). Scrim alpha = appear.

### Behaviour

Back closes when `dismissible` and not leaving (`Overlays.kt:122`). Haptics: the pills' `Feel.Tap`.

Used by `ui/ClearApp.kt`, `ui/desk/Common.kt`, `ui/desk/FileMenu.kt`, `ui/desk/FilesScreen.kt`,
`ui/desk/SettingsScreen.kt`, `ui/home/DeskPages.kt`, `ui/ToolScreens.kt`, and `PdfDialog`.

## `PdfDialog`

`ui/Components.kt:480-509`. The viewer's dialog = `GlassDialog` with `centered = !list`.

| Param | Default |
|---|---|
| `onDismiss` | required |
| `title` | required (nullable) |
| `confirm` | required (nullable) |
| `onConfirm` | {} |
| `confirmEnabled` | true |
| `dismiss` | `common_cancel` = "Cancel" |
| `onDismissButton` | `onDismiss` |
| `destructive` | false |
| `list` | false (a list of choices: left-aligned, usually no buttons) |
| `content` | null |

Used by `ui/ToolScreens.kt`, `ui/viewer/DigitalSign.kt`, `ui/viewer/Forms.kt`, `ui/viewer/ViewerOverlays.kt`,
`ui/viewer/VoiceSheet.kt`.

## `GlassSheet`

`ui/glass/Overlays.kt:189-283`. A floating frosted card along the bottom, inset from the edges.

| Param | Default |
|---|---|
| `onDismiss` | required |
| `title` | null |
| `subtitle` | null |
| `maxHeightFraction` | 0.86 |
| `content` | `ColumnScope` |

### Layout (`Overlays.kt:217-275`)

- Full-screen box with `imePadding()`, bottom-centred. Scrim behind.
- Card: `GlassCard` with `navigationBarsPadding()`, padding 10 dp all round, `widthIn(max = 560.dp)`, fill
  width, `heightIn(max = overlayHeight × maxHeightFraction)` (640 dp if the portal size is unknown), shape
  `RoundedRectangle(32.dp)`, wash `clear.frost`, blur 16 dp.
- Grabber: 10 dp top padding, then a 36 × 5 dp capsule `clear.inkFaint` α0.35, centred.
- Title (if any): `ClearType.Headline` (26/30 sp, 700), `clear.ink`, padding start/end 22 dp, top 14 dp.
  Subtitle: `ClearType.Label` (13 sp Medium) `clear.inkSoft`, max 2 lines, padding 22/22, top 4 dp. Then 10 dp.
  Without a title: 8 dp spacer.
- `content()`, then 12 dp bottom spacer.

### Motion

- Enter `SheetEnter = spring(0.74, 380, 0.001)`, exit `SheetExit = spring(1, 600, 0.001)` — fixed, not scaled
  by Settings ▸ Motion ("rises ~3 % past rest and settles once") (`Overlays.kt:280-283`).
- `floatingLayer`: `translationY = (1 − appear) × (cardHeight + 48dp) + drag` (`Overlays.kt:228-236`).

### Drag to dismiss (`Overlays.kt:213-258`)

- Vertical `draggable` on the card (disabled while leaving). Down follows 1:1; up rubber-bands at 0.25× and
  is limited to −40 dp. Pulling up also stretches the card: `scaleY = 1 + up / height × 0.5` from the bottom
  edge.
- Release: if pulled down more than 30 % of its height or flung faster than 1200 px/s down → continue from
  where the finger is (`appear` snapped to the matching value) and dismiss; else spring back on
  `spring(damping(0.7), stiffness(500))` with the fling velocity.
- Back and scrim tap dismiss.

Used by `ui/ClearApp.kt`, `ui/desk/Common.kt`, `ui/home/HomeScreen.kt`.

## `GlassRow`

`ui/glass/Overlays.kt:285-313`. A row of a glass sheet or menu.

| Param | Default |
|---|---|
| `label` | required |
| `onClick` | required |
| `modifier` | Modifier |
| `icon` | null |
| `accent` | `Candy.Sky` |
| `value` | null (trailing text) |
| `destructive` | false |
| `trailing` | null (composable) |

- `Row(fillMaxWidth).pressable(onClick)` (0.97, `Feel.Tap`), padding 18 dp × 9 dp, vertically centred.
- Icon blob: 34 dp rounded square (11 dp radius), background `blob` at α0.26 (dark) / α0.16 (light), icon
  19 dp in `blob` colour (blob = tomato if destructive, else `accent`); then 14 dp.
- Label: `ClearType.BodyStrong`, tomato if destructive else `clear.ink`, one line, weight 1.
- Value: `ClearType.Label`, `clear.inkSoft`, start padding 8 dp. Then `trailing`.

Used by `ui/desk/Common.kt`, `ui/desk/FilesScreen.kt`, `ui/desk/SettingsScreen.kt`, `ui/home/HomeScreen.kt`,
`ui/ToolScreens.kt`.

---

## `SheetHost(key, content)`

`ui/Components.kt:154-173`. Shows the sheet for `key` (nothing while null) and keeps the last one composed
while it animates out. Drives `LocalSheetVisible` (a `MutableTransitionState`) that `PdfSheet` reads. Used in
`ui/viewer/Tools.kt`, `ui/viewer/ViewerScreen.kt`.

## `PdfSheet`

`ui/Components.kt:178-287`. The viewer's sheet, iOS-style: frosted panel floating inside the edges, big
corners, a grabber, rises on the eased curve and slides back down (never springs past).

| Param | Default | Meaning |
|---|---|---|
| `onDismiss` | required | |
| `modifier` | Modifier | Applied to the card |
| `dim` | false | Dim the screen behind |
| `maxHeightFraction` | 0.9 | Cap of the screen height |
| `topReserve` | 0 dp | Room always kept free above |
| `bottomBand` | true | Pad for the navigation bar (false when it sits on a bar of its own) |
| `background` | null | Own wash (used at α0.9) instead of the frost |
| `handleHeight` | 22 dp | Grabber area height (also the drag zone) |
| `aboveNavBar` | false | Declared; not read in the body (`Components.kt:198`; no use in `186-287`) |
| `fill` | false | Content column takes all remaining height |
| `content` | `ColumnScope` | |

### Layout

- Wash: `background × α0.9`, else dark `#0D0D10` α0.64, light white α0.76 (neutral, so the PDF supplies the
  colour) (`Components.kt:208-210`).
- Behind: a full-screen box, black α0.42 (dark) / α0.2 (light) if `dim`, else transparent; tap closes;
  a11y label `ui_close_sheet` "Close sheet"; fades in `Fluid.quick()` (260 ms) and out `Fluid.dismiss()` (260 ms)
  (`Components.kt:224-233`).
- Card: `GlassCard`, `navigationBarsPadding()` if `bottomBand`, padding start 8, end 8, bottom 8 dp,
  `widthIn(max = 620.dp)`, fill width, `heightIn(max = min(H × fraction, H − topReserve))`, shape
  `RoundedRectangle(34.dp)`, blur 18 dp. Taps inside are swallowed (`detectTapGestures`)
  (`Components.kt:234-255`).
- Grabber zone `handleHeight` tall; grabber 36 × 5 dp capsule, `clear.ink` α0.28 (dark) / α0.18 (light)
  (`Components.kt:257-277`).
- Content column (weight 1, `fill` controls fill), then 10 dp bottom spacer (`Components.kt:278-281`).

### Motion

- Enter `slideInVertically(Fluid.rise()) { it + 40 }` = from its height + 40 px below, 400 ms on the user's
  curve (Drawer by default); exit `slideOutVertically(Fluid.dismiss()) { it + 40 }` 260 ms
  (`Components.kt:236-241`).
- Shown without `SheetHost`, it slides away when its caller leaves, then removes itself
  (`Components.kt:203-219`).

### Drag (`Components.kt:258-273`)

Only on the grabber zone. Drag down moves the card (`offset`), never up. Crossing a quarter of the card height
plays `Feel.Tick` (both ways). Release: past a quarter → `onDismiss()`; the offset returns to 0 on
`Fluid.follow()` = `spring(1, 520)`.

Back closes while visible (`Components.kt:220`).

Used by: comment list/panel, digital sign, fill & sign, forms, pages, Read Aloud, tools, viewer overlays,
viewer screen, viewer sheets, voice sheet.

## `SheetSection(modifier, inset = 58.dp, content)`

`ui/Components.kt:289-332`. A group of rows, iOS-style: one rounded cell.

- Padding 12 dp horizontal, 5 dp vertical; fill width; clip `RoundedRectangle(22.dp)`; fill white α0.075
  (dark) / white α0.66 (light) (`Components.kt:291`, `305-309`).
- Hairlines between rows (not after the last): 0.7 dp, from x = `inset` to the right edge, colour `clear.ink`
  α0.14 (dark) / α0.09 (light) (`Components.kt:299`, `310-318`). Up to 64 rows tracked.
- Rows stacked with no gap; zero-height children skipped.

Used in `ui/viewer/DigitalSign.kt`, `ui/viewer/ViewerSheets.kt`, `widget/WidgetPickActivity.kt`.

## `SheetRow`

`ui/Components.kt:334-389`. iOS Settings row.

| Param | Default |
|---|---|
| `icon` | required (nullable) |
| `label` | required |
| `onClick` | required |
| `modifier` | Modifier |
| `chevron` | false |
| `checked` | false |
| `enabled` | true |
| `tint` | null |
| `trailingInteractive` | false (true: only the icon+label part is pressable, so a trailing switch takes its own taps) |
| `trailing` | null |

- Accent: `tint == pdfColors.red` → tomato ("danger"); else `tint`; else `iconAccent(icon)` (a stable candy
  from the icon name hash); else Sky (`Components.kt:352-358`).
- Row: `heightIn(min = 50.dp)`, `pressable(onClick, enabled, pressedScale = 0.985)`, padding start/end 14 dp,
  top/bottom 6 dp.
- Icon: 30 dp rounded square (9 dp radius), vertical gradient accent α0.86 → accent, icon 17 dp white; alpha
  0.4 when disabled; then 14 dp gap (`Components.kt:371-379`).
- Label: `ClearType.Body` at 16 sp, colour ink (tomato if danger), α0.38 when disabled, max 2 lines, vertical
  padding 7 dp, weight 1.
- Trailing order: `trailing`, then check (`LucideIcons.Check`, 21 dp, Sky) if `checked`, then chevron
  (`LucideIcons.ChevronRight`, 19 dp, `clear.inkFaint`) if `chevron` (`Components.kt:385-387`).

## `SheetCircleButton(icon, label, onClick, modifier, tint = Unspecified, size = 36.dp)`

`ui/Components.kt:391-403`. A small round button on a sheet with no glass of its own: disc white α0.10
(dark) / `clear.ink` α0.06 (light), `pressable(pressedScale = 0.88)`, contentDescription `label`, icon at half
the size (18 dp), tint `clear.inkSoft` unless given.

## `SheetHeader(title, onBack = null, subtitle = null, trailing = null)`

`ui/Components.kt:405-426`. iOS 26 header.

- Row: padding start/end 14 dp, bottom 10 dp, `heightIn(min = 40.dp)`, centred vertically.
- Left box (min 36 dp): `SheetCircleButton(LucideIcons.ChevronLeft, "Back" (`common_back`), onBack)` if `onBack`.
- Centre column (weight 1, 8 dp horizontal padding, centred): title `ClearType.Title` at 17 sp, `clear.ink`,
  one line, centred; subtitle `ClearType.Caption` (11.5 sp) `clear.inkSoft`.
- Right row (min 36 dp, spaced 8 dp, end): `trailing`, else a round × (`LucideIcons.X`, label `ui_close_sheet`
  "Close sheet") that calls the sheet's dismiss (`LocalSheetDismiss`, provided by `PdfSheet`,
  `Components.kt:175-176`, `278`).
- `SheetBackHeader(title, onBack, trailing)` = `SheetHeader(title, onBack, trailing = trailing)`
  (`Components.kt:428-430`). `SheetTitle(title)` = `SheetHeader(title)` (`Components.kt:432-434`).

## `SheetDivider(inset = 16.dp, vertical = 0.dp)` and `GroupDivider()`

- `SheetDivider`: a 0.7 dp line of `clear.line`, horizontal padding `inset + 4 dp`, vertical `vertical + 4 dp`
  (`ui/Components.kt:436-440`).
- `GroupDivider`: a 14 dp spacer (`ui/Components.kt:442-444`).

## `PdfMotion`

Constants `SHEET_IN_MS = 250`, `SHEET_OUT_MS = 200`, `BARS_MS = 300` (`ui/Components.kt:106-111`). A grep
for `PdfMotion.` finds no reader anywhere in the app: these are dead constants. Do not port them.

## Rust port notes

- `GlassDialog` / `PdfDialog` → rust-glass `widgets/dialog.rs` (`alert`, `modal`). Port: 380 dp max width,
  34 dp corners, frost wash, 46 dp icon blob, centred alert variant with equal-width buttons, 420 dp scrolling
  body, spring-in from 0.9, IME padding.
- `GlassSheet` / `PdfSheet` → `dialog.rs` sheets. Port both variants (glass sheet with spring entrance +
  rubber-band drag and fling > 1200 px/s; viewer sheet with eased slide, grabber-only drag, quarter-height
  threshold with Tick). Scrims differ (0.42/0.22 vs optional 0.42/0.2).
- `SheetSection` / `SheetRow` / `GlassRow` → `widgets/list.rs` (`section`, settings rows). Port the inset
  hairlines, 30 dp gradient icon squares, chevron/check trailing.
- `SheetCircleButton` → small flat icon button (no glass). `iconAccent` hashing rule must be ported
  (`ui/Components.kt:113-120`).
