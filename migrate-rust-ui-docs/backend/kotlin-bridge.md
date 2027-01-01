# Kotlin bridge: the `engine/*.kt` files

Paths start at `android/app/src/main/java/com/chethan616/clearpdf/` unless they begin with `engine/mobile/` or
`engine/crates/` (Rust, from the repository root). The Kotlin `engine/` package has eight files. Only `Engine.kt`,
`LocalFiles.kt` (the `Thumbnails` class), `DigitalIds.kt` (type import) and `PhoneFonts.kt` touch the Rust library.
The others are plain Android storage helpers that sit next to it.

| File | Lines | Role | Talks to Rust? |
|---|---|---|---|
| `engine/Engine.kt` | 103 | Wraps the one `MobileSession`; thread pools; JSON tools; bitmaps; error text | yes |
| `engine/DocumentFiles.kt` | 268 | Working copies of `content://` documents, write-back, share, Downloads, Pictures | no |
| `engine/DocumentTypes.kt` | 145 | MIME types, extensions, kinds, titles | no |
| `engine/DigitalIds.kt` | 119 | Stored digital IDs and trusted signer certificates | type only (`DigitalIdInfo`) |
| `engine/LocalFiles.kt` | 274 | "On this device" folder scan; file thumbnails | yes (`fileThumbnail`) |
| `engine/PhoneFonts.kt` | 85 | Font folders for the engine; phone fonts for a piece of text | yes (`allowFontDirs`) |
| `engine/RecentFiles.kt` | 120 | Recent list in `recent.json` | no |
| `engine/UserBookmarks.kt` | 94 | The reader's own bookmarks in `bookmarks.json` | no |

The generated bindings (`com.chethan616.clearpdf.core`, file `artefact.kt`) are not in source control; Gradle writes
them at build time (see [engine-overview.md](engine-overview.md) section 5).

---

## 1. `engine/Engine.kt`

### 1.1 Class `Engine` (`engine/Engine.kt:17-88`)

- Private constructor taking `val session: MobileSession` (`:22`). Made only by `Engine.open()` (`:67-71`).
- Doc comment: "Never call the session from the main thread: tools are quick, renders and saves are not." (`:17-21`).

| Member | Exact definition | Line |
|---|---|---|
| `commands: CoroutineDispatcher` | `Dispatchers.IO.limitedParallelism(1)`. "Tools run one at a time, in the order the UI issued them." | `:23-24` |
| `renders: CoroutineDispatcher` | `Dispatchers.Default.limitedParallelism(2)`. Page renders (pages and tiles) | `:26-27` |
| `thumbnails: CoroutineDispatcher` | `Dispatchers.Default.limitedParallelism(1)`. Page grids, recent files | `:29-30` |
| `suspend fun <T> command(block: MobileSession.() -> T): T` | `withContext(commands) { session.block() }` | `:32-33` |
| `suspend fun tool(name: String, args: Map<String, Any?> = emptyMap()): JSONObject` | inside `command`: `execute(name, toJson(args).toString())`; if the result (trimmed at the start) begins with `{` → `JSONObject(out)`, else `JSONObject().put("result", out)`. Throws `MobileException` with a user message on refusal | `:35-43` |
| `fun trimMemory()` | `session.releaseMemory()` | `:45` |
| `fun prepareOcrModels(context): Boolean` | see 1.2 | `:47-64` |

Companion:

| Member | What | Line |
|---|---|---|
| `fun open(): Engine` | `initLogging()`, then `Engine(MobileSession().apply { setLocale(Locale.getDefault().toLanguageTag()) })` | `:67-71` |
| `fun toJson(value: Any?): Any` | `null` → `JSONObject.NULL`; `Map` → `JSONObject`, **skipping null values**; `Iterable` / `Array` → `JSONArray` (recursive); `IntArray`, `DoubleArray` → arrays; `FloatArray` → array of doubles; `Float` → `Double`; `UInt`, `ULong` → `Long`; else as is | `:73-86` |

Because `toJson` drops null map values, callers pass optional arguments as `null` to leave them out (for example
`"fonts" to fonts.takeIf { it.isNotEmpty() }` at `ui/AppViewModel.kt:1105`, `"author" to author` where
`author` is null when blank at `ui/AppViewModel.kt:1051`, used at `1104`).

### 1.2 `prepareOcrModels` (`engine/Engine.kt:47-64`)

