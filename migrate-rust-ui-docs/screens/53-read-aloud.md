# 53 Read aloud (player bar, TTS engine, highlighting, media notification, background service)

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Rust paths start `engine/` (relative to `D:\clearPDF_V2`). Strings: `android/app/src/main/res/values/strings.xml` [line].

## 1. Purpose

Read aloud speaks the open PDF with the phone's own text-to-speech voice, paragraph by paragraph, from a start page. The paragraph being read is tinted pale yellow on the page and the current word a stronger yellow; the page scrolls to follow. A glass player bar docks at the bottom of the viewer. A foreground media service keeps it reading when the app is in the background, with a media notification and lock-screen / headset controls.

Entry points (all call `vm.startReadAloud(doc, fromSelection)`, ui/AppViewModel.kt:756-787):

| Entry | fromSelection | Cite |
|---|---|---|
| Viewer page long-press menu "Read aloud" (`common_tool_read_aloud` [44], icon `Speech`) | false | ui/viewer/PageMenu.kt:95 |
| Viewer More sheet menu item "Read aloud" (`Speech`) | false | ui/viewer/ViewerSheets.kt:103 |
| Viewer quick tool `QuickTool.ReadAloud` | false | ui/viewer/QuickTools.kt:188 |
| Text selection menu "Read aloud", or "Read from here" (`viewer_read_from_here` [444]) while reading | true | ui/viewer/ViewerOverlays.kt:259-263 |
| Tools tab tile "Read aloud" (pick a PDF, then start) | false | ui/desk/Common.kt:91, ui/AppViewModel.kt:3523 |
| Tap a word on the page while reading (moves the reading) | n/a | ui/viewer/ViewerScreen.kt:259-263, ui/AppViewModel.kt:793-801 |

Exits:
- Stop button on the bar → `ReadAloud.stop()` (ui/viewer/ReadAloud.kt:545).
- Notification Stop action, swiping the notification away (delete intent), media-session Stop, or removing the app from Recents → `stop()` (ReadAloudService.kt:62-66, :113, :50, :122-127).
- Starting a new reading stops the old one first (ui/AppViewModel.kt:761).
- `stop()` calls `onEnd` which sets `vm.readAloud = null`; the bar disappears and the service is stopped (ui/viewer/ReadAloud.kt:399-414, ui/AppViewModel.kt:738-754).
- There is **no BackHandler** for the player in ReadAloud.kt (no `BackHandler` call in the file; it is imported at :7 but unused). Back goes to the viewer's own handlers (closes the document, ui/ClearApp.kt:162). No code stops the reading when the document closes: the only `readAloud?.stop()` calls in the ViewModel are at ui/AppViewModel.kt:749 (notification), :761 (new start) and :780 (Start over); `closeDocument` does not touch it. So the voice and the notification appear to go on with the bar no longer drawn (the bar lives in the viewer, ui/viewer/ViewerScreen.kt:542). Treat this as observed code behaviour, possibly a bug; the port should decide.

## 2. Layout: the player bar (`ReadAloudBar`, ui/viewer/ReadAloud.kt:482-550)

Drawn inside the viewer's root Box, after the sheets (z-order: above page, bars and comment panels; below Go-to-page dialog and Pages screen) (ui/viewer/ViewerScreen.kt:542-544). While `vm.readAloud != null` the viewer's own bottom toolbar column is not drawn (ui/viewer/ViewerScreen.kt:464).

### Container
| Property | Value | Cite |
|---|---|---|
| Alignment | bottom centre, full width | :493-494 |
| Insets | `navigationBarsPadding()` | :495 |
| Outer padding | 12 dp horizontal, 8 dp vertical | :496 |
| Ink | `rememberGlassInk(InkOnLight)`: on the viewer the ink adapts to the page under the glass (dark or white); fallback `InkOnLight` = #15171C | :491, :497, ui/glass/AdaptiveInk.kt:247, :334-336 |
| Material | `glassBar(RoundedRectangle(30.dp))`: the app's glass bar (Settings ▸ Liquid glass preset; blur 2 dp; lens 12/24 dp; press swell) | :498, ui/glass/Buttons.kt:193-224 |
| Inner padding | start 14, end 12, top 12, bottom 10 dp | :499 |

