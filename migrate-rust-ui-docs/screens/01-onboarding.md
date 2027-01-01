# 01 — Onboarding (welcome)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Strings are in
`android/app/src/main/res/values/strings.xml`.

## 1. Purpose

Four swipeable welcome pages on the sky, each with a big glowing white title and a playful stack
of tilted cards that fly in. A frosted page-dot capsule and a full-width candy glass button sit at
the bottom; a glass Skip chip sits top right.

- Enter: first run, while pref `onboarded` (prefs file `app`) is false → route `welcome`
  (`ui/ClearApp.kt:168, 203`, `ui/AppViewModel.kt:2942`). Again from Settings ▸ "Show the welcome
  again" (`settings_show_welcome`), which closes Settings and sets `onboarded = false` in memory only
  (`ui/AppViewModel.kt:2951-2954`, `ui/desk/SettingsScreen.kt:216`).
- Leave: Skip (pages 1–3) or "Get started" (page 4) → `vm.finishOnboarding()` → route becomes the
  desk (`Home`) with a forward push (depth 0 → 0, `ui/ClearApp.kt:332-337, 357`).
- Back: no handler on this screen; Back goes to the system and leaves the app (shell handlers need
  `vm.onboarded`, `ui/ClearApp.kt:163, 165`).

Wallpaper mood: `AuroraMoods.Welcome` (blooms (0,0.35) (0.9,0.6) (0.95,0.15) (0.3,1.05) (0.5,0),
radius 0.70, no painting) (`ui/ClearApp.kt:179`, `ui/glass/Backdrops.kt:95`).

## 2. Layout

### 2.1 Frame (`ui/onboarding/Onboarding.kt:110-192`)

Back to front:

1. `HorizontalPager`, 4 pages (`WelcomePages = 4`, line 93), `fillMaxSize`, `beyondViewportPageCount = 1` (line 123).
   Each page is a `Column`, top to bottom:
   - spacer = status bar height (line 137);
   - spacer 44 dp, the Skip band (`SkipBand`, lines 96, 139);
   - the page content, `weight(1f)` (lines 140-147);
   - spacer 150 dp, room for the dots and button (line 148).
2. Skip chip: `Alignment.TopEnd`, `statusBarsPadding`, padding top 4 dp, end 14 dp (lines 154-168).
3. Bottom block: `Alignment.BottomCenter`, `navigationBarsPadding`, padding start 24, end 24, bottom 24 dp,
   full width, centred (lines 171-190): `Dots`, spacer 22 dp, Continue button.

Horizontal `safeDrawing` insets come from the shell (`ui/ClearApp.kt:200`).

### 2.2 Shared pieces

**Title block** (`Title`, lines 230-250), used on pages 2–4. Full-width column, painted offscreen
(the glow is a 22 px blur), padding start 26, end 26, top 4 dp:

| Element | Style | Colour |
|---|---|---|
| eyebrow, UPPERCASED | `ClearType.Eyebrow`: SemiBold 11.5 sp / 14 sp, letter-spacing 1.4 sp (`ui/theme/ClearTheme.kt:292`) | `c.hero` (white) at 85 % |
| spacer 8 dp | | |
| title + " " + accent | `ClearType.Hero` (weight 700, tracking −1.4 sp, `ui/theme/ClearTheme.kt:284`) at 44 sp / 46 sp, glowing: shadow `c.heroGlow` offset (0, 2) blur 22 (`ui/theme/ClearTheme.kt:367`) | title white; accent words a linear gradient White → `#FFD6EE` → `#D7E4FF` (Compose default direction: top-left to bottom-right of the text) |
| spacer 10 dp | | |
| body | `ClearType.Body` at 15 sp / 21 sp | dark: `c.inkSoft` (`#EEF1FF` at 68 %); light: `#1C2433` at 72 % |

`heroGlow`: light `#3A527E` at 22 %, dark `#05061A` at 45 % (`ui/theme/ClearTheme.kt:127, 152`).
Font: the interface face (Outfit by default) (`ui/theme/ClearTheme.kt:300-303`).

**Frost** (`Modifier.frost`, lines 442-452): a glass look without blur, for things that move with
the pager. Clip to shape; fill white at 55 % (light) / 10 % (dark); 1 dp border, vertical gradient
white 85 % (light) / 25 % (dark) at top → white 10 % at bottom.

**Card paint** (`cardPaint`, `ui/home/Cards.kt:93-112`): clip `RoundedRectangle(30.dp)`; vertical
gradient tone.top → tone.bottom; a radial white glow at (0.85 w, 0.05 h), radius 0.75 × max side,
white 32 % (light) / 10 % (dark) → clear; 1 dp border vertical gradient white 60 % (light) / 18 %
(dark) → white 5 %.

