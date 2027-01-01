# 11 Create dock (the + and mic capsule)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Strings are in `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

A floating glass capsule at the foot of the desk: a white + and a glass microphone on dark glass (`ui/home/CreateDock.kt:168-175`). The + opens a fan of ways to make something (note, list, mind map, scan, open file, photos to PDF, combine). The microphone turns the capsule into a voice recorder. When a note is opened from the desk, the capsule grows into the note's toolbar, and shrinks back when the note closes.

Where it shows (`ui/ClearApp.kt:174`, `:267-275`):
- On the desk route (`"Home"`) and on the Today page (`"page:Today"`), when no document, tool screen, signature pad, certificate signing, ID creation, photo editor or presentation is open (`onDesk`).
- During the morph into a note's toolbar (`dockIntoNote`).
- On the Thought of the day page only while a recording started there is running (`recordingOnPage`).
- Never while the photo editor, an image editor, a mind-map preview or a presentation is open.

It is placed in the shell's `chrome` layer, over the screens (`ui/ClearApp.kt:253-283`). It is not shown on Files or Tools.

Leaving: the fan closes with a tap on the scrim, Back, or choosing an item. The recorder ends with cancel (×), stop (■), Back (discarded), or when the desk leaves composition or the app goes to the background (kept) (`ui/home/CreateDock.kt:187-188`, `:217-219`).

## 2. Layout

### 2.1 Idle capsule

`ui/home/CreateDock.kt:263-357`.

| Property | Value | Source |
|---|---|---|
| Alignment | bottom centre of the screen | `CreateDock.kt:300` |
| Bottom inset | navigation bar padding, then 18 dp | `CreateDock.kt:300` |
| Glass | `glass(Capsule, c.glass, blur = 3 dp, lensHeight = 14 dp, lensAmount = 26 dp)`: the Back button's liquid glass | `CreateDock.kt:320` |
| Clip | capsule | `CreateDock.kt:321` |
| Dark wash | `c.capsule` drawn behind the content at alpha lerp(0.5, 1.9, morph) capped at 1 (so 0.5 idle, 1.0 from morph ≈ 0.36 up) | `CreateDock.kt:322` |
| `c.capsule` | light #26324A at 34 %; dark #0B0C22 at 46 % | `ui/theme/ClearTheme.kt:136`, `:161` |
| `c.glass` | light white 26 %; dark #C9D2FF at 11 % | `ClearTheme.kt:132`, `:157` |
| Inner padding | 6 dp all round | `CreateDock.kt:323` |
| Content | a row, 8 dp apart, centred: + button, then mic (or search) button | `CreateDock.kt:265-290` |

Size: the row's natural size plus 6 dp padding: 58 + 8 + 54 = 120 dp wide content, 58 dp tall, so the capsule is about 132 x 70 dp (derived from the sizes below).

The desk reserves `DeskDockClearance` = 128 dp (+ 40 dp) at the bottom of its grid for it (`ui/home/HomeScreen.kt:225-226`, `:311`). Toasts sit 100 dp above the nav bar on the desk so they clear it (`ui/ClearApp.kt:280`).

### 2.2 Plus button (`PlusButton`)

`ui/home/CreateDock.kt:359-372`.

| Property | Value |
|---|---|
| Size | 58 dp circle |
| Fill | white, shadow elevation 4 dp, circle clip |
| Glyph | `PlusGlyph` 22 dp, stroke 2.6 dp, round caps, colour `DockInk` #1C2433 (`CreateDock.kt:95-96`, `ui/home/Cards.kt:744-754`) |
| Rotation | 0° closed, 45° open (becomes ×). Open: `GlassMotion.morph()`; close: `Fluid.dismiss()` (260 ms) |
| Press | `pressable(pressedScale 0.9, feel = null)` (haptic played by the click handler) |
| Accessibility | content description `dock_create` "Create" |
| Tap | toggle `desk.fanOpen`; haptic `Feel.Rise` when opening, `Feel.Fall` when closing (`CreateDock.kt:273-276`) |

### 2.3 Mic button, or search button

`ui/home/CreateDock.kt:277-289`.

