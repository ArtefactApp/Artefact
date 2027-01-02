# PARITY 1: Home, Files, Tools, Settings, Glass and motion, Onboarding, Mascot, Languages

Audit of the current Kotlin app (`android/app/src/main/java/com/chethan616/clearpdf/`, newer than the docs) against the
Rust rebuild (`rust-app/app/src/`). Read-only audit, 2026-12-24.

Legend: ✅ done (a note says where the look or motion intentionally follows rust-glass) · 🟡 partial · ❌ missing.
Kotlin refs are files under `ui/` unless a doc section is given. Rust paths are under `rust-app/app/src/`.
Data note: Home, Files and Settings read `mock::Data`; `backend/sync.rs` keeps `data.documents` / `data.recents` in step with
the real library on desktop. Folders, notes and the desk order persist through `store.rs`.

## 1. App shell and navigation (doc 00)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Routes: Home, Today, Thoughts, Files, Tools, Settings, Glass and motion, Onboarding | ClearApp.kt:168-200, doc 00 §4.1 | ✅ | shell.rs |
| Back stack, Back goes Files/Tools to Home, desk page back, Esc closes selection/search first | ClearApp.kt:168-174, doc 00 §4.5 | ✅ | shell.rs, screens/files/mod.rs:115 |
| Screen transition: slide on the screen curve, both pages cached layers | ClearApp.kt route host, doc 00 §4.2 | ✅ (rust-glass curve and duration from theme) | shell.rs |
| Wallpaper mood per route (Welcome, Settings, Note, Today, Thoughts, Files, Tools, Desk), fades between | ClearApp.kt:193-200, doc 00 §2.4 | ✅ | wallpaper.rs |
| Wallpaper kinds: Aurora, Liquid, Gallery picture | SettingsScreen.kt WallpaperPicker | ✅ `wallpaper.rs` draws Aurora (mood per route), Liquid (the Kotlin jpgs, cropped) and the Gallery picture (kept as `wallpaper-<n>.jpg`, shade under the dark theme like `customShade`); Clean = one flat colour (Kotlin canvas); choice and picture kept in `prefs`; failure toast "Couldn't use that picture"; the tiles show the real pictures | wallpaper.rs, screens/settings/ |
| Toasts (GlassToast with action button, e.g. "Voice note saved" + Name it) | ClearApp.kt:314 | ✅ rust-glass toast_with_action (6 s; Kotlin 8 s needs a library change) | lib.rs ctx.toast |
| Document reveal (card rises into the viewer, desk waits to re-sort) | ClearApp.kt reveal, doc 00 §4.3 | ✅ document rises out of the touch (scale 0.3 to 1, corners 44 to 0, fade), desk stays; falls back on Back (rust-glass `cached_layer_scaled`) | shell.rs |
| Cards hold order while a document moves over the desk (`deskStill`) | HomeScreen.kt:236-240 | ✅ the desk is not redrawn while the document covers it | n/a |
| PDF tabs (several open documents, tab sheet, PdfTab picker) | viewer/PdfTabSheet.kt, MainActivity.kt:102-179, ToolScreens FilePickKind.PdfTab | ✅ built in the viewer lane (screens/viewer/tabs.rs, Data::pdf_tabs, tab-count button) | screens/viewer/tabs.rs |
| Open in new window (split screen / tablet) | FileMenu.kt:149 | ✅ menu row from 600 pt wide opens `WindowActivity` (`host::open_window`) (needs a phone test) | screens/files/menu.rs:108 |
| Launcher shortcuts (Quick to-do, Open files) | res/xml/shortcuts.xml | ✅ | launch.rs:231, host.rs:122 |
| Quick Settings To-do tile | todo/QuickTodoTile, SettingsScreen.kt:204 | ✅ the Android tile opens the floating Quick to-do (needs a phone test) | rust-app/android (QuickTodoActivity), screens/todo/quick.rs |
| Home-screen widgets (To-Do, Notes, Recent, Starred) | widget/, doc 73 | ✅ built (rendered glass cards, instant ticks); a locked note shows its title and "Locked" only (needs a phone test) | widgets.rs, rust-app/android ArtefactWidgets.kt |
| Open-with / share intents into the app, Quick Preview card | MainActivity.kt openFromIntent, preview/ | ✅ `DocBridge` takes VIEW and SEND, Quick Preview card for VIEW (needs a phone test) | screens/quick_preview, launch.rs |
| App lock (fingerprint / PIN on start) | Settings lock_app, ClearApp.kt | ✅ Rust side: with the switch on, a full-screen cover and `host::authenticate("Unlock Artefact")` at start; Unlock asks again; Java answers `auth` (untested on a phone) | screens/settings/app_lock.rs, lib.rs |
| Keyboard shortcuts in the viewer (setting) | doc 00 §4.6, AppViewModel.viewerKey | ✅ keys run only while the setting is on (screens/viewer/keys.rs); `lib.rs` also queues them as `ViewerKey` in `Data::viewer_keys` (`take_viewer_keys`), which the viewer does not drain yet (capped at 16) | screens/viewer/keys.rs, mod.rs, lib.rs, mock.rs |
| Keep screen on (setting, 30 min idle) | doc 00 §4.7, MainActivity | ✅ documents keep the screen on until 30 min without a touch: the viewer (`keep_awake`) and `lib.rs` for a viewer, sheet, Word or pages screen (`host::keep_screen_on`; the two overlap) | screens/viewer/mod.rs keep_awake, lib.rs |
| Tablet / wide layouts: desk columns follow width, Tools columns follow width | HomeScreen deskColumns, ToolsScreen WideTile | ✅ desk columns(), Tools columns follow width (2 to 6, max 1100), Files list centred (max 760); Settings is Codex's | screens/home/mod.rs:40, screens/tools/mod.rs, screens/files/mod.rs |
| RTL, TalkBack labels, large font | doc 00 §7 | 🟡 `Theme::rtl` stays off: with it on, `Ui::padded` in rust-glass does not mirror and screen titles and section labels are cut off at the right edge (library fix needed). Some `ui.access` labels. TalkBack needs an Android accessibility adapter and large font a text scale, both in rust-glass | kit/ |

