# 13 Recent files and search

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` (`engine/*.kt` is the Kotlin bridge package). Strings are in `android/app/src/main/res/values/strings.xml`.

This doc is about data and behaviour that several screens share: the Recent list (and stars, which live in it), the Starred and On device lists, and the file-name search. The screens that show them are in `10-home-desk.md` and `12-files.md`.

## 1. Purpose

- Recent: every document, picture or mind map the user opened, newest first, with where they left off (page, spot, zoom, reading mode) (`engine/RecentFiles.kt:7-27`).
- Starred: files starred from any list. A star is stored on the file's Recent entry; a file starred without being opened gets a hidden "star only" entry (`engine/RecentFiles.kt:25-26`, `:51-68`).
- Search: a search of file names across On device and Recent, from Files' search capsule (`ui/AppViewModel.kt:3471-3476`, `ui/desk/FilesScreen.kt:120-121`).

Where Recent appears:

| Place | What it shows | Source |
|---|---|---|
| Desk "Recent" card (All shelf) | the 3 newest first pages, "+N", the newest's kind; tap → Files Recent tab | `ui/home/HomeScreen.kt:201`, `:361-364`, `ui/home/Cards.kt:609-679` |
| Desk document shelves (PDFs, Docs, Sheets, Slides) | one card per recent file of that kind | `ui/home/HomeScreen.kt:214-220` |
| Desk "Snapshots" card | recent files named "Scan …" | `ui/home/DeskPages.kt:95-96`, `:116-125` |
| Today page picture card | the newest scan, when no note picture exists | `ui/home/DeskPages.kt:667-683` |
| Files ▸ Recent tab | grouped by day | `ui/desk/FilesScreen.kt:188-198` |
| Files ▸ Starred tab | starred files | `ui/desk/FilesScreen.kt:199-202` |
| Home-screen widgets "Recent" and "Starred" | the same `RecentCard` | `widget/ArtefactWidgets.kt:305-311`, `:364-366` |
| Opening a document | restores last page, spot, zoom, reading mode | `ui/AppViewModel.kt:255-273` |

Where search appears: only Files' search capsule. The dock's search button (when enabled) goes there and focuses it (`ui/home/CreateDock.kt:279-283`, `ui/AppViewModel.kt:3315-3319`). The desk has no search field. Search inside a document belongs to the viewer and is documented with it.

## 2. Layout

No screen of its own. The UI parts are:
- Search capsule: `12-files.md` 2.2.
- Results group and empty state: `12-files.md` 2.4.
- Recent groups (Today, Yesterday, This week, Earlier): `12-files.md` 2.4.
- Recent card: `10-home-desk.md` 3.8.

## 3. Components and their rules

### 3.1 The Recent store

`engine/RecentFiles.kt:29-120`. A JSON array in `filesDir/recent.json` (`ui/AppViewModel.kt:75`). Synchronous reads and writes under a lock; callers use `Dispatchers.IO`.

Fields per entry (`RecentFiles.kt:8-27`, JSON keys the same names, `:78-93`, `:102-106`):

| Field | Meaning | Default |
|---|---|---|
| `uri` | `content://` or `file://` address; the entry's key | required |
| `name` | display name | "Document.pdf" when missing |
| `opened` | last opened, ms since epoch | 0 |
| `pages` | page count | 0 |
| `size` | bytes | 0 |
| `lastPage` | 0-based page to reopen at | 0 |
| `starred` | starred | false |
| `reading` | left in Reading Mode | false |
| `lastX`, `lastY` | top-left of the screen on `lastPage`, in points; < 0 unknown | −1 |
| `lastZoom` | zoom | 1 |
| `starOnly` | kept only for its star (never opened) | false |

Rules:
- At most `MAX` = 100 entries kept, but starred entries past 100 are never dropped (`RecentFiles.kt:98-101`, `:117-119`).
- `touch(entry)`: put the entry first; keep the old entry's `starred`, `reading`, `lastX/Y`, `lastZoom` (`RecentFiles.kt:38-45`). Note: `starOnly` is not carried over, so opening a star-only file makes it a normal recent entry.
- `update(uri, f)`: change one entry in place (`RecentFiles.kt:47-49`).
- `star(entry, starred)` (`RecentFiles.kt:51-68`): find entries with the same uri, or the same name and size (size > 0). If found, set their star; an entry that is `starOnly` is removed when unstarred. If none and starring: insert a new `starOnly` entry at the position its `opened` date sorts to (so it does not become "newest").
- `remove(uris)`, `clear()` (`RecentFiles.kt:70-72`).
- Writes go to `recent.json.tmp`, then rename over the file (delete then rename if the first rename fails) (`RecentFiles.kt:109-114`).
- A corrupt file reads as empty (`RecentFiles.kt:76-95`).

### 3.2 When Recent changes

| Event | Change | Source |
|---|---|---|
| A document opens | `touch` with name, now, page count, file length, the old `lastPage` | `ui/AppViewModel.kt:272-274` |
| A mind map (.opml) or picture opens | `touch` with pages 1 | `ui/AppViewModel.kt:233-245` |
| A document closes | `update`: `lastPage`, `reading`, `lastX/Y`, `lastZoom` (spot only in continuous mode); then `size` = the file's size now | `ui/AppViewModel.kt:346-366` |
| Opening fails: file moved/deleted and no own copy | `remove`; toast `msg_file_moved` "This file has been moved or deleted." | `ui/AppViewModel.kt:164-176` |
| Opening fails: access taken back and no own copy | `remove`; toast `msg_file_access_lost` "Artefact can't open this file any more. Open it again from the app it's in, or with Open file." | `ui/AppViewModel.kt:177-191` |
| Opening fails but the app kept a copy | opens the copy; toast `msg_opened_own_copy` "Opened Artefact's copy. To change the original, open it again from the app it's in." | `ui/AppViewModel.kt:168-171`, `:182-185` |
| Star / unstar from a list | `star(...)` | `ui/AppViewModel.kt:882-892` |
| Star from the viewer | `update(starred = !starred)` | `ui/AppViewModel.kt:863-869` |
| Rename | entry replaced (file, provider) or renamed (MediaStore) | `ui/AppViewModel.kt:3612-3651` |
| Delete | `remove` | `ui/AppViewModel.kt:3684-3702` |
| Remove from recent (one, or selected) | `remove` | `ui/AppViewModel.kt:3495-3500`, `:3567-3572` |
| Clear recent | `clear`, then re-`touch` the starred ones (oldest first, so order is kept) | `ui/AppViewModel.kt:3483-3493` |

Remove and clear never touch the files themselves. "Remove from recent" on a starred file removes the entry and with it the star (`remove` drops the whole entry, `RecentFiles.kt:70`).

After each change `refreshRecents()` runs (`ui/AppViewModel.kt:115-134`): it reads the list on IO into `vm.recentList`; prunes the app's working copies of documents no longer in Recent (and, unless Settings keeps copies of lent files, every copy but the open document's; copies younger than 10 minutes stay) (`engine/DocumentFiles.kt:95-101`); drops the "star set a moment ago" overrides that the file now agrees with; and refreshes the home-screen Recent/Starred widgets. It also runs on every resume (`ui/AppViewModel.kt:3410-3416`).

### 3.3 Rows (`FileRow`)

`ui/home/HomeModel.kt:12-23`: `key` (uri), `name`, `thumbPath`, `location`, `date`, `size`, `starred`, `open`.

| List | Built from | Order | Source |
|---|---|---|---|
| Known rows | every Recent entry (including star-only); thumb from the file path (`file://`) or the app's working copy or the uri; location from `displayLocation`; tap → `vm.open(uri)`. Memoised per `recentList` instance | Recent order (newest first) | `ui/AppViewModel.kt:3442-3453`, `:3418-3425` |
| `recentRows()` | known rows minus `starOnly` entries. Memoised | newest first | `ui/AppViewModel.kt:3427-3440` |
| `starredRows()` | known rows with `starred` | by date (newest first), or by name if `starSort == 1` (no UI sets it) | `ui/AppViewModel.kt:3455-3457`, `:3336-3343` |
| `localRows()` | the On device scan; starred if its uri, or its name+size, matches a starred Recent entry | newest modified first (scan order) | `ui/AppViewModel.kt:3459-3467`, `engine/LocalFiles.kt:108` |

The row's `starred` is overridden at once by `vm.isStarred(row)`, which reads a short-lived map of stars just set (by uri and by name+size) before the file is written (`ui/AppViewModel.kt:878-902`).

Location names (`engine/DocumentFiles.kt:239-250`): `file://` → the folder path with `/storage/emulated/0` shown as "Internal storage"; providers: "Downloads" (authority contains "downloads"), "Internal storage[/sub/folder]" (externalstorage), "Media" (media), else the provider app's label, else "Another app"; failure → "This device" (`ui/AppViewModel.kt:3481`).

### 3.4 Day groups and time labels

- `dayBucket(t)` (`ui/home/HomeModel.kt:41-52`): 0 today (since local midnight), 1 yesterday, 2 the 5 days before that ("This week"), 3 earlier.
- Group titles: "Today" (`files_today`), "Yesterday" (`common_yesterday`), "This week" (`files_this_week`), "Earlier" (`files_earlier`) (`ui/desk/FilesScreen.kt:137-140`). With "Sort by name" on, one untitled group instead (`FilesScreen.kt:192`).
- `whenLabel(t)` on rows and cards (`ui/home/HomeModel.kt:28-39`): "Just now" (< 60 s), today's short time, "Yesterday", else the medium date.

### 3.5 Search

Input: Files' search capsule (`ui/desk/FilesScreen.kt:277-302`). The query is `rememberSaveable` (`FilesScreen.kt:86`).

Matching (`ui/AppViewModel.kt:3471-3476`):
1. q = query trimmed, lower-cased.
2. Candidates = `localRows()` then `recentRows()` (star-only entries are not searched).
3. Keep rows whose lower-cased name contains q (substring, not fuzzy, no diacritic folding).
4. De-duplicate by key, then by name+size.

Ordering (`FilesScreen.kt:121`): names that start with q first, then newest date first. "Sort by name" is ignored while searching (`FilesScreen.kt:125`). The ⋯ menu kind filter still applies (`FilesScreen.kt:126`).

Display (`FilesScreen.kt:169-187`): the tabs hide; one group titled "%d result(s) on this device" (`home_search_results`); rows open the file and show the file menu with `recent = false` (no "Remove from recent"). No results: "No results" / "Check the spelling, or try a shorter name."

Live: results update on every keystroke (rows are recomputed each composition, `FilesScreen.kt:120-126`). There is no debounce on the results.

Clearing: the × in the capsule, or Back (when nothing is selected) (`FilesScreen.kt:118`, `:296-300`).

Recent searches (`ui/AppViewModel.kt:812-831`):
- Saved when the user presses the keyboard's Search key, or when a query with results is left unchanged for 2000 ms (`FilesScreen.kt:128-134`, `:167`).
- Stored newest first, case-insensitive de-duplicated, at most 10, in prefs `app` / `recentSearches` joined by `\n`.
- `removeRecentSearch` and `clearRecentSearches` exist.
- Nothing in the UI reads `recentSearches` (searched all `.kt` files: only `ui/AppViewModel.kt` uses it). They are stored but never shown.

Keyboard: opening a result clears focus and hides the keyboard first (`ui/desk/Common.kt:213-225`).

## 4. Interactions and motion

None of its own. See the screens: Recent card press and long press (`10-home-desk.md` 3.8), row press, selection and file menu (`12-files.md` 3).

## 5. State

| What | Where | Persisted |
|---|---|---|
| Recent list | `vm.recentList` | `filesDir/recent.json` |
| Star overrides | `vm.starNow` (private) | no |
| Row memos | `recentRowsMemo`, `recentOnlyMemo` | no |
| Local scan | `vm.localFiles` | no (rescanned; folder grants persisted by Android) |
| Recent searches | `vm.recentSearches` | prefs `recentSearches` |
| Starred sort | `vm.starSort` | prefs `starSort` |
| Query | Files `rememberSaveable` | saved state |
| Bookmarks (per document, moved on rename) | `UserBookmarks` | `filesDir/bookmarks.json` (`ui/AppViewModel.kt:810`, `engine/UserBookmarks.kt:13-94`) |

`UserBookmarks` is listed here because Recent's rename keeps a document's bookmarks: `move(fromUri, toUri)` (`engine/UserBookmarks.kt:66-72`, `ui/AppViewModel.kt:3629`, `:3642`). Its JSON is an object of uri → array of `{name, page}`; missing names read as "Page N" (`files_bookmark_page`) (`engine/UserBookmarks.kt:22-34`). The bookmark UI is part of the viewer.

## 6. Backend

- No Rust engine call for Recent or search. Page count comes from the engine's open result (`info.pages.size`, `ui/AppViewModel.kt:250`, `:273`).
- Thumbnails for rows and cards: engine `file_thumbnail` through `Thumbnails.of` (`engine/LocalFiles.kt:138-162`, `D:/clearPDF_V2/engine/mobile/src/lib.rs:180`).
- Threading: store reads/writes on `Dispatchers.IO` from `viewModelScope`; row lists built on the main thread from memory.
- Widgets refreshed from `refreshRecents` (`widget/ArtefactWidgets.kt:314-324`).

## 7. Edge cases

- Same file under two addresses (shared from another app, then found on the phone): stars match by name + size; search shows it once (3.3, 3.5).
- A lent file whose access ended: Recent can still open the app's copy if "keep copies" is on, else it leaves Recent with a toast (3.2).
- More than 100 recents: the oldest unstarred ones fall off.
- Clear recent keeps starred files.
- Corrupt `recent.json`: treated as empty, overwritten on the next write.
- Search is plain substring on the file name only; it does not search contents.
- Search of On device needs a scan. A scan runs only when the On device tab shows, on Refresh, after adding or removing a folder, after a rename, duplicate or delete, and on resume when access was just granted (callers of `scanLocal`: `ui/desk/FilesScreen.kt:112`, `:231`, `ui/AppViewModel.kt:3391`, `:3398`, `:3414`, `:3649`, `:3660`, `:3700`). Before the first scan in a session only Recent is searched.

## 8. Screenshots

To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | Rust side | Notes |
|---|---|---|
| `RecentFiles` JSON store | app state crate | same JSON schema keeps old data readable; atomic tmp + rename |
| Star-only entries, name+size matching | app state | keep the same rules |
| `refreshRecents` copy pruning | platform layer | depends on persisted URI permissions (Android) |
| Search | `search` widget + filter | substring, prefix-first sort |
| Recent searches | app state | currently write-only; decide whether to show them |
| Day buckets, `whenLabel` | utility | locale date/time formatting needed (MISSING in rust-glass) |
