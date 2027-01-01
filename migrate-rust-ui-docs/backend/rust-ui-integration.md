# Rust UI integration: calling the engine from a rust-glass app

Path conventions: `engine/mobile/...`, `engine/crates/...`, `engine/Cargo.toml` are from `D:\clearPDF_V2`.
Kotlin paths start at `android/app/src/main/java/com/chethan616/clearpdf/`. `AndroidManifest.xml` is
`android/app/src/main/AndroidManifest.xml`. rust-glass paths start at `D:\glass\rust-glass\` (written `rust-glass/...`).

Facts are cited. Sections marked **Proposal** are design suggestions for the port, not code that exists.

---

## 1. Today versus a rust-glass app

| | Kotlin app today | rust-glass app |
|---|---|---|
| UI language | Kotlin / Compose | Rust (immediate mode) |
| Process entry | `MainActivity` (Compose) | `GlassActivity` (extends GameActivity) loads the native library and calls `android_main` on its own thread (`rust-glass/examples/showcase-android/src/lib.rs:1-6`, `rust-glass/crates/rust-glass/src/android.rs:1-7`) |
| Engine boundary | UniFFI-generated Kotlin over **JNA** (`android/app/build.gradle.kts:386`, generated `artefact.kt:799`) | a normal Rust function call: no FFI, no JSON for typed calls |
| Engine object | `Engine` holding one `MobileSession` (`engine/Engine.kt:22`) | the same `MobileSession` (or the crates under it) as a Rust value |
| Library | `libartefact.so` built by cargo-ndk from Gradle (`android/app/build.gradle.kts:71-106`) | one `.so` containing the UI and the engine, built by cargo-ndk (rust-glass builds its showcase with `cargo ndk ... -P 26`, `rust-glass/examples/showcase-android/build.sh:28-29`) |

`artefact-mobile` already builds as an rlib too: `crate-type = ["cdylib", "lib"]` (`engine/mobile/Cargo.toml`, `[lib]`),
and its public items are plain Rust (`pub struct MobileSession`, `pub fn ...`, `engine/mobile/src/lib.rs:468-1090`).
So a rust-glass crate can add `artefact-mobile = { path = ".../engine/mobile" }` and call it directly.

---

## 2. Three ways to reach the engine from Rust

### 2.1 Use `artefact-mobile` as a library (closest to the Kotlin app)

- `let session = artefact::MobileSession::new();` returns `Arc<MobileSession>` (`engine/mobile/src/lib.rs:586-598`).
  The library name is `artefact` (`engine/mobile/Cargo.toml` `[lib] name`).
- Every method takes `&self` and locks internally (`engine/mobile/src/lib.rs:470-479`), so the `Arc` can be cloned
  into worker threads.
- Return types are the same records the Kotlin app uses (`DocumentInfo`, `RenderedImage`, `CommentInfo`, ...;
  [engine-api.md](engine-api.md) section 4), as Rust structs with public fields.
- Errors are `artefact::MobileError` (`engine/mobile/src/lib.rs:46-67`); match on `NeedsPassword` / `WrongPassword`
  exactly as `ui/AppViewModel.kt:280-285` does.
- Tools: `execute(name, args_json: String) -> Result<String>` (`engine/mobile/src/lib.rs:711-718`). The private
  `call` that takes a `serde_json::Value` is not exported (`lib.rs:491`), so from outside the crate tool arguments
  are a JSON string, and the result is a JSON string to parse. The Kotlin `Engine.tool` wrapper behaviour (non-object
  result wrapped as `{"result": ...}`) is at `engine/Engine.kt:40-43`.
- Top-level functions: `file_thumbnail`, `digital_id_info`, `allow_font_dirs`, `engine_version`, `init_logging`
  (`engine/mobile/src/lib.rs:179-270`). `PhotoEditor` (`engine/mobile/src/photo.rs:22-96`).
- The UniFFI macros stay in the code (`uniffi::setup_scaffolding!()`, `#[uniffi::export]`, `engine/mobile/src/lib.rs:26`,
  `179`, `584`). `uniffi` is a required dependency (`engine/mobile/Cargo.toml`). In a Rust-only app they only add
  unused exported C symbols. **Proposal:** gate them behind a cargo feature if binary size matters.