### Contents, top to bottom
1. **Header row** (vertically centred) (:503-528):
   - Voice badge: 36 dp circle filled `Candy.Sky` #0A84FF, 18 dp `LucideIcons.AudioLines` white (:504-506).
   - 10 dp gap.
   - Text column (weight 1): `doc.title` in `ClearType.BodyStrong` (SemiBold 15 sp, line 22), ink colour, 1 line, ellipsis; under it "Read aloud  ·  Page %1$d of %2$d" (`viewer_page_of` [429]) in `ClearType.Caption` (11.5 sp, line 15) at ink @ 62 %, 1 line, ellipsis (:508-513).
   - 8 dp gap.
   - Speed pill: `GlassPill` height 36 dp, horizontal padding 12 dp, label "Playback speed" (`read_aloud_speed` [482]); text = speed label (see 3) in `ClearType.Label` (Medium 13 sp → SemiBold) ink colour. Its window bounds anchor the speed menu (:516-527).
2. 10 dp spacer.
3. **Progress wave**: `LinearWavyProgressIndicator` (Material 3 Expressive, material3 1.5.0-beta02), full width, 4 dp horizontal padding, **9 dp** tall; colour Sky; track ink @ 18 %; progress animated with `tween(360)` (default easing) (:530, :552-563). Wave amplitude/wavelength are the Material defaults (not set here).
4. 8 dp spacer.
5. **Transport row**, centred, 14 dp spacing (:532-541):
   - Back 15: `GlassCircle` 46 dp (see 3).
   - Play / Pause: `GlassCircle` 56 dp tinted Sky (candy glass), 25 dp `Play` or `Pause` icon in white.
   - Forward 15: `GlassCircle` 46 dp.
6. Problem text if any: `Caption` Tomato #FF5B4F, 6 dp top padding (:542).
7. **Stop**: `GlassCircle` 34 dp aligned bottom-end of the bar's inner box (overlaps the bottom-right corner area, away from Play), 13 dp `Square` glyph, label "Stop reading" (`read_aloud_stop_reading` [468]) (:544-547).

Phone vs tablet: no width cap; the bar spans the viewer width less 12 dp each side (unclear on tablets; no `widthIn` in :492-499).

## 3. Components

| Control | Look | Tap | Accessibility label | Cite |
|---|---|---|---|---|
| Speed pill | neutral glass pill | opens `SpeedMenu` | "Playback speed" | :517-526 |
| Speed menu | `GlassMenu` anchored to the pill; items "0.5x", "0.75x", "1.0x", "1.25x", "1.5x", "1.75x", "2.0x"; a `Check` icon on the current one | `setRate(speed)` and dismiss (GlassMenu behaviour) | item text | :587-593, :431 |
| Back 15 | glass circle 46 dp: `RotateCcw` 26 dp icon with "15" text (fontSize 26 × 0.3 = 7.8 sp, SemiBold, offset y 0.5 dp) overlaid, both ink colour | `skip(false)` | "Back 15 seconds" (`read_aloud_back_15` [466]) | :570-585 |
| Forward 15 | same with `RotateCw` | `skip(true)` | "Forward 15 seconds" [467] | :570-585 |
| Play/Pause | 56 dp Sky candy circle | playing → `pause()`, else `play()` | "Pause" [32] / "Read again" (`read_aloud_read_again` [465]) when finished / "Play" [31] | :534-539 |
| Stop | 34 dp glass circle, `Square` 13 dp | `stop()` | "Stop reading" | :545-547 |

Speed label: `"%.1fx"` when `speed × 10` is whole, else `"%.2fx"`, Locale.US (:464-465).
Haptics: `GlassCircle` / `GlassPill` default `Feel.Tap` on tap (ui/glass/Buttons.kt:241, :360).
`PlayerButton` (:565-568) is defined but never called.