## 2. Onboarding (doc 01) and What's new

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Four pages on the sky: Hello (WELCOME TO Artefact + date card + Thought of the day), One desk, Real PDF tools, Our promise | onboarding/Onboarding.kt Hello, OneDesk, PdfTools, Promise | ✅ | screens/onboarding/pages.rs |
| Cards fly in with spring + fade once the page is mostly on screen; lean while swiping | Onboarding.kt | ✅ | screens/onboarding/fly.rs |
| Tilted cards | Onboarding.kt tilt | 🟡 upright: rust-glass glass is axis-aligned; a rotated card would need one full-screen cached layer per card (rotation in the layer shader), too heavy for the fly-in; `tilt` kept | screens/onboarding/fly.rs |
| Page dots capsule, Skip (fades on last page), Continue tinted by page, Get started on last | Onboarding.kt Dots, welcome_skip/next/start | ✅ | screens/onboarding/mod.rs:111-149 |
| Finish: onboarded flag, distortion wave from the button, desk opens as it passes | Onboarding.kt | ✅ (rust-glass DistortionWave) | screens/onboarding/mod.rs:35 |
| Choose a theme card / Customize your toolbar card (toolbar cards on the pages) | Onboarding.kt | ✅ as drawn cards | screens/onboarding/cards.rs |
| Seed content on first run (seed note and list titles) | Onboarding.kt seed_note_title, seed_list_* | ✅ a first start shows the Welcome on an empty desk; finishing it seeds the Kotlin note and list (`store::seed_notes`, Kotlin strings in the app's language); `onboarded` is kept | store.rs, lib.rs `keep_in` |
| Page-change haptics (Tick/Tap/Confirm/Fall) | Onboarding.kt Feel.* | ✅ Tick on page change, Tap on Continue, Confirm on Get started, Fall on Skip; mascot tap plays Rise | screens/onboarding/mod.rs |
| Back on the welcome leaves the app | doc 00 §4.5 | ✅ | shell.rs |
| Show the welcome again (Settings) | Settings settings_show_welcome | ✅ | screens/settings/mod.rs:246 |
| What's new screen | none: no WhatsNew in the Kotlin tree (checked 2026-12-24, no source, strings or route) | ✅ n/a | n/a |

## 3. Mascot (doc 02)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| 18 bot bodies with glossy light (key light, belly shade, rim) | mascot/MascotShapes.kt | ✅ (CPU-rasterised once) | kit/mascot.rs, kit/mascot_bodies.rs |
| Moods: Idle, Thinking, Working, NeedsYou, Happy, Sad, Sleeping | Mascot.kt:63 | ✅ all seven moods (face drawn per mood, Kotlin gaze per mood) | kit/mascot.rs |
| Breathing, hop now and then (Happy), jump + squash + thud on tap, tap haptic | Mascot.kt, LocalMascotHop | ✅ (Feel::Rise on tap) | kit/mascot.rs:305-340 |
| Face: blink, eye look-around, blush, sparkles | MascotFace.kt | ✅ lively moods are drawn as three cached layers (body, cheeks and mouth, eyes): the eyes shut by squashing (blink every 2 to 5 s, odd double blink), the face glances round on a spring (Kotlin timings, Thinking drifts up and aside); Happy and Sleeping keep their baked arcs | kit/mascot.rs |
| Mascots on desk empty states (flower, clover, ghost, cloud, pill, star) | HomeScreen.kt:565 DeskEmpty | ✅ bot per shelf, Idle/Happy mood (other moods missing, see above) | screens/home/mod.rs:893 |
| Mascots on Files empty states | FilesScreen EmptyHero (Kotlin draws three tilted papers, no mascot) | ✅ glass disc (no rotated layers in rust-glass) | screens/files/empty.rs |
| Mascot on What's new / Welcome pages | WhatsNew.kt, Onboarding.kt PagedMascot | ✅ What's new opens with the star bot; Welcome has two bots (flower, star) | screens/onboarding/cards.rs:79 |

## 4. Home desk (doc 10)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Header: Artefact mark + four-dot menu | HomeScreen.kt:431 DeskHeader | ✅ | screens/home/mod.rs:218 |
| Menu item Today | HomeScreen.kt:450 | ✅ | mod.rs:240 |
| Menu item Thought of the day | :451 | ✅ | mod.rs:244 |
| Menu item Files | :452 | ✅ | mod.rs:244 |
| Menu item Saved links (screen with folders, add/edit/delete, preview, copy, retry, invalid-URL errors) | :453, desk/SavedLinksScreen.kt | ✅ `Route::SavedLinks` (desk menu): folders and links, Add link / New folder, per row Copy, Edit, Move to folder, Delete (+ rename/delete folder), invalid-address hint, empty mascot; text from the i18n table. Row menu has Preview link and Open with (Android: host command `openurl?choose=1&url=` answered in HostBridge.java with Intent.createChooser) | screens/home/links.rs |
| Menu item Tools | :454 | ✅ | mod.rs |
| Menu item Import audio (picker, makes a voice card) | :455, vm.pickAudio | ✅ picker (`host::pick_files "audio"`) copies the file into a voice card | mod.rs import_audio |
| Menu item Settings | :456 | ✅ | mod.rs |
| Menu item Recently Deleted (with count) | :457, desk/RecentlyDeletedDialog.kt | ✅ | screens/home/mod.rs, files/actions.rs |
| Light/Dark theme toggle in the menu | n/a in Kotlin | ✅ Rust extra | mod.rs:252 |
| Big title per shelf, per-shelf font face (Kotlin `deskFace`), simplified-Chinese face | HomeScreen.kt:462-520 | ✅ (title slides up and fades, new rises in; one size for all) | mod.rs:291-374 |
| Chips: All, Notes, To-do, PDFs, Images, Audio, Folders | HomeScreen.kt:100 DeskFilter | ✅ All, Notes, Todo, Pdfs, Images, Audio + Word/Sheets/Slides shelves; Folders chip after Notes while there is a folder (`Data::desk_categories`), its shelf lists the folders | mock.rs, screens/home/model.rs, mod.rs |
| Chip row edge fade, chips fuse like dock drops while moving, Tick haptic on pick | :549 chipRowFade | ✅ | mod.rs:383-440, kit/chips.rs |
| Chips from Settings > Home categories, order, hide; filter falls back to All when hidden | HomeScreen.kt:218-223 | ✅ | mod.rs:420 |
| Long-press a chip: Hide this category / Arrange categories | n/a in Kotlin | ✅ Rust extra | mod.rs:395 |
| Swipe the desk sideways to change chip (Tick haptic) | DeskCategorySwipe.kt | ✅ swipe_shelf (not RTL aware) | mod.rs |
| Cards rise in when desk or chip first shows them (not while scrolling), 700 ms | HomeScreen.kt:262-267 | ✅ | mod.rs intro_start |
| Staggered bento, 2 columns, tablet columns follow width | HomeScreen.kt:290 deskColumns | ✅ | mod.rs:40-47 |
| Chip change scrolls to top | :257 | ✅ | mod.rs:432 |
| Card: Note (title, body, date, pinned) | Cards.kt | ✅ | cards.rs:472 |
| Card: To-do (ticks live on the card) | Cards.kt | ✅ | cards.rs:351 |
| Card: Mind map preview | Cards.kt | ✅ | cards.rs:535-563 |
| Card: Voice (play/pause inline, waveform, Tap/Fall haptics, one plays at a time) | Cards.kt, DeskAudio.kt | ✅ | cards.rs:631-800 |
| Card: Picture (Images shelf) | Cards.kt, HomeScreen.kt:351 | ✅ | cards.rs |
| Card: Files collection, PDFs collection (art) | HomeScreen.kt:358-359 | ✅ | cards.rs:951, home/art.rs |
| Card: Recent stack | Cards.kt | ✅ | cards.rs:974 |
| Card: Highlights (note pictures), Snapshots (scans) | HomeScreen.kt:168-171 | ✅ | cards.rs |
| Card: document (Doc) on the PDFs shelf, opens the right screen per kind | HomeScreen.kt PDFs filter | ✅ | cards.rs:1003, mod.rs:466 |
| Card: Folder (count, icon) | DeskItem.Folder, DeskFolders.kt | ✅ pastel card, icon (line icon for the emoji), serif name, "N items" | home/cards.rs `folder` |
| Locked note card (title only, "Locked") | HomeScreen.kt:326 | ✅ title and "Locked" only | cards.rs:227 |
| Card order on All (notes, Recent at 1, folders at 2, Files at 3, Highlights 4, Snapshots 5, PDFs 6; pinned first) | HomeScreen.kt:168-182 | ✅ notes in a folder leave All | home/model.rs |
| Drag to reorder: long press lifts, others glide, edge auto-scroll, Press haptic on lift, Confirm on drop, order saved per shelf | DeskDrag.kt, HomeScreen.kt:285-305 | ✅ | mod.rs:55-77,744; store.rs |
| Resize a card: two fingers stretch or pinch it (two columns, taller), then its frame's edges and corners drag; others make room live, size kept per card | Artefact PR 329 (not merged in Kotlin) | ✅ Rust extra; not on a folder's page | home/resize.rs, mod.rs desk |
| Long-press menu for a note: Open | HomeScreen.kt:643 | ✅ | mod.rs:818 |
| ...Pin / Unpin | :640 | ✅ (Rust label "Pin to the top") | mod.rs:826 |
| ...Rename (voice notes, with name sheet) | :637, NameSheet :652 | ✅ Rename dialog (voice cards) | mod.rs voice_rename |
| ...Export voice note | :638 | ✅ `host::hand_file` share | mod.rs card_menu |
| ...Move to folder (picker unfolds where the menu was) | :641 | ✅ opens a picker sheet (rust-glass sheet in place of a menu-anchored unfold): folders with tick, New folder…, Take out of folder | home/mod.rs card_menu, folders/mod.rs |
| ...Copy text | :642 | ✅ | mod.rs |
| ...Lock / Unlock note | :646 | ✅ toggles `locked`; the note asks for the fingerprint on open | mod.rs, note/mod.rs:94 |
| ...Edit photo (note with picture) | :647 | ✅ opens the photo editor on the first picture | mod.rs card_menu |
| ...Delete (Reject haptic) | :648 | ✅ | mod.rs |
| Long-press a document card: file menu (shared with Files) | HomeScreen.kt, FileMenu.kt | ✅ | mod.rs:803, files/menu.rs |
| Long-press the Recent card: Open Recent | n/a | ✅ Rust extra | mod.rs:814 |
| Folder card long press menu (rename, change icon, delete) | DeskFolders.kt | ✅ Open, Rename, Change icon, Delete folder | folders/mod.rs `folder_menu` |
| Folder page: back, folder title, its notes then documents, own order, Take out of folder, empty state, deleted-in-other-window guard | HomeScreen.kt:211, folderItems, DeskFolders.kt | ✅ `Route::Folder`: Back, ⋯ menu, fitted Outfit title, cards fade in, long press Open / Move / Take out, drag a card to reorder (long press then move; notes then documents keep the order; no edge auto-scroll), mascot empty state, leaves when deleted | folders/mod.rs |
| Folder dialogs: New folder (name), Change icon (picture or glyph), Delete this folder? | folder_new, folder_icon_*, folder_delete_* | ✅ New / Rename dialog, icon sheet (16 glyphs or Choose a picture: photo picker, square crop kept in folder-icons, drawn on the desk card), Delete alert | folders/mod.rs, home/cards.rs |
| Empty shelf: hero text, button per shelf (Note, List, Open file, Photo note, Record, New folder) | HomeScreen.kt:593 | ✅ shelf bot (Kotlin moods) + text + button per shelf (Note, List, Open file via the picker, Photo note, Record starts the recorder, New folder) | mod.rs empty |
| Today page: greeting (Morning/Afternoon/Evening/Night), owner name above, Thought card, picture card, Daily Overview card (nothing left to do), menu | DeskPages.kt Today | ✅ | pages.rs |
| Today's picture card opens the Images shelf (`deskShelf`) | HomeScreen.kt:219 | ✅ | pages.rs:picture_card |
| Thought of the day page: deck of notes to swipe, Text/Images/Audios entries, Create new, empty "Nothing here yet" | DeskPages.kt Thoughts | ✅ | pages.rs:deck |
| Edge fade under bars, no scrollbars | ARCHITECTURE rules | ✅ | kit/ |
| Scan-a-QR web link result dialog (Leaving Artefact, Open link, Copy) | ScannedWebLink.kt, CreateDock.kt:271-297 | ✅ checked: the Kotlin dialog has the text, Copy text, Done, Save code and Open link (opens the browser at once; "Leaving Artefact" is only Settings' alert). Rust has all of them (Save code names the code into the library) | screens/qr/scanner.rs |

## 5. Create dock (doc 11)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Glass capsule at the foot: white + and a glass drop, drops fuse and part like split buttons | CreateDock.kt | ✅ (rust-glass look) | screens/home/dock.rs |
| + turns into a cross, Rise/Fall haptic on open/close | CreateDock.kt:337 | ✅ | dock.rs:281 |
| Fan item: New note | :464 | ✅ | dock.rs:135 |
| Fan item: To-do list | :465 | ✅ | dock.rs |
| Fan item: Mind map | :466 | ✅ | dock.rs:149 |
| Fan item: New folder (dialog, then it opens) | :468 | ✅ the folder dialog (screens::folders) opens, Create makes the folder and opens its page | dock.rs, folders/mod.rs |
| Fan item: QR scanner | :469 | ✅ | dock.rs:163, mod.rs |
| Fan item: My QR (sheet above keyboard) | :470 | ✅ | dock.rs:168,354 |
| Fan item: New scan | :471 | ✅ | dock.rs:169 |
| Fan item: Open file (system picker) | :472 | ✅ host::pick_documents | dock.rs:588 |
| Fan item: Photos to PDF | :473 | ✅ opens the tool screen | dock.rs |
| Fan item: Combine files | :474 | ✅ opens the tool screen | dock.rs |
| Fan cascade haptic (`cascade(10)`), items one after another, shrink on short phone | :476 | ✅ | dock.rs |
| Fan scrolls when too tall (verticalScroll) | :480 | ✅ shrinks to 640 pt, scroll not audited | dock.rs |
| Item hidden when its shelf is hidden (`needs`) | n/a | ✅ Rust extra | dock.rs |
| Second drop = voice recorder: capsule widens into time + live waveform + stop; + becomes cancel | CreateDock.kt:140-200, 547 | ✅ | dock.rs:298-345,667 |
| Recorder haptics: Rise start, Confirm save, Reject too short (<0.6 s) | CreateDock.kt:152,177,181 | ✅ | dock.rs:295-341 |
| No-mic error: Reject + "Couldn't record" toast | :158-159 | ✅ | dock.rs:311 |
| After save: toast "Voice note saved" with action Name it, naming sheet | :188, NameSheet | ✅ toast with Name it; the naming sheet (date and length, mic field with the name selected, Cancel / Save) | home/mod.rs voice_rename |
| Home shortcut beside +: Voice, Scan QR, New note, None (setting) | HomeShortcut, Settings "Home shortcut" | ✅ Voice, Scan QR, New note, None (Settings row cycles; kept across starts in the saved data) | dock.rs:290, screens/settings/mod.rs, store.rs |
| Customize dock (Settings) | Settings.kt:192 | ✅ Settings row opens the viewer toolbar arrangement sheet (Kotlin CustomizeDock arranges that same PDF dock; kept in ViewerPrefs::bar) | screens/settings/dock_page.rs, viewer/customize.rs |
| On Files tab the second drop becomes Search (focuses the search bar) | n/a (Rust design) | ✅ | dock.rs:452, files/mod.rs:78 |
| Back closes fan / cancels recording | doc 00 §4.5 | ✅ | dock.rs |

## 6. Files (doc 12) and Recent / search (doc 13)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Header: Back, title "Files" with count ("n files"), ⋯ button | FilesScreen.kt:158-171 | ✅ | screens/files/mod.rs |
| Search: capsule that stretches out of a button, clear button, IME Search, hint "Search your files" | SearchCapsule :342 | ✅ (rust-glass stretch; Kotlin shows a plain capsule) | mod.rs:246-290 |
| Results title with count, matches starting with the query first, newest first | FilesScreen.kt:131-134 | 🟡 grouped with count, starts-with first; bug: `Stamp` is now a time, so files/model.rs sorts oldest first (needs `Reverse(modified)`, also in the Starred and Device tabs) | files/model.rs |
| Search remembered as a recent search after 2 s with results | :143-148, vm.addRecentSearch | ✅ n/a: the Kotlin app stores them (`recentSearches`) but no screen lists them, so nothing is seen | n/a |
| Kind chips under the search | none in Kotlin: kinds are only in the ⋯ menu (FilesScreen.kt:225) | ✅ n/a | files/model.rs Kind |
| Tabs Recent / Starred / On device (glass tabs, accent colours), clears selection on change | :192-203 | ✅ | mod.rs:246 |
| Tabs hidden while searching | :192 | ✅ | mod.rs:258 |
| Recent grouped Today / Yesterday / This week / Earlier with counts; flat when sorted by name | :228-235 | ✅ | model.rs, mod.rs:300-340 |
| Starred tab list | :237 | ✅ | mod.rs |
| On device tab grouped by folder, "INTERNAL STORAGE" fallback, scans on open | :240-259 | ✅ mock-fed; desktop real via backend | model.rs |
| Places panel (On this device, Photos, Look in other folders) under Recent | :388 | ✅ | mod.rs:420-445 |
| Glass list panels of at most N rows, hairline from the name on | :310-330 | ✅ | mod.rs, rows.rs |
| Row: paper thumbnail, name, when, star toggle (Rise/Fall haptic), ⋯ file menu | FileListItem (Common.kt) | ✅ | rows.rs:100 |
| Row tap opens the document by kind; long press ticks / starts selection (Bloom) | FileListItem | ✅ | rows.rs:179 |
| Selection header: close, "n files selected", Share, Combine (>= 2), Remove from recent (Recent tab), Delete | SelectionHeader :373 | ✅ close, count, delete, Share (`share_many` answered in Java), Combine, Remove from recent (needs a phone test) | mod.rs:178-232 |
| ⋯ menu: Sort by date / name (tick), Reverse order (switch) | :270-275 | ✅ | menu.rs:more_rows |
| ⋯ menu: Show kind (8 kinds with tick) | :277-281 | ✅ | menu.rs:183 |
| ⋯ menu: Clear recent (Recent tab, with files) | :284 | ✅ | menu.rs, actions.rs |
| ⋯ menu: Add a folder, Refresh, Stop listing {folder} (On device) | :285-289 | ✅ (the folder picker offers the phone's sample folders) | menu.rs, mod.rs:155-170 |
| Dialog: Clear recent files? | :293-298 | ✅ | actions.rs |
| Dialog: Delete n files? (plural) | :299-306 | ✅ | actions.rs |
| Empty: Recent ("No recent files", Open file button) | :215 | ✅ | empty.rs |
| Empty: Starred | :237 | ✅ | empty.rs |
| Empty: On device without access (Add a folder), looking, nothing found | :241-255 | ✅ | empty.rs |
| Empty: no results (with body) | :211 | ✅ | empty.rs |
| Empty: nothing of this kind per kind, per tab, Show all types button | :215-234 | ✅ | mod.rs:364 |
| File menu header: thumbnail, name, when + size, star | FileMenu.kt:118-130 | ✅ | menu.rs:53-80 |
| File menu quick actions: Share, Print, Open with | :133-137 | ✅ (actions are toasts: share sheet, print dialog, app chooser) | menu.rs, actions.rs |
| File menu rows: Rename (dialog "Enter name", exists check) | :143 | ✅ | actions.rs |
| ...Copy filename | :144 | ✅ | menu.rs, actions.rs |
| ...Open in new window | :149 | ✅ `host::open_window` > `window` command > `WindowActivity` (new document task, launch adjacent); needs a phone test | menu.rs, host.rs |
| ...Edit PDF, Read aloud, Export as, Compress PDF, Set password | :150-154 | ✅ | menu.rs |
| ...Add to folder (picker unfolds from the menu) | :156 | ✅ sheet of the folders (tick, New folder…, Take out) on `put_file_in_folder`; a sheet, not unfolded from the menu | files/to_folder.rs |
| ...Duplicate (toast "Duplicated as ... in Downloads") | :159 | ✅ | actions.rs |
| ...Save a copy | :160 | ✅ | actions.rs |
| ...Remove from recent (Recent only) | :161 | ✅ | menu.rs |
| ...Delete: moves to Recently Deleted ("Move to Recently Deleted", body about 30 days) when recoverable, else permanent | :162, 240-257 | ✅ | files/actions.rs |
| Recently Deleted dialog: list, expires date, Restore, Erase (confirm), empty text | RecentlyDeletedDialog.kt | ✅ Kotlin's modal: name, "Recoverable until Jan 23, 2027", Restore + Delete permanently, confirm "Delete permanently" (Cancel/Delete), "No recently deleted files", Done; also in the Today and Thoughts menus | files/actions.rs, home/pages.rs |
| Rename dialog checks "A file named {name} is already there" | vm.fileRenaming | ✅ | actions.rs |
| File menu opens from Home cards too | HomeScreen.kt | ✅ | files/mod.rs:34 |
| Menu open/close haptics (Rise/Fall), morph from the button | FileMenu.kt | ✅ (rust-glass morph) | menu.rs |
| Recent keeps copies of files lent by other apps; "Keep copies" setting | Settings keep_copies | ✅ with Keep copies off, copies in `picked/` that are not in Recent, Starred, a folder or the tool in hand are deleted once a run (phone test needed) | files/mod.rs prune_copies |
| Documents on the Files list: Word, Sheets, Slides, mind maps, pictures (every file Artefact opens) | FilesScreen.kt:244 | ✅ via Kind and DocKind | model.rs |
| Search also over Starred / On device sources | vm.searchFiles | ✅ | model.rs |

## 7. Tools (doc 14)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Header with Back and title "Tools" (tools title face) | ToolsScreen.kt:80 | ✅ | screens/tools/mod.rs |
| Chips All / Read / Create / Edit / Convert filter, edge fade | :32-38, 87-90 | ✅ | tools/mod.rs:91 |
| Two-column bento with uneven heights (196/144/168/144...), phase per column | :41, 132 | ✅ | tools/mod.rs, tile.rs |
| Tinted glass tile, glyph turned and cropped by the corner, big name, "about" line on tall tiles | ToolTile | ✅ (glyph tilt uses rust-glass limits) | tile.rs |
| One word size for every tile (fits the longest word) | :119-129 | ✅ | tools/mod.rs |
| Clean appearance: plain solid list rows with icon, name, about | :99-114 | ✅ reads `data.prefs.clean`: rows in a 640 px column, Outfit title; Files hairlines start at the panel edge (search capsule stays glass) | n/a |
| Tool: Edit PDF | Common.kt:88 | ✅ | catalog.rs |
| Tool: Fill & Sign | :89 | ✅ | catalog.rs |
| Tool: QR codes (Codes screen: scan, maker, batch, organizer, frames, logo) | :112 Codes | ✅ tile (third, as Kotlin) opens the Codes screen; batch, designs, frames, logo are in screens/qr | tools/catalog.rs |
| Tool: New scan | :87 | ✅ | catalog.rs |
| Tool: Combine files | :93 | ✅ | catalog.rs |
| Tool: Split PDF (single pages, every n pages, at bookmarks) | :97 | ✅ tile and screen | tools/catalog.rs, tool_screens/split.rs |
| Tool: Add comment | :90 | ✅ | catalog.rs |
| Tool: Read aloud | :91 | ✅ | catalog.rs |
| Tool: Organize pages | :94 | ✅ | catalog.rs |
| Tool: Compress PDF | :98 | ✅ real engine | catalog.rs |
| Tool: Export PDF | :99 | ✅ real engine | catalog.rs |
| Tool: Crop pages | :95 | ✅ real engine | catalog.rs |
| Tool: Encryption (set / remove password) | :101 | ✅ real engine | catalog.rs |
| Tool: Create PDF (incl. text to PDF) | :92, :106 | ✅ | catalog.rs |
| Tool: Edit photo (picks a photo) | :102 | ✅ the picker (images) opens the picture in the editor as a copy of its own (`photo_editor::open_file`); the edited one also goes to Downloads | tools/mod.rs |
| Tool: PDF to text, Find fields, Photos to PDF tile | :103-108 | ✅ same as Kotlin: dock items only | n/a |
| Tools needing a PDF open a picker then the tool | `toolForFile` | ✅ system file picker (`pick_files` tag `tool`), then the tool on that file; Combine picks several and opens on them; Edit PDF, Fill & Sign and Add comment start their viewer tool (`Data.start_tool`); the file menu's Edit PDF, Read aloud, Export, Compress, Set password open on that file; tests skip the picker | tools/mod.rs, files/actions.rs |

## 8. Settings (doc 20)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Header "Settings", root page with pages sliding over it (language, read aloud, categories, licences) | SettingsScreen.kt:100,169 | ✅ | screens/settings/mod.rs:150-200 |
| Look & feel: Theme (Auto / Light / Dark tiles with pictures) | ThemePicker | ✅ | mod.rs, pickers.rs |
| Look & feel: App appearance (Liquid Glass vs Clean) | AppearancePicker, vm.cleanAppearance | ✅ two rows; Clean = solid surfaces (Reduce transparency on) and hides the wallpaper picker | mod.rs |
| Look & feel: System font toggle | settings_system_font | ✅ the System tile of App font; Outfit, Plus Jakarta Sans and the phone's face are applied to every text (`kit::fonts::apply`) and kept | mod.rs, pickers.rs, kit/fonts.rs |
| Look & feel: Toolbar labels | settings_toolbar_labels | ✅ switch, kept (prefs.toolbar_labels); the bars read it | mod.rs, mock.rs SettingsPrefs |
| Look & feel: Customize dock | settings_customize_dock | ✅ see Create dock | dock_page.rs |
| Look & feel: Home shortcut (Voice / Scan QR / New note / None) | settings_home_shortcut | ✅ row cycles, persisted | mod.rs |
| Look & feel: Home categories (show, order, move up/down) | settings_home_categories | ✅ (page "Categories", Move up/down) | pages.rs |
| Look & feel: To-do tile in Quick Settings | quick_todo_add_tile | ✅ row asks Android to add the tile (`quick_todo_tile`) (needs a phone test) | host_rows.rs |
| Look & feel: Reduce transparency | settings_reduce_transparency | ✅ in Glass and motion (Accessibility) | glass_motion/lab.rs |
| Look & feel: App language (page, system default, note value) | settings_language | ✅ page with the 12 languages, system default names the phone's language, value on the row, switch without restart (`i18n::choose`, kept in prefs); only Settings, What's new and the seed cards are translated so far | pages.rs, data.rs, i18n.rs |
| Look & feel: Liquid glass & motion row with "preset · preset" value | settings_glass_motion | ✅ | mod.rs:236-240 |
| Look & feel: Haptic feedback toggle | settings_haptics | ✅ | mod.rs:245 |
| Personalization: Your name (dialog, shown above Today's greeting) | settings_your_name | ✅ | dialogs.rs |
| Personalization: App lock | lock_app | ✅ switch, cover and prompt on return (`SettingsBridge`) (needs a phone test) | mod.rs, host_rows.rs |
| Personalization: Wallpaper picker (Aurora, Liquid, Gallery) | WallpaperPicker | ✅ the Gallery tile asks for a picture every time (phone: photo picker, desktop: file dialog) and sets Gallery on success; drawn by wallpaper.rs | mod.rs, host_rows.rs, wallpaper.rs |
| Home: Documents only (hide notes etc.) | n/a in Kotlin | ✅ Rust extra | mod.rs:272 |
| Reading: Text recognition language + import language file / remove model | ocr_language, ocr_import_* | ✅ page: English, imported models, Remove, Import (file picker, kept in ocr/); engine use of the model not wired | pages.rs |
| Reading: Read aloud language | settings_read_aloud_language | ✅ the languages of the phone's speech engine by name, kept as a language tag; Voice settings opens Android's (needs a phone test) | pages.rs |
| Reading: Open PDFs in night mode | settings_open_in_night_mode | ✅ documents open in the chosen mode; turning it in the viewer keeps the choice | mod.rs, viewer/mod.rs |
| Reading: Quick Preview toggle | settings_quick_preview | ✅ | mod.rs |
| Reading: Preferred apps for Quick Preview | preview_preferred_apps | ✅ row (when Quick Preview is on) opens the app picker (`configurePreferredApps`) (needs a phone test) | mod.rs |
| Reading: Keep copies of opened files | settings_keep_copies | ✅ (row only) | mod.rs |
| Reading: Open button in documents | settings_open_button | ✅ Open takes Share's place; holding it shares | viewer/bars.rs |
| Reading: Separate PDF cards in Android Recents | settings_pdf_recents_cards | 🟡 switch and pref only. A card per PDF needs several windows in one process (rust-glass runs one event loop per process, and processes would overwrite each other's store) | mod.rs |
| Reading: Keep the screen on | home_keep_screen_on | ✅ row and behaviour (30 min idle; section 1) | mod.rs, lib.rs, viewer/mod.rs |
| Reading: Show the status bar in documents | home_status_bar_in_documents | ✅ the viewer hides the status bar unless on and the bars show (host command status_bar?hidden=; Java side to answer) | viewer/mod.rs, host.rs |
| Reading: Show the number of search results | home_search_count | ✅ (row) | mod.rs |
| Reading: Keyboard shortcuts | home_keyboard_shortcuts | ✅ read by the viewer | mod.rs |
| Forms: Your name on comments (dialog, hint) | home_author_title | ✅ | dialogs.rs |
| Forms: Offer words you used before (toggle) | home_offer_suggestions | ✅ | mod.rs |
| Forms: Clear suggestions (toast "Suggestions cleared") | home_clear_suggestions | ✅ | mod.rs |
| Export library (ZIP of notes, folders, media; locked notes excluded) | settings_export_library | ✅ stored ZIP saved to Downloads (notes.json, folders.json, media/), scope note | export.rs |
| About: What's new | whatsnew_row | ✅ page with the release notes (no Try it buttons) | whatsnew.rs |
| About: Show the welcome again | settings_show_welcome | ✅ | mod.rs:246 |
| About: Report a problem (Leaving Artefact alert, then browser) | home_report_problem, home_leaving_* | ✅ | dialogs.rs |
| About: Source code | home_source_code | ✅ | mod.rs |
| About: Built with open source (licences page grouped: Interface, Platform, Document engines, Icons and art, Typefaces, Data; tap opens source) | licences_* | ✅ | pages.rs, data.rs:185 |
| Footer: Artefact, "Version x (engine y)" tap copies ("Version copied"), credits, legal notice | AppFooter | ✅ | mod.rs:272-298 |
| Settings back: sub-page > root > close | SettingsScreen.kt:100 | ✅ | mod.rs |
| Persistence of settings (theme, quick preview, glass look) | AppViewModel prefs | ✅ theme, Quick Preview and glass look in prefs.txt (the Quick Preview card reads it); every other choice (switches, language, App font, wallpaper and picture, Home shortcut, your name, name on comments, OCR models, welcome seen) in `artefact-data.json` (`store.rs`, test `settings_survive_a_restart...`) | launch.rs, store.rs |

## 9. Liquid glass & motion (doc 21)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| Stage of controls to try (Press me, buttons move the way you set them) | GlassMotionSettings.kt | ✅ | glass_motion/mod.rs |
| Glass presets: Default / Clear / Crystal / Frosted / Lite, Custom name, fine-tune sliders (Frost, Depth, Lens strength/depth, Tint, Prism edge, Rim light, Brightness, Bloom) | :Glass | ✅ (rust-glass Material Lab, richer than Kotlin) | glass_motion/lab.rs |
| Adaptive luminance switch | AdaptiveInk.kt | ✅ ("Adapt glass to background") | lab.rs |
| Button motion presets (Calm, Normal, Bouncy, Jelly) + Speed, Bounce, Stretch, Wobble | :Button motion | ✅ | motion.rs |
| Glass spring readout and graph (damping, stiffness, settles in), tap pauses | :Glass spring | ✅ | graphs.rs |
| Screen transitions: Standard, Emphasized, Ease in-out, Linear, draggable curve handles, Duration | :Screen transitions | ✅ | graphs.rs, motion.rs |
| Chip, Drawer demos (motion of chips and drawers) | :Chip, :Drawer | ✅ (Morph menus, Cascade, Long press demos) | motion.rs |
| Reset to defaults | :Reset | ✅ | mod.rs |
| Reduce Motion / Increase Contrast / Reduce Transparency switches | n/a / Settings | ✅ | lab.rs |
| Legacy glass switch, Advanced liquid glass | n/a (Rust only) | ✅ Rust extra | mod.rs |
| Look follows preset for all glass except slider/toggle thumbs | memory: glass-follows-preset | ✅ | lab.rs |
| Settings kept between starts and shared with Quick Preview process | launch.rs Look | ✅ | launch.rs:25 |

## 10. Languages (doc 22)

| Feature / UX detail | Kotlin reference | Rust status | Rust file |
|---|---|---|---|
| App language page: system default + list, selected tick, restart-free switch | SettingsScreen.kt:416, AppLocale.kt | ✅ 12 languages, tick, switches live (cached layers laid out again) | pages.rs |
| 12 shipped translations (ar, de, es, fr, it, pt, pt-BR, ru, tr, vi, zh-CN, night resources) | res/values-* | ✅ `i18n.rs` + `tools/gen_i18n.py` read the Kotlin strings.xml of the 12 languages; notes, tools, QR, audio, mind map, sheet, Word and settings strings that Kotlin has go through `tr`; Arabic is not mirrored (see the RTL row). English still where Kotlin has no string, and in the Files, viewer and Home code where a literal is left | i18n.rs, screens/settings/ |
| Read aloud language page | :477 | ✅ system default, the engine's languages, loading and no-voice states, Voice settings (needs a phone test) | pages.rs |
| Plurals ("n files", "Delete n files?"), date formats per locale, RTL | strings.xml plurals | 🟡 `i18n::plural(key, n)` with CLDR rules, tested; dates follow the chosen language; Arabic is not mirrored. `Theme::rtl` stays off: with it on, `Ui::padded` in rust-glass does not mirror and screen titles and section labels are cut off at the right edge | i18n.rs |
| Per-app language via Android LocaleManager | AppLocale.kt:35-49 | ✅ Settings choice told to Android (`app_language`: LocaleManager 13+, base-context locale before); the phone's language reaches Rust as `ARTEFACT_LOCALE` from the activity; needs a phone test | i18n.rs |

---

## Counts (rows by status)

✅ 233 done, 🟡 5 partial, ❌ 0 missing (recounted 2026-12-30). The table and list below are older.

| Screen | ✅ | 🟡 | ❌ |
|---|---|---|---|
| 1. App shell and navigation (doc 00) | 5 | 9 | 5 |
| 2. Onboarding (doc 01) and What's new | 7 | 3 | 1 |
| 3. Mascot (doc 02) | 2 | 3 | 2 |
| 4. Home desk (doc 10) | 32 | 7 | 13 |
| 5. Create dock (doc 11) | 18 | 4 | 1 |
| 6. Files (doc 12) and Recent / search (doc 13) | 32 | 7 | 5 |
| 7. Tools (doc 14) | 18 | 3 | 2 |
| 8. Settings (doc 20) | 25 | 5 | 11 |
| 9. Liquid glass & motion (doc 21) | 12 | 0 | 0 |
| 10. Languages (doc 22) | 0 | 3 | 2 |
| **Total** | **151** | **44** | **42** |

## Prioritized missing / partial list

Priority 1 (visible gaps in the screens the owner uses most)
1. Folders: desk Folders chip, folder card, folder page (header, order, take out), folder card menu (rename, change icon, delete), "Move to folder" for notes, "Add to folder" for files. The data (`data.folders`, `store.rs`) and the New folder dialog exist; nothing shows a folder.
2. Recently Deleted: menu item with count, list dialog (Restore, Erase, expiry), and the Delete path in the file menu / selection becoming "Move to Recently Deleted" (backend already has `recently_deleted`, `restore`, `purge`).
3. Note long-press menu: Rename (voice), Export voice, Copy text, Lock / Unlock (with locked card), Edit photo, Move to folder; Reject haptic on delete.
4. Files: kind chips under the search, Reverse order switch, per-kind empty states with Show all types, Copy filename, Share in the selection header, file size in the menu header.
5. Saved links screen (header menu item, folders, add/edit/delete, preview, copy).
6. Desk swipe sideways to change chip (Tick haptic).
7. Naming a voice note after recording (toast action Name it + NameSheet) and toast actions in general.

Priority 2 (settings and shell)
8. Settings rows: App appearance (Clean vs Glass) and the Clean look of Tools / Files, Toolbar labels, Customize dock, full Home shortcut choice (Voice, Scan QR, New note, None), App lock, Open button in documents, Separate PDF cards in Recents, Preferred apps for Quick Preview, Text recognition language + import, Export library, Quick Settings To-do tile.
9. What's new screen and its Settings row.
10. Persist the in-memory Settings toggles (night mode, keep screen on, status bar, search count, keyboard shortcuts, suggestions, author name, owner name) beside theme in prefs.
11. Wallpaper Gallery picker and its error toast.
12. PDF tabs (several open documents, tab sheet) and the document reveal (card rises into the viewer).
13. Open file / Open in new window / Share / Print / Open with: real Android hooks instead of toasts (handoff item 3); Import audio picker.

Priority 3 (polish)
14. Mascot: moods Thinking, Working, NeedsYou, Sad, Sleeping, blink and look-around; use mascots on empty states (desk and Files) instead of glass discs.
15. Tools tiles: Split PDF, QR codes tile; Tools tablet column count; Tools "about" real picker flow.
16. Translations (12 locales), per-app language, plurals, RTL, TalkBack labels.
17. Tilted cards (needs rotation in rust-glass), home-screen widgets, QR extras (batch, organizer, frames, logo).
