# Handoff: image viewer, photo editor, scanner (iOS 27)

Worktree `D:\Artefact-rust-ui-photos`, branch `screens-photos`, from `viewer-ios`. Read
`HANDOFF-viewer-screens.md` first for the shell and the menu rules.

## Done (checked in plain, Legacy, Experimental, light and dark on desktop captures)

- **Image viewer** (`screens/photo_preview`): the shared shell. Back, name, Edit, More (Save to
  Downloads, Full Screen); Markup and Crop | Info, Share; Info sheet; a tap puts the bars away.
  Markup and Crop open the editor in that mode (`photo_editor::start_in`).
- **Photo editor** (`screens/photo_editor`): `chrome.rs` (Cancel, Done, Undo/Redo, More, mode bar),
  `foot.rs` (each mode's strip and ruler row), `controls.rs` (ruler, discs, chips, dots). The editor
  now follows light and dark. Undo/Redo keeps a snapshot after each touch. Cancel asks in a menu
  that grows out of it.
- **Scanner** (`screens/tool_screens/scan.rs` + `scan/review.rs`): review and crop after Files'
  Scan Documents. `kit/doc_shell.rs` gained `tint_word` (the tinted "Save PDF").

Glass is only on floating controls; strips, rulers and chips are flat fills.

## Captures

`cargo test -p artefact-app --lib photo_viewer|photo_edit_modes|scan_modes -- --ignored --nocapture`
(PNGs in `rust-app/captures`). Do not put `timeout` round a build: a killed rustc leaves the
incremental cache broken (delete `target/debug/incremental`).

## Left

- **Live camera screen** (Close, Flash, Filters, Auto Capture, shutter, page stack, automatic
  capture): not built. The phone still opens the system camera. It needs colour preview frames
  (today `host::camera_watch` gives luma only, for QR), live edge detection and capture in Java.
- Scan review: no Rotate (the engine has no rotate for a scan page).
- Editor: Photos' Auto button and Appearance choice are not there.
- Typing a word: the field is left aligned, as before.

## Not verified

Nothing ran on a phone: camera, photo picker, share, Save to Downloads, keyboard position over the
typing overlay, pinch gestures, haptics, frame rate. Text in Tamil/Hindi etc. for the new English
menu words is not translated.
