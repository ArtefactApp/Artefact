# 60 Note editor (text notes and lists)

Source: `ui/notes/NoteEditor.kt` (424 lines), `notes/Notes.kt`, notes part of `ui/AppViewModel.kt` (2755-3194).
Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/` unless they start with `engine/` or `res/`.

The list form of this screen (kind `List`) is covered in more depth in `61-todo.md`. Mind-map notes are routed
away to `62-mind-map.md` (`ui/notes/NoteEditor.kt:112-115`).

---

## 1. Purpose

A full-screen editor for one note. The note has a big bold title, a date line, and either a body of
light Markdown (`**bold**` and `# ` headings, `notes/Notes.kt:27`) or a checklist (kind `List`), plus a row
of its pictures. A glass toolbar sits above the keyboard (`ui/notes/NoteEditor.kt:101-105`).

The screen shows when `vm.openNote` holds a note id. `ClearApp` routes to `"note:" + id`
(`ui/ClearApp.kt:170`) and draws `NoteEditor(vm, id)` (`ui/ClearApp.kt:205`). The wallpaper takes
`AuroraMoods.Note` (`ui/ClearApp.kt:181`).

### Entry points (everything that sets `vm.openNote`)

| Entry | Code |
|---|---|
| Dock "+" fan: New note / To-do list / Mind map | `ui/home/CreateDock.kt:392-394` -> `vm.newNote(kind)` (`ui/AppViewModel.kt:2976-2980`) |
| Desk card tap: list, text note, mind map | `ui/home/HomeScreen.kt:333`, `:341`, `:342` |
| Desk picture stack (not on the Images shelf) | `ui/home/HomeScreen.kt:347`, `:352` |
| Desk long-press menu ▸ Open | `ui/home/HomeScreen.kt:606` |
| Empty-desk buttons (New note, To-do list, Photo note) | `ui/home/HomeScreen.kt:570-578` |
| Thought of the day deck: front card tap or its pencil | `ui/home/DeskPages.kt:544`, `:576` |
| Thought of the day ▸ More ▸ New note; Create new pill | `ui/home/DeskPages.kt:264`, `:306-307` |
| Today ▸ Highlights picture card | `ui/home/DeskPages.kt:676` |
| Home screen widget (extra `EXTRA_OPEN_NOTE`) | `MainActivity.kt:208` -> `ui/AppViewModel.kt:3403-3408` (waits until notes are loaded) |
| Mind map preview ▸ "Make it a mind map" | `ui/notes/MindMap.kt:1362-1367` -> `vm.newMindMap` (`ui/AppViewModel.kt:2983-2988`) |

`newNote(Text)` creates an empty text note; `newNote(List)` creates a list with one empty item
(`ui/AppViewModel.kt:2978`); `newNote(Map)` creates a mind map (`ui/AppViewModel.kt:2977`).
The Photo note button also calls `vm.pickNotePhoto()` right after (`ui/home/HomeScreen.kt:576`).

### Exits

| Exit | What happens |
|---|---|
| System Back | `BackHandler { vm.closeNote() }` (`ui/notes/NoteEditor.kt:116`) |
| Glass Back button | `GlassBackButton({ vm.closeNote() })` (`ui/notes/NoteEditor.kt:150`). It fires after a 300 ms beat so the press shows (`ui/glass/Buttons.kt:162`, `:169-185`, `:325-335`) |
| More ▸ Delete | `vm.openNote = null; vm.notes.delete(id)` (`ui/notes/NoteEditor.kt:303`) |
| Note vanished (deleted elsewhere) | `vm.openNote = null` in a `LaunchedEffect` (`ui/notes/NoteEditor.kt:108-111`) |
| Toolbar ▸ Mind map | Not an exit: shows `MindMapScreen` in a `GlassOverlay` over the editor (`ui/notes/NoteEditor.kt:121-122`, `:290`) |
| Tap a picture | Opens the photo editor over everything (`vm.editingPhoto`, `ui/notes/NoteEditor.kt:254`, `ui/ClearApp.kt:238`) |

`closeNote()` (`ui/AppViewModel.kt:2990-3004`):
- sets `openNote = null`;
- if the note is a legacy "thought" note (`thought != 0`) never edited (`updated == created`), deletes it 700 ms later if it is still closed and still unedited (`ui/AppViewModel.kt:2994-3000`);
- otherwise `notes.prune(id)`: deletes the note if it is empty (`notes/Notes.kt:129-132`). Empty means blank title, blank body, no non-blank item, no images, no audio (`notes/Notes.kt:50`).