### 2.2 Use the automation crate directly

`pdfcraft_automation::Automation::call(&mut self, name, &Value) -> Result<Vec<Content>, ToolError>`
(`engine/crates/automation/src/lib.rs:203-230`) takes `serde_json::Value` without string round trips. The caller then
owns locking (the `Automation` is `&mut`), renderer caches and the text-layer cache that `MobileSession` adds
(`engine/mobile/src/lib.rs:455-569`), and loses office documents (`engine/mobile/src/office.rs`). This is more work
for little gain.

### 2.3 Use the engine façade

`pdfcraft-engine` "is the façade every frontend talks to" (`engine/crates/engine/src/lib.rs:1-4`). Same trade-off as
2.2, one level lower.

**Proposal:** use 2.1, and add typed Rust wrappers for the 45 tools the app runs ([engine-api.md](engine-api.md) section 5)
so the UI never builds JSON by hand.

---

## 3. Build and workspace

| Topic | Fact | Consequence |
|---|---|---|
| `[patch]` tables | The engine patches `hayro*`, `lopdf`, `vello_cpu`, `vello_common`, `krilla`, `wordcraft-fonts`, `gridcraft-pdf`, `deckcraft-fonts`, `deckcraft-text` at its workspace root (`engine/Cargo.toml:145-171`) | Cargo applies `[patch]` only from the root manifest. A rust-glass app crate must either be a member of the `engine/` workspace (`engine/Cargo.toml:3` members list) or copy those `[patch]` tables (with paths fixed) into its own workspace root. Without them the engine builds against unpatched crates |
| Lock file | Bindings and library share `engine/Cargo.lock`; builds use `--locked` (`android/app/build.gradle.kts:99`, `124`) | A new root workspace makes a new lock file; versions may move |
| Toolchain | Engine pins Rust `1.99.0` (`engine/rust-toolchain.toml`), `rust-version = "1.95"` (`engine/Cargo.toml:9`). rust-glass `rust-version = "1.90"` (`rust-glass/Cargo.toml`, `[workspace.package]`) | Build both with 1.99.0. Both use edition 2024 |
| Lints | Engine workspace sets `unsafe_code = "forbid"` (`engine/Cargo.toml`, `[workspace.lints.rust]`); `artefact-mobile` opts in (`[lints] workspace = true`) | rust-glass needs `unsafe` for its JNI glue (`rust-glass/crates/rust-glass/src/android.rs:31-50`, `249-283`) and the app's `android_main` is `#[unsafe(no_mangle)]` (`rust-glass/examples/showcase-android/src/lib.rs:4-6`). Keep the UI crates from opting into the engine's workspace lints |
| Android API level | App `minSdk = 29`, cargo-ndk `--platform 29` (`android/app/build.gradle.kts:16`, `99`); rust-glass showcase `-P 26` (`build.sh:29`) | Build the combined library with `--platform 29` |
| ABIs | App default `arm64-v8a,x86_64` (`android/app/build.gradle.kts:14-15`); showcase default `arm64-v8a` (`build.sh:27`) | |
| Graphics | rust-glass uses wgpu 30 (Vulkan + GLES on Android) and winit 0.30 with `android-game-activity` (`rust-glass/crates/rust-glass/Cargo.toml`) | The engine renders on the CPU (hayro + vello_cpu, `engine/crates/render`); its pixels are uploaded as images (section 5) |
| Duplicate dependencies | Both trees pull large crates (fonts, images, serde). Unclear whether versions clash; not built here | Check with `cargo tree -d` after joining the workspaces |
| Release profile | Engine: `lto = "thin"`, `codegen-units = 1` (`engine/Cargo.toml:142-144`). rust-glass: `lto = "thin"`, `codegen-units = 4` (`rust-glass/Cargo.toml`) | Only the root profile applies |
| Reproducible build flags | `--remap-path-prefix` for the engine and cargo home (`android/app/build.gradle.kts:84-96`) | Keep in the new build script if F-Droid reproducibility matters |
| Logging | Engine `init_logging` uses `android_logger::init_once` with tag `PdfCraft` (`engine/mobile/src/lib.rs:266-270`); rust-glass `run` calls `android_logger::init_once` with tag `rust-glass` (`rust-glass/crates/rust-glass/src/app.rs:298-306`) | `init_once` keeps the first call's config, so engine logs will carry whichever tag was set first |

