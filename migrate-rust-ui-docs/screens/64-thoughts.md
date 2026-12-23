# 64 Thought of the day

Source: `notes/Thoughts.kt` (19 lines), the thought parts of `notes/Notes.kt`, `ui/notes/NoteEditor.kt` and
`ui/AppViewModel.kt`; where it is shown: `ui/home/DeskPages.kt` (Thoughts page, Today card), `ui/home/Cards.kt`
(`ThoughtCard`), `ui/home/HomeScreen.kt`. Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

"Thought of the day" is two things in the app:

1. **The daily quote**: one short line and a reflection, picked by date from string arrays (`notes/Thoughts.kt`).
2. **The Thoughts page**: a desk page titled "Thought of the day" that shows the user's notes as a swipeable deck
   (`ui/home/DeskPages.kt:220-317`). It does not show the quote itself.

This doc covers the quote fully and the page in enough detail to rebuild it; the page's exact mock geometry is
owned by the desk pages doc.

---

## 1. Purpose and entry points

### The quote
- `Thought(quote, reflection)` (`notes/Thoughts.kt:7-8`).
- `today()` = `LocalDate.now().toEpochDay()` (local time zone) (`notes/Thoughts.kt:10-11`).
- `thoughtFor(res, day = today())`: index `floorMod(day, quotes.size)`; reflection at the same index, clamped to the
  last one if the reflections array is shorter (`notes/Thoughts.kt:13-19`). So the quote changes at local midnight and
  the list cycles every 30 days (English has 30 of each, `res/values/strings.xml:1572-1635`).
- Read from `R.array.thought_quotes` and `R.array.thought_reflections`, localised in ar, de, es, fr, it, pt, pt-rBR, ru
  (`res/values-*/strings.xml`, e.g. `res/values-de/strings.xml:1272`, `:1304`).
- Reflections mark their heart with `**bold**` (`notes/Thoughts.kt:7`).

Where the quote appears:

| Place | What shows | Code |
|---|---|---|
| Today page, the tilted "Thought of the day" card | title, today's date, then `quote + " " + reflection` with `**` removed, 5 lines, fading into blur | `ui/home/DeskPages.kt:595`, `:650-665` |
| `ThoughtCard` (desk card design) | title, the quote in italic quotes, today's date | `ui/home/Cards.kt:323-338` |

`ThoughtCard` has no caller in the current source (a search for `ThoughtCard(` finds only its definition at
`ui/home/Cards.kt:325`). It is kept here for completeness; the desk does not draw it.

### The Thoughts page

Entry:

| Entry | Code |
|---|---|
| Desk header menu ▸ `thought_title` "Thought of the day" (`LucideIcons.Sparkles`) | `ui/home/HomeScreen.kt:419` |
| Desk text-note card whose title equals "Thought of the day" (the starter note), or any legacy thought note | `ui/home/HomeScreen.kt:341` |
| Today ▸ thought card tap | `ui/home/DeskPages.kt:655` |
| Today ▸ More ▸ Thought of the day | `ui/home/DeskPages.kt:626` |

`vm.openDeskPage(DeskPage.Thoughts)` pushes it on `vm.deskPages` and switches to the Home tab
(`ui/AppViewModel.kt:3222-3230`). Route `"page:Thoughts"` (`ui/ClearApp.kt:171`, `:209`); wallpaper
`AuroraMoods.Thoughts`: blobs at (0.05, 0.85), (0.6, 0.35), (0.95, 0.2), (0.4, 1.1), (0.1, 0.0), radius 0.68, painting
`R.drawable.sky_thoughts` (`ui/ClearApp.kt:182`, `ui/glass/Backdrops.kt:86-87`).

Exit: glass Back -> `vm.closeDeskPage()` (`ui/home/DeskPages.kt:260`); system Back pops the page
(`ui/ClearApp.kt:165`, `ui/AppViewModel.kt:3232-3234`).

---

## 2. The starter note and legacy thought notes