---

## 2. Layout

Back to front: the Aurora wallpaper (shared, not owned here), then a `LazyColumn` with the content, then
the toolbar Row floating at the bottom, then the More menu when open (`ui/notes/NoteEditor.kt:141-306`).

### 2.1 Scroll column

`LazyColumn(Modifier.fillMaxSize().imePadding(), contentPadding = start 24.dp, end 24.dp, bottom 140.dp)`
(`ui/notes/NoteEditor.kt:142-145`). Items, top to bottom:

| Key | Element | Values | Code |
|---|---|---|---|
| `top` | Status-bar spacer, then a Row with `padding(top = 14.dp)` | Back on the left, flexible spacer, More on the right | `:146-157` |
| | Back | `GlassBackButton`: 40 dp glass circle, `BackArrow` 16 dp, label `common_back` | `:150`, `ui/glass/Buttons.kt:323-335` |
| | More | `HeaderGlassButton`, 40 dp (`HeaderButtonSize`), icon `LucideIcons.Ellipsis` 20 dp, label `common_more_options` "More options"; its window bounds are kept as the menu anchor | `:152-155`, `ui/glass/Buttons.kt:305-311` |
| `title` | Title field (`BasicTextField`) | `padding(top = 34.dp)`, full width | `:159-181` |
| `date` | Last-edited line | `DateFormat.getDateTimeInstance(MEDIUM, SHORT).format(note.updated)`; `ClearType.Caption` (Outfit/app face, Normal, 11.5 sp / 15 sp, `ui/theme/ClearTheme.kt:296`), ink at 50 % alpha; `padding(top = 10.dp, bottom = 18.dp)` | `:182-187` |
| `body` (text notes) | Body field | see 2.3 | `:219-246` |
| one per item + `add` (lists) | Check rows and "Add an item" | see `61-todo.md` | `:188-217` |
| `images` (when the note has pictures) | Horizontal picture row | see 2.4 | `:248-265` |

### 2.2 Title field

| Property | Value | Code |
|---|---|---|
| Text style | `ClearType.Headline` copy: 34 sp, line height 40 sp, `FontWeight.ExtraBold` (800), colour `c.ink` | `:162` |
| Ink colours | light `#172033`, dark `#EEF1FF` | `ui/theme/ClearTheme.kt:87-88`, `:128`, `:153` |
| Cursor | `SolidColor(Candy.Sky)` = `#0A84FF` | `:163`, `ui/theme/ClearTheme.kt:35` |
| Keyboard | capitalization Sentences, IME action Next | `:164` |
| IME Next | List: focus the first item (creating an empty one when the list has none). Text: focus the body | `:165-172` |
| Hint | `notes_title_hint` "Title" (text) or `notes_list_title_hint` "List name" (list), same style, ink at 32 % alpha | `:174-179`, `res/values/strings.xml:1507-1508` |
| Auto focus | When the note opens empty, the title gets focus (keyboard up) | `:139` |

### 2.3 Body field (text notes)

| Property | Value | Code |
|---|---|---|
| Text style | `ClearType.Body` copy: 18 sp, line height 30 sp, ink at 86 % alpha | `:222` |
| Visual transformation | `MarkdownLite(c.ink)` (section 4.3) | `:224` |
| Keyboard | capitalization Sentences, multi-line, default IME action | `:225` |
| Size | full width, `heightIn(min = 220.dp)` | `:226` |
| Hint | `notes_body_hint` "Tap here to continue…", Body 18/30, ink at 38 % alpha, only while empty | `:229-232`, `res/values/strings.xml:1509` |
| "Reading" line | For a legacy unedited thought note: the same hint text again, 30 dp under the words; a tap appends `"\n\n"`, moves the cursor to the end and focuses the body. Pressable scale 0.98 | `:130-132`, `:233-242` |

### 2.4 Picture row