| Mode | When | Component | Glyph | Label | Tap |
|---|---|---|---|---|---|
| Mic | default | `GlassCircle` 54 dp, surface white 30 %, `tap = null` (no tap haptic; recording plays `Rise`) | `Mic` 22 dp, `DockInk` | `create_voice` "Record a voice note" | `desk.startRecording(vm)` if not already recording |
| Search | `vm.dockSearch` is on (Settings ▸ Home), or the Audio category is hidden | `GlassCircle` 54 dp, surface white 30 %, default tap haptic `Feel.Tap` | `Search` 22 dp, `DockInk` | `home_search_your_files` "Search your files" | `vm.searchFromDock()`: `homeTab = Files`, `filesSearchFocus = true` (`ui/AppViewModel.kt:3315-3319`) |

`vm.dockSearch` is prefs `app` / `dockSearch` (`ui/AppViewModel.kt:3303-3310`). "Documents only" in Settings hides Notes, To-Do, Images, Audio and turns dock search on (`ui/AppViewModel.kt:3293-3301`).

### 2.4 Scrim

`ui/home/CreateDock.kt:220-237`. While the fan is open or still fading:
- Full screen box, `Color.Black` at 45 % (dark) or 24 % (light), multiplied by the scrim value.
- The scrim value animates 0↔1 on `Fluid.quick()` (260 ms) (`CreateDock.kt:222-223`).
- Drawn below the fan and the capsule (it is composed first in the same box).
- Tap anywhere on it: `desk.fanOpen = false`, no ripple.

### 2.5 The fan

`ui/home/CreateDock.kt:374-459`.

Column at bottom centre, navigation bar padding then 96 dp bottom padding, items 10 dp apart, centred (`CreateDock.kt:402-408`). The list reads top to bottom; the last item is nearest the +.

Items, top to bottom (`CreateDock.kt:391-399`). Items in a hidden category are left out so nothing vanishes from the desk as it is made (`CreateDock.kt:387-390`).

| # | Label (id → English) | Icon (Lucide → Material) | Accent disc | Action | Shown when |
|---|---|---|---|---|---|
| 1 | `create_note` "New note" | `SquarePen` → Rounded.EditNote | Sky #0A84FF | `vm.newNote(Text)` | Notes not hidden |
| 2 | `create_list` "To-do list" | `ListChecks` → Rounded.Checklist | Mint #00BFB3 | `vm.newNote(List)` | To-Do not hidden |
| 3 | `create_mindmap` "Mind map" | `Network` → Rounded.AccountTree | Grape #5E5CE6 | `vm.newNote(Map)` → `newMindMap(null)` | Notes not hidden |
| 4 | `home_new_scan` "New scan" | `Camera` → Rounded.PhotoCamera | Tomato #FF5B4F | `ToolCatalog.Scan.go(vm)` → `vm.startScan()` (`toolScreen = Scan`) | always |
| 5 | `home_open_file` "Open file" | `FolderOpen` | Grape #5E5CE6 | `onBrowse()`: system document picker (`ActivityResultContracts.OpenDocument`, types `DocumentTypes.PICKABLE`), result → `vm.open(uri)` | always |
| 6 | `desk_photos_to_pdf` "Photos to PDF" | `Images` → Rounded.PhotoLibrary | Tangerine #FF9F0A | `vm.pickPhotosToPdf()`: system photo picker, images only, multiple; result → Create PDF | always |
| 7 | `common_tool_combine` "Combine files" | `Combine` → AutoMirrored.Rounded.MergeType | Bubblegum #FF4F8B | `vm.pickFiles(Combine)`: multi-document picker (PDF, images, text, Office); result → Combine tool | always |

Sources for the actions: `ui/AppViewModel.kt:2976-2988` (newNote), `ui/desk/Common.kt:87` and `ui/AppViewModel.kt:1268` (scan), `MainActivity.kt:62`, `:95` (open), `ui/AppViewModel.kt:3704-3713` and `MainActivity.kt:72`, `:132` (photos), `ui/AppViewModel.kt:2312-2324` and `MainActivity.kt:111-116` (combine).

Choosing an item first closes the fan (`desk.fanOpen = false`), then runs the action (`CreateDock.kt:383-386`). A chip only acts while the fan is open (`CreateDock.kt:437`).

`FanChip` (`CreateDock.kt:411-459`):

