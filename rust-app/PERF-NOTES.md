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
