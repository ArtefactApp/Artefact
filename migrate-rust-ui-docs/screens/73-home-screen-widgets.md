# 73 · Home screen widgets

Paths ending in `.kt` are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. `res/...` and
`AndroidManifest.xml` are relative to `android/app/src/main/`.

## 1. Purpose

Four launcher widgets show the desk's own cards on the phone's home screen: a To-Do list whose items can be
ticked right there, a note ("Thought of the day / Notes"), Recent documents, and Starred documents. The
cards are the real Compose desk cards (`ListCard`, `NoteCard`, `RecentCard`, `StarredEmptyCard`) with their
liquid glass, rendered off screen on a private virtual display and kept as pictures
(`widget/ArtefactWidgets.kt:69-78`, `widget/ComposeSnapshot.kt:34-40`).

Entry: the user adds a widget from the launcher's widget picker. The To-Do and Notes widgets offer a
configure screen (`WidgetPickActivity`) on placement and later from the launcher's widget settings; it is
optional (`res/xml/widget_todo_info.xml:17-18`, `res/xml/widget_note_info.xml:15-16`).

Exit: a tap on a card opens the app (`MainActivity`) at the right place (section 4).

## 2. The widgets

Declared as receivers (`AndroidManifest.xml:52-95`), not exported, each with `APPWIDGET_UPDATE`.

| Widget | Receiver | Label (string, English) | Description | Provider XML |
|---|---|---|---|---|
| To-Do | `widget.TodoWidget` | `widget_todo_name` "To-Do list" | `widget_todo_description` "Your latest list, with its items to tick right on the home screen." | `res/xml/widget_todo_info.xml` |
| Notes | `widget.NoteWidget` | `widget_note_name` "Thought of the day / Notes" | `widget_note_description` "Your latest note as a paper card, the thought of the day to start." | `res/xml/widget_note_info.xml` |
| Recent | `widget.RecentWidget` | `widget_recent_name` "Recent" | `widget_recent_description` "The documents you read lately, the newest one a tap away." | `res/xml/widget_recent_info.xml` |
| Starred | `widget.StarredWidget` | `widget_starred_name` "Starred" | `widget_starred_description` "Your starred documents, the newest one a tap away." | `res/xml/widget_starred_info.xml` |

Sizes (all `resizeMode="horizontal|vertical"`, `updatePeriodMillis="0"`, `widgetCategory="home_screen"`,
`initialLayout="@layout/widget_card"`):

| Widget | min W × H | min resize | max resize | target cells | configure | Source |
|---|---|---|---|---|---|---|
| To-Do | 110 × 200 dp | 110 × 110 dp | 340 × 420 dp | 2 × 3 | `WidgetPickActivity`, `reconfigurable|configuration_optional` | `res/xml/widget_todo_info.xml:7-18` |
| Notes | 110 × 110 dp | 110 × 110 dp | 250 × 250 dp | 2 × 2 | same | `res/xml/widget_note_info.xml:5-16` |
| Recent | 110 × 200 dp | 110 × 110 dp | 340 × 420 dp | 2 × 3 | none | `res/xml/widget_recent_info.xml:7-17` |
| Starred | 110 × 200 dp | 110 × 110 dp | 340 × 420 dp | 2 × 3 | none | `res/xml/widget_starred_info.xml:7-17` |

## 3. Layout (`res/layout/widget_card.xml`)

One RemoteViews layout for all four: a `FrameLayout` (`root`) holding, back to front:

| View | Spec | Source |
|---|---|---|
| `card_image` | `ImageView` match_parent, `scaleType=fitCenter`, important for accessibility. Shows the card picture already fitted into a bitmap of the widget's own size | `:9-14` |
| `card_open` | `FrameLayout` match_parent, gravity top-start, background `widget_card_ripple` (ripple `#26FFFFFF`, mask: rect with 28 dp corners). On Android 12+ resized and moved to cover only the card | `:16-21`, `res/drawable/widget_card_ripple.xml` |
| `card_next` | `ImageView` 34 × 34 dp, gravity top-start, background `widget_round_button` (ripple `#40FFFFFF` over an oval filled `#38FFFFFF` with a 1 dp `#8CFFFFFF` stroke), padding 8 dp, src `widget_next` (24 dp vector: two curved arrows, stroke white 2.2, round caps), default tint `#99000000`, `gone` by default | `:24-33`, `res/drawable/widget_round_button.xml`, `res/drawable/widget_next.xml` |
| `row0`…`row7` | eight `FrameLayout`s, match_parent × 40 dp, gravity top-start, background `widget_pill_ripple` (ripple `#4DFFFFFF`, capsule mask radius 999 dp), `gone` by default. The To-Do widget places them over the item pills | `:35-90`, `res/drawable/widget_pill_ripple.xml` |

### 3.1 Fitting the card into the widget

- Widget size in px: Android 12+ reads `OPTION_APPWIDGET_SIZES` and picks the narrowest size in portrait,
  the widest in landscape; otherwise portrait uses min width × max height, landscape max width × min height,
  each at least 40 dp, default 160 × 220 dp (`widget/ArtefactWidgets.kt:165-183`).
- `fit`: scale = `min(boxW / cardW, boxH / cardH)` (it can scale up as well as down; the doc comment says
  "never enlarged" but the code does not cap at 1, `widget/ArtefactWidgets.kt:234-241`). Centred across,
  resting on the bottom (`dy = boxH − cardH × s`) so the card meets the launcher's label.
- `onBox` draws the card into a widget-sized ARGB bitmap at that spot with bitmap filtering and
  anti-aliasing (`widget/ArtefactWidgets.kt:243-254`).
- `placeCardTarget` (Android 12+): sizes and moves `card_open` to the fitted card (`:256-263`).
- `placeNext` (Android 12+, only with a tap action): shows `card_next` at the card's top-right, inset 10 dp,
  34 dp side (`:265-277`). Otherwise `gone`.
- `placeRow` (Android 12+): sizes and moves a row target over a pill's rect (`:281-288`).

## 4. Each widget in detail

### 4.1 To-Do list (`TodoWidget`, `widget/ArtefactWidgets.kt:407-685`)

What it shows: the list chosen for this widget, else the latest list (pinned first, then most recently
updated), counting only lists with at least one non-blank item (`widget/WidgetPickActivity.kt:60-65`).
With no list, an empty `Note("", List)` is drawn (`widget/ArtefactWidgets.kt:587`).

Card: the desk's `ListCard` (`ui/home/Cards.kt:140-150`) at the desk card width
`deskWidth = clamp((screenWidthDp − 44) / 2, 120, 240) dp` (two columns, 16 dp edges, 12 dp gap,
`widget/ArtefactWidgets.kt:213-214`), up to its 4 items and "N more" (`ui/home/Cards.kt:148-153`), inside
`Widgets.Desk`: `ClearTheme(choice)`, card clipped to `CardShape` (`RoundedRectangle(30 dp)`,
`ui/home/Cards.kt:94`) over the wallpaper gradient `clear.wall` (`widget/ArtefactWidgets.kt:216-230`).
Rendered into a frame `deskW × 3·deskW` px, corner 30 dp, cropped to the card's bounds
(`widget/ArtefactWidgets.kt:594-606`). Each item's pill rect is recorded via `onItemPlaced` and made
relative to the card's top (`:597-605`).

Instant ticks (the "twin" technique, `:407-417, 544-578, 608-642`):
1. Each render draws the card twice: as it is (`shown`) and with every item's done flag flipped (`twin`).
   The shown picture goes up at once; the twin is drawn after.
2. On a tap, for the tapped item the pill's rect (grown by 2 px up/left and 3 px down/right for the rim and
   shade) is copied from the twin into a copy of the shown picture, and the old pixels into the twin
   (`PorterDuff SRC`). The two are now each other's flip again, so no render happens after a tap.
