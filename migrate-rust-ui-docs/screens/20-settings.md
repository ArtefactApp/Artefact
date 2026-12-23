# 20 · Settings

Path conventions in this file:
- Kotlin paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`.
- `strings.xml:N` means `D:\clearPDF_V2\android\app\src\main\res\values\strings.xml` line N (English).
- `manifest:N` means `android/app/src/main/AndroidManifest.xml`; `gradle:N` means `android/app/build.gradle.kts`.

Sub-pages that have their own doc: Liquid glass & motion is in `21-liquid-glass-and-motion-settings.md`.
App language is in `22-languages.md` (summarised here too).

---

## 1. Purpose

Settings is one full screen holding every app-wide preference, grouped iOS-style into sections of
rows on wash panels. It also hosts five sub-pages that slide in over it: Liquid glass & motion,
App language, Read aloud language, Categories and Open-source licences
(`ui/desk/SettingsScreen.kt:113-127`).

### Entry points
| From | What it does | Cite |
|---|---|---|
| The round glass Settings button in a tab header (`SettingsButton`) | `vm.settingsOpen = true` | `ui/desk/Common.kt:197-202` |
| Desk header four-dot menu ▸ Settings | `vm.settingsOpen = true` | `ui/home/HomeScreen.kt:428` |
| Desk pages (Today / Thoughts) menu ▸ Settings | `vm.settingsOpen = true` | `ui/home/DeskPages.kt:267`, `ui/home/DeskPages.kt:629` |
| Long press a desk category chip ▸ "Arrange categories" | sets `vm.settingsPageRequest = "categories"` then `settingsOpen = true`; Settings opens straight on the Categories page | `ui/home/HomeScreen.kt:383-390`, `ui/home/HomeScreen.kt:395`, `ui/desk/SettingsScreen.kt:98-99` |

`settingsOpen` makes the route `"settings"` (`ui/ClearApp.kt:167-173`) which renders `SettingsScreen(vm)`
(`ui/ClearApp.kt:204`). The wallpaper switches to the `AuroraMoods.Settings` mood
(`ui/ClearApp.kt:180`; blobs at (0.15,0.15) (0.95,0.85) (1.0,0.3) (0.1,1.0) (0.6,0.0), radius 0.55:
`ui/glass/Backdrops.kt:93`).

### Exits
| Exit | Effect | Cite |
|---|---|---|
| System Back on the root page | `vm.settingsOpen = false` | `ui/desk/SettingsScreen.kt:100` |
| System Back on a sub-page | back to root page (`page = "root"`) | `ui/desk/SettingsScreen.kt:100` |
| Glass Back button in the header | root: `settingsOpen = false`; sub-page: `page = "root"` | `ui/desk/SettingsScreen.kt:148`, `:114-118` |
| Opening a file from another app while Settings is open | `settingsOpen = false` | `ui/AppViewModel.kt:150-152` |
| "Show the welcome again" | `settingsOpen = false`, `onboarded = false` (route becomes `welcome`) | `ui/AppViewModel.kt:2951-2954` |

The glass Back button waits a 300 ms "beat" (`BackBeatMillis`) before calling back, so its press is seen
(`ui/glass/Buttons.kt:325-335`, `ui/glass/Buttons.kt:162`, `ui/glass/Buttons.kt:169-181`).

### Route transition (into and out of Settings)
Settings has route depth 2 (`ui/ClearApp.kt:332-337`), so opening it is a "forward" push from any tab
(depth 0/1) and closing it is a "back" pop. `RouteHost` (`ui/ClearApp.kt:349-399`):
- one `Animatable` p 0→1 on `Fluid.push()` (420 ms × duration, user curve) forward, `Fluid.pop()`
  (360 ms × duration) back (`ui/ClearApp.kt:355-363`, `ui/glass/Motion.kt:151-154`).
- New screen: `translationX = dir * width * 0.24 * (1 - p)`, `alpha = clamp(p * 1.25)`.
- Old screen: `translationX = -dir * width * 0.10 * p`, `alpha = clamp(1 - p * 1.6)`.
- `CompositingStrategy.ModulateAlpha` (`ui/ClearApp.kt:383-394`).
- The desk stays composed but hidden (alpha 0, touches blocked) under Settings (`ui/ClearApp.kt:364-371`).

### Sub-page transition (inside Settings)
`AnimatedContent(page)` (`ui/desk/SettingsScreen.kt:101-112`):
- deeper (target ≠ "root"): dir = +1; back to root: dir = −1.
- enter: `slideInHorizontally(Fluid.push()) { dir * it / 4 }` + `fadeIn(Fluid.quick())` (260 ms × duration).
- exit: `slideOutHorizontally(Fluid.push()) { -dir * it / 10 }` + `fadeOut(Fluid.fade())` (200 ms × duration, easing `Soft` = cubic (0.25, 0.1, 0.25, 1)).
- Specs: `ui/glass/Motion.kt:146-171`.

Page keys: `"root"`, `"licences"`, `"glass"`, `"read-aloud-language"`, `"app-language"`, `"categories"`
(`ui/desk/SettingsScreen.kt:113-118`, `ui/home/HomeScreen.kt:395`). The page is held in plain `remember`
state (not saveable), initialised from `vm.settingsPageRequest ?: "root"`, and the request is cleared in a
`LaunchedEffect(Unit)` (`ui/desk/SettingsScreen.kt:98-99`).

---

## 2. Layout

### Screen frame (root and every sub-page)
Top to bottom, inside a `LazyColumn(fillMaxSize, contentPadding bottom = 32.dp)` (`ui/desk/SettingsScreen.kt:144`):
1. Spacer of status bar height (`windowInsetsTopHeight(statusBars)`) (`:145`).
2. Spacer 14 dp, then `ScreenHeader(eyebrow = null, title, onBack)` (`:146-149`).
3. Sections (heading + panel) repeated.
4. Footer (root only) (`:222`).
5. Spacer of navigation bar height (`:223`).

There is no background of its own: the screen floats over the Aurora wallpaper (`ui/ClearApp.kt:197-199`).
Horizontal safe-drawing insets are applied by the host (`ui/ClearApp.kt:202`). There is no phone/tablet or
landscape branch in this file: the column always fills the width (unclear whether a tablet max width is
applied elsewhere; nothing in `ui/desk/SettingsScreen.kt` limits width).

### ScreenHeader (`ui/desk/Common.kt:172-194`)
- Column, `fillMaxWidth`, padding start 16 dp / end 16 dp.
- Row with `GlassBackButton` (40 dp glass circle, `HeaderButtonSize`, back-arrow glyph 16 dp, a11y label
  `common_back`), padding bottom 18 dp (`ui/desk/Common.kt:176-181`, `ui/glass/Buttons.kt:305`, `:325-335`).
- Title row, padding start 6 dp: title in `ClearType.Display` (weight 600, 42 sp, line 46 sp, tracking −1.0 sp,
  `ui/theme/ClearTheme.kt:285`), colour `hero` = white in both themes, with `glowing` shadow
  (`heroGlow` light `#3A527E` α 0.22, dark `#05061A` α 0.45; offset (0, 2), blur 22)
  (`ui/desk/Common.kt:183-190`, `ui/theme/ClearTheme.kt:126-127`, `:151-152`, `:362`).