| Property | Value | Code |
|---|---|---|
| Container | `LazyRow`, `padding(top = 18.dp)`, `spacedBy(12.dp)`, keyed by file name | `:250-251` |
| Thumbnail | `NoteImage(name)`, 150 x 120 dp, clipped `RoundedRectangle(22.dp)`, pressable; decoded at most 720 px long side off the main thread, `ContentScale.Crop`, white 20 % behind while loading | `:254`, `ui/home/Cards.kt:340-363` |
| Tap | `vm.editingPhoto = id to name`: the photo editor (`63-photo-editor.md`) | `:254` |
| Remove button | 28 dp circle at top-end, 6 dp in, black 35 % fill, `LucideIcons.X` 15 dp white, description `notes_remove_picture` "Remove picture" | `:255-260` |
| Remove action | removes the name from `note.images` and saves; the file itself stays in the media folder | `:257` |

### 2.5 Toolbar

A Row at `Alignment.BottomCenter` with `navigationBarsPadding().imePadding().padding(bottom = 14.dp)`, so
it rides on top of the keyboard (`ui/notes/NoteEditor.kt:271-283`).

Drawing, in modifier order (`:272-280`):

| Layer | Value |
|---|---|
| Measure | `onGloballyPositioned`: writes `vm.noteBarSize` and `vm.noteBarBottom` (window px) for the dock morph |
| Hidden while the dock morphs | `graphicsLayer { alpha = if (vm.noteBarHidden) 0 else 1 }` |
| Glass | `Modifier.glass(Capsule, c.glass, blur = 3.dp, lensHeight = 14.dp, lensAmount = 26.dp)` (`ui/glass/Surfaces.kt:40-48`). `c.glass`: light white at 26 %, dark `#C9D2FF` at 11 % (`ui/theme/ClearTheme.kt:132`, `:157`) |
| Clip | capsule |
| Shade | `drawRect(c.capsule, alpha = 0.5f)`. `c.capsule`: light `#26324A` at 34 %, dark `#0B0C22` at 46 % (`ui/theme/ClearTheme.kt:136`, `:161`); then multiplied by 0.5 |
| Inner padding | 6 dp; children `spacedBy(8.dp)`, centred vertically |
| Icons fade | `graphicsLayer { alpha = iconsIn }`, `iconsIn` animates 0 -> 1 with `Fluid.quick()` (tween 260 ms, `Fluid.Ease`, `ui/glass/Motion.kt:168`) when `noteBarHidden` goes false (`:270`) |

Buttons (`ToolButton`, `:351-364`):

| Kind | Look |
|---|---|
| Primary (first button) | 56 dp white circle, pressable scale 0.86, icon 22 dp in `#1C2433`, semantics label |
| Others | `GlassCircle` 52 dp, `surface = white 14 %`, icon `GlassIcon` 21 dp white |

The icons are white in both themes: the bar is always the dark capsule glass.

Text note buttons, left to right (`:287-293`):

| # | Icon | Label id / English | Action |
|---|---|---|---|
| 1 primary | `LucideIcons.Bold` | `notes_bold` "Bold" | `body = toggleBold(body)` |
| 2 | `LucideIcons.Heading` | `notes_heading` "Heading" | `body = toggleHeading(body)` |
| 3 | `LucideIcons.Network` | `mindmap_title` "Mind map" | `mindMap = true` (the note drawn as a map, overlay) |
| 4 | `LucideIcons.Camera` | `notes_take_photo` "Take a photo" | `commit(); vm.takeNotePhoto()` |
| 5 | `LucideIcons.ImagePlus` | `notes_add_photo` "Add a photo" | `commit(); vm.pickNotePhoto()` |

List buttons (`:284-286`, then 4 and 5 above):

| # | Icon | Label | Action |
|---|---|---|---|
| 1 primary | `LucideIcons.Plus` | `notes_add_item` "Add an item" | append an empty item and focus it |
| 2 | `LucideIcons.BrushCleaning` | `notes_clear_done` "Clear ticked items" | drop ticked items; if none are left, one empty item |

### 2.6 Safe areas, keyboard, tablets

- Window: `adjustResize`, edge to edge (`AndroidManifest.xml:98-102`, `MainActivity.kt:82-86`).
- The column and the toolbar both use `imePadding()`; the toolbar also `navigationBarsPadding()` (`:143`, `:272`).
- Top inset: a `windowInsetsTopHeight(statusBars)` spacer inside the first list item, so the header scrolls away with the content (`:148`).
- Horizontal safe-drawing insets are applied by the screen host (`ui/ClearApp.kt:200`).
- No phone/tablet or landscape branch exists in `NoteEditor.kt` (no width checks in the file). Rotation does not recreate the activity (`configChanges` includes orientation, `AndroidManifest.xml:99`), so `remember` state survives.

