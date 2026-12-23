# Small helpers: BarDivider, WordWrapLabel, safeTopPadding

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. `BarIcon` is in `glass-button.md`;
`iconAccent` in `icons.md`.

## `BarDivider(height = 26.dp)`

`ui/Components.kt:148-152`. A thin upright line between groups of a bar: 1 dp wide, `height` tall, colour
`clear.line` (light `#172033` α0.08, dark `#EEF1FF` α0.10). Used in `ui/viewer/Edit.kt`.

## `WordWrapLabel`

`ui/Components.kt:554-587`. A short label under an icon (toolbars, tool tiles), centred, up to `maxLines`
lines that break only between words. If one word is too wide (large font setting) the whole label shrinks,
down to `minSize`, instead of splitting the word.

| Param | Default |
|---|---|
| `text` | required |
| `color` | required |
| `size` | required (sp) |
| `lineHeight` | required (sp) |
| `modifier` | Modifier |
| `maxLines` | 2 |
| `letterSpacing` | Unspecified |
| `minSize` | 7 sp |

Algorithm (`Components.kt:577-585`): measure each word on one line; if the widest word fits (or width is
unbounded) scale 1; else `scale = max(room / widest × 0.97, minSize / size)`. Text drawn at `size × scale`,
`lineHeight × scale`, centred, ellipsis at `maxLines`. Style merges `LocalTextStyle` with these values. Only
referenced in `ui/Components.kt` itself (grep), so callers elsewhere may be none; unclear.

## `Modifier.safeTopPadding()`

`ui/Components.kt:472-478`. Top padding for a full screen: the status bar, or the display cutout while the
viewer hides the status bar (`WindowInsets.statusBars ∪ displayCutout`, top side only). Used in
`ui/ToolScreens.kt`, `ui/viewer/CommentList.kt`, `ui/viewer/DigitalSign.kt`, `ui/viewer/FillSign.kt`,
`ui/viewer/PagesScreen.kt`.

## Rust port notes

`BarDivider` → a 1 dp rect. `WordWrapLabel` → rust-glass `text.rs` needs word-only wrapping plus "shrink to
fit the widest word" (MISSING as a helper). `safeTopPadding` → rust-glass `android.rs` insets (status bar ∪
cutout).