| Property | Value |
|---|---|
| Component | `GlassChip` (see `../components/glass-chip.md`) |
| Height | 54 dp |
| Fill | `c.frost` with its alpha x 0.40 (dark) or x 0.32 (light). `c.frost`: light #F3F6FC at 82 %; dark #1A1B3C at 90 % (`ClearTheme.kt:134`, `:159`) |
| Blur | 6 dp |
| Padding | start 8 dp, end 22 dp; content left-aligned |
| Accent disc | 38 dp circle in the accent colour, white icon 19 dp |
| Gap | 12 dp |
| Label | `BodyStrong` (UI font semibold 15 sp / 22) in `c.ink` |
| Tap haptic | `Feel.Tap` |
| Accessibility | label = the item's label |

## 3. Components: the recorder

`ui/home/CreateDock.kt:461-503`. Shown inside the capsule while `desk.recorder` is set, and kept drawn while the capsule shrinks back (`lingering`, `CreateDock.kt:241-261`).

Row, 10 dp apart, centred:

| # | Element | Value |
|---|---|---|
| 1 | Cancel | `GlassCircle` 50 dp, surface white 82 %, `tap = null`, `X` icon 20 dp in `DockInk` #1C2433, label `common_cancel` "Cancel". Tap: `desk.finish(vm, keep = false)` |
| 2 | Pulse dot | 10 dp circle, Tomato #FF5B4F, alpha pulsing 0.35 ↔ 1 (`tween(700)`, reverse, infinite), read in draw |
| 3 | Elapsed | `clock(elapsedMs)` "m:ss" in `Number` (UI font 700, tabular) at 17 sp, white (`CreateDock.kt:482-486`) |
| 4 | Live wave | canvas 112 x 34 dp: 22 bars, 3 dp gaps, newest on the right; height = h x (0.12 + 0.88 x level / peak), peak = max of the shown levels, at least 0.08; each at least as tall as wide; white, round ends (`CreateDock.kt:488-503`) |
| 5 | Stop | 54 dp white circle, `pressable(0.9, feel = null)`; inside an 18 dp Tomato square with 5 dp corners. Tap: `desk.finish(vm, keep = true)` |

Neither the stop button nor the wave has an accessibility label (no `semantics` or `label` at `CreateDock.kt:474-478`).

## 4. Interactions and motion

### 4.1 Opening and closing the fan

- Tap + → `fanOpen` flips; + rotates; scrim fades (`Fluid.quick()`); fan composes (`CreateDock.kt:222-239`).
- 60 ms after opening, a haptic cascade of `items.size` ticks: Android 11+ rich vibrators play a composition of `PRIMITIVE_TICK`s with scale 0.35 + 0.4 x (i+1)/count, 28 ms apart; otherwise one `CLOCK_TICK` (`CreateDock.kt:400-401`, `ui/glass/Haptics.kt:73-81`).
- Each chip, nearest first: waits 26 ms x (count − 1 − index), then becomes live (composed), fades in on `Fluid.fade()` (200 ms) and springs its progress p to 1 on `GlassMotion.unfold()` (designed damping 0.68, stiffness 420, scaled by Settings ▸ Motion) (`CreateDock.kt:424-434`, `ui/glass/Motion.kt:204`).
- Drawn as a "floating layer" (rendered once at rest and moved as a texture): translation y = (1 − p) x (28 + 10 x (count − index)) dp; scale = 0.86 + 0.14 p; alpha = a (`CreateDock.kt:438-444`). Position and scale may overshoot; alpha never does.
- Closing: alpha to 0 on `Fluid.fade()`, p to 0 on `Fluid.dismiss()` (260 ms). The fan stays composed until the scrim is under 0.01 (`CreateDock.kt:224-225`, `:239`).
- Back closes the fan (`CreateDock.kt:187`).
- While the fan or recorder is up, the overlay host keeps the desk under it as one still texture (`host.stillHolds++`) (`CreateDock.kt:245-248`).

Spring formula (`ui/glass/Motion.kt:130-133`): damping = designed x (1 + (0.5 − bounce) x 1.2), clamped 0.12..0.98; stiffness = designed x speed (speed clamped 0.4..2.5). The default motion style is Bouncy: bounce 0.75, speed 0.92, stretch 1.2 (`ui/glass/Motion.kt:39-43`).

