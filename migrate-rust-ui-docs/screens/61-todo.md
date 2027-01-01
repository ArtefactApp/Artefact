# 61 To-do lists

Source: list parts of `ui/notes/NoteEditor.kt`, `notes/Notes.kt`, `ui/AppViewModel.kt`, plus the desk card
`ui/home/Cards.kt:137-242`, the Today overview `ui/home/DeskPages.kt:607-716` and the widget tick path
`widget/ArtefactWidgets.kt:444-564`. Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

A to-do list is a `Note` of kind `NoteKind.List` (`notes/Notes.kt:21`) whose `items` are `CheckItem(id, text, done)`
(`notes/Notes.kt:23-24`). It is edited in the note editor (`60-note-editor.md`, which owns the shared header,
title, date, pictures, toolbar glass and More menu) and ticked directly on its desk card.

---

## 1. Purpose

Write a checklist with a title, tick items done, clear the ticked ones, and see/tick the first items on the
desk card, on Today, and on the home screen widget.

### Entry points

| Entry | Code |
|---|---|
| Dock "+" fan ▸ To-do list (`create_list` "To-do list", icon `ListChecks`, `Candy.Mint`) | `ui/home/CreateDock.kt:393` |
| Empty To-Do shelf button (`empty_lists_title` "No lists yet", body "Shopping, packing, today's jobs: tick them off right on the card.") | `ui/home/HomeScreen.kt:571`, `res/values/strings.xml:1449-1450`, `:1460` |
| Desk list card tap (not on a pill) | `ui/home/HomeScreen.kt:333` |
| Desk long-press ▸ Open | `ui/home/HomeScreen.kt:606` |
| Home screen widget ▸ open | `ui/AppViewModel.kt:3403-3408` |
| Today ▸ date card: does not open a list; it closes the desk pages and switches the desk to the To-Do shelf when to-dos are left | `ui/home/DeskPages.kt:696-697` |

`vm.newNote(NoteKind.List)` creates the note with one empty item and opens it (`ui/AppViewModel.kt:2976-2980`).
Because it is empty, the title takes focus with the keyboard up (`ui/notes/NoteEditor.kt:139`).

Exits are the note editor's (Back, More ▸ Delete; `60-note-editor.md` section 1). On close an all-blank list is
deleted (`ui/AppViewModel.kt:3002`, `notes/Notes.kt:50`, `:129-132`).

---

## 2. Layout (editor)

Same frame as the text note (`60-note-editor.md` section 2). The body is replaced by the rows:

| Element | Values | Code |
|---|---|---|
| Title hint | `notes_list_title_hint` "List name" | `ui/notes/NoteEditor.kt:176` |
| Title IME Next | focus the first item; if the list has none, add an empty one first | `:165-168` |
| Rows | one `ItemRow` per item, keyed by item id | `:189-207` |
| Add row | Row `padding(top = 6.dp)`, pressable, then `padding(vertical = 10.dp)`; `LucideIcons.Plus` 24 dp in ink 55 %; 12 dp gap; `notes_add_item` "Add an item", `ClearType.Body` 17 sp, ink 55 % | `:208-217` |
| Toolbar | Add an item (primary white), Clear ticked items, Take a photo, Add a photo | `:284-293` |

### 2.1 Item row (`ItemRow`, `ui/notes/NoteEditor.kt:309-349`)

Row, full width, `padding(vertical = 5.dp)`, centred vertically.

| Part | Values |
|---|---|
| Tick hit area | 30 dp Box, `pressable(onToggle, pressedScale = 0.8f)`, semantics `contentDescription = item.text` (`:319`) |
| Ring | 26 dp circle, 2 dp border, ink at `0.5 * (1 - tick)` alpha (`:320`) |
| Fill | 26 dp circle in `Candy.Mint` `#00BFB3`, scaled by `tick` (0..1) about its centre; `LucideIcons.Check` 16 dp white inside (`:321-323`, `ui/theme/ClearTheme.kt:34`) |
| Gap | 14 dp (`:325`) |
| Text field | `BasicTextField`, weight 1, single line; `ClearType.Body` 18 sp / 26 sp; colour `ink` animated to ink 45 % when done; `TextDecoration.LineThrough` when done; cursor `Candy.Mint`; capitalization Sentences; IME action Next (`:326-347`) |

Animations:

| Value | Target | Spec | Code |
|---|---|---|---|
| `tick` | 1 done, 0 not | `Fluid.quick()`: tween 260 ms x motion setting, easing `Fluid.Ease` (`ui/glass/Motion.kt:143`, `:168`) | `:316` |
| text colour | ink or ink 45 % | `GlassMotion.settle()`: spring damping 1, stiffness Medium (`ui/glass/Motion.kt:194`) | `:317` |

The line-through switches at once (not animated) (`:336`).

---

## 3. Components and actions