- Title text: `home_settings` "Settings" (`strings.xml:74`).

### Section heading — `Section(title, custom)` (`ui/desk/SettingsScreen.kt:446-452`)
- Row, padding start 34 / end 34 / top 24 / bottom 6 dp.
- Title uppercased, `ClearType.Eyebrow` (SemiBold, 11.5 sp, line 14 sp, tracking 1.4 sp: `ui/theme/ClearTheme.kt:292`), colour `inkSoft`.
- When `custom`: trailing "Custom" (`settings_custom`, `strings.xml:1345`) in `ClearType.Label` (Medium 13 sp / 18 sp), `inkSoft`.

### Panel — `Panel { }` (`ui/desk/SettingsScreen.kt:463-470`)
- `WashPanel`, padding horizontal 16 dp, vertical 2 dp, `fillMaxWidth`, shape `RoundedRectangle(22.dp)`.
- 4 dp spacer at top and bottom inside.
- `RoundedRectangle` is a **circular-corner** rounded rect, not continuous (`ui/glass/Shapes.kt:5-14`).
- Wash drawing (`ui/glass/Surfaces.kt:147-155`): clip to shape; background = `clear.glass` tinted by the
  user's glass tint (`glassTint`, alpha × `style.tint`, `ui/glass/Style.kt:195-196`); 1 dp border with a
  vertical gradient rim (top white α 0.70 light / 0.16 dark, bottom white α 0.18 light / 0.03 dark).
  No backdrop blur (deliberate, for scrolling cost).
- `clear.glass`: light white α 0.26, dark `#C9D2FF` α 0.11 (`ui/theme/ClearTheme.kt:132`, `:157`).

### Ink colours (`ui/theme/ClearTheme.kt:87-88`, `:128-130`, `:153-155`)
| Token | Light | Dark |
|---|---|---|
| ink | `#172033` | `#EEF1FF` |
| inkSoft | `#172033` α 0.64 | `#EEF1FF` α 0.68 |
| inkFaint | `#172033` α 0.40 | `#EEF1FF` α 0.44 |

### Accent colours (`Candy`, `ui/theme/ClearTheme.kt:29-45`)
Tomato `#FF5B4F`, Tangerine `#FF9F0A`, Lemon `#FFC21A`, Lime `#34C759`, Mint `#00BFB3`, Sky `#0A84FF`,
Grape `#5E5CE6`, Bubblegum `#FF4F8B`. Same in both themes.

### SettingRow (`ui/desk/SettingsScreen.kt:670-687`)
- Row `fillMaxWidth`, optional divider (when not `first`), `pressable(onClick)`, `heightIn(min = 52.dp)`,
  padding horizontal 16 / vertical 8 dp, vertically centred.
- `SettingIcon`: 30 dp tile, `RoundedRectangle(8.dp)`, solid accent fill, white glyph 17 dp (`:656-662`).
- 14 dp gap.
- Column weight 1: label `ClearType.Body` (Normal 15 sp / 22 sp) `ink`, max 2 lines, ellipsis; optional
  value beneath in `ClearType.Caption` (Normal 11.5 sp / 15 sp) `inkSoft`, 1 line, ellipsis.
- Optional chevron: `LucideIcons.ChevronRight`, 16 dp, `inkFaint`, padding start 4 dp.
- Divider `rowDivider` (`:664-668`): a rect at the top of the row from x = 60 dp to the right edge,
  height 0.6 dp, colour `ink` α 0.08.

### ToggleRow (`ui/desk/SettingsScreen.kt:689-706`)
Same frame as SettingRow (divider, min 52 dp, padding 16/8, 30 dp icon tile, 14 dp gap). Column: label
`Body` `ink` (no line limit), optional body text `Caption` `inkSoft` max 2 lines ellipsis. 12 dp gap, then
`GlassToggle(checked, onChange, accent = Candy.Mint)`. Tapping anywhere on the row flips the value
(`pressable({ onChange(!checked) })`).

### Root page, top to bottom
`ui/desk/SettingsScreen.kt:144-224`. Every row below gives label (string id + English), icon, icon tile
accent, value line, and what it calls.