### Starter note
On a fresh install (no `notes.json`), after onboarding, a plain **text** note is created:
title `seed_note_title` "Thought of the day", body `seed_note_body` "Every day is a fresh start. Embrace it with
**hope and courage**, and let each moment inspire you to grow and shine **brighter** than before."
(`ui/AppViewModel.kt:2945-2949`, `:2956-2963`, `res/values/strings.xml:1523-1524`). Its `thought` field is 0.
Because its title equals `thought_title`, tapping its desk card opens the Thoughts page instead of the editor
(`ui/home/HomeScreen.kt:236`, `:341`). From the page's deck it opens in the editor like any note.

### Legacy thought notes (`Note.thought != 0`)
`Note.thought` is "the epoch day this is the Thought of the day for, or 0" (`notes/Notes.kt:45-46`), saved as `thought`
only when non-zero (`notes/Notes.kt:197`, `:220`). `Notes.create` accepts a `thought` argument (`notes/Notes.kt:95-96`)
but no code passes one (only three `notes.create(` calls exist, `ui/AppViewModel.kt:2962`, `:2964`, `:2979`). Such notes
come only from older installs. The app handles them:

| Where | Behaviour | Code |
|---|---|---|
| Start-up clean-up | once notes load: every thought note whose title/body still equal that day's quote/reflection (or are both blank), with no images or audio, is deleted | `ui/AppViewModel.kt:3857-3867` |
| Editor "reading" mode | while title/body still equal what it opened with and there are no images: the body hint "Tap here to continue…" shows 30 dp under the words; tap appends a blank line and focuses the body | `ui/notes/NoteEditor.kt:130-132`, `:233-242` |
| Close unedited | deleted 700 ms after closing if still unedited (`updated == created`) and not reopened | `ui/AppViewModel.kt:2990-3000` |
| Desk card | opens the Thoughts page | `ui/home/HomeScreen.kt:341` |
| Thoughts deck order | thought notes first, then newest updated | `ui/home/DeskPages.kt:241` |

---

## 3. Thoughts page layout (summary)

All geometry is in "mock pixels" scaled by `k = screenWidthDp / 491` (`ui/home/DeskPages.kt:127-150`). Content is a
vertical scroll with a 1068 mock-px tall box (`:256-257`).

| Element | Values | Code |
|---|---|---|
| Header | `DeskHeaderRow`: status spacer, padding start 22, top 14, end 20 dp; Back (`GlassBackButton`) left; More (`MorphButton`, `Ellipsis` 20 dp) right with: New note, `create_voice` (Mic, records in the dock), Today, Settings | `:259-272`, `:319-333` |
| Title | "Thought of the day", Outfit 500, `s(55.5)`, tracking −0.016 em, line height 84 k, white, centred, padding 40 k; first baseline at 239 k; second line fades into a 3.2 k blur from half height | `:273-280`, `:193-218` |
| Shelves | three `DeskChip`s centred at y = 397 k − 23 dp, `spacedBy(10.dp)`: `desk_text` "Text", `desk_filter_images` "Images", `thoughts_audios` "Audios" | `:222-223`, `:281-287` |
| Deck | from y = 452 k: up to three notes of the shelf as stacked cards; empty -> `thoughts_empty` "Nothing here yet. Create one below." (Outfit 400, `s(12.9)`, `#2C1E3D`, centred) | `:288-303`, `:358-397` |
| Create new | white 190 x 56 k pill in a `#4E5E78` 94 % ring of 212 x 79 k, plus glyph 20 k, `thoughts_create_new` "Create new"; 13 k up into the deck foot. Text shelf -> new text note; Images -> new text note + photo picker; Audios -> record in the dock | `:304-311`, `:335-356` |

Shelf contents: Text = non-empty text notes; Images = notes with pictures; Audios = voice notes (`:236-242`). The chosen
shelf and front index are `rememberSaveable` (`:234`, `:243`).

### Deck behaviour (`ThoughtDeck`, `DeckCard`, `:358-507`)

