# Smoothness on the phone: what the Kotlin app does, and what to carry over

Goal: a steady 120 fps on the phone (Snapdragon 8+ Gen 1, 1240 x 2772, 120 Hz) with no change to how
Experimental and Legacy liquid glass look. The Kotlin app uses the same glass and is smooth.
Studied 30 December 2026. Backup from before any change: branch `backup/pre-performance-30dec`
(Artefact and rust-glass).

## What the Kotlin app does

| # | Technique | Where (android/) | In the Rust library? |
|---|---|---|---|
| 1 | Glass re-blurs only when it moves against what it samples (position rounded to a quarter pixel). A chip scrolling with its card keeps its blur. | `backdrop/.../DrawBackdropModifier.kt` `publishCoordinates`, `LayerBackdrop.positionKey` | To check |
| 2 | While a list or page is moving, glass re-records its backdrop only about 10 times a second (and once when it stops). | `backdrop/.../BackdropThrottle.kt`, `throttleBackdrops { isScrollInProgress }` | To check; likely missing |
| 3 | A sheet, menu or fan that animates is drawn once into a texture; only the texture moves, so its glass is not blurred again each frame. | `backdrop/.../FloatingLayer.kt` `floatingLayer` | `cached_layer` exists; the viewer's bars stopped using it (it sampled the wallpaper while sliding) |
| 4 | Sheets, menus, the + fan and the recorder animate over a still, cached scene. | commit 8d61ffd0 | To check |
| 5 | Moving content uses circular corners, so no software clip masks. | commit a0e98dce | To check (superellipse masks) |
| 6 | A press settles at once when a menu or sheet opens, so nothing under it keeps redrawing. | a0e98dce | Present (`PressEffect::settle`) |
| 7 | Card menu positions are worked out only when needed. | PR #268 | To check |
| 8 | No shadows on glass surfaces. | commit 2680f163 | **No**: Legacy casts a 48 pt shadow area on every glass |
| 9 | R8, resource shrinking, baseline profile. | `app/build.gradle.kts` | Not needed: Rust is compiled ahead of time, hot crates at `opt-level = 3` |

## Suspects in the Rust app, to confirm by measurement

1. Legacy glass draws every surface at full resolution, cards and menus included. The other modes draw
   large interiors at half resolution (`paint.rs` `legacy_glass`: `interior` zero, `pad[0] = 1`).
2. Legacy's shadow grows every glass quad by 48 pt (overdraw). See item 8 above.
3. No throttle while scrolling (item 2): the backdrop is captured and blurred on every frame.
4. Immediate mode: check how much of the screen is redrawn and captured per frame.

## Order of work

1. Measure. The app logs `perf frames=.. late=.. ui=.. encode=.. gpu=..` about once a second on
   Android: `adb logcat | grep "perf "`.
2. Items 1 and 2 (re-blur only when needed, throttle while moving): the largest expected gain, and no
   change to the look at rest.
3. Half resolution for the soft middle of large Legacy glass; shadows only where they show.
4. Animate menus and sheets from a cached picture where it does not change how they look.
5. Measure again, screen by screen, before and after.

Rules from the owner: do not degrade Experimental or Legacy glass. Material Lab may be removed, but it
costs nothing unless its page is open.

## Checked in the code (30 December)

- Already in the Rust renderer: glass keeps its blur when what it reads is unchanged (`Damage::find`),
  only the changed area is redrawn, cached layers for page transitions, frame pacing at 120 Hz with a
  performance hint of 8.3 ms. Suspect 3 above and items 1, 3 and 4 of the Kotlin table are largely covered.
- Not portable as is: Kotlin's 10-a-second blur while scrolling. Kotlin records a backdrop per glass,
  which moves with it; ours is one screen-space picture per pass, so holding it would smear.
- Open: the number of passes (up to 8; each scene pass loads the whole screen on a tiled GPU), and the
  union of changed areas being one rectangle. Read the wait/draw/show split before choosing.

## Measured and changed (30 December, branch `perf`)

