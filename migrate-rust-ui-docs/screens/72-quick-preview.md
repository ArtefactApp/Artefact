# 72 · Quick Preview

Paths ending in `.kt` are relative to `android/app/src/main/java/com/chethan616/clearpdf/` (so
`engine/DocumentTypes.kt` is the Kotlin file there). Paths ending in `.rs` are the Rust engine, relative
to `D:\clearPDF_V2`. `res/...` and `AndroidManifest.xml` are relative to `android/app/src/main/`.

## 1. Purpose

When another app *opens* a file with Artefact ("Open with" from a chat, a mail or a file manager), the
file first shows in a floating card over that app instead of the full viewer. The caller stays drawn
behind, dimmed and (Android 12+) blurred. The card shows the pages (or a picture, a mind map, a sheet
grid), the name, type, page count and size, a More menu (Share, Save to Downloads, Open with) and one
Open button that hands the file to the full app. Nothing draws over other apps: it is an activity with a
translucent window (`preview/QuickPreviewActivity.kt:40-49`).

Entry points:
- `ACTION_VIEW` intents for PDF, JPEG, PNG, OPML, Word, slides, workbooks, CSV, plain text, Markdown
  (`AndroidManifest.xml:192-224`), and `.opml` files handed over as generic binary / XML matched by path
  (`AndroidManifest.xml:177-191`). `ACTION_SEND` (share) goes to `MainActivity` instead
  (`AndroidManifest.xml:107-140`), but the activity also accepts `ACTION_SEND` with `EXTRA_STREAM` if
  started with one (`preview/QuickPreviewActivity.kt:131-136`).
- If the Settings toggle Quick Preview (pref `app/quickPreview`, default true) is off, the activity
  expands straight to the full viewer without showing anything (`preview/QuickPreviewActivity.kt:86-90`).
  The toggle: `settings_quick_preview` "Quick Preview", body `settings_quick_preview_body` "Files other
  apps open show in a floating card over them first" (`ui/desk/SettingsScreen.kt:192`,
  `ui/AppViewModel.kt:2916-2923`).
- No URI in the intent → finish at once (`preview/QuickPreviewActivity.kt:82-85`).

Exits:
- Close button, tap on the dim, Back, or drag the header down past 110 dp → card animates away, then the
  activity finishes with no system animation (`preview/QuickPreview.kt:175-182, 192, 198-203, 269`,
  `preview/QuickPreviewActivity.kt:249-255`).
- Open button or drag the header up past 88 dp → expand to `MainActivity` (`preview/QuickPreview.kt:186-191, 270`).
- Leaving for Home / Recents / another app finishes the activity, except while Share / Open with is in
  front or when only the screen turned off (`preview/QuickPreviewActivity.kt:270-280`).
- Finishing removes its own task when it is the task root (`preview/QuickPreviewActivity.kt:257-263`).

## 2. Layout

### 2.1 Window

| Property | Value | Source |
|---|---|---|
| Theme | `Theme.Artefact.Preview`: translucent, transparent background, no title, no system dim, no window animation, transparent status and nav bars, no preview window | `res/values/themes.xml:21-31`, `res/values-night/themes.xml:14-24` |
| Task | `taskAffinity=""`, `launchMode=standard`, `documentLaunchMode=never`, `excludeFromRecents`, `autoRemoveFromRecents` | `AndroidManifest.xml:165-176` |
| Edge to edge | transparent status and nav styles; nav contrast off | `preview/QuickPreviewActivity.kt:73-77` |
| IME | `adjustResize` | `AndroidManifest.xml:176` |
| Config changes | handled in place (orientation, size, uiMode, density …) | `AndroidManifest.xml:168` |
| Theme choice | the app's own `app/theme` pref (System / Light / Dark), not the system's | `preview/QuickPreview.kt:119-126` |

### 2.2 Back to front (`preview/QuickPreview.kt:194-296`)

| Layer | Spec | Source |
|---|---|---|
| Blur behind | window `FLAG_BLUR_BEHIND` with radius = `appear × 36` px; Android 12+ and only when cross-window blur is enabled | `:164-167`, `preview/QuickPreviewActivity.kt:286-296` |
| Dim | full screen, black @ 0.32 (light) / 0.50 (dark), alpha follows `appear`; tap closes (no ripple) | `:197-203` |
| Card | bottom centre; side padding 10 dp; bottom padding `10 dp + nav-bar inset`; height `0.84 × screenHeight − navInset`; clip `Squircle(corner)`; background `paper`; swallows taps | `:96-97, 204-231` |
| Card content | `GlassLayer`: the content (pages etc.) plus the header ground, then the header, Open pill, toast and glass overlays on top | `:232-294` |

`paper`: dark `#111A1F`, light `#E6ECF4` (`:160`).