---

## 3. Components

| Component | Kotlin | States and behaviour | Haptic | Accessibility |
|---|---|---|---|---|
| Back | `GlassBackButton` | glass press; acts after 300 ms beat; a second tap inside the beat is ignored (`ui/glass/Buttons.kt:169-185`) | `Feel.Tap` (GlassCircle default `tap`, `ui/glass/Buttons.kt:360`) | `common_back` |
| More | `HeaderGlassButton` -> `GlassCircle` 40 dp | opens `GlassMenu`; the button's glass grows into the menu (`ui/glass/Overlays.kt:358-362`) | Tap | "More options" |
| More menu | `GlassMenu(anchor, ...)` | items: Pin/Unpin (`LucideIcons.Pin`, `notes_pin` "Pin to the top" / `notes_unpin` "Unpin"), Share (`Share2`, `common_share` "Share"), Delete (`Trash2`, `common_delete` "Delete", destructive) (`:297-306`) | menu's own | item text |
| Title field | `BasicTextField` | empty hint; focus on open when empty | none | text itself |
| Body field | `BasicTextField` + `MarkdownLite` | empty hint; reading line | none | text |
| Picture | `NoteImage` + `pressable` | loading shows white 20 % box | `Feel.Tap` (`ui/glass/Surfaces.kt:184`, `:197`) | none set |
| Remove picture | Box + `pressable` | | Tap | "Remove picture" |
| Toolbar primary | Box 56 dp, `pressable(scale 0.86)` | | Tap | label |
| Toolbar others | `GlassCircle` 52 dp | | Tap | label |
| List rows | `ItemRow` | see `61-todo.md` | | |

There are no disabled, loading or error states on this screen. Bold and Heading do not show whether the
cursor is already in bold or a heading (they are plain toggles).

---

## 4. Interactions and motion

### 4.1 Bold (`toggleBold`, `:390-401`)

Selection `a = selection.min`, `b = selection.max`.
- If the two characters before `a` are `**` and the two after `b` are `**`: remove both pairs; new selection `(a-2, b-2)`.
- Else insert `**` at `a` and at `b`; new selection `(a+2, b+2)`. With no selection the cursor ends between `****`, so typing starts bold.

### 4.2 Heading (`toggleHeading`, `:403-412`)

Finds the start of the cursor's line (after the last `\n` before `selection.min`; 0 for the first line).
- Line starts with `"# "`: remove it, shift the selection back by 2 (not before the line start).
- Else insert `"# "` at the line start, shift the selection by 2.

Only one level exists in the editor. (`#`..`######` are read by the mind map outline parser, `ui/notes/MindMap.kt:329-334`.)

### 4.3 MarkdownLite rendering (`:366-388`)

A `VisualTransformation` with `OffsetMapping.Identity`: the text is never changed, only styled.

| Pattern | Style |
|---|---|
| `\*\*(.+?)\*\*` (non-greedy, single line because `.` does not match `\n`) | inner text Bold in `ink`; each `**` marker in ink at 22 % alpha |
| a line starting `"# "` | whole line ExtraBold, 24 sp, `ink`; the `"# "` in ink at 22 % |

Nothing else is styled: no italic, no bullet or numbered lists, no checkboxes in text notes, no links, no undo/redo
(the field is a plain `BasicTextField` with `TextFieldValue`, `:119`, `:220-221`).

### 4.4 Cursor, selection, magnifier

All platform defaults of Compose `BasicTextField`: drag handles, long-press word select, magnifier, the copy/paste
toolbar. Only the cursor colour is set (`Candy.Sky` for title and body, `:163`, `:223`).

### 4.5 Voice

There is no voice control in the editor. Voice memos are their own note kind (`NoteKind.Voice`, `notes/Notes.kt:21`),
recorded from the dock or imported (`ui/AppViewModel.kt:3028-3082`). The desk plays them on tap instead of opening
the editor (`ui/home/DeskPages.kt:544`; desk long-press hides Open for voice, `ui/home/HomeScreen.kt:606`).

### 4.6 Dock -> toolbar morph