Tones used (`ui/theme/ClearTheme.kt:90-113`):

| Tone | Light top / bottom / ink / accent | Dark top / bottom / ink / accent |
|---|---|---|
| Paper | `#FFFFFF`@88 % / `#F1F5FC`@82 % / `#172033` / `#2C6DB5` | `#CBD5FF`@16 % / `#CBD5FF`@9 % / `#EEF1FF` / `#9DB8FF` |
| Sage | `#8ED0C1` / `#B2DFD6` / `#12302B` / `#1B6E60` | `#22877A` / `#15605A` / `#EAFBF6` / `#7CE3CF` |
| Butter | `#EAE5BC` / `#F4F1DA` / `#3A3420` / `#B0862C` | `#B38A1F` / `#7C5C12` / `#FFF6DA` / `#FFD66B` |
| Orchid | `#E9C1EC` / `#D8AEE7` / `#3B1E3F` / `#C0258A` | `#9A3FB5` / `#66257F` / `#FBE9FF` / `#F0A6FF` |

### 2.3 Page 1 — Hello (`Hello`, lines 304-363)

Column, centred horizontally:

1. Logo `R.drawable.artefact_logo`, 72 dp, padding top 4 dp. Fly-in: tilt 0°, from (0, −40) dp, delay 0 ms (line 310).
2. Spacer 8 dp.
3. Title column (offscreen layer, padding bottom 14 dp, centred) (lines 314-327):
   - `welcome_hello_eyebrow` "Welcome to", uppercased, Eyebrow, white 90 %.
   - `welcome_hello_title` "Hello," Hero 58 sp / 60 sp, white, glowing, centred.
   - `app_name` "Artefact" Hero 58 sp / 60 sp, brush gradient White → `#FFCFEA` → `#CFE0FF`, glowing.
4. Cards box: full width, `weight(1f)`, padding top 8 dp (lines 329-339). In z order:

| Card | Align / padding | Size | Fly-in (tilt, from dp, delay) | Content |
|---|---|---|---|---|
| Note paper | TopStart, start 20 | width 186 dp | −7°, (−200, 60), 120 ms | Paper tone card, padding 16: `seed_note_title` "Thought of the day" Title 15 sp in tone.accent; today `d MMM yyyy` Caption 10 sp ink 50 %; 10 dp; `welcome_note_body` "Every day is a fresh start. Embrace it with hope and courage." Caption 12 sp / 16 sp ink 75 %, max 4 lines (lines 343-352) |
| Picture card | TopEnd, end 20, top 46 | 148 × 184 dp | 6°, (220, 40), 220 ms | clip `CardShape` (30 dp); linear gradient `#8EC5FC` → `#E0C3FC` → `#F9C6D3`; mascot "flower" Happy 92 dp centred; `welcome_card_highlights` "Highlights" Title 15 sp white, padding 14 (lines 331-337) |
| Date card | TopStart, start 44, top 168 | width 176 dp | −2°, (0, 200), 320 ms | Paper tone, padding 18: weekday `EEEE` Headline 26 sp ink; `MMM d` Headline 26 sp Normal weight ink 50 %; 26 dp; `welcome_card_overview` "Daily overview" Caption ink 50 % (lines 354-363) |

Dates use `SimpleDateFormat(pattern, Locale.getDefault())`, made once (line 302).

### 2.4 Page 2 — One desk (`OneDesk`, lines 365-407)

Title: `welcome_desk_eyebrow` "One desk", `welcome_desk_title` "Everything you make,",
accent `welcome_desk_accent` "together.", body `welcome_desk_body` "PDFs, notes, to-do lists, photos
and voice notes live side by side, each on its own card."

Below, a box `weight(1f)` with a Row at BottomCenter, full width, padding horizontal 20, vertical 8,
spacing 12 dp. Two columns, each `weight(1f)`, spacing 12 dp:

| Column | Card | Fly-in (tilt, from, delay, cached) | Content |
|---|---|---|---|
| Left | List card (`GlassHost` painting a Sage card behind live glass pills) | −3°, (−120, 120), 80 ms, cached | padding 12: `seed_list_title` "Onboarding" in `ClearType.DotTitle` (Doto) 22 sp / 24 sp, tone ink, centred; 10 dp; spacing 6: `CheckPill` "Choose a theme" (checked), `CheckPill` "Customize your toolbar" (unchecked); taps do nothing |
| Left | `CollectionCard` "Files" (`desk_word_files`), Butter, height 104 dp | 2°, (−80, 200), 180 ms, cached | tap does nothing |
| Right (padding top 30 dp) | `VoiceCard` for a dummy voice note `welcome-voice`, not playing, progress 0 | 4°, (120, 100), 140 ms, cached | taps do nothing |
| Right | `CollectionCard` "Pdf" (`desk_word_pdf`), Orchid, height 104 dp | −4°, (140, 220), 240 ms, cached | tap does nothing |