## 4. Interactions and motion

- **Word tap moves the reading**: while `vm.readAloud != null`, no tool active, a tap on the page (that is not a field, comment or link) asks the engine for the word under the finger with a slop of 12 dp converted to points; if found, the current reading is stopped and a new `ReadAloud` starts at that word's glyph; otherwise the tap toggles the viewer bars (ui/viewer/ViewerScreen.kt:259-263, ui/AppViewModel.kt:793-801, `session.word_at` engine/mobile/src/lib.rs:1019-1031).
- **Follow scroll**: when a paragraph starts, if its first line's top is above `padTop` or below `viewH - padBottom - 120 px`, the viewer jumps to that page at `y = top - 24 pt` (min 0) via `goToPage(page, y)` (ui/viewer/ReadAloud.kt:304-310). Whether `goToPage` animates is viewer behaviour (unclear here).
- **Page change**: when a page's paragraphs run out, the next page with text is loaded and the viewer goes to it if not already there (:240-246, :267-281).
- Progress wave animates every change over 360 ms (:556).
- No enter/exit animation for the bar: it appears and disappears with `vm.readAloud` (ui/viewer/ViewerScreen.kt:542).

## 4b. Highlighting (`drawReadAloud`, ui/viewer/ReadAloud.kt:467-480)

Drawn in the viewer's page overlay, after comments and before search hits and the selection (ui/viewer/ViewerScreen.kt:289-297).

| Layer | Colour | Padding | Corner | Blend |
|---|---|---|---|---|
| Paragraph lines (`blockRects`) | #FFFFBB (opaque) | 1 dp | 2 dp | `BlendMode.Multiply` |
| Current word lines (`wordRects`) | #F8D904 (opaque) | 1.5 dp | 2 dp | Multiply |

Rects come from the engine as flattened `x0,y0,x1,y1` per line in page points (top-left origin) and are mapped with `viewer.pageToScreen(page, x, y)` (:469-477; engine/mobile/src/lib.rs:1043-1047). Multiply keeps the text readable in light mode; in the viewer's night mode the page's own rendering decides how it looks (unclear here).

## 5. State

`ReadAloud` (ui/viewer/ReadAloud.kt:128-462) is a `@Stable` class held in `vm.readAloud` (ui/AppViewModel.kt:734-735; private setter).

| Field | Meaning | Cite |
|---|---|---|
| `page` | page being read (0-based) | :143 |
| `playing`, `finished` | transport state | :148-151 |
| `speed` | 0.5..2.0, persisted | :152, :392-397 |
| `problem` | error text shown on the bar | :154 |
| `language` | TTS locale | :158 |
| `blockRects`, `wordRects` | highlight rects | :173-176 |
| `blocks`, `index`, `offset`, `base` | paragraphs of the page; paragraph index; char offset; where the current utterance started | :179-183 |
| `totalWords` | counted on Default dispatcher for the time estimate | :204-212 |
| `progress` | `(page + (index + offset/len)/blocks) / pageCount`, 0..1 | :416-422 |

SharedPreferences `"readAloud"` (:437):

| Key | Value | Written | Read |
|---|---|---|---|
| `speed` | Float, default 1.0 | `setRate` :395 | ctor :152 |
| `lang` | language tag | `chooseLanguage` :168 (never called) and Settings ▸ Read aloud language (ui/desk/SettingsScreen.kt:389, :405) | TTS init :194 |
| `pos:<docKey>` | `"page,index,offset"` | `stop()` :403-406 | `savedPosition` :455-458 |

`docKey(doc)` = the source uri string, else the file's absolute path (ui/AppViewModel.kt:834).
A finished reading saves `START_OVER` = (0,0,0) (:404, :434).
Rotation: `ReadAloud` lives in the ViewModel and keeps reading. Process death: reading stops; position is only saved by `stop()`, so a killed process keeps the last stopped position (unclear: no other save point in :399-414).

## 6. Backend