Opened from the desk, the desk's dock capsule turns into this toolbar. `ClearApp` sets `vm.noteBarHidden = true`
when the route goes Home -> note (not for mind maps), keeps the `CreateDock` drawn with `intoNote = true`, and
clears the flag when the dock's morph ends (`ui/ClearApp.kt:254-275`). Meanwhile the toolbar is invisible
(alpha 0) and reports its size and bottom edge (`ui/AppViewModel.kt:2907-2914`, `ui/notes/NoteEditor.kt:273-274`).
When it shows, its icons fade in over `Fluid.quick()` 260 ms (`:270`, `:280`). The reverse runs Home <- note
(`ui/ClearApp.kt:261`). The morph itself is drawn by `CreateDock` (desk docs).

### 4.7 Other motion

- Route enter/exit: `RouteHost` in `ui/ClearApp.kt:201` (shared, documented with the shell).
- Mind-map overlay: `GlassOverlay { MindMapScreen(...) }`, no exit animation (`animatesOut` default false, `ui/glass/Backdrops.kt:257`).
- List tick animations: `61-todo.md`.

### 4.8 Keyboard / hardware keys

Only list rows handle keys: Backspace on an empty item removes it (`:341-346`). No shortcuts for bold or heading.

---

## 5. State

| State | Where | Notes |
|---|---|---|
| `vm.openNote: String?` | `ui/AppViewModel.kt:2760` | plain Compose state in the ViewModel; not in saved state, so lost on process death (the app returns to the desk) |
| `title`, `body: TextFieldValue` | `remember(id)` (`:118-119`) | survive rotation (no recreation) |
| `items: List<CheckItem>` | `remember(id)` (`:123`) | |
| `focusItem`, `menu`, `anchor`, `mindMap` | `remember` (`:121-128`) | |
| `vm.noteBarHidden`, `noteBarSize`, `noteBarBottom` | `ui/AppViewModel.kt:2908-2914` | dock morph |
| `vm.notes` (`Notes`) | `ui/AppViewModel.kt:2757` | the whole note list as Compose state |

### Autosave

1. `LaunchedEffect(title.text, body.text, items) { commit() }` runs on every change (`:138`).
2. `commit()` writes only when title, body or items differ from the stored note (`:134-137`).
3. `Notes.put` replaces the note and sets `updated = now` (`notes/Notes.kt:102-105`). The date line therefore updates while typing.
4. `Notes.save()` cancels the pending job and writes 250 ms later on `Dispatchers.IO` (`notes/Notes.kt:143-152`), then asks home widgets to refresh (`:150`).

Before camera or picker, `commit()` runs first so the picture lands on the latest text (`:292-293`).

### Storage format

File: `<filesDir>/notes/notes.json`; media in `<filesDir>/notes/media/` (`notes/Notes.kt:65-67`). Written as
`notes.json.tmp` then renamed over (delete-and-rename fallback) (`notes/Notes.kt:166-175`).

JSON: one array of note objects (`notes/Notes.kt:184-199`):

| Key | Type | Meaning |
|---|---|---|
| `id` | string | UUID |
| `kind` | `"Text"` / `"List"` / `"Voice"` / `"Map"` | unknown -> Text on read (`:209`) |
| `title`, `body` | string | body is the light Markdown text |
| `items` | array of `{id, text, done}` | list items |
| `images` | array of file names in `media/` | |
| `audio` | string, only when set | voice file name |
| `duration` | long ms | voice length |
| `wave` | array of floats | voice bars |
| `created`, `updated` | epoch ms | |
| `pinned` | bool | sorts first on the desk (`ui/home/HomeScreen.kt:197`) |
| `thought` | epoch day, only when non-zero | legacy thought-of-the-day marker |
| `map` | string, only when non-empty | mind map JSON (`62-mind-map.md`) |

Reading skips any object that fails to parse (`notes/Notes.kt:177-181`); a missing file reads as an empty list.
Loading is async on IO; `loaded` flips true after (`notes/Notes.kt:76-83`).

---

## 6. Backend

No Rust engine call is made by this screen.