Corner: on Android 12+ the screen's bottom-left rounded-corner radius minus 10 dp, clamped 24–48 dp;
otherwise 34 dp (`:206-214`). Continuous ("squircle") corners, same on all four.

The header ground: top of the card, height 84 dp (`HeaderHeight`, `:383`), vertical gradient `paper` at 0
→ `paper` at 0.74 → `paper` @ alpha 0 at 1. It is drawn inside the glass layer so the header's glass
buttons refract the card's own colour (`:248-254`).

### 2.3 Header (`preview/QuickPreview.kt:412-505`)

Column at the top, full width, vertical-drag area (`:431-438`):

| Element | Spec | Source |
|---|---|---|
| Handle | 36 × 5 dp capsule, `c.ink @ 0.2`, centred, 8 dp above and below | `:440-442` |
| Row | padding start 22 dp, end 14 dp, bottom 18 dp; spaced 8 dp | `:443-447` |
| Title | the file's title (name without extension, `DocumentTypes.title`) or `preview_title` "Quick Preview"; `ClearType.BodyStrong` (15 sp SemiBold), `c.ink`, 1 line, ellipsis | `:448-452` |
| Subtitle (document) | `TYPE  ·  N pages  ·  size`: type = extension upper-cased if 2–5 letters, else DOCX / PPTX / XLSX / PDF by kind; `preview_pages` "%1$d page(s)"; `formatSize`; `ClearType.Caption`, `c.inkSoft`, 1 line | `:453-465` |
| Subtitle (mind map) | `mindmap_title` "Mind map  ·  N idea(s)  ·  size" (`preview_ideas`) | `:466-472` |
| Subtitle (picture) | `EXT  ·  W × H  ·  size` (pixel size after EXIF turn) | `:473-478` |
| More | only for a document, picture or map: `GlassCircle` 38 dp, ink `c.ink`, `Ellipsis` 20 dp, label `common_more_options` "More options"; opens the menu anchored to it | `:483-489` |
| Close | `GlassCircle` 38 dp, ink `c.ink`, `X` 18 dp, label `preview_close` "Close" | `:490-492` |

More menu (`GlassMenu`, `:495-504`):

| Icon | Label | Action |
|---|---|---|
| `Share2` | `common_share` "Share" | share chooser with the copy (`preview/QuickPreviewActivity.kt:216-221`) |
| `FileDown` | `preview_save_downloads` "Save to Downloads" | copy to Downloads, then toast `preview_saved_downloads` "Saved to Downloads" or `files_error_write` "The file couldn't be written." (`preview/QuickPreviewActivity.kt:229-236`) |
| `ExternalLink` | `home_open_with` "Open with" | `ACTION_VIEW` chooser with the copy (`preview/QuickPreviewActivity.kt:223-227`) |

The menu is composed in the card's `GlassOverlayLayer`, so it refracts the pages (`preview/QuickPreview.kt:292-293`).
A private `QuietButton` (38 dp, ink @ 0.08 disc, pressed scale 0.9) is defined but not used
(`preview/QuickPreview.kt:507-514`; no caller in the file).

### 2.4 Open pill

