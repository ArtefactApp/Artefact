# Handoff: the iOS 27 viewer screens (worktree `D:\Artefact-rust-ui-viewer`, branch `viewer-ios`)

Written 2026-12-30 for the agent taking over. Read it all once before you touch code.

## Where things stand

- `viewer-ios` was fast-forwarded to `rust-ui` (ab9b2607): Markup mode, the new Files screen, short
  menus, the parity work and the performance changes are all in.
- Done earlier (on `rust-ui` now): the viewer at rest on the shared shell (top bar, two bottom glass
  groups, document menu, sectioned More, page indicator, sidebar), Markup mode (palette at the foot,
  mode buttons on the top bar). Captures match the owner's iPhone to about 1 pt (see "Reference").
- This session's commit 304bdf53 ("Rust app: Fill & Sign keeps the viewer's bars, Edit Text takes
  the top bar as Markup does"): a **first pass** of Fill & Sign and Edit Text. It compiles and the
  capture test `viewer_fill_edit` passes. One glance at its PNGs (`captures/viewer-110-fill-*`,
  `viewer-120-edit-*`): Fill & Sign keeps both bars with its tool on a blue pill; Edit Text shows the
  Undo/Redo capsule and the tinted Edit Text beside More, the title gives way ("Lease a…"), the
  paragraphs are outlined and the foot bar sits on the bottom row. **Not checked yet:** the Add Form
  Item menu (no capture taps an empty spot), the form fields' tint on doc 7 (not visible in the
  capture's first page), nothing compared with the iPhone at high zoom, no dark mode. Treat it as half
  done.

## Progress since (2026-12-30, second agent)

**Fill & Sign and Edit Text are finished** (checked in plain, Legacy, Experimental, light and dark:
`viewer_fill_edit`, captures `viewer-110` to `122`). This replaces next steps 1 and 2 below.
- Add Form Item: title, quick row and 40 pt rows match the iPhone's to about 1 pt; a row puts its mark
  at the finger. Field tint is Preview's (224, 240, 255 over white). The old element picker is gone;
  a signature picked in the sign panel waits in `FillState::pending` for the next tap.
- Edit Text's foot: `doc_shell::bottom_bar_as` (its own id): Add (+, menu Add Text / Add Image) and
  Organize Pages, Share. The viewer's groups are gone before these come in. The format bar is
  `bar::sub_bar_sized` at 48 pt on the same row; its panels grow out of their buttons (`popup_from`,
  `publish_fill`). Escape closes an open menu before it leaves the mode.
- Not checked: the keyboard cases (no keyboard in desktop captures), a phone.

**Find is at the foot** (`viewer/search.rs`, `viewer_find`, captures `viewer-130` to `135`):
Close circle, field (magnifier menu with Match Case / Whole Words, count, Clear), Previous/Next.
48 pt, 16 pt in, 8 apart, 8 over the keyboard or on the bottom groups' row; `Search::rise` hides the
viewer's groups first. `kit::menu::Art::None` is an unchecked row's empty icon column.

**Text selection is iOS's edit menu** (`viewer/select.rs`, `viewer_selection`, captures `viewer-140`
to `144`): one capsule (Copy, Highlight, Add Note, Read Aloud, chevron), Highlight turning into five
colours plus Underline and Strikethrough, the chevron's menu (Translate, Share, Bold; Edit Text and
what did not fit). The region Selection tool of Preview's bar is not built.

**Sheets** (`viewer_sheets`, captures `viewer-150-*`): one header for all of them (`sheets::header`:
Close disc, centred title, blue tick where it saves; flat discs, no glass on glass). The back arrow
into More is gone, with `doc_shell::open_menu`. Go to Page reads "Go to Page" / "Go". Info, View
Settings, Attachments, Export Highlights, Bookmarks & Contents, PDF Tabs, Customize Toolbar,
Signatures (both) and Add Image use it. The comment list (a drawer) and the signature pad are as before.

