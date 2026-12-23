# Theme: colours, type, shapes (light and dark)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Colours are ARGB hex; "α" is the
alpha applied with `.copy(alpha = …)`.

## Theme choice

`enum class ThemeChoice { System, Light, Dark }` (`ui/Theme.kt:82-83`). Stored by `AppViewModel.theme`, pref key
`theme` in SharedPreferences `"app"`, default `System` (`ui/AppViewModel.kt:809`, `976-983`). `ClearTheme(choice)`
picks `DarkClear` or `LightClear` (`ui/theme/ClearTheme.kt:369-377`); `PdfcraftTheme(choice)` derives the viewer
palette and a Material 3 scheme from it (`ui/Theme.kt:127-162`). Nesting in the app:
`ClearTheme(vm.theme) { PdfcraftTheme(vm.theme) { ProvideGlassHaptics { ProvideScreenInk { … } } } }`
(`ui/ClearApp.kt:125-133`).

## Candy (accents, same in both themes)

`ui/theme/ClearTheme.kt:25-45`

| Name | Hex | Typical use |
|---|---|---|
| Tomato | `#FF5B4F` | destructive, errors |
| Tangerine | `#FF9F0A` | |
| Lemon | `#FFC21A` | |
| Lime | `#34C759` | viewer switch on (`ui/Theme.kt:123`) |
| Mint | `#00BFB3` | toggle default, tick |
| Sky | `#0A84FF` | primary accent, cursor, slider, dialogs |
| Grape | `#5E5CE6` | |
| Bubblegum | `#FF4F8B` | |
| Chip | `#EEF27E` | chosen chip's pastel lemon |
| InkBlue | `#2C6DB5` | a note's title blue |

`Candy.All` = Tomato, Tangerine, Lemon, Lime, Mint, Sky, Grape, Bubblegum (`ClearTheme.kt:44`).

## ClearColors (the app palette)

`ui/theme/ClearTheme.kt:54-85` (fields), `116-138` (light), `140-163` (dark). Ink bases: `InkLight = #172033`,
`InkDark = #EEF1FF` (`ClearTheme.kt:87-88`).

| Token | Meaning | Light | Dark |
|---|---|---|---|
| `wall` | wallpaper gradient top→bottom | `#9AB4DC`, `#B3C5E8`, `#A8BEE3` | `#0A0B1E`, `#14123A`, `#0B1030` |
| `blooms[0]` aqua | colour, strength | `#CDF2F3`, 0.62 | `#1E6FD9`, 0.46 |
| `blooms[1]` lilac | | `#D9C3F4`, 0.58 | `#7C3AED`, 0.52 |
| `blooms[2]` pink | | `#F7BEDD`, 0.36 | `#D62C86`, 0.26 |
| `blooms[3]` periwinkle | | `#8AA4D7`, 0.42 | `#3B4FD8`, 0.42 |
| `blooms[4]` haze | | `#FFFFFF`, 0.20 | `#A5B4FF`, 0.07 |
| `hero` | big titles on the wallpaper | white | white |
| `heroGlow` | glow behind hero titles | `#3A527E` α0.22 | `#05061A` α0.45 |
| `ink` | text and icons | `#172033` | `#EEF1FF` |
| `inkSoft` | secondary | `#172033` α0.64 | `#EEF1FF` α0.68 |
| `inkFaint` | tertiary, placeholders | `#172033` α0.40 | `#EEF1FF` α0.44 |
| `line` | hairlines | `#172033` α0.08 | `#EEF1FF` α0.10 |
| `glass` | wash on chrome glass | white α0.26 | `#C9D2FF` α0.11 |
| `rim` | outlined glass chip rim | white α0.70 | white α0.26 |
| `frost` | heavier frost (dialogs, sheets, toasts, loader) | `#F3F6FC` α0.82 | `#1A1B3C` α0.90 |
| `desk` | behind document pages | `#DCE3EE` | `#090A18` |
| `capsule` | dark glass of the create capsule | `#26324A` α0.34 | `#0B0C22` α0.46 |
| `canvas` (derived) | `wall[size/2]` (`ClearTheme.kt:81-82`) | `#B3C5E8` | `#14123A` |

`TextStyle.glowing(c)` adds a shadow of `heroGlow`, offset (0, 2), blur 22 (`ClearTheme.kt:366-367`).

### Card tones

`CardTone(top, bottom, ink, accent)`: a vertical gradient, its ink and accent (`ClearTheme.kt:47-52`).
Light `ClearTheme.kt:90-99`, dark ("jewels") `ClearTheme.kt:101-114`.

