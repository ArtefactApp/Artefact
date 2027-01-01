# 42 Comments (list, panel, dragging, replies)

All paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\` unless they start with `engine\`.
String ids are given with their English text from `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

Everything about comments that already exist: the full-screen **Comment List**, the **comment panel** that opens when a comment is selected, **moving and resizing** a selected comment, **replies**, and the comment's ⋮ menu (copy, edit, delete). Making new comments is in `40-annotations.md`.

### Entry points
| Screen | How the user gets there |
|---|---|
| Comment List | More menu ▸ `sheet_comment_list` "Comment List" (`MessagesSquare` icon, PDFs only) sets `sheet = Comments` (`ui/viewer/ViewerSheets.kt:116-117`). It is drawn full screen, not as a sheet (`ui/viewer/ViewerScreen.kt:512`, `:521`). |
| Comment panel | A tap on a comment on the page with no tool active: `tapComment` picks the topmost (last) comment on that page with no `replyTo` and no `state` whose rectangle grown by 4 pt holds the point (`ui/viewer/ViewerScreen.kt:257`; `ui/AppViewModel.kt:3748-3757`). Also a tap on a row of the Comment List (`ui/viewer/CommentList.kt:200-206`), the panel's ‹ › arrows, or Edit comment in the list's menu (`:227-230`). |
| Reply bar | "Reply" under a thread in the Comment List (`ui/viewer/CommentList.kt:207`). The panel has its own reply box. |

### Exits
- Comment List: the glass Back button, system Back (`BackHandler`), or opening a comment (`ui/viewer/CommentList.kt:134-137`, `:149`, `:202`).
- Comment panel: tap outside it, Back, pulling it down by its grabber, or the comment being deleted (`PdfSheet` behaviour, `ui/Components.kt:178-287`; `onDismiss = { vm.selectedComment = null }`, `ui/viewer/CommentPanel.kt:101`; `ui/AppViewModel.kt:3761-3764`).

## 2. Layout

### 2.1 Comment List screen (`CommentListScreen`, `ui/viewer/CommentList.kt:119-241`)
Full screen on the app wallpaper (`AuroraScreen`, `ui/glass/Pages.kt:26-29`), padded for the status bar or camera cutout at the top and the navigation bar at the bottom (`:142-144`).

| Part | Value |
|---|---|
| Header row | full width, height 64 dp (`TopBarHeight`), padding 12 dp sides (`:145-148`) |
| Back | `GlassBackButton`: 40 dp glass circle, 16 dp arrow, label `common_back` "Back" (`:149`; `ui/glass/Buttons.kt:325-335`) |
| Gap | 14 dp (`:150`) |
| Title | `ClearType.Title`, `clear.ink`: while loading `comments_title` "Comments"; with none `comments_none` "No comments"; else plural `comments_threads` "%1$d comment thread" / "%1$d comment threads" (`:151-154`) |
| Body | a `LazyColumn` filling the rest (`:160`), or the empty state |

Empty state (`EmptyComments`, `:363-379`): a centred column with 64 dp side padding: `MessagesSquare` 64 dp in `textSecondary`; 24 dp; `comments_empty_title` "Get started" 17 sp SemiBold `text`; 8 dp; `comments_empty_body` "Comments you add with the commenting tools show up here." 17 sp `textSecondary` centred; then 80 dp of space under it (lifts the group above centre).

What is listed (`:138-141`): comments that are not Fill & Sign elements; threads start at comments with no `replyTo`, no `state` and a listed subtype; each thread is its comment then its DIRECT replies (`replyTo == parent.name`, no `state`), in document order. Listed subtypes (`LISTED`, `ui/viewer/CommentList.kt:76-80`): Text, FreeText, Highlight, Underline, StrikeOut, Squiggly, Ink, Line, Square, Circle, Polygon, PolyLine, Stamp, Caret, Sound.

Page header (one per page with threads, `:163-186`):
| Part | Value |
|---|---|
| Divider | for every page after the first: a 2 dp bar at the top, inset 16 dp each side, `pdfColors.divider` (`:167-172`) |
| Padding | start 16 dp, end 16 dp, top 12 dp (first page) or 15 dp (`:174`) |
| Label | `sheet_page` "Page %1$d", 15 sp SemiBold, `pdfColors.label` (`:177`) |
| Chevron | box 40 × 22 dp (overlapping the rows around it), `ChevronUp` 22 dp in `pdfColors.icon`, turned 180° while folded; label `comments_expand` "Expand" / `comments_collapse` "Collapse" (`:178-184`) |
| Tap | folds or unfolds that page (`:173`) |