These are the desk's own card components (see the desk/home docs).

### 2.5 Page 3 — PDF tools (`PdfTools`, lines 409-462)

Title: `welcome_tools_eyebrow` "Real PDF tools", `welcome_tools_title` "Read, sign and", accent
`welcome_tools_accent` "fill in.", body `welcome_tools_body` "Highlight, comment, sign, edit text,
fill forms, scan paper and recognise its words, all on your phone."

Below, box `weight(1f)`; inside it a box at BottomCenter, full width, 340 dp tall:

- **Page sheet**, centred. Fly-in −4°, from (0, 220), 60 ms, cached. Outer padding 28 dp (room for the
  shadow), 210 × 280 dp, shadow elevation 18 dp, shape `RoundedRectangle(16.dp)`, clipped, white
  `#FFFFFF`, inner padding 22, spacing 8 (lines 419-432):
  - heading bar: 60 % width, 10 dp tall, capsule, `#17141F` at 75 %;
  - spacer 4 dp;
  - 7 text lines, 6 dp tall, capsule, `#17141F` at 12 %, width 70 % when `k % 3 == 2` else 100 %;
  - flexible spacer;
  - signature box: 75 % width, 36 dp, `RoundedRectangle(8.dp)`, fill `Candy.Chip #EEF27E` at 60 %,
    1 dp border `Candy.Lemon #FFC21A`; centred text "A. Lovelace" (hard-coded) Title 18 sp italic,
    `Candy.InkBlue #2C6DB5`.
- **Tool bubbles** (`ToolBubble`, lines 454-462): 70 dp frost circle; inside a 46 dp solid accent
  circle with a 24 dp white Lucide icon.

| Icon | Accent | Align / padding | Fly-in |
|---|---|---|---|
| `Signature` | Grape `#5E5CE6` | TopStart, start 34, top 30 | −8°, (−160, 0), 200 ms |
| `Highlighter` | Tangerine `#FF9F0A` | TopEnd, end 30, top 10 | 10°, (160, −30), 260 ms |
| `ScanText` | Mint `#00BFB3` | BottomEnd, end 40, bottom 30 | −6°, (160, 80), 320 ms |
| `FilePenLine` | Bubblegum `#FF4F8B` | BottomStart, start 28, bottom 60 | 7°, (−160, 60), 380 ms |

### 2.6 Page 4 — Our promise (`Promise`, lines 464-497)

Title: `welcome_promise_eyebrow` "Our promise", `welcome_promise_title` "Yours, and", accent
`welcome_promise_accent` "only yours.", body `welcome_promise_body` "Artefact is free and open source, for everyone."

Below, box `weight(1f)`; a Column at BottomCenter, full width, padding horizontal 24, centred,
spacing 10 dp:

1. Mascot "star", Happy, 108 dp. Fly-in 0°, (0, 160), 100 ms.
2. Spacer 4 dp (so 24 dp between mascot and first row).
3. Three rows. Each: full width, fly-in 0°, (0, 80), delay 260 + 70 × i ms; frost `RoundedRectangle(22.dp)`;
   padding horizontal 14, vertical 12; a 34 dp accent circle with an 18 dp white icon; 12 dp; label
   `ClearType.BodyStrong` (SemiBold 15 sp / 22 sp) in `c.ink` (light `#172033`, dark `#EEF1FF`).

| i | Icon | Accent | Label |
|---|---|---|---|
| 0 | `ShieldCheck` | Mint `#00BFB3` | `welcome_promise_1` "No ads, ever" |
| 1 | `UserRound` | Sky `#0A84FF` | `welcome_promise_2` "No account to make" |
| 2 | `Sparkles` | Bubblegum `#FF4F8B` | `welcome_promise_3` "Your files never leave your phone" |

### 2.7 Phone vs tablet / landscape

No size or orientation branches in `ui/onboarding/Onboarding.kt` (whole file checked). Card
positions are fixed dp offsets from the content box edges; on a short landscape screen the
`weight(1f)` content box shrinks and cards may overlap the title or be cut (inferred from the
layout, not tested).