**Library change needed for detents** (do not build it in the app): `widgets::dialog::sheet` has a
grabber and drag-to-close but one fixed height. It needs:
- `sheet_detents(ctx, id, &mut open, width, &[f32] heights (e.g. half the screen, full), &mut current,
  |ui, height| ..)`: opens at `current`, springs (critically damped, no bounce) to the nearest detent
  on release, a flick's velocity picking the next one; drag below the lowest closes.
- Drag from the grabber **and** from the content: an upward drag grows the sheet before the content's
  `ScrollArea` scrolls, a downward drag shrinks it once the content is at its top (scroll hand-off, so
  the library must be able to claim the drag from a `ScrollArea`).
- The closure is told the height live, so scroll areas size themselves; no re-blur while only the
  height is unchanged.
- At the large detent: edge to edge with concentric corners under the status bar; the dim may stay 0
  at medium (nonmodal option, taps reach the page) for View Settings and Contents.
- The content blur while rising stays off on touch screens, as now.

**Read Aloud** (`viewer_aloud`, captures `viewer-160`/`161`): `player::Bar::accessory`, a 68 pt
glass capsule over the bottom groups with flat buttons; the speed menu (1.0, 1.25, 1.5, 2.0, More)
grows out of the speed capsule; Stop fades it out. The audio screen and office viewer keep
`Bar::show`.

**What is left**
- `viewer_markup` fails at "Escape closes the popover, not the mode" (the same at the merge commit
  c1d613b1): its tool taps (84, 132, 180, 228) are one tool off the palette as drawn now (47, 95,
  143, 191), so no popover opens. Move the taps and run it through.
- Sheet detents (library change below), the password screen as Preview's calm locked page, and the
  comment list and signature pad in the new sheet family.
- Preview's region Selection tool.
- The field editor's Reset / previous / next bar (`annotate/forms.rs`) still has the old look and
  sits at the top.
- Nothing here has run on a phone: keyboard heights, haptics, blur cost and 120 fps are unchecked.

**Spreadsheets** (`screens/sheet`, captures `sheet-90` to `98` from `sheet_modes`, all `sheet_*`
captures pass): on the shared shell, after Numbers on iPhone. Reading view: Back, title, **Edit**
(new `doc_shell::Top::word`), More (export, Save as, Print); sheet-tab capsule and Info, Share, Find
at the foot; a read-only cell bar. Editing view: Undo/Redo and Done (shell `Mode`), formula bar,
Format sheet (brush), Insert menu. A range, row or column has an edit menu (Copy; Cut, Clear,
Insert while editing). Find is now `kit/find_bar.rs`, shared with the PDF viewer. The dock, the top
Find row, the tab segmented control and the "edited" subtitle are gone. Not built: Paste (the
library has no clipboard read), Merge Cells / Autofill / charts from Numbers' range sheet (the engine
has no commands), deselecting a cell. Nothing checked on a phone or with a real keyboard.

## What the first pass changed

### Fill & Sign: Preview's form filling
Apple keeps both bars, the Form Filling button tinted in the bottom group; fields get a pale blue
tint; a tap off the fields opens a titled menu "Add Form Item to PDF" at the finger. (Owner's iPhone
screenshot `D:\clearPDF_V2\iphone_preview\WhatsApp Image 2026-12-27 at 19.22.30 (2).jpeg`.)
- `screens/viewer/annotate/mod.rs`:
  - `owns_bars()` no longer counts Fill & Sign, so the viewer keeps its bars and tints Fill & Sign
    (`State::active_tool` in `viewer/mod.rs` already maps it).
  - `Overlay::takes_touch` is false in Fill & Sign (one finger scrolls) unless a digital signature's
    box is being placed (`cert.placing`).
  - `overlay()` runs `tool_layer` for Fill & Sign only while placing that box.
  - `Annotator::tap` sends Fill & Sign taps to `fill_tap`.