### Start (`startReadAloud`, ui/AppViewModel.kt:756-787)
1. Encrypted document → toast "Read aloud isn't available for password-protected documents." (`msg_read_aloud_encrypted` [1143]); stop.
2. Stop any current reading.
3. From selection → start at the selection's page and first glyph.
4. Else saved position == START_OVER → start at page 0.
5. Else saved position on a valid page → resume there (paragraph, char) and toast "Reading on from where you stopped" [1144] with action "Start over" [1146] (forgets the position, stops, starts at page 0).
6. Else start at the viewer's current page.

### TTS engine (`ReadAloud`)
- `TextToSpeech(applicationContext)`; on init failure `problem` = "Read aloud needs a text-to-speech voice on this phone." (`read_aloud_no_voice` [464]) and nothing plays (:186-191).
- On success: language = pref `lang` else device default; speech rate = speed; load page, place start, play (:192-199).
- `loadPage(p)`: `session.readingBlocks(doc, p)` on Default (paragraphs in reading order: a new paragraph at a gap of over half a line, a jump back up, or a markedly different size) (:240-246; engine/mobile/src/lib.rs:1061-1067). `ReadingBlock = { text, range: TextRange, glyph_of_char: [u32] }` (engine/mobile/src/lib.rs:283-287).
- `placeStart()`: with a start glyph → the block that contains it and the first char whose glyph ≥ it; with a resume pair → that block and char, clamped (:248-265).
- `speakCurrent()`: `base = offset`; fetches the block's line rects (`session.textRects(doc, block.range)` on Default) → `blockRects`, clears `wordRects`, runs follow; speaks `text.substring(base)` with `QUEUE_FLUSH` and utterance id `"p<page>-<index>-<base>"` (:283-293, :238).
- `onRangeStart(id, start, end)`: ignores stale ids; `offset = base + start`; maps chars to glyphs with `glyph_of_char` and fetches the word's rects → `wordRects` (:219-225, :295-302).
- `onDone(id)`: if still playing and current id → next paragraph, or `nextPage()` (:227-234).
- `nextPage()`: skips pages without text; past the last page → `playing = false`, `finished = true`, highlights cleared (:267-281).
- `onError` is empty: an engine TTS error is silent (:216-217).
- `play()`: not ready → no-op; finished → restart at page 0; empty page → `nextPage()` (:312-325).
- `pause()`: `playing = false`, `tts.stop()` (:327-330). Resume speaks again from the last `offset` (word start).
- `skip(forward)`: words = round(15 s × 128 wpm / 60 × speed), min 1 (≈ 32 at 1.0x). Steps that many spaces forward or back across paragraphs and pages; forward past the end → pause and `finished` (:332-390, :436).
- `setRate(r)`: saves, sets the rate, re-speaks from the current word if playing (:392-397).
- `stop()`: saves the position, `tts.stop()` + `shutdown()`, clears highlights, `onEnd()` (:399-414).
- All engine calls are wrapped in `runCatching` with empty fallbacks: a text failure gives silence, not an error.
- Not wired to any UI: `languages()`, `chooseLanguage()`, `estimatedTotalMs` (:161-170, :424-428; no callers in the app).

### Background service (`ReadAloudService`, ReadAloudService.kt)
- Manifest: `<service android:name=".ReadAloudService" android:exported="false" android:foregroundServiceType="mediaPlayback">`; permissions `FOREGROUND_SERVICE` and `FOREGROUND_SERVICE_MEDIA_PLAYBACK` (AndroidManifest.xml:27-29, :228-230). No `POST_NOTIFICATIONS` permission is declared in the manifest (searched; unclear how the notification shows on Android 13+ without it).
- The ViewModel watches `readAloud to playing` with `snapshotFlow` (ui/AppViewModel.kt:737-754):
  - null → `controls = null`, `hide()` (stopService).
  - non-null → sets `controls` (play/pause/skip/stop forwarded to the current `readAloud`) and `show(context, title, playing)` → `startForegroundService` with extras `title`, `playing` (wrapped in `runCatching`: a refused start is silent) (ReadAloudService.kt:152-156).