How it was measured: no phone. `artefact-app --perf 2` (headless, the phone's 1240 x 2772 at 3.5,
120 Hz steps) in each glass mode and theme (`PERF_GLASS=plain|legacy|experimental`, `PERF_DARK=1`),
on an AMD integrated GPU. Pixels and passes are exact; desktop GPU times are only a guide. Every
renderer change was checked pixel for pixel against the build before it (`--scenario viewer-more,
legacy-glass, menus, toast-modes, experimental-glass`, `--capture` of every route, light and dark,
and `--perf-shots` frames of the Files and document moves in all six modes): identical, except the
document move and the morph opening, below. Tools: `RUST_GLASS_PASSES=1` prints each canvas's passes,
captures and why each glass captures again; `RUST_GLASS_HOLD=1` holds backdrops on desktop as on
Android; `--scenario morph-press` prints, frame by frame at 120 Hz, how much the picture around a
menu button changes from the press to the open menu.

Causes found, by measurement:

1. **Every scroll redrew the whole window and re-captured every glass.** The virtual light moves a
   little while scrolling, and a change of light invalidated the whole frame. The light only shades
   glass, so it now goes into the look of the glass it lights. Files fling: captured 183 -> 71 kpx a
   frame; Tools fling: redrawn 2742 -> 1284 kpx; chips fling: captured 1244 -> 839 (plain), 917 -> 512
   (legacy), 968 -> 565 (experimental).
2. **The document opening and closing was drawn in full on every frame**, desk and document, 10
   passes, 2.0 to 2.7 Mpx captured a frame, 16 to 20 ms GPU on the desktop. The sky crossfades behind
   them; the desk was drawn live and the document's layer took the window's fading sky, so every glass
   re-captured. Now the desk is held as one cached picture over its own sky (`held_layer_over`) and the
   document reads its own sky: 4 passes, 0.3 to 0.5 Mpx captured, about 4 ms (measured on the scaled
   reveal). The same for the Genie move that replaced it (`cached_layer_genie_over`): captured 1150 ->
   275 kpx a frame, redrawn 1951 -> 1417 kpx, CPU encode p95 5.5 -> 2.5 ms (plain light; the other
   modes alike). Visible difference, only during the move: the desk's glass shows the
   desk's sky rather than the crossfade (as the Files and Settings moves already did), and the desk's
   dock now stays under the growing document instead of floating over it.
3. A wallpaper change under a cached layer redrew the whole layer: it now marks only the tiles where
   it shows, and a solid opaque fill hides what is under it from the damage tracker.
4. **Quality::Auto was on in the app.** Over 14 ms of GPU for three large frames it dropped the
   shadows (a menu lost its shadow a few frames into opening) and redrew everything; back up after
   120 fast frames, redrawing everything again. The app now asks for `Quality::Full`. Suspected to have
   caused some of the 33 ms worst frames in perf4.log; the new log line shows `quality=` to confirm.
5. The morph's first frames barely moved (spring from rest, 25 ms size hold) after the press, which
   read as a stop. The drop now leaves with the speed it would have a frame later and its size eases
   in; motion in the frames after the release, plain glass: 0.87, 1.04, 1.49 -> 1.31, 1.87, 2.33 (mean
   pixel change). The menu is laid out hidden while the button is held (text shaped and rasterized,
   size measured), which halved the UI time of the release frame (1.14 -> 0.42 ms plain).

Suspected, for the phone to confirm:

- First menu of a session: the backdrops of passes 4 and 5 (about 18 MB each) were made in the middle
  of the opening; they are now made while the window is idle.
- First start or after clearing the cache: Android's driver keeps no pipeline cache for Vulkan apps,
  so every pipeline was compiled before the first frame; a wgpu pipeline cache now lives in the app's
  files (`rust-glass-pipelines`), which clearing the cache leaves. And the page and thumbnail renderer
  threads were started from the drawing thread and so ran at its urgent display priority, taking cores
  from frames while the empty caches refilled; they now run at normal priority.
- Dark viewer lag: not reproduced on the desktop (light and dark capture the same). Possible causes
  on the phone: adaptive glass easing over the white pages lost the every-other-frame hold (fixed:
  shading changes keep it), or Quality::Auto stepping (fixed). Compare `theme=dark` lines.

Still costly, not changed: desk scrolling (every card is glass over the wallpaper and moves, so it
re-captures, 7 passes); menus over the desk (7 passes); the first and last frame of a page move
(both pages drawn in full once).

The Android perf line now reads `perf theme=.. glass=.. quality=.. frames=.. late=.. ... passes=..
gpu_passes=.. redrawn_kpx=.. captured_kpx=.. glasses=.. whole=..` (`whole` counts frames drawn in full).
