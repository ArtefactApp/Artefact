# Android platform: manifest, intents, permissions, files, services, notifications

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` unless they start with
`AndroidManifest.xml`, `res/` (both under `android/app/src/main/`) or `build.gradle.kts`
(`android/app/build.gradle.kts`).

## 1. Build facts

| Item | Value | Source |
|---|---|---|
| applicationId | `com.chethan616.clearpdf` (debug adds `.debug`) | `build.gradle.kts:248, 269, 286` |
| minSdk | 29 (`minApi`) | `build.gradle.kts:16, 249` |
| targetSdk / compileSdk | 37 / 37 | `build.gradle.kts:244, 250` |
| ABIs | the Rust ABIs (`rustAbis`) | `build.gradle.kts:253` |
| App name | `app_name` "Artefact" | `AndroidManifest.xml:36` |

## 2. Manifest

### 2.1 Permissions and features (`AndroidManifest.xml:5-29`)

| Entry | Why | Source |
|---|---|---|
| no `INTERNET` | the app is wholly offline | `AndroidManifest.xml:5` |
| no storage permission | files come through system pickers; saves go to Downloads via MediaStore | `AndroidManifest.xml:7-8` |
| `READ_PHONE_STATE`, `WRITE_EXTERNAL_STORAGE`, `READ_EXTERNAL_STORAGE` removed (`tools:node="remove"`) | a library without a target SDK would add them | `AndroidManifest.xml:10-15` |
| `RECORD_AUDIO` | voice comments / voice notes; asked on first use | `AndroidManifest.xml:17-18` |
| `VIBRATE` | expressive haptics (vibrator primitives) | `AndroidManifest.xml:19-20` |
| `android.hardware.microphone` not required | | `AndroidManifest.xml:21` |
| `android.hardware.camera.any` not required; no `CAMERA` permission (declaring it ungranted would make Android refuse `IMAGE_CAPTURE`) | Scan uses the camera app | `AndroidManifest.xml:23-25` |
| `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK` | Read aloud keeps going in the background | `AndroidManifest.xml:27-29` |
| `POST_NOTIFICATIONS` | not declared (searched the manifest) | — |

### 2.2 Application (`AndroidManifest.xml:31-40`)

| Attribute | Value |
|---|---|
| `name` | `.ArtefactApplication` |
| `allowBackup` | false |
| `enableOnBackInvokedCallback` | true |
| `icon` / `roundIcon` | `@mipmap/ic_launcher` / `@mipmap/ic_launcher_round` |
| `requestLegacyExternalStorage` | true |
| `supportsRtl` | true |
| `theme` | `@style/Theme.Artefact` |

Themes (`res/values/themes.xml`, `res/values-night/themes.xml`):

| Style | Parent | Items |
|---|---|---|
| `Theme.Artefact` | `Theme.Material.Light.NoActionBar` (night: `Theme.Material.NoActionBar`) | window background `#FFA9BFE2` (night `#FF0E191E`); transparent status and nav bars; splash background = window background, splash icon `@mipmap/ic_launcher_foreground` on white |
| `Theme.Artefact.Preview` | same parents | translucent; transparent background; no title; no system dim (`backgroundDimEnabled false`); no window animation; transparent bars; no content overlay; `windowDisablePreview` |

Launcher icon background colour `#FFFFFFFF` (`res/values/themes.xml:6`).

### 2.3 Components

