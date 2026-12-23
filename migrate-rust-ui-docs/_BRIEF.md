# Brief for every agent writing these docs

Goal: a complete, exact description of the Kotlin/Compose Artefact app so it can be
rebuilt 1:1 on the rust-glass UI library (D:\glass\rust-glass) with the existing Rust
engine (D:\clearPDF_V2\engine). Someone who never saw the Kotlin app must be able to
rebuild every screen, pixel and behaviour from these docs and the screenshots.

## Rules
- READ ONLY in D:\clearPDF_V2 except this folder (D:\clearPDF_V2\migrate-rust-ui-docs).
  Never edit, format, stage, commit or build anything else. No git commands that change state.
- Facts only from the code. Cite every fact as `path:line` (path relative to
  D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\ or engine\...).
  When unsure, say "unclear" with the lines you looked at. Never guess.
- Exact values: dp sizes, paddings, corner radii, colours (hex + alpha), font size/weight,
  icon names, spring damping/stiffness, durations, delays, easing, alpha, z-order,
  haptic kinds, string resource ids and their English text.
- Plain English, short sentences. Markdown. Tables for values.

## Per-screen doc template (screens/NN-name.md)
1. Purpose: one paragraph, how the user gets here (every entry point) and leaves (every exit, Back).
2. Layout: top to bottom, back to front. Every element with its size, position, padding, alignment,
   material (glass style / plain), colours light + dark, typography. Safe areas, insets, keyboard (IME) behaviour,
   phone vs tablet/landscape differences.
3. Components: every button, chip, field, list row, menu, sheet, dialog, toast on the screen. For each:
   component used (link to components/*.md), label/icon, states (idle, pressed, disabled, selected, loading,
   error, empty), what tap / long-press / drag / swipe does, haptic, accessibility label.
4. Interactions and motion: gestures, scrolling (fling, overscroll, nested), drag-and-drop, text cursor,
   selection handles, magnifier, pointer/mouse/stylus/hover, keyboard shortcuts, every animation with its
   spec, enter/exit transitions, shared-element morphs.
5. State: what the screen reads and writes (ViewModel fields, prefs/DataStore keys, saved state, process death).
6. Backend: every engine (Rust) call, Android API (SAF, MediaStore, intents, permissions, services,
   notifications, TTS, camera, share), files read/written, threading, progress, cancel, errors and how they show.
7. Edge cases: empty, huge files, password PDFs, failures, offline, rotation, multi-window, RTL, large font, dark mode.
8. Screenshots: list the files in ../screenshots/ that show this screen (filled in on the second pass).
9. Rust port notes: which rust-glass widget maps to each component (widgets in
   D:\glass\rust-glass\crates\rust-glass\src\widgets: button, checkbox, collapsing, color_picker, dialog, drag,
   drag_drop, image, list, menu, panel, popup, press, progress, scroll, search, segmented, slider, tab_bar,
   text_edit, thumb, toast, toggle, window), and what is MISSING from rust-glass.

## Component docs (components/name.md)
Same depth: anatomy, every parameter, every state, exact drawing (layers, shaders, blur, tint, shadow, highlight),
press/drag physics, morph, haptics, accessibility, where it is used (list of screens).

## Backend docs (backend/name.md)
Each engine function / Kotlin bridge: signature, what it does, threading, errors, which screens call it.

## Files
Write only your own files (named in your task). Other agents write in parallel.
Update README.md index? No: only the lead does that.