| Action | Android API / code |
|---|---|
| Take a photo | `vm.takeNotePhoto()` makes `media/<uuid>.jpg` (`ui/AppViewModel.kt:3125-3129`, `notes/Notes.kt:93`); the activity launches `ActivityResultContracts.TakePicture` with a `FileProvider` uri, authority `"$packageName.files"` (`MainActivity.kt:77`, `:135-140`). Result: `onNoteCamera(ok)` appends the file name if ok and non-empty, else deletes the file silently (`ui/AppViewModel.kt:3185-3194`) |
| Add a photo | `vm.pickNotePhoto()` -> `PickVisualMedia(ImageOnly)` (`ui/AppViewModel.kt:3024-3026`, `MainActivity.kt:75`, `:133`). Result `onNotePhoto(uri)`: copies the stream to `media/<uuid>.jpg` on IO (`notes/Notes.kt:134-141`) and appends it (`ui/AppViewModel.kt:3177-3182`). Failure toast `common_file_unreadable` "The file couldn't be read." |
| Share | builds plain text: title, blank line, then list lines `☑ `/`☐ ` + text (blank items skipped) or the body with every `**` removed; `ACTION_SEND` `text/plain` with `EXTRA_TEXT` and `EXTRA_SUBJECT` = title, wrapped in a chooser, sent through `vm.intents` (`:414-423`); the activity starts it (`MainActivity.kt:105`) |
| Pin | `vm.notes.put(note.copy(pinned = !pinned))` (`:301`) |
| Delete | `vm.notes.delete(id)`: removed from the list, saved, then its images and audio files deleted on IO (`notes/Notes.kt:119-127`) |
| Widgets | every save calls `Widgets.refreshSoon` (`notes/Notes.kt:150`) |

Threading: all note edits on the main thread; file I/O on `Dispatchers.IO`. No progress UI, no cancel.

---

## 7. Edge cases

| Case | Behaviour | Code |
|---|---|---|
| Note deleted while open | editor closes itself | `:108-111` |
| Note kind Map | `MindMapEditor` is drawn instead | `:112-115` |
| Voice note opened (only via widget or code) | shown as a text note with an empty body; nothing blocks it | `:129`, `:218` |
| Closed empty | deleted by `prune` | `ui/AppViewModel.kt:3002`, `notes/Notes.kt:129-132` |
| Unedited legacy thought note | deleted 700 ms after close | `ui/AppViewModel.kt:2994-3000` |
| Picture removed | file not deleted (orphan in `media/`) | `:257` |
| Picture replaced by the photo editor | old file not deleted | `ui/notes/PhotoEditor.kt:255-258` |
| Camera cancelled | temp file deleted | `ui/AppViewModel.kt:3189-3191` |
| Bold with markers spanning lines | not rendered bold (regex is per line) | `:372` |
| Dark mode | ink and glass come from the theme; toolbar icons always white | `:117`, `:358-361` |
| RTL | Compose mirrors the Rows; the Markdown markers are positional and unaffected | — |
| Large font | all sizes are `sp`; the title is not capped | `:162`, `:222` |
| Process death | `openNote` is lost; the text is already on disk within 250 ms of the last keystroke | `ui/AppViewModel.kt:2760`, `notes/Notes.kt:147` |

---

## 8. Screenshots

To be filled in on the second pass (`../screenshots/` holds only `motion/` at the time of writing).

---

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| `LazyColumn` | `scroll` + `list` | needs IME-aware bottom inset |
| `GlassBackButton`, `HeaderGlassButton`, `GlassCircle` | `button` (round glass) + `press` | keep the 300 ms beat on Back |
| `GlassMenu` morphing out of the More button | `menu` / `popup` | the button-to-menu morph must match the shared component doc |
| Title / body `BasicTextField` | `text_edit` (`TextEdit::new().rows(n).frameless()`, `crates/rust-glass/src/widgets/text_edit.rs:17-27`, `:160-199`) | **Missing**: per-range styling (bold spans, bigger heading lines, faint markers). `TextEdit` holds a plain `&mut String` with no span or visual-transformation hook (`text_edit.rs:17-27`). Needs a styled-runs API that keeps the text unchanged |
| Toolbar capsule glass | `panel` with glass material | needs `lensHeight`/`lensAmount` style values and the 50 % capsule shade |
| Picture thumbnails | `image` | async decode to 720 px |
| Remove-picture badge | `button` | |
| Share sheet, camera, photo picker | host commands | **Missing in the library**: platform intents; must come from the Android host shell |
| Dock morph into toolbar | — | **Missing**: a cross-screen shared-element morph |