Shown for Ready, Picture and Map states (`preview/QuickPreview.kt:277-290`): `GlassPill` tinted `Candy.Sky`
(#0A84FF), height 50 dp, horizontal padding 30 dp, bottom centre, 18 dp from the bottom.
- Document / map: text `preview_open` "Open", label `preview_expand` "Open in Artefact".
- Picture: `SlidersHorizontal` 18 dp white + 8 dp + `preview_edit` "Edit", label `preview_edit_picture`
  "Edit the picture".
Text `ClearType.BodyStrong`, white. Tap → `open()` (expand).

### 2.5 Toast

`GlassToast(text)` bottom centre, padding 16 dp sides and 84 dp bottom; disappears after 2600 ms
(`preview/QuickPreview.kt:168-173, 291`).

### 2.6 Content by state (`AnimatedContent`, keyed by state class, cross-fade `Fluid.fade()` = 200 ms, easing `(0.25, 0.1, 0.25, 1)`; `preview/QuickPreview.kt:235-247`, `ui/glass/Motion.kt:146, 171`)

| State | Content | Source |
|---|---|---|
| Loading | `GlassLoader` 72 dp, centred | `:243` |
| Ready, PDF / Word / slides | `PageCanvas` with the preview's `ViewerState`: padding top 84 dp, bottom 92 dp; look background `paper`, page shadow `#26000000`; page gap 10 dp, margin 12 dp. Pinch and double-tap zoom as in the viewer | `:386-406` |
| Ready, workbook | `SheetGrid` (see 70-sheets.md), `top = 84 dp`, tap chooses a cell; no formula bar, no editing | `:389-393` |
| Picture | image fitted inside padding top 84 dp, bottom 84 dp, sides 14 dp, its own aspect ratio, corners `RoundedRectangle(22 dp)`. Pinch zoom 1–6 with pan (pan reset at ≤ 1.01); double tap toggles 1 ↔ 2.5 with `Feel.Tap` | `:344-380` |
| Map | mind map drawn on a canvas inside padding top 84, bottom 84 dp; fitted to 92 % of the area, max 1.2×; pinch 0.5–5 and pan; double tap resets | `:299-338` |
| Password | column, padding 28 dp, centred: mascot "ghost" 96 dp (mood NeedsYou, or Sad when wrong), 16 dp, `root_enter_password` "Enter password" (`ClearType.Headline`, 26 sp bold), 6 dp, `preview_locked_body` "This PDF is locked. Type its password to look inside." or `common_wrong_password` "The password is incorrect." in Tomato, 18 dp, `PdfField` (password, red when wrong and empty, IME Done), 14 dp, full-width `GlassPill` Sky with `LockOpen` 18 dp + `preview_unlock` "Unlock" white. Empty field does nothing | `:516-539` |
| Failed | column, padding 28 dp: mascot "puddle" 100 dp Sad, 16 dp, `preview_failed_title` "This one won't open" (Headline), 6 dp, the message (Body, `inkSoft`), 18 dp, `GlassPill` "Close" in ink → close | `:541-554` |

## 3. Components

`GlassCircle` (38 dp ×2), `GlassMenu`, `GlassPill` (Open, Unlock, Close), `GlassToast`, `GlassLoader`,
`PdfField`, `Mascot`, `PageCanvas`, `SheetGrid`, `GlassLayer` + `GlassOverlayHost`/`GlassOverlayLayer`
(`preview/QuickPreview.kt:118, 129, 232, 293`), `ProvideGlassHaptics` (`:128`), `ProvideScreenInk` so glass
glyphs pick dark or white ink from what is behind them (`:130-134`).

## 4. Interactions and motion

| Motion | Spec | Source |
|---|---|---|
| Card in | `appear` 0 → 1 with `Fluid.rise()` = tween 400 ms × user duration multiplier (0.3–3), easing = user curve, default UIKit drawer `(0.32, 0.72, 0, 1)` | `preview/QuickPreview.kt:163`, `ui/glass/Motion.kt:53-54, 148, 157` |
| Card position | `translationY = (1 − appear) × (cardH + margin + navInset) + max(drag, 0)` | `:218-220` |
| Card stretch | dragged up: `scale = 1 + (−drag / screenHeight) × 0.04` | `:221-223` |
| Dim | alpha = appear | `:200` |
| Blur | radius = appear × 36 px | `:166` |
| Card out | `appear` → 0 with `Fluid.dismiss()` = tween 260 ms, same easing; then finish | `:179-180`, `ui/glass/Motion.kt:160` |
| Drag release | below the thresholds the drag springs back with `Fluid.follow()` = spring damping 1.0, stiffness 520 | `:271`, `ui/glass/Motion.kt:174` |
| Open | drag springs back (follow) while `MainActivity` starts with `preview_open_enter` (alpha 0 → 1, 180 ms, `ui_curve` = cubic-bezier 0.32, 0.72, 0, 1) over `preview_open_exit` (alpha held at 1 for 180 ms) | `:186-191`, `preview/QuickPreviewActivity.kt:209`, `res/anim/preview_open_enter.xml`, `res/anim/preview_open_exit.xml`, `res/interpolator/ui_curve.xml` |

Header drag (`preview/QuickPreview.kt:257-276, 433-437`): vertical drag only on the header. Threshold
110 dp down (close) and 88 dp up (`0.8 × 110`, open). Crossing either threshold in either direction plays
`Feel.Tick` (PRIMITIVE_TICK 0.8 / CLOCK_TICK, `ui/glass/Haptics.kt:97, 118`). `leaving` blocks a second
close/open (`:175-191`).

Back: closes with the animation (`:192`).

In `MainActivity`, a `fromPreview` open sets `expandingPreview` so the desk never shows before the document
rises (`ui/AppViewModel.kt:149-150, 202-203`; `MainActivity.kt:206-220`).

## 5. State

`PreviewState` (`preview/QuickPreviewActivity.kt:318-338`): `Loading`, `Password(wrong)`, `Failed(message)`,
`Map(doc, name, size)`, `Picture(image, name, size, width, height)`, `Ready(info, images, view, name, size, engine)`.

Activity fields: `uri`, `mime` (intent type or resolver type), `engine`, `copy` (working copy file),
`handedOff` (Share / Open with in front), `expanded` (`preview/QuickPreviewActivity.kt:55-70`).

Screen locals: `appear`, `drag`, `leaving`, `toast` (`preview/QuickPreview.kt:156-159`); header `menu`,
`anchor` (`:425-426`).

Prefs read (file `app`): `quickPreview` (default true), `theme`, and
`DocumentFiles.KEEP_COPIES` = `"keepCopies"` (default false, `engine/DocumentFiles.kt:254`) (`preview/QuickPreviewActivity.kt:87, 303`,
`preview/QuickPreview.kt:123`). Glass settings loaded with `GlassSettings.load` (`preview/QuickPreviewActivity.kt:79`).

## 6. Backend

Load (`preview/QuickPreviewActivity.kt:143-190`), on the lifecycle scope:
1. Display name from the resolver (IO).
2. Mind map (name ends `.opml` or OPML MIME): working copy, must be < 8 MB, parsed with `mindFromOpml`; else
   Failed "This file isn't a mind map outline (OPML)." (`:150-160`).
3. Picture (jpg/jpeg/png name or image MIME): working copy, decoded with `inSampleSize` doubling while
   `max side / (sample × 2) ≥ 2048`, turned by EXIF orientation 6 → 90°, 3 → 180°, 8 → 270° (`:107-129, 161-164`).
4. Otherwise wait for the engine (Failed "Artefact couldn't start." if it didn't), copy the file in, then
   `open(path, password)` (`:165-175`). A `PageImages` cache of 48 MB and a `ViewerState` are made (`:176-177`).
   Errors: NeedsPassword → Password(false); WrongPassword → Password(true); SecurityException → Failed
   `msg_file_access_lost`; other → Failed `userMessage` (`:180-188`).
5. Unlock re-runs load with the password, keeping the current state shown (`:146, 192`).

Expand (`preview/QuickPreviewActivity.kt:199-214`): explicit intent to `MainActivity`, `ACTION_VIEW`,
`EXTRA_FROM_PREVIEW = true`, `FLAG_ACTIVITY_NEW_TASK`, `EXTRA_LOCAL_COPY = copy path`, data = the original URI
with the MIME (default `application/pdf`) and `FLAG_GRANT_READ_URI_PERMISSION`. If that start fails (grant
can't be passed on), it starts without the data so the local copy opens. Then it finishes.
`MainActivity` accepts the local copy only if it lies under `filesDir` (`MainActivity.kt:205-206`) and opens it
with `fromOtherApp = true` (`MainActivity.kt:217-220`), so closing returns to the caller.

Share / Open with use `files.shareable(copy, name)` (a FileProvider URI, `AndroidManifest.xml` provider
`${applicationId}.files`) and `DocumentTypes.mimeOf(name)` (`preview/QuickPreviewActivity.kt:216-227`).

Cleanup (`preview/QuickPreviewActivity.kt:298-315`): on finish, close the engine document
(`doc_close` with `discard_changes`) on an IO scope that outlives the activity, and delete the copy unless it
was expanded or copies are kept. `onTrimMemory` trims the page images.

## 7. Edge cases

- Quick Preview off: expands at once (`preview/QuickPreviewActivity.kt:87-90`).
- Caller's grant gone: Failed with "Artefact can't open this file any more…" (`:184-185`).
- Huge pictures: subsampled to about 2048 px long side (`:113`).
- Mind maps over 8 MB: Failed (`:154`).
- Gmail's new-document task: refused (`documentLaunchMode="never"`, `AndroidManifest.xml:161-169`).
- Screen off while open: the card stays (`preview/QuickPreviewActivity.kt:278-279`).
- No blur support (pre-12 or blur disabled): dim only (`:287-289`).
- Workbook: shown read-only as a grid; no Find, tabs or formula bar (only `SheetGrid` is used, `preview/QuickPreview.kt:390-393`).
- Rotation: handled in place; the card re-measures from `BoxWithConstraints` (`:194-205`).
- Password failures: the field turns red only when wrong and empty (`:529`).

## 8. Screenshots

To be filled on the second pass.

## 9. Rust port notes

| Kotlin | rust-glass |
|---|---|
| Card + dim | `window` / `panel` with custom transform; dim = scrim |
| Header circles | `button` |
| More menu | `menu` |
| Open / Unlock / Close pills | `button` (pill) |
| Toast | `toast` |
| Loader | `progress` |
| Password field | `text_edit` (password mode) |
| Header drag to close / open | `drag` |
| Pages | the viewer's page canvas (shared with the PDF viewer port) |
| Picture zoom | `image` + gesture handling |

Missing from rust-glass / platform work: a translucent activity-style window over another app with
cross-window blur (Android `FLAG_BLUR_BEHIND`), task handling (`taskAffinity`, finish-and-remove-task),
continuous-corner shape concentric with the screen's corner radius, the mascot drawings, and a cross-fade
container between states.