---

## 4. Threading

### 4.1 What the engine allows
- "every method may be called from any thread, and the ones that render block" (`engine/mobile/src/lib.rs:10-13`).
- Tools serialize on the `Automation` mutex (`lib.rs:491-494`). Renders take that lock only briefly and run in
  parallel (`lib.rs:685-702`). Text extraction serializes on the `texts` mutex (`lib.rs:546-568`).

### 4.2 What the Kotlin app does (to copy)
| Pool | Kotlin | Use |
|---|---|---|
| commands | `Dispatchers.IO.limitedParallelism(1)` (`engine/Engine.kt:24`) | all tools and most typed calls, in issue order |
| renders | `Dispatchers.Default.limitedParallelism(2)` (`engine/Engine.kt:27`) | viewer pages and tiles (`ui/viewer/PageImages.kt:121-122`) |
| thumbnails | `Dispatchers.Default.limitedParallelism(1)` (`engine/Engine.kt:30`) | grids, snippets, search (`ui/viewer/Search.kt:67`) |

### 4.3 In rust-glass
- The UI runs a frame loop on the `android_main` thread (`rust-glass/crates/rust-glass/src/app.rs:286-306`). An engine
  call there would stall frames: renders and saves take long (`engine/Engine.kt:17-21`).
- rust-glass gives a cross-thread wake-up: `Context::waker() -> Option<Waker>` (`rust-glass/crates/rust-glass/src/context.rs:765-769`),
  and `Waker::wake()` "Asks the window for a new frame. Safe to call from any thread." (`context.rs:279-288`).
- **Proposal** (an `EngineHost` in the app):
  1. One `Arc<MobileSession>`.
  2. Three worker groups like the Kotlin pools: a 1-thread serial queue for tools and typed calls, a 2-thread render
     pool, a 1-thread thumbnail queue.
  3. Jobs are closures `FnOnce(&MobileSession) -> Msg`; results go to the UI over an `std::sync::mpsc` channel,
     followed by `waker.wake()`.
  4. Each frame the UI drains the channel and updates its state (the Rust equivalent of `ui/AppViewModel.kt`).
  5. A render queue like `PageImages` (`ui/viewer/PageImages.kt:35-200`): the view posts its wanted list each frame,
     most wanted first; workers skip keys no longer wanted; LRU by bytes; one fallback whole-page image per page while
     a newer generation renders; failed keys are not retried.
  6. Cancellation: the engine has no cancel call. The Kotlin search stops between pages (`ui/viewer/Search.kt:63-65`);
     do the same (check a flag between per-page calls).

---

## 5. Pixels and memory