- `screens/viewer/annotate/fillsign.rs`:
  - `fill_tap`: a placed mark is picked, a field is filled (`tap_field_at`), anywhere else sets
    `fill.menu_at` and asks for the menu.
  - `fill_add_menu`: the menu (library `popup` out of an 18 pt drop at the finger): title row, quick
    row Text / Tick / Cross (`kit::menu::cells`), rows Add Signature, Add Initials, Add Dot, Add Box,
    More (expands: Add Line, Sign with a Digital ID…, Add or Remove Signature…, Find Form Fields).
  - `fill_add`: places what was chosen at the tapped point (text prompt, saved scribble or the pad,
    marks, digital ID box, the sign panel, field detection).
- `annotate/chrome.rs`: the old Fill & Sign top bar and sub-toolbar (`bars()`) are skipped;
  `fill_add_menu` is called each frame after `fill_menu`.
- `annotate/tools.rs`: new first-use hint text.
- `viewer/mod.rs`: in Fill & Sign the bars stay put while the page scrolls (`fill_on`).
- The old element picker (`fill_items`, `fill_bar_tap`, `FillState::element`) is now unused by the
  UI; `fill_event` still runs while placing a digital ID box. Remove the dead parts once the menu is
  checked.

### Edit Text: the Markup pattern
- `viewer/bars.rs`: `Bars::edit` (0..1). The top bar's `shell::Mode` shows "Edit Text" tinted beside
  More, with Undo and Redo (same as Markup). More drops its Undo/Redo rows in either mode.
- `viewer/mod.rs`: `edit_on`/`edit_t` animate the mode; `tool_bars` no longer hides the viewer's bars
  for Edit PDF; the bottom groups slide away by `edit_t`; `Action::Done/Undo/Redo` go to
  `state.edit.leave/ask_undo/ask_redo` while it is on; `can_undo/can_redo` come from the document.
- `viewer/edit/mod.rs`: `EditPdf::chrome(.., shell: Option<f32>)`: with `Some(bottom)` it draws no top
  bar of its own and puts its foot bar (Organize pages, Add text, Add image; the format bar when a
  paragraph is picked) on the shell's bottom row. `ask_undo`/`ask_redo` are new.
- Still the old look: the foot bar is annotate's `bar::sub_bar` (52 pt, centred), not the shell's
  48 pt group; the study wants Add (+) as a menu (Text, Image: Photos / Camera) and Organize Pages.