| Action | Gesture | Effect | Haptic | Code |
|---|---|---|---|---|
| Tick / untick | tap the round tick | `items = items.map { toggle done }` | `Feel.Tap` (pressable default, `ui/glass/Surfaces.kt:184`, `:197`) | `ui/notes/NoteEditor.kt:193` |
| Edit text | type | `items` updated with the new text | none | `:192`, `:332-333` |
| New item after this | IME Next, or the text gaining a `\n` (Enter on a hardware keyboard, or a paste with a newline) | inserts an empty item at `i + 1` and focuses it. The typed value containing `\n` is **dropped** (not saved) | none | `:194-198`, `:328-331`, `:339` |
| Remove this item | Backspace key down while the field is empty | only when the list has more than one item: removes it and focuses the item above (none for the first) | none | `:199-205`, `:341-346` |
| Add at the end | Add row tap, or toolbar Plus | appends an empty item and focuses it | Tap | `:210`, `:285` |
| Clear ticked items | toolbar `BrushCleaning` | keeps only undone items; if that leaves none, one empty item | Tap | `:286` |
| Pin / Share / Delete list | More menu | as in `60-note-editor.md`; Share writes `☑ text` / `☐ text` lines, blank items skipped | menu | `:297-306`, `:418` |

Focus: `focusItem` holds the id to focus; each row requests focus when it becomes the target (`:124`, `:314`).
The cursor starts at the end of the item text (`:315`).

### Not present

- **Reorder**: there is no drag handle or move action for items in the editor (`ItemRow`, `:309-349`, has no drag
  modifier). Order is insertion order. The desk itself lets whole cards be carried around (`ui/home/HomeScreen.kt:326-328`);
  that belongs to the desk doc.
- **Swipe to delete**: none. Items go only by Backspace on empty, or by Clear ticked items.
- **Due dates, reminders, nesting**: none in `CheckItem` (`notes/Notes.kt:24`).

---

## 4. The desk card (`ListCard`, `ui/home/Cards.kt:139-184`)

Called from the desk grid: `ListCard(note, onOpen = { vm.openNote = id }, onLong = { actions menu }, onToggle = { vm.notes.toggle(note.id, it.id) }, m)`
(`ui/home/HomeScreen.kt:333`).

| Part | Values | Code |
|---|---|---|
| Tone | `clear.tone(Tone.Sage)`: light top `#8ED0C1`, bottom `#B2DFD6`, ink `#12302B`, accent `#1B6E60`; dark top `#22877A`, bottom `#15605A`, ink `#EAFBF6`, accent `#7CE3CF` | `:152`, `ui/theme/ClearTheme.kt:49`, `:91`, `:106` |
| Host | `GlassHost` with the card paint as its own layer (`cardPaint(tone, Offset(0.15, 0))`), `opaque = true`, so the pills refract the card; pressable (`onOpen`, `onLong`, `pressedScale = 0.96f`) | `:155-160` |
| Padding | start 12, end 12, top 20, bottom 14 dp | `:161` |
| Title | `WordFitText`, `ClearType.DotTitle` (Doto, 30 sp / 32 sp, `ui/theme/ClearTheme.kt:327`) in tone ink 92 %, centred, up to 3 lines, shrinks (min 0.5x) so no word breaks; blank title -> `notes_untitled_list` "To-Do"; 2 dp side padding | `:162-167`, `:186-205` |
| Gap | 18 dp | `:168` |
| Pills | first 4 non-blank items (`maxItems = 4`), `spacedBy(8.dp)` | `:150`, `:153`, `:169-174` |
| More line | if more non-blank items: plural `notes_more_items` "%1$d more", Caption, ink 60 %, start 10 dp, 8 dp above | `:175-178`, `res/values/strings.xml:1495-1498` |
| Empty | `notes_list_empty` "Nothing on it yet", Label, ink 60 %, centred | `:179-181` |

### 4.1 Check pill (`CheckPill`, `ui/home/Cards.kt:207-242`)

A `GlassChip` (the same glass as Back and the menu buttons) 40 dp tall, full width, content padding start 8 end 12,
aligned start, own tap haptic off (`tap = null`) (`:222-231`).

| Part | Not done | Done | Code |
|---|---|---|---|
| Wash over glass | transparent | light: tone ink at 58 %; dark: black at 34 % | `:218-219` |
| Ink (ring, text) | tone ink | white | `:220` |
| Ring | 24 dp, 1.6 dp border, ink at `0.75 * (1 - tick)` | | `:233` |
| Fill | 24 dp white circle scaled by tick; `Check` 14 dp in tone bottom (dark) or tone ink (light) | | `:234-237` |
| Text | `ClearType.Body` 14.5 sp, 1 line, ellipsis, 10 dp after the tick | | `:239-240` |

All three animate with `Fluid.quick()` (260 ms) (`:219-221`). Haptic on tap: `Feel.ToggleOff` when it was done,
`Feel.ToggleOn` otherwise (`:223`).

### 4.2 Long press