Rows: `CommentRow` (§2.2) for each comment of each thread, with `replyLink` on the last comment of the thread (`:187-212`).

### 2.2 Comment row (`CommentRow`, `ui/viewer/CommentList.kt:243-342`)
Used by the list and the panel.

| Part | Value |
|---|---|
| Whole row | full width, `clickable` (ripple) → open (`:268-269`) |
| Thread line | 2 dp wide at x = 32 dp, `pdfColors.divider`. Above the avatar (when not the thread's first) from the row top to 6 dp; below it (when not the thread's last) from 50 dp to the row bottom (code uses avatar top 8 dp and height 40 dp, each with a 2 dp gap) (`:269-277`) |
| Avatar | 32 dp at start 16 dp, top 12 dp: a #9B80FF disc whose lower-right half (triangle from top-right to bottom-left) is the same colour × 0.75 (#7460BF); label `comments_avatar` "Avatar" (`:340`, `:344-361`) |
| Content column | padding start 56 dp, end 16 dp (`:279`) |
| Author | top 8 dp; 16 sp SemiBold `label`, one line, max 200 dp wide; blank → `comments_guest` "Guest" (`:280-285`) |
| Date | under the author, 16 sp `textTertiary` (= `inkFaint`: light #172033 at 40 %, dark #EEF1FF at 44 %): `common_today` "Today", `common_yesterday` "Yesterday", else the medium date (`:286`, `:105-114`) |
| ⋮ button | `BarIcon` `EllipsisVertical`, 40 dp, label `comments_options` "Comment options" (`:288-291`) |
| Snippet | for highlight/underline/strike-out thread starters with a rectangle: 12 dp gap, then a strip full width × 16 dp showing a picture of the marked text; white while it loads (`:293-319`) |
| Action line | the italic "what it did" label, 14.5 sp, `pdfColors.icon`, top padding 8 dp after a snippet else 12 dp (`:320-325`) |
| Text | the comment's contents, 16 sp, line height 22.5 sp, `label`, top padding 16 dp (`:326-328`) |
| Voice player | in the panel only, for Sound comments (§2.4) (`:329`) |
| Bottom gap | 16 dp before a Reply link, 12 dp at the end of a page, else 8 dp (`:330`) |
| Reply link | list only, last comment of a thread: `comments_reply` "Reply", 15 sp SemiBold `toolAccent` (Sky #0A84FF), shifted 8 dp left, at least 40 dp tall, 4 dp rounded press area, padding 8 × 10 dp, `Role.Button`; then 14 dp (end of page) or 6 dp (`:331-338`) |

When the action line shows (`:265-267`): always when there is no text; in the list also for thread starters without a snippet and for Caret comments. So in the panel, a comment with text shows no action line.

Action labels (`commentActionLabel`, `:85-103`):
| Subtype (kind) | String |
|---|---|
| Highlight | `comments_action_highlighted` "Highlighted" |
| Underline | `comments_action_underlined` "Underlined" |
| StrikeOut | `comments_action_struck_out` "Struck out text" |
| Ink | `comments_action_freehand` "Drew freehand" |
| Line (kind has "arrow") / Line | `comments_action_arrow` "Drew an arrow" / `comments_action_line` "Drew a line" |
| Square | `comments_action_rectangle` "Drew a rectangle" |
| Circle | `comments_action_oval` "Drew an oval" |
| Polygon (kind has "cloud") / Polygon | `comments_action_cloud` "Drew a cloud" / `comments_action_polygon` "Drew a polygon" |
| PolyLine | `comments_action_joined_lines` "Drew joined lines" |
| Stamp | `comments_action_stamp` "Stamped the page" |
| Text | `comments_action_note` "Added a note" |
| FreeText (kind has "callout") / FreeText | `comments_action_callout` "Added a callout" / `comments_action_text_box` "Added a text box" |
| Caret (kind has "replace") / Caret | `comments_action_replacement` "Suggested a replacement" / `comments_action_insertion` "Suggested an insertion" |
| Sound | `comments_action_voice` "Recorded a voice note" |
| other | `comments_action_other` "Commented" |

### 2.3 Comment List ⋮ menu (`ui/viewer/CommentList.kt:217-240`)
A `PdfSheet` with dim (black at 20 % light / 42 % dark behind it) (`ui/Components.kt:229`). Rows (`SheetRow`: 30 dp rounded-square candy icon, 16 sp label, at least 50 dp tall, `ui/Components.kt:338-389`):
- `Copy` `comments_copy_text` "Copy text" (only when the comment has text).
- `Pencil` `comments_edit` "Edit comment" (text and not locked) → selects the comment, which opens its panel over the list.
- `Trash2` `common_delete` "Delete" (not locked).
Then 8 dp.

### 2.4 Comment panel (`CommentPanel`, `ui/viewer/CommentPanel.kt:55-235`)
A `PdfSheet` (`:101`):

| Property | Value |
|---|---|
| Height cap | 40 % of the screen (portrait) or 50 % (landscape); 60 % once its list has been scrolled. The change animates with `animateFloatAsState` default spring (`:96-100`) |
| Fill | always takes the full cap height (`fill = true`) |
| Wash | `pdfColors.menu` (= surface: light #F5F7FB, dark #12132B) at 90 % alpha instead of the default frost (`ui/Theme.kt:92`, `:117`; `ui/Components.kt:210`) |
| Grabber area | 12 dp tall (default 22) with the 36 × 5 dp capsule (`ui/Components.kt:257-277`) |
| Card | 8 dp from the sides and bottom, at most 620 dp wide, corners 34 dp, blur 18 dp (`ui/Components.kt:242-255`) |
| Keyboard | lifted by `imePadding` (`:101`) |
| Scrim | none (taps outside close it) |

Inside, top to bottom:
1. **Navigator** (40 dp tall, `:103-127`): centred group: `BarIcon` `ChevronLeft` 40 dp `comments_previous` "Previous comment" (enabled when not first); 2 dp; `comments_position` "%1$d of %2$d" 15 sp `navigatorText` (= ink), at least 42 dp wide, centred; 2 dp; `ChevronRight` `comments_next` "Next comment" (enabled when not last). A comment not in the navigator's list shows "1 of N+1".
2. **Colour button** at the right end (16 dp from the edge), only when the comment can be edited, has a colour and is not a note or voice note: 40 dp, when its palette is open a `pdfColors.pressed` (light #DDE3EC, dark #2A2B52) 5 dp rounded fill; a 20 dp disc of the comment's colour (`:116-126`).
3. **Palette** (when open, `:128-149`): 8 dp; the 18-swatch `ColorGrid`; for everything but text boxes the `comments_opacity` "Opacity" label (15 sp SemiBold, start 78 dp, top 16 dp, bottom 8 dp) and the `OpacitySlider`; for Ink, Line, Square, Circle, Polygon, PolyLine with a width the `comments_line_thickness` "Line thickness" label (start 20 dp) and the 7-width row with the nearest width framed; 8 dp. Grid, slider and row are described in `44-viewer-sheets.md` §Tool pickers.
4. **Thread** (weight 1, scrolls, `:150-207`): the comment and every reply in its tree (replies to replies too), in document order (`:68-85`), each as a `CommentRow` in panel mode. Then 4 dp.
5. **Reply box** when the comment can be edited (`:208-232`): Row with padding 16 dp sides, 6 dp top, 12 dp bottom, at least 40 dp tall, 1 dp border `replyBorder` (= inkSoft) with 5 dp corners, 10 dp start padding. A `BasicTextField` up to 3 lines, Outfit 16 sp, `text` colour, cursor `toolAccent`, 10 dp top/bottom; placeholder `comments_reply_hint` "Reply" 16 sp in `replyBorder`. Once something is typed: a 1 × 21 dp divider (4 dp side padding) and a `BarIcon` `Send` 40 dp tinted `toolAccent`, `common_post` "Post", enabled when not blank.

"Can edit" = not locked and the document allows annotations (`:94`).

Voice player (Sound comments, panel only; `VoiceCommentPlayer`, `ui/viewer/VoiceSheet.kt:213-248`): row with 8 dp top/bottom: 40 dp `accent` circle with white 20 dp `Play`/`Pause` (`voice_play_audio` "Play audio" / `common_pause` "Pause"); 12 dp; a 24 dp tall seek area with a 4 dp track in `divider` and fill in `accent` (tap to seek); 12 dp; "m:ss / m:ss" 13 sp `textSecondary`. When the file cannot be read: `voice_cannot_play` "This recording can't be played." 14 sp.

### 2.5 Panel ⋮ menu (`ui/viewer/CommentPanel.kt:179-202`)
A Material `DropdownMenu` anchored to the row's ⋮, container `pdfColors.menu`. Items (text in `text`, leading icon in `icon`):
- `Copy` "Copy text" (when the comment has text).
- When not locked and annotations are allowed: `Pencil` `comments_add` "Add comment" (thread starter without text) or `comments_edit` "Edit comment"; `Trash2` "Delete".

Edit in place (`:152-164`): the row is replaced by a column (padding start 56 dp, end 16 dp, top 8 dp) with a Material `OutlinedTextField` (full width, at least 80 dp tall, focused border and cursor `toolAccent`), then a row 8 dp below, right-aligned, 8 dp apart: `GlassTextAction` `common_cancel` "Cancel" and primary `common_save` "Save" (42 dp glass pills; primary is Sky with white text, `ui/glass/Pages.kt:31-55`).

### 2.6 Reply bar from the list (`ReplySheet`, `ui/viewer/ViewerOverlays.kt:306-310`)
The same glass note bar as a new note (`InlineNoteBar`, see `40-annotations.md` §3.4) with hint `viewer_write_reply` "Write a reply" and no microphone. It is composed above the Comment List (`ui/viewer/ViewerScreen.kt:541` vs `:521`).

### 2.7 Selected comment on the page
The page draws the selection frame (`drawCommentSelection`, `ui/viewer/ViewerScreen.kt:631-662`): marked text none; notes a white / #2680EB / white triple ring around the bubble; voice notes the same as circles; others a 2 dp #448AFF rectangle 2 dp outside. The drag overlay (§4.3) sits above the panel's tap-to-close area, only over the comment (`ui/viewer/ViewerScreen.kt:535-540`).

## 3. Components

| Component | Kotlin | Tap | Long press | Haptic |
|---|---|---|---|---|
| Back | `GlassBackButton` | closes the list (after a short beat, `rememberBeat`) | – | `Feel.Tap` |
| Page header | Row `clickable` | fold/unfold | – | none (ripple) |
| Comment row | Box `clickable` | list: close the list, go to the thread's page with the comment 40 pt from the top, select the thread starter; panel: go to the panel's comment (80 pt from the top) | – | none |
| ⋮ | `BarIcon` | menu | – | `Feel.Tap` |
| Reply link | Text `clickable` | reply bar | – | none |
| ‹ / › | `BarIcon` | previous / next thread, page scrolled so it is 80 pt from the top | – | `Feel.Tap` |
| Colour button | Box `clickable` | toggles palette | – | none |
| Swatch | `ColorGrid` cell | `recolorComment` | – | none (ripple) |
| Opacity | `OpacitySlider` | tap/drag; sent 300 ms after the last change | – | none |
| Width | `InkWidthRow` cell | `styleComment(width)` | – | none |
| Send | `BarIcon` | posts the reply, clears the field | – | `Feel.Tap` |

(`ui/viewer/CommentList.kt:145-338`, `ui/viewer/CommentPanel.kt:89-232`.)

## 4. Interactions and motion

### 4.1 Snippet picture (`ui/viewer/CommentList.kt:295-318`)
Rendered once per comment and kept per document generation: scale = 30 dp in px ÷ the mark's height (clamped 0.2–12); the tile starts at the mark's left and top × scale, as wide as the strip × 30/16 (capped at the page's right edge), as tall as the mark × scale; drawn 16 dp tall with `ContentScale.FillHeight`, left-aligned. Rendered with `session.renderPage` on `eng.thumbnails`.

### 4.2 Panel height
Opens at 40 % (portrait) / 50 % (landscape). The first scroll of its list sets `expanded`, and the height animates to 60 % (`ui/viewer/CommentPanel.kt:96-100`). It slides up on `Fluid.rise()` (400 ms tween, the user's curve) and away on `Fluid.dismiss()` (260 ms) (`ui/Components.kt:236-241`; `ui/glass/Motion.kt:157-160`). Pull-to-close: dragging the grabber more than a quarter of the card's height and letting go closes it; passing that point plays `Feel.Tick`; otherwise it springs back with `Fluid.follow()` (damping 1, stiffness 520) (`ui/Components.kt:258-273`).

### 4.3 Moving and resizing (`CommentDragOverlay`, `ui/viewer/CommentDrag.kt:35-130`)
Active when no tool is out and the document allows annotations (`ui/viewer/ViewerScreen.kt:536`). Not for locked comments or marked text (Highlight, Underline, StrikeOut, Squiggly) (`:48-49`). The same overlay moves Fill & Sign elements (`ui/viewer/ViewerScreen.kt:311-313`).

| Part | Value |
|---|---|
| Move area | notes and voice notes: a 44 dp square centred on the comment (its icon is drawn at a fixed size); others: the rectangle grown by 14 dp (`:52`, `:56-57`) |
| Taps on it | swallowed, so they do not close the panel (`:76`) |
| Drag | the dashed preview frame follows: #448AFF, 2 dp, dashes 8 dp / 5 dp, drawn only once moved or resized (`:64-70`) |
| Release | moved more than 2 px → `onMove(dx, dy)` in points; else the preview resets (`:80-83`) |
| Resize handles | Square, Circle, FreeText, Stamp only (`:33`, `:89`): 24 dp areas centred on the four corners of the un-grown rectangle, drawn as a white disc of radius 24 dp / 2.6 with a 2 dp #448AFF ring (`:91-128`) |
| Resize drag | the dragged corner moves, the opposite one stays; each side at least 12 dp (`:101-112`) |
| Resize release | both corners converted to page points (nearest page); if both are on the comment's page → `onResize([x0, y0, x1, y1])`, else reset (`:113-118`) |

After a move the preview frame stays where it was dropped until the comment comes back from the engine with its new rectangle (the offset is remembered per rectangle, `:58-59`). Each move or resize is one engine edit, so one undo step.

### 4.4 Replies
- From the list: the bar posts to the thread's first comment (`ui/viewer/CommentList.kt:207`).
- From the panel: posts to the panel's comment (`ui/viewer/CommentPanel.kt:229`).
- `postReply` ignores blank text (`ui/AppViewModel.kt:1187-1191`).

### 4.5 Keyboard
The panel and the reply bar both rise with the keyboard (`imePadding`) (`ui/viewer/CommentPanel.kt:101`; `ui/viewer/ViewerOverlays.kt:327`). The reply bar focuses its field as it opens (`ui/viewer/ViewerOverlays.kt:321-322`); the panel's reply box does not auto-focus.

## 5. State

| What | Where |
|---|---|
| Selected comment | `vm.selectedComment: Pair<OpenDocument, CommentInfo>?` (`ui/AppViewModel.kt:3745-3746`) |
| Reply being written (list) | `vm.replyPrompt` (`ui/AppViewModel.kt:1048-1049`; class `ui/viewer/ViewerOverlays.kt:94`) |
| List data | loaded with `vm.comments(doc)` on every document generation (`ui/viewer/CommentList.kt:129-130`) |
| Folded pages, snippets, menu target | `remember` in the list (`ui/viewer/CommentList.kt:131-133`) |
| Panel: editing row, palette open, reply text, menu target, expanded | `remember` keyed on the comment (`ui/viewer/CommentPanel.kt:64-67`, `:97`) |
| Document comments for the panel and page | `doc.comments`, re-read in `refresh` when the generation changes (`ui/AppViewModel.kt:432-434`) |

After every edit the comment is looked up again by page and index and stays selected (`reselect`, `ui/AppViewModel.kt:3801-3805`). Nothing here is persisted.

## 6. Backend

| Action | Engine call (via `runTool`) | Arguments |
|---|---|---|
| List comments | `comments(doc.id)` command (`ui/AppViewModel.kt:1015`) | – |
| Delete | `comment_delete` (`engine\crates\automation\src\lib.rs:996`) | `page`, `index` (both 1-based) (`ui/AppViewModel.kt:3759-3764`) |
| Recolour | `comment_edit` (`engine\crates\automation\src\lib.rs:995`) | `color: "#RRGGBB"` (`ui/AppViewModel.kt:3766-3768`) |
| Opacity / width | `comment_edit` | `opacity` / `width` (`:3770-3773`) |
| Edit text | `comment_edit` | `contents` (`:3775-3777`) |
| Move | `comment_edit` | `move: [dx, dy]` in points, screen direction (y down) (`:3779-3781`) |
| Resize | `comment_edit` | `rect: [x0, y0, x1, y1]` points from the top-left (`:3783-3786`) |
| Reply | `comment_reply` (`engine\crates\automation\src\lib.rs:905`) | `page`, `index` of the parent, `text`, `author` (`ui/AppViewModel.kt:1187-1191`) |
| Snippet picture | `session.renderPage(doc, page, scale, tile)` on `eng.thumbnails` (`ui/viewer/CommentList.kt:309`) | |
| Voice recording | `session.saveSound(doc, page, index, cache/voice-play.wav)` on `eng.commands` (`ui/AppViewModel.kt:1178-1185`) | |
| Copy text | Android clipboard, clip label `msg_clip_comment` "Comment"; toast `msg_copied` "Copied" only below Android 13 (`ui/AppViewModel.kt:1193-1199`) | |

Errors from the engine show as a toast (`ui/AppViewModel.kt:452-454`).

## 7. Edge cases
- No comments: empty state; the title reads "No comments" (`ui/viewer/CommentList.kt:152`, `:156-159`).
- Locked comments: no Edit/Delete; no dragging (`ui/viewer/CommentList.kt:226-237`; `ui/viewer/CommentDrag.kt:48`).
- Document forbids annotations: the panel shows no colour button, no edit/delete items, no reply box; dragging is off (`ui/viewer/CommentPanel.kt:94`, `:189`; `ui/viewer/ViewerScreen.kt:536`). The Comment List's own menu checks only `locked` (`ui/viewer/CommentList.kt:226-237`), so Delete there is offered even then and the engine decides.
- Fill & Sign elements never show in the list or navigator (`ui/viewer/CommentList.kt:138`; `ui/viewer/CommentPanel.kt:87`).
- Popup and state comments (review states) are not listed (`state == null` filters).
- A resize dragged across onto another page is cancelled (`ui/viewer/CommentDrag.kt:117`).
- Comments hidden: the page does not draw notes when `doc.info.commentsHidden` (`ui/viewer/ViewerScreen.kt:292`); the list still lists them.
- Landscape: the panel starts at 50 % (`ui/viewer/CommentPanel.kt:99-100`).
- Large font: rows grow; the author is capped at 200 dp wide.
- RTL: rows are plain Rows/Columns and mirror; the thread line is drawn at a fixed x = 32 dp from the left and does not mirror (`ui/viewer/CommentList.kt:271`).
- Dark mode: colours follow `pdfColors`; the avatar is the same in both themes.

## 8. Screenshots
To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| Comment List screen | `window`/`panel` + `list` + `scroll` | Folding headers: `collapsing`. |
| Glass Back | `button` | |
| Comment row | `list` row, custom content | Thread line through avatars, avatar paint: custom. |
| Snippet picture | `image` | Needs a page tile render from the engine. |
| ⋮ menu (list) | `dialog` (sheet) or `menu` | |
| ⋮ menu (panel) | `menu` (context menu) | The Kotlin one is a Material dropdown, not glass. |
| Comment panel | `dialog` (sheet) | Needs a height cap that animates 40 → 60 %, a custom wash, a short grabber, pull-down to close with a tick haptic. |
| Navigator | `button`s + label | |
| Colour grid / opacity / widths | see 40 and 44 | Opacity slider paint MISSING. |
| Edit field | `text_edit` (multi-line) + `button`s | |
| Reply box | `text_edit` + `button` | Outlined 1 dp field style. |
| Voice player | `button` + `progress` (or `slider`) | Audio playback is a platform service. |
| Drag / resize overlay | `drag` for finger following; corner handles MISSING | Dashed preview frame paint MISSING. |
