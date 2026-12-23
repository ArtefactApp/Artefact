# 43 Forms, Fill & Sign, signatures and digital IDs

All paths are relative to `D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\` unless they start with `engine\`.
String ids are given with their English text from `android/app/src/main/res/values/strings.xml`.

## 1. Purpose

Four related areas:
1. **Form fields**: filling a PDF's own AcroForm fields in place (text, check box, radio, combo/list, button, signature field) (`ui/viewer/Forms.kt`).
2. **Fill & Sign** (`ViewerTool.FillSign`): placing text, marks, boxes, lines, a drawn signature or initials on a flat form; finding fields on a drawn form (`ui/viewer/FillSign.kt`).
3. **Signature pad**: drawing or importing the saved signature / initials (`ui/viewer/FillSign.kt:231-348`).
4. **Digital signatures**: signing with a certificate (digital ID), creating and importing IDs, and checking the signatures in a document (`ui/viewer/DigitalSign.kt`, `engine/DigitalIds.kt`).

### Entry points
| Target | Entry |
|---|---|
| Field editing | A tap on a field with no tool active (`ui/viewer/ViewerScreen.kt:256`) or in Fill & Sign (`ui/viewer/FillSign.kt:120`) → `tapField` (`ui/AppViewModel.kt:2102-2130`) |
| Fill & Sign | Quick toolbar `QuickTool.FillSign` (`ui/viewer/QuickTools.kt:174`); page menu `Signature` `common_sign` "Sign" when the document allows form filling or annotation (`ui/viewer/PageMenu.kt:66`, `:102`) |
| Signature pad | Sign panel's empty box; tapping the page with Signature/Initials chosen and none saved; signature field ▸ Add your signature (`ui/viewer/FillSign.kt:124-130`, `:176-178`; `ui/AppViewModel.kt:1478-1481`) |
| Sign with a digital ID | Sign panel row (`ui/viewer/FillSign.kt:204`); empty signature field ▸ Sign with a digital ID (`ui/viewer/DigitalSign.kt:512`); Signatures sheet ▸ Add a digital signature / Sign (`:564`, `:628-631`) |
| Signatures sheet | More menu `sign_signatures` "Signatures" (`ShieldCheck`, PDFs only) (`ui/viewer/ViewerSheets.kt:118`); a tap on a signed signature field (`ui/AppViewModel.kt:2121-2122`); the "Details" action of the opening toast (`ui/AppViewModel.kt:1633`) |

`enterTool(FillSign)` is refused only when the document allows neither form filling nor annotation (`ui/AppViewModel.kt:486`).

### Exits
- Field editor: tap off the field (commits), Next/Previous to the last field, Back (`ui/viewer/Forms.kt:121`; `ui/AppViewModel.kt:2204-2213`).
- Fill & Sign: Done / Back → `leaveTool` (`ui/AppViewModel.kt:509-520`); successful digital signing also leaves it (`:1586`).
- Full screens (pad, Sign with a digital ID, Create a digital ID): Cancel; the last two also handle system Back (`ui/viewer/DigitalSign.kt:292`, `:460`). The pad has no `BackHandler` in `ui/viewer/FillSign.kt:238-307` (unclear what Back does there).

## 2. Layout

### 2.1 Field tints on the page (`drawFieldTints`, `ui/viewer/Forms.kt:191-203`)
With no tool or Fill & Sign active (`ui/viewer/ViewerScreen.kt:290`), every widget that is not read-only, not a button and not an already-signed signature field is filled with #3D6BEB at alpha 0x4D (30 %) in `Multiply` blend.

### 2.2 Text field editor (`FieldEditor`, `ui/viewer/Forms.kt:67-168`)
| Part | Value |
|---|---|
| Tap catcher | full screen; a tap anywhere commits and closes (`:121`) |
| Field | at the widget rectangle on screen, width at least 48 px, height at least 14 dp (`:107-111`, `:133`) |
| Look | white background, 1 dp #6E6E6E border, 4 dp side padding; text top-start for multi-line, centre-start otherwise (`:135-140`) |
| Text | black; size = 60 % of the box height (one line) or min(25 % of the height, 12 pt × pixels per point) (multi-line); line height 1.15 × (`:112-113`, `:127`) |
| Cursor | #1473E6 (`:128`) |
| Password field | dots (`PasswordVisualTransformation`) (`:129`) |
| Max length | the field's own, characters past it dropped (`:125`) |
| IME action | Next for one line (commits and moves to the next field), Default for multi-line (`:130-131`) |
| Scroll on open | if the field top is below 40 % of the view or above the top padding, the page scrolls so it sits 12 % down from the top padding; then focus (`:100-106`) |

Suggestion strip (when the field is not a password and earlier entries start with the text, `:143-155`): bottom of the screen above the keyboard (`imePadding`), padding 12 dp / 8 dp, 44 dp tall, `glassBar()` capsule, inner padding 8 dp; up to 3 equal-width words, `text` colour, one line, padding 12 × 10 dp; a tap puts the word in the field.

Field top bar (`FieldTopBar`, `ui/viewer/Forms.kt:173-189`) replaces the viewer's top bar while a field is filled, and the bottom bar is hidden (`ui/viewer/ViewerScreen.kt:395-396`, `:464`): Row full width, 64 dp, padding 12 dp / 8 dp, `glassBar()`, inner padding 8 dp. Left: `forms_reset` "Reset" 17 sp SemiBold `label`, padding 28 × 14 dp, clears the field's text (`:181-182`, `:161`). Right: `BarIcon` `ChevronLeft` `forms_previous_field` "Previous field" (enabled when there is one), 4 dp, `ChevronRight` `forms_next_field` "Next field", 16 dp end space (`:184-187`).

### 2.3 Choice list (combo / list fields) (`ui/viewer/Forms.kt:76-97`)
A `PdfDialog` in list style, no title, no buttons. A `LazyColumn` up to 420 dp tall; rows 48 dp, 12 dp start padding: `GlassRadio` (36 dp target, 24 dp ring that springs into a Sky disc with a 9 dp white dot, `ui/glass/Pages.kt:57-69`), 12 dp, the label (or the value when blank) 17 sp `text`. A tap picks and closes. Options come as value/label pairs (`options.chunked(2)`).

### 2.4 Fill & Sign bar (`FillSignToolbar`, `ui/viewer/FillSign.kt:139-156`)
The shared `SubToolbar` capsule (`ui/viewer/ViewerBars.kt:446-457`). On a document with no form fields:

| Face | Label | Element |
|---|---|---|
| "A" 13 sp (`ClearType.Tile`) in a 22 dp dashed square (1.6 dp stroke, dashes 2.5 dp / 2 dp) (`ui/viewer/ViewerBars.kt:481-496`) | `fill_add_text` "Add text" | Text |
| `X` | `fill_add_cross` "Add a cross" | Cross |
| `Check` | `fill_add_check` "Add a checkmark" | Check |
| 9 dp filled dot (`ui/viewer/ViewerBars.kt:498-502`) | `fill_add_dot` "Add a dot" | Dot |
| `RectangleHorizontal` | `fill_add_box` "Add a rounded box" | Box |
| `Minus` | `fill_add_line` "Add a line" | Line |
| `ScanText` (never lit) | `tool_find_fields` "Find form fields" | runs `detectFields` |

Always (also on forms with fields, where it is the only item): `Signature` `fill_sign_or_initials` "Sign or add initials", lit when Signature/Initials is chosen or the Sign panel is open; tap opens the Sign panel. All are 54 dp wide with the 42 dp Sky disc when chosen.

Start hint when the document has no fields: `viewer_hint_fill_sign` "Tap where you want to fill in text" (`ui/viewer/ViewerScreen.kt:568`).

### 2.5 Sign panel (`SignPanel`, `ui/viewer/FillSign.kt:158-207`)
Shown by `ToolSheets` when `ctl.signPanel` (`ui/viewer/Tools.kt:424`). A `PdfSheet` sitting on the bar (bottom padding 76 + 1 dp plus the navigation bar, `bottomBand = false`).
1. `SheetTitle` `common_tool_fill_sign` "Fill & Sign" with the round × (`ui/Components.kt:409-434`).
2. Signature box, 18 dp, initials box (`SignBox`, `:209-229`): centred, 16 dp side padding, up to 360 dp wide, 60 dp tall, a 1 dp dashed (3 dp / 2 dp) rounded (2 dp) outline in `divider`; `Role.Button`.
   - Saved: the PNG 48 dp tall on a white 4 dp rounded card with 6 × 2 dp padding, 8 dp from the left (always on white so dark ink shows in dark theme); a 40 dp `BarIcon` `Trash2` at the end, `fill_clear_signature` "Clear saved signature" / `fill_clear_initials` "Clear saved initials" (deletes the file). Image description `fill_your_signature` "Your signature" / `fill_your_initials` "Your initials".
   - None: `fill_add_signature` "Add signature" / `fill_add_initials` "Add initials" 16 sp `text`, 22 dp from the left; a 24 dp `Plus` 9 dp from the right.
3. 14 dp; `SheetRow` `ShieldCheck` `common_tool_sign_digital_id` "Sign with a digital ID" with a chevron; 10 dp.

### 2.6 Selected Fill & Sign element (`FillElementMenu`, `ui/viewer/FillSign.kt:350-389`)
- Frame: 2 dp `accent` (Sky) rectangle 4 px outside the element (`:362-364`).
- Menu: at x = element left (at least 8 px), y = element top − 60 dp (not above the viewer's top padding) (`:365-367`). A Row on `pdfColors.surface` (light #F5F7FB, dark #12132B) with 8 dp corners, 4 dp side padding, four 46 dp `BarIcon`s: `AArrowDown` `fill_smaller` "Smaller", `AArrowUp` `fill_bigger` "Bigger", `Palette` `fill_colour` "Colour" (selected while the palette shows), `Trash2` `common_delete` "Delete" tinted `red` (Tomato #FF5B4F).
- Palette: 6 dp below, same surface, 8 dp corners, padding 8 dp; four 28 dp discs with 4 dp padding: Black, #0000FF, #E52237, #6AD928 (`:377-387`).
- Drag to move and (for boxes) resize uses the comment drag overlay (`ui/viewer/ViewerScreen.kt:311-313`; see `42-comments.md` §4.3).

### 2.7 Signature pad (`SignaturePadScreen`, `ui/viewer/FillSign.kt:234-307`)
Full screen over everything on the wallpaper (`AuroraScreen`), status-bar/cutout and navigation-bar padding (`:247`; `ui/ClearApp.kt:231-235`).

| Part | Value |
|---|---|
| Header | Row 56 dp, 8 dp side padding: `GlassTextAction` `common_cancel` "Cancel"; title `fill_create_signature` "Create signature" / `fill_create_initials` "Create initials" 17 sp SemiBold centred; primary `GlassTextAction` `common_done` "Done" (`:248-263`) |
| Tabs | Row, 16 dp sides, 8 dp apart: `fill_tab_draw` "Draw" (selected while no image) and `fill_tab_image` "Image" (selected with an image; tap opens the photo picker) (`:264-267`). `TabChip`: selected text `accent` SemiBold on `pressed` with 16 dp corners, padding 16 × 8 dp (`:309-318`) |
| Pad | fills the rest, 16 dp padding, 8 dp corners, white, 1 dp `divider` border (`:268-271`) |
| Baseline | #BBBBBB, 2 px, at 70 % of the pad height from 32 px to width − 32 px (`:285-286`) |
| Ink | `toolPrefs.fillColor` (default black), 3 dp, round caps/joins (`:244`, `:287-292`) |
| Placeholder | `fill_draw_signature_here` "Draw your signature here" / `fill_draw_initials_here` "Draw your initials here", #8A8A8A, centred, while empty (`:294-296`) |
| Imported image | shown inside with 16 dp padding instead of the canvas (`:272-273`) |
| Clear | `common_clear` "Clear" in `accent`, top-right, 12 dp padding: removes strokes and the image (`:298`) |
| Save row | 20 dp × 8 dp padding: `fill_save_to_device` "Save to device" 15 sp, `GlassToggle` (on by default) (`:300-303`, `:243`) |

A `SheetDivider(inset = 0.dp)` is emitted after the screen (`:306`); where it lands is unclear (outside the column).

### 2.8 Digital signature box placing (`CertPlaceLayer`, `ui/viewer/DigitalSign.kt:213-271`)
- While dragging: fill `accent` at 12 % and a 2 dp dashed outline (6 dp / 4 dp) of the box (`:251-260`).
- Hint card at the top centre, `padTop + 12 dp` from the top, 16 dp sides, 8 dp corners, `surface` background, padding 16 dp start / 4 dp end: `sign_place_hint` "Drag a box where the signature goes" 14 sp and a `GlassTextAction` "Cancel" (`:261-269`).

### 2.9 Sign with a digital ID (`CertSignScreen`, `ui/viewer/DigitalSign.kt:285-365`)
Full screen on the wallpaper, swallowing taps, with status/nav/keyboard padding (`:305`).

| Part | Value |
|---|---|
| Header | 56 dp: Cancel; `common_tool_sign_digital_id` "Sign with a digital ID" 17 sp SemiBold centred one line; primary `common_sign` "Sign", enabled when an ID is chosen and usable (`:306-310`) |
| Section titles | 13 sp SemiBold `textSecondary`, padding 20 dp sides, 10 dp top, 6 dp bottom (`Section`, `:385-388`) |
| `sign_section_id` "Digital ID" | no IDs: `sign_no_id` "You don't have a digital ID yet. Add the .p12 or .pfx file you were given, or create one for yourself." 14 sp; one `IdRow` per ID; `SheetRow` `FolderOpen` `sign_add_id_file` "Add a digital ID file"; `SheetRow` `Plus` `sign_create_id` "Create a digital ID"; divider (`:312-322`) |
| `sign_section_appearance` "Appearance" | chips (16 dp sides, 8 dp apart) `sign_look_name` "Name only", `sign_look_typed` "Typed name", `sign_look_drawn` "My signature" (disabled without a saved Fill & Sign signature); then 13 sp `textSecondary` text: `sign_look_name_about` "Your name and the date in the box." / `sign_look_typed_about` "Your name in a script font, with your name and the date beside it." / `sign_look_drawn_about` "Your saved Fill & Sign signature, with your name and the date beside it." or `sign_look_drawn_missing` "Make a signature in Fill & Sign first."; divider (`:324-339`) |
| `sign_section_reason` "Reason (optional)" | `PdfField` hint `sign_reason_hint` "For example: I approve this document", IME Next; 12 dp (`:341-343`) |
| `sign_section_location` "Location (optional)" | `PdfField` hint `sign_location_hint` "City or place", IME Next; 12 dp (`:344-346`) |
| `sign_section_password` "Password for %1$s" | only with an ID chosen: password `PdfField` hint `sign_id_password` "Digital ID password", error look after a failure, IME Done signs (`:348-357`) |
| Error | the signing error or the ID's problem, 14 sp `red` (`:358`) |
| Note | `sign_saves_note` "Signing saves the document. Anyone who opens it can check that it hasn't changed since; changes made after signing are listed with the signature." 13 sp `textSecondary`, padding 20 × 12 dp (`:359-362`) |

`Chip` (`:390-406`): 14 sp; selected `accent` SemiBold on `pressed`; disabled `textSecondary` at 50 %; 16 dp corners; padding 14 × 8 dp.

`IdRow` (`:408-435`): at least 56 dp, 16 dp start / 4 dp end; `CircleDot` (chosen, `accent`) or `Circle` (`icon`) 24 dp; 12 dp; name 16 sp one line; "who · until" 13 sp, two lines, red when the ID cannot sign: who = `sign_id_self_signed` "Self-signed" or `sign_id_issued_by` "Issued by %1$s" (readable issuer name); until = `sign_id_valid_until` "Valid until %1$s", or `sign_id_expired` "This digital ID expired on %1$s." / `sign_id_not_yet_valid` "This digital ID isn't valid until %1$s." (`:376-381`). End: `GlassCircle` 40 dp with a Tomato `Trash2` 18 dp, label `sign_remove_id_description` "Remove %1$s's digital ID" → confirm `PdfDialog` `sign_remove_id_title` "Remove digital ID?", body `sign_remove_id_message` "%1$s's digital ID is removed from Artefact. Documents already signed with it keep their signatures.", destructive `sign_remove` "Remove".

Readable certificate names: the `CN=` part, else `O=`, else the whole name (`readableName`, `:367-374`).

`PdfField` (`ui/Components.kt:511-552`): at least 50 dp, 16 dp corners, fill `ink` at 5 % (light) / white at 7 % (dark), Tomato at 14 % on error; placeholder `inkFaint` (Tomato on error); text `ClearType.Body`; cursor Sky; password fields end with a 46 dp eye button (`ui_show_password` "Show password" / `ui_hide_password` "Hide password").

### 2.10 Digital ID password dialog (`IdPasswordDialog`, `ui/viewer/DigitalSign.kt:437-454`)
`PdfDialog` titled `sign_id_password` "Digital ID password", confirm `sign_add` "Add", default Cancel. Body: `sign_id_password_prompt` "Enter the password that protects %1$s." 14 sp; 14 dp; password `PdfField` `common_password` "Password" (focused, error look when wrong, IME Done adds); when wrong `common_wrong_password` "The password is incorrect." 13 sp `red`, 8 dp above.

### 2.11 Create a digital ID (`CreateIdScreen`, `ui/viewer/DigitalSign.kt:456-505`)
Same screen frame as §2.9. Header: Cancel, `sign_create_id` "Create a digital ID", primary `common_create` "Create" enabled when the name is not blank, the password has 8+ characters and both match. Body: `sign_create_about` text 14 sp; sections `sign_section_name` "Name" (field `common_your_name`, prefilled with the comment author name), `sign_section_email` "Email (optional)" (hint `sign_email_hint` "name@example.com", email keyboard), `sign_section_organisation` "Organisation (optional)" (hint `sign_organisation_hint` "Company or organisation"), `common_password` "Password" (hint `sign_password_hint` "At least 8 characters"), 10 dp, again field (hint `sign_password_again` "The password again", error when different). Problem line 14 sp red: `sign_password_short` "The password needs at least 8 characters." or `sign_password_mismatch` "The passwords don't match.". Note `sign_password_note` "Artefact doesn't keep the password and can't recover it: you type it each time you sign." 13 sp.

### 2.12 Empty signature field choice (`SignFieldChoiceDialog`, `ui/viewer/DigitalSign.kt:507-514`)
`PdfDialog` list, no title or buttons: `SheetRow` `Signature` `sign_add_your_signature` "Add your signature"; `SheetRow` `ShieldCheck` "Sign with a digital ID".

### 2.13 Signatures sheet (`SignaturesSheet`, `ui/viewer/DigitalSign.kt:516-635`)
`PdfSheet` up to 85 % tall; `SheetTitle` `sign_signatures` "Signatures"; a scrolling column:
- None: `sign_none` "This document has no signatures." 15 sp `textSecondary`, padding 20 × 12 dp.
- A `SheetSection` (rounded 22 dp white cell, hairlines inset 52 dp) with one row per signature field (`:538-563`): padding 16 × 10 dp, top-aligned; status icon 24 dp (2 dp down); 12 dp; text column; chevron `ChevronUp`/`ChevronDown` 20 dp.

| Status | Icon | Tint | Label |
|---|---|---|---|
| not signed | `CircleDashed` | `icon` | `sign_status_unsigned` "Not signed yet" |
| valid | `ShieldCheck` | #12805C | `sign_status_valid` "Valid" |
| invalid | `CircleX` | `red` | `sign_status_invalid` "Invalid" |
| other (intact, signer not trusted) | `TriangleAlert` | #E68619 | `sign_status_unknown` "Signer not verified" |

(`:144-154`, `:205-211`.) Title line 16 sp, 2 lines: the signer, else `sign_unknown_signer` "Unknown signer"; unsigned: `sign_empty_field` "Empty signature field". Sub line 13 sp (red when invalid): status · `sign_certified` "Certified" (certifying and signed) · the date · `sheet_page` "Page %1$d" (unsigned only), joined by " · ".
- Tap a row: expands its details (one at a time) (`:543`, `:557`).
- Last: a `SheetSection` with `SheetRow` `ShieldCheck` `sign_add_signature` "Add a digital signature" → closes and starts box placing; 8 dp.

Details (`SignatureDetails`, `:570-635`), 14 sp `text` lines with 6 dp above: `sign_detail_reason` "Reason: %1$s", `sign_detail_location` "Location: %1$s", `sign_detail_cert_self_signed` "Certificate: self-signed" or `sign_detail_cert_issued_by` "Certificate: issued by %1$s", `sign_detail_valid_until` "Valid until: %1$s", certification (`sign_detail_certified_no_changes` / `_forms` / `_comments`), changes (`sign_detail_changes_none`, `_allowed`, `_allowed_list` "(%1$s)", `_disallowed`, `_disallowed_list`), then each engine detail as "• …" 13 sp `textSecondary`. Unsigned: `sign_field_unsigned` "Nobody has signed this field yet." Buttons (10 dp above, 8 dp apart, `GlassTextAction`): `sign_go_to` "Go to it" (when it has a page and rectangle); `sign_stop_trusting` "Stop trusting" (signer trusted) or primary `sign_trust` "Trust this signer" (status unknown); primary `common_sign` "Sign" (unsigned).

### 2.14 Validation badge on the page (`drawSignatureBadges`, `ui/viewer/DigitalSign.kt:156-203`)
Drawn by the viewer only (never written to the file), with no tool active (`ui/viewer/ViewerScreen.kt:291`), for each signed visible signature:
- Outline of the signature rectangle in the status colour at 55 %, 1.5 dp.
- Badge diameter d = 45 % of the rectangle height, clamped 14–26 dp; centre (left + d/2 + 4 dp, top + d/2 + 4 dp); a white disc of radius d/2 + 1.5 dp, then the status disc.
- Glyph in white, stroke d × 0.13 round, k = d × 0.26: valid tick (−k, 0.05k) → (−0.25k, 0.75k) → (1.05k, −0.7k); invalid cross ±0.8k; else "!" a line (0, −k) → (0, 0.25k) and a dot radius 0.07d at (0, 0.85k).
- Colours: valid #12805C, invalid #D7373F, other #E68619 (`:152-154`).

## 3. Components and actions

| Control | Action |
|---|---|
| Check box field | toggles at once (`form_fill` with `!on`) (`ui/AppViewModel.kt:2117`) |
| Radio field | sets its export value (`:2118`) |
| Text / combo / list field | opens the editor or choice list (`:2119`) |
| Signature field | signed → Signatures sheet; empty → choice dialog (`:2121-2125`) |
| Button field | runs its mouse-up (else first) action: reset fields (toast `msg_form_cleared` "Form cleared"), open a URL after asking, go to a page, submit (toast `msg_button_submit` "This button sends the form online, which Artefact doesn't do."), or JavaScript via `js_run` (`:2132-2155`) |
| Read-only field | swallowed, nothing happens (`:2111`) |
| Form filling not allowed | toast `msg_tool_blocked_security` (`:2112-2115`) |
| Fill & Sign tap on a placed element (within 6 pt) | selects it; another tap anywhere deselects (`ui/viewer/FillSign.kt:102-114`) |
| Fill & Sign tap on a field | fills it (non-signing elements) (`:120`) |
| Fill & Sign tap elsewhere | on a form with fields and a non-signing element: nothing; Text → `TextEntry` field at the point; Signature/Initials → placed if saved, else the pad; other marks placed at once (`:121-132`) |
| Find form fields | busy dialog `msg_busy_finding_fields` "Looking for places to fill in…", `form_detect_fields`, then toast `msg_no_fields_found` "No places to fill in were found on this document" or plural `msg_fields_found` "%1$d field found. Tap it to fill it in." / "%1$d fields found. Tap one to fill it in." (`ui/AppViewModel.kt:2452-2469`) |
| Smaller / Bigger | scales the element by 1/1.2 or 1.2 about its top-left; refused below 3 pt or above 2000 pt (`ui/AppViewModel.kt:3810-3820`) |
| Element colour | saves it as the Fill & Sign colour and recolours the element (`ui/viewer/FillSign.kt:380-383`) |
| Element delete | deselects and deletes (`:375`) |

Haptics: `BarIcon`, `GlassTextAction`, `GlassCircle`, `SheetRow` play `Feel.Tap` (`ui/glass/Surfaces.kt:197`). `clickable` rows (IdRow, signature rows, SignBox, TabChip, Chip, choice rows) do not.

## 4. Interactions and motion

### 4.1 Field order and stepping
Fillable = not read-only text, combo and list widgets in the engine's order. Next/Previous commit the current text, move to the neighbour, and if it is on another page go there with the field 60 pt from the top (`ui/AppViewModel.kt:2204-2213`; `ui/viewer/Forms.kt:156-167`).

### 4.2 Committing a field (`ui/viewer/Forms.kt:114-119`)
Only when the text changed: `fillField`, and (not for passwords) the value is remembered for suggestions.

### 4.3 Suggestions (`ui/AppViewModel.kt:3715-3741`)
On only while `formSuggestions` (app pref, default true). Stored newest first in app pref `suggestions` (newline-separated, at most 200 entries, values up to 200 characters). Shown: up to 3 that start with the typed text (ignoring case) and are not equal to it.

### 4.4 Fill & Sign placing (`placeFill`, `ui/AppViewModel.kt:1326-1347`)
- Box: an ink stroke, a rounded rectangle 4r × 2r with corner radius 0.6r (r = Fill & Sign text size, default 12 pt) centred on the tap, each corner 7 points every 15°, width 1.5, in the Fill & Sign colour (`:1328-1363`).
- Others: `fill_sign_add` with `type` (`text`, `cross`, `check`, `dot`, `line`, `signature`, `initials`), `at`, `author`; Text adds `text`; signature/initials add `path` to the saved PNG. No colour or size is sent for these (`:1338-1346`).
- On a form, once a signature or initials is placed, the element goes back to Text so taps fill fields again (`ui/viewer/FillSign.kt:128-129`; `ui/AppViewModel.kt:1379-1381`).
- Choosing a saved signature in the Sign panel closes it and toasts `fill_tap_place_signature` "Tap where you want to place your signature" / `fill_tap_place_initials` "Tap where you want to place your initials" (`ui/viewer/FillSign.kt:172-175`).

### 4.5 Signature pad
- Draw: each drag is a stroke of finger positions (`ui/viewer/FillSign.kt:275-283`).
- Image: the photo picker (images only) (`MainActivity.kt:71`, `:96`). The picture is scaled to at most 1200 px on its long side; per pixel luminance l = (3R + 6G + B)/10 and alpha = clamp((235 − l) × 255 / 120, 0, 255), so paper turns transparent; unreadable → toast `msg_image_unreadable` "That image couldn't be read." (`ui/AppViewModel.kt:1395-1420`).
- Done with nothing drawn: toast `fill_draw_signature_first` "Draw your signature first" / `fill_draw_initials_first` "Draw your initials first" (`ui/viewer/FillSign.kt:254-257`).
- Drawn strokes become a transparent bitmap cropped to the ink plus 12 px, stroke 6 px, round, anti-aliased, in the ink colour (`renderStrokes`, `:320-348`).
- `finishSignature` (`ui/AppViewModel.kt:1371-1393`): PNG (quality 100) to `files/signatures/signature.png` or `initials.png` when "Save to device" is on, else `cache/sign-<nanos>.png`; then placed at the tapped point (`fill_sign_add`), or toast `msg_place_signature` / `msg_place_initials` when there is no point.
- From a signature field: the pad places the signature at the field centre shifted −40, −10 pt (`ui/AppViewModel.kt:1478-1481`).

### 4.6 Digital signing flow
1. `startCertPlacing`: refused on a read-only document (`msg_sign_read_only` "This document can't be changed, so it can't be signed."); enters Fill & Sign if needed, closes the Sign panel and selection, shows the placing layer (`ui/AppViewModel.kt:1452-1462`).
2. Drag a box (two fingers still scroll and zoom) or tap. The box is kept on the page; a box under 40 × 16 pt (or a tap) becomes 180 × 54 pt centred there, clamped to the page (`fitSignatureBox`, `ui/viewer/DigitalSign.kt:273-283`). Cancel on the hint card clears placing; a release after Cancel places nothing (`:231-232`).
3. `placeCert` → `openCertSign`: clears the error, chooses the last ID if none is chosen, opens the screen (`ui/AppViewModel.kt:1464-1488`). A signature field target skips placing (`signFieldWithId`, refused on read-only with `sign_read_only_document`) (`:1470-1476`).
4. Sign (`signWithId`, `ui/AppViewModel.kt:1551-1602`): busy `msg_busy_signing` "Signing…"; `sign_document` with `doc`, `id` (file path), `password`, `out` (the working file), `reason`, `location` (null when blank), and `field` or `page` + `rect`; look Typed adds `graphic: {text: name}`, Drawn adds `graphic: {image: signature.png}` (Drawn without a saved signature falls back to Name only, `ui/viewer/DigitalSign.kt:303`). On success: closes the screen, leaves Fill & Sign, refreshes, marks the file as not written back, saves; toast `msg_signed_saved` "Signed and saved" or `msg_signed_not_saved` "Signed, but %1$s can't be changed where it is. Save a copy to keep the signed file." with action `common_save_copy` "Save a copy". On failure: the message (tool name stripped, capitalised, full stop added) shows on the screen; a message containing "password is incorrect" becomes `common_wrong_password` (`:1595-1597`, `:1604-1606`).

### 4.7 Adding an ID file
Picker types `application/x-pkcs12`, `application/pkcs12`, `application/octet-stream` (`MainActivity.kt:120`). The file is copied in (`msg_that_file_unreadable` "That file couldn't be read." on failure) and the password dialog opens (`ui/AppViewModel.kt:2335-2340`). `answerIdImport` (`:1492-1520`): Cancel deletes the copy; `digitalIdInfo(path, password)` on IO; a `problem` → toast `msg_id_cannot_sign` "This digital ID can't sign documents. %1$s"; else it is added and chosen, toast `msg_id_added` "Added %1$s's digital ID"; wrong password → the dialog again with the error; other errors → `msg_id_unusable` "Artefact can't use this file as a digital ID: %1$s".

### 4.8 Creating an ID (`ui/AppViewModel.kt:1522-1544`)
Busy `msg_busy_creating_id` "Creating your digital ID…"; `sign_id_create` with `name`, `email`/`organization` (null when blank), `password`, `path` (temp .p12 in cache); then read, added, chosen; toast `msg_id_created` "Digital ID created". The code comment says a self-signed 2048-bit RSA certificate valid 5 years (`:1522`). The temp file is always deleted.

### 4.9 Trust
- Trust: `signerCertificate(doc, field)` (DER) saved to `files/trusted/<sha>.cer`, then `sign_trust {clear: true, paths: [...]}`, document refreshed, signatures reloaded; toast `msg_signer_trusted` "%1$s is trusted on this device" / `msg_signer_trusted_unknown` (`ui/AppViewModel.kt:1649-1664`, `:1676-1683`).
- Stop trusting: deletes the file, re-applies trust, reloads (`:1666-1674`).
- At engine start, saved trusted certificates are applied before any check (`ui/AppViewModel.kt:3872-3879`).

### 4.10 On opening a signed document (`announceSignatures`, `ui/AppViewModel.kt:1617-1634`, called at `:266`)
Toast with action `msg_sig_details` "Details" (opens the Signatures sheet): any invalid → `msg_sig_invalid` / `msg_sig_some_invalid`; all valid → `msg_sig_valid` "Signed by %1$s. The signature is valid." / `msg_sig_valid_unknown` / plural `msg_sig_all_valid`; one unverified → `msg_sig_unverified` / `msg_sig_unverified_unknown`; else `msg_sig_some_unverified` "Signed. Some of the signers aren't verified.".

### 4.11 Go to a signature
Scrolls so the rectangle is 60 pt below the top, then after 250 ms flashes it (#B36B2E at 40 %) for 600 ms (`ui/AppViewModel.kt:1636-1647`; `ui/viewer/ViewerScreen.kt:715-720`).

## 5. State

| What | Where |
|---|---|
| Field being filled, top bar actions | `vm.fieldEdit`, `vm.fieldActions` (`ui/AppViewModel.kt:2096-2100`) |
| Fill & Sign element, text prompt, selected element | `vm.fillElement` (default Text), `vm.fillTextPrompt`, `vm.selectedFill` (`:1309-1313`, `:3807-3808`) |
| Sign panel open | `ctl.signPanel` (`ui/viewer/ViewerController.kt:59`) |
| Saved signature files | `files/signatures/signature.png`, `initials.png` (`ui/viewer/FillSign.kt:82-89`); `vm.signaturesChanged` counter forces redraws (`ui/AppViewModel.kt:1317-1318`) |
| Pad | `vm.signaturePad`, `vm.importedSignature` (`:1320-1324`) |
| Digital | `certPlacing`, `certSign`, `certSignError`, `chosenId`, `idImport`, `idCreate`, `signFieldChoice` (`:1430-1450`) |
| Digital IDs | `files/digital-ids/<sha>.p12` plus `ids.json` (file, name, issuer, email, validFrom, validTo (seconds), selfSigned, sha256), written atomically through a `.tmp` rename; one per certificate (`engine/DigitalIds.kt:26-79`, `:107-119`). Passwords are never stored (`:28-29`). |
| Trusted signers | `files/trusted/<sha>.cer`, `version` counter (`engine/DigitalIds.kt:81-105`) |
| Document signatures | `doc.signatures` from `sign_list`, loaded only when the document is signed or has signature fields (`ui/AppViewModel.kt:1608-1615`) |
| Prefs | `tools`: `fill.color` (default black), `fill.size` (default 12, clamped 3–100) (`ui/viewer/ToolPrefs.kt:55-59`, `:111-119`); app prefs: `formSuggestions`, `suggestions` |

## 6. Backend

| Call | Code | Notes |
|---|---|---|
| `form_fill` (`engine\crates\automation\src\lib.rs:834`) | `ui/AppViewModel.kt:2157-2170` | `values: {field: value}`; result scripts' alerts are queued as dialogs (at most 20) and their requests (page, URL, print, submit) handled (`:2172-2202`); a refused value shows its message as a dialog |
| `form_actions`, `form_reset`, `js_run` | `ui/AppViewModel.kt:2137-2155` | |
| `form_detect_fields` | `ui/AppViewModel.kt:2457-2469` | result `fields` array |
| `fill_sign_add` (`engine\crates\automation\src\lib.rs:892`) | `ui/AppViewModel.kt:1346`, `:1385-1388` | |
| `comment_add` (ink, Box) | `ui/AppViewModel.kt:1331-1335` | |
| `comment_edit` / `comment_delete` | scale, recolour, move, resize, delete elements (`ui/AppViewModel.kt:3788-3820`) | |
| `sign_list` (`engine\crates\automation\src\lib.rs:907`) | parsed by `parseSignatures` (`ui/viewer/DigitalSign.kt:107-133`): `field`, `signed`, `status`, `signer` (else certificate name), `date`, `reason`, `location`, `page` (1-based → 0-based), `rect`, `certify` 1–3, `modification`, `changes`, `details`, `certificate {name|subject, issuer, valid_to, sha256, self_signed}` | |
| `sign_document` (`:956`), `sign_id_create` (`:955`), `sign_trust` (`:988`) | §4.6–4.9 | |
| `digitalIdInfo(path, password)`, `signerCertificate(doc, field)` | core bindings (`ui/AppViewModel.kt:1502`, `:1655`) | |
| Save | `doc_save` then write back to the source URI (`ui/AppViewModel.kt:393-421`) | |

Threading: file copies, PNG writes, ID reads on `Dispatchers.IO`; tools in `viewModelScope`. Long jobs show the busy dialog (`vm.busy`).

## 7. Edge cases
- Read-only fields: ignored. Read-only document: no digital signing, no Find fields (`ui/AppViewModel.kt:2458-2461`).
- Combo/list with no options: an empty list dialog.
- Max length: extra characters dropped as typed.
- Password fields: no suggestions, nothing remembered.
- Forms with fields: Fill & Sign shows only Sign; taps elsewhere do nothing.
- Expired / not yet valid ID: Sign disabled, reason in red.
- Wrong ID password: error under the field; the screen stays.
- Signing a file that cannot be written back: the "Save a copy" toast.
- Signed field tints are suppressed; badges only for visible signatures with a rectangle at least 4 px wide.
- Dark mode: saved signatures always shown on white (#46, `ui/viewer/FillSign.kt:184`); the pad is always white.
- Process death: nothing here survives except the saved files and prefs.

## 8. Screenshots
To be filled in on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass | Notes |
|---|---|---|
| Field tints, signature badges | MISSING | custom page overlay paint (multiply blend). |
| Field editor | `text_edit` placed over the page | white box, 1 dp border; font size from the box. |
| Field top bar, suggestion strip | `panel` + `button` | |
| Choice list | `dialog` + `list` + radio (`checkbox` variant?) | A glass radio may be MISSING; `checkbox` exists. |
| Fill & Sign bar | `panel` + `button` | custom dashed "A" and dot glyphs. |
| Sign panel | `dialog` (sheet) | dashed boxes are custom paint. |
| Element menu | `popup` | flat surface menu. |
| Signature pad | `window` + custom canvas + `segmented` (Draw/Image) + `toggle` | Freehand capture and bitmap export MISSING. |
| Box placing layer | MISSING | drag-to-rectangle layer. |
| Sign with ID / Create ID screens | `window` + `scroll` + `list` + `text_edit` (password) + `button` | chips: `segmented`. |
| Password dialog, remove dialog, field choice | `dialog` | |
| Signatures sheet | `dialog` (sheet) + `list` + `collapsing` | |
| Toasts with action | `toast` | needs an action button. |
| Spell-free; no IME specifics beyond Next/Done | `text_edit` | needs IME action keys. |