1. Lists `assets/models`. If no name ends in `.rten`, returns `false` (no models in this build) (`:52-53`).
2. Makes `filesDir/models` (`:54`).
3. For each asset: skips it if the target exists with length > 0; else copies to `<name>.part` then renames (`:55-61`).
4. `Os.setenv("PDFCRAFT_MODELS", dir.absolutePath, true)` (`:62`); the OCR crate looks there first
   (`engine/crates/ocr/src/lib.rs:57-66`).
5. Returns `true`. Blocking; callers run it on `Dispatchers.IO` (`ui/AppViewModel.kt:1275`, `2724`).

### 1.3 Extensions

| Function | What | Line |
|---|---|---|
| `RenderedImage.toBitmap(): Bitmap` | `Bitmap.createBitmap(max(1,w), max(1,h), ARGB_8888)`; copies `rgba` with `copyPixelsFromBuffer(ByteBuffer.wrap(rgba))` only if `rgba.size >= bitmap.byteCount` (else the bitmap stays empty) | `:90-95` |
| `val Throwable.userMessage: String` | `NeedsPassword` → `files_error_needs_password` "This document is protected by a password."; `WrongPassword` → `common_wrong_password` "The password is incorrect."; else the message if not blank; else `files_error_generic` "Something went wrong." | `:97-103` |

### 1.4 Who holds the `Engine`

- `ArtefactApplication.engine: Deferred<Result<Engine>>`, lazy, started on `Dispatchers.IO` with a `SupervisorJob`
  (`ArtefactApplication.kt:14-24`). Also calls `PhoneFonts.allowFolders` (`:21`).
- `ArtefactApplication.onTrimMemory`: when `level >= TRIM_MEMORY_UI_HIDDEN` and the engine is ready, `trimMemory()` (`:31-37`).
- `AppViewModel.engine` (Compose state) set once it resolves; `engineProblem` holds the error text otherwise
  (`ui/AppViewModel.kt:77-80`, `3870`).
- `QuickPreviewActivity` awaits the same deferred (`preview/QuickPreviewActivity.kt:165-169`), so both activities share
  one session and one set of thread pools.

---

## 2. `engine/DocumentFiles.kt`

Doc comment: the engine reads and writes real paths, so a `content://` document is copied into the app's files first,
and saving writes the result back to that URI when allowed (`:16-20`). One instance per `AppViewModel`
(`ui/AppViewModel.kt:74`) and per `QuickPreviewActivity` (`preview/QuickPreviewActivity.kt:52`).

### 2.1 Folders

| Name | Path | Line |
|---|---|---|
| `workDir` (private) | `filesDir/Documents`, one sub-folder per source, named by `sha(uri)` | `:24-25` |
| `shareDir` (private) | `cacheDir/share` | `:27-28` |
| `createdDir` | `filesDir/Created` | `:30-31` |

`sha(s)`: SHA-256 of the string, first 12 bytes as hex (24 chars) (`:265-266`).

### 2.2 Methods

