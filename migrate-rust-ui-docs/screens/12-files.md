# 12 Files

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` (`engine/*.kt` is the Kotlin bridge package). Strings are in `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

Files lists documents in three tabs: Recent (opened lately), Starred, and On device (folders the user granted plus files the app saved itself). It has a glass search capsule, a ⋯ menu (sort, filter by kind, clear recent, refresh, folders), a per-file menu, and multi-select (`ui/desk/FilesScreen.kt:78-81`).

Route `"Files"` = `vm.homeTab == HomeTab.Files` (`ui/ClearApp.kt:172`, `:206`).

Entry points:

| From | Effect | Tab shown | Source |
|---|---|---|---|
| Desk header menu "Files" | `homeTab = Files` | last tab (saveable) | `ui/home/HomeScreen.kt:420` |
| Today page menu "Files" | close page, `homeTab = Files` | last tab | `ui/home/DeskPages.kt:627` |
| Desk "Files" card | `filesShowLocal = true` | On device | `ui/home/HomeScreen.kt:356` |
| Desk "Pdf" card | `homeTab = Files` | last tab | `ui/home/HomeScreen.kt:357` |
| Desk Recent card, Snapshots card | `filesShowRecent = true` | Recent | `ui/home/HomeScreen.kt:360-362` |
| Dock search button | `searchFromDock()`: Files + focus the search field | last tab, typing | `ui/AppViewModel.kt:3315-3319` |
| Home-screen widget "open files" | `filesShowRecent = true` | Recent | `MainActivity.kt:210-213` |
| Starred widget | `filesShowStarred = true` | Starred | `MainActivity.kt:214-217` |

Each `filesShow*` flag is read once by Files and cleared (`ui/desk/FilesScreen.kt:94-111`).

Exits:
- Back button in the header: `homeTab = Home` (`FilesScreen.kt:149`).
- System Back, in order: clears the selection if any; else clears the search query if any; else the shell sets `homeTab = Home` (`FilesScreen.kt:113-118`, `ui/ClearApp.kt:163`). The two Files handlers are active only while no document or tool screen is over Files (`FilesScreen.kt:113-116`, GitHub issue 155).
- Tap a row: opens the document over Files (Files stays composed underneath).
- Place rows, ⋯ menu items, file menu items (below).

Screen transition: pushed in from the right (depth 1 over the desk's depth 0): the new screen slides in from 24 % of the width and fades in (alpha = 1.25 p), the desk drifts 10 % the other way and fades out (alpha = 1 − 1.6 p), on `Fluid.push()` (420 ms, user easing); Back mirrors on `Fluid.pop()` (360 ms) (`ui/ClearApp.kt:331-337`, `:348-399`). Wallpaper mood `AuroraMoods.Files` (`ui/ClearApp.kt:184`, `ui/glass/Backdrops.kt:91`).

## 2. Layout

One `LazyColumn`, full size, bottom content padding `DockClearance` = 40 dp (`FilesScreen.kt:142`, `ui/desk/Common.kt:165-166`). Top to bottom:

1. Status bar height spacer (`FilesScreen.kt:143`).
2. `"header"`: 16 dp spacer, then the `ScreenHeader`, or the `SelectionHeader` while files are selected (`FilesScreen.kt:144-156`).
3. `"search"`: the search capsule (`FilesScreen.kt:157-168`).
4. `"tabs"`: the three tabs, only while the query is blank (`FilesScreen.kt:169-182`).
5. The content for the query or tab (`FilesScreen.kt:183-217`).
6. Navigation bar height spacer (`FilesScreen.kt:218`).

Everything scrolls together; nothing is pinned.

### 2.1 Header (`ScreenHeader`)

`ui/desk/Common.kt:168-194`, called at `FilesScreen.kt:149-154`.

| Element | Value |
|---|---|
| Column | full width, padding start 16, end 16 |
| Top row | padding bottom 18 dp: `GlassBackButton` (40 dp glass circle, 16 dp arrow `BackArrow`, label `common_back`, the action runs a beat after the press, `ui/glass/Buttons.kt:323-335`); spacer; trailing controls 8 dp apart |
| Trailing | `HeaderGlassButton` 40 dp, `Ellipsis` (→ Rounded.MoreHoriz) 20 dp, label "More options"; tap opens the ⋯ menu (2.6) |
| Eyebrow | padding start 6: plural `files_count` "%d file" / "%d files" (count of the rows now shown), uppercased, `Eyebrow` (UI font semibold 11.5 sp / 14, tracking 1.4 sp), `c.hero` (white) at 85 % |
| Gap | 6 dp |
| Title | `home_tab_files` "Files" in `Display` (UI font 600, 42 sp / 46, tracking −1.0), white, with the hero glow (shadow `heroGlow`, offset (0, 2), blur 22) |

### 2.2 Search capsule

`FilesScreen.kt:277-302`.

| Property | Value |
|---|---|
| Outer padding | 16 dp horizontal, 10 dp vertical |
| Size | full width x 52 dp |
| Material | `glass(Capsule, blur = 4 dp)` (default glass wash, see `../components/glass.md`) |
| Inner padding | start 18, end 6 |
| Search icon | `Search` 20 dp, `c.inkSoft` (light #172033 at 64 %, dark #EEF1FF at 68 %) |
| Gap | 12 dp |
| Field | `BasicTextField`, single line, `Body` (15 sp / 22) in `c.ink`, cursor Tomato #FF5B4F, IME action Search; hint `home_search_your_files` "Search your files" in `c.inkFaint` |
| Clear | only when not empty: 40 dp pressable box, `CircleX` (→ Rounded.Cancel) 20 dp `c.inkSoft`, label `common_clear` "Clear"; sets query to "" |

Focus: when `vm.filesSearchFocus` is set (dock search), wait one frame, request focus (keyboard opens), then clear the flag (`FilesScreen.kt:159-166`).

IME Search key: `vm.addRecentSearch(query)` (`FilesScreen.kt:167`). Search behaviour is in `13-recent-and-search.md`.

### 2.3 Tabs

`FilesScreen.kt:170-181`. `GlassTabs` (see `../components/glass-tabs.md`): padding 16 dp horizontal, 6 dp vertical, full width, height 48 dp.

| Index | Label | Accent |
|---|---|---|
| 0 | `home_list_recent` "Recent" | Tomato #FF5B4F |
| 1 | `home_list_starred` "Starred" | Tangerine #FF9F0A |
| 2 | `home_list_on_device` "On device" | Sky #0A84FF |

Selecting a tab clears the selection (`FilesScreen.kt:177`). Showing tab 2 calls `vm.scanLocal()` (`FilesScreen.kt:112`).

The tab is `rememberSaveable` (default 0) (`FilesScreen.kt:85`).

### 2.4 Content

Which rows (`FilesScreen.kt:120-126`):
1. Query not blank: `vm.searchFiles(query)` sorted by names that start with the query first, then newest first.
2. Else tab 0: `vm.recentRows()`; tab 1: `vm.starredRows()`; tab 2: `vm.localRows()` (see `13-recent-and-search.md` for what each holds).
3. If "Sort by name" is on and there is no query: sorted by lower-case name.
4. If a kind is chosen in the ⋯ menu: only rows of that kind (`DocumentTypes.kindOf(name)`).

What is shown (`FilesScreen.kt:183-217`):

| Case | Content |
|---|---|
| Query, no rows | `EmptyHero` "No results" (`home_no_results`) / "Check the spelling, or try a shorter name." (`home_no_results_body`), accent Sky, no button |
| Query, rows | one group titled plural `home_search_results` "%d result on this device" / "%d results on this device" |
| Recent, empty | `EmptyHero` "No recent files" / "Files you open will appear here.", button "Open file" (Tomato) → `onBrowse` (system picker) |
| Recent, rows, by date | groups by day bucket, in order: "Today" (`files_today`), "Yesterday" (`common_yesterday`), "This week" (`files_this_week`), "Earlier" (`files_earlier`) (`ui/home/HomeModel.kt:41-52`) |
| Recent, rows, by name | one group with no title |
| Recent (always, after the rows) | the "More places" panel (2.5) |
| Starred, empty | `EmptyHero` "Nothing starred yet" / "Star a file from its menu and it waits for you here.", accent Tangerine, no button |
| Starred, rows | one group, no title |
| On device, no folder granted and no rows | `EmptyHero` "Files on your device" / `home_device_files_body_long` ("Choose folders to list PDFs from, such as Documents or a folder inside Download (Android doesn't let apps list the whole Download folder). Artefact sees only the folders you choose, and files you open from anywhere stay in Recent."), button "Add a folder" (Sky) → `vm.requestFileAccess()` |
| On device, no rows, scanning | `EmptyHero` "Looking for PDFs…" (`home_looking_for_pdfs`), empty body |
| On device, no rows | `EmptyHero` "No PDFs in your folders" / "PDFs in the folders you added will appear here.", button "Add a folder" |
| On device, rows | grouped by folder name (`row.location`), in first-seen order; an empty folder name shows `home_internal_storage` "INTERNAL STORAGE" |

Day buckets (`ui/home/HomeModel.kt:41-52`): 0 if at or after today's midnight; 1 if within the day before; 2 if within 6 days before today; else 3. Groups are sorted by bucket (`toSortedMap`, `FilesScreen.kt:192`).

Group (`panels`, `FilesScreen.kt:254-275`):
- Title row when titled: padding start 24, end 24, top 22, bottom 8, bottom-aligned: title in `Title` (UI font 700, 18 sp / 22) `c.ink`, weight 1; the group's count in `Number` (700, 22 sp / 24, tabular) `c.inkFaint`.
- Untitled: a 12 dp spacer.
- Rows in `WashPanel`s of at most 20 rows each (`PanelRows`, `FilesScreen.kt:75-76`): padding 16 dp horizontal, 4 dp vertical, full width; 4 dp spacer at top and bottom inside.

`WashPanel` (`ui/glass/Surfaces.kt:147-164`): continuous corners 28 dp; fill `c.glass` passed through the glass style's tint; 1 dp rim, vertical gradient white 70 % → 18 % (dark 16 % → 3 %).

`EmptyHero` (`ui/desk/Common.kt:267-301`): column, padding 32 dp horizontal / 28 dp vertical, centred. A 150 x 120 dp box with three `Paper`s: 64 x 84 dp, corner 10 dp, vertical gradient white → #F4F0EA, 1 dp border #17141F at 8 %, padding 10 dp, an accent bar 70 % wide x 6 dp and three grey bars 4 dp tall (#17141F 10 %) 5 dp apart. Sky paper at (−30, +6) dp rotated −14°; Lemon paper at (+30, +4) dp rotated +12°; accent paper rotated −2° on top. Then 18 dp, title `Headline` (700, 26 sp / 30) `c.ink` centred, 6 dp, body `Body` `c.inkSoft` centred; with an action: 18 dp, `GlassPill` tinted with the accent, label `BodyStrong` white.

### 2.5 More places (Recent tab only)

`FilesScreen.kt:319-337`. Title `files_places` "More places" in `Title`, `c.ink`, padding start 24, top 26, bottom 8. A `WashPanel` (16 dp horizontal padding) with 4 dp top/bottom spacers and three `GlassRow`s (padding 18 h / 9 v, `ui/glass/Overlays.kt:287-301`), each with a trailing `ChevronRight` 18 dp in `inkFaint`:

| Icon | Label | Accent | Tap |
|---|---|---|---|
| `Smartphone` | `home_on_this_device` "On this device" | Sky | switch to tab 2 |
| `Images` | `home_photos` "Photos" | Lemon #FFC21A | `vm.pickPhotosToPdf()` (photo picker → Create PDF) |
| `FolderOpen` | `home_look_in_other_folders` "Look in other folders" | Mint #00BFB3 | `onBrowse()` (system document picker → open) |

### 2.6 The ⋯ menu

`FilesScreen.kt:221-237`. `GlassMenu` anchored on the 40 dp header button, so it opens as the drip morph from that button (`ui/glass/Overlays.kt:358-362`). Items in order:

| Label | Icon | Action | Shown when |
|---|---|---|---|
| `home_sort_by_name` "Sort by name" (when sorting by date) / `home_sort_by_date` "Sort by date" (when by name) | `ArrowUpDown` → Rounded.SwapVert | flip `sortByName` | always |
| One per kind, in order: "All files", "PDFs", "Word documents", "Presentations", "Spreadsheets", "Text files", "Pictures", "Mind maps" (`files_kind_*`) | the kind's icon (`Files`, `FileText`, `FilePenLine`, `Presentation`, `Sheet`, `Type`, `Images`, `Network`), or `Check` for the kind chosen now | `kind = k` | always (`engine/DocumentTypes.kt:73-82`) |
| `home_clear_recent` "Clear recent" | `BrushCleaning` → Rounded.CleaningServices | confirm dialog (3.7) | Recent tab and the recent list is not empty |
| `home_refresh` "Refresh" | `RotateCw` → Rounded.RotateRight | `vm.scanLocal(force = true)` | On device tab |
| `home_add_folder` "Add a folder" | `FolderPlus` → Rounded.CreateNewFolder | `vm.requestFileAccess()` | On device tab |
| `home_stop_listing` "Stop listing %1$s" (one per granted folder) | `FolderOpen` | `vm.removeLocalFolder(tree)` | On device tab |

`sortByName` and `kind` are `rememberSaveable` (`FilesScreen.kt:87-89`): not stored in prefs.

There is no grid view toggle on this screen. A `vm.gridView` pref (`gridView`) exists but no screen reads it (`ui/AppViewModel.kt:3327-3334`; searched, only defined there).

### 2.7 Phone vs tablet

No width-dependent layout in `FilesScreen.kt`. The file menu adds "Open in new window" when the activity is in multi-window mode or the smallest width is at least 600 dp (`ui/desk/FileMenu.kt:136-140`). Horizontal safe-drawing insets pad the screen (`ui/ClearApp.kt:200`).

### 2.8 Keyboard

The search field brings up the keyboard. The list is a plain `LazyColumn` with no IME padding of its own (no `imePadding` in `FilesScreen.kt`). Opening a file clears focus and hides the keyboard first (`ui/desk/Common.kt:213-225`, GitHub #145).

## 3. Components

### 3.1 File row (`FileListItem`)

`ui/desk/Common.kt:204-265`.

| Part | Value |
|---|---|
| Row | full width, `pressable` (default press scale 0.97, tap haptic `Feel.Tap`, long-press haptic `Feel.Bloom`); background Sky #0A84FF at 14 % when ticked; padding start 14, end 2, top 10, bottom 10; vertically centred |
| Thumb | `PaperThumb` 40 x 52 dp, corner 6 dp (see `10-home-desk.md` 3.8) |
| Gap | 14 dp |
| Name | `displayName(name)` in `BodyStrong` (semibold 15 sp / 22), `c.ink`, up to 2 lines, ellipsis |
| Gap | 2 dp |
| Meta | `whenLabel(date)` and, if size > 0, `formatSize(size)`, joined by "  ·  ", `Caption` (11.5 sp / 15), `c.inkSoft`, 1 line |
| Trailing (not selecting) | `StarToggle` 40 dp (bare glyph), then a 44 dp ⋯ box: `EllipsisVertical` (→ Rounded.MoreVert) 20 dp `inkSoft`, content description `home_more_options_for` "More options for %1$s", press scale 0.85 |
| Trailing (selecting) | 44 dp box with a 24 dp circle: ticked = Sky fill and Sky 2 dp border with a white `Check` 14 dp; not ticked = transparent with a 2 dp `inkFaint` border |

Tap: while selecting, toggle this row; else clear focus, hide the keyboard, `row.open()`. Long press: toggle this row (starts selecting) (`Common.kt:218-228`). ⋯ tap: if no file menu is open, `vm.fileMenu = FileMenuAt(row, recent, bounds of the ⋯ box)` (`Common.kt:255-260`). `recent` is true on the Recent and Starred tabs, false on On device and in search results (`FilesScreen.kt:186`, `:194`, `:201`, `:213`).

### 3.2 Star toggle (`StarToggle`)

`ui/desk/FileMenu.kt:168-223`.

| Part | Value |
|---|---|
| Box | `size` (40 dp in rows, 44 dp in the menu), role Switch, content description `home_unstar` "Unstar" when starred, else `home_star` "Star"; press scale 0.86, no built-in haptic |
| Well | 0.82 x size circle. Filled variant (menu): Lemon #FFC21A when starred, ink 8 % when not. Bare variant (row): transparent |
| Glyph | 0.46 x size; `Star` (filled) when starred, `StarOutline` when not. Colour: filled+starred #1C2433; bare+starred Lemon; not starred ink at 70 % (filled) or 35 % (bare). Colours animate on `GlassMotion.settle()` (damping 1, medium stiffness) |
| Tap | haptic `Feel.Fall` (unstar) or `Feel.Rise` (star); toggle; pop: scale snaps to 0.72 then springs to 1 on `GlassMotion.pop()` (designed damping 0.45, stiffness 500), rotation (1 − scale) x 70° |

Star state is shown at once from a local map before the file catches up (`ui/AppViewModel.kt:878-902`).

### 3.3 Selection header

`FilesScreen.kt:304-317`. Replaces the `ScreenHeader` while `vm.selectedFiles` is not empty. Row, padding 16 dp horizontal, items 8 dp apart, vertically centred:

| Element | Component | Label | Tap |
|---|---|---|---|
| × | `GlassCircle` 40 dp, `X` 20 dp | `home_clear_selection` "Clear selection" | clear selection |
| Count | text, weight 1, start padding 4 | plural `home_files_selected` "%d file selected" / "%d files selected", `Headline` (700, 26 sp), `c.ink` | — |
| Share | `GlassCircle` tinted Sky, `Share2` | `common_share` "Share" | `vm.shareFiles(rows)`, clear |
| Combine (2 or more) | `GlassCircle` tinted Grape, `Combine` | `common_tool_combine` "Combine files" | `vm.combineSelected(rows)` (first 12, in the order shown; opens the Combine tool), clear |
| Remove from recent (Recent tab) | `GlassCircle`, `CircleMinus` | `home_remove_from_recent` "Remove from recent" | `vm.removeRecents(rows)`, clear |
| Delete | `GlassCircle` tinted Tomato, `Trash2` | `common_delete` "Delete" | confirm dialog (3.7) |

Selection is keyed by `row.key` (`ui/AppViewModel.kt:3544-3549`). The `recent` flag here is true only on tab 0 (`FilesScreen.kt:147`).

### 3.4 Selection behaviour

- Start: long-press any row (`Common.kt:227`).
- While selecting, a row tap toggles it; the ⋯ and star are replaced by the tick circle.
- Ends: × button, Back, switching tab, or after any bulk action.
- The selection map lives in the view model, so it survives leaving Files and coming back (it is not cleared on exit; `ui/AppViewModel.kt:3545`).

### 3.5 Kind filter

The ⋯ menu kinds (2.6) filter the rows by extension-based kind (`engine/DocumentTypes.kt:84-92`). The chosen kind shows a `Check` icon in its row. "All files" removes the filter. It applies in search too.

### 3.6 The file menu (`FileMenu`)

`ui/desk/FileMenu.kt:66-150`. Opened from a row's ⋯, a long-pressed desk document card, or the desk Recent card. Shown by the shell when no document is open (`ui/ClearApp.kt:286`), keyed by the `FileMenuAt` value.

Glass: `GlassMenuLayout(anchor, width = 292 dp, maxHeight = 600 dp)`: the frosted popover growing beside the anchor (not the drip morph, `FileMenu.kt:88-90`). The `ghost` flag of `FileMenuAt` is not read by `FileMenu` (looked at `FileMenu.kt:87-102`).

Body, top to bottom (`FileMenu.kt:91-150`):

1. 6 dp spacer.
2. File header row: padding start 14, end 8, top 6, bottom 10. `PaperThumb` 36 x 47 dp, corner 6 dp; 12 dp; name (`displayName`, `BodyStrong`, glass ink, 2 lines) over meta (when · size, `Caption`, ink 60 %); 6 dp; `StarToggle` 44 dp, filled variant. The star works in place and the menu stays open.
3. Quick actions row: padding 8 dp horizontal, 4 dp apart, four equal columns (`QuickAction`, `FileMenu.kt:152-166`): each clipped to a 16 dp rounded rect, press scale 0.88, 8 dp vertical padding; a 42 dp circle of the accent at 20 % (dark 30 %) with the icon 21 dp in the accent; 5 dp; label `Caption` ink 82 %, 1 line, centred.
4. 8 dp; a 1 dp divider in ink 10 %, 16 dp side padding; 4 dp.
5. Tool rows (`MorphMenuRow`, `ui/glass/MorphButton.kt:400-416`): padding 16 h / 11 v; label `BodyStrong` (Tomato if destructive, else glass ink), 1 line; icon 19 dp at the right (Tomato or ink 65 %).
6. 6 dp spacer.

Quick actions:

| Icon | Label | Accent | Action |
|---|---|---|---|
| `Share2` | `common_share` "Share" | Sky | `vm.shareFile(row)` |
| `Pencil` → Rounded.Edit | `common_rename` "Rename" | Grape | `vm.fileRenaming = row` (rename dialog) |
| `Printer` → Rounded.Print | `home_print` "Print" | Mint | `vm.printFile(row)` |
| `ExternalLink` → OpenInNew | `home_open_with` "Open with" | Tangerine | `vm.openWith(row)` |

Tool rows, in order:

| Label | Icon | Action | Shown when |
|---|---|---|---|
| `home_open_new_window` "Open in new window" | `SplitWindow` → Rounded.VerticalSplit | `vm.openInNewWindow(row)` | multi-window, or smallest width ≥ 600 dp |
| `common_tool_edit_pdf` "Edit PDF" | `FilePenLine` → Rounded.EditNote | `vm.openFor(row, Edit)` | always |
| `common_tool_read_aloud` "Read aloud" | `Speech` → Rounded.RecordVoiceOver | `openFor(row, ReadAloud)` | always |
| `home_export_as` "Export as..." | `FileOutput` → Rounded.FileUpload | `openFor(row, Export)` | always |
| `common_tool_compress` "Compress PDF" | `FileArchive` → Rounded.FolderZip | `openFor(row, Compress)` | always |
| `common_tool_set_password` "Set password" | `FileLock2` → Rounded.Lock | `openFor(row, Protect)` | always |
| `home_duplicate` "Duplicate" | `Copy` → Rounded.ContentCopy | `vm.duplicateFile(row)` | always |
| `common_save_copy` "Save a copy" | `FileDown` → Rounded.FileDownload | `vm.saveFileCopy(row)` | always |
| `home_remove_from_recent` "Remove from recent" | `CircleMinus` → Rounded.RemoveCircle | `vm.removeRecent(row.key)` | opened from Recent/Starred/desk (`recent = true`) |
| `common_delete` "Delete" (destructive, Tomato) | `Trash2` | `vm.fileDeleting = row` (delete dialog) | always |

Choosing (`FileMenu.kt:92-99`): the first choice wins; the menu closes (`onGone` → `vm.fileMenu = null`), and the action runs 220 ms later on the main looper, after the glass has folded away. While closing, all rows and the star are disabled (`shut`).

`openFor(row, tool)` remembers the tool and opens the file; once it is open the tool starts: Edit / Fill & Sign / Comment enter that viewer tool, Read aloud starts reading, Compress / Export / Protect / Crop open their tool screens, Organize opens the pages panel (`ui/AppViewModel.kt:3511-3536`).

### 3.7 Dialogs

All are `GlassDialog` (see `../components/glass-dialog.md`).

| Dialog | Title | Icon | Body | Buttons | Confirm does | Source |
|---|---|---|---|---|---|---|
| Clear recent | `home_clear_recent_title` "Clear recent files?" | `BrushCleaning`, destructive | `home_clear_recent_body` "The list of recent files is cleared. The files themselves stay where they are." | "Clear" / "Cancel" | `vm.clearRecents()` | `FilesScreen.kt:238-243` |
| Delete selected | plural `home_delete_files_title` "Delete %d file?" / "Delete %d files?" | `Trash2`, destructive | `home_delete_files_body` "They are removed from this phone." | "Delete" / "Cancel" | `vm.deleteFile` for each, clear selection | `FilesScreen.kt:244-251` |
| Rename | `common_rename` "Rename" | `Pencil`, accent Grape | `GlassTextField` prefilled with the name without ".pdf" (`DocumentTypes.title`), hint `home_enter_name` "Enter name" | "Done" (disabled if blank or starts with ".") / "Cancel" | `vm.renameFile(row, name)` | `ui/desk/FileMenu.kt:228-236` |
| Delete one | `home_delete_file_title` "Delete file?" | `Trash2`, destructive | `home_delete_file_body` "Are you sure you want to permanently delete '%1$s'?" (full file name) | "Delete" / "Cancel" | `vm.deleteFile(row)` | `ui/desk/FileMenu.kt:237-243` |

Body text style `Body` in `c.inkSoft`. The rename and delete-one dialogs are driven by `vm.fileRenaming` / `vm.fileDeleting` and drawn by `FileDialogs` from the shell, so they outlive the menu (`ui/ClearApp.kt:287`).

### 3.8 Recently Deleted / trash

There is none. Deleting removes the file at once (no trash folder, no undo). No "trash" or "recently deleted" exists in the source (searched `android/app/src/main` for `trash` and `recently deleted`, case-insensitive: only delete icons and actions). The single-file dialog says "permanently delete".

## 4. Interactions and motion

- List: plain `LazyColumn` scroll and fling.
- Rows press with the jelly press (scale 0.97). The ⋯ presses to 0.85, the star to 0.86, quick actions to 0.88.
- Long press on a row: `Feel.Bloom`, selection starts.
- File menu: frosted popover; rows fold back before acting (220 ms).
- ⋯ header menu: drip morph from the 40 dp button (`../components/morph-button.md`).
- Tab change: the glass tab blob moves (`../components/glass-tabs.md`).
- Empty heroes, panels, headers: no entry animation of their own besides the route push.
- No drag and drop, no swipe actions on rows.

## 5. State

| What | Where | Persisted |
|---|---|---|
| Tab (0 Recent, 1 Starred, 2 On device) | `rememberSaveable` | saved state (`FilesScreen.kt:85`) |
| Query | `rememberSaveable` | saved state (`FilesScreen.kt:86`) |
| Sort by name | `rememberSaveable` | saved state (`FilesScreen.kt:87`) |
| Kind filter | `rememberSaveable` | saved state (`FilesScreen.kt:89`) |
| Menu open, confirm dialogs | `remember` | no |
| Selection | `vm.selectedFiles` | no (`ui/AppViewModel.kt:3545`) |
| File menu, rename, delete | `vm.fileMenu`, `vm.fileRenaming`, `vm.fileDeleting` | no (`ui/AppViewModel.kt:3201-3206`) |
| Open-on-tab flags | `vm.filesShowLocal/Recent/Starred`, `vm.filesSearchFocus` | no |
| Recent list | `vm.recentList` ← `filesDir/recent.json` | yes |
| Local scan | `vm.localFiles`, `vm.scanning`, `vm.hasFileAccess` | scan result in memory; folder grants are persisted URI permissions (`ui/AppViewModel.kt:3350-3399`) |
| Starred sort | `vm.starSort` (0 date, 1 name), prefs `starSort` | yes, but no UI sets it (`ui/AppViewModel.kt:3336-3343`) |
| Recent searches | `vm.recentSearches`, prefs `recentSearches` | yes (see `13-recent-and-search.md`) |

## 6. Backend

Everything here is Kotlin/Android. The only engine call is the thumbnail (`engine/LocalFiles.kt:159`).

| Action | Implementation | Threading | Errors | Source |
|---|---|---|---|---|
| Scan On device | `LocalFiles.scan`: every persisted tree grant, breadth first, at most 20 000 entries and depth 8, skips dot-files, keeps openable types, de-duplicates by document id; plus the app's own PDFs from MediaStore (`MIME application/pdf` or name `%.pdf`); newest modified first | IO; at most every 30 s unless forced or empty | failures skipped silently | `engine/LocalFiles.kt:63-135`, `ui/AppViewModel.kt:3361-3372` |
| Add a folder | `OpenDocumentTree` starting at `primary:Documents`; `takePersistableUriPermission` read+write, else read; then forced scan | main | — | `MainActivity.kt:73`, `:141-143`, `engine/LocalFiles.kt:41-46`, `ui/AppViewModel.kt:3387-3392` |
| Stop listing | `releasePersistableUriPermission`; forced scan | main | — | `engine/LocalFiles.kt:48-53`, `ui/AppViewModel.kt:3394-3399` |
| Folder name | provider display name, else last path segment, else `files_folder_unnamed` "Folder" | — | — | `engine/LocalFiles.kt:55-61` |
| Share one / many | copy to a shareable place (`files.shareable` / `shareableAll`), `ACTION_SEND` or `ACTION_SEND_MULTIPLE` with clip data, read grant, system chooser | IO then intent | toast `common_file_unreadable` "The file couldn't be read." / `msg_files_unreadable` "The files couldn't be read." | `ui/AppViewModel.kt:3551-3579`, `:604-627` |
| Print | local file (or working copy) → activity `PrintManager` with a `PrintDocumentAdapter` | IO | toast "The file couldn't be read." | `ui/AppViewModel.kt:3581-3586`, `MainActivity.kt:224-229` |
| Open with | `ACTION_VIEW` with the file's MIME and read grant, through the chooser | IO | toast | `ui/AppViewModel.kt:3604-3610` |
| Open in new window | `DocumentWindowActivity`, `ACTION_VIEW`, flags read grant, NEW_DOCUMENT, MULTIPLE_TASK, LAUNCH_ADJACENT | main | — | `ui/AppViewModel.kt:3588-3602` |
| Rename | Office files keep their extension; `DocumentFiles.safeName`. `file://`: `File.renameTo` (fails if the target exists: `msg_rename_exists` "A file named %1$s is already there."; else `msg_rename_failed`), Recent entry replaced, bookmarks moved. MediaStore: update `DISPLAY_NAME` (else `msg_rename_not_here` "This file can't be renamed here."), Recent name updated. Other providers: `DocumentsContract.renameDocument`, Recent entry replaced, bookmarks moved. Then refresh recents and force a scan | IO | toast with the error | `ui/AppViewModel.kt:3612-3651`, `engine/UserBookmarks.kt:66-72` |
| Duplicate | copy to cache, `saveToDownloads("<name> copy.pdf")`; toast `msg_duplicated` "Duplicated as %1$s in Downloads" with action "Open"; force a scan | IO | "The file couldn't be read." | `ui/AppViewModel.kt:3653-3662` |
| Save a copy | `CreateDocument("application/pdf")` picker with the file name; write back to the chosen URI; toast `msg_saved_copy` "Saved a copy" | IO | toast with the error | `ui/AppViewModel.kt:3664-3682`, `MainActivity.kt:68`, `:109` |
| Delete | `file://`: `File.delete`; MediaStore: `ContentResolver.delete`; else `DocumentsContract.deleteDocument`. Removed from Recent. Toast `msg_file_deleted` "%1$s deleted" or `msg_delete_failed` "The file couldn't be deleted." Then refresh and force a scan | IO | toast | `ui/AppViewModel.kt:3684-3702` |
| Remove from recent / clear recent | see `13-recent-and-search.md` | IO | — | `ui/AppViewModel.kt:3483-3500`, `:3567-3572` |
| Star | `RecentFiles.star` | IO | — | `ui/AppViewModel.kt:882-892`, `engine/RecentFiles.kt:51-68` |

Pickers that fail to launch show `main_error_no_app` or `main_error_not_allowed` (`MainActivity.kt:172-180`).

## 7. Edge cases

- No folders granted: On device explains and offers "Add a folder".
- Android cannot grant the whole Download folder (the body text says so).
- Huge folders: scan stops at 20 000 entries, depth 8 (`engine/LocalFiles.kt:28-30`).
- A folder added twice or nested: files listed once (`engine/LocalFiles.kt:96-97`).
- The same file known by two URIs (opened from another app, found on the phone): stars match by name and size (`ui/AppViewModel.kt:3459-3469`); search shows it once (`ui/AppViewModel.kt:3471-3476`).
- A file gone or unreadable: share / print / open with show a toast.
- Password PDFs: no thumbnail (placeholder); opening asks for the password in the viewer.
- Rename to an existing name or a name starting with "." : blocked (dialog button disabled, or error toast).
- Delete is permanent (3.8).
- A document opened from Files: Files' Back handlers step aside (`FilesScreen.kt:113-116`).
- Process death: tab, query, sort and kind survive; selection and menus do not.

## 8. Screenshots

To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| `LazyColumn` of panels and rows | `scroll` + `list` | lazy list with keyed items |
| `ScreenHeader` | custom (text + `button`) | eyebrow, display title with glow shadow |
| `GlassBackButton`, `HeaderGlassButton` | `button` (round glass) | |
| Search capsule | `search` + `text_edit` | candy cursor colour, clear button, IME Search action |
| `GlassTabs` | `segmented` or `tab_bar` | jelly blob lens, per-tab accent |
| `WashPanel` | `panel` | 28 dp continuous corners, gradient rim |
| `FileListItem` | `list` row + `press` | long press to select |
| `StarToggle` | `toggle`? | MISSING: pop + twist animation, Lemon well |
| ⋯ header menu | `menu` (morph) | drip morph |
| `FileMenu` | `popup` / `menu` | MISSING: popover with a header row and a 4-up quick action grid, delayed action after fold |
| `GlassDialog` + `GlassTextField` | `dialog` + `text_edit` | confirm enable state |
| `EmptyHero` | `image`/custom paint | |
| SAF pickers, persisted grants, MediaStore, share/print/open-with intents | MISSING (platform) | need Android bridges |
| Thumbnails | `image` + engine `file_thumbnail` | disk + memory cache |