### 4.2 Recording

`DeskState.startRecording` (`ui/home/CreateDock.kt:115-140`):
1. Closes the fan. Returns if already recording.
2. `vm.withMic { ... }`: runs at once if `RECORD_AUDIO` is granted; else asks (rationale dialog if refused before, else Android's prompt) and runs after (`ui/AppViewModel.kt:3006-3015`, `MainActivity.kt:144-150`).
3. Creates `notes/media/<new>.wav`, a `VoiceRecorder`, sets `recorder` (the capsule morphs in the same frame), haptic `Feel.Rise`.
4. Starts the microphone off the main thread. If it fails: clears the recorder, haptic `Feel.Reject`, toast `msg_voice_no_mic` "Voice comments need access to the microphone.", deletes the file.

Recorder: 16 kHz mono 16-bit PCM WAV, a loudness level every 50 ms, auto-stops at 30 minutes (`ui/viewer/VoiceRecorder.kt:27-35`, `:151`).

`DeskState.finish(vm, keep)` (`ui/home/CreateDock.kt:142-165`):
- Clears the recorder (capsule shrinks back), stops recording.
- If not kept, or shorter than 600 ms: deletes the file, haptic `Feel.Reject`; if it was a keep (too short) toast `voice_too_short` "Too short to keep. Hold on a little longer."
- Else: haptic `Feel.Confirm`; adds a Voice note (audio file name, duration, `waveOf(levels)` = 48 bars normalised to the peak, `notes/Notes.kt:229-236`); toast `voice_saved` "Voice note saved" with action `voice_name_it` "Name it", which opens the name sheet (`desk.naming = id`, see `10-home-desk.md` 3.13).

Ends automatically, kept: when the dock leaves composition (`DisposableEffect` onDispose) and on `ON_STOP` (`CreateDock.kt:217-219`). Back discards (`CreateDock.kt:188`).

### 4.3 Capsule morph to the recorder

`ui/home/CreateDock.kt:249-356`.

- `morph` animates 0 → 1 on `GlassMotion.shape()` (designed damping 0.6 with a floor of 0.46, stiffness 105) when recording starts; 1 → 0 on `GlassMotion.shapeBack()` (0.62, floor 0.46, stiffness 125) when it stops (`ui/glass/Motion.kt:218-224`).
- Layout (measure pass only, no recomposition): width and height lerp from the idle row's size to the recorder's. Past 1 the width swells only by the room left on screen: cap = clamp(room / (recW − idleW), 0, 0.12); m = 1 + cap x tanh((raw − 1) / cap). Below 0 it pinches by raw x 0.25 (`CreateDock.kt:324-343`).
- Jelly (draw pass), anchored at the bottom centre (`CreateDock.kt:301-312`): k = motion `stretch` clamped 0..1.6; mid = 4 m (1 − m); swell = max(m − 1, 0); pinch = max(−m, 0). scaleX = clamp(1 + swell x 0.06 k − pinch x 0.2 k, 0.92, 1.03). scaleY = clamp(1 − mid x 0.03 k − swell x 0.22 k + pinch x 0.15 k, 0.93, 1.06).
- Cross-fade: the idle row alpha = clamp(1 − morph x 2.2) (gone by morph 0.45); the recorder alpha = clamp((morph − 0.3) / 0.7) (`CreateDock.kt:266-268`, `:293-295`).
- The dark wash thickens with the morph (2.1).

### 4.4 Capsule morph into a note's toolbar

`ui/home/CreateDock.kt:189-216`, `:313-318`, `:344-351`; driven by `ui/ClearApp.kt:253-275`.

- The shell notes the route change. Desk → note (not a mind map, no document open) sets `intoNote`; note → desk sets `fromNote`; `vm.noteBarHidden` is true during either so the real toolbar waits unseen (`ui/ClearApp.kt:256-266`).
- `into` animates on `spring(max(damping(0.86), 0.8), stiffness(400))` (`CreateDock.kt:196`).
- Into the note: animate to 1; when it passes 0.97 (or after at most 450 ms) the callback hands over: `dockIntoNote = false`, `noteBarHidden = false`, the dock goes and the toolbar shows (`CreateDock.kt:199-209`, `ui/ClearApp.kt:270-274`).
- Back to the desk: the dock starts at 1 and animates to 0, then hands over (`CreateDock.kt:192`, `:210-213`).
- While `into` > 0: width/height lerp to the note toolbar's measured size (`vm.noteBarSize`) less 12 dp (this capsule's 6 dp padding each side) (`CreateDock.kt:344-351`); translation y moves it from where the dock rests (`dockBottom`, window px) to `vm.noteBarBottom` (the toolbar may ride up with the keyboard) (`CreateDock.kt:313-318`); the idle row fades out with alpha clamp(1 − into x 3) (`CreateDock.kt:267`).
- Back is not taken by the dock while it is becoming the toolbar (`CreateDock.kt:187-188`).

