# Handoff: the remaining screens (worktree `D:\Artefact-rust-ui-docs`, branch `screens-rest`)

Branched from `rust-ui` at d7595149. Nothing pushed.

## Restyled
- Shared: `kit/header.rs` (Back stays put as a 44 pt glass circle, the large title comes back
  small beside it), `kit/rows.rs` (26 pt panels, 52 pt rows, grey value, blue tick, inset
  hairlines), `kit/text.rs` (headings as written, section footers).
- Settings, Glass & motion, Folders, Tools, QR, Page organiser, Audio (voice notes and Read
  aloud). Voice notes' changes are in the Settings commit.
- Onboarding was restyled and then reverted: the owner is rebuilding it.
- Not restyled on the owner's word: mind map, Quick Preview, note and to-do.

## Also on this branch
- The desk checkout's uncommitted work, without the Quick to-do parts (`android/`,
  `widgets.rs`), which another agent owns.
- Spreadsheet thumbnails show the sheet's top corner (`engine/mobile/src/sheets.rs`).
- Row numbers show for real workbooks (`screens/sheet/view.rs`).
- `- [ ]` lines in notes are tick circles (`kit/field.rs`, `Field::checks`).
- A locked note's long-press menu has no Copy.
- The scan's own camera (`tool_screens/scan/live.rs`, `HostBridge.java`): live picture, found
  sheet, torch, Auto/Manual, shutter; falls back to the camera app after 6 s without a frame.

## Not on this branch
- Toasts under the top bar, taking taps only on their button: library branch
  `toast-passthrough` (`D:\glass\rust-glass-toast`), to merge into `app-features`.

## Captures
`cargo test -p artefact-app rest_captures -- --ignored` (`captures/rest`; `REST`, `REST_MODES`,
`REST_SIZE`), `rest_sheet_real` (needs `SHEET_DOCS`), `scan_camera`. Before pictures:
`captures/rest-before`.

## Not verified
- Nothing ran on a phone, and no APK was built. The scan camera's Java was type-checked with
  `javac` only; the Rust side of the Android crate was not compiled for Android.
- Morphs were not scrubbed frame by frame.
- Notes and to-do were not compared with the Kotlin app point by point beyond the tick
  circles and the locked-note menu.

## Tablet and desktop widths
Checked at 800x1280 and 1280x800 (`captures/rest/1600x2560`, `2560x1600`): the screens keep a
centred column. The Read aloud player was made to keep to one too.

## For the owner
- "Unlock note" in the desk menu unlocks without asking for the fingerprint or PIN.
- The scan camera has no Filters button (the looks are chosen in the review).
- Home categories still reorder with up and down buttons, not grips.
- New words ("Flash", "Auto", "Manual", "What is the code for?") are not translated.