`NoteActions` menu (`ui/home/HomeScreen.kt:591-610`): Pin/Unpin, Open, Edit picture (if the list has a picture),
Delete (destructive, `Feel.Reject`, `vm.notes.delete`). Haptic `Feel.Bloom` on the long press itself
(`ui/glass/Surfaces.kt:198`).

### 4.3 Desk shelf

The To-Do chip filters the desk to lists, pinned first then newest updated (`ui/home/HomeScreen.kt:185-186`, `:197`, `:210`).

---

## 5. Today overview link

`TodayScreen` gathers every undone, non-blank item of every list, the least recently updated list first
(`ui/home/DeskPages.kt:607-611`). The frosted date card shows (`:704-717`):

- `today_all_done` "Nothing left to do" when there are none, else plural `today_todos_left` "%d to-do left" / "%d to-dos left" (`res/values/strings.xml:1670-1674`);
- the first such item's text under it;
- `today_overview` "Daily Overview".

Tap: clears the desk pages and, if any to-dos are left, selects the To-Do shelf (`:697`).

---

## 6. State and storage

| What | Where |
|---|---|
| Editor copy of the items | `var items by remember(id) { mutableStateOf(note.items) }` (`ui/notes/NoteEditor.kt:123`) |
| Saved | every change -> `commit()` -> `Notes.put` -> file 250 ms later (`ui/notes/NoteEditor.kt:134-138`, `notes/Notes.kt:102-105`, `:143-152`) |
| Desk tick | `Notes.toggle(noteId, itemId)` flips `done`, saves, then `TodoWidget.flipNow` flips the pill on any home screen widget at once (`notes/Notes.kt:112-117`) |
| JSON | `items: [{ "id", "text", "done" }]` (`notes/Notes.kt:189`); a missing item id gets a new UUID on read (`:203`) |
| New item | `checkItem(text, done = false)` with a UUID id (`notes/Notes.kt:225-226`) |

Note: the editor keeps its own `items` copy. A tick made on a widget while the editor is open is overwritten by
the editor's next save (the editor never re-reads `note.items` after opening, `ui/notes/NoteEditor.kt:123`).

### Widget path (for parity)

- A widget tap sends `ACTION_TOGGLE` with note and item ids (`widget/ArtefactWidgets.kt:447-465`, `:484-487`).
- It plays `ToggleOff`/`ToggleOn`, flips the cached pill picture (`flipNow`, `:549-564`), writes the file with `NoteFile.toggle` (`notes/Notes.kt:263-283`, synchronized, atomic rename), and asks the live app to `reload()` (`:458`).
- `NoteFile.toggleLive` routes through the app's live `Notes` when loaded so the app never overwrites the tick (`notes/Notes.kt:242-250`).
- `Notes.reload()` skips while a save is pending (`notes/Notes.kt:157-164`); the app also reloads on resume (`ui/AppViewModel.kt:3410-3411`).

### Starter list

A fresh install gets a list `seed_list_title` "Onboarding" with "Choose a theme", "Customize your toolbar",
"Try Quick Look" (`ui/AppViewModel.kt:2956-2973`, `res/values/strings.xml:1519-1522`), created 5 ms after the starter
note so it is newest and leads the desk (`:2961-2963`). Old installs' untouched "Shopping List" starter (in 9
languages) is rewritten once to these labels; pref `starterListMigrated` (`ui/AppViewModel.kt:3883-3904`).

---

## 7. Edge cases

| Case | Behaviour | Code |
|---|---|---|
| Backspace on the only item | nothing happens | `ui/notes/NoteEditor.kt:200` |
| Clear ticked when all are ticked | one empty item remains | `:286` |
| Paste multi-line text into an item | a new empty item appears; the pasted text is lost | `:329-331` |
| Blank items | hidden on the card, skipped in Share, ignored by `isEmpty` | `ui/home/Cards.kt:153`, `ui/notes/NoteEditor.kt:418`, `notes/Notes.kt:50` |
| Many items on the card | 4 shown + "N more" | `ui/home/Cards.kt:150-154`, `:175-178` |
| Long title on the card | font shrinks to fit the longest word, 3 lines max | `ui/home/Cards.kt:162-167` |
| Dark mode | Sage dark tone; done pill wash black 34 % | `ui/theme/ClearTheme.kt:106`, `ui/home/Cards.kt:218` |

---

## 8. Screenshots

To be filled in on the second pass.

---

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| `ItemRow` tick | `checkbox` | needs the ring-shrinks / mint-fill-scales animation (260 ms tween) and line-through text |
| Item text | `text_edit` single line | needs: Enter -> new row, Backspace-on-empty -> remove row and focus the previous one, programmatic focus |
| Rows | `list` | no reorder needed (none in the app) |
| `CheckPill` on the card | `button`/glass chip + `checkbox` glyph | **Missing**: a glass host that refracts its own card paint (GlassHost with the card as backdrop) |
| `WordFitText` | — | **Missing**: fit-the-longest-word font scaling |
| Doto dot-matrix title | text with Doto font | font asset needed |
| Widget pill flip | — | Android host only (widgets are outside the UI library) |