| Component | Key attributes | Intent filters | Source |
|---|---|---|---|
| `MainActivity` | exported; `launchMode singleTask`; `configChanges orientation\|screenSize\|screenLayout\|smallestScreenSize\|keyboardHidden\|uiMode\|density`; `windowSoftInputMode adjustResize` | MAIN/LAUNCHER; SEND + SEND_MULTIPLE (label `open_with` "Open in Artefact") for the MIME list in §2.4 | `AndroidManifest.xml:97-141` |
| `DocumentWindowActivity` (subclass of `MainActivity`) | not exported; `documentLaunchMode always`; `autoRemoveFromRecents`; `launchMode standard`; same configChanges; `adjustResize` | none (explicit intent only) | `AndroidManifest.xml:151-160`, `DocumentWindowActivity.kt:3-9` |
| `preview.QuickPreviewActivity` | exported; `Theme.Artefact.Preview`; `taskAffinity ""`; `launchMode standard`; `documentLaunchMode never`; `excludeFromRecents`; `autoRemoveFromRecents`; same configChanges; `adjustResize` | VIEW for `.opml` by path pattern (any of `application/octet-stream`, `text/xml`, `application/xml`, schemes `content`/`file`, host `*`, patterns `.*\.opml`, `.*\..*\.opml`, `.*\..*\..*\.opml`); VIEW + DEFAULT + BROWSABLE, schemes `content`/`file`, the MIME list in §2.4 | `AndroidManifest.xml:143-225` |
| `widget.WidgetPickActivity` | exported; `excludeFromRecents`; `taskAffinity ""` | `APPWIDGET_CONFIGURE` | `AndroidManifest.xml:42-51` |
| `widget.TodoWidget`, `RecentWidget`, `StarredWidget`, `NoteWidget` (receivers) | not exported; labels `widget_todo_name` "To-Do list", `widget_recent_name` "Recent", `widget_starred_name` "Starred", `widget_note_name` "Thought of the day / Notes" | `APPWIDGET_UPDATE`; provider XML `res/xml/widget_*_info.xml` | `AndroidManifest.xml:52-95` |
| `ReadAloudService` | not exported; `foregroundServiceType mediaPlayback` | — | `AndroidManifest.xml:227-230` |
| `androidx.core.content.FileProvider` | authority `${applicationId}.files`; not exported; grants URI permissions; paths `@xml/file_paths` | — | `AndroidManifest.xml:232-241` |

Widget providers: min 110 × 110 dp (Note) or 110 × 200 dp (Recent, Starred, To-Do); resizable both
ways; `updatePeriodMillis 0`; Note and To-Do are configured by `WidgetPickActivity`
(`reconfigurable|configuration_optional`) (`res/xml/widget_note_info.xml:5-16`, `res/xml/widget_todo_info.xml:7-18`).

### 2.4 Document MIME types accepted

The same 25 types on MainActivity's SEND filter and Quick Preview's VIEW filter
(`AndroidManifest.xml:114-139, 198-223`):

`application/pdf`; `image/jpeg`; `image/png`; `text/x-opml`; `application/x-opml`;
Word: `…wordprocessingml.document`, `…wordprocessingml.template`, `application/vnd.ms-word.document.macroEnabled.12`, `application/msword`, `application/vnd.oasis.opendocument.text`, `application/rtf`, `text/rtf`;
PowerPoint: `…presentationml.presentation`, `…presentationml.slideshow`, `…presentationml.template`, `application/vnd.ms-powerpoint.presentation.macroEnabled.12`, `application/vnd.ms-powerpoint`;
Excel: `…spreadsheetml.sheet`, `application/vnd.ms-excel.sheet.macroEnabled.12`, `application/vnd.ms-excel.sheet.binary.macroEnabled.12`, `application/vnd.oasis.opendocument.spreadsheet`, `text/csv`, `text/comma-separated-values`, `application/vnd.ms-excel`;
`text/plain`; `text/markdown`.

So: **Open with** (VIEW) from another app goes to Quick Preview; **Share** (SEND) goes straight to
the full app (`AndroidManifest.xml:107-109`).

## 3. Intents

### 3.1 Into the app