## 3. Components

### 3.1 Skip chip (lines 152-168)

| Property | Value |
|---|---|
| Component | `GlassChip` (natural glass, `ui/glass/Buttons.kt:268-283`) |
| Height | 36 dp; content padding horizontal 18 dp |
| Label | `welcome_skip` "Skip", `ClearType.BodyStrong`, `c.hero` (white); chip ink `c.hero` |
| Tap haptic | `Feel.Fall` (quick-fall primitive 0.5; fallback `GESTURE_END`; `ui/glass/Haptics.kt:103, 124`) |
| Tap | if current page < 3: `vm.finishOnboarding()`; on page 4 nothing |
| Alpha | `1 − clamp(position − 2, 0, 1)` where position = page + offset fraction: fades out while swiping from page 3 to 4, gone on page 4 (still composed) |

### 3.2 Page dots (`Dots`, lines 194-228)

Own graphics layer, frost capsule, padding horizontal 12, vertical 9 dp. Inner size: width
26 + (8 + 7) × 3 = 71 dp, height 8 dp (total 95 × 26 dp).

Drawn each frame from `at = clamp(page + offset, 0, 3)`: for dot i, `share = clamp(1 − |at − i|, 0, 1)`;
width = 8 + (26 − 8) × share dp; height 8 dp; corner radius 4 dp; colour `c.hero` (white) at alpha
0.45 + 0.55 × share; dots placed left to right with a 7 dp gap after each. The current dot is a
26 dp pill that stretches and slides with the finger. Not tappable.

### 3.3 Continue / Get started (lines 176-189)

| Property | Value |
|---|---|
| Component | `GlassPill` (`ui/glass/Buttons.kt:230-243`), candy tinted (white ink) |
| Size | full width, height 58 dp |
| Tint | `tintAt` lambda read while drawing: lerp between page accents Grape `#5E5CE6`, Bubblegum `#FF4F8B`, Tangerine `#FF9F0A`, Mint `#00BFB3` by swipe position (`PageAccents`, `accentAt`, lines 98-104) |
| Content | text `welcome_next` "Continue" (pages 1–3) or `welcome_start` "Get started" (page 4), `ClearType.BodyStrong` at 17 sp, white; then `LucideIcons.ChevronRight` 20 dp white |
| Tap, pages 1–3 | haptic `Feel.Tap` (button's own); `pager.animateScrollToPage(page + 1, Fluid.push())` = tween 420 ms × duration on the user curve (default cubic-bezier(0.32, 0.72, 0, 1)) |
| Tap, page 4 | button haptic off (`tap = null`); plays `Feel.Confirm` (click 0.6, click 1.0 after 70 ms); `vm.finishOnboarding()` |
| "last" | `pager.currentPage == 3` (the settled/nearest page) |

### 3.4 Mascots

`PagedMascot` (lines 294-298) = `Mascot(type, mood, size, paused = idle)`, where `idle` = no scroll
in progress and this is not the current page (line 128). Interactive (tap = jump). See 02-mascot.md.

## 4. Interactions and motion

### 4.1 Pager

- Swipe horizontally between 4 pages; fling/snap is the Compose `HorizontalPager` default (no custom
  fling behaviour in the file).
- Page haptic: `Feel.Tick` on every change of `currentPage` except the first value (lines 115-121).
  Tick = tick primitive 0.8 (fallback `CLOCK_TICK`) (`ui/glass/Haptics.kt:97, 118`).
- Page alpha: `1 − clamp(|offset|, 0, 1) × 0.6`, offset = `(currentPage − page) + currentPageOffsetFraction`,
  `ModulateAlpha` (lines 126, 130-135). Pages move exactly with the finger; no extra parallax.

### 4.2 Card fly-in and sway (`flyIn`, lines 252-292)

Per card parameters: `tilt` (°), `from` (dp offset), `delayMs`, `cache`.

1. Waits until its page is mostly on screen: `|offset| < 0.6` (line 264). Each page's entrance plays
   when you arrive. It plays once per composition of that page (the pager keeps one page either side).
2. Waits `delayMs`.
3. Animates `p` 0 → 1 with `tween(620 ms, Fluid.Ease)` (user curve; not scaled by the duration setting) (line 266).

Per frame, `v = p`, `o = offset`, `a = |o|`, `sway = a < 1 ? 2·o·(1 − a) : 0`:

| Property | Value |
|---|---|
| translationX | `lerp(from.x, 0, v)` dp + `sway × width × 0.18` |
| translationY | `lerp(from.y, 0, v)` dp |
| rotationZ | `lerp(2·tilt, tilt, v)` + `sway × 6°` |
| alpha | `v` (ModulateAlpha) |

Sway is 0 at rest and on the neighbour page and peaks mid-swipe, so cards lean into the swipe.
Cached cards are rendered to an offscreen texture while flying or swaying (`p.isRunning` or
0.001 < |o| < 1), drawn live at rest (lines 284-290). While moving, live glass inside a card
re-records its backdrop ~10×/s instead of every frame (`throttleBackdrops`, lines 268-291).

### 4.3 Leaving

`finishOnboarding` changes the route `welcome` → `Home`: the route host's forward push (new screen
slides in from +24 % width and fades in at 1.25×; welcome drifts −10 % and fades at 1.6×; 420 ms ×
duration) (`ui/ClearApp.kt:380-395`). The wallpaper glides from Welcome to Desk mood over 900 ms
(`ui/glass/Backdrops.kt:132`).