### Menus everywhere
- `kit/menu.rs`: `Art::Viewer(annotate::glyph::Mark)` and `Art::Dot`; its column metrics now match
  the library (`ICON_X` 39.3, labels 64.2 from the edge; they were 35/57, so app-glyph rows sat 4 to
  7 pt off the library's rows). Same fix in `annotate/markup.rs` `row()`.

## Next steps, per screen

### 1. Fill & Sign (finish)
1. Build, then run `viewer_fill_edit` (below) and look at `captures/viewer-110-fill-*.png` beside the
   iPhone shot above. Check: bars stay, Fill & Sign tinted (pill, white symbol), fields tinted.
2. Add to `viewer_fill_edit`: a tap on an empty spot of doc 7 (the "Lease agreement", 4 fields), wait
   70 frames, save; tap a menu row and check the mark lands where you tapped.
3. Menu rules (all required): it opens at the finger (no control there, so the drop at the finger is
   right); a tap outside or Escape closes it; same glass as every menu; short (it is: 3 quick, 5 rows).
4. Remove the dead element picker code; keep `fill_event` for the digital ID box.
5. Field editing (keyboard bar with Reset / previous / next) is in `annotate/forms.rs` (`field_ui`).
   It still owns the bars while typing; check it sits above the keyboard and over the shell's groups.
6. PARITY-2 rows for Fill & Sign: say where each feature moved (menu at the finger).

### 2. Edit Text (finish)
1. Capture `viewer-120-edit-*`. Check the top bar mode (tinted Edit Text + More capsule, Undo/Redo
   capsule), the title giving way on narrow phones, the foot bar on the bottom row.
2. Restyle the foot bar on the shell: either draw it with `doc_shell::bottom_bar` items (leading group
   = Add (+) as `Item::menu`, Organize Pages; trailing = Share, Find) or keep `bar::sub_bar` but at 48
   pt height. The format bar (B, I, U | size, font, colour, align, list) is `EditPdf::chrome`'s second
   `bar::sub_bar`; its panels are popups (`edit pdf size panel` etc.) that must follow the menu rules.
3. Paragraph menu (Edit text, Select all, Delete) and the picture handles: `edit/mod.rs` overlay; check
   they are not under the top bar.
4. Leaving with unsaved typing: `EditPdf::leave` commits; check Back while typing.

### 3. Find and text selection
Study: Find moves to the bottom above the keyboard: Close (circle) · field with Match Case / Whole
Words · Previous/Next capsule, count "3 of 12" in the field (iPhone shot `19.22.30.jpeg`; proposal
section 5.1 "Modes", mockup `01-pdf-shell.svg` screen D). Selection: one capsule strip Copy ·
Highlight · Add Note · Read Aloud · › (expands to Translate, Share, Bold, Edit Text), Highlight shows 5
colours + Underline + Strikethrough (mockup `02-pdf-modes.svg` screen D; iPhone selection shot
`19.22.31.jpeg` for the region tool).
- Find today: `viewer/search.rs` (`Search::bar` draws in the top row after Back; `SearchButton` from
  the library). Move it to the bottom: `bar()` takes the shell's bottom row and `ctx.usable_area()`
  (keyboard). Match Case / Whole Words need the engine search options (check `backend` `search`).
- Selection today: `viewer/select.rs` (six capsules). Make one capsule strip; the › row uses
  `MenuItem::expands` or a library popup from the chevron.

### 4. Sheets, dialogs and the Read Aloud player
- Sheets: `viewer/sheets.rs` (Info, View settings, Attachments, Export highlights), `contents.rs`,
  `tabs.rs`, `customize.rs`. Study 2.6: one family, grabber, medium and large detents, Close or
  Cancel/Done in the header; the library `dialog::sheet` has no detents yet (ask for a library
  change; do not edit `D:\glass\rust-glass-app`).
- Go to page and the password prompt: `viewer/mod.rs` `dialogs` / `password_prompt` (library `modal`).
- Read Aloud player: `viewer/aloud.rs` (`Aloud::show`); it now floats above the bottom groups (the
  viewer passes it the area above them). Restyle as a glass accessory over the groups.

## Kit pieces to reuse

- `kit/doc_shell.rs`:
  - `Metrics::new(ctx, area)`: `top_row`, `bottom_row`, `leading(i)`, `trailing(i)`, `content_pads`.
  - `Item::new(action, title, Symbol::Glyph(..), Placement::..)` with `.menu(w)`, `.back()`,
    `.active(b)`, `.enabled(b)`, `.priority(p)`.
  - `top_bar(ctx, &m, shown, &Top { items, title, title_menu, content, sidebar, mode }, swap, menus)`;
    a mode is `Mode { t, button, undo, redo }` (see `bars::top`).
  - `bottom_bar(ctx, &m, shown, &items, cover, handed, menus) -> BottomOut` (`handed` 0..1 hands the
    groups' glass to a mode's bar that grows out of them, as Markup's palette).
  - `edge_bands`, `page_indicator`, `Swap`, `circle`, `menu_circle`.
- Menus: library `MenuButton`, `MenuItem` (`.expands(open)` opens rows in place), `MenuActions`,
  `menu_divider`, `popup` / `popup_from(ctx, id, anchor, home, width, f)`; app glyph rows:
  `kit::menu::{Row, cells, Art}`.
- Morph rules (owner, required): grow out of exactly the control tapped and fold back into it
  (`popup_from` with that control as `home`); a glass control hands over with `publish_look`, a flat
  disc with `publish_fill` (never `publish_plain` on glass); keep the icon while pressed, fade it as the
  menu opens, bring icon and circle back together (`glyph_alpha`, `fill_alpha`, follow `fold_offset`,
  keep drawing until `hand_over` is false); a second tap or a tap outside closes; same glass for every
  menu; a quick row of up to 3, then 4-5 rows, the rest under More; no bounce, no round-to-box morph.
  Do not change the drip motion. Memory note: `morph-quality-rules`.
- Markup palette: `kit/markup_palette.rs` (`Palette`, `show`, `place`, `popover_id`), used from
  `annotate/markup.rs` (`markup_chrome`).

## Reference

- Owner's iPhone screenshots: `D:\clearPDF_V2\iphone_preview\*.jpeg` (read only). They are a 428 x 926
  pt screen at 1.7286 px/pt (not 402 x 874). Measure with Python/PIL, do not eyeball.
- Proposal: `D:\glass\liquid-glass-study\viewer-study\VIEWER-STUDY.md` (sections 3.1, 5.1, 6),
  mockups `viewer-study\mockups\*.svg` (layout and grouping only), real Preview captures
  `IPHONE-LANDSCAPE.md`, `MACOS-STUDY.md`, `IPADOS-STUDY.md` there.
- Measured: top circles 44 pt, 16 pt in (20 on screens >= 414), at the safe area; bottom groups 48 pt,
  28 pt from the sides, 28.5 above the foot (never closer than the navigation bar + 8); menu rows 40 pt,
  divider groups 21.4, icon column 39.3, labels 64.2; document menu 250 wide at x 71, top level with
  the title's text. Polish still owed (memory note `viewer-capture-results`): title menu rows 42 on the
  newest iPhones, bottom groups fixed at 178 and 160 pt with only the gap flexing.

## Building and capturing

- Build in your own target directory with 4 jobs, from `rust-app`:
  `CARGO_TARGET_DIR=D:/Artefact-rust-ui-viewer/rust-app/target cargo build -p artefact-app -j 4`
  (the first build is long; the target already exists from this session).
- Captures (GPU, ignored tests; PNGs in `rust-app/captures`, gitignored):
  `cargo test -p artefact-app -j 4 --lib viewer_fill_edit -- --ignored --nocapture`
  (`viewer_markup`, `viewer_shell_rest`, `viewer_sidebar` the same way). `viewer_fill_edit` renders
  each glass mode: plain, Legacy (`theme.legacy_glass`), Experimental (`theme.experimental_glass`); use
  `glass_mode(&mut rig, mode)` and `GLASS_MODES` for new screens.
- `start_sized(doc, dark, (w, h), top, foot, name)` sets the phone size and insets; use
  `(428, 926), 47.0, 20.0` to compare one to one with the iPhone shots.
- Comparison: put the capture beside the iPhone screenshot at the same scale (PIL resize to 740 x
  1600) and crop/zoom the part you are matching.
- Compile, test and desktop captures only: no APK, phone, adb or push. Never commit `Cargo.lock` or
  `.cargo`. Commit as the configured git user, with no co-author or "Generated with" lines.

## Pitfalls I hit

- Line endings: some files in `screens/viewer` are committed with CRLF (`annotate/mod.rs`,
  `select.rs`, `present.rs`, `remember.rs`, ...), most with LF; the repo has `* -text`, so git keeps
  bytes as they are. A Python `open(p, 'w')` on Windows writes CRLF and turns a whole file into a diff.
  Read and write in binary and keep each file's own endings; check `git diff --stat` before committing.
- Cached layers (`ctx.cached_layer`) make glass read the window's wallpaper while they move: the bars
  are drawn live instead. Do not cache a moving glass control.
- A menu row clicked inside a morph menu is reported only after the menu has folded back (on the
  "deliver" frame); `MenuItem::expands` rows and `kit::menu::cells` report at once.
- The capture rig leaves the pointer where it tapped: call `rig.park_pointer()` before saving or a row
  shows its hover highlight.
- `title_of` shows the file name as it is (underscores kept), as Preview does.
- The page tap reaches overlays first (`Overlay::tap`); a tool that returns true stops the viewer's
  bars from toggling.