| Source | Intent | Handled by | Source |
|---|---|---|---|
| Launcher | MAIN | `MainActivity` | `AndroidManifest.xml:103-106` |
| Share from another app | SEND / SEND_MULTIPLE + `EXTRA_STREAM` | `MainActivity.openFromIntent`: opens the (first) stream, `fromOtherApp = true` | `MainActivity.kt:197-222` |
| Open with from another app | VIEW | `QuickPreviewActivity` (floating card). If pref `quickPreview` (prefs `app`, default true) is off, it expands straight away | `preview/QuickPreviewActivity.kt:72-105` |
| Quick Preview Expand | explicit `MainActivity`, VIEW, data = original URI + type, `EXTRA_FROM_PREVIEW = true`, `EXTRA_LOCAL_COPY = <copy path>`, `NEW_TASK`, read grant; retried without the URI if refused; window anim `preview_open_enter`/`exit` (180 ms fade on cubic-bezier(0.32, 0.72, 0, 1)) | `MainActivity.openFromIntent` | `preview/QuickPreviewActivity.kt:194-214`, `MainActivity.kt:52-56, 205-221`, `res/anim/preview_open_enter.xml`, `res/interpolator/ui_curve.xml` |
| Widgets | explicit `MainActivity`, data `artefact://widget/<requestKey>` (only to make each PendingIntent unique), `NEW_TASK \| CLEAR_TOP`, extras `EXTRA_OPEN_NOTE` / `EXTRA_OPEN_FILES` / `EXTRA_OPEN_STARRED` | `MainActivity.openFromIntent` | `widget/ArtefactWidgets.kt:57-67, 185-194, 399`, `MainActivity.kt:208-217` |
| Read aloud notification tap | explicit `MainActivity`, `SINGLE_TOP` | resumes the app | `ReadAloudService.kt:98-101` |
| Files ▸ Open in new window | explicit `DocumentWindowActivity`, VIEW, data + type, read grant, `NEW_DOCUMENT \| MULTIPLE_TASK \| LAUNCH_ADJACENT` | its own `openFromIntent` (inherited) | `ui/AppViewModel.kt:3592-3602` |

`MainActivity` is `singleTask`; a new intent while running arrives in `onNewIntent` → `openFromIntent`
(`MainActivity.kt:192-195`). On recreation (`savedInstanceState != null`) the intent is not re-read
(`MainActivity.kt:89`). `EXTRA_LOCAL_COPY` is accepted only if its canonical path is inside `filesDir`
(`MainActivity.kt:206`). `EXTRA_OPEN_RECENT` is read (`MainActivity.kt:209`) but nothing in the source
sends it.

### 3.2 Out of the app

