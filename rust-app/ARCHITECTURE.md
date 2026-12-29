# rust-app: Artefact UI on rust-glass (layout replica, no backend yet)

Goal: every Artefact screen rebuilt with the [rust-glass](https://github.com/ArtefactApp/rust-glass)
library (branch `app-features`), same LAYOUT as the Kotlin app, but every look, value and motion from
rust-glass. No backend yet: screens run on mock data (`mock.rs`). The engine (`engine/` in this repo)
is wired in later.

## Sources
- Layout: `migrate-rust-ui-docs/screens/NN-*.md`, sections "Purpose", "Layout", "Components",
  "Interactions". Screenshots of the Kotlin app: `migrate-rust-ui-docs/screenshots/<area>/`
  (listed in `screenshots/INDEX.md`).
- Take from the Kotlin app: what is on the screen, where, in what order, what each tap leads to,
  and the fonts (each screen's title family, the desk card wordmarks).
- Take nothing else from Kotlin: no dp values, colours (except brand wordmarks), springs, settings,
  glass styles. Use rust-glass's theme, spacing, controls, motion and haptics as they are.
- Components: use rust-glass's own, and the modern ones first: button groups, split button,
  icon buttons, the button styles (regular, prominent, clear, plain, disabled), the +/− button group,
  buttons on a glass panel, segmented controls, tab bar, search button, morph menus (colour picker
  morph menu, tinted morph menu), toast, alert with its toast, sheets, sliders, toggles, lists,
  distortion waves, full Motion & Haptics. How each is used: rust-glass `examples/showcase/src/pages/*.rs`.

## Layout of the crate (keep it)
```
rust-app/
  Cargo.toml          workspace: members = ["app", "android"]; own [workspace], NOT part of rust-glass's
  app/                lib + desktop bin, like rust-glass examples/showcase
    Cargo.toml        rust-glass from git (ArtefactApp/rust-glass, branch app-features)
    src/main.rs       desktop window, phone size by default (like the showcase)
    src/lib.rs        ArtefactApp: impl rust_glass::App; owns Shell + every screen's State
    src/shell.rs      Route enum, back stack, page transitions, Back key, insets
    src/mock.rs       fake documents, notes, to-dos, recents, thought of the day
    src/screens/mod.rs
    src/screens/<screen>/mod.rs   one folder per screen
    src/kit/          widgets the screens share that rust-glass doesn't have (yet)
  android/            cdylib + gradle project, copied from rust-glass examples/showcase-android
```
Screen API (every screen the same):
```rust
#[derive(Default)] pub struct State { /* the screen's own state */ }
pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut crate::shell::Nav, data: &mut crate::mock::Data);
```
`Nav`: `push(Route)`, `back()`, `replace(Route)`, `current()`. Routes: Home, Files, Tools, Settings,
GlassAndMotion (Material Lab + Motion & Haptics), Onboarding, Viewer(DocId), Pages(DocId), Note(NoteId),
Todo(ListId), MindMap(MapId), PhotoEditor(PhotoId), Sheet(DocId), ToolScreen(ToolKind), Thoughts, QrScanner.
My QR code is a sheet over the desk, asked for through the context (`screens::qr::request_my_qr`) and drawn by
`screens::qr::overlays`; the QR maker (types, library) is `ToolScreen(ToolKind::Qr)`.
Unfinished routes show a placeholder page.

## Quality rules (non-negotiable, every screen and component)
Premium, polished, Apple-HIG-level UI. Not "AI slop". Before opening a PR, check every item:
- No scrollbars anywhere: every ScrollArea uses `.hide_bars()`.
- Every scrolling area fades its edges where content goes under something: `.fade(top, bottom)` /
  `.fade_sides(..)`, so nothing scrolls sharply under a header, toolbar, dock or screen edge.
  Headers that content scrolls under get a soft fade/blur band, never a hard overlap.
- Fades everywhere (the owner's rule): nothing on screen pops in or out. Every element that appears,
  disappears or changes (sheets, menus, toasts, bars, chips, badges, labels, icons, buttons, list rows,
  images, empty and loading states, page and tab content) fades with a short rust-glass transition
  (opacity, optionally a small rise or scale), never an instant cut. Scrub open/close/change captures
  frame by frame before calling a screen done.
- Transitions: no ghost text. When a title or text changes, the old one must never stay visible or
  half-faded; use a short, modern transition (e.g. a quick blur/fade + small slide, the new text in
  as the old leaves). Nothing may get stuck at a half value; every animation must settle.
- Motion is restrained: quick, purposeful, rust-glass springs; no over-animated bounces or
  sequences. When in doubt, less.
- Things that look like the split button (two glass pills side by side) behave like it: the pills
  fuse/collide with liquid glass, they don't fade or page in/out.
- Pressing a chip/button must never make it look smaller afterwards; selected state keeps the size.
- Expressive type like the Kotlin app: each screen's title uses the same font family as Kotlin
  (Outfit, Jakarta, Doto, DM Serif, Fraunces, Bricolage; see ClearTheme.kt / migrate docs).
- Drag-to-reorder lists scroll normally; reordering starts only from the grip (6 dots).
- Performance: no per-frame allocation storms, cache layouts, request repaint only while
  something moves. Smooth on the phone.

## Working on a screen
- Keep a change inside `rust-app/`, to the files of the screen or component you're working on.
  Shared files (`shell.rs`, `lib.rs`, `mock.rs`, `screens/mod.rs`, Cargo files): small, focused edits.
- Missing widget? Build it from rust-glass primitives (Painter, Glass, Spring, PressEffect...) in
  `app/src/kit/<name>.rs`, keep it reusable, and say so in the PR so it can move into the library.
- Don't change the Kotlin app or the engine from a rust-app PR.
- `cargo build`, `cargo clippy` and the tests pass; then the human checks in
  [REQUIREMENTS.md](REQUIREMENTS.md) section 3.

## Building
- Desktop: `cargo run -p artefact-app` (a phone-sized window). Headless captures:
  `cargo run -p artefact-app -- --capture captures --route home [--dark]`.
- Android: `rust-app/android/build.sh` (add `install` to install with adb). Needs the Android SDK
  and NDK, JDK 17+ and cargo-ndk.
- Changing rust-glass at the same time: copy `.cargo/config.toml.example` to `.cargo/config.toml`
  and point it at your local rust-glass checkout.
- Rules for contributions: [REQUIREMENTS.md](REQUIREMENTS.md). Look and motion: [DESIGN.md](DESIGN.md).

## Backend contract (engine wiring)
Screens never call the engine directly. They go through `app/src/backend/` (owned by the engine
wiring work):
- `backend::Backend` — one trait for everything a screen needs from documents: list/recents/starred,
  open/close, page count and sizes, render a page TILE at a scale to RGBA (async: request, then poll a
  ready queue; never block the frame), thumbnails, text layout per page (glyph boxes for selection),
  search, annotations (list/add/edit/delete), form fields, save/save-as/export, sheet cells, Word
  paragraphs, slides. Units: PDF points, 0-based pages.
- `backend::MockBackend` — fake documents with drawn pages, so screens work before the engine is wired.
- `backend::EngineBackend` — the real engine (`engine/mobile`, crate `artefact-mobile`), called
  directly from Rust on a worker thread (no JNI/UniFFI on this path).
- Work happens off the UI thread; results come back as events the screen polls each frame, and the
  screen requests a repaint only while something is pending or moving.

## The viewer and editors
- `kit/doc_shell.rs` — the shell every document viewer shares, after iOS 27 Preview: toolbar items as
  data (`Item`: title, symbol, group, placement, priority, kind, active, enabled), `Metrics` (sizes
  measured from the owner's iPhone: 44 pt circles 16 or 20 pt in at the safe area, 48 pt bottom groups
  28 pt from the sides and 28.5 from the foot, never closer than the navigation bar + 8), `top_bar` (leading circles, the plain
  title with its document menu, trailing circles), `bottom_bar` (two glass groups laid out from their
  symbols' ink widths, items of least priority dropped when room runs out), `edge_bands`,
  `page_indicator` and `Swap` (text that changes without ghosting). Menus are drawn by the caller's
  `menus` callback inside the library's morph menu. The PDF viewer builds its items in `viewer/bars.rs`.
- `kit/thumb_sidebar.rs` — the thumbnail sidebar, after Preview's on the owner's iPhone: a column 134.5 pt
  wide (thumbnails 111 wide, 12 in and 12 apart, the first 22 below the top bar, corners of 8) that slides
  in from the leading edge on a critically damped spring and pushes the pages aside (Reduce Motion: the
  pages move at once, the column fades). It is content, no glass; the current page wears a black veil at
  0.2 and a 20 pt glass ••• whose page menu (titled "Page N", rows given by the caller) morphs out of it.
  Tap goes to a page, touch and hold opens the menu, hold then move carries the page (the others slide
  aside, the column scrolls near its ends). Only the rows on screen are laid out; `visible()` says which
  pictures to ask for. `push()` is the width the pages give up; `open_now()` keeps it as a still column
  (tablets). The shell takes it into account: `Top::sidebar` moves the Thumbnails circle to the column's
  corner and fades Back, `bottom_bar`'s `cover` makes the leading group give way from its leading end.
  The viewer's use is `viewer/sidebar.rs` (pictures, page menu, page edits with Undo toasts); the canvas
  holds new tiles and keeps zoomed pages' size while the column slides (`Canvas::set_resizing`), and a
  pinch that spreads the pages by an eighth puts the column away.
- `screens/viewer/` — the document viewer: `mod.rs` (screen, bars), `canvas.rs` (pages: tiles, zoom,
  pinch, fling, scroll modes). It exposes a `PageMap` (page rect on screen <-> page points) and an
  overlay hook so other modules draw and take input on top of pages.
- `screens/viewer/annotate/` — annotation and editing tools as an overlay on the canvas, through the
  `PageMap` and the overlay hook only.
- `screens/pages/` — page thumbnails and organize.
- `screens/sheet/` — spreadsheets.