## 5. State

| State | Kind | Source |
|---|---|---|
| `PagerState` (4 pages) | `rememberPagerState` default argument; also kept by the route host's saveable holder | lines 111, `ui/ClearApp.kt:350` |
| `onboarded` | VM `mutableStateOf`, pref `app/onboarded` | `ui/AppViewModel.kt:2942-2949` |

What finishing sets (`finishOnboarding`, `ui/AppViewModel.kt:2945-2949`):

1. `onboarded = true` and pref `onboarded = true` (prefs file `app`).
2. `seedNotes()` (`ui/AppViewModel.kt:2956-2973`): after notes load, only if the notes store is fresh
   and empty, creates a Text note `seed_note_title` "Thought of the day" with body `seed_note_body`
   "Every day is a fresh start. Embrace it with \*\*hope and courage\*\*, and let each moment inspire you
   to grow and shine \*\*brighter\*\* than before." then 5 ms later a List note `seed_list_title`
   "Onboarding" with items "Choose a theme", "Customize your toolbar", "Try Quick Look"
   (`seed_list_1..3`), all unchecked. The list is created last so it leads the desk.

Nothing else (theme, language, permissions) is set by the welcome. Process death: the page index is
in the saveable holder; `onboarded` is from prefs.

## 6. Backend

None. No engine calls, no permissions, no files besides the seeded notes (Notes store) and the
`onboarded` pref.

## 7. Edge cases

- Skip on page 4 does nothing (it is invisible there) (line 155).
- Tapping Continue repeatedly mid-animation: each tap calls `animateScrollToPage(currentPage + 1)`;
  `currentPage` is the nearest page (Compose behaviour), so a fast double tap may skip ahead.
- Showing the welcome again does not clear the pref; if the app is killed before finishing, the next
  start goes straight to the desk (`ui/AppViewModel.kt:2951-2954`).
- Seeding is skipped when any note exists or the store isn't fresh (`ui/AppViewModel.kt:2960`).
- Dark mode: body text uses `c.inkSoft`; frost and card paints switch alphas (above).
- RTL: the pager follows layout direction (Compose default); fly-in offsets and tilts are not mirrored.
- Large font: titles are fixed sp, so they grow; no max-lines on titles.

## 8. Screenshots

(filled in on the second pass)

## 9. Rust port notes

| Element | rust-glass | Missing / to build |
|---|---|---|
| Pager | none | MISSING: horizontal pager with snap, offset fraction, `animateScrollToPage`; `widgets/drag.rs` + `widgets/scroll.rs` can be a base |
| Skip chip | `widgets/button.rs` (glass chip) | alpha driven by pager position |
| Continue pill with animated tint | `widgets/button.rs` | per-frame tint colour lerp |
| Page dots | none | draw with `Painter::fill` rounded rects (`paint.rs:523`) |
| Frost fill + gradient rim | `Painter::fill`, `Painter::gradient`, `Painter::stroke` (`paint.rs:523-556`) | gradient stroke may be missing |
| Glowing hero text with gradient words | `Painter::text` (`paint.rs:604`) | MISSING: text shadow blur 22 px; gradient-filled text spans |
| Tilted cards (rotationZ), per-layer alpha | none | MISSING: rotated layer transforms |
| Shadowed page (18 dp elevation) | `Painter::shadow` (`paint.rs:556`) | |
| Desk cards (`CollectionCard`, `VoiceCard`, `CheckPill`, `GlassHost`) | see desk docs | |
| Mascot | none | MISSING: vector path fill (see 02-mascot.md) |
| Haptics Tick / Tap / Fall / Confirm | `haptics.rs:14` | |
