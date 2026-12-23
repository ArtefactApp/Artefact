# 54 Voice: voice comments, desk voice notes, recorder, waveform, playback, export

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Rust paths start `engine/` (relative to `D:\clearPDF_V2`). Strings: `android/app/src/main/res/values/strings.xml` [line].

The app records voice in two places that share one recorder and one player:

| Feature | UI | Saved as | Cite |
|---|---|---|---|
| **Voice comment** on a PDF page | `VoiceSheet` bottom sheet in the viewer | a Sound annotation inside the PDF (engine `comment_add type:"sound"`) | ui/viewer/VoiceSheet.kt:55-162, ui/AppViewModel.kt:1165-1176 |
| **Voice note** on the desk | the create capsule turns into a recorder (`CreateDock`) | a WAV in the notes' media folder + a `Note(kind = Voice)` | ui/home/CreateDock.kt:98-166, :461-503 |

Both use `VoiceRecorder` and `VoicePlayer` (ui/viewer/VoiceRecorder.kt). Voice notes are exported as M4A by `wavToM4a` (notes/AudioExport.kt).
The desk capsule's idle state, the fan and the voice card's place on the desk are covered by 11-create-dock.md and 10-home-desk.md; the Comment tool that opens the voice sheet by 40-annotations.md. Here only the recording, playback and export parts are described.

---

## A. Shared engine: `VoiceRecorder` (ui/viewer/VoiceRecorder.kt:26-173)

| Property | Value | Cite |
|---|---|---|
| Max length | `VOICE_MAX_MS` = 30 min (1 800 000 ms) | :27 |
| Warning | `VOICE_WARN_MS` = 29 min | :28 |
| Source | `MediaRecorder.AudioSource.MIC` | :52 |
| Format | 16 000 Hz, mono, 16-bit PCM | :49, :151 |
| Buffer | `max(minBufferSize, 16000/10·2 = 3200 bytes)` | :52 |
| Noise suppression | `NoiseSuppressor.create(sessionId)` enabled when available | :60 |
| Read chunk | 800 samples = 50 ms | :110 |
| Level per chunk | peak `|sample| / 32768` → appended to `levels` (one value per 50 ms) | :116-127 |
| File | RIFF/WAVE, 44-byte header written as zeros first and filled on stop (`writeWavHeader`: PCM fmt 1, 1 channel, rate, byte rate = rate·2, block align 2, 16 bits; data length capped at 0xFFFFFFFF-36) | :106-109, :132, :153-171 |
| Thread | read loop on `Dispatchers.IO`; `levels` and `elapsedMs` updated on Main per chunk | :105, :126-130 |
| Auto stop | when elapsed ≥ 30 min the loop sets `recording = false` | :129 |
| Observable state | `recording`, `elapsedMs`, `levels` (Compose state) | :36-40 |

API:
- `start(): Boolean` opens the mic on the calling thread (voice comments) (:71-77).
- `startAsync(): Boolean` opens the mic on IO so the UI never waits; if `stop()` came first it releases the mic and returns false (desk notes) (:79-96).
- `stop()` (suspend): sets flags, joins the loop so the file is complete (:142-148).
- Open failures (no permission, busy, uninitialised) return false (:48-69).

## B. Shared engine: `VoicePlayer` (ui/viewer/VoiceRecorder.kt:175-244)

- `MediaPlayer`; `load(file)` releases the previous one, prepares synchronously, reads duration; false when it can't be played (:187-208).
- `toggle()`: pause, or start + a ticker updating `positionMs` every **100 ms** (:210-226).
- On completion: `playing = false`, position 0 (:194-198).
- `seekTo(fraction)` clamps 0..1 (:228-233). `release()` resets everything (:235-243).
- `clock(ms)` = `"m:ss"` (minutes not padded) (:246-250).

## C. Microphone permission