- `onCreate`: channel id `"readAloud"`, name "Read aloud", `IMPORTANCE_LOW`, no badge; `MediaSession("Artefact read aloud")` active, callback: play, pause, skipToNext/fastForward → forward 15, skipToPrevious/rewind → back 15, stop (ReadAloudService.kt:38-54).
- `onStartCommand` (ReadAloudService.kt:56-91):
  - action PLAY / PAUSE / BACK / FORWARD → controls; STOP → controls.stop(), `stopSelf()`, return.
  - title (extra, else last, else "Artefact" `app_name` [13]) and playing flag remembered in companion fields.
  - media metadata: TITLE = document title, ARTIST = "Read aloud".
  - playback state: actions PLAY, PAUSE, PLAY_PAUSE, REWIND, FAST_FORWARD, STOP; state PLAYING / PAUSED; position unknown; speed 1.
  - `startForeground(7, notification, FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)` on API 29+, else without type. `START_NOT_STICKY`.
- Notification (ReadAloudService.kt:93-120):

| Field | Value |
|---|---|
| Small icon | `R.drawable.ic_stat_read_aloud`: 24 dp white speaker + two arcs (res/drawable/ic_stat_read_aloud.xml) |
| Large icon | launcher mipmap |
| Title | document title |
| Text | "Reading aloud" (`service_notification_reading` [1304]) / "Paused" [1306] |
| Colour | #1683FF |
| Category | TRANSPORT; only alert once; no time; ongoing only while playing |
| Tap | opens MainActivity with `FLAG_ACTIVITY_SINGLE_TOP` |
| Swipe away | delete intent → STOP |
| Actions | `ic_media_rew` "Back 15 seconds" [1308]; `ic_media_pause` "Pause" / `ic_media_play` "Play"; `ic_media_ff` "Forward 15 seconds" [1310]; `ic_menu_close_clear_cancel` "Stop" [1312] |
| Style | `MediaStyle` with the session token; compact view shows actions 0, 1, 2 |

  PendingIntents are `getService` with request code = action string hash, `FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT`.
- `onTaskRemoved` → stop reading and the service (ReadAloudService.kt:122-127). `onDestroy` releases the session.
- Threading: notification controls arrive on the main thread and call into `ReadAloud`, whose work is launched on `viewModelScope`.
- Audio focus: no `AudioManager` focus request anywhere in ReadAloud.kt or ReadAloudService.kt (unclear whether TTS handles ducking itself).

## 7. Edge cases

- Encrypted PDFs: refused (see 6).
- Pages with no text (scans without OCR): skipped; a document with no text at all ends at once as finished (ui/viewer/ReadAloud.kt:267-281).
- No TTS voice: red problem text on the bar, Play does nothing (`ready` false) (:189, :313).
- Changing speed or language mid-word restarts from the current word.
- Large font: header texts are 1 line and ellipsize.
- Dark / night: bar ink adapts to the page under it.
- Swiping the app from Recents stops reading.

## 8. Screenshots
To be filled on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Gap |
|---|---|---|
| Glass bar 30 dp corners, adaptive ink | `panel` / glass bar material | adaptive ink sampling from the page: check |
| Voice badge, title, caption | plain drawing + text | |
| Speed pill + anchored menu | `button` + `menu` / `popup` | Check mark on selected item |
| Wavy progress | `progress::ProgressBar` is a flat capsule | **MISSING**: wavy animated progress (Material 3 Expressive) |
| Skip 15 buttons with "15" inside | `button::icon_only` | icon with overlaid number: custom glyph |
| Play/Pause candy circle | `button` `.tinted(Sky)` | |
| Highlight overlay | viewer painter, Multiply blend | blend mode support in painter: check |
| TTS, utterance ranges | none | **MISSING**: platform TTS bridge with per-word range callbacks |
| Foreground service, MediaSession, notification | none | **MISSING**: platform layer (Android service / desktop media keys) |
