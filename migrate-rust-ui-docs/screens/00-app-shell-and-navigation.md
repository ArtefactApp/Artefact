# 00 — App shell and navigation

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` unless they start with
`AndroidManifest.xml` or `res/` (both under `android/app/src/main/`).

## 1. Purpose

The shell is everything around the screens: the one activity (`MainActivity`), the one
`AppViewModel`, the glass stage that stacks wallpaper, screens, chrome and overlays, the route
host that slides screens in and out, the document "reveal" that zooms a document out of the
spot you tapped, the over-screen layer for full-screen tools, the dock, the toasts, the open
spinner, the app-wide dialogs, Back handling, intents from other apps and widgets, the keyboard
shortcuts and keep-screen-on.

- App entry: launcher icon (`AndroidManifest.xml:103-106`), Share to Artefact (`AndroidManifest.xml:110-140`),
  Quick Preview's Open/Expand (`preview/QuickPreviewActivity.kt:199-214`), home-screen widgets
  (`widget/ArtefactWidgets.kt:185-194`), the Read aloud notification (`ReadAloudService.kt:98-101`),
  Files ▸ Open in new window (`ui/AppViewModel.kt:3592-3602`, a second activity, see §7).
- App exit: Back on a route with no enabled handler falls through to the system (leaves the app).
  A document opened by another app finishes the activity when it closes (`MainActivity.kt:106-107`,
  `ui/AppViewModel.kt:316`).

## 2. Layout

### 2.1 Window

| Item | Value | Source |
|---|---|---|
| Theme | `Theme.Artefact`, parent `android:Theme.Material.Light.NoActionBar` (night: `Theme.Material.NoActionBar`) | `res/values/themes.xml:8`, `res/values-night/themes.xml:5` |
| Window background (before first frame) | light `#FFA9BFE2`, dark `#FF0E191E` | `res/values/themes.xml:4`, `res/values-night/themes.xml:3` |
| Splash | background = window background; icon `@mipmap/ic_launcher_foreground` on white | `res/values/themes.xml:12-14` |
| Edge-to-edge | `enableEdgeToEdge`, status and navigation bar both `SystemBarStyle.auto(TRANSPARENT, TRANSPARENT)` | `MainActivity.kt:82-85` |
| Nav bar contrast scrim | off (`isNavigationBarContrastEnforced = false`) | `MainActivity.kt:86` |
| Bar icon colour (no document open) | light icons in dark theme, dark icons in light theme, set every recomposition | `ui/ClearApp.kt:154-161` |
| Bar icon colour (document open) | the viewer sets its own (not done here) | `ui/ClearApp.kt:151` |
| Soft input | `adjustResize` | `AndroidManifest.xml:102` |

### 2.2 Composition root

`ClearApp` (`ui/ClearApp.kt:122-135`) nests, outside to inside:
`ClearTheme(vm.theme)` → `PdfcraftTheme(vm.theme)` → `ProvideGlassHaptics` → `ProvideScreenInk(enabled = GlassSettings.adaptive)`
(one window luminance sampler for adaptive ink) → `CompositionLocalProvider(LocalGlassOverlayHost, LocalHomeVm)` → `Shell`.

`vm.theme` is a `ThemeChoice` (System, Light, Dark), pref key `theme` in prefs file `app`
(`ui/AppViewModel.kt:977-983`, `ui/Theme.kt:83`).

### 2.3 The glass stage, back to front

`GlassStage` (`ui/glass/Backdrops.kt:295-335`) has four layers. Each lower layer is recorded as a
backdrop the higher layers' glass can refract.

| z | Layer | Content in the shell | Source |
|---|---|---|---|
| 0 | wallpaper | `Aurora(mood)` (sky + 5 light blooms, or the Liquid/Custom wallpaper image) | `ui/ClearApp.kt:198`, `ui/glass/Backdrops.kt:110-134` |
| 1 | screens | (a) the route host; (b) the plain ground while expanding from Quick Preview; (c) the document reveal; (d) the over-screen layer | `ui/ClearApp.kt:199-252` |
| 2 | chrome | the Create dock; the toast | `ui/ClearApp.kt:253-283` |
| 3 | overlay portal | every `GlassDialog`, `GlassOverlay`, sheet, menu (app-level dialogs land here through `LocalGlassOverlayHost`) | `ui/glass/Backdrops.kt:290-294, 332` |

While any overlay is up, layers 0+1 (and separately layer 2) are composited offscreen as one
texture so a moving sheet does not re-blur the scene each frame (`ui/glass/Backdrops.kt:310-326`).

Inside layer 1, in draw order (later = on top):

