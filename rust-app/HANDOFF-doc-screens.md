# Handoff: the slides, Word, text and Markdown screens (worktree `D:\Artefact-rust-ui-docs`, branch `screens-docs`)

Written 2026-12-30. Branched from `rust-ui` at aa008c8d. `rust-ui` has moved on since (folders, the
Genie open and close, page menu, Find count): merge it in before anything else.

## Done
- **Slides** (`screens/office/`): the viewers' shared shell (Thumbnails, Back, title with its document
  menu, Present, More; Info and Share at the foot), the PDF viewer's thumbnail sidebar, "3 of 18" over
  the slide (opens the sidebar), presenter notes as plain text under it (More hides them; a tap opens
  the sheet). The glass notes card and the five-button bar are gone. Present is unchanged, but now asks
  for the immersive window and keeps the screen on.
- **Word**: pages on the desk, Edit / Info / Share at the foot, "2 of 4" while scrolling. Edit mode is
  the PDF's: tinted button beside More, Undo and Redo, editable paragraphs outlined; while one is open,
  B I U, Aa, alignment and list panels on the bottom row. Escape closes a panel, then the mode.
- **Plain text**: one sheet to the screen's edges, no page cards, no format keys.
- **Markdown**: `.md` goes to its own page again (`screens/mod.rs`; it had been opening as plain text),
  restyled: Back, title, More (Share, Open as pages); Add and Share at the foot; the format bar over
  the keyboard while writing.
- Sheets (Info, Export, Slide Notes) wear the viewer's sheet header.

## Where things are
- `office/chrome.rs` (bars and menus), `office/mod.rs`, `slides.rs`, `word.rs`; `note/md_screen.rs`.
- Outside those: `viewer/bars.rs` `doc_header` is `pub(crate)` and takes plain values;
  `kit/editor.rs` has `page_in` (an editor page between the shell's bars).
- Captures (ignored tests in `office/captures.rs`, plain, Legacy, Experimental, light and dark):
  `office_slides`, `office_word`, `office_text`, `office_markdown`.

## Left
- No slide editor: the app has none (the engine side is not wired), so a deck has Present only.
- No Find in Word, text or slides (the old screens had none). The PDF's Find draws its hits through the
  page canvas, which these screens do not use.
- No thumbnail sidebar for Word (its pages are laid out here; there are no pictures of them).
- `quick_preview` was not restyled.
- Toolbar and menu words added here are not translated ("Presenter Notes", "Export as PDF",
  "Save to Downloads", "Paragraph", "Task", "Paragraph style", "List", "Align text").

## Library (rust-glass) notes
- A toast lies over the top bar and takes its taps: the "Tap a paragraph" toast blocked Done, so it was
  removed. "Changes saved" still covers the bar while it shows. A toast should pass taps through outside
  its own action, or sit below the bar.
- Sheet detents are still wanted (see the viewer handoff).

## Not verified
- Nothing has run on a phone: keyboard heights (desktop captures have no keyboard), the format bars
  over it, caret following, haptics, immersive Present, 120 fps.
- Captures use the mock backend (slide pictures are block glyphs), except Markdown, which reads a real
  file. `office_real_word_and_deck` (needs `OFFICE_DOCS`) was updated but not run.
- The menu morphs were checked at rest, not frame by frame.
- Rename and Move from the document menu were not exercised.

## Pitfalls
- A sheet opened while a finger lifts, and a control under a toast, both look like dead taps.
- In a capture, move the pointer to the spot in a step of its own before the finger goes down, or the
  slide pager reads a drag.