- Manifest: `RECORD_AUDIO`; microphone feature not required (AndroidManifest.xml:17-21).
- Voice comment: `startVoice(doc, at)` refuses when the cache dir has < 60 MB free: toast "Not enough free storage to record. Free up some space and try again." (`msg_voice_no_storage` [1154]). With permission → `voicePrompt = prompt`; else stores it and sends on `micRequests` (ui/AppViewModel.kt:1124-1138).
- Desk note: `withMic(action)` runs at once or stores `pendingMic` and asks (ui/AppViewModel.kt:3006-3017).
- MainActivity: if `shouldShowRequestPermissionRationale(RECORD_AUDIO)` → `vm.micRationale = true`; else Android's prompt (MainActivity.kt:144-150, :74).
- Answer: refused → toast "Voice comments need access to the microphone." (`msg_voice_no_mic` [1155]) (same text for desk notes); granted → the pending voice prompt or pending action (ui/AppViewModel.kt:1140-1151).
- **`MicRationaleDialog`** (ui/viewer/VoiceSheet.kt:250-258), drawn only in the viewer (ui/viewer/ViewerScreen.kt:533): `PdfDialog` title "Use the microphone?" [505], body "Artefact needs the microphone to record voice comments. You can allow it in the app's settings." [506] (14 sp `pdfColors.text`), confirm "Open settings" [507] → `ACTION_APPLICATION_DETAILS_SETTINGS` for the package; dismiss "Not now" [508]. Both clear the pending prompt (ui/AppViewModel.kt:1153-1160). Note: on the desk the flag is set but the dialog is only composed by the viewer (unclear whether it shows on the desk; grep finds no other `MicRationaleDialog(` call).

---

## D. Voice comment sheet (`VoiceSheet`)

### 1. Purpose
Records a voice comment at a tapped point on a page, lets the user listen, then posts it.
Entry: Comment tool ▸ voice at a point → `vm.startVoice(doc, at)` (ui/AppViewModel.kt:1125); the viewer composes `VoiceSheet` when `vm.voicePrompt?.doc === doc` (ui/viewer/ViewerScreen.kt:532). Which comment-tool control calls `startVoice` is in the viewer/comment docs (outside this area).
Exits: Post; Delete; closing the sheet (scrim tap, drag down, Back, header ×) → `close()`.

### 2. Layout
`PdfSheet(onDismiss = close, dim = true)` (ui/viewer/VoiceSheet.kt:115): glass card at the bottom, 8 dp side/bottom margins, max width 620 dp, 34 dp corners, blur 18 dp, wash light white @ 76 % / dark #0D0D10 @ 64 %, dim scrim black @ 20 % light / 42 % dark, 22 dp drag handle, slides up (`Fluid.rise`) and fades (ui/Components.kt:186-260).

Top to bottom:
1. **`SheetHeader`** (ui/Components.kt:409-426): 14 dp side padding, min 40 dp tall; centred title "Record voice comment" [488] (`ClearType.Title` at 17 sp, `clear.ink`); subtitle (`Caption`, `inkSoft`):
   - recording → "Recording…" [492]
   - playing → "Playing…" [493]
   - recorded → "Listen to your recording before posting it" [494]
   - else none
   Trailing: `GlassTextAction` "Post" [34], primary (Sky candy pill, 42 dp tall, 16 dp padding, white `BodyStrong`), enabled only when `recorded` (faint ink otherwise) (ui/viewer/VoiceSheet.kt:116-134, ui/glass/Pages.kt:36-55).