1. Route host box: `fillMaxSize`, horizontal `safeDrawing` insets padding (`ui/ClearApp.kt:200`).
2. Quick Preview ground: full-screen `pdfColors.desk` while `vm.expandingPreview` (`ui/ClearApp.kt:216-224`).
3. Document reveal: `Reveal(doc) { Viewer(vm, it) }` (`ui/ClearApp.kt:226`).
4. Over-screen box: horizontal `safeDrawing` padding; holds touches when anything is in it (`ui/ClearApp.kt:231-251`). Its children in z order:
   `ToolScreenHost` (`vm.toolScreen`), `SignaturePadScreen` (`vm.signaturePad`), `CertSignScreen` (`vm.certSign`),
   `PresentMode` (`vm.presenting`), `PhotoEditScreen` for a note picture (`vm.editingPhoto`),
   `PhotoEditScreen` for a picture file (`vm.editingImage`), `MindMapPreview` (`vm.previewingMap`), `CreateIdScreen` (`vm.idCreate`).

"Under the document" (`underDoc`, `ui/ClearApp.kt:196`): once a document fully covers the screen
(`reveal.covering`, progress ≥ 1) or while expanding from Quick Preview, the wallpaper and the
route host are not drawn at all.

### 2.4 Wallpaper mood per route

`ui/ClearApp.kt:178-187`. Each mood moves the 5 bloom centres; the glide is `tween(900 ms, Fluid.Ease)`
per bloom (`ui/glass/Backdrops.kt:129-133`). Bloom positions are fractions of the screen
(`ui/glass/Backdrops.kt:82-96`).

| Condition (first match) | Mood | Radius | Light-theme painting |
|---|---|---|---|
| route `welcome` | Welcome | 0.70 | none |
| Settings open | Settings | 0.55 | none |
| a note open | Note | 0.68 | none |
| route `page:Thoughts` | Thoughts | 0.68 | `R.drawable.sky_thoughts` |
| route `page:Today` | Today | 0.70 | `R.drawable.sky_today` |
| tab Files | Files | 0.58 | none |
| tab Tools | Tools | 0.62 (default) | none |
| otherwise | Desk | 0.62 | `R.drawable.sky_desk` |

### 2.5 The viewer container

`Viewer` (`ui/ClearApp.kt:301-321`): outer box `pdfColors.desk` (light `#DCE3EE`, dark `#090A18`;
`ui/Theme.kt:99`, `ui/theme/ClearTheme.kt:135,160`). Inner box:

| `vm.statusBarInDocuments` (pref `statusBarInDocuments`, default false; `ui/AppViewModel.kt:989-995`) | Insets | Background |
|---|---|---|
| false | horizontal `safeDrawing` (keeps clear of a sideways camera cutout) | `pdfColors.surface` (light `#F5F7FB`, dark `#12132B`; `ui/Theme.kt:92`) |
| true | horizontal `navigationBars` only | none |

Inside: its own `ProvideScreenInk`, and `LocalGlassSurface = clear.glass` so viewer glass wears
the theme's glass wash (`ui/ClearApp.kt:311-314`). A workbook shows `SheetViewer`, anything else
`ViewerScreen` (`ui/ClearApp.kt:316`).

### 2.6 Toast position