All go through `vm.intents` → `startActivity` in `MainActivity` (`MainActivity.kt:105`), wrapped by
`launchSafely` (`ActivityNotFoundException` → toast `main_error_no_app` "No app on this phone can do
that."; `SecurityException` → `main_error_not_allowed` "Android didn't allow that.", `MainActivity.kt:172-180`).

| What | Intent | Source |
|---|---|---|
| Share files | chooser over SEND (one) / SEND_MULTIPLE (several) with `EXTRA_STREAM` FileProvider URIs, the same URIs as `ClipData`, read grant | `ui/AppViewModel.kt:605-627` |
| Open with another app | chooser over VIEW of a FileProvider copy, read grant | `ui/AppViewModel.kt:1032, 2382, 3604-3610` |
| mailto: / tel: links | VIEW at once | `ui/AppViewModel.kt:546, 558` |
| http(s) links | VIEW after the "Open web page" dialog | `ui/AppViewModel.kt:555-572` |
| other link schemes | toast `msg_link_not_followed` "This link goes to a file Artefact can't open from here" | `ui/AppViewModel.kt:560` |
| Translate selection | chooser titled `viewer_translate` "Translate" over `PROCESS_TEXT` (read-only), with `ACTION_TRANSLATE` as an initial intent | `ui/AppViewModel.kt:1207-1222` |
| Share a note as text | chooser over SEND `text/plain` with `EXTRA_TEXT`, `EXTRA_SUBJECT` | `ui/notes/NoteEditor.kt:421-422` |
| App settings (microphone refused) | `ACTION_APPLICATION_DETAILS_SETTINGS` for the package, `NEW_TASK` | `ui/AppViewModel.kt:1153-1160` |
| Print | `PrintManager.print(name, adapter, null)`; the adapter reports a document and copies the file into the destination descriptor | `MainActivity.kt:224-246` |
| Quick Preview Share / Open with / Save a copy | SEND chooser; VIEW chooser; MediaStore Downloads | `preview/QuickPreviewActivity.kt:216-236` |

### 3.3 Activity-result contracts (`MainActivity.kt:61-77, 103-150`)

| Contract | Used for | Result goes to |
|---|---|---|
| `OpenDocument` (`DocumentTypes.PICKABLE`) | Browse / Open file | `vm.open(uri)` / `onFilesPicked(Open)` |
| `OpenMultipleDocuments` | Combine, Create PDF | `onFilesPicked(kind, uris)` |
| `OpenDocument` (`application/pdf`) | Insert pages | `onFilesPicked(Insert)` |
| `OpenDocument` (PKCS #12 types) | import a digital ID | `onFilesPicked(DigitalId)` |
| `CreateDocument("application/pdf")` | Save a copy | `vm.copyTo(uri)` |
| `TakePicture` (FileProvider URI) | Scan page; note photo | `onScanPhoto(ok)`, `onNoteCamera(ok)` |
| `PickVisualMedia(ImageOnly)` | add image; signature image; note photo | `addImage`, `importSignatureImage`, `onNotePhoto` |
| `PickMultipleVisualMedia(ImageOnly)` | photos to PDF | `onPhotosPicked` |
| `GetContent("audio/*")` | import a voice file | `onAudioPicked` |
| `OpenDocumentTree` (starts at `primary:Documents` on external storage) | add a folder to "On this device" | `addLocalFolder` |
| `RequestPermission(RECORD_AUDIO)` | microphone | `onMicPermission` |

`DocumentTypes.PICKABLE` = PDF + Word + Slides + Sheets + text + images + mind maps +
`application/octet-stream`, `text/xml`, `application/xml` (`engine/DocumentTypes.kt:60-63`).

## 4. File access

### 4.1 Model

The engine works on real paths, so every opened document is copied into app storage first and
written back on save (`engine/DocumentFiles.kt:16-21`).

| Place | Path | Use | Source |
|---|---|---|---|
| Working copies | `filesDir/Documents/<sha1(uri)>/<display name>` (written via `.<name>.part` then renamed; keeps the source's modified date) | the file the engine opens | `engine/DocumentFiles.kt:25, 33-54` |
| Share folder | `cacheDir/share/<nanoTime>/<name>` (cleared before each hand-out) | FileProvider copies for share / print / open-with | `engine/DocumentFiles.kt:28, 163-186` |
| Created | `filesDir/Created/<name>.pdf`, made unique with " (n)" | Combine, Create, Scan results before saving | `engine/DocumentFiles.kt:31, 188-195` |
| Camera | `cacheDir/camera/` | Scan photos | `res/xml/file_paths.xml:7` |
| Notes media | `filesDir/notes/media/` | note photos from the camera | `res/xml/file_paths.xml:8` |
| Recent list | `filesDir/recent.json` | Recent files | `ui/AppViewModel.kt:75` |

FileProvider paths: `cache-path share/`, `cache-path camera/`, `files-path notes/media/`
(`res/xml/file_paths.xml:5-9`).

### 4.2 Opening (`ui/AppViewModel.kt:142-283`)

1. `keepAccess(uri)`: take a persistable read+write grant, falling back to read only (content URIs only) (`engine/DocumentFiles.kt:156-161`).
2. Working copy (or the copy Quick Preview already made).
3. By name: `.opml` → mind-map preview (files under 8 MiB); images → photo editor; else engine `open(path, password)`.
4. `writable` = source is null, or `canWrite(source)`: file → `File.canWrite`; content → false if the provider's
   `COLUMN_FLAGS` lacks `FLAG_SUPPORTS_WRITE`; else a persisted write grant or a successful `openFileDescriptor("wa")`
   (`engine/DocumentFiles.kt:135-143`).
5. Errors:

| Error | Result | Message |
|---|---|---|
| `FileNotFoundException` | open the old working copy if one exists, else drop from Recent | `msg_opened_own_copy` "Opened Artefact's copy. To change the original, open it again from the app it's in." / `msg_file_moved` "This file has been moved or deleted." |
| `SecurityException` (a one-visit grant expired) | same, with | `msg_file_access_lost` "Artefact can't open this file any more. Open it again from the app it's in, or with Open file." |
| needs / wrong password | password dialog | — |
| not OPML | toast | `msg_not_opml` "This file isn't a mind map outline (OPML)." |
| engine not started | toast | `msg_engine_not_started` "Artefact couldn't start." |

### 4.3 Saving (`ui/AppViewModel.kt:388-421`)

Engine saves into the working copy (incremental for PDF; office documents by their own engine). Then
content source → `writeBack` (`openOutputStream(uri, "wt")`, truncating, `engine/DocumentFiles.kt:150-154`)
if writable, else `notWrittenBack = true`; file source → copy over the target. On failure the document
becomes read-only and, on close, the read-only dialog offers Save a copy (`ui/AppViewModel.kt:302-318`).
The app saves on `onPause` (`ui/AppViewModel.kt:381-386`).

### 4.4 Cleaning copies

- On close: drop the working copy if the original can be read again (persisted read grant), or always when
  pref `keepCopies` (prefs `app`, default false) is off (`ui/AppViewModel.kt:370-379`, `engine/DocumentFiles.kt:66-87`).
- On every Recent refresh: `pruneCopies` keeps the open document's copy, copies written in the last 10 minutes,
  and (if `keepCopies`) copies of lent files still in Recent; deletes the rest (`engine/DocumentFiles.kt:89-103`, `ui/AppViewModel.kt:122`).
- Quick Preview deletes its copy when closed without Expand, unless `keepCopies` (`preview/QuickPreviewActivity.kt:298-310`).

### 4.5 Shared storage writes

| Function | Where | Notes | Source |
|---|---|---|---|
| `saveToDownloads(file, name, mime = "application/pdf")` | `MediaStore.Downloads`, `RELATIVE_PATH = Download` | inserted `IS_PENDING = 1`, copied, then `IS_PENDING = 0`; deleted on failure; error `files_error_save_downloads` "The file couldn't be saved to Downloads." | `engine/DocumentFiles.kt:197-221` |
| `saveToPictures(file, name, mime)` | `MediaStore.Images`, `Pictures/Artefact` | error `files_error_save_image` "The image couldn't be saved." | `engine/DocumentFiles.kt:223-236` |

### 4.6 "On this device" folders (`engine/LocalFiles.kt`)

- Added with the folder picker; persistable read+write grant (fallback read) (`engine/LocalFiles.kt:41-46`).
- Folders = persisted grants that are tree URIs (`engine/LocalFiles.kt:32-36`); removing releases the grant (`49-53`).
- Scan: breadth-first via `DocumentsContract` children queries, at most 20 000 entries and depth 8, skipping
  hidden names, keeping openable types, de-duplicated by document id; plus the app's own PDFs found in
  `MediaStore.Files` (`engine/LocalFiles.kt:28-30, 63-135`). Sorted newest first.
- Re-checked on every resume; a new grant triggers a rescan (`ui/AppViewModel.kt:3410-3416`).

## 5. Permissions at run time

| Permission | Flow | Source |
|---|---|---|
| `RECORD_AUDIO` | Voice: refuse if cache has < 60 MiB free (`msg_voice_no_storage`); if granted, start; else queue the prompt and ask the activity. Activity: if `shouldShowRequestPermissionRationale` → `vm.micRationale = true` (an in-app explanation with an "open settings" option); else the system prompt. Denied → toast `msg_voice_no_mic` "Voice comments need access to the microphone." | `ui/AppViewModel.kt:1124-1160`, `MainActivity.kt:144-150` |
| Camera | none: the camera app writes to a FileProvider URI | `AndroidManifest.xml:23-25` |
| Storage | none | `AndroidManifest.xml:7-8` |
| Notifications | not requested | — |

Recording uses `AudioRecord` from `MediaRecorder.AudioSource.MIC`, mono 16-bit PCM, with a noise
suppressor when available (`ui/viewer/VoiceRecorder.kt:44-52`); files go to `cacheDir/voice-<nanoTime>.wav`
(`ui/AppViewModel.kt:1162-1163`).

## 6. Services and notifications

### ReadAloudService (`ReadAloudService.kt`)

A foreground media service that keeps the process alive while Read aloud speaks; the speech itself
(Android `TextToSpeech`) stays in the app (`ReadAloudService.kt:19-24`, `ui/viewer/ReadAloud.kt:186`).

| Aspect | Value | Source |
|---|---|---|
| Start / update | `ReadAloudService.show(context, title, playing)` → `startForegroundService` with extras `title`, `playing` | `ReadAloudService.kt:152-156` |
| Stop | `hide(context)` → `stopService` | `ReadAloudService.kt:158-160` |
| Driven by | a snapshot flow on `vm.readAloud` and its `playing`: null → controls cleared and hidden; else controls set and shown | `ui/AppViewModel.kt:737-754` |
| Channel | id `readAloud`, name `common_tool_read_aloud` "Read aloud", `IMPORTANCE_LOW`, no badge | `ReadAloudService.kt:40-41, 136` |
| Notification id | 7 | `ReadAloudService.kt:137` |
| Foreground type | `FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK` | `ReadAloudService.kt:85-89` |
| Media session | tag "Artefact read aloud"; play, pause, next/forward = skip forward, previous/rewind = skip back, stop; metadata title = document title, artist = "Read aloud"; state playing/paused, position unknown, speed 1 | `ReadAloudService.kt:42-53, 72-83` |
| Content | small icon `R.drawable.ic_stat_read_aloud`; title = document title (or "Artefact"); text `service_notification_reading` "Reading aloud" or `service_notification_paused` "Paused"; large icon = launcher; category TRANSPORT; colour `#1683FF`; alert once; no time; ongoing while playing | `ReadAloudService.kt:102-113` |
| Actions | `service_action_back` "Back 15 seconds" (`ic_media_rew`); Pause/Play (`common_pause` / `common_play`); `service_action_forward` "Forward 15 seconds" (`ic_media_ff`); `service_action_stop` "Stop" (`ic_menu_close_clear_cancel`). Compact view shows the first three. MediaStyle with the session token | `ReadAloudService.kt:114-118` |
| Action intents | service intents `com.chethan616.clearpdf.readaloud.PLAY/PAUSE/BACK/FORWARD/STOP`, `FLAG_IMMUTABLE \| FLAG_UPDATE_CURRENT` | `ReadAloudService.kt:94-97, 138-142` |
| Swipe away notification | delete intent = STOP | `ReadAloudService.kt:113` |
| Task removed from Recents | stops reading and the service | `ReadAloudService.kt:122-127` |
| Restart policy | `START_NOT_STICKY` | `ReadAloudService.kt:90` |

No other services or notifications exist (manifest has one service, `AndroidManifest.xml:227-230`).

## 7. Other platform hooks

| Hook | Detail | Source |
|---|---|---|
| Engine loading | `ArtefactApplication.engine`: lazy `Deferred<Result<Engine>>` on `Dispatchers.IO` with a `SupervisorJob`; also allows the phone's font folders (`PhoneFonts.allowFolders`) | `ArtefactApplication.kt:13-24` |
| Memory | `onTrimMemory(level ≥ TRIM_MEMORY_UI_HIDDEN)` → `engine.trimMemory()`; Quick Preview trims its page images | `ArtefactApplication.kt:31-37`, `preview/QuickPreviewActivity.kt:312-315` |
| Page image budget | a quarter of `largeMemoryClass` MB (min heap 64), clamped 32–192 MB | `ui/AppViewModel.kt:104-109` |
| Strings without a Context | `text(id, args)`, `plural(id, count, args)` from the application context | `Strings.kt:7-22` |
| Language | supported tags `en, ar, de, es, fr, it, pt, pt-BR, ru`. API 33+: `LocaleManager.applicationLocales`; below: pref `appLanguage` in prefs `app`, context wrapped in `attachBaseContext`, activity recreated on change. Legacy pref `clearpdf_onboarding/selected_locale` migrated once on 33+. Unknown tags → `en` | `ui/utils/AppLocale.kt:10-82`, `MainActivity.kt:39-41, 88` |
| Keep screen on | `FLAG_KEEP_SCREEN_ON` while reading (pref `keepScreenOn`), released after 30 min idle; checked every 5 s | `MainActivity.kt:151-158` |
| Hardware keyboard | `onKeyDown` → viewer shortcuts (pref `keyboardShortcuts`) | `MainActivity.kt:163-165`, `ui/AppViewModel.kt:629-653` |
| Last touch point | `dispatchTouchEvent` stores raw x/y of each ACTION_DOWN for the document zoom-in origin | `MainActivity.kt:43-50` |
| Glass shader warm-up | one shader compiled per main-looper idle moment on a fresh start | `MainActivity.kt:99-100` |
| Haptics | `Vibrator` composition primitives on API 30+ when supported, else `HapticFeedbackConstants` | `ui/glass/Haptics.kt:52-54, 95-125` |
| Quick Preview window | translucent, in the caller's task; blur behind (API 31+, if cross-window blur enabled) set by the card; leaves when stopped unless it handed off to Share/Open with or the screen just turned off; finishes and removes its task if it is the task root; no system close animation | `preview/QuickPreviewActivity.kt:40-49, 248-296` |
| Multi-window | `DocumentWindowActivity`: a task per document window, own view model, gone from Recents when closed | `AndroidManifest.xml:151-160`, `ui/AppViewModel.kt:3588-3602` |
| Process death | only the in-progress scan is kept (`SavedStateHandle` key `scan`, restored to the Scan screen) | `ui/AppViewModel.kt:65-72, 2234-2268` |

## 8. Which screens use what

| Platform piece | Screens |
|---|---|
| Pickers (open / combine / create / insert / digital ID) | Files, desk dock, Tools, tool screens, viewer, certificate signing |
| Camera (TakePicture) | Scan, note editor |
| Photo Picker | viewer (add image), signature pad, note editor, photos to PDF |
| Folder picker | Files ▸ On this device |
| Microphone | viewer voice comments, desk/notes voice memos |
| Share / Open with / Print | viewer, Files file menu, Quick Preview, note editor (text) |
| MediaStore Downloads / Pictures | tool results, export, photo editor, Quick Preview Save a copy |
| ReadAloudService | viewer Read aloud |
| Widgets | home screen; open notes, Files, Starred in the app |

## 9. Rust port notes

rust-glass's Android glue (`D:\glass\rust-glass\crates\rust-glass\src\android.rs`) runs inside a
`GameActivity` subclass `dev.rustglass.GlassActivity` and offers insets (`android.rs:19-21, 229-236`),
IME text, clipboard, `open_url` (`android.rs:293`), dark bars (`android.rs:298`), haptics
(`android.rs:303-308`, `haptics.rs:14` with the same 12 Feel kinds), `move_to_back` (`android.rs:318`).

MISSING and to be written as a Java/Kotlin layer around `GlassActivity` with JNI calls into Rust:
intent filters and `onNewIntent` delivery; all activity-result pickers; camera capture to a
FileProvider URI; runtime permission prompt + rationale; `PrintManager`; share/open-with choosers;
persistable URI grants, `ContentResolver` copy-in and write-back; MediaStore inserts; the
FileProvider; the foreground media service, media session and notification; app widgets and their
configure activity; per-app locale; keep-screen-on; the second document-window activity; Quick
Preview's translucent activity with blur-behind. The manifest above can be kept almost as is,
pointing the activities at `GlassActivity` subclasses.
