# Artefact for Mac (Rust): plan

## Decision
The Android app is Kotlin/Compose (~49k lines) on top of a Rust engine (`engine/`, via UniFFI).
The engine is already host-portable, so the Mac app is a **new Rust UI crate on the same engine**:
`engine/desktop` (`artefact-mac`, iced 0.14 + wgpu, same stack as Rust-Gaane). No UniFFI, no Kotlin:
it links `artefact-mobile` (lib name `artefact`) and calls `MobileSession` directly.
The Kotlin app is the spec for screens and behaviour; the Rust engine is shared, not ported.

## Done
- Theme: Android's colours, Lucide icons, Plus Jakarta Sans / Doto / DM Serif / Fraunces, glass-style chips, circles, cards.
- Desk: header, per-shelf titles, chips, bento (Thought of the day, Recent fan, Files, notes, to-do pills, voice, images), create dock (+ fan, mic).
- Files: Recent / Starred / On this Mac, search, kind chips under the search (his feature), file menu, thumbnails; "Allow access to my documents" (his all-files idea).
- Tools: the Android Tools screen (tone cards, serif titles, category chips) wired to real engine tools.
- Viewer: continuous pages (retina), glass top bar, slider + dock, text selection, search, highlight/underline/strike/note/draw, Edit text, Fill & Sign (+ signature pad), organize pages, crop, compress, export, protect, OCR, split, watermark, read aloud (`say`), bookmarks, properties, undo/redo/save, two-page mode.
- Word / slides open in the same viewer; spreadsheets in a canvas grid with formula bar, tabs, edit + save.
- Notes: Markdown text, to-do lists, photos, voice recording (cpal) + playback, thought of the day.
- Welcome (4 pages), Settings, drag-and-drop open, password prompt, `packaging/package-mac.sh` (.app + DMG).

## Not done yet
- Real backdrop blur on glass (iced has no backdrop filter): glass is a wash + rim. A wgpu blur or NSVisualEffectView is the next step.
- Quick Look preview, widgets, mind maps, photo editor, QR tools, Recently Deleted, saved links, folders on the desk.
- Finder "Open With" (needs winit's open-file event); drag-and-drop works.
- Word/slide editing (engine supports it through `word_command`), present mode for slides.

## Feature map (Android -> Mac)
| Android | Mac | Notes |
|---|---|---|
| Viewer, tools, sign, forms, OCR | iced viewer + `MobileSession::execute` tools | engine does the work; UI = tool sheets |
| Word / PPT / Excel view+edit | same bridge calls (`word_command`, `sheet_*`) | Excel grid drawn with iced canvas (port of SheetViewer.kt) |
| Desk: notes, to-do, voice, photos | JSON store in ~/Library/Application Support/Artefact | port `markdown.rs` already in engine; MindMap, PhotoEditor later |
| Liquid glass UI | transparent window + NSVisualEffectView (objc2) + wgpu blur | |
| Quick Preview card | Quick Look extension / spacebar preview | later |
| Widgets | WidgetKit (Swift) is the only native route; skip or later | |
| Share/Print | NSSharingService / `craft-print` (already a workspace dep) | |
| **Abhishek's: Files type chips** | chip row under search in Files | already merged upstream (#316) |
| **Abhishek's: retyped-text clip fix** | engine fix, shared automatically | merged upstream (#314) |
| **Abhishek's: All-files access** | "On this Mac": scan chosen folders (no sandbox) / Full Disk Access prompt | Android-only upstream, NOT merged |
| Abhishek's: plain launcher icon (WIP) | .icns from the plain icon | local only |

## Milestones
1. Viewer parity: thumbnails sidebar, continuous scroll + tiles, text select/search, outline, tabs.
2. Files screen: Recent / On this Mac (his all-files idea) / type chips; drag-and-drop; file associations.
3. Edit tools: annotate, text edit, forms, sign, compress/combine/split via `execute`.
4. Office: Word edit, slides present mode, Excel grid.
5. Desk: notes, to-dos, voice, photos, glass theme (his palette: tokens from ClearTheme.kt).
6. Packaging: `.app` + DMG (reuse Rust-Gaane `packaging/package-mac.sh`), signing/notarisation.

## Using rust-anything
It ports TS/Python/Go/Kotlin units with record->replay parity gates. Use it only for pure-logic Kotlin
that is NOT already in the engine (e.g. `DocumentTypes`, note/to-do store, thought-of-the-day, recents
rules): `rust-anything analyze android/` then port unit by unit with `gate`. Not for Compose UI.