| Tone | Light top / bottom / ink / accent | Dark top / bottom / ink / accent |
|---|---|---|
| Sage | `#8ED0C1` / `#B2DFD6` / `#12302B` / `#1B6E60` | `#22877A` / `#15605A` / `#EAFBF6` / `#7CE3CF` |
| Paper | white α0.88 / `#F1F5FC` α0.82 / `#172033` / `#2C6DB5` | `#CBD5FF` α0.16 / `#CBD5FF` α0.09 / `#EEF1FF` / `#9DB8FF` |
| Lavender | `#9FA5EA` / `#BABDF5` / white / white | `#5B4FD6` / `#3F34A6` / white / `#D9D4FF` |
| Butter | `#EAE5BC` / `#F4F1DA` / `#3A3420` / `#B0862C` | `#B38A1F` / `#7C5C12` / `#FFF6DA` / `#FFD66B` |
| Orchid | `#E9C1EC` / `#D8AEE7` / `#3B1E3F` / `#C0258A` | `#9A3FB5` / `#66257F` / `#FBE9FF` / `#F0A6FF` |
| Blush | `#F5AFBF` / `#F7C3CF` / `#4A1824` / `#D23B5F` | `#C7415F` / `#8F2644` / `#FFE9EE` / `#FF9DB5` |
| Sky | `#A8D0F5` / `#C9E3FA` / `#13304F` / `#1C6FD1` | `#2D79D6` / `#1A4FA0` / `#E8F3FF` / `#9CCBFF` |
| Peach | `#F8C6A3` / `#FBDCC5` / `#4A2512` / `#D9541C` | `#D2723B` / `#9C4A22` / `#FFF0E4` / `#FFBE91` |

## PdfColors (viewer and tool screens)

Fields `ui/Theme.kt:22-75`; values `ui/Theme.kt:85-125` (derived from ClearColors).

| Token | Light | Dark |
|---|---|---|
| surface | `#F5F7FB` | `#12132B` |
| surfaceRaised | `#E9EDF4` | `#1C1D3E` |
| pressed | `#DDE3EC` | `#2A2B52` |
| desk | = clear.desk | = clear.desk |
| pageEdge | `#1F000000` (black α≈0.12) | transparent |
| text / textSecondary / textTertiary | ink / inkSoft / inkFaint | same tokens |
| icon | ink | ink |
| divider | line | line |
| handle | inkFaint | inkFaint |
| accent, button, toolAccent | Sky | Sky |
| onAccent | white | white |
| red | Tomato | Tomato |
| scrim | `#55000000` | `#99000000` |
| toast | `#26324A` | `#2A2B52` |
| onToast | white | white |
| label, navigatorText | ink | ink |
| replyBorder | inkSoft | inkSoft |
| cornerMark | `#4B4B4B` (both) | (`ui/Theme.kt:57-58`) |
| home | clear.canvas | clear.canvas |
| pageCard | surfaceRaised | surfaceRaised |
| menu, navBand | surface | surface |
| switchOff / switchOn | surfaceRaised / Lime | surfaceRaised / Lime |

Material 3 scheme (`ui/Theme.kt:135-143`): primary Sky, onPrimary white, surface/background = surface,
onSurface/onBackground = text, surfaceVariant = surfaceRaised, onSurfaceVariant = textSecondary, outline =
divider, error = red. surfaceContainer / High: dark = surfaceRaised, light = surface; surfaceContainerHighest =
surfaceRaised; surfaceContainerLow = surface.

`frostGround(dark)` for the pre-Android-12 glass frost uses the same surface colours (`ui/glass/Style.kt:209`).

## Typography

### Fonts (all OFL, bundled in `res/font`)

| Family | File(s) | Use | Source |
|---|---|---|---|
| Outfit (variable, weights 300–800) | `R.font.outfit` | interface default | `ui/theme/ClearTheme.kt:180-190` |
| Plus Jakarta Sans (variable + italic) | `R.font.jakarta`, `R.font.jakarta_italic` | interface option; Recent card; desk Images title | `ClearTheme.kt:170-178`, `192-200` |
| Doto (dot matrix, weight 800, ROND 60) | `R.font.doto` | to-do lists | `ClearTheme.kt:202-205` |
| DM Serif Display (+ italic) | `R.font.dm_serif`, `R.font.dm_serif_italic` | collection words, PDFs, Word | `ClearTheme.kt:207-211` |
| Fraunces (axes wght, opsz, SOFT, WONK) | `R.font.fraunces` | notes title, slides, Tools title | `ClearTheme.kt:213-222` |
| Bricolage Grotesque (axes wght, wdth, opsz) | `R.font.bricolage` | sheets, audio | `ClearTheme.kt:224-232` |

Interface face choice `UiFont { Outfit, Jakarta, System }` (Settings ▸ Look & feel), default Outfit, pref key
`uiFont` in `"app"` (`ClearTheme.kt:239-262`). `System` = `FontFamily.Default`. `Inter` is an alias for Outfit
(`ui/Theme.kt:19-20`).

Display styles use `LineHeightStyle(Center, Trim.Both)` (`ClearTheme.kt:234-237`).

### `ClearType` (interface styles follow the chosen face)

