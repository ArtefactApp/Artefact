# Cloud notes: photo editor, Word and slides, read aloud and voice notes

Built on branch `rust-ui-cloud` (from `rust-ui`), on mock data, with rust-glass `app-features`
(`223a264`). The cloud box has no GPU, so **none of it was seen on screen**: it builds, `cargo clippy
--all-targets` is clean, and the unit tests plus scripted GPU-less runs of each screen pass (see
"How it was checked"). Please look at every screen with `--capture` on a machine that has a GPU before
trusting the look. Nothing outside `rust-app/` was touched; none of `backend/`, `screens/viewer/`,
`screens/pages/`, `screens/sheet/`, `screens/home/` was edited.

## What was built

### Photo editor, `screens/photo_editor/` (`Route::PhotoEditor`, already wired)
- Always dark (`#090A0F`); glass top row (Cancel, mode switch with a sliding Sky thumb, Done), two
  glass bars below. Done is tinted Sky while something changed; Reset (Lemon) fades in beside it.
- **Adjust**: 12 adjustments (exposure, contrast, highlights, shadows, whites, blacks, vibrance,
  saturation, clarity, sharpen, vignette, texture), one rust-glass `Slider` at a time with a readout
  (true minus, Lemon when set), tick every 1/40 of the range, tap through zero, snap to zero, a tab
  strip with a Lemon dot on tabs that are set. Hold the picture to compare with the original. Double tap
  zooms.
- **Crop**: the whole turned picture straightened, dimmed outside the frame, thirds grid that fades in
  while dragging, corner arms and (Free only) edge handles, corner/edge/inside drags with the
  constraint maths of `PhotoMarks.kt` (`geometry.rs`, unit tested), straighten ruler dial (+-45,
  snap to 0, tick per degree, double tap resets), Rotate, Mirror, eight shapes.
- **Blur**: blur, pixelate, erase strokes; brush size slider with dot preview; undo per tool.
- **Draw**: pen strokes as rust-glass vector paths (`stroke_path`, round caps), ten inks, width
  slider, undo per tool.
- **Text**: tap to add, drag to move with a centre guide that snaps, pinch to size, ten inks, font and
  style cycle, Edit, Delete, full screen typing overlay (kit `Field`), blank word is dropped.
- **Pinch zoom** (`ui.pinch`, `kit::canvas::Canvas`) in every mode except Crop.
- **Save**: Done writes a `PhotoEdit` summary to `data.photo_edits` and toasts; Cancel discards.
  Opening it again starts fresh.
- The picture is a procedural mock scene developed on the CPU (`develop.rs`) at 420 px, the way the
  engine's `PhotoEditor.render` would: orientation, straighten, crop, then the adjustments, with blur
  and pixelate masks sampled per pixel.

### Word and slides, `screens/office/` (`Route::Office(DocId)`, new)
- **Word / text**: scrolling pages of paper (light and dark), paragraphs paginated by measured height,
  headings, bullets, numbering, page chip in the header ("Page 2 of 4"). **Edit**: tap a paragraph to
  make it a text box (2 pt Sky edge), the dock above the keyboard (Done + scrolling keys with a lit
  state: undo, redo, bold, italic, underline, bullets, numbering, align x3, heading, body), undo steps,
  Done saves to the mock.
- **Slides**: `kit::pager::Pager` snapping pager of 16:9 cards (Fraunces titles), "3 of 18", notes
  card (tap opens the Speaker notes sheet, "This slide has no speaker notes." when empty).
- **Present**: black, full screen, slides fitted, Close circle, "n of N", tap right 65 % next, left 35 %
  back, tap past the last ends the show, Escape closes.