| Topic | Fact |
|---|---|
| Engine pixels | `RenderedImage { width, height, rgba: Vec<u8> }`, premultiplied RGBA8, row-major (`engine/mobile/src/lib.rs:157-163`) |
| rust-glass upload | `Context::add_image(width, height, rgba: Vec<u8>) -> ImageId` (RGBA, 8 bits per channel, with mipmaps), `add_dynamic_image` (no CPU mipmaps), `update_image`, `remove_image` (`rust-glass/crates/rust-glass/src/context.rs:1724-1775`); drawn with `Ui::image` (`rust-glass/crates/rust-glass/src/widgets/image.rs:39`) or `Painter::image` (`rust-glass/crates/rust-glass/src/paint.rs:595`) |
| Copies | Kotlin copies twice after the FFI: into a `ByteArray`, then into a `Bitmap` (`engine/Engine.kt:91-95`). In Rust the `Vec<u8>` can be moved straight into `add_image` |
| Alpha | Unclear whether `add_image` expects straight or premultiplied alpha: rust-glass's `Color` is not premultiplied (`rust-glass/crates/rust-glass/src/color.rs:3`) while its GPU blending is premultiplied (`rust-glass/crates/rust-glass/src/gpu/mod.rs:1026`). Pages can have transparency (the Kotlin JPEG export flattens on white, `ui/AppViewModel.kt:2535-2540`). Check before relying on either |
| Budget | Kotlin keeps page images within heap MB / 4, clamped 32..192 MB (`ui/AppViewModel.kt:104-108`); tiles are 512 px (`ui/viewer/ViewerState.kt:359`) |
| Low memory | Kotlin calls `releaseMemory()` on `TRIM_MEMORY_UI_HIDDEN` (`ArtefactApplication.kt:31-37`). rust-glass's winit handler implements `resumed` and `suspended` (`rust-glass/crates/rust-glass/src/app.rs:796`, `829`) but no memory-warning hook was found. **Proposal:** call `release_memory()` on `suspended` or add a trim callback through the activity |

---

## 6. Files: the engine needs real paths

- The engine reads and writes absolute file paths only (`engine/mobile/src/lib.rs:609-611`, `819-821`, `833-835`).
- On Android, documents arrive as `content://` URIs. The Kotlin app copies each into `filesDir/Documents/<sha>/name`,
  opens the copy, and writes it back with `ContentResolver.openOutputStream(uri, "wt")` on save
  (`engine/DocumentFiles.kt:33-54`, `150-154`; save flow `ui/AppViewModel.kt:393-422`).
- Rust has no `ContentResolver`. All of `DocumentFiles` (working copies, write-back, persisted grants, MediaStore
  Downloads/Pictures, FileProvider sharing) needs Java/Kotlin code reached over JNI, or a JNI port.
- rust-glass already has a JNI path to its activity: `call_activity(app, name, Option<&str>) -> Option<String>` calls a
  `String name(String)` method on the activity (`rust-glass/crates/rust-glass/src/android.rs:249-283`), with
  `call_activity_ints` for int arguments (`android.rs:365-380`), and Java calls back into Rust through
  `#[no_mangle] extern "system" fn Java_dev_rustglass_GlassActivity_*` (`android.rs:31-50`). It is crate-private
  (`pub(crate)`).
- **Proposal:** an `ArtefactActivity extends GlassActivity` with small methods (`pickDocument`, `workingCopy(uri)`,
  `writeBack(path, uri)`, `share(paths, mime)`, `saveToDownloads(path, name, mime)`, ...) that reuse the existing
  `DocumentFiles` / `LocalFiles` logic, results returned through native callbacks plus a wake-up. rust-glass would need
  to expose a public way to call activity methods and receive callbacks (today `call_activity` is private).
- Pure-Rust replacements exist for some pieces:
  - Recent list, bookmarks, digital ID index: plain JSON files (`engine/RecentFiles.kt`, `engine/UserBookmarks.kt`,
    `engine/DigitalIds.kt`) can be rewritten in Rust with `serde_json`, same keys and folders
    ([kotlin-bridge.md](kotlin-bridge.md) sections 4, 7, 8).
  - App folders: `AndroidApp::internal_data_path()` / `external_data_path()` (used in
    `rust-glass/examples/showcase-android/src/lib.rs:12`).
  - OCR models: today copied from APK assets to `filesDir/models`, then `PDFCRAFT_MODELS` is set
    (`engine/Engine.kt:51-64`). In Rust: read the assets through android-activity's asset manager (unclear whether
    rust-glass exposes it; not found in `rust-glass/crates/rust-glass/src/android.rs`), copy, then `std::env::set_var`
    (an `unsafe` call in edition 2024, as the showcase does at `rust-glass/examples/showcase-android/src/lib.rs:15-16`)
    before the first OCR tool.
  - Font folders: `allow_font_dirs` is already a Rust call (`engine/mobile/src/lib.rs:253-257`); the folder list is in
    `engine/PhoneFonts.kt:30`.

