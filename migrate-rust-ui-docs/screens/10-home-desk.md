# 10 Home: the desk

All paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` (so `engine/*.kt` is the Kotlin bridge package). The Rust engine is written as `D:\clearPDF_V2\engine\...`. Strings are in `android/app/src/main/res/values/strings.xml`.
Component links point at `../components/*.md`. Those files are written by other agents, so a name may differ slightly. Look in the components index.

## 1. Purpose

The desk is the home screen. It shows the Artefact mark, a menu button, a big title that changes with the chosen filter chip, a row of filter chips, and then every note, list, voice memo, picture and recent document as a two-column bento of pastel cards (`ui/home/HomeScreen.kt:228-234`). The create dock (+ and mic) floats over it (see `11-create-dock.md`).

Route. The app shell picks one route at a time (`ui/ClearApp.kt:167-173`). The desk is route `"Home"` (`HomeTab.Home.name`), shown when the welcome pages are done, Settings is shut, no note is open, `vm.homeTab == HomeTab.Home` and `vm.deskPages` is empty (`ui/ClearApp.kt:167-173`, `ui/ClearApp.kt:210`). If `vm.deskPages` is not empty the route is `"page:" + last page` (Today or Thoughts, section 4.6).

Entry points:
- App start after onboarding (`ui/ClearApp.kt:168-172`). `HomeTab` defaults to `Home` (`ui/AppViewModel.kt:3198`).
- Back from Files or Tools: system Back sets `homeTab = Home` (`ui/ClearApp.kt:163`); the Back button in their headers does the same (`ui/desk/FilesScreen.kt:149`, `ui/desk/ToolsScreen.kt:109`).
- Back from a desk page (`ui/ClearApp.kt:165`, `ui/AppViewModel.kt:3233-3235`).
- Closing a note, a document or Settings returns to whatever route is left, normally the desk.
- `openDeskPage` always sets `homeTab = Home` (`ui/AppViewModel.kt:3226-3230`).

Exits:
- Tap a note, list or mind-map card: `vm.openNote = id` (note editor) (`ui/home/HomeScreen.kt:333-342`).
- Tap the "Thought of the day" note: opens the Thoughts desk page (`ui/home/HomeScreen.kt:341`).
- Tap a document card: opens the document in the viewer (`FileRow.open`, `ui/home/Cards.kt:709`).
- Files / Pdf / Recent / Snapshots cards: Files screen (`ui/home/HomeScreen.kt:356-363`).
- Header menu: Today, Thought of the day, Files, Tools, Import audio, theme, Settings (`ui/home/HomeScreen.kt:417-429`).
- Chip long-press "Arrange categories": Settings on its Categories page (`ui/home/HomeScreen.kt:386-389`).
- The dock's fan items (see `11-create-dock.md`).
- System Back on the desk with nothing open: no desk handler is registered for that case (`ui/ClearApp.kt:162-165`). The activity's default Back runs (leaves the app). The dock registers Back only while its fan or recorder is open (`ui/home/CreateDock.kt:187-188`).

## 2. Layout

### 2.1 Stack, back to front

| Layer | What | Source |
|---|---|---|
| 1 | Wallpaper: `Aurora(mood)`; mood `AuroraMoods.Desk` on the desk (blooms at fixed offsets, painting `R.drawable.sky_desk`). Not drawn while a document fully covers the desk. | `ui/ClearApp.kt:178-198`, `ui/glass/Backdrops.kt:82-84`, `ui/glass/Backdrops.kt:111-122` |
| 2 | Screens box: full size, horizontal safe-drawing insets as padding, holds `RouteHost`. | `ui/ClearApp.kt:200-212` |
| 3 | The desk grid (this screen). | `ui/home/HomeScreen.kt:289-378` |
| 4 | Pop-ups of the desk: note actions menu, name sheet, chip menu. | `ui/home/HomeScreen.kt:381-391` |
| 5 | Chrome: create dock, toasts. | `ui/ClearApp.kt:253-283` |
| 6 | File menu (`vm.fileMenu`), file dialogs, spinner, dialogs. | `ui/ClearApp.kt:286-298` |

The desk stays composed (invisible, touch-blocked, alpha 0) under Files, Tools, notes and Settings so coming back rebuilds nothing (`ui/ClearApp.kt:364-373`, `ui/ClearApp.kt:378-384`).

### 2.2 The grid

`LazyVerticalStaggeredGrid` (`ui/home/HomeScreen.kt:290-314`):

| Property | Value | Source |
|---|---|---|
| Columns | Fixed 2 (phone and tablet alike) | `HomeScreen.kt:291` |
| Content padding | start 16 dp, end 16 dp, top 0, bottom `DeskDockClearance + 40 dp` = 128 + 40 = 168 dp | `HomeScreen.kt:226`, `HomeScreen.kt:311` |
| Vertical item spacing | 12 dp | `HomeScreen.kt:312` |
| Horizontal spacing | 12 dp | `HomeScreen.kt:313` |
| Backdrop throttle | glass in the grid re-samples the wallpaper at most 10 times a second while scrolling (`throttleBackdrops { grid.isScrollInProgress }`) | `HomeScreen.kt:293-294` |
| Drag modifier | `deskDragging(...)` (section 4.3) | `HomeScreen.kt:296-310` |

Items, top to bottom:

1. `"top"` full line: a spacer the height of the status bar, then `DeskHeader` (`HomeScreen.kt:315-320`).
2. `"title"` full line: `DeskTitle` (`HomeScreen.kt:321`).
3. `"chips"` full line: `FilterChips` (`HomeScreen.kt:322-324`).
4. The cards, keyed by `DeskItem.key` (`HomeScreen.kt:325-374`).
5. If there are no cards: `"empty-<filter>"` full line, `DeskEmpty` (`HomeScreen.kt:375-377`).

There is no top bar that stays put: the header, title and chips scroll away with the cards.

### 2.3 Header (`DeskHeader`)

`ui/home/HomeScreen.kt:397-431`.

| Element | Value |
|---|---|
| Row | full width, padding start 6 dp, top 14 dp, end 4 dp (on top of the grid's 16 dp), vertically centred (`HomeScreen.kt:403`) |
| Mark | `R.drawable.artefact_mark`, content description `app_name` "Artefact", tinted `clear.hero` (white in both themes, `ui/theme/ClearTheme.kt:126`, `:151`), 56 dp wide x 50 dp tall (`HomeScreen.kt:404-408`). Not tappable. |
| Spacer | weight 1 |
| Menu button | `HeaderGlassButton`: a 40 dp `GlassCircle` (`ui/glass/Buttons.kt:305-311`), label `common_more_options` "More options", glyph `FourDots` (`HomeScreen.kt:410-414`). |

`FourDots` (`ui/home/Cards.kt:726-742`): 16 dp canvas, four circles of radius 2 dp at (±4.2 dp, ±4.2 dp) from centre, colour = the glass button's ink (`LocalGlassInk`), else `clear.ink`.

The menu is `GlassMenu(anchor = button bounds)`. Because the anchor is a 40 dp round button, `GlassMenu` turns into the drip morph (`MorphButtonSurface`): the button's glass becomes the menu (`ui/glass/Overlays.kt:358-362`, `ui/glass/MorphButton.kt:162-166`). See `../components/morph-button.md`.

Header menu items, in order (`HomeScreen.kt:417-429`):

| # | Label (id, English) | Icon (Lucide name → Material) | Action | Shown when |
|---|---|---|---|---|
| 1 | `today_title` "Today" | `Sun` → Rounded.LightMode | `vm.openDeskPage(DeskPage.Today)` | always |
| 2 | `thought_title` "Thought of the day" | `Sparkles` → Rounded.AutoAwesome | `vm.openDeskPage(DeskPage.Thoughts)` | always |
| 3 | `home_tab_files` "Files" | `FolderOpen` | `vm.homeTab = Files` | always |
| 4 | `home_tab_tools` "Tools" | `Wrench` → Rounded.Build | `vm.homeTab = Tools` | always |
| 5 | `voice_import` "Import audio" | `Mic` | `vm.pickAudio()` | Audio category not hidden |
| 6 | `home_theme_light` "Light theme" (in dark) / `home_theme_dark` "Dark theme" (in light) | `Sun` / `Moon` → Rounded.DarkMode | `vm.setThemeChoice(Light / Dark)` | always (the other theme) |
| 7 | `home_settings` "Settings" | `Settings` | `vm.settingsOpen = true` | always |

Icon mapping is in `ui/AppIcons.kt` (for example `Sun` line 158, `Sparkles` 149, `Wrench` 167, `Moon` 120).

### 2.4 Title (`DeskTitle`)

`ui/home/HomeScreen.kt:445-486`.

- Box: full width, padding start 6 dp, top 20 dp (`HomeScreen.kt:456`).
- Text: `stringResource(filter.title)`, colour `clear.hero` (white), with `glowing`: a text shadow of `heroGlow` at offset (0, 2) px, blur 22 px (`ui/theme/ClearTheme.kt:367`). Light `heroGlow` = #3A527E at 22 % alpha; dark = #05061A at 45 % (`ClearTheme.kt:127`, `:152`). One line, no soft wrap (`HomeScreen.kt:477-483`).
- Size: one size for every chip shown. Start at 44 sp (`ClearType.DeskTitleSize`) and step down 1 sp at a time, not below 24 sp, until the widest title of all shown chips fits the width at its own face (`HomeScreen.kt:457-465`).
- Box height: `DeskTitleLine` (50 sp) in dp + 10 dp, so nothing below moves when the chip changes (`HomeScreen.kt:466-467`).
- Change: `AnimatedContent`. Enter = slide up from +1/3 of its height on `Fluid.push()` (420 ms, user easing) plus fade in on `Fluid.quick()` (260 ms). Exit = slide up to -1/4 on `Fluid.quick()` plus fade out on `Fluid.fade()` (200 ms, easing (0.25, 0.1, 0.25, 1)) (`HomeScreen.kt:468-475`, `ui/glass/Motion.kt:141-171`). The user easing defaults to UIKit drawer (0.32, 0.72, 0, 1) and durations are multiplied by Settings ▸ motion duration (`ui/glass/Motion.kt:54`, `:70`, `:148`).

Title text and face per filter (`HomeScreen.kt:101-111`, `HomeScreen.kt:433-443`, `ui/theme/ClearTheme.kt:336-346`). All 44/50 sp before fitting.

| Filter | Title id → English | Face | Tracking |
|---|---|---|---|
| All | `desk_title_all` "Your Artefacts" | UI font (Outfit by default) weight 500 | -1.0 sp |
| Notes | `desk_title_notes` "Your Notes" | Fraunces 600, SOFT 50, opsz 72 | -0.8 sp |
| Todo | `desk_title_todo` "To-Do Lists" | Doto (weight 800, ROND 60) | 0 |
| Pdfs | `desk_title_pdfs` "Your PDFs" | DM Serif Display | -0.8 sp |
| Word | `desk_title_word` "Your Docs" | DM Serif Display italic | -0.6 sp |
| Sheets | `desk_title_sheets` "Your Sheets" | Bricolage Grotesque 650, width 75, opsz 72 | -0.4 sp |
| Slides | `desk_title_slides` "Your Slides" | Fraunces 900, SOFT 0, opsz 72 | -1.2 sp |
| Images | `desk_title_images` "Your Images" | Plus Jakarta Sans 300 italic | -1.4 sp |
| Audio | `desk_title_audio` "Voice Notes" | Bricolage Grotesque 300, width 100, opsz 72 | -1.0 sp |

Line-height style for all display faces: centred, trimmed both ends (`ClearTheme.kt:234-237`).

### 2.5 Filter chips (`FilterChips`, `DeskChip`)

`ui/home/HomeScreen.kt:488-562`.

- `LazyRow` measured 16 dp wider on each side than the grid column and shifted left 16 dp, so it runs to the screen edges (`HomeScreen.kt:497-501`).
- Padding top 16 dp, bottom 10 dp (`HomeScreen.kt:502`).
- `chipRowFade()` (`HomeScreen.kt:519-540`): the row's layer is drawn 14 dp taller above and below (so a swelling chip is not clipped) yet takes only its own height; it is drawn offscreen and masked with a horizontal gradient (`DstIn`): transparent at the edge, 35 % black at 0.35 x 44 dp, opaque from 44 dp in; mirrored at the right edge. Then 14 dp vertical padding inside.
- Content padding horizontal 20 dp; chip spacing 10 dp (`HomeScreen.kt:504-505`).
- One chip per `vm.deskChips` = All, then the categories in the user's order, minus hidden ones (`ui/AppViewModel.kt:3269-3271`). Keyed by the enum name and animated with `animateItem()` when the list changes (`HomeScreen.kt:507-512`).

`DeskChip` (`HomeScreen.kt:546-562`):

| Property | Value |
|---|---|
| Component | `GlassChip` (`ui/glass/Buttons.kt:268-296`), see `../components/glass-chip.md` |
| Height | 46 dp |
| Content padding | 22 dp horizontal |
| Fill | `Candy.Chip` #EEF27E at alpha 0.94 x `lit`; `lit` animates 0→1 on `Fluid.quick()` (260 ms) when chosen |
| Label | `ClearType.Body` (UI font, normal, 15 sp/22) at 16 sp; colour #1C2433 when chosen, else `clear.ink` (light #172033, dark #EEF1FF) |
| Tap haptic | `Feel.Tick` |
| Long press | every chip except All: `Feel.Press`, then the chip menu at the chip's window bounds (`HomeScreen.kt:323`, `:513`) |

Chip labels (`HomeScreen.kt:101-111`): All "All", Notes "Notes", Todo "To-Do", Pdfs "PDFs", Word `kind_short_word` "Docs", Sheets `kind_short_sheets` "Sheets", Slides `kind_short_slides` "Slides", Images "Images", Audio "Audio".

Chip menu (`HomeScreen.kt:383-391`): `GlassMenu` at the chip's bounds (a wide capsule, so it opens as the plain glass popover, not the drip morph, `ui/glass/MorphButton.kt:162-166`):

| Label | Icon | Action |
|---|---|---|
| `desk_hide_category` "Hide this category" | `EyeOff` → Rounded.VisibilityOff | `vm.setCategoryShown(f, false)` |
| `desk_arrange_categories` "Arrange categories" | `SlidersHorizontal` → Rounded.Tune | `vm.settingsPageRequest = "categories"`, `vm.settingsOpen = true` |

When the chosen category is hidden the desk returns to All (`HomeScreen.kt:240`).

### 2.6 Which cards show (`deskItems`)

`ui/home/HomeScreen.kt:191-223`.

Notes are sorted pinned first, then newest `updated` first (`HomeScreen.kt:197`). A note's category: List → To-Do, Voice → Audio, Text and Map → Notes (`HomeScreen.kt:184-189`).

All (`HomeScreen.kt:199-208`):
1. Every note whose category is not hidden, as `DeskItem.Of`.
2. If there are recent rows: `Recent` inserted at index `min(1, size)`.
3. `Files` at `min(3, size)` (always).
4. If Images is not hidden and any note has pictures: `Highlights` at `min(4, size)`.
5. If any recent row is a scan (`name` starts with "Scan ", any case, `ui/home/DeskPages.kt:95-96`): `Snapshots` at `min(5, size)`.
6. `Pdfs(recents.size)` at `min(6, size)` (always).

Hiding Pdfs, Word, Sheets or Slides does not remove Files, Pdf, Recent or Snapshots from All (no check in `HomeScreen.kt:199-208`).

Other shelves:

| Filter | Cards | Source |
|---|---|---|
| Notes | Text and Map notes | `HomeScreen.kt:209` |
| Todo | List notes | `HomeScreen.kt:210` |
| Audio | Voice notes | `HomeScreen.kt:211` |
| Images | `Picture` card for each note with at least one picture | `HomeScreen.kt:212` |
| Pdfs | if any recent PDF: `Files`, `Pdfs(count)`, then a `Doc` card per recent PDF | `HomeScreen.kt:214-218` |
| Word, Sheets, Slides | if any recent file of that kind: `Files`, then a `Doc` card each | `HomeScreen.kt:219` |

Recent rows come from `vm.recentRows()` (see `13-recent-and-search.md`). Card keys: `n-<id>`, `p-<id>`, `files`, `pdfs`, `recent`, `d-<uri>`, `highlights`, `snapshots` (`HomeScreen.kt:130-166`).

Order held during motion: when a document is rising over or leaving the desk (`vm.deskStill == false`), the desk keeps the old card list and takes the new one only when the document covers the desk or is gone (`HomeScreen.kt:255-260`, `ui/ClearApp.kt:189-193`). Then the user's dragged order is applied (`HomeScreen.kt:261-265`, section 4.3).

### 2.7 Phone vs tablet

- The desk itself has no tablet layout: always 2 columns, 16 dp margins (`HomeScreen.kt:291`, `:311`). No `smallestScreenWidthDp` check in `ui/home/*`.
- The file menu adds "Open in new window" when in multi-window or smallest width ≥ 600 dp (`ui/desk/FileMenu.kt:136-140`).
- Desk pages scale everything by screen width / 491 (4.6), so on wide screens they grow very large.
- Horizontal safe-drawing insets (display cutouts, landscape nav bars) pad all screens (`ui/ClearApp.kt:200`).

## 3. Components: the cards

Shared paint and shape:

- `CardShape` = continuous rounded rectangle, 30 dp corners (`ui/home/Cards.kt:93-94`).
- `cardPaint(tone, glow)` (`ui/home/Cards.kt:96-112`): clip to `CardShape`; fill a vertical gradient `tone.top` → `tone.bottom`; a radial white light at `(glow.x * w, glow.y * h)`, radius 0.75 x the longer side, white at 32 % (dark 10 %) fading to transparent; a 1 dp border, vertical gradient white 60 % (dark 18 %) → white 5 %.
- Press: every card uses `pressable` (`ui/glass/Surfaces.kt:178-200`): a jelly scale to `pressedScale`, tap haptic `Feel.Tap` unless set, long-press haptic `Feel.Bloom`.
- Rise-in (`ui/home/Cards.kt:114-132`): see 4.2.

Card tones (`ui/theme/ClearTheme.kt:90-114`), as top / bottom / ink / accent:

| Tone | Light | Dark |
|---|---|---|
| Sage | #8ED0C1 / #B2DFD6 / #12302B / #1B6E60 | #22877A / #15605A / #EAFBF6 / #7CE3CF |
| Paper | #FFFFFF@88 % / #F1F5FC@82 % / #172033 / #2C6DB5 | #CBD5FF@16 % / #CBD5FF@9 % / #EEF1FF / #9DB8FF |
| Lavender | #9FA5EA / #BABDF5 / white / white | #5B4FD6 / #3F34A6 / white / #D9D4FF |
| Butter | #EAE5BC / #F4F1DA / #3A3420 / #B0862C | #B38A1F / #7C5C12 / #FFF6DA / #FFD66B |
| Orchid | #E9C1EC / #D8AEE7 / #3B1E3F / #C0258A | #9A3FB5 / #66257F / #FBE9FF / #F0A6FF |
| Blush | #F5AFBF / #F7C3CF / #4A1824 / #D23B5F | #C7415F / #8F2644 / #FFE9EE / #FF9DB5 |
| Sky | #A8D0F5 / #C9E3FA / #13304F / #1C6FD1 | #2D79D6 / #1A4FA0 / #E8F3FF / #9CCBFF |
| Peach | #F8C6A3 / #FBDCC5 / #4A2512 / #D9541C | #D2723B / #9C4A22 / #FFF0E4 / #FFBE91 |

All cards fill the column width (`HomeScreen.kt:329`). Column width on a 360 dp phone ≈ (360 − 32 − 12) / 2 = 158 dp (derived from the paddings above).

### 3.1 To-Do list card (`ListCard`), including the seeded "Onboarding" list

`ui/home/Cards.kt:137-184`. Used for every List note (`HomeScreen.kt:333`). A fresh desk gets a list titled `seed_list_title` "Onboarding" with items "Choose a theme", "Customize your toolbar", "Try Quick Look" (`ui/AppViewModel.kt:2956-2973`, strings `seed_list_*`). Since it is created last it is the newest note and leads the desk.

| Part | Value |
|---|---|
| Tone | Sage |
| Body | `GlassHost` whose paint layer is the card (`cardPaint(Sage, glow (0.15, 0.0))`), opaque, so the pill glass refracts the card, not the wallpaper (`Cards.kt:155-160`) |
| Press | `pressable(onOpen, onLong, pressedScale 0.96)` |
| Height | wraps content |
| Padding | start 12, end 12, top 20, bottom 14 dp |
| Title | note title or `notes_untitled_list` "To-Do"; `WordFitText` in `DotTitle` (Doto, 30 sp / 32 sp), colour `tone.ink` at 92 %, centred, up to 3 lines, 2 dp side padding (`Cards.kt:162-167`) |
| Gap | 18 dp |
| Items | first 4 non-blank items (`maxItems = 4`), one `CheckPill` each, 8 dp apart |
| More | if more than 4: 8 dp gap, plural `notes_more_items` "%d more", `Caption` (11.5 sp / 15), ink 60 %, start padding 10 dp |
| Empty | no items: `notes_list_empty` "Nothing on it yet", `Label` (medium 13 sp / 18), ink 60 %, centred |

`WordFitText` (`Cards.kt:186-205`): if the longest single word is wider than the box, the whole text scales down by `room / widest x 0.98`, not below 0.5 x; lines break only between words; ellipsis after `maxLines`.

`CheckPill` (`Cards.kt:207-242`):

| Part | Value |
|---|---|
| Component | `GlassChip`, full width, height 40 dp, content padding start 8 / end 12, items left-aligned, no built-in tap haptic (`tap = null`) |
| Wash | done: dark theme black 34 %, light theme `tone.ink` 58 %; not done: transparent. Animated on `Fluid.quick()` |
| Ink | done: white; else `tone.ink`. Animated on `Fluid.quick()` |
| Tick ring | 24 dp circle, 1.6 dp border in ink at 75 % x (1 − tick) |
| Tick fill | 24 dp white circle scaled by `tick` (0→1, `Fluid.quick()`), with `Check` icon 14 dp tinted `tone.bottom` (dark) or `tone.ink` (light) |
| Label | 10 dp after the tick; `Body` at 14.5 sp, 1 line, ellipsis |
| Tap | haptic `ToggleOff` if it was done, else `ToggleOn`; then `vm.notes.toggle(noteId, itemId)` (`HomeScreen.kt:333`) |

Tapping the card (not a pill) opens the list in the note editor. Long press opens the note actions menu (3.12).

### 3.2 Note card (`NoteCard`), including "Thought of the day"

`ui/home/Cards.kt:244-274`. Used for Text notes (`HomeScreen.kt:341`).

| Part | Value |
|---|---|
| Tone | Paper |
| Size | full width, min height 156 dp, grows with content |
| Press | `pressable(onOpen, onLong, 0.96)`; paint `cardPaint(Paper, glow (0.1, 0.0))`; padding 18 dp |
| Title | note title; if blank, the first non-blank body line with a leading "# " removed; if still blank `notes_untitled_note` "Untitled note". `WordFitText` in `CardTitle` (UI font weight 800, 27 sp / 29, tracking -0.6) in `tone.accent` (light #2C6DB5, dark #9DB8FF), up to 4 lines |
| Body | only if the title is set and shorter than 40 chars: 8 dp gap, body lines joined by spaces ("# " and "**" removed), `Label`, ink 62 %, up to 3 lines, ellipsis |
| Picture | first picture of the note: 12 dp gap, full width x 86 dp, corner 16 dp, centre-cropped (`NoteImage`, decoded off the main thread at most 720 px long side, background white 20 % while loading, `Cards.kt:340-363`) |
| Date | 12 dp flexible gap, then `shortDate(updated)` (medium date, e.g. "1 Jun 2026", `Cards.kt:134-135`), `Caption` at 10.5 sp, ink 55 %, right-aligned |

Tap (`HomeScreen.kt:341`): if `note.thought != 0` or the title equals `thought_title` "Thought of the day", open the Thoughts desk page; otherwise open the note editor.

The seeded note (`ui/AppViewModel.kt:2962`) is titled "Thought of the day" with body `seed_note_body` "Every day is a fresh start. Embrace it with **hope and courage**, and let each moment inspire you to grow and shine **brighter** than before." On the card the `**` marks are removed.

`ThoughtCard` (`Cards.kt:323-338`, min height 188 dp, today's quote in italic) exists but nothing uses it (no caller found by search).

### 3.3 Mind map card (`MapCard`)

`ui/home/Cards.kt:276-321`. Used for Map notes (`HomeScreen.kt:342`).

| Part | Value |
|---|---|
| Tone | Lavender; min height 156 dp; `pressable(0.96)`; `cardPaint(glow (0.1, 0.0))`; padding 18 |
| Eyebrow row | `Network` icon (→ Rounded.AccountTree) 14 dp, ink 75 %; 6 dp; `mindmap_title` "Mind map" in `Caption` 11 sp, ink 75 % |
| Title | 6 dp gap; title or "Mind map"; `WordFitText` `CardTitle`, accent, up to 3 lines |
| Map preview | 10 dp gap; canvas full width x 92 dp, corner 16 dp, background dark #14152B @ 55 %, light white @ 55 %. The map is laid out (`layoutMind`) and drawn (`drawMind`) centred at scale k = min((w−16)/bw, (h−16)/bh, 0.6) |
| Date | as the note card |

### 3.4 Voice memo card (`VoiceCard`)

`ui/home/Cards.kt:368-491`. Used for Voice notes (`HomeScreen.kt:334-339`).

| Part | Value |
|---|---|
| Height | 92 dp, full width |
| Press | `pressable(onPlay, onLong, 0.96)`: tap plays or pauses right on the card |
| Paint (light) | linear gradient #A3AAF0 → #C2C5F7 from (0, 0) to (w, 0.6 h) |
| Paint (dark) | #6258E6 → #8B74F2, same direction |
| Glow | radial white 22 % (dark 8 %) at (0.5 w, 0.62 h), radius 0.9 x the shorter side |
| Rim | 1 dp vertical gradient white 55 % (dark 18 %) → white 6 % |
| Top row | padding start 16, end 14, top 13: `PlayMark` 13 dp; 8 dp; title in `Label` 12 sp / 14, white 95 %, 1 line; duration `clock(ms)` "m:ss" (`ui/viewer/VoiceRecorder.kt:247-250`) in `Caption` 10.5 sp tabular, white 78 % (only if duration > 0) |
| Waveform box | centred, 14 dp top padding, 46 % of the width, 46 dp tall |
| Glow bars | the same bars blurred 9 dp (unbounded edges) at 90 % alpha behind the crisp bars |

`PlayMark` (`Cards.kt:428-447`): paused = two white round bars, each 30 % of the width, at 10 % and 60 %; idle = a rounded white triangle (0.12, 0.05) (0.95, 0.5) (0.12, 0.95), filled and stroked at 16 % of the width with round joins.

`voiceBars` (`Cards.kt:449-466`): 15 bars. Bell: (0.26 + 0.74 x sqrt(sin(pi x))) x texture [0.94, 1, 0.9, 1, 0.96, 1, 0.92]. With recorded levels, each bar = bell x (0.78 + 0.22 x mean level of its slice), clamped 0.2..1.

`Waveform` (`Cards.kt:468-491`): gap = width / n x 0.26; bar width = (width − gaps) / n, at least 1.5 px; height = max(h x value, bar width); centred; round caps. While playing, bars whose centre is past the progress are white at 45 %; before, 100 %. Progress is read only during draw (no recomposition per tick).

Playback (`HomeScreen.kt:244-246`, `:279-287`): one `VoicePlayer` for the desk. Tapping the playing memo toggles; tapping another loads its file and starts it. The player is released when the desk leaves composition.

### 3.5 Picture card (Images shelf only)

`ui/home/HomeScreen.kt:344-355`, built on `StackCard` (`ui/home/Cards.kt:534-582`).

| Part | Value |
|---|---|
| Title | note title, or `desk_filter_images` "Images" |
| Subtitle | `shortDate(note.updated)` |
| Behind | Blush and Peach cards |
| Picture | the note's first picture, decoded at most 900 px |
| Chip | if the note has more than one picture: `PhotoChip("+N")` at bottom-end, 12 dp padding; tap opens the note |
| Tap | on the Images shelf: `vm.editingPhoto = noteId to firstPicture` (photo editor); elsewhere it would open the note |
| Long press | note actions menu |

`StackCard` (`Cards.kt:536-582`): height 214 dp default; `pressable(onOpen, onLong, 0.95)`. Behind cards: each fills the box with 6 dp vertical padding, rotated +5° (first) or −4° (second), shifted +10 dp / −6 dp in x, clipped to `CardShape`, vertical gradient of its tone. Front: a `GlassHost` clipped to `CardShape`, paint = white, the picture, and a top shade 86 dp tall from black 38 % to transparent. Text column padding start 16, top 14, end 16: title `Title` (UI font 700) at 17 sp, white, 1 line, ellipsis; subtitle `Caption` 10.5 sp white 85 %. Border 1 dp white 35 % on `CardShape`.

`PhotoChip` (`Cards.kt:584-599`): `GlassChip` height 34 dp, padding 12 dp horizontal, 6 dp between icon and text, ink white (or dark where the glass turns light, with Settings ▸ adaptive luminance, `rememberGlassInk`), optional icon 15 dp, text `Label` semibold by default.

### 3.6 Files collection card

`ui/home/HomeScreen.kt:356`, `CollectionCard` (`ui/home/Cards.kt:493-532`).

| Part | Value |
|---|---|
| Word | `desk_word_files` "Files" |
| Tone | Butter |
| Height | 150 dp |
| Press | `pressable(onOpen, 0.95)`, no long press |
| Paint | `cardPaint(Butter, glow (0.2, 1.0))` (light at the bottom left) |
| Papers | box 84 x 64 dp at top-end, padding top 14 / end 14. Two `Paper`s: 46 x 56 dp, white, shadow elevation 6 dp, corner 8 dp, padding 8 h / 9 v, five grey lines 2.5 dp tall spaced 4 dp (the last 60 % wide), colour #17141F at 16 %. First at centre-start rotated −10°; second at centre-end, 4 dp lower, rotated +7° |
| Word style | `SerifWord`: DM Serif Display 52 sp / 52, tracking −1.2, colour `tone.accent`, 1 line, bottom-start with padding start 16 / bottom 10 |
| Tap | `vm.filesShowLocal = true; vm.homeTab = Files` (Files opens on "On device") |

`CollectionCard` also accepts a `count` drawn top-left, but neither desk caller passes it (`HomeScreen.kt:356-357`).

### 3.7 Pdf collection card

`ui/home/HomeScreen.kt:357`. Same `CollectionCard` with word `desk_word_pdf` "Pdf", tone Orchid, height 136 dp. Tap: `vm.homeTab = Files` (Files opens on whatever tab it last showed; the tab is `rememberSaveable`, `ui/desk/FilesScreen.kt:85`). The count it carries (`DeskItem.Pdfs(count)`) is not shown.

### 3.8 Recent card

`ui/home/HomeScreen.kt:361-364`, `RecentCard` (`ui/home/Cards.kt:609-679`). Shown on All when Recent is not empty. The same composable draws the home-screen Recent and Starred widgets (`widget/ArtefactWidgets.kt:364-366`).

| Part | Value |
|---|---|
| Height | 226 dp |
| Press | tap → `vm.filesShowRecent = true; vm.homeTab = Files` (Files on Recent); long press → file menu of the newest file, its glass growing from a 44 dp drop 10 dp in from the card's top-right corner (`cardMenuAnchor`, `ui/desk/FileMenu.kt:73-78`), `ghost = true`. `pressedScale 0.95` |
| Behind | one Blush card, 8 dp vertical padding, rotated +5°, shifted +8 dp |
| Front | `GlassHost`, paint = `cardPaint(Sky, glow (0.9, 0.0))` |
| Title | padding start 16, top 14, end 16: `desk_recent` "Recent" in `RecentTitle` (Plus Jakarta Sans 700, 17 sp / 22, −0.2), `tone.ink`; under it `whenLabel(newest.date)` in `RecentWhen` (Jakarta 400, 10.5 sp / 15), ink 60 % |
| Pages | up to the 3 newest files. Box 140 x 132 dp, centred, 18 dp top padding. Each a `PaperThumb` 84 x 110 dp, corner 7 dp; per index i = 0, 1, 2: tilt −4°, +7°, −12°; x offset 0, +26, −22 dp; y offset i x 4 dp. Drawn back to front, the newest on top |
| Chips | bottom-start, 12 dp padding, 8 dp apart, in `RecentChip` (Jakarta 600, 13 sp / 18): "+N" (N = rows − 1) if more than one; then the newest file's kind: icon + short name (for example `kind_short_pdf` "PDFs", `kind_short_word` "Docs") (`engine/DocumentTypes.kt:73-82`). Both chips do the same as the card tap |

`whenLabel` (`ui/home/HomeModel.kt:28-39`): under a minute "Just now" (`home_just_now`); same day: short time; the day before: "Yesterday" (`common_yesterday`); else medium date.

`PaperThumb` (`ui/desk/Common.kt:113-146`): white page, 1 dp border (dark: white 10 %, light: ink 10 %), the engine-rendered first page centre-cropped. While loading or when it can't render: grey "lines" (one bar 62 % wide, 5 % of the height, #17141F 20 %; four bars 3 % tall, #17141F 9 %, the last 50 % wide; spaced 6 % of the height; side padding 16 % of the width) and a corner badge (bottom-end, 8 % padding, corner 4 dp, padding 4 x 1 dp, text size 11 % of the width clamped 7..13 sp, `Eyebrow` style with 0.4 sp tracking, white). Badge text and colour by kind (`Common.kt:148-163`): Sheets the extension on #1E9E5A, Word on #2F6FED, Slides on #E8672C, Text on #6B7280, Images on Grape #5E5CE6, Mind maps on Bubblegum #FF4F8B, otherwise "PDF" on Tomato #FF5B4F.

### 3.9 Highlights card

`ui/home/DeskPages.kt:100-114`. On All when Images is not hidden and at least one note has a picture.

`StackCard`: title `desk_highlights` "Highlights", subtitle `shortDate` of the newest picture's note, behind Blush and Peach, height 214 dp. Picture: the newest picture (notes sorted by `updated`, `DeskPages.kt:91-93`), 900 px. Chips at bottom-start, 12 dp padding, 8 dp apart: "+N" (if more than one picture) and `home_photos` "Photos" with the `Images` icon. Card tap and both chips: switch the desk filter to Images (`HomeScreen.kt:359`). No long press.

### 3.10 Snapshots card

`ui/home/DeskPages.kt:116-125`. On All when a recent file's name starts with "Scan ".

`StackCard`: title `desk_snapshots` "Snapshots", subtitle `whenLabel(newest scan date)`, one Butter card behind, height 196 dp. Picture: the newest scan's first page filling the card (`PageFill`, `ui/home/Cards.kt:601-607`, `PaperThumb` with 0 dp corner). Chip "+N" at bottom-end, 12 dp padding, if more than one. Tap and chip: `vm.filesShowRecent = true; vm.homeTab = Files` (`HomeScreen.kt:360`). No long press.

### 3.11 Document card (`DocCard`, on the Pdfs / Word / Sheets / Slides shelves)

`ui/home/Cards.kt:704-722`, called at `ui/home/HomeScreen.kt:365-372`.

| Part | Value |
|---|---|
| Tone | by grid index i: [Sky, Peach, Sage, Butter][i % 4] (i counts the Files and Pdf cards too) |
| Tilt | [−3°, +4°, −2°, +3°][i % 4] |
| Press | `pressable(row.open, onLong, 0.95)`; tap opens the document |
| Paint | `cardPaint(tone, glow (0.8, 0.0))`; padding 14 dp |
| Thumb area | full width x 150 dp, centred: `PaperThumb` 104 x 136 dp, corner 8 dp, shadow elevation 10 dp |
| Star | if starred (`vm.isStarred(row)`): 26 dp white circle at top-end with a `Star` icon 14 dp in Lemon #FFC21A |
| Name | 10 dp gap; `displayName(name)` (`ui/home/HomeModel.kt:54-59`): `DocumentTypes.title` (drops ".pdf", or the extension of kinds that keep one, `engine/DocumentTypes.kt:116-117`), underscores to spaces, a zero-width space after each hyphen so it wraps between words. `BodyStrong` at 14 sp / 18, `tone.ink`, up to 2 lines |
| When | `whenLabel(date)` in `Caption`, ink 60 %, 1 line |
| Long press | file menu at the card's top-right corner drop (`cardMenuAnchor`), `recent = true`, `ghost = true` (`HomeScreen.kt:367-370`) |

### 3.12 Note actions menu (long press on a note card)

`ui/home/HomeScreen.kt:591-610`. Opened by long-pressing a List, Voice, Text, Map or Picture card (`HomeScreen.kt:330`). Anchor: the card's window bounds, so it is the glass popover (`GlassMenuLayout`) growing beside the card (`ui/glass/Overlays.kt:358-386`).

| Label | Icon | Action | Shown for |
|---|---|---|---|
| `notes_rename` "Rename" | `PenLine` → Rounded.Draw | close, then the name sheet (3.13) | voice |
| `voice_export` "Save to Downloads" | `SaveAs` | `vm.exportVoice(note)` | voice with audio |
| `notes_pin` "Pin to the top" / `notes_unpin` "Unpin" | `Pin` → Rounded.PushPin | flip `pinned` and save | all |
| `notes_open` "Open" | `SquarePen` → Rounded.EditNote | `vm.openNote = id` | not voice |
| `photo_edit` "Edit picture" | `SlidersHorizontal` | `vm.editingPhoto = id to firstPicture` | note has a picture |
| `common_delete` "Delete" (destructive) | `Trash2` → Rounded.Delete | haptic `Feel.Reject`, `vm.notes.delete(id)` (no confirm) | all |

### 3.13 Name sheet (voice memo)

`ui/home/HomeScreen.kt:612-684`. `GlassSheet` titled `voice_name_title` "Name this voice note", subtitle "<medium date>  ·  m:ss" when the memo has a duration.

- After 120 ms the field takes focus with the keyboard up; the current name is fully selected so typing replaces it (`HomeScreen.kt:618`, `:627-631`).
- When the sheet starts leaving, focus is cleared so the keyboard goes down with it (`HomeScreen.kt:634-637`).
- Field: 54 dp tall, corner 18 dp, background dark white 7 %, light white 70 %; padding start 14 / end 8. `Mic` icon 19 dp in Grape #5E5CE6; 10 dp; text `Body` 17 sp in ink, cursor Grape; hint `voice_name_hint` "Name" in `inkFaint`. Clear button when not empty: 30 dp circle, `CircleX` 18 dp in `inkFaint`, label `common_clear` "Clear", press scale 0.9. Sentence capitalisation, IME action Done.
- Buttons, 16 dp below, 10 dp apart, each half width, height 50: `common_cancel` "Cancel" (`GlassPill`, ink text) and `common_save` "Save" (`GlassPill` tinted Grape, white text).
- Save: trims; saves if changed (an empty name clears it); haptic `Feel.Confirm`; closes (`HomeScreen.kt:621-626`).

### 3.14 Empty desk (`DeskEmpty`)

`ui/home/HomeScreen.kt:564-589`. Shown when the chosen shelf has no cards.

Layout: column, full width, padding 24 dp horizontal / 30 dp vertical, centred. `Mascot(bot, mood, 110 dp)`; 18 dp; title `Headline` (UI font 700, 26 sp / 30) white with glow; 6 dp; body `Body`, dark `inkSoft`, light #1C2433 at 70 %, centred; 18 dp; `GlassPill` tinted Sky #0A84FF with the action in `BodyStrong` white.

| Filter | Mascot, mood | Title | Body | Action | Does |
|---|---|---|---|---|---|
| All | star, NeedsYou | "A clean desk" | "Jot down a thought, a plan, anything at all." | "New note" | `newNote(Text)` |
| Notes | flower, NeedsYou | "A clean desk" | same | "New note" | `newNote(Text)` |
| Todo | clover, Idle | "No lists yet" | "Shopping, packing, today's jobs: tick them off right on the card." | "To-do list" | `newNote(List)` |
| Pdfs | ghost, Thinking | "No PDFs yet" | "Open one, scan a page with the camera, or turn photos into a PDF." | "Open file" | `pickFiles(Open)` |
| Word | flower, Thinking | "No documents yet" | "Open one from your phone or from another app and it will show up here." | "Open file" | `pickFiles(Open)` |
| Sheets | clover, Idle | "No spreadsheets yet" | same office body | "Open file" | `pickFiles(Open)` |
| Slides | star, Happy | "No presentations yet" | same office body | "Open file" | `pickFiles(Open)` |
| Images | cloud, Sleeping | "No pictures yet" | "Add photos to a note and they gather here." | "Photo note" | `newNote(Text)` then `pickNotePhoto()` |
| Audio | pill, Happy | "Say something" | "Tap the microphone and talk. Your voice notes stay on this phone." | "Record a voice note" | `desk.startRecording(vm)` |

All on its own is never empty in practice: Files and Pdf cards are always added (`HomeScreen.kt:202`, `:206`).

## 4. Interactions and motion

### 4.1 Filter change

Tap a chip: `filter = it` (`HomeScreen.kt:323`). Then the grid animates scroll to item 0 (`HomeScreen.kt:270`), the title swaps (2.4), and the cards rise in again (4.2). A desk page can ask for a shelf through `vm.deskShelf` (Today's picture card asks for Images, its date card for To-Do); the desk takes it unless that category is hidden, then clears the request (`HomeScreen.kt:237-238`).

### 4.2 Rise-in

`riseIn(index, active)` (`ui/home/Cards.kt:114-132`). `intro` is true for 700 ms after the desk first shows and after each filter change (`HomeScreen.kt:271-277`). A card first composed while `intro` is true starts at progress 0, waits 35 ms x min(index, 8), then animates to 1 with `tween(520 ms, Fluid.Ease)`. Translation y = (1 − p) x 28 dp, alpha = p. Cards first composed later (scrolling) appear at once.

### 4.3 Drag to reorder

`ui/home/DeskDrag.kt:89-175`, wired at `ui/home/HomeScreen.kt:262-310`, `:327-328`.

1. The gesture watches the touch on the Initial pass, before the cards, so taps, scrolls and plain long presses still reach the cards (`DeskDrag.kt:104-108`).
2. The touch must land on a card whose key is in the current item list (`DeskDrag.kt:109-111`). Header, title and chips are not draggable.
3. It must stay within touch slop for the long-press timeout (`viewConfiguration.longPressTimeoutMillis`). Moving or lifting first gives the gesture up (`DeskDrag.kt:112-122`).
4. At the timeout the card's own long press fires (menu opens). If the finger then lifts, that is all (`DeskDrag.kt:123-128`).
5. If the finger moves past slop, the card lifts: `drag.start(...)`, and `onLift` closes the note menu and the file menu and plays `Feel.Press` (`DeskDrag.kt:129-134`, `HomeScreen.kt:300-305`).
6. While carried (`DeskDrag.kt:136-155`): the change is consumed; when the finger is over another visible card's middle (18 % inset on each side) the carried card takes that card's place and the cards between shift one along (`DeskDrag.kt:61-72`). `lastOver` stops a pair of different heights flipping back and forth until the finger leaves.
7. Auto-scroll: within 96 dp of the grid's top or bottom, the grid scrolls by (distance into the zone) x 0.22 px per pointer event (`DeskDrag.kt:135`, `:147-154`).
8. Release or cancel: `drag.end()` returns the order; `onDrop` plays `Feel.Confirm` and saves it with `vm.saveDeskOrder(filter, keys)` (`DeskDrag.kt:156-158`, `HomeScreen.kt:306-309`).

Carried card (`DeskDrag.kt:162-175`): z-index 1, follows the finger at the point it was grabbed, scale 1.05, shadow elevation 18 dp, shape `CardShape`, no clip. Other cards move with `animateItem(placementSpec = spring(dampingRatio 0.82, stiffness 420))`; the carried card has no placement animation (`HomeScreen.kt:327`).

Saved order (`DeskDrag.kt:20-30`): per shelf, a list of keys. Cards in the saved list take the slots that saved cards occupy, in saved order; cards not in it (new notes) keep their own place. Stored in prefs `app` as `deskOrder_<FilterName>`, keys joined by `\n` (`ui/AppViewModel.kt:3241-3249`). `deskOrderVersion` is bumped on save so the desk re-reads it.

Note: tone and tilt of `DocCard` follow the grid index, so they change when a card moves (`HomeScreen.kt:366`).

### 4.4 Long presses

| Target | Result | Source |
|---|---|---|
| Note, list, map, voice, picture card | note actions menu anchored on the card bounds | `HomeScreen.kt:330`, `:381` |
| Recent card | file menu of the newest file (card corner drop) | `HomeScreen.kt:361-364` |
| Document card | file menu of that file (card corner drop) | `HomeScreen.kt:365-370` |
| Files, Pdf, Highlights, Snapshots | nothing | `Cards.kt:498`, `DeskPages.kt:104-124` |
| Chip (not All) | chip menu | `HomeScreen.kt:323` |

Long-press haptic from `pressable` is `Feel.Bloom` (`ui/glass/Surfaces.kt:198`).

The file menu is described in `12-files.md` section 3.6.

### 4.5 Scrolling

Ordinary lazy grid scroll and fling. No custom overscroll. Glass inside the grid is throttled to 10 Hz while scrolling (2.2).

### 4.6 Desk pages: Today and Thought of the day

These are "pages of the desk" pushed over it (`ui/home/DeskPages.kt:85-86`). `vm.openDeskPage(p)` moves `p` to the top of `vm.deskPages` and sets `homeTab = Home`; `vm.closeDeskPage()` pops the top (`ui/AppViewModel.kt:3225-3235`). System Back pops (`ui/ClearApp.kt:165`). Moods: Thoughts → `AuroraMoods.Thoughts` (painting `sky_thoughts`), Today → `AuroraMoods.Today` (painting `sky_today`) (`ui/ClearApp.kt:182-183`, `ui/glass/Backdrops.kt:86-90`). The create dock also shows on Today (`ui/ClearApp.kt:174`), and on Thoughts only while recording (`ui/ClearApp.kt:268-269`).

Mock scale (`DeskPages.kt:127-159`): every measure is in pixels of a 491 px wide mock. `k = screenWidthDp / 491`; `m(px) = px x k` dp. Type sizes `s(sp) = sp x k / (354 / 491)` sp, fitted on a 354 dp phone. Text uses Outfit at the given weight with `includeFontPadding = false` and centred line height. `baselineAt(x, y)` places a text so its first baseline is at y. Both pages are a vertical scroll of a box `m(1068)` tall.

`FadeIntoBlur(from, blur)` (`DeskPages.kt:193-218`): the content drawn twice: once sharp, masked by a vertical gradient opaque until `from` then fading to clear; once blurred by `blur` (decal edges), masked by the opposite gradient.

Shared header `DeskHeaderRow` (`DeskPages.kt:319-333`): status-bar spacer; row padding start 22 dp, top 14 dp, end 20 dp (the desk header's position including the grid's 16 dp).

#### Thought of the day (`ThoughtsScreen`, `DeskPages.kt:220-317`)

| Element | Value |
|---|---|
| Leading | `GlassBackButton` (40 dp circle, 16 dp arrow) → `closeDeskPage()` |
| Trailing | `MorphButton` with `Ellipsis` icon 20 dp, label "More options"; items: "New note" (`SquarePen`) → `newNote(Text)`; "Record a voice note" (`Mic`) → `desk.startRecording(vm)`; "Today" (`Sun`) → `openDeskPage(Today)`; "Settings" → `settingsOpen = true` |
| Title | "Thought of the day", Outfit 500 at `s(55.5)`, tracking −0.016 em, line height 84 x k sp, white, centred, side padding `m(40)`, first baseline at `m(239)`; `FadeIntoBlur(0.5, m(3.2))` |
| Shelf chips | `DeskChip`s "Text" (`desk_text`), "Images", "Audios" (`thoughts_audios`), 10 dp apart, centred, row top at `m(397) − 23 dp` |
| Deck | from `m(452)`; see below |
| Empty | `thoughts_empty` "Nothing here yet. Create one below." Outfit 400 `s(12.9)` #2C1E3D, centred, padding `m(60)` vertical and `m(40)` horizontal |
| Create new | `CreateNewPill`, raised `m(13)`: ring `m(212)` x `m(79)` capsule #4E5E78 at 94 %, press 0.94; inside a white capsule `m(190)` x `m(56)`; a black plus `m(20)` square at (`m(24)`, `m(18)`), stroke 2.4 x k dp, round caps; text `thoughts_create_new` "Create new", Outfit 400 `s(15.3)`, −0.014 em, black, baseline at (`m(57)`, `m(32)`) |

Shelf contents (`DeskPages.kt:236-242`): Text = non-empty Text notes; Images = notes with pictures; Audios = Voice notes. Sorted: thought notes first, then newest. Create new does: Text → `newNote(Text)`; Images → `newNote(Text)` + `pickNotePhoto()`; Audios → `startRecording` (`DeskPages.kt:304-311`).

Deck (`ThoughtDeck`, `DeskPages.kt:358-397`): up to 3 notes starting at the front index, drawn back to front, each keyed by note id. Top padding `m(60)`. The deck height animates with `animateContentSize(spring(1, 500))`. Cards behind take the front card's measured height.

`DeckCard` (`DeskPages.kt:399-507`):
- Depth d animates with `spring(0.9, 420)`.
- Lift: d ≤ 1: 36 x d mock px; else 36 + 24 x (d − 1). Scale: d ≤ 1: 1 − 0.137 d; else 0.863 − 0.166 (d − 1). Transform origin top centre. Side inset `m(34)`.
- Front card only (and only if more than one note): horizontal drag; x follows the finger; rotation = x / width x 9°.
- Release: the side is the drag side if moved over 12 dp, else the fling side. If |x| > width / 4, or the fling is over 1400 px/s on that side: `Feel.Tick`, then one spring `spring(1, 140, visibilityThreshold 1)` from velocity side x max(|v|, 9000) back to 0; when the velocity turns, the card goes to the back (`onSwipedAway`, front index + 1 mod count). Otherwise back to 0 on `spring(1, 500)`. Cancel: `GlassMotion.morph()`.
- Behind cards ignore taps (`DeskPages.kt:497`). Tint overlay for d > 0.01: cream #FBFCF0 (d ≤ 1) blending to pink #FCEEFD by d − 1, alpha min(0.62 d, 0.8), corner `m(28)`.
- Voice notes use the desk `VoiceCard`; others `FrontCard`.

`FrontCard` (`DeskPages.kt:524-579`): white, corner `m(28)`, press 0.98. Tap: voice plays, others open the note. Baseline stack with side padding `m(25)`, gaps `m(47)` (name), `m(22)` (date), `m(56)` (lead), `m(43)` or `m(56)` (rest), `m(31)` (pictures), `m(26)` bottom.
- Name: title or first line or "Untitled note"; Outfit 600 `s(13.7)`, −0.03 em, black, 1 line, end padding `m(60)`.
- Date: medium date + short time (+ "  ·  m:ss" for voice); Outfit 400 `s(9.2)`, −0.02 em, #525658.
- Lead (first line, or first sentence of a single paragraph, `DeskPages.kt:512-522`): Outfit 600 `s(18.9)`, −0.005 em, line 31 x k sp, #2B649B, up to 3 lines.
- Rest: Outfit 400 `s(12.9)`, line 25 x k sp, black, up to 5 lines.
- Pictures: one (full width) or two (weights 226 : 136), height `m(129)`, corner `m(20)`, `m(16)` apart.
- Pencil (not voice): `m(54)` white circle at top-end, padding top `m(28)` / end `m(16)`, shadow 6 dp with shadow colour #22000000, `PencilOutline` icon `m(26)` #1A1A1A, label "Open", press 0.9.

Long press on the front card opens the note actions menu (3.12) at the card's bounds (`DeskPages.kt:315`).

#### Today (`TodayScreen`, `DeskPages.kt:581-729`)

| Element | Value |
|---|---|
| Leading | the Artefact mark, 56 x 50 dp, tinted hero; tap (press 0.94) → `closeDeskPage()` |
| Trailing | `MorphButton` with `FourDots`: "Thought of the day" → Thoughts; "Files" → close page + Files; "Tools" → close page + Tools; "Settings" |
| Name | `vm.ownerName` uppercased, or `settings_your_name` "Your name" at 55 % white; Outfit 300 `s(15)`, 0.01 em, centred, baseline `m(178)`, padding 12 x 4 dp; tap opens the name dialog |
| Greeting | by hour: 5-11 "Good Morning", 12-16 "Good Afternoon", 17-21 "Good Evening", else "Good Night"; Outfit 500 `s(73)`, line 90 x k sp, white, centred, padding `m(20)`, baseline `m(264)`, whole layer alpha 0.62, `FadeIntoBlur(0.55, m(2.6))` |
| Thought card | `m(205)` x `m(200)`, centred at (`m(152)`, `m(440)`), rotated −6°, corner `m(22)`, #FFF6F6 at 86 %; tap → Thoughts. "Thought of the day" Outfit 500 `s(13.4)` #3B6593 at (`m(17)`, `m(42)`); today's medium date Outfit 400 `s(10)` #9D9591 at (`m(17)`, `m(66)`); quote + reflection (bold marks removed) Outfit 400 `s(11.1)`, line 16 x k sp, #1E1515, 5 lines clipped, baseline `m(112)`, padding start `m(17)` end `m(14)`, `FadeIntoBlur(0.48, m(3.5))` |
| Picture card | `m(222)` x `m(272)`, centred at (`m(343)`, `m(605)`), rotated +2°, shadow 4 dp, corner `m(28)`, #9CCDE4. Shows the newest note picture; else the newest scan's first page with a top shade `m(90)` black 32 %→0; else an `Images` icon `m(56)` white 70 %. Text "Highlights" Outfit 500 `s(13.4)` white at (`m(25)`, `m(37)`), date Outfit 500 `s(10.6)` white at (`m(25)`, `m(61)`). Tap: open the picture's note; or open the scan; or clear desk pages and ask the desk for Images |
| Date card | `m(220)` x `m(202)` at (`m(55)`, `m(700)`), shadow 3 dp (#22000000), corner `m(30)`, #F4F8FF at 78 %. Weekday "EEEE" Outfit 700 `s(37.6)` −0.035 em black at (`m(22)`, `m(52)`); "MMMd" localized Outfit 300 `s(32)` #737D87 at (`m(22)`, `m(96)`); "N to-dos left" (`today_todos_left`) or "Nothing left to do" (`today_all_done`) Outfit 500 `s(13.4)` #3B6593 at `m(133)`; next open item Outfit 400 `s(11.1)` #1E1515 at `m(153)`; "Daily Overview" (`today_overview`) Outfit 400 `s(11.1)` #84909C at `m(177)`. Tap: clear desk pages; if to-dos are open, ask the desk for To-Do |

Open to-dos (`DeskPages.kt:607-611`): list notes oldest-updated first, their not-done non-blank items.

Name dialog (`DeskPages.kt:721-728`): `GlassDialog` title "Your name", icon `UserRound`, accent Tangerine #FF9F0A, `GlassTextField` with hint `settings_your_name_hint` "Shown above Today's greeting"; "Done" saves trimmed (`vm.updateOwnerName`), "Cancel" closes.

## 5. State

| What | Where | Persisted |
|---|---|---|
| Chosen filter | `rememberSaveable` in `HomeScreen` | saved state only (`HomeScreen.kt:235`) |
| `homeTab` | `vm.homeTab` | no (`AppViewModel.kt:3198`) |
| Desk pages stack | `vm.deskPages` | no (`AppViewModel.kt:3223`) |
| Hidden categories | `vm.hiddenCategories` | prefs `app` / `deskHidden` (string set) (`AppViewModel.kt:3263-3280`) |
| Category order | `vm.categoryOrder` | prefs `deskCategories`, names joined by "," (`AppViewModel.kt:3259`, `:3273-3291`); unknown/new categories slot after their default predecessor (`HomeScreen.kt:168-182`) |
| Dragged order | `vm.deskOrder(filter)` | prefs `deskOrder_<Filter>` (`AppViewModel.kt:3242-3249`) |
| Shelf request | `vm.deskShelf` | no (`AppViewModel.kt:3252`) |
| Settings page request | `vm.settingsPageRequest` | no (`AppViewModel.kt:3322`) |
| File menu open | `vm.fileMenu` | no (`AppViewModel.kt:3202`) |
| Note menu, chip menu | local `remember` | no |
| Notes | `vm.notes` (notes store, `notes/Notes.kt`) | `filesDir/notes` |
| Recent list | `vm.recentList` | `filesDir/recent.json` (see `13-recent-and-search.md`) |
| Owner name (Today) | `vm.ownerName` | prefs `ownerName` (`AppViewModel.kt:3214-3220`) |
| Onboarded / seed notes | `vm.onboarded` | prefs `onboarded`; `seedNotes()` once on a fresh store (`AppViewModel.kt:2941-2973`) |

## 6. Backend

- Notes: in-app store (`notes/Notes.kt`). `create`, `toggle` (`Notes.kt:112`), `delete` (`Notes.kt:119`), `put`. Not the Rust engine.
- Thumbnails: `vm.thumbnails.of(path)` on `Dispatchers.IO` (`ui/desk/Common.kt:119-122`). For PDFs and documents it calls the engine's `file_thumbnail(path, max_side)` (`engine/LocalFiles.kt:159`, `D:/clearPDF_V2/engine/mobile/src/lib.rs:180`), default max side 160 px. Pictures and mind maps are drawn in Kotlin (`engine/LocalFiles.kt:164-208`). Cached in memory (12 MB LRU) and on disk in `cacheDir/thumbs/<sha1>.png` (`engine/LocalFiles.kt:144-148`, `:254-267`). Content URIs over 100 MB get no thumbnail (`engine/LocalFiles.kt:218-219`, `:272`).
- Note pictures: `BitmapFactory` with power-of-two sampling (`ui/home/Cards.kt:353-363`).
- Voice playback: `VoicePlayer` (`ui/viewer/VoiceRecorder.kt:176`).
- Import audio (header menu): `GetContent("audio/*")` (`MainActivity.kt:76`, `:134`), copied into notes media, duration from `MediaMetadataRetriever`, wave is a fixed shape of 48 values; toast `voice_imported` "Audio added to your desk" or `common_file_unreadable` "The file couldn't be read." (`ui/AppViewModel.kt:3040-3082`).
- Save voice to Downloads: WAV is converted to m4a first; toast `msg_saved_downloads` "Saved as %1$s in Downloads" (`ui/AppViewModel.kt:3085-3123`).
- Opening a file: `FileRow.open` → `vm.open(uri)` (`ui/AppViewModel.kt:3447`).

## 7. Edge cases

- Empty notes and empty recents: All shows the Files and Pdf cards plus nothing else (2.6).
- No recents: no Recent or Snapshots card; document shelves show the empty state.
- A category hidden while shown: back to All (`HomeScreen.kt:240`).
- Huge or protected documents: no thumbnail, the placeholder page with its kind badge (3.8).
- Opening a document reorders Recent; the desk holds its order until the document covers it (2.6).
- Dark mode: card tones switch to the dark "jewel" set; voice card turns vivid violet (3.4).
- Large font: the title shrinks to fit, at least 24 sp (2.4); `WordFitText` shrinks long words on cards to at least half size.
- RTL: no explicit handling found in the desk files (looked at `ui/home/*.kt`). Layout uses Start/End alignments, so Compose mirrors it; the drawn offsets (fans, tilts) are not mirrored. Unclear how it looks.
- Rotation / landscape: same 2-column grid, wider cards.
- Process death: filter survives (`rememberSaveable`); desk pages, open menus and the file menu do not.

## 8. Screenshots

To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass widget | Notes |
|---|---|---|
| `LazyVerticalStaggeredGrid` (2 columns, uneven heights) | `scroll` + custom layout | MISSING: a staggered (masonry) lazy grid with keyed item placement animation |
| Drag-to-reorder cards | `drag_drop`, `drag` | Need long-press-then-move gating on the Initial pass, edge auto-scroll, hysteresis (`lastOver`), spring placement 0.82 / 420 |
| `HeaderGlassButton` + drip menu | `button` + `menu` (morph) | the drip morph is in `../components/morph-button.md` |
| Chip menu, note menu, file menu (popover) | `popup` / `menu` | anchored popover growing from a rect |
| `DeskChip` | `button` (capsule) or `segmented`? | a glass capsule with an animated fill; no segmented behaviour |
| Chip row edge fade | MISSING | offscreen layer + horizontal DstIn gradient mask |
| `AnimatedContent` title swap | MISSING | slide + fade crossfade of a text |
| `cardPaint`, voice paint | custom paint | linear + radial gradients, gradient rim |
| `CheckPill` | `checkbox` + glass `button` | animated wash, ink and tick scale |
| `GlassHost` (glass refracting a card, not the wallpaper) | MISSING? | a local backdrop source for nested glass |
| Voice waveform with blur glow | custom paint | needs a blur effect on a layer |
| `PaperThumb` | `image` | engine `file_thumbnail`; placeholder lines + badge |
| `FadeIntoBlur` (Today, Thoughts) | MISSING | gradient-masked blur |
| Thoughts deck swipe | `drag` | velocity tracker, single throw spring that tucks behind at turn-around |
| Name sheet | `window`/`dialog` sheet + `text_edit` | auto-focus with selection; IME Done |
| `GlassDialog` | `dialog` | |
| Mascot | MISSING | `ui/mascot` drawing, see its own doc |
| Variable fonts (Fraunces SOFT/WONK, Bricolage width, Doto ROND) | MISSING? | text rendering with variation axes |
