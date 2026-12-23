# 52 QR tools

**There are no QR tools in the Kotlin app.**

How this was checked (case-insensitive search for `qr`, `barcode`, `zxing`):

- All Kotlin under `android/app/src/main/java/com/chethan616/clearpdf/`: no QR or barcode code. The only hits were unrelated substrings such as `sqrt` (e.g. ui/viewer/VoiceSheet.kt:184, ui/home/Cards.kt:457).
- `android/app/build.gradle.kts`: no barcode / ZXing / ML Kit dependency.
- `android/app/src/main` XML (manifest, resources): no QR strings or activities.
- Rust engine (`engine/`): the only `qr` hit is the RTF paragraph alignment keyword `\qr` (align right) in engine/crates/create/src/office/rtf.rs:734-738, not a QR code.

The tool lists confirm it. `ToolScreen` has seven cases (Compress, Combine, Protect, Create, Crop, Export, Scan) (ui/ToolScreen.kt:4-11). The Tools tab catalog has no QR entry (ui/desk/Common.kt:86-110).

## Rust port notes
Nothing to port. A QR feature would be new work. rust-glass has no QR or barcode widget (widgets folder: button, checkbox, collapsing, color_picker, dialog, drag, drag_drop, image, list, menu, panel, popup, press, progress, scroll, search, segmented, slider, tab_bar, text_edit, thumb, toast, toggle, window).
