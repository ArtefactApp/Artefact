# Design: how Artefact in Rust looks and moves

The short version: the Kotlin app's layout, drawn entirely with rust-glass, held to a premium bar.
The rules a change must meet are in [REQUIREMENTS.md](REQUIREMENTS.md).

## Principles
1. **Content first, glass second.** Glass frames content and controls; it never competes with them.
2. **One material.** Every surface wears the user's Liquid glass style (Default, Frosted, Crystal or
   Lite) from Settings. Legibility comes from what's behind the glass, never from a fixed frost.
3. **Calm and quick.** Motion explains where things came from and where they went, then stops.
4. **Expressive type, quiet chrome.** Titles carry personality through their fonts; everything
   else stays out of the way.
5. **Same layout as the app people know.** Positions and flows follow the Kotlin app, so nobody
   has to relearn Artefact.

## Layout
- Screens follow the Kotlin layouts: the desk's two-column cards, the chips under the title, the
  floating + / mic dock, Files' tabs and search, the tools bento, the editor toolbars.
- The full description of every screen is in `migrate-rust-ui-docs/screens/`, with screenshots in
  `migrate-rust-ui-docs/screenshots/`.
- Phone first; tablets and desktop use the same screens with more room, never a stretched phone.

## Surfaces and depth
- Glass for controls, bars, menus, sheets and cards that float; plain paper for document content.
- Everything that scrolls fades at its edges where it meets a header, toolbar, dock or the screen
  edge. No hard lines, no scrollbars.
- Scrims dim and blur what's behind a menu or sheet just enough to bring focus.

## Type
| Where | Font |
|---|---|
| UI text, most titles | Outfit |
| Long-form text | Plus Jakarta Sans |
| Onboarding to-do and pixel accents | Doto |
| The Pdf card wordmark, serif accents | DM Serif Display |
| The Files card wordmark | Fraunces |
| Display moments | Bricolage Grotesque |

Each screen's title uses the same family as the Kotlin app.

## Motion
- Springs from rust-glass's motion settings (Settings ▸ Liquid glass & motion), never hand-rolled
  curves.
- Pages slide with the shell's transition. Titles change without ghosting: the old one is gone as
  the new arrives.
- Menus morph out of the button that opened them; the + fans its create items out of the dock.
- Glass pills next to each other fuse while they move, like the split button.
- Press: controls swell and settle; they never end up smaller than at rest.
- Distortion waves are for moments that matter (finishing onboarding, sending, saving), not
  decoration.
- Reduce Motion is respected everywhere.

## Haptics
Use the library's named feels (tap, press, rise, fall, confirm...), matched to what happened. No
haptic for scrolling or for things the user didn't do.

## Accessibility
- Every control has a label for screen readers.
- Text scales; layouts don't clip at large font sizes.
- Increase Contrast and Reduce Transparency from the library apply everywhere.

## Testing the design
A change is checked by a person on a real device, in light and dark, with before/after screenshots
or a recording (see REQUIREMENTS.md §3).