#### Section "Look & feel" (`settings_look`, `strings.xml:1330`) — `:152-164`
1. **Theme picker** (see Components) — three tiles.
2. **App font picker** — caption "App font" + three tiles.
3. **App language** row: `Globe`, Sky; label `settings_language` "App language" (`strings.xml:474`);
   value = `AppLocale.currentDisplayName(context)` (the chosen language's name in itself, e.g. "Deutsch");
   chevron; opens page `app-language` (`:136`, `:160`).
4. **Liquid glass & motion** row: `Sparkles`, Grape; label `settings_glass_motion` "Liquid glass & motion"
   (`strings.xml:1354`); value "`<glass preset name>` · `<motion preset name>`", each "Custom" when the
   current style matches no preset; chevron; opens page `glass` (`:154-156`, `:161`).
5. **Haptic feedback** toggle: `Smartphone`, Bubblegum; `settings_haptics` "Haptic feedback"
   (`strings.xml:1388`); no body; value `GlassSettings.haptics`; `GlassSettings.updateHaptics` (`:162`).

#### Section "Personalization" (`settings_personalization`, `strings.xml:1352`) — `:166-173`
1. **Your name** row (first): `UserRound`, Tangerine; `settings_your_name` "Your name" (`strings.xml:1683`);
   value = `vm.ownerName` or none if blank; chevron; opens the Your name dialog (`:170`).
2. **Wallpaper picker** — caption "Wallpaper" + three tiles (`:171`).

#### Section "Home" (`settings_home`, `strings.xml:1701`) — `:177-185`
1. **Documents only** toggle (first): `Files`, Sky; `settings_documents_only` "Documents only";
   body `settings_documents_only_body` "Hide notes, lists, voice notes and images from Home"
   (`strings.xml:1702-1703`); value `vm.documentsOnly`; `vm.updateDocumentsOnly` (`:181`).
2. **Categories** row: `SlidersHorizontal`, Grape; `settings_categories` "Categories" (`strings.xml:1704`);
   value = names of the shown chips after All, joined by ", " (none if empty); chevron; opens `categories` (`:179`, `:182`).
3. **Search button beside +** toggle: `Search`, Tangerine; `settings_dock_search` "Search button beside +";
   body `settings_dock_search_body` "Instead of the microphone that records a voice note" (`strings.xml:1706-1707`);
   `vm.dockSearch` / `vm.updateDockSearch` (`:183`).

#### Section "Reading" (`settings_reading`, `strings.xml:1389`) — `:187-199`
1. **Read aloud language** row (first): `AudioLines`, Grape; `settings_read_aloud_language` "Read aloud language"
   (`strings.xml:472`); value = saved TTS language display name, or "System default (<system language>)"
   (`read_aloud_system_default`, `strings.xml:469`); chevron; opens `read-aloud-language` (`:137-139`, `:190`).
2. **Night mode default** toggle: `Moon`, Grape; `settings_open_in_night_mode` "Always open PDFs and documents in night mode";
   body `settings_open_in_night_mode_body` "Open each PDF and document with night mode enabled." (`strings.xml:477-478`);
   value `vm.savedNightMode` re-read on `vm.prefsChanged` (`:135`, `:191`).
3. **Quick Preview** toggle: `PanelsTopLeft`, Sky; `settings_quick_preview` "Quick Preview"; body
   `settings_quick_preview_body` "Files other apps open show in a floating card over them first"
   (`strings.xml:1569-1570`). Note: passed `first = true` although it is the third row, so it draws **no
   divider** above it (`:192`).
4. **Keep copies for Recent** toggle: `Copy`, Mint; `settings_keep_copies` / `_body` (`strings.xml:1686-1687`) (`:193`).
5. **Keep the screen on** toggle: `Sun`, Tangerine; `home_keep_screen_on` "Keep the screen on"; body "Keeps the screen on while you read, for up to 30 minutes without a touch." (`strings.xml:209-210`) (`:194`).
6. **Show the status bar in documents** toggle: `Smartphone`, Sky; `home_status_bar_in_documents` / `_body` (`strings.xml:214-215`) (`:195`).
7. **Show the number of search results** toggle: `Hash`, Mint; `home_search_count` / `_body` (`strings.xml:216-217`) (`:196`).
8. **Keyboard shortcuts** toggle: `SquareTerminal`, Grape; `home_keyboard_shortcuts` / `_body` (`strings.xml:211`, `:213`) (`:197`).

#### Section "Forms" (`settings_forms`, `strings.xml:1390`) — `:201-211`
1. **Your name on comments** row (first): `UserRound`, Sky; `home_author_title` "Your name on comments"
   (`strings.xml:207`); value = `vm.toolPrefs.author` or, when blank, `home_author_hint` "Tap to enter your
   name, to show on your comments" (`strings.xml:208`); chevron; opens the author dialog (`:204-207`).
2. **Offer suggestions** toggle: `TextCursorInput`, Tangerine; `home_offer_suggestions` "Offer words you used
   before when filling in forms" (`strings.xml:204`); no body (`:208`).
3. **Clear suggestions** row: `BrushCleaning`, Tomato; `home_clear_suggestions` "Clear suggestions"
   (`strings.xml:205`); no value, no chevron; `vm.clearFormSuggestions()` (`:209`).

#### Section "About" (`settings_about`, `strings.xml:1391`) — `:213-221`
1. **Show the welcome again** (first): `Compass`, Sky; `settings_show_welcome` (`strings.xml:1550`); no chevron; `vm.showWelcomeAgain()`.
2. **Report a problem or request a feature**: `MessageSquare`, Tomato; `home_report_problem` (`strings.xml:198`);
   chevron; opens the Leaving dialog for `https://github.com/Chethan616/ClearPDF/issues` (`:217`, `:92`).
3. **Source code**: `CodeXml`, Grape; `home_source_code` (`strings.xml:225`); chevron; opens
   `https://github.com/Chethan616/ClearPDF` **directly** with `LocalUriHandler` (no Leaving dialog) (`:218`).
4. **Built with open source**: `ScrollText`, Mint; `licences_row` (`strings.xml:1394`); chevron; opens `licences` (`:219`).

There is **no sponsor / donate row** in Settings (searched `ui/desk/SettingsScreen.kt` whole file).

#### Footer — `AppFooter` (`ui/desk/SettingsScreen.kt:422-443`)
Column, `fillMaxWidth`, padding start 32 / end 32 / top 28 dp, centred:
- `R.drawable.artefact_logo`, 44 dp.
- 8 dp; app name `app_name` "Artefact" (`strings.xml:13`, untranslatable), `BodyStrong` (SemiBold 15 sp), `ink`.
- Version line `home_version` "Version %1$s (engine %2$s)" (`strings.xml:221`), `Caption`, `inkSoft`.
  %1 = `vm.appVersion` (package `versionName`, or "?", `ui/AppViewModel.kt:3359`); %2 = `core.engineVersion()`,
  the Rust `engine_version()` = crate `CARGO_PKG_VERSION` (`engine/mobile/src/lib.rs:259-263`).
- 14 dp; `settings_credits_body` (`strings.xml:1393`), `Caption`, `inkSoft`, centred.
- 8 dp; `home_legal_notice` (`strings.xml:228`), `Caption`, `inkFaint`, centred.
- Long press anywhere on the footer: copies the version line to the clipboard and shows the snackbar
  "Version copied" (`home_version_copied`, `strings.xml:222`) via `vm.tell` (`:431`, `ui/AppViewModel.kt:111-113`).

---

## 3. Components

Shared pieces (documented in their own component docs): `GlassBackButton` / `GlassCircle`
(components/glass-button.md), `WashPanel` (components/wash-panel.md), `GlassToggle`
(components/glass-toggle.md), `GlassDialog` (components/glass-dialog.md), `GlassTextField`
(components/glass-text-field.md), `pressable` (components/pressable.md). Names of those files are set by
the lead; they are not written by this agent.

### pressable (every row and tile)
`ui/glass/Surfaces.kt:176-200`: no ripple; `JellyPress` scale (sinks to `pressedScale`, default
`Fluid.PressedScale` = 0.97, `ui/glass/Motion.kt:183`; tiles use 0.94); haptic `Feel.Tap` on click
(`PRIMITIVE_CLICK` 0.55, fallback `CONTEXT_CLICK`: `ui/glass/Haptics.kt:95`, `:116`); role Button.

### GlassToggle (`ui/glass/Controls.kt:105-170`)
Track 64 × 28 dp capsule, colour lerp(track → accent) by position; track = light `#787878` α 0.2, dark
`#787880` α 0.36. Thumb 40 × 24 dp, travel 20 dp, inset 2 dp. Thumb is glass only while pressed and always
uses `GlassStyle.Default`, not the user's style (`ui/glass/Controls.kt:66`). Haptics `Feel.ToggleOn`
(click 0.8 + tick 0.5 after 40 ms) / `Feel.ToggleOff` (tick 0.7) (`ui/glass/Haptics.kt:98-99`).
Semantics: role Switch, toggleable state. Drag or tap; RTL mirrored.

### Theme picker (`ui/desk/SettingsScreen.kt:472-510`)
- Row, padding start 14 / end 14 / top 12 / bottom 10 dp, gap 12 dp; three equal-weight columns:
  System (label `settings_theme_system` "**Auto**"), Light "Light", Dark "Dark" (`strings.xml:1332-1334`).
- Each column: `pressable(pressedScale = 0.94)`, a11y `contentDescription = label`.
- Tile: `fillMaxWidth`, `aspectRatio(0.78)`; scale `0.96 + 0.04 * lift` where lift animates 0→1 on
  `GlassMotion.pop()` (damping(0.45), stiffness(500)) when selected; border 2.5 dp Sky if selected,
  else 1 dp `ink` α 0.12, shape `RoundedRectangle(18.dp)`; inner padding 4 dp; clip `RoundedRectangle(14.dp)`;
  draws a mini desk.
- Selected tick: 20 dp Sky circle bottom-end, padding 6 dp, white `Check` 13 dp.
- Label under, 8 dp gap: selected `BodyStrong` `ink`, else `Body` `inkSoft`, 1 line.
- Mini desk drawing `drawThemeDesk` (`:625-654`), per theme `dark`:
  - sky vertical gradient: light `#DCD8F6`→`#C9C4EE`, dark `#231A3D`→`#15122A`;
  - bloom radial at (0.85w, 0.15h) radius 0.8w: light `#F2B8E4` α 0.7, dark `#7B4DDB` α 0.7 → transparent;
  - title bar at (0.12w, 0.12h) size (0.5w, 0.06h), radius 0.03h, ink α 0.85 (ink: dark white, light `#1C1733`);
  - card1 at (0.1w, 0.27h) size (0.38w, 0.4h) radius 0.08w: light `#BFE8D2` / dark `#3B6E5A`;
  - card2 at (0.52w, 0.27h) size (0.38w, 0.3h) radius 0.08w: light `#FFFFFF` / dark `#4A3F86`;
  - dock at (0.3w, 0.8h) size (0.4w, 0.1h) radius 0.05h, ink α 0.12 light / 0.22 dark;
  - white dot radius 0.035h at (0.42w, 0.85h).
  - System: light desk, then dark desk clipped to the bottom-right triangle (top-right → bottom-right → bottom-left).
- Tap: `vm.setThemeChoice(choice)` → `theme` state and pref `app/theme` (`ui/AppViewModel.kt:977-983`).
  `ClearTheme(vm.theme)` wraps the app, so the theme changes on the next frame (`ui/ClearApp.kt:125`,
  `ui/theme/ClearTheme.kt:365-373`).

### App font picker (`ui/desk/SettingsScreen.kt:512-556`)
- Caption "App font" (`settings_app_font`, `strings.xml:1691`), `Label`, `inkSoft`, padding start 18 / end 18 / top 6 dp.
- Row, padding start 14 / end 14 / top 8 / bottom 10 dp, gap 12 dp; three tiles:
  Outfit (`font_outfit`), Plus Jakarta Sans (`font_jakarta`), System (`settings_font_system`) (`strings.xml:1688-1692`).
- Tile: height 64 dp, border as theme tiles (`RoundedRectangle(18.dp)`, no clip, no scale lift), shows "Aa"
  (`font_sample`) in that family, SemiBold 26 sp, `ink`. Selected tick 18 dp Sky circle, padding 6 dp, `Check` 12 dp.
- Label under: selected `BodyStrong`/`ink`, else `Body`/`inkSoft`, 1 line, ellipsis.
- Tap: `AppFont.update(context, font)` → `AppFont.choice` + pref `app/uiFont` (`ui/theme/ClearTheme.kt:247-264`).
  `ClearType`'s interface styles read `AppFont.choice`, so all UI text re-renders in the new face at once
  (`ui/theme/ClearTheme.kt:310-316`).

### Wallpaper picker (`ui/desk/SettingsScreen.kt:558-623`)
- Caption "Wallpaper" (`settings_wallpaper`, `strings.xml:1347`), `Label`, `inkSoft`, padding start 18 / top 10 dp.
- Row, padding start 14 / end 14 / top 8 / bottom 12 dp, gap **10** dp; three tiles: Aurora, Liquid,
  Gallery (`settings_wallpaper_aurora/_liquid/_custom`, `strings.xml:1348-1350`).
- Tile: `aspectRatio(0.62)`, border as theme tiles, padding 4 dp, clip `RoundedRectangle(14.dp)`.
  - Aurora: vertical gradient (same sky as the theme desk), plus radial `#B36BFF` α 0.55 at (0.8w, 0.2h)
    r 0.7w and radial `#5AA9FF` α 0.45 at (0.15w, 0.85h) r 0.7w (`:603-607`).
  - Liquid: `R.drawable.wallpaper_liquid_dark` / `wallpaper_liquid_light` by theme, crop (`:596-597`).
  - Gallery: the saved custom picture (crop), or when none: `ink` α 0.06 fill with `ImagePlus` 26 dp `inkSoft` (`:598-602`).
- Badges: selected → 20 dp Sky circle with white `Check` 13 dp; Gallery not selected but has a picture →
  22 dp black α 0.45 circle with white `Pencil` 13 dp (`:609-616`).
- Tap Aurora/Liquid: `GlassSettings.updateWallpaper(context, w)` (pref `glass/wallpaper`) (`ui/glass/Style.kt:73-76`).
- Tap Gallery: always launches the system photo picker (`PickVisualMedia`, `ImageOnly`) — even if Gallery is
  already chosen (`:584-588`). On a pick: `GlassSettings.setCustomWallpaper` on `Dispatchers.IO`: decodes
  with `ImageDecoder`, scales so the long side ≤ 1600 px, software allocator, writes JPEG quality 90 to
  `filesDir/wallpaper_custom.jpg`, then on Main sets `customWallpaper` and wallpaper = Custom
  (`ui/glass/Style.kt:82-100`). On failure: Android `Toast` "Couldn't use that picture"
  (`settings_wallpaper_failed`, `strings.xml:1351`) (`:570-574`). Cancelled pick: nothing.

### Your name dialog (`ui/desk/SettingsScreen.kt:225-232`)
`GlassDialog` title "Your name", icon `UserRound`, accent Tangerine; confirm "Done" (`common_done`), dismiss
"Cancel". Body: `GlassTextField` prefilled with `vm.ownerName`, hint `settings_your_name_hint` "Shown above
Today's greeting" (`strings.xml:1684`). Done → `vm.updateOwnerName(name)` (trimmed, pref `app/ownerName`)
(`ui/AppViewModel.kt:3214-3220`). Used by Today's greeting (`ui/home/DeskPages.kt:605`).

### Author dialog (`ui/desk/SettingsScreen.kt:239-246`)
`GlassDialog` title "Your name on comments", icon `UserRound`, accent Sky; confirm "OK" (`common_ok`),
dismiss "Cancel". Field prefilled with `vm.toolPrefs.author`, hint `common_your_name` "Your name"
(`strings.xml:37`). OK → `toolPrefs.author = name.trim()` (pref `tools/author`,
`ui/viewer/ToolPrefs.kt:121-124`) and `vm.prefsChanged++`.

### Leaving dialog (`ui/desk/SettingsScreen.kt:233-238`)
Title `home_leaving_title` "Leaving Artefact", icon `ExternalLink`, accent Sky; body `home_leaving_body`
"This opens a web page in your browser." (`Body`, `inkSoft`); confirm "Continue" → opens URL; dismiss "Cancel"
(`strings.xml:199-201`).

### Categories page (`ui/desk/SettingsScreen.kt:249-289`)
- Header "Categories"; intro `settings_categories_body` "Choose which categories Home shows, and in what
  order." (`strings.xml:1705`), `Body`, `inkSoft`, padding horizontal 30 / vertical 10 dp.
- One Panel; one row per category in `vm.categoryOrder` (All is never listed).
- Row: divider (when i > 0) colour `ink` α 0.08; `heightIn(min = 56.dp)`; padding start 16 / end 12 / top 6 /
  bottom 6 dp. Icon tile (the category's icon, accent by `ordinal % 8` from
  [Sky, Mint, Tomato, Grape, Tangerine, Bubblegum, Lime, Sky]); 14 dp; name `Body`, `ink` if shown else
  `inkFaint`, 1 line; Up button; Down button; 6 dp; `GlassToggle(shown, accent = Mint)`.
- Row itself is **not** pressable (only the arrows and the toggle react).
- `MoveButton` (`:291-301`): 40 dp circle, `pressable` only when enabled; icon `ChevronUp`/`ChevronDown`
  20 dp, `inkSoft` when enabled, `ink` α 0.18 when not; a11y "Move up: <name>" / "Move down: <name>"
  (`settings_move_up/down`, `strings.xml:1708-1709`), `disabled()` semantics when at the end.
- Up/Down → `vm.moveCategory(f, ∓1)` (pref `app/deskCategories`, comma list of enum names);
  toggle → `vm.setCategoryShown` (pref `app/deskHidden`, string set) (`ui/AppViewModel.kt:3276-3291`).
- Category list and default order: Notes, To-Do, PDFs, Docs, Sheets, Slides, Images, Audio with icons
  SquarePen, ListChecks, FileText, FilePenLine, Sheet, Presentation, Images, AudioLines
  (`ui/home/HomeScreen.kt:101-111`; chip labels `strings.xml:1429-1433`, `:1645-1647`).
- Order merge for categories added later: `categoryOrder()` (`ui/home/HomeScreen.kt:168-183`).

### Read aloud language page (`ui/desk/SettingsScreen.kt:347-420`)
- Header "Read aloud language"; intro `settings_read_aloud_language_body` "Choose the language used when
  reading documents aloud." (`strings.xml:473`).
- Section "Read aloud" (`common_tool_read_aloud`, `strings.xml:44`).
- Panel rows:
  1. "System default (<Locale.getDefault() display name>)", icon `AudioLines`, Sky; value "Selected"
     (`read_aloud_language_selected`, `strings.xml:470`) when nothing saved; tap removes pref `readAloud/lang`.
  2. While the TTS engine starts: caption "Loading available languages…" (`read_aloud_languages_loading`,
     `strings.xml:471`), `Caption`, `inkSoft`, padding 18/12 dp.
  3. If TTS fails or lists none: "Read aloud needs a text-to-speech voice on this phone."
     (`read_aloud_no_voice`, `strings.xml:464`).
  4. Else one row per voice locale, sorted by display name (lower-cased, current locale), excluding
     `Locale.ROOT`, blank and "und", de-duplicated by language tag (`:362-365`). Selected row: icon `Check`,
     Sky, value "Selected"; others `AudioLines`, Grape. Tap saves the tag to `readAloud/lang`.
     A locale equal to the system tag also shows Selected when nothing is saved (`:400`).
  5. "Voice settings" (`read_aloud_voice_settings`, `strings.xml:485`), `Settings` icon, Mint: starts
     `Intent("com.android.settings.TTS_SETTINGS")` with `FLAG_ACTIVITY_NEW_TASK`, failures ignored (`:410-415`).
- A `TextToSpeech` instance is created on entry and shut down on leave (`:357-372`).
- The reader reads the same pref when speaking (`ui/viewer/ReadAloud.kt:194`, `:437`).

### App language page
See `22-languages.md`. Summary: "System default (<name>)" row then one row per supported tag with its
native name; tap calls `AppLocale.select` (`ui/desk/SettingsScreen.kt:303-345`).

### Licences page (`ui/desk/SettingsScreen.kt:708-818`)
- Header "Open-source licences" (`home_licences`, `strings.xml:224`); intro `licences_intro` (`strings.xml:1395`),
  `Body`, `inkSoft`, padding 30/10 dp.
- Groups, each a Section heading + Panel: Document engines, Interface, Typefaces, Icons and art, Data,
  Platform (`licences_engines/_interface/_type/_art/_data/_platform`, `strings.xml:1396-1401`).
- Entry rows (`:787-811`): divider between entries is a 0.5 dp box, padding start 18 dp, `ink` α 0.08.
  Entry column `pressable` toggles expansion (only one open at a time, keyed by name); padding 18/12 dp.
  Name `BodyStrong` `ink`; role `Caption` `inkSoft`; a 36 dp `pressable` box with `ArrowUpRight` 18 dp
  `inkSoft` (a11y "<name> source", `licences_source`) that opens the source URL directly; terms in
  `Caption` at 11.5 sp `inkFaint`, padding top 2 dp. Expanded: the licence text read from
  `assets/licences/<file>` (or `licences_text_at_source` "The full licence text is with its source." when
  there is no file or it fails), `Caption` at 11 sp / line 15 sp, `inkSoft`, padding top 10 dp. No animation on expand.
- Full credit list (name · role string · terms · URL · asset file): `ui/desk/SettingsScreen.kt:727-771`.
  | Group | Entries |
  |---|---|
  | Document engines | PdfCraft, WordCraft, DeckCraft, GridCraft, LightCraft (storytold, MIT OR Apache-2.0), Ocrs (Robert Knight; models CC-BY-SA-4.0) |
  | Interface | PdfCraft for Android, AndroidLiquidGlass (Apache-2.0, Kyant0), AndroidLiquidGlassView (MIT, QmDeve), Jetpack Compose/AndroidX/coroutines, UniFFI (MPL-2.0), JNA (Apache-2.0) |
  | Typefaces | Outfit, Plus Jakarta Sans, Bricolage Grotesque, Fraunces, DM Serif Display, Doto, Dancing Script, Source Sans 3/Source Serif 4, Inter/JetBrains Mono, Carlito, Caladea, Liberation, DejaVu Math TeX Gyre, Ubuntu Light |
  | Icons and art | Lucide (ISC), bot-avatars (MIT, Jakub Antalik) |
  | Data | PDFium font data (BSD-3), Adobe CMaps (BSD-3) |
  | Platform | Rust and its crates (`root_licence_rust_terms`) |

### Dead code
`Choice(label, content)` (`ui/desk/SettingsScreen.kt:454-461`) is defined but never called. Several imports
(`GlassTabs`, `GlassTab`, `GlassCard`, `GlassCircle`, `GlassIcon`, `GlassRow`) are unused in this file.

---

## 4. Interactions and motion

- Scrolling: plain `LazyColumn`, default fling and overscroll (`ui/desk/SettingsScreen.kt:144`). No nested scroll.
- Rows/tiles: `JellyPress` sink and soft return (`ui/glass/Press.kt:305-320`), no bounce.
- Theme tile lift: `GlassMotion.pop()` spring = damping `MotionSettings.damping(0.45)`, stiffness
  `MotionSettings.stiffness(500)`, threshold 0.0005 (`ui/glass/Motion.kt:213`) — follows the user's motion settings.
- Sub-page and route transitions: see section 1.
- Dialog appear: `GlassMotion.morph()` in, `Fluid.dismiss()` out (`ui/glass/Overlays.kt:124`).
- Keyboard: dialogs use `imePadding()` (`ui/glass/Overlays.kt:125`). No keyboard shortcuts on this screen.
- Haptics: `Feel.Tap` on every pressable; toggles' own feel. All suppressed when Haptic feedback is off
  (`ui/glass/Haptics.kt:64`, `:74`, `:136`).

---

## 5. State — every preference this screen reads or writes

SharedPreferences files: `app` (`ui/AppViewModel.kt:809`), `glass` (`ui/glass/Style.kt:64`,
`ui/glass/Motion.kt:64`), `tools` (`ui/viewer/ToolPrefs.kt:45`), `readAloud`
(`ui/desk/SettingsScreen.kt:137`). No DataStore is used.

| Setting | Control | File / key | Type | Default | Effect when changed | Cite |
|---|---|---|---|---|---|---|
| Theme | 3 tiles | app / `theme` | String enum System/Light/Dark | System ("Auto") | App re-themes at once | `ui/AppViewModel.kt:977-983` |
| App font | 3 tiles | app / `uiFont` | String enum Outfit/Jakarta/System | Outfit | All UI text re-renders | `ui/theme/ClearTheme.kt:247-264` |
| App language | page | system per-app locale (13+) or app / `appLanguage`; legacy `clearpdf_onboarding/selected_locale` | tag | "" (system) | Activity recreated | `ui/utils/AppLocale.kt:14-50` |
| Glass style | page | glass / `blur` … `highlight` | floats/bools | see doc 21 | see doc 21 | `ui/glass/Style.kt:124-167` |
| Motion style, curve, duration | page | glass / `motion_*` | | see doc 21 | see doc 21 | `ui/glass/Motion.kt:90-128` |
| Haptic feedback | toggle | glass / `haptics` | Boolean | true | All haptics on/off at once | `ui/glass/Style.kt:110`, `:145`, `:169-172` |
| Your name | dialog | app / `ownerName` | String | "" | Today greeting | `ui/AppViewModel.kt:3214-3220` |
| Wallpaper | 3 tiles | glass / `wallpaper` | String enum Aurora/Liquid/Custom | Aurora | Wallpaper swaps | `ui/glass/Style.kt:67`, `:73-76`, `:147-149` |
| Custom wallpaper image | picker | file `filesDir/wallpaper_custom.jpg` | JPEG | none | | `ui/glass/Style.kt:65`, `:82-107` |
| Documents only | toggle | derived: all of Notes, Todo, Images, Audio in `deskHidden`; writing also sets `dockSearch` | | false | hides those chips/cards, turns dock search on/off with it | `ui/AppViewModel.kt:3293-3301`, `ui/home/HomeScreen.kt:125` |
| Category order | Categories page | app / `deskCategories` | comma list | enum order | chips reorder | `ui/AppViewModel.kt:3259-3291` |
| Hidden categories | Categories page | app / `deskHidden` | String set | empty | chips/cards hidden | `ui/AppViewModel.kt:3263-3280` |
| Search button beside + | toggle | app / `dockSearch` | Boolean | false | dock's second button becomes Search (also forced when Audio hidden) | `ui/AppViewModel.kt:3304-3310`, `ui/home/CreateDock.kt:279` |
| Read aloud language | page | readAloud / `lang` | tag or absent | absent (system) | next speech uses it | `ui/desk/SettingsScreen.kt:389`, `:405`; `ui/viewer/ReadAloud.kt:194` |
| Night mode default | toggle | app / `nightMode` | Boolean | false | also sets the open document's night mode now; bumps `prefsChanged` | `ui/AppViewModel.kt:915-917`, `:942-948` (state at `:916`, setter at `:943`) |
| Quick Preview | toggle | app / `quickPreview` | Boolean | true | QuickPreviewActivity reads it on next open | `ui/AppViewModel.kt:2917-2923`, `preview/QuickPreviewActivity.kt:87` |
| Keep copies for Recent | toggle | app / `keepCopies` (`DocumentFiles.KEEP_COPIES`) | Boolean | false | turning off prunes kept copies now (`refreshRecents` → `pruneCopies`) | `ui/AppViewModel.kt:2931-2939`, `engine/DocumentFiles.kt:254`, `ui/AppViewModel.kt:115-123` |
| Keep the screen on | toggle | app / `keepScreenOn` | Boolean | false | with a document open, screen kept on until 30 min without touch | `ui/AppViewModel.kt:958-965`, `MainActivity.kt:154` |
| Status bar in documents | toggle | app / `statusBarInDocuments` | Boolean | false | viewer layout | `ui/AppViewModel.kt:989-995`, `ui/viewer/ViewerScreen.kt:109`, `ui/ClearApp.kt:304` |
| Search result count | toggle | app / `searchCount` | Boolean | false | Find shows "3 of 12" | `ui/AppViewModel.kt:1001-1007`, `ui/viewer/ViewerScreen.kt:454` |
| Keyboard shortcuts | toggle | app / `keyboardShortcuts` | Boolean | false | viewer key handling | `ui/AppViewModel.kt:968-974`, `:634` |
| Author name | dialog | tools / `author` | String | "" | put on new annotations | `ui/viewer/ToolPrefs.kt:121-124` |
| Form suggestions | toggle | app / `formSuggestions` | Boolean | true | form fields offer up to 3 earlier words | `ui/AppViewModel.kt:3717-3735`, `ui/viewer/Forms.kt:144` |
| Clear suggestions | row | removes app / `suggestions` (newline list, ≤ 200) | | | snackbar "Suggestions cleared" (`msg_suggestions_cleared`, `strings.xml:1218`) | `ui/AppViewModel.kt:3738-3741` |
| Show welcome again | row | app / `onboarded` set false in memory only | | | onboarding shows; finishing it writes `onboarded=true` | `ui/AppViewModel.kt:2941-2954` (`onboarded` at `:2942`) |

Notes:
- Every ViewModel setting is `mutableStateOf`, written with `apply()` (async). Process death: all persist.
- `GlassSettings` / `MotionSettings` / `AppFont` are global singletons loaded in `GlassSettings.load` by every
  entry point (`MainActivity.kt:91`, `preview/QuickPreviewActivity.kt:79`, `widget/WidgetPickActivity.kt:99`,
  widgets) (`ui/glass/Style.kt:124-152`).
- `prefsChanged` is the refresh signal for values outside Compose state (`ui/AppViewModel.kt:3345-3346`).
- The sub-page is not saved across process death or rotation-with-recreate (plain `remember`), but
  MainActivity handles rotation itself (`manifest:99` configChanges), so rotation keeps it.

---

## 6. Backend

- No Rust engine calls except `engineVersion()` for the footer (`ui/desk/SettingsScreen.kt:427`).
- Android APIs: SharedPreferences; `PickVisualMedia` photo picker; `ImageDecoder`/`Bitmap.compress` on IO;
  `TextToSpeech` (voice list); `Intent("com.android.settings.TTS_SETTINGS")`; `LocalUriHandler.openUri`
  (browser); `LocaleManager.applicationLocales` (13+) / `Activity.recreate()` (<13); clipboard.
- Errors: wallpaper failure → Toast; TTS failure → caption; intents wrapped in `runCatching`.

---

## 7. Edge cases

- Empty name: value line hidden for Your name; author row shows the hint instead.
- All categories hidden: Categories row has no value line (`ifEmpty { null }`, `:182`).
- Custom glass/motion: row value shows "Custom" for that half.
- Custom wallpaper file missing at load: wallpaper falls back to Aurora (`ui/glass/Style.kt:148-149`).
- Pre-Android 12: glass blur missing; `legacyFrost` paints a frost (`ui/glass/Style.kt:205-220`) — wash
  panels here are not affected (no backdrop).
- Large font: labels wrap to 2 lines (SettingRow) or unlimited (ToggleRow); rows grow (min heights only).
- RTL: rows are Rows (mirror automatically); `GlassToggle` handles RTL (`ui/glass/Controls.kt:110`, `:161-163`).
  Arabic is a supported locale (see doc 22).
- Dark mode: all colours via `clear` tokens; Liquid wallpaper thumb swaps drawable.

---

## 8. Screenshots
To be filled on the second pass (`../screenshots/` currently holds only an empty `motion/` folder).

---

## 9. Rust port notes

| Kotlin piece | rust-glass widget | Notes |
|---|---|---|
| LazyColumn page | `scroll` + `list` | needs status/nav bar inset spacers |
| ScreenHeader + GlassBackButton | `button` (round glass) | 300 ms beat before Back fires |
| Section heading | plain text | |
| Panel (WashPanel) | `panel` | must be a *wash* (tint + gradient rim), no blur |
| SettingRow / ToggleRow | `list` row + `press` + `toggle` | icon tile 30 dp r8; divider from x = 60 dp |
| GlassToggle | `toggle` + `thumb` | thumb glass uses Default style always |
| Theme / font / wallpaper tiles | MISSING: a "picker tile" (bordered card + tick badge + custom drawing). Build from `press` + custom paint | |
| Your name / author / leaving dialogs | `dialog` + `text_edit` | |
| Category move arrows | `button` | disabled state |
| Licences accordion | `collapsing` | no animation in Kotlin |
| Snackbar "Version copied" | `toast` | |
| Sub-page slide | MISSING: an `AnimatedContent`-style page transition helper (slide ¼ in, ⅒ out + fades) | |
| Photo picker, TTS list, per-app locale, TTS settings intent | platform layer, not rust-glass | MISSING in rust-glass |
| Clipboard long-press copy | MISSING (platform clipboard) | |
