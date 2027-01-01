# Components index

The shared UI component library of the Kotlin Artefact app (`ui/glass/*`, `ui/Components.kt`,
`ui/AppIcons.kt`, `ui/Icons.kt`, `ui/Theme.kt`, `ui/theme/ClearTheme.kt`, theme pref in `ui/AppViewModel.kt`,
and the Kyant backdrop module `android/backdrop`). Paths in the docs are relative to
`android/app/src/main/java/com/chethan616/clearpdf/` unless they start with `android/`.

## Foundations

| File | One line |
|---|---|
| [theme.md](theme.md) | Every colour (Candy, ClearColors, card tones, PdfColors, Material scheme) light + dark, fonts, the type scale, shape tokens and radii. |
| [glass-styles.md](glass-styles.md) | `GlassStyle` and its presets (Clear/Default, Frosted, Crystal, Lite, MenuFrost), the colour→blur→lens effect stack, tint, rim, legacy frost, prefs. |
| [motion-profiles.md](motion-profiles.md) | Motion presets (Calm, Normal, Bouncy default, Jelly), damping/stiffness scaling, ease curves, every `Fluid` and `GlassMotion` spec. |
| [haptics.md](haptics.md) | The 12 `Feel`s, their vibration compositions and fallbacks, throttling, cascade, who plays what. |
| [icons.md](icons.md) | Every icon name with its Material Rounded glyph, definition line and the files that use it; custom glyphs; `iconAccent`. |
| [backdrops.md](backdrops.md) | The Kyant backdrop library (drawBackdrop, lens shader, rim, inner shadow, floatingLayer), the app's glass stack, the overlay portal, the Aurora wallpaper and moods. |
| [adaptive-ink.md](adaptive-ink.md) | Window luminance sampling, per-control ink, surround and backdrop luminance, the adaptive effect stack and milk/smoke wash. |

## Surfaces and interaction

| File | One line |
|---|---|
| [surfaces.md](surfaces.md) | `Modifier.glass`, `GlassCard`, `GlassHost`, `AuroraScreen`, `wash`/`WashPanel`, `GlassPanel`, `GlassIcon`. |
| [press-effect.md](press-effect.md) | Liquid glass press (swell, lean, jiggle, light, bloom), flat jelly press, drag physics, velocity stretch, the Back beat. |

## Controls

| File | One line |
|---|---|
| [glass-button.md](glass-button.md) | The shared glass control core and `GlassPill`, `GlassChip`, `GlassCircle`, header/Back buttons, `BarGlyphButton`, `glassBar`, `GlassTextAction`, `BarIcon`. |
| [morph-button.md](morph-button.md) | `MorphButton`: a round glass button that becomes its menu; anchor registry, menu rows, the pre-Android-13 rectangle morph. |
| [liquid-morph-menu.md](liquid-morph-menu.md) | The Android 13+ liquid morph: one spring, drip/spread/pour slices, metaball SDF shaders, jelly, adaptive frost. |
| [glass-menu.md](glass-menu.md) | `GlassMenu`, `GlassMenuLayout` (placement, unfold/fold springs), `MenuCard` (the menu frost). |
| [tabs.md](tabs.md) | `GlassTabs` (dock and segmented controls): capsule, hidden accent copy, lens blob, drag physics, Tick. |
| [toggle.md](toggle.md) | `GlassToggle` / `PdfSwitch` and the shared thumb (white capsule that turns into a lens). |
| [slider.md](slider.md) | `GlassSlider`: track, fill, overhanging thumb, tap-to-jump, continuous change. |
| [radio-and-tick.md](radio-and-tick.md) | `GlassRadio` and `GlassTick` selection marks. |
| [text-fields.md](text-fields.md) | `GlassTextField` and `PdfField` (frosted wells, error state, password eye). |
| [bar-utilities.md](bar-utilities.md) | `BarDivider`, `WordWrapLabel`, `safeTopPadding`. |

## Overlays

| File | One line |
|---|---|
| [sheets-and-overlays.md](sheets-and-overlays.md) | `GlassDialog`, `PdfDialog`, `GlassSheet`, `GlassRow`, `PdfSheet`, `SheetHost`, `SheetSection`, `SheetRow`, sheet header, buttons and dividers. |
| [toast.md](toast.md) | `GlassToast` (adaptive, above the dock, timing) and `HintToast`. |
| [loader.md](loader.md) | `GlassLoader`: M3 Expressive morphing indicator in a frosted circle. |