| Method | Behaviour | Line | Callers |
|---|---|---|---|
| `workingCopy(uri): File` | A `file:` URI already under `filesDir` is used as is. Else copies the stream to `workDir/<sha>/.<name>.part`, renames to `<name>` (copy+delete if rename fails), and sets the copy's mtime to the source's `lastModified` | `:33-54` | `ui/AppViewModel.kt:161`, `3541`; `preview/QuickPreviewActivity.kt:109`, `153`, `172` |
| `lastModified(uri): Long?` | `file:` → `File.lastModified()`; else `COLUMN_LAST_MODIFIED`, else `MediaStore DATE_MODIFIED × 1000`; only values > 0 | `:56-64` | `:52` |
| `dropCopyIfReachable(uri)` | Deletes the copy only if the app holds a persisted read grant for `uri` | `:66-75` | `ui/AppViewModel.kt:377` |
| `dropCopy(uri)` | Deletes the copy whatever the access (not for files inside `filesDir`) | `:77-81` | `ui/AppViewModel.kt:377` |
| `dropCopy(copy: File)` | Deletes a copy's folder if it is directly under `workDir` | `:83-87` | `preview/QuickPreviewActivity.kt:307` |
| `pruneCopies(recent, open, keepLent = true)` | Keeps: copies of Recent items the app can't read again (when `keepLent`), the open document's copy, and any folder modified in the last 10 minutes. Deletes the rest | `:89-103` | `ui/AppViewModel.kt:122` |
| `existingCopy(uri): File?` | The first non-hidden file in `workDir/<sha>` | `:105-107` | `ui/AppViewModel.kt:168`, `182`, `3423` |
| `displayName(uri): String` | `OpenableColumns.DISPLAY_NAME`, else the last path segment, else `"Document.pdf"`, through `safeName` | `:109-117` | `preview/QuickPreviewActivity.kt:173`, `ui/AppViewModel.kt:2055` |
| `displayNameRaw(uri): String` | Same, any extension; replaces `\ / : * ? " < > |` and control chars with `_`; default `"File"` | `:119-125` | `preview/QuickPreviewActivity.kt:148`, `ui/AppViewModel.kt:2321`, `2352`, `2574` |
| `size(uri): Long?` | `file:` length, else `OpenableColumns.SIZE` | `:127-133` | many (`ui/AppViewModel.kt:365`, `2378`, ...) |
| `canWrite(uri): Boolean` | `file:` → `canWrite()`. A document URI whose `COLUMN_FLAGS` lacks `FLAG_SUPPORTS_WRITE` → false. Else a persisted write grant, or opening with mode `"wa"` succeeds | `:135-143` | `ui/AppViewModel.kt:256` |
| `writeBack(file, uri)` | `openOutputStream(uri, "wt")` and copy; error `files_error_write` "The file couldn't be written." | `:150-154` | `ui/AppViewModel.kt:408`, `718`, `3678` |
| `keepAccess(uri)` | `takePersistableUriPermission` read+write, falling back to read only | `:156-161` | `ui/AppViewModel.kt:159` |
| `shareable(file, name = file.name): Uri` | `shareableAll(listOf(file to safeName(name))).first()` | `:163-164` | `ui/AppViewModel.kt:599`, `1030`, `3577`, `3607`; `preview/QuickPreviewActivity.kt:218`, `225` |
| `shareableAll(files): List<Uri>` | Clears `shareDir`, makes `shareDir/<nanoTime>/`, copies each file under its cleaned name, returns `FileProvider` URIs with authority `<package>.files`. On `IOException`: deletes the folder and throws `files_error_share_no_space` ("Not enough free storage to share. Free up some space and try again.") when free space < total + 1 MB, else `files_error_share` ("The file couldn't be shared.") | `:166-186` | `ui/AppViewModel.kt:2550`, `3556` |
| `newCreated(name): File` | `createdDir/<base>.pdf`, then `<base> (1).pdf`, ... until free | `:188-195` | no caller outside `engine/DocumentFiles.kt` (grep for `newCreated` and `createdDir`) |
| `saveToDownloads(file, name, mime = "application/pdf"): Uri` | MediaStore insert into `Downloads` with `IS_PENDING = 1`, copy, set `IS_PENDING = 0`; on error deletes the row and rethrows. Error text `files_error_save_downloads` "The file couldn't be saved to Downloads." | `:197-221` | `ui/AppViewModel.kt:2377`, `2575`, `2600`, `2746`, `2902`, `3114`, `3153`, `3658`; `preview/QuickPreviewActivity.kt:233` |
| `saveToPictures(file, name, mime): Uri` | MediaStore insert into `Pictures/Artefact` (the doc comment says "Pictures/ClearPDF"; the code says `Artefact`). Error `files_error_save_image` "The image couldn't be saved." | `:223-236` | `ui/AppViewModel.kt:2558` |
| `displayLocation(uri): String` | `file:` → parent path with `/storage/emulated/0` replaced by "Internal storage"; authority containing `downloads` → "Downloads"; `externalstorage` → "Internal storage" + `/<folder>`; `media` → "Media"; else the provider app's label, else "Another app" | `:238-250` | `ui/AppViewModel.kt:3481` |

Companion:

| Member | What | Line |
|---|---|---|
| `KEEP_COPIES = "keepCopies"` | key in prefs `"app"`: keep copies of lent files for Recent; off by default (#149) | `:253-254` |
| `safeName(name)` | replaces forbidden chars with `_`, trims, strips leading dots, default `"Document"`; adds `.pdf` unless it already ends in `.pdf` or `DocumentTypes.keepsExtension` | `:256-263` |

---

## 3. `engine/DocumentTypes.kt`

`object DocumentTypes` (`:9`). Lists for pickers and file lists; the engine itself tells files apart by their bytes
(`:3-8`, `engine/mobile/src/office.rs:86-168`).

### 3.1 MIME lists

| Name | Values | Line |
|---|---|---|
| `PDF` | `application/pdf` | `:10` |
| `WORD` | docx, dotx (wordprocessingml template), docm (`macroEnabled.12`), `application/msword`, `application/vnd.oasis.opendocument.text`, `application/rtf`, `text/rtf` | `:13-21` |
| `SLIDES` | pptx, ppsx (slideshow), potx (template), pptm, `application/vnd.ms-powerpoint` | `:24-31` |
| `SHEETS` | xlsx, xltx, xlsm, xlsb, `application/vnd.ms-excel`, ods, `text/csv`, `text/comma-separated-values`, `text/tab-separated-values` | `:34-44` |
| `TEXT` | `text/plain`, `text/markdown`, `text/x-markdown` | `:47` |
| `IMAGES` | `image/jpeg`, `image/png` | `:50` |
| `MIND_MAPS` | `text/x-opml`, `application/x-opml` | `:53` |
| `OPENABLE` | all of the above | `:63` |
| `PICKABLE` | `OPENABLE` + `application/octet-stream`, `text/xml`, `application/xml` (Android types unknown .opml that way) | `:55-60` |

### 3.2 Extensions (`:65-70`)

| Kind | Extensions |
|---|---|
| Word | docx docm dotx dotm doc dot odt ott rtf |
| Slides | pptx pptm ppsx ppsm potx potm ppt pps pot |
| Sheets | xlsx xlsm xltx xltm xlsb xls xlt ods csv tsv |
| Text | txt md markdown |
| Images | jpg jpeg png |
| Mind maps | opml |

Note: the Rust side lists `pps`/`pot` nowhere; it reads any compound file holding a "PowerPoint Document" stream as
legacy slides (`engine/mobile/src/office.rs:84`, `139-141`).

### 3.3 `enum class Kind(label, icon, short = label)` (`:72-83`)

| Entry | label | icon (`LucideIcons`) | short |
|---|---|---|---|
| `All` | `files_kind_all` | `Files` | = label |
| `Pdf` | `files_kind_pdf` | `FileText` | `kind_short_pdf` |
| `Word` | `files_kind_word` | `FilePenLine` | `kind_short_word` |
| `Slides` | `files_kind_slides` | `Presentation` | `kind_short_slides` |
| `Sheets` | `files_kind_sheets` | `Sheet` | `kind_short_sheets` |
| `Text` | `files_kind_text` | `Type` | `kind_short_text` |
| `Images` | `files_kind_images` | `Images` | `kind_short_images` |
| `MindMaps` | `files_kind_mindmaps` | `Network` | `kind_short_maps` |

(The English text of these string ids is documented by the screen docs that show them.)

### 3.4 Functions

| Function | Behaviour | Line |
|---|---|---|
| `kindOf(name)` | by extension; anything unknown is `Pdf` | `:85-93` |
| `isWordName`, `isImageName`, `isMindMapName` | extension tests | `:97-103` |
| `keepsExtension(name)` | office, image or mind map | `:106` |
| `isOfficeName(name)` | Word, slides, sheets or text | `:109` |
| `isOpenable(mime, name)` | MIME in any list, or `.pdf`, or `keepsExtension` | `:112-113` |
| `title(name)` | drops the extension (`Report.docx` → `Report`); for PDFs drops `.pdf` / `.PDF` | `:116-117` |
| `mimeOf(name)` | extension → MIME for handing files to other apps; default `application/pdf` | `:120-144` |

Callers: `MainActivity.kt:95`, `117-118` (picker types), `ui/AppViewModel.kt:228`, `240`, `600`, `2867`, `3596`, `3608`,
`3616-3617`, `ui/OpenDocument.kt:90`, `ui/desk/Common.kt:154-160`, `ui/desk/FilesScreen.kt:89`, `126`, `226`,
`ui/desk/FileMenu.kt:229`, `ui/home/Cards.kt:674`, `ui/home/HomeModel.kt:59`, `ui/home/HomeScreen.kt:114-119`, `215`,
`preview/QuickPreviewActivity.kt:150`, `161`, `219`, `226`, `preview/QuickPreview.kt:450`, `engine/LocalFiles.kt:95`, `157-158`, `244-245`.

---

## 4. `engine/DigitalIds.kt`

### 4.1 `data class DigitalId` (`:11-24`)
`file: File`, `name`, `issuer`, `email: String?`, `validFrom: Long`, `validTo: Long` (Unix seconds), `selfSigned`, `sha256`.
`expired(nowMs)` = `nowMs/1000 > validTo`; `notYetValid(nowMs)` = `nowMs/1000 < validFrom`.

### 4.2 `class DigitalIds(dir: File)` (`:26-79`)
- Folder `dir/digital-ids` (`:32`), index `ids.json` (`:33`). Passwords are never kept; signing asks every time (`:27-29`).
- `all` is Compose state, loaded at construction (`:36-37`).
- `add(source, info: DigitalIdInfo)`: copies the file to `digital-ids/<fileKey(sha256)>.p12`, replaces any ID with the
  same fingerprint, saves (`:39-47`).
- `remove(id)`: deletes the file, removes, saves (`:49-53`).
- JSON entry keys: `file`, `name`, `issuer`, `email` ("" for none), `validFrom`, `validTo`, `selfSigned`, `sha256` (`:69-78`).
  Entries whose file is missing are dropped on load (`:60-61`).
- Owner: `AppViewModel.digitalIds` (lazy, `app.filesDir`) (`ui/AppViewModel.kt:1424-1425`). Used at
  `ui/AppViewModel.kt:1485`, `1509`, `1534`, `1547-1548`, `ui/viewer/DigitalSign.kt:293`.

### 4.3 `class TrustedCertificates(dir: File)` (`:81-105`)
- Folder `dir/trusted`; files `<fileKey(sha256)>.cer` (DER).
- `version` (Compose state) bumps on every change (`:88-90`).
- `files()` sorted by name; `contains(sha256)`; `add(der, sha256)`; `remove(sha256)`.
- Given to the engine with tool `sign_trust {clear: true, paths}` (`ui/AppViewModel.kt:1677-1683`) at start-up and after each change.
- Owner: `AppViewModel.trustedCerts` (`ui/AppViewModel.kt:1427-1428`). Used at `ui/AppViewModel.kt:1656`, `1670`, `1678`,
  `3875`, `ui/viewer/DigitalSign.kt:529`, `621`.

### 4.4 Helpers
- `fileKey(sha256)`: letters and digits only, lower case, default `"id"` (`:107-108`).
- `writeAtomically(file, text)`: write `<name>.tmp`, rename (delete + rename if that fails); errors ignored (`:110-119`).

---

## 5. `engine/LocalFiles.kt`

### 5.1 `data class LocalPdf` (`:17-18`)
`uri`, `path: String?` (always null from `scan`), `name`, `folder`, `size`, `modified` (ms).

### 5.2 `object LocalFiles` (`:20-136`)
The "On this device" list: folders picked with the system folder picker (persisted tree grants; no all-files access),
plus PDFs this app itself put in shared storage (`:20-26`).

| Member | Behaviour | Line |
|---|---|---|
| `MAX_ENTRIES = 20_000`, `MAX_DEPTH = 8` | scan bounds | `:28-30` |
| `folders(context)` | persisted read grants that are tree URIs | `:32-36` |
| `hasAccess(context)` | any folder | `:38-39` |
| `addFolder(context, tree)` | persist read+write, fallback read | `:41-46` |
| `removeFolder(context, tree)` | release read+write, fallback read | `:48-53` |
| `folderName(context, tree)` | provider display name, else last segment after `:`, else `files_folder_unnamed` "Folder" | `:55-61` |
| `scan(context)` | breadth-first over each tree (`DocumentsContract` children queries), skipping names starting with `.`, recursing up to depth 8, stopping after 20 000 entries in all, keeping files where `DocumentTypes.isOpenable(mime, name)`, de-duplicated by document id; adds `ownFiles`; sorts newest first | `:63-110` |
| `ownFiles(context)` (private) | MediaStore `Files("external")` where MIME = `application/pdf` or name LIKE `%.pdf`; folder = last part of `RELATIVE_PATH`; `DATE_MODIFIED × 1000` | `:112-135` |

Callers (all in `ui/AppViewModel.kt`): `3354`, `3363`, `3369` (`scanLocal`), `3384` (`localFolders`), `3389-3390`
(`addLocalFolder`), `3396-3397` (`removeLocalFolder`), `3413` (`onResumed`). The tree picker is
`ActivityResultContracts.OpenDocumentTree` (`MainActivity.kt:73`).

### 5.3 `class Thumbnails(context)` (`:138-274`)
First-page pictures for file lists, cached in memory and on disk.

| Item | Value | Line |
|---|---|---|
| Disk cache | `cacheDir/thumbs/<key>.png` (PNG quality 90) | `:145`, `256`, `264` |
| Memory cache | `LruCache` of 12 MB, sized by `bitmap.byteCount` | `:146-148` |
| `of(path, maxSide = 160): Bitmap?` | `content:` paths go to `ofContent`. Else key = SHA-1 of `path|lastModified|length|maxSide`; images → `pictureThumbnail`, `.opml` → `mapThumbnail`, everything else → Rust **`fileThumbnail(path, maxSide)`** then `toBitmap()`. Returns null on any failure. Blocking | `:150-162` |
| `mapThumbnail` | OPML < 8 MB parsed with `ui/notes` `mindFromOpml`, laid out with `layoutMind(doc, 1.5f, root hint, node hint)`, drawn on a `maxSide*3/2 × maxSide*2` paper, colour `rgb(248, 249, 252)`, padding 8 % of width, scale ≤ 1, `drawMind(..., dark = false)` | `:164-185` |
| `pictureThumbnail` | power-of-two `inSampleSize` until the long side < `maxSide*4`; EXIF orientation 6/3/8 → 90/180/270°; scaled so the long side is `maxSide*2` | `:187-208` |
| `ofContent(uri, maxSide)` | reads size and last-modified; files over `MAX_COPY` (100 MB) get no thumbnail; extension from the display name (1-8 letters/digits) or from the MIME type (default `pdf`), because csv/tsv/txt and protected Office files are known by name only; key = SHA-1 of `uri|modified|size|maxSide|ext`; copies to a temp file `thumb*.ext` in `cacheDir`, draws, deletes | `:210-252`, `272` |

Owner: `AppViewModel.thumbnails` (`ui/AppViewModel.kt:3348`). Caller: `ui/desk/Common.kt:121` on `Dispatchers.IO`.

---

## 6. `engine/PhoneFonts.kt`

Purpose: text written into PDFs in scripts the engine has no face for (Devanagari, Bengali, Tamil, CJK, ...; GitHub
issue 142) is shaped with the phone's own font files (`:15-20`).

| Member | Behaviour | Line |
|---|---|---|
| `appFolder(context)` | `filesDir/fonts` | `:22-23` |
| `allowFolders(context)` | Rust `allowFontDirs` with `/system/fonts`, `/product/fonts`, `/system_ext/fonts`, `/vendor/fonts`, `/data/fonts`, `filesDir/fonts` (created); errors ignored | `:25-32` |
| `beyondBundled(cp)` | true when `cp >= 0x0590` and not in `1E00-1FFF`, `2000-206F`, `20A0-20CF`, `FE00-FE0F`, and not `FEFF` | `:34-39` |
| `forText(text): List<Map<String, Any>>` | the code points beyond the bundled fonts; none → empty. Android 12+ (API ≥ 31): shapes them with `TextRunShaper.shapeTextRun` (paint text size 48, default locales) and takes each glyph's font file. If that gave none (Android 10-11): for each code point the first `candidates` font with `hasGlyph`. Emoji fonts are skipped. Returns `{"path", "index"}` maps (ttc index), de-duplicated, in order. Call off the main thread | `:41-74` |
| `candidates` (lazy) | `SystemFonts.getAvailableFonts()` with a file, weight normal, upright, not emoji; sans before serif; each with its own `Paint` | `:76-84` |

Callers of `forText`: `ui/AppViewModel.kt:1100` (text box comment, arg `fonts`), `ui/AppViewModel.kt:2002`
(`page_add_text`, arg `fonts`), both on `Dispatchers.Default`.

---

## 7. `engine/RecentFiles.kt`

### 7.1 `data class RecentFile` (`:7-27`)

| Field | Default | Meaning |
|---|---|---|
| `uri` | | where it was opened from (`content://` or `file://`); the key |
| `name` | | file name |
| `opened` | | ms since epoch |
| `pages`, `size` | | |
| `lastPage` | 0 | page the reader was on (0-based) |
| `starred` | false | |
| `reading` | false | left in Reading Mode |
| `lastX`, `lastY` | -1 | top-left spot on `lastPage` in points; < 0 unknown |
| `lastZoom` | 1 | |
| `starOnly` | false | starred from Files without being opened |

### 7.2 `class RecentFiles(file)` (`:29-120`)
File: `filesDir/recent.json` (`ui/AppViewModel.kt:75`). All methods `synchronized`; callers stay off the main thread (`:29-32`).

| Method | Behaviour | Line |
|---|---|---|
| `list()` | read all | `:36` |
| `touch(entry)` | put `entry` first, keeping the old `starred`, `reading`, `lastX`, `lastY`, `lastZoom` | `:38-45` |
| `update(uri, f)` | map the matching entry | `:47-49` |
| `star(entry, starred)` | match by uri, or by same name and size (> 0); unstarring a `starOnly` entry removes it; starring an unknown file inserts it by `opened` with `starOnly = true` | `:51-68` |
| `remove(uris)`, `clear()` | | `:70-72` |
| write | keeps the first `MAX = 100` entries plus every starred one; writes `.tmp` then renames | `:98-115`, `118` |

JSON keys: `uri`, `name` (default `"Document.pdf"`), `opened`, `pages`, `size`, `lastPage`, `starred`, `reading`,
`lastX`, `lastY`, `lastZoom`, `starOnly` (`:74-96`).
Callers: `ui/AppViewModel.kt:119`, `173`, `188`, `234`, `243`, `256`, `273`, `357`, `365`, `866`, `873`, `888`, `3487-3489`,
`3497`, `3569`, `3627-3628`, `3635`, `3640-3641`, `3695`.

---

## 8. `engine/UserBookmarks.kt`

- `data class UserBookmark(name, page)` (page 0-based) (`:10-11`).
- `class UserBookmarks(file)`: per document key (the source URI, else the working file path: `ui/AppViewModel.kt:834`),
  stored on the device, not in the PDF. Reads from a `mutableStateMapOf`; writes a small JSON file (`:13-20`).
  File: `filesDir/bookmarks.json` (`ui/AppViewModel.kt:810`).

| Method | Behaviour | Line |
|---|---|---|
| init | loads `{key: [{name, page}]}`; missing name → `files_bookmark_page` "Page %1$d" | `:22-34` |
| `list(key)` | sorted by page | `:36` |
| `has(key, page)` | | `:38` |
| `toggle(key, page)` | removes the bookmark on that page, or adds "Page N"; returns it and whether it was added | `:40-54` |
| `rename`, `remove`, `clear` | | `:56-64`, `:74-77` |
| `move(from, to)` | a renamed file keeps its bookmarks | `:66-72` |
| save | empty lists left out; `.tmp` then rename; errors ignored | `:79-93` |

Callers: `ui/AppViewModel.kt:838-842`, `849`, `3629`, `3642`.

---

## 9. Bridge-level state outside `engine/` that matters to the engine

| Item | Where | What |
|---|---|---|
| `OpenDocument` | `ui/OpenDocument.kt:25-102` | engine id, last `DocumentInfo` (Compose state), source URI, working file, `PageImages`, password, `ViewerState`, `SearchState`, `TextSelectionState`, links per page, comments, signatures, widgets, `writable`, `notWrittenBack`; `update(info)` resets page sizes when they changed and clears the selection |
| `PageImages` | `ui/viewer/PageImages.kt:35-200` | the render queue: `want(requests)` most-wanted first; 2 workers; LRU byte budget; per page a `fallback` whole-page image of any generation shown while new pixels render; failed keys are never retried |
| `ImageKey(page, gen, level, tile = -1)` | `ui/viewer/PageImages.kt:19-25` | cache key; `gen` = `DocumentInfo.generation` |
| Request policy | `ui/viewer/ViewerState.kt:285-341` | visible pages whole, then 512 px tiles of the visible area when zoom ≥ 1.2 (level = ceil(ln zoom / ln √2)), then neighbouring pages; below zoom 0.6 whole pages render at half scale (level -1) |
| `SearchState` | `ui/viewer/Search.kt:22-109` | page-by-page `findInPage` from the current page, wrapping; hits inserted in reading order; cancellable |
| `TextSelectionState` | `ui/viewer/TextSelection.kt:22-110` | long-press word, mouse span (only the latest drag is processed), select page, drag handles, copy |