- Depth 0 front (white), 1 (36 k up, scale 0.863, cream tint `#FBFCF0`), 2 (60 k up, scale 0.697, pink tint `#FCEEFD`); tint alpha `min(0.62 x depth, 0.8)`; transform origin top centre (`:436-445`, `:498-505`).
- Depth changes animate with `spring(0.9, 420)` (`:424`); the deck height follows the front card with `spring(1, 500)` (`:381`).
- Front card drag: follows the finger, `rotationZ = x / width x 9°`. Release past a quarter of the width, or flung faster than 1400 px/s the same way: `Feel.Tick`, thrown with at least 9000 px/s on `spring(1, 140)`; at the turn it moves to the back (`onSwipedAway`, front index + 1). Otherwise springs back with `spring(1, 500)`; cancel uses `GlassMotion.morph()` (`:448-487`).
- Cards behind swallow taps (`:497`).
- Front card (`FrontCard`, `:524-579`): white, 28 k corners, pressable 0.98: title (Outfit 600), date (+ voice length), a blue `#2B649B` lead line, the rest, up to two pictures 129 k tall; a 54 k white pencil button (`PencilOutline`, `notes_open` "Open", 6 dp shadow). Tap or pencil opens the note; voice notes play instead (`VoiceCard`, `:490-492`).
- Long press: the desk's `NoteActions` menu; Rename opens the `NameSheet` (`:253-255`, `:315-316`).

---

## 4. State

| State | Where |
|---|---|
| Quote of the day | computed, `remember(res)` per screen (`ui/home/DeskPages.kt:595`, `ui/home/Cards.kt:329`); it does not recompute at midnight while the screen stays composed |
| `vm.deskPages` | `mutableStateListOf<DeskPage>` (`ui/AppViewModel.kt:3223`) |
| `shelf`, `front` | `rememberSaveable` (`ui/home/DeskPages.kt:234`, `:243`) |
| Voice playback on the page | `VoicePlayer`, released on dispose (`ui/home/DeskPages.kt:245-252`) |
| `Note.thought` | in `notes.json` (`notes/Notes.kt:197`) |

---

## 5. Backend

No Rust engine call. Only Android resources (`Resources.getStringArray`) and the notes file. Voice playback and
recording go through the desk's recorder and `VoicePlayer` (outside this doc).

---

## 6. Edge cases

| Case | Behaviour |
|---|---|
| Reflections array shorter than quotes (a translation) | the last reflection is reused (`notes/Thoughts.kt:18`) |
| Negative epoch day | `floorMod` keeps the index valid (`notes/Thoughts.kt:17`) |
| User renames the starter note | its card opens the editor, not the page (`ui/home/HomeScreen.kt:341`) |
| User edits a legacy thought note | kept (no longer equal to the seed) |
| No notes on a shelf | empty text and Create new only |
| Dark mode | the page uses fixed mock colours (white title, white cards); the aurora handles the theme |
| Tablet | all page geometry scales with screen width via `k` (`ui/home/DeskPages.kt:139`); see the tablet notes in the desk pages doc |

---

## 7. Screenshots

To be filled in on the second pass.

---

## 8. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| `thoughtFor` | plain Rust | needs the 30 quotes + 30 reflections per language from `res/values*/strings.xml` |
| `**bold**` in the reflection | text | the Today card strips the markers; a styled-runs text API would be needed to show bold |
| Title fading into blur | — | **Missing**: a gradient-masked blur (`FadeIntoBlur`, `ui/home/DeskPages.kt:193-218`) |
| Shelf chips | `segmented` or chip buttons | |
| Swipe deck | `drag` (`DragFollower`) | **Missing**: a card-stack widget (depth springs, throw-and-tuck) |
| Create new pill | `button` | ring + pill, custom paint |
| Back / More morph menu | `button` + `menu` | |
| Baseline-placed text | — | **Missing**: placing text by its first baseline (`baselineAt`, `ui/home/DeskPages.kt:161-166`) |