- Bottom bar (5 round glass buttons on one piece of glass): Edit or Present, Read aloud, Export as PDF,
  Save as (sheet with the engine's formats), Print. More menu: Star, Present, Speaker notes, Read
  aloud, Print. Export and Print only toast (mock).
- Content comes from `mock_office.rs` (made on first use per document, kept in `data.office`).

### Read aloud, `screens/audio/` (`ToolKind::ReadAloud`)
- Player bar (`player.rs`, reusable by the viewer): voice badge, title, "Read aloud · Page x of y",
  speed menu (0.5x to 2.0x, check on the current), wavy progress (drifts while playing, eased), back
  15 / play-pause / forward 15 (the "15" over the arrows), Stop in the corner.
- The reading (`read_aloud.rs`): paragraph tinted pale yellow, word stronger yellow, the page eases to
  the paragraph, tap a word to move the reading there, 15 s = about 32 words at 1.0x, finishes and
  "Read again". A timer says the words (160 wpm x speed); nothing is spoken.
- Reads `data.read_aloud_doc` (set by the office bar), else document 1.

### Voice notes, `screens/audio/` (`ToolKind::VoiceNotes`)
- Cards (periwinkle gradient, waveform with played part, tap to play/pause, tap or drag the wave to
  seek, menu: Rename, Save to Downloads, Pin, Delete). The mic circle becomes the dark recorder capsule
  (Cancel, pulsing dot, time, 22 live bars, Stop), name sheet on stop ("Name this voice note", Save),
  under 0.6 s is not kept (Reject haptic and toast), 30 minute limit with the 29 minute warning.
- `voice_sheet.rs`: the voice comment sheet (records at once, Stop, listen with seek, Delete, Record
  again, Post). Reachable from the "Record a voice comment" link at the foot of the Voice notes list;
  exposed (`VoiceSheet`, `voice_sheet::show`) for the viewer's comment tool.

### Shared pieces (candidates for rust-glass)
`kit/line_icons.rs` (52 vector line icons drawn with `stroke_path`, no textures), `kit/line_group.rs`
(`LineGroup`: round buttons on one glass piece; `LineButton`: round glass button of any size with a
badge), `audio/waveform.rs` (waveform and wavy progress), `soft.rs` (test only: a GPU-less rig that
steps the app on a bare `Context`).

## What is mock
Pictures (procedural scene), Word and slide content, every save/export/print (toasts), the microphone
(levels from a timer), speech (a word timer), playback (a position timer), voice waveforms (from the
note's id). `data.photo_edits`, `data.office`, `data.read_aloud_doc` are new mock fields; three voice
notes were added to the mock.

## Known gaps
- Never seen on screen (no GPU): spacing, glass legibility on the dark ground and the light/dark
  checks still need a human pass. Likely spots: the adjust tab strip heights, chip widths in the crop
  bar, the word-dock key spacing, the voice capsule at 320 pt width.
- Text labels are drawn upright: rust-glass cannot draw turned text, so pinch rotation and the
  "level with the horizon" rotation are stored on the label but not shown. Tag/outline styles use
  offset copies of the text, not a real stroke.
- Blur and pixelate are per-pixel in the mock scene; with real photos they must come from the engine
  (or an offscreen layer). The label dashed frame uses rust-glass dashes.
- The crop frame has no animation when entering or leaving Crop mode.
- Word underline for wrapped paragraphs is approximate; no text selection or caret overlay (as in
  Kotlin). Word editing has no keyboard-over-dock avoidance beyond the shell's area.
- Escape ends editing/typing/Present; there is no hardware Back handling beyond the shell's.
- Present does not hide system bars (platform).
- Nothing was pushed from the cloud box until the GitHub App was fixed; see the git log.

## What the local work must wire
- `screens/home/mod.rs` (`Card::Doc`) opens documents with `Route::Viewer`; it should send Word, Slides
  and Text documents to `Route::Office(id)` like `screens/files/actions.rs::open` now does (that one
  edit was made). Search results, recents and the viewer's own "open" path likewise.
- A PDF's viewer can embed `audio::player::Bar` for Read aloud, and `voice_sheet::VoiceSheet` for the
  Comment tool; both have no dependency on this screen's state.
- The Tools tab tile "Read aloud" should push `Route::ToolScreen(ToolKind::ReadAloud)` after setting
  `data.read_aloud_doc = Some(doc)`; "Voice notes" pushes `ToolKind::VoiceNotes`. Both routes now draw
  these screens (arms in `screens/mod.rs`).
- Photo editor: entry points already push `Route::PhotoEditor`. Saved edits are in
  `data.photo_edits`; the notes' pictures still draw from `Photo::seed` and do not show them.
- Add `"office"`/`"word"`/`"slides"` (done) and the audio routes to the capture list if wanted:
  `--route office`, `--route slides`, `--route photo`.

## How it was checked
`cargo build -p artefact-app`, `cargo clippy -p artefact-app --all-targets` (clean), `cargo test
-p artefact-app` (72 passed). Each screen has scripted tests that drive taps, drags, holds and typing
through `soft::Soft` (no GPU) and assert on the state: mode switch, sliders, compare-on-hold, crop
corner drag, dial, shapes, strokes and undo, text, save and cancel, zoom; Word edit/format/undo,
paging, Present taps, Save as, Read aloud hand-over; reading clock, skip, stop, recording, naming,
cancel, card playback and the voice comment sheet. Geometry, develop, masks, placement, waveform and
reader logic have plain unit tests.

## Quick preview (Quick Look), `screens/quick_preview/` (`Route::QuickPreview(DocId)`)
The floating card of doc 72, in Rust: dim, 84 % card with 34 pt corners on the paper colour, header
with handle, title, "DOCX · 4 pages · 96 KB", More (Share, Save to Downloads, Open with) and Close,
pages / deck / sheet scrolling under a header ground, the Open pill, toasts, drag the header down 110
pt to close and up 88 pt to open (ticks when crossing), Escape, tap on the dim. Its glass is the
library's own, so it follows every glass setting (Default, Frosted, Crystal, Lite, Legacy, fine-tune)
and the motion settings with nothing to wire. A column of 640 pt on wide windows. In the app it
opens from Office ▸ More ▸ Quick preview (a dev entry) and `--route preview`.

### The Android side of Quick Preview (written, not built)
- `QuickPreviewActivity.java` (new, `android/.../rustui/`) with its manifest entry (own task, not in
  Recents, `Theme.Artefact.Preview`, VIEW filters for pdf, images, text, markdown, csv, doc/docx,
  ppt/pptx, xls/xlsx, odt/ods, rtf on content and file URIs). It copies the file into
  `cache/preview/`, sets `ARTEFACT_PREVIEW` and `ARTEFACT_PREVIEW_NAME`, and starts the library. The
  card asks it for things through the library's open-link channel with `https://artefact.preview/…`
  (the only host-to-Java channel there is without changing rust-glass): `expand` (starts
  `ArtefactActivity` with `RUST_GLASS_ARTEFACT_OPEN`), `share`, `save` (MediaStore Downloads on 29+),
  `with` (a chooser that leaves out Artefact). Close is the library's `Close`, which calls
  `glassMoveToBack`; the activity overrides it to `finish()`. Leaving for another app ends it, except
  for Share and Open with.
- `ArtefactActivity.java` now sets `ARTEFACT_SYSTEM_DARK`. `android/src/lib.rs` reads what the
  activities handed over (`launch.rs`), takes it out of the environment, and starts
  `ArtefactApp::launched`: a file to preview opens the card as the first screen (Back or Close leaves
  the app), a file to open shows in full above the desk, with Quick Preview off it opens in full.
- **Theme and settings**: the theme choice and the Quick Preview switch are kept in
  `files/prefs.txt` (and `files/quick_preview_off` for Java, which cannot ask Rust), written whenever
  they change and read at every start, so the card, which is another activity, wears the chosen
  theme and glass; "System" now follows the system's dark mode (before it was always light). The card
  takes every glass setting live because it uses the theme's glass.
- **Not done, and why**: the library draws on an opaque surface, so the app that opened the file does
  not show behind the card (rust-glass: transparent window, a premultiplied alpha mode and a renderer
  whose scene keeps alpha; and the OS blur-behind flag from Java). Until then the card floats over
  its own dimmed sky. None of the Java, manifest or the `cfg(android)` lines of `android/src/lib.rs`
  could be compiled here (no Android SDK, NDK or target): build it with `rust-app/android/build.sh`
  and expect to fix typos. The pages are mock; real ones need the engine backend. The glass
  and accessibility settings (style, Legacy, tint, adapt, reduce transparency and motion, contrast)
  are kept too, in `prefs.txt`, and put on the theme in the first frame of every start.