`ui/ClearApp.kt:276-282`: bottom-centre, `navigationBarsPadding`, start/end 16 dp, bottom padding
100 dp on the desk, 92 dp over a document (above the viewer's bottom bar), 20 dp elsewhere.

### 2.7 Phone vs tablet

The shell has no window-size branches (checked `ui/ClearApp.kt:1-576`). Tablet behaviour lives in
the screens. Horizontal `safeDrawing` padding keeps every screen out of a landscape cutout or
side nav bar (`ui/ClearApp.kt:200, 233`).

## 3. Components

| Component | Where | Notes |
|---|---|---|
| `GlassStage` | `ui/ClearApp.kt:197` | see §2.3 |
| `Aurora` wallpaper | `ui/ClearApp.kt:198` | see §2.4 |
| Route host | `ui/ClearApp.kt:201-212, 348-400` | see §4.1 |
| Document reveal | `ui/ClearApp.kt:226, 426-483` | see §4.2 |
| `CreateDock` (the desk's dock / + fan / recorder) | `ui/ClearApp.kt:269-275` | shown when: on the desk (route Home or `page:Today`, no document, no tool/over-screen), or the dock is morphing into a note's toolbar (`dockIntoNote`), or a voice memo records on `page:Thoughts`; never while a photo/image editor, map preview or presentation is up. `intoNote`/`fromNote` flags drive its morph to/from the note toolbar (`ui/ClearApp.kt:256-266`). Its own doc covers it. |
| `GlassToast` | `ui/ClearApp.kt:276-282`, `ui/glass/Overlays.kt:520-536` | one at a time from `vm.messages`. Shown 3 200 ms, or 6 000 ms when it has an action; then 220 ms gap before the next (`ui/ClearApp.kt:143-150`). Enter: `GlassMotion.morph()` spring, translateY 24 dp→0, alpha 0→1. Max width 520 dp, capsule glass, `clear.frost`, blur 12 dp, lens 12/24 dp; padding start 20, end 6 (with action) or 20, top/bottom 6. Tapping the action runs it and hides the toast. |
| Open spinner | `ui/ClearApp.kt:288-297, 323-329` | only if `vm.opening` stays true for 350 ms. `GlassOverlay` with `GlassLoader(size = 76.dp)` centred: glass circle, `clear.frost`, blur 12 dp, Material `LoadingIndicator` at 78 % size in `Candy.Sky #0A84FF`; appears with `Fluid.quick()` scale 0.8→1 + alpha (`ui/glass/Loader.kt:30-46`). |
| `FileMenu` | `ui/ClearApp.kt:286` | only with no document; keyed by its anchor; dismiss clears `vm.fileMenu`. |
| `FileDialogs` | `ui/ClearApp.kt:287` | rename/delete dialogs (Files doc). |
| App dialogs | `ui/ClearApp.kt:485-576` | table below |

### 3.1 App-wide dialogs (`Dialogs`, `PasswordDialog`)

All are `GlassDialog`. Body text style `ClearType.Body` (15 sp/22 sp regular), colour `c.inkSoft` unless noted.

| Trigger (vm field) | Title (id → English) | Icon / accent | Body | Buttons | Source |
|---|---|---|---|---|---|
| `passwordRequest` | `root_enter_password` "Enter password" | `LucideIcons.LockOpen` / `Candy.Grape #5E5CE6` | `root_password_body` "%1$s is protected. Please enter the password to open the document." with the file name in italics; then 14 dp; masked `GlassTextField` "Password" (`common_password`), focused on show, red (error) when `wrong` and empty; IME Done submits if not empty | OK (`common_ok`) → `answerPassword(pw)`; Cancel (`common_cancel`) → `answerPassword(null)` | `ui/ClearApp.kt:546-576`, `ui/AppViewModel.kt:206-224` |
| `idImport` | (in `IdPasswordDialog`) | | | | `ui/ClearApp.kt:490` |
| `signFieldChoice` | (in `SignFieldChoiceDialog`) | | | | `ui/ClearApp.kt:491` |
| `authorPrompt` | `home_author_title` "Your name on comments" | `UserRound` / `Candy.Sky` | `root_author_prompt_body` "Add a name to show who made each comment. You can change it later in Preferences."; 14 dp; field `common_your_name` "Your name" | Save → `toolPrefs.author = name.trim()`, `prefsChanged++`; Skip (`root_skip`) | `ui/ClearApp.kt:492-503` |
| `readOnlyPrompt` | `root_read_only_title` "File is read-only" | `Lock` / `Candy.Tangerine #FF9F0A` | `root_read_only_body` "Your changes to %1$s can't be saved where the file is. Save a copy to keep them." | Save a copy → `answerReadOnly(true)`; Discard (`root_discard`) → `answerReadOnly(false)`; outside/back → `answerReadOnly(null)` (stays open) | `ui/ClearApp.kt:504-510`, `ui/AppViewModel.kt:321-344` |
| `linkPrompt` | `root_open_link_title` "Open web page" | `Link` / `Candy.Sky` | `root_open_link_body` "Do you want to open the page at %1$s?" with only `scheme://host[:port]` shown | Open / Cancel | `ui/ClearApp.kt:511-517` |
| `scriptAlerts.first()` | none | `Info` / `Candy.Grape` | the script's message, colour `c.ink` | OK | `ui/ClearApp.kt:518-522` (max 20 queued, `ui/AppViewModel.kt:63`) |
| `confirmDeleteAllBookmarks` | `root_delete_bookmarks_title` "Delete all bookmarks?" | `BookmarkMinus`, destructive | `root_delete_bookmarks_body` "All of this document's bookmarks are removed." | Delete all / Cancel | `ui/ClearApp.kt:523-528` |
| `readingModeBlocked` | `root_reading_mode_title` "Reading Mode" | `BookOpenText` / `Candy.Sky` | `root_reading_mode_body` "Tools work on the page itself. Choose Continuous or Single page in View settings to use this one." | OK | `ui/ClearApp.kt:529-534` |
| `busy` (a message) | none, not dismissible | — | Row: `GlassLoader(48.dp)`, 16 dp, message in `ClearType.BodyStrong` `c.ink` | none | `ui/ClearApp.kt:535-543` |

## 4. Interactions and motion

### 4.1 Routes

The route is a string computed every recomposition from view-model state, first match wins
(`ui/ClearApp.kt:167-173`):

| Order | Condition | Route | Screen | Depth (`ui/ClearApp.kt:332-337`) |
|---|---|---|---|---|
| 1 | `!vm.onboarded` | `welcome` | `Onboarding(vm)` (see 01-onboarding.md) | 0 |
| 2 | `vm.settingsOpen` | `settings` | `SettingsScreen(vm)` | 2 |
| 3 | `vm.openNote != null` | `note:<id>` | `NoteEditor(vm, id)` | 2 |
| 4 | `homeTab == Home` and `deskPages` not empty | `page:<last DeskPage name>` (`page:Today` / `page:Thoughts`) | `TodayScreen(vm)` / `ThoughtsScreen(vm, desk)` | 1 |
| 5 | otherwise | `homeTab.name`: `Home` / `Files` / `Tools` | `HomeScreen(vm, desk)` / `FilesScreen(vm, onBrowse)` / `ToolsScreen(vm)` | Home 0, others 1 |

`HomeTab` = Home, Files, Tools (`ui/home/HomeModel.kt:10`). `DeskPage` = Today, Thoughts
(`ui/home/DeskPages.kt:86`). `deskPages` is a stack: `openDeskPage(p)` removes `p` then pushes it
and sets `homeTab = Home`; `closeDeskPage()` pops (`ui/AppViewModel.kt:3223-3235`).

How each route is reached:

| Route | Reached from | Source |
|---|---|---|
| `welcome` | first run (`onboarded` pref false); Settings ▸ "Show the welcome again" (`settings_show_welcome`) → `showWelcomeAgain()` closes Settings and clears `onboarded` (not saved to prefs) | `ui/AppViewModel.kt:2942-2954`, `ui/desk/SettingsScreen.kt:216` |
| `settings` | `SettingsButton` in each tab header; desk four-dot menu ▸ Settings; desk page menus ▸ Settings; desk category chip long-press ▸ "Arrange categories" (also sets `settingsPageRequest = "categories"`) | `ui/desk/Common.kt:197-202`, `ui/home/HomeScreen.kt:383-391, 428`, `ui/home/DeskPages.kt:267, 629` |
| `note:<id>` | 15 call sites set `vm.openNote` (note cards, `newNote`, widgets via `openNoteFromWidget`) | `ui/AppViewModel.kt:2976-2980, 3403-3408`, `ui/home/HomeScreen.kt:341` |
| `page:Today` / `page:Thoughts` | desk four-dot menu; desk page menus; a "Thought of the day" note card; the Thoughts card on Today | `ui/home/HomeScreen.kt:341, 418-419`, `ui/home/DeskPages.kt:266, 626, 655` |
| `Files` | desk four-dot menu; desk Files / Pdf / Snapshots / Recent cards; dock search (`searchFromDock`, also focuses Files search); widgets (`EXTRA_OPEN_FILES`, `EXTRA_OPEN_STARRED`); desk page menu | `ui/home/HomeScreen.kt:356-362, 420`, `ui/AppViewModel.kt:3316-3319`, `MainActivity.kt:210-217`, `ui/home/DeskPages.kt:627` |
| `Tools` | desk four-dot menu; desk page menu | `ui/home/HomeScreen.kt:421`, `ui/home/DeskPages.kt:628` |

### 4.2 Screen transition (route host)

`RouteHost` (`ui/ClearApp.kt:339-400`). One progress `p` (Animatable, starts 1).

On a route change (`ui/ClearApp.kt:355-363`):

1. `forward = depth(new) >= depth(old)`.
2. `leaving = old`, `shown = new`, `p.snapTo(0)`.
3. `p.animateTo(1, if (forward) Fluid.push() else Fluid.pop())`, then `leaving = null`.

| Spec | Value | Source |
|---|---|---|
| Push | `tween(420 ms × duration)` | `ui/glass/Motion.kt:151` |
| Pop | `tween(360 ms × duration)` | `ui/glass/Motion.kt:154` |
| duration multiplier | `MotionSettings.duration`, clamped 0.3–3, default 1, pref `motion_duration` in prefs file `glass` | `ui/glass/Motion.kt:74, 148, 106` |
| Easing | `MotionSettings.curve`, default `EaseCurve.Drawer` = cubic-bezier(0.32, 0.72, 0, 1), pref `motion_curve` ("x1,y1,x2,y2") | `ui/glass/Motion.kt:54, 70, 103-105` |
| Springs / Motion style (bounce, speed) | not used | `ui/ClearApp.kt:340-341` |

Per frame (`ui/ClearApp.kt:380-395`), `v = p`, `dir = +1` forward, `-1` back, `W` = layer width:

| Layer | translationX | alpha |
|---|---|---|
| New (shown) | `dir × W × 0.24 × (1 − v)` | `clamp(v × 1.25, 0, 1)` |
| Old (leaving) | `−dir × W × 0.10 × v` | `clamp(1 − v × 1.6, 0, 1)` |
| Hidden (kept desk) | 0 | 0, and all touches swallowed (`BlockTouches`, `ui/ClearApp.kt:402-407`) |

Alpha is applied with `CompositingStrategy.ModulateAlpha` (per draw, no offscreen pass). No scale,
no shadow, no corner rounding on route changes. The old screen is drawn under the new one (list
order `desk, leaving, shown`, `ui/ClearApp.kt:369-373`).

Interrupting: a new route mid-transition restarts the effect: the half-gone screen is dropped at
once, the current `shown` becomes `leaving` and `p` snaps to 0 (`ui/ClearApp.kt:355-361`).

Kept alive: once the desk (`Home`) has been shown, it stays composed, hidden, under any other route
so returning to it rebuilds nothing (`ui/ClearApp.kt:364-373`). Other routes are disposed when
off-screen but their `rememberSaveable` state is kept per route by a `SaveableStateHolder`
(`ui/ClearApp.kt:350, 396`).

Depth examples: Home→Files forward (0→1); Files→Settings forward (1→2); Settings→Home back;
Files→Tools forward (equal depth counts as forward); note→Home back; welcome→Home forward (0→0).

### 4.3 Document reveal (open / close a document)

`Reveal` (`ui/ClearApp.kt:426-483`). Progress `p` 0 (gone) to 1 (covering).

| Phase | Spec | Source |
|---|---|---|
| Open | `spring(dampingRatio = 1, stiffness = 260 × speed, visibilityThreshold = 0.001)`; `speed` = `MotionStyle.speed` clamped 0.4–2.5 (default style is Bouncy, speed 0.92 → 239.2) | `ui/ClearApp.kt:451`, `ui/glass/Motion.kt:40, 43, 133` |
| Close | `Fluid.dismiss()` = `tween(260 ms × duration, Fluid.Ease)` | `ui/ClearApp.kt:453`, `ui/glass/Motion.kt:160` |

Per frame, `v = clamp(p, 0, 1)`:

| Property | Value |
|---|---|
| transform origin | the last touch-down point (window px, recorded in `MainActivity.dispatchTouchEvent`, `MainActivity.kt:44-50`) relative to the reveal box, as fractions clamped 0–1; middle (0.5, 0.5) when there was none |
| scale X/Y | `0.3 + 0.7 v` |
| alpha | `clamp(2.5 v, 0, 1)` |
| corner radius | `(1 − v) × 44 dp` rounded rect |
| clip | on while `v < 1` |

The touch point is captured when the document appears and kept for the way back
(`ui/ClearApp.kt:444-449`). While closing, the last document is still drawn until `p ≤ 0`
(`ui/ClearApp.kt:441-461`). `vm.deskStill` is true only when `p ≤ 0` or `p ≥ 1`; desk cards do not
re-sort while a document moves (`ui/ClearApp.kt:190-193`, `ui/AppViewModel.kt:96-100`).

From Quick Preview (`vm.expandingPreview`): the route host is hidden and a plain `pdfColors.desk`
ground fills the screen; `LastTouch.x` is set to NaN (horizontal centre); once the document
covers, `expandingPreview` clears (`ui/ClearApp.kt:214-224`). `LastTouch.y` is left as is (the last
touch in this process's `MainActivity`, or NaN): unclear whether the comment's "grows from the
bottom" is achieved (`ui/ClearApp.kt:219-220`). The window itself fades in over the preview card
in 180 ms on cubic-bezier(0.32, 0.72, 0, 1) (`res/anim/preview_open_enter.xml`, `res/interpolator/ui_curve.xml`);
the card holds still meanwhile (`res/anim/preview_open_exit.xml`).

### 4.4 Over-screen layer

Tool screens, signature pad, certificate signing, Present mode, photo editors, mind-map preview and
Create ID appear over whatever is under them (desk or document) with no shell transition; each
screen animates itself. While any is present the layer holds all touches so a tap on a dead area
never reaches the desk/document under it (`ui/ClearApp.kt:227-233`, `HoldsTouches` `ui/ClearApp.kt:409-418`).

`ToolScreen` kinds (`ui/ToolScreen.kt:4-12`, host `ui/ToolScreens.kt:511-523`):

| Kind | Opened by | Screen |
|---|---|---|
| `Compress(doc)` | `openCompress` `ui/AppViewModel.kt:1247` | `CompressScreen` |
| `Combine(doc?)` | `ui/AppViewModel.kt:1254, 2323, 3564` | `CombineScreen` |
| `Protect(doc)` | `ui/AppViewModel.kt:1256` | `ProtectScreen` |
| `Create` | `openCreate` `ui/AppViewModel.kt:1258, 1265` | `CreateSourcesScreen` |
| `Crop(doc)` | `ui/AppViewModel.kt:1267` | `CropScreen` |
| `Export(doc)` | `ui/AppViewModel.kt:730` | `ExportScreen` |
| `Scan` | `startScan` `ui/AppViewModel.kt:1268`; restored scan `2266`; `2671` | `ScanScreen` |

### 4.5 Back

`android:enableOnBackInvokedCallback="true"` (`AndroidManifest.xml:34`); no predictive-back
animation is coded (no `PredictiveBackHandler` in the source). Compose calls the most recently
registered enabled `BackHandler`; screen and overlay handlers are composed after the shell's, so
they normally take Back first (platform behaviour, not app code).

Shell handlers (`ui/ClearApp.kt:162-165`):

| Enabled when | Back does |
|---|---|
| a document is open and no tool screen | `vm.closeDocument()` |
| no document, onboarded, Settings closed, no note, tab ≠ Home, no tool screen | `homeTab = Home` |
| a note picture is being edited | `editingPhoto = null` |
| no document, onboarded, Settings closed, no note, tab Home, desk pages open, no tool screen | `closeDeskPage()` |

Other handlers that take Back (outside the shell): dialogs/sheets/menus (`ui/glass/Overlays.kt:122, 209, 409`, `ui/Components.kt:220`,
`ui/glass/LiquidMorph.kt:203`, `ui/glass/MorphButton.kt:226`), the dock's fan and recorder (`ui/home/CreateDock.kt:187-188`),
Settings sub-page → root → close (`ui/desk/SettingsScreen.kt:100`), note editor `closeNote()` (`ui/notes/NoteEditor.kt:116`),
Files selection / search clear (`ui/desk/FilesScreen.kt:117-118`), tool screens (`ui/ToolScreens.kt:108, 185, 543`),
the viewer's search/tool/selection (`ui/viewer/ViewerScreen.kt:218`), Pages, comments, Present, photo editor, map preview
(`ui/viewer/PagesScreen.kt:115`, `ui/viewer/CommentList.kt:137`, `ui/viewer/PresentMode.kt:65`, `ui/notes/PhotoEditor.kt:494`, `ui/notes/MindMap.kt:867, 1284`).

Welcome: no handler, Back leaves the app.

Closing a document (`ui/AppViewModel.kt:302-318`): leaves the active tool, then if there are
unsaved changes that can't be written back, shows the read-only dialog; else clears `document`,
saves position + file, closes the engine document, refreshes Recent, and if the document came from
another app sends `leave` → the activity `finish()`es (`MainActivity.kt:107`). The same `leave`
fires when a map preview or picture opened by another app closes (`ui/AppViewModel.kt:2879-2893`).

### 4.6 Keyboard shortcuts

`MainActivity.onKeyDown` → `vm.viewerKey(keyCode, ctrl)` (`MainActivity.kt:164-165`). Only when
pref `keyboardShortcuts` is on (default off), a document is open, no tool screen, not Reading Mode
(`ui/AppViewModel.kt:633-653, 968-974`):

| Key | Action |
|---|---|
| Ctrl+P | print |
| Ctrl+= / Ctrl++ / Ctrl+Numpad + | zoom in one step at view centre |
| Ctrl+− / Ctrl+Numpad − | zoom out one step |
| N, Page Down | next page |
| P, Page Up | previous page |
| ↓ / ↑ | scroll by 10 % of view height |
| → / ← | scroll by 10 % of view width |

### 4.7 Keep screen on

A loop every 5 000 ms sets `FLAG_KEEP_SCREEN_ON` when pref `keepScreenOn` is on, a document is
open and the last user interaction was under 30 minutes ago; else clears it
(`MainActivity.kt:151-158, 161, 167-170`, `ui/AppViewModel.kt:959-965`).

### 4.8 Haptics

The shell plays none itself. Feel kinds and their vibration primitives: `ui/glass/Haptics.kt:35, 95-125`.

## 5. State

| State | Kind | Source |
|---|---|---|
| `document: OpenDocument?` | VM, private set | `ui/AppViewModel.kt:83` |
| `opening` | VM | `ui/AppViewModel.kt:93` |
| `deskStill` | VM, written by shell | `ui/AppViewModel.kt:100` |
| `messages` | `Channel<Message>(BUFFERED)`; `Message(text, actionLabel?, action?)` | `ui/AppViewModel.kt:57, 102, 111-113` |
| `leave`, `intents`, `prints`, `saveCopyRequests`, `filePicks`, `cameraShots`, `imagePicks`, `photoPicks`, `notePhotoPicks`, `audioPicks`, `noteCameraShots`, `accessRequests`, `micRequests` | channels the activity drains (§6) | `ui/AppViewModel.kt:140, 292, 295, 695, 2218, 2221, 2011, 3705, 3020, 3029, 3021, 3375, 1118` |
| `onboarded` | VM, pref `onboarded` | `ui/AppViewModel.kt:2942-2949` |
| `settingsOpen`, `homeTab`, `deskPages`, `openNote`, `fileMenu` | VM, in memory | `ui/AppViewModel.kt:3198-3202, 3223, 2760` |
| `toolScreen`, `signaturePad`, `certSign`, `idCreate`, `presenting`, `editingPhoto`, `previewingMap`, `editingImage`, `busy` | VM, in memory | `ui/AppViewModel.kt:1242, 1321, 1434, 1447, 2855, 2873, 2876, 2886, 1305` |
| `expandingPreview` | VM | `ui/AppViewModel.kt:203` |
| `noteBarHidden` | VM, written by shell during dock↔note-toolbar morph | `ui/AppViewModel.kt:2908`, `ui/ClearApp.kt:264` |
| `keepScreenOn`, `keyboardShortcuts`, `theme`, `statusBarInDocuments`, `quickPreview`, `keepCopies` | prefs file `app` | `ui/AppViewModel.kt:809, 959, 968, 977, 989, 2917, 2931` |
| route UI state | `rememberSaveableStateHolder` keyed by route | `ui/ClearApp.kt:350` |
| scan in progress | `SavedStateHandle` key `scan` | `ui/AppViewModel.kt:66, 2234-2268` |

`OpenDocument` (`ui/OpenDocument.kt:25-102`): engine `id`, `info` (observable), `source` URI (for
write-back), working `file`, `images`, `password`, `viewer`, `controller`, `search`, `selection`,
`linkFlash`, `fromOtherApp`, `writable`, `notWrittenBack`, `links`, `comments`, `signatures`,
`widgets`, `commitTool`, `localUndo`; `isOffice` (kind ≠ PDF), `isSlides`, `isSheets`; `title` =
name without extension. `update(newInfo)` resets page sizes only when count/size changed and clears
the selection.

### Process death and recreation

- `configChanges` = `orientation|screenSize|screenLayout|smallestScreenSize|keyboardHidden|uiMode|density`
  (`AndroidManifest.xml:99`): rotation, resize, fold, dark-mode switch and density do not recreate the activity.
- A language change does recreate it; on API < 33 `AppLocale.select` calls `recreate()` (`ui/utils/AppLocale.kt:41-50`). The VM survives.
- `openFromIntent` runs only when `savedInstanceState == null` (`MainActivity.kt:89`), so a recreated
  activity does not reopen the launch intent.
- After process death only the scan session is restored (`ui/AppViewModel.kt:2234-2268`); the open
  document, route, Settings, notes open, tool screens are lost and the app starts on the default
  route (desk, or welcome if not onboarded). Shader warm-up runs only on a fresh start (`MainActivity.kt:99-100`).

## 6. Backend

### 6.1 Activity ↔ view-model bridge (`MainActivity.collectRequests`, `MainActivity.kt:103-159`)

| VM channel | Activity does | Contract |
|---|---|---|
| `intents` | `startActivity(i)` | — |
| `leave` | `finish()` | — |
| `prints` | `print(file, name)` via `PrintManager` + `PrintDocumentAdapter` copying the file (`MainActivity.kt:224-246`) | — |
| `saveCopyRequests` | system Create document | `CreateDocument("application/pdf")` → `vm.copyTo(uri)` |
| `filePicks` (Combine) | multi pick `application/pdf`, `image/*`, `text/plain` + Office types | `OpenMultipleDocuments` → `onFilesPicked` |
| `filePicks` (Create) | multi pick `image/*`, `text/plain`, `application/pdf` + Office | same |
| `filePicks` (Insert) | single `application/pdf` | `OpenDocument` |
| `filePicks` (Open) | single `DocumentTypes.PICKABLE` | `OpenDocument` |
| `filePicks` (DigitalId) | single `application/x-pkcs12`, `application/pkcs12`, `application/octet-stream` | `OpenDocument` |
| `cameraShots` | camera app writes to `FileProvider` URI (`$packageName.files`) | `TakePicture` → `onScanPhoto` |
| `imagePicks` / `photoPicks` / `notePhotoPicks` | Photo Picker, images only | `PickVisualMedia` / `PickMultipleVisualMedia` |
| `audioPicks` | `audio/*` | `GetContent` → `onAudioPicked` |
| `noteCameraShots` | camera to FileProvider URI | `TakePicture` → `onNoteCamera` |
| `accessRequests` | folder picker opened at `primary:Documents` | `OpenDocumentTree` → `addLocalFolder` |
| `micRequests` | rationale flag if refused before, else permission prompt | `RequestPermission(RECORD_AUDIO)` → `onMicPermission` |

Office types: docx, xlsx, pptx, doc, xls, ppt, `application/rtf`, `text/rtf` (`MainActivity.kt:249-259`).
`onBrowse` (Files ▸ Browse) opens `OpenDocument(PICKABLE)` → `vm.open` (`MainActivity.kt:62, 95`).
Failures: `ActivityNotFoundException` → toast `main_error_no_app` "No app on this phone can do that.";
`SecurityException` → `main_error_not_allowed` "Android didn't allow that."; print failure →
`main_error_print_not_allowed` "Printing isn't allowed for this document." (`MainActivity.kt:172-180, 245`).

### 6.2 Intents into the app (`openFromIntent`, `MainActivity.kt:197-222`; also `onNewIntent` `192-195`)

| Intent | Effect |
|---|---|
| `ACTION_VIEW` data URI | open it, `fromOtherApp = true` |
| `ACTION_SEND` `EXTRA_STREAM` | open it, `fromOtherApp = true` |
| `ACTION_SEND_MULTIPLE` | open the first stream only |
| extra `EXTRA_LOCAL_COPY` (path inside `filesDir`) | used as the working copy; opened directly if no URI |
| extra `EXTRA_FROM_PREVIEW` | `expandingPreview` (plain ground, §4.3) |
| extra `EXTRA_OPEN_NOTE` (note id) | `openNoteFromWidget` (after notes load) |
| extra `EXTRA_OPEN_RECENT` (uri string) | `vm.open(uri)`; no producer found in the source (only declared, `widget/ArtefactWidgets.kt:61`) |
| extra `EXTRA_OPEN_FILES` | Files tab, `filesShowRecent = true` |
| extra `EXTRA_OPEN_STARRED` | Files tab, `filesShowStarred = true` |

`MainActivity` is `singleTask` (`AndroidManifest.xml:101`), so later intents arrive in `onNewIntent`.
Opening a document closes Settings and Licences first (`ui/AppViewModel.kt:150-153`). Full open flow
and errors: backend/android-platform.md §4.

### 6.3 Lifecycle hooks

| Hook | Does | Source |
|---|---|---|
| `attachBaseContext` | wraps the context with the chosen locale (API < 33) | `MainActivity.kt:39-41`, `ui/utils/AppLocale.kt:19-27` |
| `onCreate` | edge-to-edge; migrate legacy locale; open intent; collect requests; `GlassSettings.load`; `setContent`; shader warm-up on idle | `MainActivity.kt:79-101` |
| `onPause` | `vm.onPause()`: commits an in-progress Draw stroke and saves the open document | `MainActivity.kt:182-185`, `ui/AppViewModel.kt:382-386` |
| `onResume` | `vm.onResumed()`: reload notes, recheck folder access (rescan if newly granted), refresh Recent | `MainActivity.kt:187-190`, `ui/AppViewModel.kt:3410-3416` |
| `onUserInteraction` | records time for keep-screen-on | `MainActivity.kt:167-170` |
| Application `onCreate` | `initText` (string lookup for code without a Context) | `ArtefactApplication.kt:26-29`, `Strings.kt:12-22` |
| Engine | lazy `Deferred<Result<Engine>>` started on IO, shared by all activities; VM awaits it at init and sets `engine` or `engineProblem` | `ArtefactApplication.kt:16-24`, `ui/AppViewModel.kt:3869-3880` |
| Application `onTrimMemory` (≥ UI_HIDDEN) | `engine.trimMemory()` | `ArtefactApplication.kt:31-37` |

## 7. Edge cases

- Slow open: spinner after 350 ms only (`ui/ClearApp.kt:288-297`).
- Engine failed to start: opening toasts `engineProblem` or `msg_engine_not_started` "Artefact couldn't start." (`ui/AppViewModel.kt:155`).
- Multi-window / two documents side by side: Files ▸ Open in new window starts `DocumentWindowActivity`
  (a plain subclass of `MainActivity`, `DocumentWindowActivity.kt:9`) with `ACTION_VIEW`, read grant and
  `NEW_DOCUMENT | MULTIPLE_TASK | LAUNCH_ADJACENT` (`ui/AppViewModel.kt:3592-3602`). It has its own task per
  window (`documentLaunchMode="always"`), leaves Recents when done (`autoRemoveFromRecents`), its own
  `AppViewModel`, same `configChanges` (`AndroidManifest.xml:153-160`). Its document counts as from another
  app, so closing it finishes that window.
- Split screen / resize / fold: no recreation (configChanges); layout follows constraints.
- Dark mode: `uiMode` in configChanges; the theme recomposes; bar icons follow (`ui/ClearApp.kt:154-161`).
- RTL: `android:supportsRtl="true"` (`AndroidManifest.xml:39`). Route slides use fixed +X for forward (`ui/ClearApp.kt:386-391`): not mirrored in RTL.
- Large font: no shell-specific handling.
- Back during a transition: a new route restarts the transition (§4.2).

## 8. Screenshots

(filled in on the second pass)

## 9. Rust port notes

| Kotlin piece | rust-glass | Notes |
|---|---|---|
| Glass stage layers (wallpaper / screens / chrome / overlay with backdrops) | `Painter::glass`, `Painter::blur` (`paint.rs:712, 743`), layers in `paint.rs:232-241` | layer-as-backdrop stack must be built in the app |
| Route host (slide + fade, depth rule, kept-alive desk, per-route saved state) | MISSING | no navigator/route host; build on `motion::tween` + `Curve` (`motion.rs:230, 319`) |
| Document reveal (scale from touch point, rounded clip) | MISSING as a widget | needs per-layer transform with origin + rounded clip mask (`Painter::add_mask`, `paint.rs:498`) |
| Toast | `widgets/toast.rs` | match 3.2 s / 6 s timings, 220 ms gap, bottom offsets |
| Spinner (`GlassLoader`) | `widgets/progress.rs` | Material morphing-polygon indicator is MISSING |
| `GlassDialog` | `widgets/dialog.rs` | |
| Text field in dialogs | `widgets/text_edit.rs` | password masking: check |
| Haptic `Feel` | `haptics.rs:14` (same 12 kinds) | |
| Springs / tweens / curves | `animation.rs:55`, `motion.rs:16, 319` | Drawer curve (0.32, 0.72, 0, 1) to add as a constant |
| Insets (status, nav, cutout, IME) | `android.rs:19-21, 229-236` | horizontal safe-area padding on screens |
| Light/dark bar icons | `android.rs:298` `set_dark` | |
| Back handling stack | MISSING | needs an ordered back-handler registry; `move_to_back` exists (`android.rs:318`) |
| Activity result pickers, camera, print, permissions, intents, notifications, keep-screen-on, multi-window | MISSING | must stay in a Java/Kotlin shim around `GlassActivity` (`android.rs:1-7`) |
| Keyboard shortcuts | `input.rs` keys | map the table in §4.6 |