## 5. State

| What | Where | Persisted |
|---|---|---|
| Fan open | `DeskState.fanOpen` | no (`CreateDock.kt:107`) |
| Recorder | `DeskState.recorder`, file | no; ended on stop/dispose (`CreateDock.kt:108-110`) |
| Naming memo | `DeskState.naming` | no (`CreateDock.kt:112-113`) |
| `DeskState` itself | `remember` in the shell (one per app run) | no (`ui/ClearApp.kt:175`) |
| Dock search mode | `vm.dockSearch` | prefs `app` / `dockSearch` (`ui/AppViewModel.kt:3304-3310`) |
| Hidden categories | `vm.hiddenCategories` | prefs `deskHidden` |
| Note toolbar size and bottom | `vm.noteBarSize`, `vm.noteBarBottom` | no (`ui/AppViewModel.kt:2907-2914`) |

## 6. Backend

- Microphone: `android.permission.RECORD_AUDIO` via `ActivityResultContracts.RequestPermission` (`MainActivity.kt:74`, `:144-150`). `AudioRecord(MIC, 16000, MONO, PCM_16BIT)` (`ui/viewer/VoiceRecorder.kt:52`).
- Files: `notes.newMedia("wav")` under the notes media folder (`filesDir/notes/media`, `ui/home/Cards.kt:346-347`).
- Pickers via channels the activity collects: `filePicks` (`MainActivity.kt:110-124`), `photoPicks` (`MainActivity.kt:132`), `onBrowse` → `pickPdf` (`MainActivity.kt:62`, `:95`). A missing picker app shows `main_error_no_app` "No app on this phone can do that."; a security refusal `main_error_not_allowed` "Android didn't allow that." (`MainActivity.kt:172-180`).
- Scan, Combine, Create PDF are tool screens (`vm.toolScreen`), documented elsewhere.
- No Rust engine call from the dock itself.

## 7. Edge cases

- Mic denied: nothing records; the rationale path is the activity's (`MainActivity.kt:147`).
- Mic fails to open: reject haptic + toast (4.2).
- Recording under 600 ms: discarded with a toast if Stop was pressed.
- App backgrounded mid-recording: the memo is kept (`CreateDock.kt:219`).
- Every note category hidden: the fan shows only Scan, Open file, Photos to PDF, Combine; the mic becomes search.
- Narrow screen: the recorder swell is limited to the room on screen (4.3).
- Keyboard up while morphing into a note: the dock travels to the toolbar's raised position (4.4).
- Dark mode: scrim 45 % instead of 24 %; capsule wash and frost from the dark palette.

## 8. Screenshots

To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| Capsule glass with lens | `panel` / glass surface | blur 3 dp, lens height 14, amount 26 |
| `PlusButton` | `button` | white disc, rotating plus glyph |
| `GlassCircle` mic / search / cancel | `button` (round glass) | |
| Fan | `menu`? | MISSING as such: a staggered vertical list of glass chips springing out of a point, cached as textures while moving |
| Scrim | panel / custom | |
| Recorder row, pulse, live wave | custom paint + `progress`? | MISSING: live waveform widget |
| Morph idle ↔ recorder | MISSING | size animated in layout with clamped swell, jelly scale in draw, cross-fade |
| Morph dock ↔ note toolbar | MISSING | a shared-element morph between two glass bars across routes |
| Haptic cascade | MISSING (platform) | needs a haptics bridge |
| Audio recording | MISSING (platform) | needs a mic bridge (Android `AudioRecord`) |