3. Shown, twin and spots are cached in memory and saved to `cacheDir/widget_list_<id>_shown.png`,
   `_twin.png`, `_spots.json` (spots, note id, each item's done state) on a background thread
   (`:503, 529-542`), so a tap is instant even when the app is not running. The disk copy is used only if
   every item's done state still matches the note file (`:505-522`).

Tap targets (Android 12+): up to 8 row targets over the pills; each sends a broadcast
`com.chethan616.clearpdf.widget.TOGGLE` with extras `note`, `item`, data
`artefact://widget/toggle/<note>/<item>` (`:657-674, 484-487`). Before Android 12 rows stay hidden and the
whole card opens the list (`:660-663`).

On TOGGLE (`:447-465`): read the item's current done state (from the drawn picture, else the note file);
haptic `Feel.ToggleOff` if it was done, else `Feel.ToggleOn`; flip the pictures now (`flipNow`); write the
note file (`NoteFile.toggle`); if the app's `Notes` is alive and loaded, reload it on the main thread. If no
picture could be flipped, the widgets showing that list are redrawn.

Next list: when there are 2+ candidate lists, `card_next` shows, label `widget_next_list` "Next list", tint
`#F0FFFFFF` (dark) or `#CC12302B` (light) (`:675-681`). Tap → broadcast `…widget.NEXT_LIST`
(`artefact://widget/NEXT_LIST/<id>`), haptic `Feel.Tick`, `WidgetPicks.next` (order by creation, pinned
first, wraps), redraw (`:466-475`, `widget/WidgetPickActivity.kt:67-77`).

Card tap: opens the list (`Widgets.open(note id)` → `EXTRA_OPEN_NOTE`) (`:655`).

Content description: the list title or `notes_untitled_list` "To-Do" (`:654`).

Fallback when the render fails (`:609-622`): keep the last drawn card; if none, draw `WidgetCards.list`
(the hand-painted copy, section 5).

### 4.2 Notes (`NoteWidget`, `widget/ArtefactWidgets.kt:687-798`)

What it shows: the chosen note, else the latest non-empty text note; with none, a starter card titled
`thought_title` "Thought of the day" with body `seed_note_body` "Every day is a fresh start. Embrace it with
**hope and courage**, and let each moment inspire you to grow and shine **brighter** than before."
(`:749-754`).

Card: a square of side `min(widgetW, widgetH)` px, `ClearTheme(choice)`, box clipped to `CardShape` over
`clear.wall`, holding `NoteCard(note, fitHeight = true)` filling it; corner 30 dp (`:758-765`).
`NoteCard` itself: `ui/home/Cards.kt:244-262`.

Fallback when the render fails: the last picture, else `WidgetCards.note` (`:768`).

Next note: 2+ notes → `card_next`, label `widget_next_note` "Next note", tint `#F0FFFFFF` (dark) or
`#CC3A3420` (light) (`:787-793`); broadcast `…widget.NEXT_NOTE`, `Feel.Tick`, next, redraw (`:712-725`).

Card tap: opens that note (`EXTRA_OPEN_NOTE`), or just the app when showing the starter (`:785, 193-194`).
Content description: "Thought of the day / Notes" (`:784`). No row targets (`:794`).

### 4.3 Recent and Starred (`RecentWidget`, `StarredWidget`, `Widgets.Shelf`, `widget/ArtefactWidgets.kt:290-405, 800-826`)

Drawn by the app, because thumbnails live there. One picture per shelf, shared by every widget of that kind.

Card: frame `(deskW + 24 dp) × (226 dp + 24 dp)`, padding 12 dp, settle 900 ms, corner 0 (`:352-358`):
- Recent: `RecentCard(vm, rows, width = deskW)` (`:364`). Card height 226 dp; fanned first pages
  (`ui/home/Cards.kt:613-680`).
- Starred with nothing starred: `StarredEmptyCard` (lavender card, big lemon star, `widget_starred_empty`
  "Star a file and it shows here") (`ui/home/Cards.kt:686-702`).
- Starred: `RecentCard` with title `home_list_starred` "Starred" and `Tone.Lavender` (`:366`).

Saved to `cacheDir/widget_recent.png` / `widget_starred.png` plus `_top.txt` (the newest file's key) (`:298-300, 374-375`).
Recent with no rows: the picture is deleted and widgets show an empty image (`:342-346`).

Card tap (`:396-400`): Recent → `MainActivity` with `EXTRA_OPEN_FILES` (Files ▸ Recent); Starred →
`EXTRA_OPEN_STARRED` (Files ▸ Starred). Never a single document. Content descriptions `desk_recent` "Recent"
/ `home_list_starred` "Starred" (`:395`). No next button, no row targets (`:401-402`).

`onUpdate` shows the saved picture at once and, if the app is alive, asks it to redraw (forced, 450 ms)
(`:816-820`). Resize shows the saved picture refitted (`:822-826`).

## 5. The hand-painted fallback (`WidgetCards`, `widget/WidgetCards.kt`)

Used only when the Compose render returns nothing. Draws the card with Android Canvas at the widget's size,
matching the desk (`:34-39`).

Base (`:78-110`): rounded rect radius 30 dp; wallpaper middle colour; vertical gradient `tone.top → tone.bottom`;
radial glow from `(glowX, glowY)` of radius `0.75 × max(w, h)`, white @ 0.32 (light) / 0.10 (dark) to clear;
a 1 dp rim inset 0.5 dp, gradient white @ 0.6 (light) / 0.18 (dark) at top to white @ 0.05 at bottom.

List (`:121-172`), tone Sage, glow at (0.15, 0): padding 12 dp; title from 20 dp in Doto 30 sp, wght 800,
ROND 60, ink @ 0.92, centred, max 3 lines, line 32 sp, shrunk so the longest word fits (min 0.5×); 18 dp
gap; pills 40 dp tall, 8 dp apart, as many as fit (max 8), leaving room for "N more" (`notes_more_items`,
Outfit 11.5 sp wght 400, ink @ 0.6); empty list text Outfit 13 sp wght 500, ink @ 0.6, centred, 2 lines.

Pill (`:174-235`): capsule; glass gradient white @ 0.34 → 0.20 (light) or 0.16 → 0.07 (dark); done adds a wash
(ink @ 0.58 light, black @ 0.34 dark); 1 dp rim gradient white @ 0.8 → 0.22 (light) or 0.35 → 0.08 (dark);
check circle centre 20 dp from the left, radius 12 dp: done = white disc with a 2 dp tick (tone bottom in
dark, ink in light), not done = 1.6 dp ring at ink @ 0.75; text from 42 dp, Outfit 14.5 sp wght 400, white when
done, 1 line.

Note (`:239-293`), tone Paper, glow (0.1, 0): padding 18 dp; title Outfit 27 sp wght 800, tracking −0.6 sp,
accent colour, max 4 lines, line 29 sp, shrink to fit the longest word; body Outfit 13 sp wght 500 at ink @
0.62, up to 3 lines of 18 sp above the date (only if title < 40 chars); first image up to 86 dp tall, 16 dp
corners, centre-crop; date (medium date format) Outfit 10.5 sp at ink @ 0.55, bottom right.

Dark or light: the app's `theme` pref, else the system night mode (`:306-315`).

## 6. The glass snapshot technique (`widget/ComposeSnapshot.kt`)

`ComposeSnapshot.render(ctx, w, h, cornerPx, settleMs = 200, crop, content, done)` (`:61-164`), main thread only:
1. An `ImageReader` `w × h`, `RGBA_8888`, 3 buffers (`:93`).
2. A private `VirtualDisplay` "artefact-widget" of `w × h` at the device dpi, drawing into the reader's
   surface (`:110-112`).
3. A `Presentation` window on that display with a transparent background, holding a `ComposeView` whose
   lifecycle, saved state and view-model store come from a stand-in owner set to RESUMED (`:41-59, 113-131`).
   This gives the composable the same hardware renderer, shaders and backdrop layers as the desk.
4. Each frame from the reader is copied into a bitmap (row stride handled) and kept as the latest (`:95-109`).
5. A poll every 40 ms waits for the first frame plus `settleMs` (pictures load, glass settles), giving up after
   1500 ms (`:138-147`).
6. Clean up (dismiss, release, close, owner destroyed), crop to `crop()` if given, then cut the outside of a
   rounded rect of `cornerPx` to clear (`BitmapShader` + `drawRoundRect`) (`:148-173`).
7. `done(bitmap or null)`.

Render queue (`Widgets.enqueue`, `widget/ArtefactWidgets.kt:87-109`): renders run one at a time on the main
thread; a job queued under a key replaces a waiting job with the same key (`list/<id>`, `note/<id>`,
`Recent`, `Starred`).

## 7. Updates

| Trigger | What happens | Source |
|---|---|---|
| Notes saved in the app (250 ms after a change) | `Widgets.refreshSoon`: lists after 1200 ms, notes after 1200 ms (debounced), each only if its signature changed | `notes/Notes.kt:143-151`, `widget/ArtefactWidgets.kt:124-144` |
| Recent list refreshed in the app | `Widgets.refreshRecent(vm)`: per shelf, signature = first 3 rows' key+date, row count, every widget's size; redraw 1200 ms later (450 ms when forced) | `ui/AppViewModel.kt:131-132`, `widget/ArtefactWidgets.kt:313-331` |
| A widget picked something | `Widgets.refreshAll`: forget and redraw all list and note widgets | `widget/WidgetPickActivity.kt:128-133`, `widget/ArtefactWidgets.kt:146-160` |
| `onUpdate` (placed, reboot, launcher) | To-Do / Notes: forget the signature and redraw, under `goAsync()`; Recent / Starred: show the saved picture, ask the live app to redraw | `widget/ArtefactWidgets.kt:419-424, 692-697, 816-820` |
| Resize (`onAppWidgetOptionsChanged`) | show the last picture refitted at once; redraw 350 ms after the size settles (To-Do, Notes) | `:426-433, 699-706, 822-826` |
| Deleted | clear the pick, signature, cache and files | `:435-442, 708-710` |

Signatures (redraw only when changed):
- To-Do: size, dark, note id, title, each item's id / text hash / done, number of lists (`:499-501`).
- Notes: size, dark, note id, title, body hash, images, updated time, number of notes (`:735-737`).
- After a tap flip the signature is set to the flipped state, so the coming notes refresh does not redraw (`:572-573`).

## 8. Taps into the app

`Widgets.activity` builds a `PendingIntent` to `MainActivity` with data `artefact://widget/<key>`,
`FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_CLEAR_TOP`, immutable, update-current, request code = key hash
(`widget/ArtefactWidgets.kt:185-191`). Extras (`:57-67`): `com.chethan616.clearpdf.OPEN_NOTE` (note id),
`OPEN_RECENT` (uri; declared and handled but not sent by any widget in this file), `OPEN_FILES`, `OPEN_STARRED`.

`MainActivity.openFromIntent` (`MainActivity.kt:208-216`): `OPEN_NOTE` → `vm.openNoteFromWidget(id)` (waits for
notes to load, then opens it if it exists, `ui/AppViewModel.kt:3403-3408`); `OPEN_RECENT` → `vm.open(uri)`;
`OPEN_FILES` → Files tab with Recent; `OPEN_STARRED` → Files tab with Starred.

## 9. Configure screen (`WidgetPickActivity`, `widget/WidgetPickActivity.kt:80-139`)

Declared exported, excluded from recents, `taskAffinity=""`, theme `Theme.Artefact`, action
`APPWIDGET_CONFIGURE` (`AndroidManifest.xml:42-51`).

- Result defaults to CANCELED; an invalid widget id finishes (`:88-90`).
- Kind: To-Do widget → lists; else notes (`:91-94`). Candidates: non-empty, pinned first, then latest updated (`:95-97`).
- Layout: edge to edge, `ClearTheme(app theme)`, full-screen wallpaper gradient `clear.wall`; scrolling column
  below the status bar, 24 dp vertical padding (`:100-104`).
  - Title `widget_pick_list` "Which list?" / `widget_pick_note` "Which note?", `ClearType.Headline`, `clear.ink`,
    24 dp side padding; 16 dp gap (`:105-109`).
  - `SheetSection` with one `SheetRow`: `Sparkles` icon, `widget_pick_latest` "The latest, always", checked when
    nothing is chosen (`:110-112`).
  - `SheetSection` with a row per list/note: icon `Check` (lists) or `FileText` (notes), title or
    "To-Do" / first body line / "Untitled note", checked when it is the current pick (`:113-121`).
- A tap saves the pick (`widget_picks` prefs, key `pick_<widgetId>`), redraws, returns OK and finishes
  (`:128-133`, `:40-50`).

## 10. State and storage

| Store | Content | Source |
|---|---|---|
| prefs `widget_picks` | `pick_<id>` → note id | `widget/WidgetPickActivity.kt:41-50` |
| prefs `app` | `theme` | `widget/ArtefactWidgets.kt:210-211`, `widget/WidgetCards.kt:308-315` |
| glass prefs | loaded with `GlassSettings.load` before each render | `widget/ArtefactWidgets.kt:349, 590, 756` |
| `cacheDir/widget_list_<id>_*.{png,json}` | To-Do pictures and spots | `:503` |
| `cacheDir/widget_recent.png`, `widget_starred.png`, `*_top.txt` | shelf pictures | `:298-300` |
| memory | signatures (`shown`), To-Do `cache`, Notes `last`, `liveVm` weak ref | `:112-118, 303-304, 490, 733` |

Notes data is read from the notes file directly (`NoteFile.read`), so the widgets work while the app is not
running (`widget/WidgetPickActivity.kt:54`, `widget/ArtefactWidgets.kt:452`).

## 11. Edge cases

- Before Android 12: no per-item ticks, no next button, the whole widget area opens the app (`:258, 267, 660`).
- Render failure or timeout: keep the last picture (`:609-611, 767-768`).
- The app not running: Recent / Starred show the saved picture until the app runs again (`:816-820`); To-Do ticks
  still work from the disk cache (`:505-522`).
- A tick changed in the app since the picture was drawn: the disk cache is refused and the card is redrawn (`:517-520, 459-463`).
- Theme: follows the app's theme pref; changing it changes the signature through `isDark` (`:500, 736`).
- Rotation: the size pick changes between portrait and landscape (`:171-172, 178-180`).

## 12. Screenshots

To be filled on the second pass.

## 13. Rust port notes

Home screen widgets are an Android platform feature (RemoteViews, AppWidgetProvider); rust-glass has no
equivalent. A Rust port that keeps them needs:
- An off-screen render of the rust-glass desk cards to a bitmap (the analogue of `ComposeSnapshot`): render the
  card widget into an offscreen texture and read it back, then clip to a 30 dp rounded rect.
- Kotlin (or JNI) glue for the providers, RemoteViews layout, PendingIntents, broadcasts, the configure activity,
  and the twin-picture flip (pure bitmap work, can stay in Kotlin).
- Pill rects reported by the list card widget (the `onItemPlaced` hook), so tap targets can be laid over them.

rust-glass widgets usable for the configure screen: `list`, `checkbox` (checked rows), `panel`.
