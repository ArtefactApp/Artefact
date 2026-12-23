# Text fields: GlassTextField and PdfField

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. Both are `BasicTextField`s
(Compose's own editing: cursor, selection handles, magnifier, IME), drawn as a soft "frosted well", not glass.

## `GlassTextField`

`ui/glass/Overlays.kt:472-509`. "A text field on glass: a rounded frosted well, a quiet placeholder, the
theme's ink."

| Param | Default |
|---|---|
| `value` | required |
| `onValueChange` | required |
| `placeholder` | required |
| `modifier` | Modifier (field always fills width) |
| `password` | false (masks with `PasswordVisualTransformation`, no reveal toggle) |
| `error` | false |
| `focus` | null (`FocusRequester`) |
| `keyboardOptions` | Default |
| `keyboardActions` | Default |
| `singleLine` | true |

- Text: `ClearType.Body` (15 sp / 22 sp, Normal) in `clear.ink` (`Overlays.kt:491`).
- Cursor: `SolidColor(Candy.Sky)` `#0A84FF` (`Overlays.kt:492`). Selection colours: Compose defaults
  (not set here; follow the Material scheme's primary = Sky, see `theme.md`).
- Well: fill width, clip `RoundedRectangle(16.dp)`, background white α0.07 (dark) / `clear.ink` α0.05 (light);
  with `error` a second background `Candy.Tomato` α0.12 over it; padding 16 dp horizontal, 14 dp vertical
  (`Overlays.kt:497-503`).
- Placeholder: shown while empty, `ClearType.Body`, `Candy.Tomato` if `error` else `clear.inkFaint`
  (`Overlays.kt:504`).
- States: empty (placeholder), filled, focused (cursor only; no focus ring), error (tomato wash and
  placeholder).
- Accessibility: no explicit semantics; the placeholder is not a content description.
- Used in `ui/ClearApp.kt`, `ui/desk/Common.kt`, `ui/desk/FileMenu.kt`, `ui/desk/SettingsScreen.kt`,
  `ui/home/DeskPages.kt`, `ui/sheets/SheetViewer.kt`, `ui/ToolScreens.kt`.

## `PdfField`

`ui/Components.kt:511-552`. "A dialog's text field: a soft frosted well, tomato when wrong, with an eye for
passwords." Always single line.

| Param | Default |
|---|---|
| `value` | required |
| `onValue` | required |
| `placeholder` | required (also the a11y content description) |
| `modifier` | Modifier |
| `error` | false |
| `password` | false |
| `keyboardOptions` | Default |
| `keyboardActions` | Default |
| `focus` | null |

- Container row: fill width, `heightIn(min = 50.dp)`, clip `RoundedRectangle(16.dp)`, background
  `Candy.Tomato` α0.14 if error, else white α0.07 (dark) / `clear.ink` α0.05 (light); start padding 16 dp
  (`Components.kt:526-530`).
- Text area: weight 1, vertical padding 13 dp; placeholder `ClearType.Body` (tomato if error else
  `clear.inkFaint`); text `ClearType.Body` in `clear.ink`; cursor Sky (`Components.kt:532-541`).
- Password: masked unless revealed. Trailing `BarIcon` 46 dp, icon 20 dp, tint `clear.inkSoft`:
  `LucideIcons.EyeOff` (Material `VisibilityOff`) while hidden with label `ui_show_password` "Show password";
  `LucideIcons.Eye` (`Visibility`) while shown with label `ui_hide_password` "Hide password". Tap toggles
  (`Components.kt:543-547`).
- Not password: a 14 dp end spacer (`Components.kt:548-550`).
- Accessibility: `contentDescription = placeholder` on the text field (`Components.kt:540`).
- Used in `preview/QuickPreview.kt`, `ui/ToolScreens.kt`, `ui/viewer/DigitalSign.kt`,
  `ui/viewer/ViewerOverlays.kt`, `ui/viewer/ViewerSheets.kt`.

## Rust port notes

rust-glass `widgets/text_edit.rs` (`TextEdit`: one line, multi-line, password, search). Port: the 16 dp
radius well with the theme-dependent fill, error tomato wash (0.12 over the well vs 0.14 replacing it), Sky
cursor, placeholder colours, the eye toggle with its two labels, IME padding handled by the dialog
(`imePadding`). Check that rust-glass has selection handles and a magnifier on touch (Compose provides them
here).