`ui/theme/ClearTheme.kt:282-364`

| Style | Weight | Size / line | Tracking | Notes |
|---|---|---|---|---|
| Hero | 700 | 54 / 56 sp | −1.4 sp | |
| Display | 600 | 42 / 46 | −1.0 | |
| Headline | 700 | 26 / 30 | −0.5 | dialog/sheet titles |
| Title | 700 | 18 / 22 | −0.2 | |
| Tile | 700 | 17 / 20 | −0.2 | |
| Number | 700 | 22 / 24 | 0 | tabular figures (`tnum`) |
| CardTitle | 800 | 27 / 29 | −0.6 | |
| DeskAll | 500 | 44 / 50 | −1.0 | |
| Eyebrow | SemiBold | 11.5 / 14 | +1.4 | |
| Body | Normal | 15 / 22 | — | |
| BodyStrong | SemiBold | 15 / 22 | — | buttons, menu rows |
| Label | Medium | 13 / 18 | — | tabs, toasts |
| Caption | Normal | 11.5 / 15 | — | |

Fixed-face styles (same whatever the interface face):

| Style | Face | Size / line | Tracking |
|---|---|---|---|
| SerifWord | DM Serif | 52 / 52 | −1.2 |
| DotTitle | Doto | 30 / 32 | 0 |
| DeskNotes | Fraunces 600, SOFT 50, opsz 72 | 44 / 50 | −0.8 |
| DeskTodo | Doto | 44 / 50 | 0 |
| DeskPdfs | DM Serif | 44 / 50 | −0.8 |
| DeskWord | DM Serif italic | 44 / 50 | −0.6 |
| DeskSheets | Bricolage 650, wdth 75, opsz 72 | 44 / 50 | −0.4 |
| DeskSlides | Fraunces 900, SOFT 0, opsz 72 | 44 / 50 | −1.2 |
| DeskImages | Jakarta 300 italic | 44 / 50 | −1.4 |
| DeskAudio | Bricolage 300, wdth 100, opsz 72 | 44 / 50 | −1.0 |
| ToolsTitle | Fraunces 700, SOFT 100, WONK 1, opsz 72 | 44 / 50 | −0.8 |
| ToolWord | DM Serif | 31 / 33 | −0.6 |
| RecentTitle | Jakarta 700 | 17 / 22 | −0.2 |
| RecentWhen | Jakarta Normal | 10.5 / 15 | — |
| RecentChip | Jakarta SemiBold | 13 / 18 | — |

`DeskTitleSize = 44 sp`, `DeskTitleLine = 50 sp` (`ClearTheme.kt:336-337`).

### Material typography (viewer, `PdfcraftTheme`)

`ui/Theme.kt:144-158`, all in Outfit: titleLarge SemiBold 20/26, titleMedium SemiBold 16/22, titleSmall Medium
14/20, bodyLarge 16/22, bodyMedium 14/20, bodySmall 12/16, labelLarge Medium 14/20, labelMedium Medium 12/16,
labelSmall Medium 11/14; displayLarge, headlineMedium, headlineSmall = Material defaults with Outfit.

## Shapes

| Token | Definition | Use | Source |
|---|---|---|---|
| `Capsule` | kyant Capsule with **circular** ends | chips, toasts, tabs, thumbs (anything that scrolls or moves) | `ui/glass/Shapes.kt:6-11` |
| `ChromeCapsule` | kyant Capsule with **continuous** (squircle) ends | pills, `glassBar` (chrome that stays put) | `ui/glass/Buttons.kt:298-302` |
| `RoundedRectangle(r)` | circular corners | most cards, wells | `ui/glass/Shapes.kt:13-14` |
| `Squircle(r)` | continuous corners; only inside a layer that moves by transform | | `ui/glass/Shapes.kt:16-21` |
| `CircleShape` | Compose circle | glass circles, discs | |

Why: a moving path clip makes Skia rasterize a mask every frame; a circular rounded rect is clipped by the GPU
(`ui/glass/Shapes.kt:6-8`).

Corner radii in use: 9 dp (sheet row icon), 11 dp (glass row icon), 16 dp (text wells), 20 dp (`washPanel`),
22 dp (`SheetSection`), 24 dp (menus, open morph), 28 dp (`GlassCard`/`GlassPanel`/`wash` default), 32 dp
(`GlassSheet`), 34 dp (`GlassDialog`, `PdfSheet`).

## Rust port notes

rust-glass `theme.rs` and `color.rs` hold its theme; port the full token tables above for both themes, the
card tones, the PdfColors subset used by the viewer, the eight variable fonts with their axis settings
(rust-glass `text.rs` must support variable axes wght/wdth/opsz/SOFT/WONK/ROND, or ship static instances),
the type scale with trimmed line heights and the hero glow shadow, and the circular vs continuous corner
distinction (`material.rs` `Corner`).
