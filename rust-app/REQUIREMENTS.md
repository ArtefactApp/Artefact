# Requirements for contributing to Artefact in Rust

Artefact's UI is being rebuilt in Rust on [rust-glass](https://github.com/ArtefactApp/rust-glass),
our liquid glass UI library. These are the rules every change has to meet: from people, from AI tools,
from anyone. A change that misses one of them isn't merged, however good the code is.

## 1. The bar: premium, not "AI slop"
Artefact should feel like a first-party app. Before you open a PR, check every point:

- **No scrollbars.** Every scroll area hides its bars.
- **Edge fades everywhere.** Wherever content scrolls under a header, toolbar, dock, button or the
  screen edge, it fades out softly. Nothing slides sharply under anything.
- **No ghost text.** When a title or label changes, the old text is gone as the new one arrives.
  Nothing stays half faded, nothing gets stuck mid-animation. Every animation settles.
- **Calm motion.** Quick, purposeful, rust-glass springs. No extra bounces, no long sequences.
  When in doubt, less.
- **Controls keep their size.** A button or chip never looks smaller after you press it.
- **Glass behaves like glass.** Pills that sit side by side fuse like the split button; they don't
  fade or slide in and out.
- **Expressive type.** Each screen's title uses its own font, as in the Kotlin app (Outfit, Plus
  Jakarta Sans, Doto, DM Serif, Fraunces, Bricolage).
- **Reorder from the grip.** Lists you can reorder still scroll normally; dragging starts from the
  six-dot grip only.
- **Light and dark.** Every screen works and looks right in both.

## 2. Use the library, not your own look
- Layout comes from the Kotlin app: what is on a screen, where, and what each tap does.
- Everything else comes from rust-glass: glass, colours, spacing, controls, motion, haptics.
  Prefer its modern components: button groups, split button, icon buttons, segmented controls,
  tab bar, search button, morph menus, toasts, alerts, sheets, sliders, toggles, distortion waves.
- Missing a widget? Build it from rust-glass primitives, keep it reusable, and say so in the PR,
  so it can move into the library.

## 3. Human testing is required
AI-generated code is welcome. Untested code is not. Every PR needs:

- **A run on a real phone** (Android), or on desktop for desktop-only changes. Say which device.
- **Before and after**: screenshots for layout, a short screen recording for anything that moves.
- **Both themes** checked, and the screens your change touches opened and used by you, not only by
  a test.
- **No new jank**: scroll, open and close the screens you changed. If something drops frames, say so.
- `cargo build`, `cargo clippy` and the tests pass.

If an AI tool wrote the change, that's fine; you're still the one who checked it on a device.

## 4. Product rules
- No ads, no tracking, no network access. Everything happens on the device.
- No new permissions without talking about it in an issue first.
- Licences: MIT or Apache-2.0, like the rest of the project. Credit code and assets you borrow.

## 5. How to start
- Open an issue (or comment on the help discussion) before anything big, so we can agree on it first.
- Keep PRs small: one screen, one component, or one fix.
- Read [DESIGN.md](DESIGN.md) for how the app looks and moves.
