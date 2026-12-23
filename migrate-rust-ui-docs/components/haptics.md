# Haptics

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

## The vocabulary: `Feel`

`enum class Feel { Tap, Press, Tick, ToggleOn, ToggleOff, Confirm, Reject, Rise, Fall, Spin, Thud, Bloom }`
(`ui/glass/Haptics.kt:30-35`). "Material 3 Expressive's haptic vocabulary: crisp ticks for selection, a firm
click for a press, a rising swell when something opens, a fall when it folds away, a spin for a playful twirl,
a thud for a landing, confirm and reject."

## The player: `Haptics`

`ui/glass/Haptics.kt:37-127`.

- Vibrator: `VibratorManager.defaultVibrator` on Android 12+, else `Vibrator` service (`Haptics.kt:45-50`).
- `rich` = Android 11+ and the device supports all of CLICK, TICK, QUICK_RISE, QUICK_FALL primitives
  (`Haptics.kt:52`, `57-61`). `spin` / `thud` = rich and SPIN / THUD supported (`Haptics.kt:53-54`).
- `play(feel)` (`Haptics.kt:63-70`):
  1. Does nothing if Settings ▸ "Haptic feedback" (`settings_haptics`) is off (`GlassSettings.haptics`,
     pref `haptics` in `"glass"`, default true; `ui/glass/Style.kt:110`, `145`, `169-172`).
  2. Drops it if within 35 ms of the last feel, except `Confirm` and `Reject` (`Haptics.kt:65-67`).
  3. If rich: plays a primitive composition (below) with `VibrationAttributes.USAGE_TOUCH` on Android 13+
     (so the phone's touch-vibration strength applies) (`Haptics.kt:68`, `83-89`).
  4. Otherwise (or if vibrate failed): `view.performHapticFeedback(fallback)` (`Haptics.kt:69`).

### Compositions (rich devices)

`Haptics.kt:91-113`. Format: primitive(scale[, delay ms after previous]).

| Feel | Composition |
|---|---|
| Tap | CLICK(0.55) |
| Press | TICK(0.45) |
| Tick | TICK(0.8) |
| ToggleOn | CLICK(0.8), TICK(0.5, +40) |
| ToggleOff | TICK(0.7) |
| Confirm | CLICK(0.6), CLICK(1.0, +70) |
| Reject | QUICK_FALL(0.7), CLICK(0.6, +30), CLICK(0.6, +60) |
| Rise | QUICK_RISE(0.55), CLICK(0.7, +10) |
| Fall | QUICK_FALL(0.5) |
| Spin | with SPIN: SPIN(0.7), CLICK(0.6, +40); else QUICK_RISE(0.5), QUICK_FALL(0.5), CLICK(0.6, +20) |
| Thud | with THUD: THUD(0.7); else CLICK(1.0) |
| Bloom | QUICK_RISE(0.8), CLICK(1.0, +20) |

### Fallback view constants

`Haptics.kt:115-126`

| Feel | Constant |
|---|---|
| Tap | CONTEXT_CLICK |
| Press | VIRTUAL_KEY |
| Tick | CLOCK_TICK |
| ToggleOn | TOGGLE_ON (API 34+), else CONTEXT_CLICK |
| ToggleOff | TOGGLE_OFF (API 34+), else CLOCK_TICK |
| Confirm | CONFIRM (API 30+), else CONTEXT_CLICK |
| Reject | REJECT (API 30+), else LONG_PRESS |
| Rise, Bloom | GESTURE_START (API 30+), else LONG_PRESS |
| Fall | GESTURE_END (API 30+), else CLOCK_TICK |
| Spin, Thud | LONG_PRESS |

### `cascade(count, gapMs = 28)`

A run of ticks rising in strength, one per item: TICK at scale `0.35 + 0.4 × (i + 1) / count`, first with no
delay, then `gapMs` apart; fallback a single CLOCK_TICK (`Haptics.kt:72-81`). Honours the setting but not the
35 ms throttle. Used by the create dock's + fan (`ui/home/CreateDock.kt`).

## Plumbing

- `LocalHaptics` (static composition local, null outside a provider) (`Haptics.kt:129-130`).
- `ProvideGlassHaptics(content)` provides `LocalHaptics` and replaces `LocalHapticFeedback` with
  `ThrottledHaptics` (`Haptics.kt:144-152`). Provided in `ui/ClearApp.kt:127` and `preview/QuickPreview.kt:128`.
- `ThrottledHaptics(delegate, windowMs = 90)`: any Compose `HapticFeedback` call within 90 ms of the last is
  dropped; honours the setting (`Haptics.kt:132-142`).
- `rememberFeel()` returns `(Feel) -> Unit` playing through `LocalHaptics` (`Haptics.kt:154-159`).

## Which component plays what

| Component / moment | Feel | Source |
|---|---|---|
| Glass pill / chip / circle tap (unless bloomed) | Tap (overridable with `tap`) | `ui/glass/Buttons.kt:153` |
| Glass control long press reached | Bloom | `Buttons.kt:93`, `154` |
| Flat `pressable` tap / long press | Tap (overridable with `feel`) / Bloom | `ui/glass/Surfaces.kt:197-198` |
| `GlassTabs` selection change by the user | Tick | `ui/glass/Tabs.kt:138` |
| `GlassToggle` changed | ToggleOn / ToggleOff | `ui/glass/Controls.kt:126` |
| `PdfSheet` drag crossing the close threshold | Tick | `ui/Components.kt:270` |
| `GlassSlider`, menus, dialogs, morph | none of their own (their rows/pills play Tap) | — |

Screen-level uses (for the screen docs): Quick Preview (`preview/QuickPreview.kt:265`, `353`), widgets
(`widget/ArtefactWidgets.kt:453`, `470`, `718`), viewer (`ui/viewer/ViewerScreen.kt:205`,
`ui/viewer/ViewerOverlays.kt:522`, `532`), sheet viewer (`ui/sheets/SheetViewer.kt:559`, `590`, `605`, `652`,
`753`), mind map (`ui/notes/MindMap.kt:807-1003`), desk cards (`ui/home/Cards.kt:223`), home
(`ui/home/HomeScreen.kt:304-624`), onboarding (`ui/onboarding/Onboarding.kt:118-183`), create dock
(`ui/home/CreateDock.kt:127-450`), file menu (`ui/desk/FileMenu.kt:198`), mascot (`ui/mascot/Mascot.kt:261`,
`264`), photo editor (`ui/notes/PhotoEditor.kt:399-1238`), desk pages (`ui/home/DeskPages.kt:461`).

## Rust port notes

rust-glass `haptics.rs` has the same `Feel` enum (12 kinds), the 35 ms drop except Confirm/Reject, rich
compositions on Android and view constants elsewhere, and `Theme::haptics` as the off switch
(`D:\glass\rust-glass\crates\rust-glass\src\haptics.rs:1-59`). Verify the composition scales and delays
against the table above. Check for: `cascade(count, gap)` and the extra 90 ms throttle for generic haptic
calls (may be MISSING).