---

## 7. What stays Kotlin/Java (or needs JNI) and what the engine does in each

See [android-platform.md](android-platform.md) for the manifest, intents and services in full.

| Feature | Kotlin today | Android API | Engine part | rust-glass today |
|---|---|---|---|---|
| Open file picker | `MainActivity.kt:62`, `65-66`; types `DocumentTypes.PICKABLE` (`MainActivity.kt:95`, `117-118`) | `ActivityResultContracts.OpenDocument` / `OpenMultipleDocuments` (SAF) | `open(path)` on the working copy | none |
| Save a copy | `MainActivity.kt:68`, `109`; `ui/AppViewModel.kt:694-727` | `CreateDocument("application/pdf")` | `doc_save` first, then copy bytes | none |
| Folder access ("On this device") | `MainActivity.kt:73`; `engine/LocalFiles.kt:33-135` | `OpenDocumentTree`, persisted tree grants, `DocumentsContract` queries, MediaStore | none (list only) | none |
| Working copies, write-back | `engine/DocumentFiles.kt:33-161` | `ContentResolver`, persisted URI permissions | reads/writes the copy | none |
| Save to Downloads / Pictures | `engine/DocumentFiles.kt:197-236` | MediaStore inserts (`IS_PENDING`) | produces the file (`doc_optimize`, `doc_combine`, `page_extract`, `exportOffice`, ...) | none |
| Share | `ui/AppViewModel.kt:593-631`; `engine/DocumentFiles.kt:163-186`; provider `AndroidManifest.xml:233-241` | `FileProvider`, `ACTION_SEND(_MULTIPLE)`, chooser | saves first | none |
| Open with / shared to the app | intent filters `AndroidManifest.xml:97-139` (SEND), `165-223` (VIEW, Quick Preview); `MainActivity.onNewIntent` `MainActivity.kt:192-202` | `Intent` data / `EXTRA_STREAM` | opens the copy | GameActivity receives the intent; reading it needs JNI |
| Quick Preview window | `preview/QuickPreviewActivity.kt` (own activity, own `PageImages` of 48 MB at `:176`) | separate activity | `open`, `renderPage`, `doc_close` tool | a second activity would need its own native entry |
| Open in new window | `DocumentWindowActivity.kt` (a `MainActivity` subclass) | multi-window, new task | same session per process | unclear |
| Print | `MainActivity.kt:224-240`; `ui/AppViewModel.kt:656-677` | `PrintManager`, `PrintDocumentAdapter` | office → `exportOffice("pdf")`; encrypted PDF → `doc_open` + `doc_unprotect` + `doc_save` copy | none |
| Links | `ui/AppViewModel.kt:526-572` | `ACTION_VIEW` | `links()` | `open_url` (`rust-glass/crates/rust-glass/src/android.rs:293-295`) |
| Clipboard | `ui/AppViewModel.kt:1194-1199`, `1225-1239` | `ClipboardManager` | `text_of` | `copy` / `paste` (`android.rs:285-291`) |
| Translate selection | `ui/AppViewModel.kt:1207-1223` | `ACTION_PROCESS_TEXT`, `ACTION_TRANSLATE` | `text_of` | the text toolbar lists PROCESS_TEXT apps for text fields (`rust-glass/examples/showcase-android/android/src/main/AndroidManifest.xml` `<queries>`); not for page text |
| Read aloud voice | `ui/viewer/ReadAloud.kt:186-200`, `292` | `TextToSpeech`, `UtteranceProgressListener` | `reading_blocks`, `text_rects`, `page_plain_text`, `word_at` | none |
| Read aloud notification | `ReadAloudService.kt:25-118`; `AndroidManifest.xml:227-230` | foreground service `mediaPlayback`, `MediaSession`, `Notification.MediaStyle` | none | none |
| Scan camera | `MainActivity.kt:69`; `ui/AppViewModel.kt:2618-2681` | `TakePicture` (camera app; no CAMERA permission, see android-platform.md) | `photo_find_document`, `doc_create`, `page_enhance_camera`, `ocr_recognize`, `doc_save` | none |
| Image pickers | `MainActivity.kt:70-72`, `75` | `PickVisualMedia`, `PickMultipleVisualMedia` | `page_add_image`, `doc_create_multiple` | none |
| Voice comments | `ui/viewer/VoiceRecorder.kt` (`AudioRecord`, `NoiseSuppressor`, WAV header; `MediaPlayer`); permission `MainActivity.kt:74`, `147-148` | `AudioRecord`, `MediaPlayer`, `RECORD_AUDIO` | `comment_add type=sound`, `save_sound` | none |
| Audio file pick | `MainActivity.kt:76` | `GetContent` | none | none |
| Home-screen widgets | `widget/ArtefactWidgets.kt:418` (`TodoWidget`), `691` (`NoteWidget`), `801` (`RecentWidget`), `809` (`StarredWidget`); `widget/ComposeSnapshot.kt`; receivers `AndroidManifest.xml:52-95`; `widget/WidgetPickActivity.kt` | `AppWidgetProvider`, `RemoteViews` bitmaps | indirect: Recent/Starred pictures come from the live view model's rows (`widget/ArtefactWidgets.kt:309-310`) and `Thumbnails` → `file_thumbnail` | none. rust-glass has a GPU `Headless` host that renders pixels back (`rust-glass/crates/rust-glass/src/headless.rs:1-20`); whether it can run inside an `AppWidgetProvider` broadcast is unclear |
| Phone fonts for typed text | `engine/PhoneFonts.kt:46-84` | `TextRunShaper` (API 31+), `SystemFonts`, `Paint.hasGlyph` | the `fonts` argument of `comment_add` (textbox) and `page_add_text` | rust-glass loads the system fonts into a `cosmic_text` font database (`android.rs:241`); a Rust lookup of faces per code point could replace the Java shaper (Proposal) |
| Locale | `engine/Engine.kt:70` (`Locale.getDefault().toLanguageTag()`) | `java.util.Locale` | `set_locale` | unclear (not found in rust-glass's Android glue) |
| Picture thumbnails | `engine/LocalFiles.kt:187-208` | `BitmapFactory`, `ExifInterface` | none (PDF/Office thumbnails use `file_thumbnail`) | none; `lightcraft-codecs` decodes pictures in Rust (`engine/mobile/src/photo.rs:35-53`) |
| Mind map thumbnails | `engine/LocalFiles.kt:164-185` (draws with `ui/notes`) | `Canvas` | none | must be redrawn with the ported mind-map code |
| Haptics, dark bars, insets, IME | various | Vibrator, window insets | none | provided (`android.rs:298-335`, `444-572`) |

---

## 8. Checklist for a first engine-backed rust-glass screen (Proposal)

1. Add the app crate to the `engine/` workspace (or copy its `[patch]` tables); build with Rust 1.99.0 and `--platform 29`.
2. At start-up, on a worker thread: `init_logging()`, `MobileSession::new()`, `set_locale(tag)`, `allow_font_dirs(...)`
   (`engine/Engine.kt:67-71`, `engine/PhoneFonts.kt:29-32`).
3. Get a file path (first test: a file already inside the app's data folder, no SAF needed), call `open(path, None)`;
   on `NeedsPassword` show the password dialog and retry with `Some(password)`.
4. Lay pages out from `DocumentInfo.pages` (points); request `render_page(doc, page, scale, None)` on the render pool;
   upload with `add_image`; key the cache on `(page, generation, level, tile)` (`ui/viewer/PageImages.kt:19-24`).
5. After any tool, call `document(doc)` and compare `generation`; on change re-read `widgets`, `comments`, `links`
   (`ui/AppViewModel.kt:424-438`).
6. On close: save if `dirty` (`doc_save`, or `save_office` for Word/sheets), write back, then `close(doc, true)`
   (`ui/AppViewModel.kt:302-380`).