2. 12 dp.
3. **While recording / before playback is loaded** (`!recorded`) (:136-141):
   - `Waveform(levels, progress = null)` with 20 dp side padding.
   - 8 dp; elapsed `m:ss` 15 sp `pdfColors.text`, centred.
   - 12 dp; **Stop** `RoundButton`: 56 dp circle filled `pdfColors.red` (Tomato #FF5B4F), 24 dp white `Square`, label "Stop recording" [495]; only acts while recording.
4. **After stopping** (`recorded`) (:142-159):
   - `Waveform(levels, progress)` with tap-to-seek (x / width).
   - 8 dp; `"m:ss / m:ss"` (position / duration) 15 sp, centred.
   - 12 dp; Row `SpaceEvenly`:
     - `LabelledButton` Trash2 "Delete" [22] → release, delete file, close without posting.
     - `RoundButton` 56 dp filled `pdfColors.accent` (Sky) with Play/Pause, label "Play"/"Pause".
     - `LabelledButton` RotateCcw "Record again" [496] → `begin()` again (same file is overwritten).
5. 20 dp bottom spacer.

`LabelledButton` (:200-211): Column 88 dp wide, clickable (role Button, default ripple), 6 dp vertical padding; 24 dp icon `pdfColors.icon`; 4 dp; 12 sp label `pdfColors.text`.

### Waveform (`Waveform`, ui/viewer/VoiceSheet.kt:164-190)
- Canvas, full width, **56 dp** tall.
- Bar step 4 dp; bar = a 2 dp wide line with round caps, centred vertically.
- Bar height = `sqrt(level) × height`, clamped 2 dp .. height.
- While recording (`progress == null`): the newest `width / 4dp` levels, all in `played` colour (`pdfColors.accent`, Sky).
- After: the whole recording squeezed to the width, each bar = max of its slice; bars before `count × progress` in Sky, the rest in `pdfColors.divider` (ink @ 8 % / 10 %).
- No animation other than redrawing as levels/progress change.

### 4. Behaviour (ui/viewer/VoiceSheet.kt:63-113)
- Recording starts as soon as the sheet appears (`LaunchedEffect(prompt) { begin() }`). If the mic can't start: sheet closes and toast "The microphone couldn't be started. Another app may be using it." [489] (:73-81).
- File: `cacheDir/voice-<nanoTime>.wav` (ui/AppViewModel.kt:1162-1163).
- Stop: waits for the file, loads it in the player; if it can't be loaded toast "Nothing was recorded." [490] (:83-87).
- At 29 min one toast "Recording stops at 30 minutes." [491] (:107-112). At 30 min the recorder stops itself and the sheet runs `stop()` (:104-106).
- **Closing while recording posts what was recorded**; closing after stopping discards it (deletes the file) (:89-100).
- The player is released when the sheet leaves (:113).
- No haptics in this file.

### 6. Backend
`postVoice(prompt, file)` (ui/AppViewModel.kt:1165-1176): closes the sheet, then `runTool(doc, "comment_add", {page: page+1, type:"sound", at:[x, y], path, color: Note tool colour hex, author})` (engine/crates/automation/src/lib.rs:903); the WAV is deleted after success. Errors → toast.

### Voice comment playback in the comment panel (`VoiceCommentPlayer`, ui/viewer/VoiceSheet.kt:213-248)
Shown for comments with subtype `"Sound"` in the panel (ui/viewer/CommentList.kt:329). The list names them "Voice comment" [502] (ui/viewer/VoiceSheet.kt:260-261).
- Loads the sound with `vm.voiceRecording` → engine `session.saveSound(doc, page, index, cacheDir/voice-play.wav)` on the commands dispatcher (ui/AppViewModel.kt:1178-1185, engine/mobile/src/lib.rs:832). Reloaded when the document generation changes.
- Failure: "This recording can't be played." [499] 14 sp `textSecondary`.
- Row, 8 dp vertical padding: 40 dp Sky circle with 20 dp white Play/Pause (enabled when ready; label "Play audio" [500] / "Pause"); 12 dp; seek bar = 24 dp tall tap area with a 4 dp capsule track in `divider` and a 4 dp Sky fill to `progress` (tap to seek, no drag); 12 dp; `"m:ss / m:ss"` 13 sp `textSecondary`.

---

## E. Desk voice note recorder (`CreateDock` + `DeskState`)

### 1. Purpose
Record a voice memo from the desk with one tap. The floating capsule at the desk's foot changes into a recorder.
Entry: the capsule's mic `GlassCircle` (54 dp, surface white @ 30 %, 22 dp `Mic` in #1C2433, label "Record a voice note" [1462]) (ui/home/CreateDock.kt:285-288). Hidden (replaced by a search button) when Settings ▸ Home dock search is on or the Audio category is hidden (:279-283).
Exits: Cancel (×), Stop, system Back (= cancel) (:188), leaving the desk / app (= keep) (:217-219).

### 2. Recorder layout (`Recording`, ui/home/CreateDock.kt:461-480)
A Row inside the capsule, centred vertically, 10 dp spacing:

| Element | Values | Cite |
|---|---|---|
| Cancel | `GlassCircle` 50 dp, surface white @ 82 %, no tap haptic (`tap = null`), 20 dp `X` in #1C2433, label "Cancel" [18] | :468-470 |
| Pulse dot | 10 dp circle Tomato #FF5B4F, alpha 0.35 ↔ 1.0, `tween(700)` reverse repeat | :464, :472 |
| Elapsed | `clock(elapsedMs)` in `ClearType.Number` at 17 sp (700 weight, tabular numbers), white | :482-486 |
| Live wave | Canvas 112 × 34 dp: 22 bars, 3 dp gaps, bar width = (112 - 63)/22 dp; height = `34 × (0.12 + 0.88 × v/peak)` (peak of the last 22, min 0.08), at least the bar width; white rounded bars (radius w/2), newest on the right | :474, :488-503 |
| Stop | 54 dp white circle, press scale 0.9, no haptic from `pressable` (`feel = null`), an 18 dp Tomato rounded square (5 dp corners) | :475-478 |

Capsule material while recording: the capsule glass (`glass(Capsule, c.glass, blur 3 dp, lens 14/26 dp)`) with `c.capsule` drawn behind at alpha `lerp(0.5, 1.9, morph)` capped at 1 (so fully dark when recording). `c.capsule` = light #26324A @ 34 %, dark #0B0C22 @ 46 %. Padding 6 dp; bottom-centre, nav bar padding + 18 dp (ui/home/CreateDock.kt:300-323, ui/theme/ClearTheme.kt:136, :161).

### 4. Motion (ui/home/CreateDock.kt:241-356)
- `morph` 0 → 1 on `GlassMotion.shape()` = spring damping max(0.6 × setting, 0.46), stiffness 105 × setting; back on `shapeBack()` = damping max(0.62 × setting, 0.46), stiffness 125 × setting (ui/glass/Motion.kt:219-224).
- Idle row alpha `1 - morph × 2.2`; recorder alpha `(morph - 0.3) / 0.7` (:267, :294).
- Size lerps idle → recorder in the layout pass. Overshoot past 1 is capped by free screen width (max +12 %, eased with `tanh`); below 0 it pinches by 25 % (:332-343).
- Jelly: scaleX `1 + swell·0.06·k - pinch·0.2·k` clamped 0.92..1.03; scaleY `1 - mid·0.03·k - swell·0.22·k + pinch·0.15·k` clamped 0.93..1.06, origin bottom centre; `k` = Settings ▸ Motion stretch (0..1.6) (:302-312).
- The recorder stays drawn while shrinking back (`lingering`) (:241-261).

### Haptics
`Feel.Rise` when recording starts; `Feel.Reject` on mic failure or a discarded/too-short memo; `Feel.Confirm` when saved (ui/home/CreateDock.kt:127, :133, :152, :156).

### 6. Backend (`DeskState`, ui/home/CreateDock.kt:102-166)
- `startRecording`: closes the fan; `withMic`; file = `notes.newMedia("wav")` = `<notes media dir>/<uuid>.wav` (notes/Notes.kt:92-93); shows the recorder at once, then `startAsync()`. Failure → recorder removed, toast "Voice comments need access to the microphone." [1155], file deleted (:119-140).
- `finish(keep)`: stops and joins. Cancel, or under **600 ms** → delete; if kept-but-short toast "Too short to keep. Hold on a little longer." [1489]. Else a new `Note(kind = Voice, audio = file name, durationMs, wave = waveOf(levels))` is added and toast "Voice note saved" [1463] with action "Name it" [1506] opens the name sheet (:142-165).
- `waveOf(levels, 48)`: 48 bars, each the max of its slice divided by the overall peak (min 0.02), mapped to `0.12 + 0.88·v` (notes/Notes.kt:228-238).
- No size limit check here (unlike voice comments' 60 MB check). Max length 30 min from the recorder.

### Name sheet
`NameSheet` (starts ui/home/HomeScreen.kt:617): glass sheet titled "Name this voice note" (`voice_name_title` [1504]), subtitle "<date>  ·  m:ss", single-line field pre-selected, focus after 120 ms, Confirm haptic on save. Owned by the desk docs.

---

## F. Voice note card, playback, import, export (desk side)

- **Card** `VoiceCard` (ui/home/Cards.kt:370-406): 92 dp tall, press scale 0.96; periwinkle gradient #A3AAF0 → #C2C5F7 (dark #6258E6 → #8B74F2) with a white radial glow; play mark 13 dp; title `Label` 12 sp white @ 95 %; length `Caption` 10.5 sp tabular white @ 78 %; centre waveform 46 % of the width × 46 dp, 15 bell-shaped bars (`voiceBars`, :449-466) drawn twice (a 9 dp blurred glow at 90 % alpha, then crisp); bars past the play position at 45 % alpha (:468-491). Owned by the home docs.
- **Play**: one shared `VoicePlayer` for the desk; tapping the playing card toggles, another card loads and plays it (ui/home/HomeScreen.kt:244-246, :279-287).
- **Long-press menu** (`NoteActions`, ui/home/HomeScreen.kt:591-610): for voice notes "Rename" [1502] (PenLine), "Save to Downloads" (`voice_export` [1487], SaveAs) when it has audio, Pin/Unpin, Delete (destructive, Reject haptic).
- **Import audio**: desk menu "Import audio" [1464] (hidden if Audio is hidden) → `GetContent("audio/*")` → `onAudioPicked` (ui/home/HomeScreen.kt:422, MainActivity.kt:76, :134). Copies into notes media with a known extension (m4a, mp3, wav, aac, ogg, opus, flac, amr, 3gp, mp4; else by MIME, default m4a); reads duration with `MediaMetadataRetriever`; 0 → not audio; title = file name without extension (max 80); an even synthetic wave `0.35 + 0.3·|sin(0.9 i)|` × 48. Toast "Audio added to your desk" [1486] or "The file couldn't be read." [63] (ui/AppViewModel.kt:3035-3082).

### Export (`exportVoice`, ui/AppViewModel.kt:3084-3123)
1. Source = notes media file. If `.wav` → `wavToM4a(source, temp.m4a)` on IO; on success use the M4A.
2. MIME: wav audio/wav, mp3 audio/mpeg, ogg/opus audio/ogg, flac audio/flac, else audio/mp4.
3. Name = note title or "Voice note" [1488], with `\/:*?"<>|` replaced by spaces, trimmed, + `.ext`.
4. Copy to a temp file and `saveToDownloads(copy, name, mime)` (MediaStore Downloads); temp files deleted.
5. Toast "Saved as %1$s in Downloads" [1139]; failure → error toast. No busy dialog, no progress.

### `wavToM4a` (notes/AudioExport.kt:14-133)
- Blocking; returns false (and deletes `out`) when the input is not plain 16-bit PCM WAV, 1–2 channels, 8 000–96 000 Hz, or the phone can't encode. The caller then saves the WAV as is (:19-21, :58, :133).
- Parses RIFF chunks; trusts the file length over a too-large `data` size (cut-short recordings) (:23-57).
- Encoder: `MediaCodec` AAC-LC, bitrate 72 000 (mono) / 128 000 (stereo), max input 16 KiB; muxer MPEG-4 (:60-73).
- Feeds whole frames from an 8 KiB buffer with presentation time = bytes read × 1e6 / bytes-per-second; end-of-stream flag at the end; codec-config buffers are not written as samples (:74-123).
- Watchdog: gives up after 2 000 idle loop turns of 10 ms dequeue timeouts (~20 s idle) (:80-84).
- About 0.5 MB per minute of speech vs 5 MB WAV (comment :14-17).

## 7. Edge cases

- Mic busy or denied: comment sheet closes with a toast; desk recorder snaps back with Reject haptic.
- Low storage: comments refuse under 60 MB free; desk notes do not check.
- 30 min limit on both; the 29-min warning exists only in the comment sheet.
- App goes to background while recording a desk note: it is stopped and kept (ON_STOP) (ui/home/CreateDock.kt:219).
- Process death mid-recording: the WAV header is not finalised (written only after the loop, ui/viewer/VoiceRecorder.kt:132); `wavToM4a` tolerates a wrong data size, but a zero header would fail its RIFF check (unclear: header is zeros until stop).
- RTL / large font: the comment sheet's texts are short; labelled buttons are 88 dp wide fixed.

## 8. Screenshots
To be filled on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Gap |
|---|---|---|
| PdfSheet + SheetHeader | `dialog::sheet` | header with centred title + subtitle + trailing pill |
| Post pill | `button` `.tinted(Sky)` | |
| Waveform bars (sheet, live wave, card) | custom painter | **MISSING** waveform widget |
| RoundButton / LabelledButton | `button` | labelled icon button (icon over 12 sp text): compose by hand |
| Tap-to-seek bar | `slider` (drag) | Kotlin only taps; slider is fine |
| Capsule → recorder morph | `popup` morph / custom layout spring | jelly squash and width-capped overshoot: check rust-glass morph |
| Pulse dot | simple animation | |
| Mic capture, WAV writer, MediaPlayer, AAC encoder | none | **MISSING**: platform audio layer (capture 16 kHz mono PCM, playback with position, AAC/M4A encode) |
| Permission rationale dialog | `dialog::alert` | platform permission bridge MISSING |
