# Artefact (Kotlin) UI screenshots

Captured from the DEBUG build (com.chethan616.clearpdf.debug, versionCode 30000110, built from the working tree on 2026-12-23) on the Android emulator AVD `api34`, display overridden to 1240x2772 @ 560 dpi (the owner's phone size). Status bar times are emulator time. PNGs are full-resolution `adb exec-out screencap`; `motion/*.mp4` are 620x1386 `screenrecord` clips.

Theme column: `light` = app theme Light/Auto on a light system; `dark-pages` = the viewer's Night mode (app theme still light). How column: taps from the desk (">" = then). "held" means the finger was kept down with `input motionevent` so a pressed/dragging state could be captured.

## onboarding (4)

| File | What it shows | Theme | How |
|---|---|---|---|
| `onboarding/01-page1-hello.webp` | Welcome page 1: Hello, Artefact with tilted cards (Thought of the day, Highlights mascot, Daily overview), Skip chip, page dots, Continue pill | light | Fresh install (pm clear), launch app |
| `onboarding/02-page2-one-desk.webp` | Welcome page 2 (one desk) | light | Onboarding > Continue |
| `onboarding/03-page3-pdf-tools.webp` | Welcome page 3 (PDF tools) | light | Onboarding > Continue x2 |
| `onboarding/04-page4-promise.webp` | Welcome page 4 (promise), Skip faded, Get started button | light | Onboarding > Continue x3 |

## home (30)

| File | What it shows | Theme | How |
|---|---|---|---|
| `home/01-desk-fresh.webp` | Home desk on first launch: Artefact mark, four-dot menu, 'Your Artefacts' title, filter chips (All, Notes, To-Do, PDFs...), cards: Onboarding to-do, Thought of the day, Pdf, Files; create dock (+ and mic) | light | Finish onboarding (Get started) |
| `home/02-desk-menu-open.webp` | Desk four-dot glass menu morphed open: Today, Thought of the day, Files, Tools, Import audio, Dark theme, Settings | light | Desk > four-dot button (top right) |
| `home/03-desk-with-list.webp` | Desk after making a Groceries to-do list: new list card on the desk | light | Make list, Back |
| `home/04-desk-with-notes.webp` | Desk with Launch plan mind map, Design review note, Groceries list, Files, Onboarding, Thought of the day cards | light | After creating note, list, map |
| `home/05-desk-landscape.webp` | Desk in landscape | light | Files > Back (landscape) |
| `home/06-desk-with-docs.webp` | Desk after using documents: Recent PDFs stack card, Snapshots card, notes and lists | light | After opening PDFs, back to desk |
| `home/07-desk-scrolled.webp` | Desk scrolled: header gone, chip row pinned under the status bar, Files card, Groceries list card (ticks), Snapshots card, Pdf card | light | Desk > scroll up |
| `home/08-filter-notes.webp` | Desk filtered to Notes: serif 'Your Notes' title, mind map, note and Thought of the day cards | light | Desk > Notes chip |
| `home/09-filter-todo.webp` | Desk filtered to To-Do: dotted mono 'To-Do Lists' title, Groceries and Onboarding list cards | light | Desk > To-Do chip |
| `home/10-filter-pdfs.webp` | Desk filtered to PDFs: 'Your PDFs' title, Files and Pdf shortcut cards, per-file PDF cards (scan, starred Quarterly Report with page thumbnail) | light | Desk > PDFs chip |
| `home/11-filter-docs.webp` | Desk filtered to Docs, empty: italic serif title 'Your Docs', green mascot, 'No documents yet', Open file button | light | Desk > scroll chips > Docs |
| `home/12-filter-slides-empty.webp` | Desk filtered to Slides, empty: 'Your Slides' bold serif title, star mascot, 'No presentations yet', Open file | light | Desk > Slides chip |
| `home/13-filter-audio-empty.webp` | Desk filtered to Audio, empty: thin 'Voice Notes' title, pill mascot, 'Say something', Record a voice note | light | Desk > Audio chip |
| `home/14-filter-images.webp` | Desk filtered to Images, empty: 'Your Images' title, cloud mascot, 'No pictures yet', Photo note button | light | Desk > Images chip |
| `home/15-chip-long-press.webp` | Long-press on a filter chip: glass menu 'Hide this category' / 'Arrange categories' | light | Desk > long-press Images chip |
| `home/16-card-lifted.webp` | Desk card long-pressed (held): card context menu Pin to the top / Open / Delete under it | light | Desk > long-press Launch plan card (held) |
| `home/17-card-dragging.webp` | Desk card lifted and dragged over others (finger held): menu gone, cards reflow (Recent and Design review moved up) | light | ... drag down while holding |
| `home/18-after-drag.webp` | Desk after the drop: Launch plan card now in the right column | light | ... release |
| `home/19-today-page.webp` | Today desk page on a pink aurora: 'YOUR NAME' (tappable), huge 'Good Morning', tilted cards Thought of the day, Highlights, Daily overview (Wednesday Dec 23, 6 to-dos left) | light | Desk > four-dot > Today |
| `home/20-your-name-dialog.webp` | Your name glass dialog over the dimmed Today page: orange person badge, 'Your name', field hint 'Shown above Today's greeting', Cancel / Done (orange) | light | Today > tap YOUR NAME |
| `home/21-your-name-typing.webp` | Your name dialog with 'Ada' typed, keyboard up | light | Today > YOUR NAME > type |
| `home/22-today-menu.webp` | Today page four-dot menu: Thought of the day, Files, Tools, Settings | light | Today > four-dot |
| `home/23-today-named.webp` | Today page with the name set (ADA above Good Morning) | light | Your name > Ada > Done |
| `home/24-daily-overview.webp` | Tapping the Daily overview card leaves Today for the desk filtered to To-Do Lists | light | Today > Daily overview card |
| `home/25-thoughts-page.webp` | Thought of the day page: Back, More, big two-tone title, shelf chips Text / Images / Audios, stacked note cards (front: Design review with edit pencil), Create new pill | light | Desk > four-dot > Thought of the day |
| `home/26-thoughts-swipe-card.webp` | Thoughts: front card dragged right (finger held), card below (Thought of the day) revealed | light | Thoughts > drag the front card right |
| `home/27-thoughts-next-card.webp` | Thoughts after the swipe: Thought of the day card now in front, Design review behind | light | ... release |
| `home/28-thoughts-images-empty.webp` | Thoughts Images shelf empty: 'Nothing here yet. Create one below.' + Create new | light | Thoughts > Images |
| `home/29-thoughts-audios-empty.webp` | Thoughts Audios shelf empty state | light | Thoughts > Audios |
| `home/30-thoughts-menu.webp` | Thoughts page More menu: New note, Record a voice note, Today, Settings | light | Thoughts > ... |

## create-dock (2)

| File | What it shows | Theme | How |
|---|---|---|---|
| `create-dock/01-dock-open.webp` | Create dock fanned open over the desk: New note, To-do list, Mind map, New scan, Open file, Photos to PDF, Combine files; + turns to close | light | Desk > + (Create) |
| `create-dock/02-option-pressed.webp` | Create fan with the To-do list pill held down (pressed scale/state) | light | Desk > + > finger held on To-do list |

## files (13)

| File | What it shows | Theme | How |
|---|---|---|---|
| `files/01-files-recent-empty.webp` | Files screen: 0 FILES caption, big Files title, search field, Recent/Starred/On device segmented tabs, Recent empty state (No recent files, Open file button), More places: On this device, Photos | light | Desk > four-dot > Files |
| `files/02-starred-empty.webp` | Files > Starred tab empty state | light | Files > Starred |
| `files/03-on-device-first.webp` | Files > On device tab empty state: Files on your device, explanation, Add a folder | light | Files > On device |
| `files/04-on-device-list.webp` | Files > On device listing: Documents folder group with count, rows with file-type tile, name, date and size, star and more buttons | light | Files > On device > Add a folder > Documents > Use this folder > Allow |
| `files/05-file-menu.webp` | File menu morphed from a row: header (thumb, name, date+size, star), circle actions Share/Rename/Print/Open with, rows Edit PDF, Read aloud, Export as..., Compress PDF, Set password, Duplicate, Save a copy, Delete (red) | light | Files > On device > ... on Product Launch.pptx |
| `files/06-rename-dialog.webp` | Rename file dialog with text field and keyboard | light | Files > row ... > Rename |
| `files/07-file-menu-near-bottom.webp` | File menu opened from a row near the bottom (opens upward) | light | Files > On device > ... on Report.docx |
| `files/08-delete-dialog.webp` | Delete file confirmation dialog | light | File menu > Delete |
| `files/09-selection-mode.webp` | Files multi-select mode: header becomes Clear selection (X), 'N files selected', Share (blue), Combine (purple), Delete (red) circles; selected rows tinted with blue check, others show empty circles | light | Files > On device > long-press a row, tap two more |
| `files/10-search-typing.webp` | Files search with query 're' typed, results filtered, keyboard up | light | Files > tap Search your files > type re |
| `files/11-search-no-results.webp` | Files search with no results empty state | light | Files > search 'zzzq' |
| `files/12-files-more-menu.webp` | Files screen More options menu (On device tab): Sort by name, type filters All files / PDFs / Word documents / Presentations / Spreadsheets / Text files / Pictures / Mind maps, Refresh, Add a folder, Stop listing | light | Files > ... (top right) |
| `files/13-landscape.webp` | Files screen in landscape | light | Viewer > Back (landscape) |

## tools (8)

| File | What it shows | Theme | How |
|---|---|---|---|
| `tools/01-tools-screen.webp` | Tools screen: Back, serif 'Tools' title, chips All / Read / Create / Edit / Convert, two-column staggered bento of pastel tool tiles (serif name, caption, large faded icon) | light | Desk > four-dot > Tools |
| `tools/02-tools-scrolled.webp` | Tools screen scrolled: more tiles | light | Tools > scroll |
| `tools/03-tools-scrolled-end.webp` | Tools screen scrolled to the end: ... Encryption, Create PDF, Edit photo | light | Tools > scroll more |
| `tools/04-filter-read.webp` | Tools filtered by Read: only Read aloud | light | Tools > Read chip |
| `tools/05-filter-create.webp` | Tools filtered by Create: New scan, Combine files, Create PDF | light | Tools > Create chip |
| `tools/06-filter-edit.webp` | Tools filtered by Edit | light | Tools > Edit chip |
| `tools/07-filter-convert.webp` | Tools filtered by Convert: Compress PDF, Export PDF | light | Tools > scroll chips > Convert |
| `tools/08-tile-pressed.webp` | Tools tile held down (pressed scale 0.95) | light | Tools > finger held on Compress PDF tile |

## settings (16)

| File | What it shows | Theme | How |
|---|---|---|---|
| `settings/01-settings-top.webp` | Settings top: Back, big Settings title, LOOK & FEEL: theme tiles Auto / Light / Dark (phone previews), App font tiles Outfit / Plus Jakarta Sans / System, rows App language, Liquid glass & motion (Crystal · Bouncy), Haptic feedback toggle; PERSONALIZATION: Your name | light | Desk > four-dot > Settings |
| `settings/02-settings-scroll-1.webp` | Settings scrolled: App language, Liquid glass & motion, Haptic toggle (on), PERSONALIZATION: Your name, Wallpaper tiles Aurora (selected) / Liquid / Gallery; HOME: Documents only, Categories, Search button beside + | light | Settings > scroll |
| `settings/03-settings-scroll-2.webp` | Settings scrolled: HOME section, READING section: Read aloud language, Always open in night mode, Quick Preview (on), Keep copies for Recent, Keep the screen on, Show the status bar in documents, Show the number of search results | light | Settings > scroll |
| `settings/04-settings-scroll-3.webp` | Settings scrolled: rest of READING (Keyboard shortcuts), FORMS: Your name on comments, Offer words you used (on), Clear suggestions; ABOUT | light | Settings > scroll |
| `settings/05-settings-scroll-4.webp` | Settings bottom: ABOUT rows Show the welcome again, Report a problem, Source code, Built with open source; app footer with logo, version 3.0.0-beta.11 (engine 0.14.0), credits text | light | Settings > scroll |
| `settings/06-licences.webp` | Open-source licences page: Back, two-line title, intro, DOCUMENT ENGINES group rows (name, role, licence · authors, open-arrow) | light | Settings > Built with open source |
| `settings/07-licences-scrolled.webp` | Licences page scrolled: INTERFACE group (PdfCraft for Android, AndroidLiquidGlass, ...) | light | Licences > scroll |
| `settings/08-licence-text.webp` | A licence row tapped: it expands with 'The full licence text is with its source.' | light | Licences > tap GridCraft row |
| `settings/09-app-language.webp` | App language page: intro, APP LANGUAGE list with System default (Selected), English, Arabic, Deutsch, Espanol, Francais, Italiano... | light | Settings > App language |
| `settings/10-glass-motion.webp` | Liquid glass & motion page: live preview (Press me button, Chip), GLASS preset tiles Clear / Frosted / Crystal / Lite, Fine-tune row, Adaptive luminance toggle, BUTTON MOTION tiles Calm / Normal / Bouncy / Jelly | light | Settings > Liquid glass & motion |
| `settings/11-glass-press-me-held.webp` | Liquid glass preview: 'Press me' glass button held down (squash/stretch press) | light | Glass & motion > press and hold Press me |
| `settings/12-glass-motion-scrolled.webp` | Liquid glass & motion scrolled: GLASS presets, Fine-tune, Adaptive luminance, BUTTON MOTION presets, Glass spring graph (damping 0.41, stiffness 386, settles in 1.0 s), Fine-tune | light | Glass & motion > scroll |
| `settings/13-glass-fine-tune.webp` | Glass Fine-tune expanded: sliders Frost 0.30, Lens depth 1.50, Lens strength 1.60, Tint 0.60, Colour 1.70, Brightness 0.00, Rim light 1.00; toggles Depth, Prism edge | light | Glass & motion > GLASS Fine-tune |
| `settings/14-categories.webp` | Categories page: intro, rows Notes / To-Do / PDFs / Docs / Sheets / Slides / Images / Audio each with icon, Move up / Move down arrow buttons (first up disabled) and a show toggle | light | Settings > Categories |
| `settings/15-your-name-dialog.webp` | Your name dialog from Settings | light | Settings > Your name |
| `settings/16-read-aloud-language.webp` | Read aloud language page: TTS voices by language | light | Settings > Read aloud language |

## viewer (69)

| File | What it shows | Theme | How |
|---|---|---|---|
| `viewer/01-pdf-open.webp` | PDF viewer just opened: glass top bar (Back, title + Page 1 of 6, Find, Share, More), continuous pages, bottom quick toolbar (Edit PDF, Comment, Highlight, Draw, Fill & Sign) and blue More tools wrench; status bar hidden | light | Files > Quarterly Report.pdf |
| `viewer/02-bars-hidden.webp` | Viewer with bars hidden after a tap on the page (full-screen reading) | light | Viewer > tap page once |
| `viewer/03-scrolling-scrubber.webp` | Viewer while scrolling: bars hidden, page number scrubber pill on the right edge | light | Viewer > swipe up |
| `viewer/04-search-empty.webp` | Viewer find bar opened, empty, keyboard up | light | Viewer > Find (magnifier) |
| `viewer/05-search-hits.webp` | Viewer find with query 'glass': hits highlighted on page, find bar (back, field, clear X, next chevron) over the page, current hit orange, others yellow, keyboard hidden after Enter | light | Viewer > Find > type glass > Enter |
| `viewer/06-search-hits-keyboard-down.webp` | Find bar closed with Back: top bar and toolbar return, hits briefly still painted | light | ...then Back once |
| `viewer/07-more-sheet.webp` | Viewer More menu (morph from ...): Add a star, Add bookmark, Read aloud, Edit PDF, Print, View settings, Night mode off, Pages, Bookmarks & Table of Contents, Comment List, Signatures, Export as... (scrolls) | light | Viewer > ... (More options) |
| `viewer/08-more-menu-scrolled.webp` | Viewer More menu scrolled: ... Export as..., Compress PDF, Combine files, Set password, Save a copy, ... | light | Viewer > More options > scroll menu up |
| `viewer/09-view-settings-sheet.webp` | View settings bottom sheet: header Back / title / Close, layout tiles Continuous, Single page, Two pages, Reading Mode, Night Mode toggle row | light | Viewer > More > View settings |
| `viewer/10-single-page.webp` | Single page layout: one page centred on the grey desk, glass top bar and toolbar | light | View settings > Single page |
| `viewer/11-reading-mode.webp` | Single page layout with bars hidden | light | Single page > tap page |
| `viewer/12-reading-mode.webp` | Reading Mode: reflowed large text column, top bar (no find), hint toast 'Pinch or double-tap to make the text bigger.' | light | Viewer > More > View settings > Reading Mode |
| `viewer/13-night-mode.webp` | Viewer in Night mode: inverted dark pages, continuous layout | dark-pages | Viewer > More > Night mode (toggle) |
| `viewer/14-more-menu-night.webp` | More menu over night-mode pages (glass reads dark) | dark-pages | Night mode > More |
| `viewer/15-pages-organize.webp` | Pages screen: Back + Pages title, 2-column page thumbnail grid with numbers, bottom bar Edit PDF / Crop pages | light | Viewer > More > Pages |
| `viewer/16-undo-redo-menu.webp` | Viewer top-bar undo menu morphed from the undo button: 'Undo Add text', 'Redo Delete pages' | light | Viewer (after an edit) > undo button |
| `viewer/17-author-name-dialog.webp` | First Comment use: dialog 'Your name on comments' with explanation, Your name field, Skip / Save | light | Viewer > Comment |
| `viewer/18-author-name-typing.webp` | Author name dialog with name typed, keyboard up | light | Comment > dialog > type Ada |
| `viewer/19-comment-tool.webp` | Comment tool active: top bar becomes Back / title / Undo / Redo, sub-toolbar Text comment / Voice comment | light | Viewer > Comment (after naming) |
| `viewer/20-comment-note-entry.webp` | Text comment placed: inline glass note bar 'Write a note' with mic (voice) and send, keyboard up | light | Comment > Text comment > tap page |
| `viewer/21-comment-typing.webp` | Typing a comment | light | ... type |
| `viewer/22-comment-posted.webp` | Comment posted: yellow note dot pinned on the page; comment sub-toolbar still shown | light | ... Post |
| `viewer/23-highlight-tool.webp` | Highlight tool: top bar Done / title / Undo; sub-toolbar Highlight, Underline, Strikethrough, Colour dot | light | Viewer > Highlight |
| `viewer/24-highlight-dragging.webp` | Highlight tool mid-drag (finger held): live yellow highlight following the finger, hint toast fading | light | Highlight > finger held dragging across a line |
| `viewer/25-highlight-done.webp` | Line highlighted after drag | light | Highlight > drag across text |
| `viewer/26-highlight-colour.webp` | Highlight colour sheet: 'Highlight color' title, 3x6 swatch grid (selected yellow with check ring), Opacity slider on checkerboard | light | Highlight > Colour dot |
| `viewer/27-draw-tool.webp` | Draw tool active: Done / title; sub-toolbar Draw freeform, Line thickness, Colour, Snap to shape | light | Viewer > Draw |
| `viewer/28-drawing-stroke.webp` | Draw tool mid-stroke: ink line following the finger | light | Draw > finger held drawing |
| `viewer/29-draw-thickness.webp` | Draw Line thickness sheet: 7 stroke width dots | light | Draw > Line thickness |
| `viewer/29b-snap-shape.webp` | Draw after tapping Snap to shape and drawing a loop: red polygon stroke near the bottom of page 1, snap icon state changed; earlier zig-zag stroke visible | light | Draw > Snap to shape > draw a loop |
| `viewer/30-fill-sign-tool.webp` | Fill & Sign tool: Done, title, Undo; sub-toolbar Add text (A, lit), Add a cross, checkmark, dot, rounded box, line; hint 'Tap where you want to fill in text' | light | Viewer > Fill & Sign |
| `viewer/31-fill-sign-text-entry.webp` | Fill & Sign: tapped on page, text entry opens with keyboard (field drawn on page) | light | Fill & Sign > tap on page |
| `viewer/32-fill-sign-marks.webp` | Fill & Sign after typing 'Ada Lovelace' (small text on page); sub-toolbar scrolled, rounded box tool lit, Find form fields and Sign or add initials at the end | light | Fill & Sign > type text, Add a rounded box > tap page |
| `viewer/33-sign-menu.webp` | Fill & Sign bottom sheet: Add signature, Add initials (dashed slots), Sign with a digital ID row | light | Fill & Sign > Sign or add initials |
| `viewer/34-signature-pad.webp` | Create signature screen: Cancel / title / Done, Draw and Image segments, Clear, 'Draw your signature here' canvas, Save to device toggle row | light | Fill & Sign sheet > Add signature |
| `viewer/35-signature-drawn.webp` | Signature pad with a drawn signature stroke | light | Signature pad > draw with finger |
| `viewer/36-signature-placing.webp` | After Done: Sign tool lit, hint 'Tap where you want to place your signature' | light | Signature pad > Done |
| `viewer/37-signature-placed.webp` | Signature stamped small on the page where tapped (next to Chapter 2 heading) | light | ...tap on page |
| `viewer/38-after-fill-sign.webp` | Viewer after leaving Fill & Sign (Done) | light | Fill & Sign > Done |
| `viewer/39-more-tools-sheet.webp` | More tools glass menu morphed up from the wrench: Export PDF, Combine files, Compress PDF, Encryption, Organize pages, Crop pages, Recognize text, Create PDF, Text, Scan, Read aloud, Print... (scrolls) | light | Viewer > More tools (blue wrench) |
| `viewer/40-more-tools-scrolled.webp` | More tools menu scrolled to the end: ... Read aloud, Print, Customize toolbar | light | More tools > scroll |
| `viewer/41-more-tools-grid-sheet.webp` | More tools bottom sheet (grid): coloured rounded tool tiles Export PDF, Combine files, Compress PDF, Encryption, Organize pages, Crop pages, Recognize text, Create PDF, Text, Scan, Read aloud, Print; Customize toolbar pill button; Close X | light | More tools menu > Customize toolbar row (opens the grid sheet) |
| `viewer/42-customize-toolbar.webp` | Customize toolbar sheet: title, X cancel and blue tick, explanation, TOOLBAR row of 5 glass icons + wrench, MORE TOOLS tile grid | light | More tools sheet > Customize toolbar |
| `viewer/43-customize-dragging.webp` | Customize toolbar: Export PDF tile being dragged up toward the toolbar row (finger held): lifted tile enlarged with label, ghost left in grid | light | Customize toolbar > long-press Export PDF tile and drag up |
| `viewer/44-customize-after-drop.webp` | Customize toolbar after dropping: Export PDF now on the toolbar (3rd slot), Fill & Sign pushed to More tools | light | ... release |
| `viewer/45-bookmark-added.webp` | After More > Add bookmark: hint toast 'Page 1 bookmark added' | light | Viewer > More > Add bookmark |
| `viewer/46-bookmarks-sheet.webp` | Bookmarks & Table of Contents sheet, Bookmarks tab (amber pill selected): one bookmark row with orange bookmark tile, Page 1 / Page 1; Contents tab beside | light | Viewer > More > Bookmarks & Table of Contents |
| `viewer/47-contents-empty.webp` | Bookmarks sheet Contents tab empty state 'This document has no table of contents.' | light | Bookmarks sheet > Contents |
| `viewer/48-bookmark-row-actions.webp` | Long-press on a bookmark row: glass context menu Rename, Delete, Delete all | light | Bookmarks tab > long-press bookmark row |
| `viewer/49-bookmark-rename.webp` | Bookmark row turned into an inline rename field (glass capsule) | light | Bookmark long-press > Rename |
| `viewer/50-comment-list.webp` | Comment list screen: Back, '3 comment threads', collapsible 'Page 1' group, threads with avatar, author Ada, Today, kind (Drew freehand / Highlighted with quoted yellow text / Added a note + text), options dots, Reply link | light | Viewer > More > Comment List |
| `viewer/51-comment-options.webp` | Comment options bottom sheet: Copy text, Edit comment, Delete | light | Comment list > ... on a note |
| `viewer/52-comment-reply.webp` | Reply: inline glass bar 'Write a reply' with Post, keyboard up | light | Comment list > Reply |
| `viewer/53-comment-replied.webp` | Comment thread with a posted reply 'Agreed' joined by a thread line under 'Check this figure' | light | Reply > type Agreed > Post |
| `viewer/54-signatures-sheet.webp` | Signatures bottom sheet: 'This document has no signatures.' and 'Add a digital signature' row | light | Viewer > More > Signatures |
| `viewer/55-digital-sign.webp` | Digital signature placement mode: Fill & Sign bar, a hint strip with Cancel drawn underneath the top bar (partly hidden, as the app renders it) | light | Signatures sheet > Add a digital signature |
| `viewer/56-digital-id-screen.webp` | Sign with a digital ID screen: Add a digital ID file / Create a digital ID rows, Appearance segments Name only / Typed name / My signature, Reason and Location fields, explanation about signing saving the document | light | Digital signature mode > drag a box on the page |
| `viewer/57-create-digital-id.webp` | Create a digital ID screen: Your name (prefilled Ada), Email, Organisation, Password + repeat with show eyes, note that the password is not kept | light | Digital ID screen > Create a digital ID |
| `viewer/58-document-info.webp` | Document info sheet (tap on the title): tiles Pages / Size / Page size (A4) / Where, ABOUT rows Title, Author, Subject, Made with, Saved by, fact badges Password / Signed / Accessible | light | Viewer > tap document title |
| `viewer/59-text-selection.webp` | PDF text selection: word selected (blue) with drop handles; glass selection menu: icon row Add comment, Bold, Highlight, Underline, Strikethrough; rows Edit text, Copy text, Translate, Read aloud | light | Viewer > long-press a word |
| `viewer/60-selection-handle-drag.webp` | Dragging the selection end handle: magnifier lens above the finger, selection growing (finger held) | light | Selection > drag end handle right |
| `viewer/61-selection-extended.webp` | Selection extended to a few words, glass menu shown again under it | light | ... release |
| `viewer/62-comment-tapped.webp` | Tapping the note marker: comment thread panel (bottom sheet) with the note, reply Agreed, Reply link; note selected on page | light | Viewer > tap yellow note marker |
| `viewer/64-share-sheet.webp` | Share: system share sheet for the PDF | light | Viewer > Share |
| `viewer/65-landscape.webp` | PDF viewer in landscape: bars keep clear of the camera cut-out | light | Viewer, rotate device to landscape |
| `viewer/66-landscape-more-menu.webp` | Landscape viewer with the More menu open | light | Landscape viewer > More |
| `viewer/67-landscape-more-tools.webp` | Landscape viewer with More tools open | light | Landscape viewer > More tools |
| `viewer/68-password-prompt.webp` | Password-protected PDF: 'Enter password' dialog with explanation, Password field, Cancel / OK | light | Tools > Compress PDF > (system picker) Locked Statement.pdf |
| `viewer/69-password-wrong.webp` | Wrong password: field cleared, red tint and red 'Password' hint | light | Password dialog > 9999 > OK |

## editing (17)

| File | What it shows | Theme | How |
|---|---|---|---|
| `editing/01-edit-mode.webp` | Edit PDF mode: Done (blue check) + Edit PDF title, every text block outlined dashed, bottom bar Organize pages / Add text / Add image | light | Viewer > More > Pages > Edit PDF |
| `editing/02-paragraph-selected.webp` | Edit PDF: a paragraph tapped: selected block, floating glass menu Edit text / Select all / Delete, bottom format bar Bold, Italic, Underline, Text size, Font, Colour, Align, List | light | Edit PDF > tap a paragraph |
| `editing/03-text-size-panel.webp` | Edit PDF format bar: Text size panel open | light | Edit PDF > paragraph > Text size (tT) |
| `editing/04-font-panel.webp` | Edit PDF format bar: Font panel | light | ... > Font (Ag) |
| `editing/05-colour-panel.webp` | Edit PDF format bar: Colour panel | light | ... > Colour |
| `editing/06-list-panel.webp` | Edit PDF format bar: List panel (list style icons: none, bullets, numbers...) floating above the bar; bar is scrollable, Align sits between Colour and List | light | ... > far-right List button |
| `editing/07-inline-text-editor.webp` | Edit PDF inline text editor: paragraph editable on the page with cursor, keyboard up | light | Edit PDF > paragraph > Edit text |
| `editing/08-inline-typing.webp` | Inline editor after typing ' NEW' into the paragraph | light | ... type |
| `editing/09-edited-undo.webp` | Edit PDF after an edit: Undo button appears top right, paragraph shows changed text | light | Edit text, then tap outside |
| `editing/10-add-text-tool.webp` | Edit PDF > Add text tool armed: Tt button lit blue, hint toast 'Tap the page where the text should go' | light | Edit PDF > Add text |
| `editing/11-add-text-box.webp` | New text box placed on the page with 'Add text' placeholder, keyboard up | light | Add text > tap on page |
| `editing/12-organize-pages.webp` | Organize pages: Done, 'Selected 1', Undo-or-redo; page grid with page 1 selected; bottom bar Insert Page, Extract, Delete, Left, Right (rotate) | light | Edit PDF > Organize pages |
| `editing/13-organize-multi-select.webp` | Organize pages with three pages selected | light | Organize > tap pages 2 and 3 |
| `editing/14-insert-page-menu.webp` | Insert bottom sheet: Insert title + Close; position chips 'Before page 1' / 'After page 3'; rows Blank page, From another file, From a scan | light | Organize > Insert Page |
| `editing/15-after-delete-pages.webp` | Organize after deleting 3 pages (no confirm): title 'Select pages', nothing selected, bar actions except Insert disabled (dim) | light | Organize > Delete with 3 selected |
| `editing/16-undo-redo-menu.webp` | Organize undo menu morphed from the button: 'Undo Delete pages' | light | Organize > Undo/redo button |
| `editing/17-after-done.webp` | Viewer after leaving Edit PDF: edits applied (NEW, 'Hello from Artefact'), top bar gains Undo-or-redo button, title truncates | light | Edit PDF > Done |

## tool-screens (23)

| File | What it shows | Theme | How |
|---|---|---|---|
| `tool-screens/01-compress.webp` | Compress PDF screen: Back, title, file card (name, PDF size), Compression level radio list High / Medium / Low with captions, Compress button bottom right | light | Viewer > More tools > Compress PDF |
| `tool-screens/02-compress-done-toast.webp` | Compress finished instantly: back on the viewer with glass toast 'Saved as Quarterly Report_compressed.pdf in Downloads (14.5 KB)' and blue Open pill; (snap-to-shape circle now drawn) | light | Compress > Medium > Compress |
| `tool-screens/03-export.webp` | Export PDF screen: Document / Image tabs, radio list Word (docx), Rich Text Format (rtf), Excel (xlsx), PowerPoint (pptx), Plain text (txt), Export button | light | Viewer > More tools > Export PDF |
| `tool-screens/04-export-image.webp` | Export PDF > Image tab: JPEG (jpeg) / PNG (png) radio rows | light | Export PDF > Image |
| `tool-screens/05-encryption.webp` | Encryption screen: file card, 'This PDF has no password', Set password / Remove password segments, explanation, New password + Repeat fields with show-password eyes, Set password button | light | Viewer > More tools > Encryption |
| `tool-screens/06-encryption-typing.webp` | Encryption with passwords typed (mismatch), keyboard up | light | Encryption > type New password and a different repeat |
| `tool-screens/07-encryption-mismatch.webp` | Encryption mismatch error: repeat field red outline + red lock, 'The passwords don't match.', Set password button disabled; info (i) button top right | light | ... Set password |
| `tool-screens/08-crop.webp` | Crop screen: Back, 'Current page', Save (disabled), page preview with blue crop frame (corner circles, edge pills), Page 1 pill, All pages toggle + Reset | light | Viewer > More tools > Crop pages |
| `tool-screens/10-crop-adjusted.webp` | Crop after dragging the top-left corner: smaller frame, area outside dimmed grey, Save (blue) and Reset enabled | light | ... release |
| `tool-screens/11-recognize-text.webp` | Recognize text on a PDF that already has text: toast 'No pages needed recognizing' | light | Viewer > More tools > Recognize text |
| `tool-screens/12-create-pdf.webp` | Create PDF sources screen: 'Choose files to make a PDF', rows Photos, Browse files; OR MAKE A NEW ONE: Type or paste text, Scan a document | light | Viewer > More tools > Create PDF |
| `tool-screens/13-text-to-pdf.webp` | Type or paste text dialog: Name (optional) field, multi-line text field with typed text, Cancel / Create PDF, keyboard up | light | Create PDF > Type or paste text > type |
| `tool-screens/14-scan.webp` | Scan review screen: 'Page 1 of 1', file name row (Change), captured page preview, thumbnail strip with Add page, filter chips Original / Auto colour / Grayscale (scroll), Retake / Crop / Delete, Save PDF button | light | Create PDF > Scan a document > (system camera) shutter > Done |
| `tool-screens/15-scan-grayscale.webp` | Scan with Grayscale filter selected | light | Scan > Grayscale |
| `tool-screens/16-scan-crop.webp` | Scan Crop screen: Back + Crop, full photo with dimmed outside and 4-corner crop quad, Auto-detect / No crop chips, Done button | light | Scan > Crop |
| `tool-screens/17-scan-saved.webp` | After Save PDF from a scan: the new single-page scanned PDF opens in the viewer | light | Scan > Save PDF |
| `tool-screens/18-ocr-success-banner.webp` | Recognize text on a scanned PDF: green success banner 'Text recognized (English). It can now be selected, copied, searched and highlighted.' with close X and Undo; scanned page in single-page view | light | Scanned PDF > More tools > Recognize text |
| `tool-screens/19-combine.webp` | Combine files screen with the current document listed (drag handle, name, size, red minus remove), Add files pill, Combine as PDF button | light | Viewer > More tools > Combine files |
| `tool-screens/20-combine-two-files.webp` | Combine files with two files listed (drag handles, remove buttons), Combine as PDF button | light | Combine > Add files > pick Application Form.pdf |
| `tool-screens/21-combine-reordering.webp` | Combine: dragging Application Form row above the scan by its handle (finger held): lifted row with blue outline overlapping the first; header reads '2 files' | light | Combine > drag handle of 2nd row up |
| `tool-screens/22-combine-name-dialog.webp` | Combine name dialog 'Name the combined file' with prefilled 'Combine December 23, 2026', Cancel / Save; screen dimmed | light | Combine > Combine as PDF |
| `tool-screens/23-combine-done-toast.webp` | Combine finished: back on the viewer with toast 'Saved as Combine December 23, 2026.pdf in Downloads (24.3 KB)' + Open | light | Combine name dialog > Save |
| `tool-screens/24-compress-locked-file.webp` | Compress PDF opened for a password PDF after unlocking | light | Tools > Compress PDF > Locked Statement.pdf > password 1234 |

## read-aloud (4)

| File | What it shows | Theme | How |
|---|---|---|---|
| `read-aloud/01-read-aloud-start.webp` | Read aloud playing: current sentence highlighted on the page, glass player card (title, Read aloud · Page, speed 1.0x, back 15, play/pause, forward 15, stop) | light | Quarterly Report > More tools > Read aloud |
| `read-aloud/02-playback-speed.webp` | Read aloud playback speed glass menu: 0.5x, 0.75x, 1.0x (checked), 1.25x, 1.5x, 1.75x, 2.0x | light | Read aloud > 1.0x |
| `read-aloud/03-paused.webp` | Read aloud paused at 1.5x (play button shown) | light | Read aloud > 1.5x > Pause |
| `read-aloud/04-media-notification.webp` | System notification shade showing the Read aloud media notification (paused) | light | Read aloud paused > pull down notifications |

## voice (7)

| File | What it shows | Theme | How |
|---|---|---|---|
| `voice/01-recording-in-dock.webp` | Voice note recording: the dock stretches into a recorder bar (X cancel, red dot, 0:02 timer, level dots, red stop square); green mic privacy chip in the status bar | light | Desk > mic button |
| `voice/02-recording-later.webp` | Voice recording a few seconds in (timer running, waveform) | light | Desk > mic, wait |
| `voice/03-name-it.webp` | After stopping: toast pill 'Voice note saved' with blue 'Name it' above the dock | light | Recording > stop (right button) |
| `voice/04-name-field.webp` | Name this voice note dialog: date and length, Name field with typed name, Cancel / Save, keyboard up | light | Mic > stop > Name it > type |
| `voice/05-audio-filter.webp` | Desk Audio filter: 'Voice Notes' title, two lavender voice cards with play triangle, name, duration and white waveform bars | light | Desk > Audio chip |
| `voice/06-voice-card-tapped.webp` | Voice card playing in place after a tap: pause icon, waveform bars animating | light | Audio filter > tap a voice card |
| `voice/07-voice-card-menu.webp` | Long-press on a voice card: glass menu Rename, Save to Downloads, Pin to the top, Delete | light | Audio filter > long-press Standup idea |

## notes (5)

| File | What it shows | Theme | How |
|---|---|---|---|
| `notes/01-new-note-empty.webp` | New empty note: Title and body hints, keyboard up, note toolbar | light | Desk > + > New note |
| `notes/02-note-typing.webp` | Note being typed: title, Agenda heading (dim # marker), body, a bold run with dim ** markers, keyboard up with Bold/Heading/Mind map/Camera/Photo toolbar | light | New note > type title, body, **bold**, then Heading button + Agenda |
| `notes/03-note-keyboard-down.webp` | Finished note with keyboard down: Heading, body, bold; toolbar at the bottom | light | Note > Back once (hide keyboard) |
| `notes/04-note-more-menu.webp` | Note More options glass menu: Pin to the top, Share, Delete (red) | light | Note > ... (top right) |
| `notes/05-text-selection.webp` | Note text selection: a word selected with handles and the system text toolbar (Cut/Copy/Paste...) | light | Note > long-press a word in the body |

## todo (4)

| File | What it shows | Theme | How |
|---|---|---|---|
| `todo/01-new-list-empty.webp` | New to-do list: empty 'List name' title with cursor, date, one empty item, Add an item, bottom glass toolbar (+, clear done, camera, photo), keyboard up | light | Desk > + > To-do list |
| `todo/02-list-typing.webp` | To-do list being typed: title Groceries, items Milk..Olive oil, keyboard up, cursor in last item | light | List > tap first item, type items with Enter |
| `todo/03-list-ticked.webp` | To-do list with Milk and Bread ticked (struck through), keyboard down, toolbar at bottom | light | List > tap circles of Milk and Bread |
| `todo/04-list-more-menu.webp` | To-do list More options glass menu : Pin to the top, Share, Delete | light | List > ... (top right) |

## mind-map (7)

| File | What it shows | Theme | How |
|---|---|---|---|
| `mind-map/01-new-map.webp` | New mind map: dark root node being named 'Launch plan', selected with blue ring, node text field docked above keyboard with + (Child) and tick (Done), top bar Back / Mind map title chip / Undo / Redo / More | light | Desk > + > Mind map |
| `mind-map/02-two-nodes.webp` | Mind map: child 'Design' selected (blue ring), root off-screen left, connector line, bottom node bar Child / Sibling / Edit / Colour / Delete | light | Map > + (Child) > type > Done |
| `mind-map/03-more-menu.webp` | Mind map More options menu: Fit to screen, Branches to the right, Save as image, Save as PDF, Export as OPML | light | Map > ... (top right) |
| `mind-map/04-fit-to-screen.webp` | Mind map fitted to screen: root Launch plan with Design, Marketing, Engineering branches (coloured) and Hire child; Hire selected; node bar | light | Map > ... > Fit to screen |
| `mind-map/05-branches-right.webp` | Mind map laid out with all branches to the right | light | Map > ... > Branches to the right |
| `mind-map/06-colour-picker.webp` | Mind map node Colour row open: rainbow custom swatch + preset colour dots above the node bar, Colour highlighted | light | Map > select node > Colour |
| `mind-map/07-edit-node.webp` | Mind map Edit on a node: node text field above keyboard with + and tick | light | Map > select node > Edit |

## components (2)

| File | What it shows | Theme | How |
|---|---|---|---|
| `components/01-slider-thumb-dragging.webp` | Glass slider thumb held and dragged: thumb turns into a clear refracting glass lens over the blue fill, value reads 0.90 while held | light | Settings > Liquid glass & motion > Fine-tune > drag Frost slider thumb (held) |
| `components/02-toggle-thumb-held.webp` | Toggle thumb held: the whole switch becomes a clear glass capsule with the track showing through (Default glass) | light | Settings > Liquid glass & motion > Fine-tune > hold Depth toggle thumb |

## motion (1)

| File | What it shows | Theme | How |
|---|---|---|---|
| `motion/voice-record-dock.mp4` | Mic tap: the create dock morphs into the voice recorder | light | Desk > mic |

## Not captured yet

The api34 emulator was stopped mid-session (Claude Code stopped it because the host ran low on memory). These were not reached and still need a pass:

- **Settings**: dark-theme shots; the leaving-the-app dialog (Report a problem / Source code); Clear suggestions; the Liquid and Gallery wallpapers; the Frosted / Clear / Lite glass presets applied to the app; Show the welcome again (which also gives the onboarding mid-swipe and pressed shots).
- **Dark theme** for the main screens (desk, Files, Tools, viewer, notes): switch with Desk > four-dot > Dark theme.
- **photo-editor**: Tools > Edit photo, and photos inside notes.
- **sheets**: `Budget 2026.xlsx` (grid, cell editing, charts, sheet tabs).
- **word-slides**: `Meeting Notes.docx`, `Product Launch.pptx` (Word/Slides viewer, Present mode, slide notes, Save as sheet).
- **quick-preview**: open a file from another app (Files app > Artefact).
- **widgets**: the To-do, Note, Recent and Starred home-screen widgets and the widget pick activity.
- **shell**: splash/launch, the slow-open loader (Spinner) and the toast.
- **Viewer extras**: Voice comment recorder, Go to page dialog, Save a copy / Export as sheet, attachments, slide notes.
- **Motion clips**: 11 clips were recorded (menu morph, create dock, note/desk transitions, page transition to Files, document rise, viewer More menu, More tools, desk drag, Today page, voice recorder). Because of a path bug in the capture script, each pull overwrote the previous one, so only `motion/voice-record-dock.mp4` survived. The others need recording again.
