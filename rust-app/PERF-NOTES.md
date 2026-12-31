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

### Second round: Home scrolling, menus over the desk, dark mode

6. **Glass that sees only the wallpaper samples it blurred once.** The wallpaper (the window's
   background layers) is drawn and blurred whole into its own backdrop when it changes, and used
   while it holds still (not during a page move, when it fades). The planner marks glass whose
   reads, with a margin for the blur chain, hold nothing but the wallpaper in the passes before it;
   that glass captures nothing, its probes read the wallpaper's backdrop. `RUST_GLASS_NO_WALL=1`
   turns it off. Gain is modest on the desk because most glass cards sit near paper cards, the title
   or other content that must be captured: crowded desk fling, captured 1091 -> 987 kpx a frame.
   Pixels: identical in every frame checked but one Legacy frame at the end of a desk coast (max
   3/255 on the dock's rim), where the old path read a sliver of stale backdrop.
7. **A growing menu captured on every frame.** The morph menu now gives the renderer the whole way
   it travels (`Glass::capture_hint`, from its button to the menu and a swing past it); its
   backdrop is captured once over all of it, blurred to the last level, and kept while what is
   under it holds still. Glass that keeps its backdrop while its look changes is measured from
   what it kept, so its adaptive shadow follows as before.
8. **Every glass after the morph re-captured when the drop changed its number of shapes.** The
   damage tracker hashed glass and shapes with their positions in the frame's lists; one shape
   more early in the list (the drip, the neck, the content blur appearing) changed every later
   glass. Glass and shapes are now hashed by content (shapes' and masks' own contents), while
   measurements still follow the old positions, so adaptive tones step exactly as before.
9. **The desk was held as a picture while its menu was open** (Home's `held = 0.998`): opening the
   menu drew the whole desk into a cached layer, closing it drew the whole window again, and while
   held the desk was 0.2 % translucent. With 7 and 8 the menu needs no picture: removed (the dock's
   moving items still hold the desk). First frame of the desk menu: 6948 -> 291 kpx redrawn, 5.8 Mpx
   -> 0 captured.

   Desk menu, captured per frame over open and close: 137 -> 91 kpx; Files menu 68 -> 53. The menu
   frames differ by at most 1/255 from before (a capture kept instead of taken again: the old one
   carried a little more edge blur), Legacy at most 3/255 in one frame.

Dark mode: still not reproduced on the desktop. The perf line now proves or rules out the suspects:
`quality=` (Auto stepping), `held=` (backdrops held per frame, Android's every-other-frame hold),
`easing=` (frames in that second where some glass eased its light or dark tone or shadow), `eased=`
(glass-frames easing), `measured=` / `tone=` (backdrop measurements applied, and how many changed a
tone), `whole=` (frames drawn in full), `wall=` (glass on the blurred wallpaper per frame). A dark
viewer scroll whose `easing` and `tone` stay high while light stays near zero confirms that adaptive
glass over the white pages is what differs.

Still costly: desk scrolling stays at 7 passes (cards, chips on cards, and the dock's four stacked
pieces each read the one below); the first and last frame of a page move draw both pages once.

The Android perf line now reads `perf theme=.. glass=.. quality=.. frames=.. late=.. ... passes=..
gpu_passes=.. redrawn_kpx=.. captured_kpx=.. glasses=.. whole=.. wall=.. held=.. easing=.. eased=..
measured=.. tone=..` (see the dark mode paragraph above).

## Third round (31 December): measured on the phone

How it was measured: Perfetto on the phone (`perfetto` over adb), with SurfaceFlinger's own record
of each buffer it took from the app (`setBuffer ... hasBuffer=true`): the gap between two of them,
in refreshes at 120 Hz, is what the eye sees. A gap of 2 is a frame shown twice. Each menu was
opened and closed 10 times by `adb shell input tap`, and every open and close is counted on its own,
so the spread shows, not only the mean. The library now writes its own sections and counters into
the system trace (`rg frame`, `rg ui`, `rg render`, `rg gpu_us`, `rg render_passes`,
`rg redrawn_kpx`, `rg captured_kpx`, why each glass captures again, why a frame is drawn in full,
and `repaint by file:line`, what asked for the next frame). They cost one check each while no trace
is recorded.

What the phone showed (before, glass Experimental, light):

| | missed refreshes | GPU per frame | GPU passes per frame |
|---|---|---|---|
| Home ⋯ menu, open / close | 70 % / 65 % of all refreshes, every one of 20 | 20 to 26 ms | 27 |
| Home + fan, open / close | 71 % / 65 % | 25 to 27 ms | 30 to 33 |
| Files ⋯ menu, open / close | 26 % / 5 % | | |
| Viewer More (PDF), open / close | 26 % / 24 %, 1 clean of 20 | GPU wait 4 to 18 ms | |
| Kotlin app, Home menu | 3 % / 0 % | GPU wait about 6 ms | |
| Kotlin app, Home fling | 3 % | | |

Causes found:

1. **Every frame of a Home menu was drawn in full, every glass capturing again** (`rg whole` = 1 on
   every frame, 3.5 Mpx redrawn, 1.5 to 2 Mpx captured, and each glass marked "invalid"). An emptied
   glyph atlas invalidated the whole window. A menu whose rows scale and sharpen rasterizes each glyph
   and icon at new sizes, and the room for paths (icons) filled and was emptied every few frames. What
   is drawn again carries its new place in the atlas, which the damage tracker sees, so the
   invalidation is gone. `RUST_GLASS_ATLAS_CHURN=1` empties the atlas on every frame: the captures of
   menus, Markup and the viewer are identical with it.
2. The same for an image written again (the QR scanner's camera, a photo being adjusted): it now
   counts its writes and only what shows it is drawn again.
3. **Render passes**: a pass whose glass captures nothing this frame goes on in the render pass of the
   one before (the same draws in the same order). Desktop, menu open and close: 11.7 -> 5.4 GPU passes
   a frame (plain), 11.6 -> 5.2 (Legacy); captures identical (`RUST_GLASS_NO_MERGE=1` for comparing).
4. **A button handing its glass to its menu moved every later glass onto another's backdrop**: glass
   was matched to what it kept by its place in the list, so the frame a menu opened (and the frame its
   fold landed) every glass captured again, a whole window. It is now found again by where it reads
   and how it bends, else by the rectangle it reads. Desktop, desk menu: captured 89 -> 46 kpx a
   frame, GPU passes p95 17 -> 9; captures identical.
5. **The animation clock could stand still for 150 to 200 ms after a tap.** A frame driven by a
   refresh is animated for that refresh's presentation time, and frames never go back in time; in
   one session nearly every tap (19 of 19 on the desk menu, 17 of 19 on the + fan) was followed by
   150 to 200 ms of frames in which nothing moved, the menu setting off about 205 ms after the finger
   lifted. In the next session it was at most 26 ms. The refresh's time is now kept between the clock
   and 50 ms past it (`rg vsync_ahead_us` shows how far off it was).
6. The GPU clock sits at its lowest step (220 MHz) when a menu sets off and takes about a third of a
   second to rise; the Kotlin app's menu frames cost about 6 ms of GPU at 285 MHz, ours 10 to 14 ms
   at 285 to 440 MHz (the drip and jelly redraw the whole menu every frame, where Kotlin moves a
   picture of it). Android's load hints that raise the clocks at a touch (`CPU_LOAD_UP`,
   `GPU_LOAD_UP`, `notifyWorkloadIncrease`) are not public API, so there is no way to ask for it.
7. Android's buffer queue makes the drawing thread wait in `queueBuffer` until the previous frame's
   GPU work is done ("Throttling EGL Production", which Vulkan swapchains get too). So GPU time over
   8.3 ms shows as the drawing thread waiting in present (`show` in the old log line) and as runs of
   frames shown twice: the "60 fps" stutter. The display ran at 120 Hz throughout (`RenderRate`).

After (same way, 10 opens and closes each; percentages are refreshes missed over all opens or closes):

| | before | after the atlas and merge fixes | after all (last build) |
|---|---|---|---|
| Home ⋯ menu, open / close | 70.6 % / 65.5 % | 29.9 % / 21.1 % | 32.4 % / 11.9 % |
| Home + fan, open / close | 70.7 % / 64.9 % | 24.4 % / 14.2 % | 40.7 % / 19.6 % |
| Files ⋯ menu, open / close | 25.9 % / 4.6 % | 16.8 % / 8.3 % | |
| GPU passes a frame, Home menu | 27 | 4.2 | 4.4 |
| Still frames after a tap | | 150 to 200 ms (one session) | at most 26 ms |

The "before" and middle columns are Experimental glass over the owner's desk. Before the last build
the owner cleared the app's data, so the last column is plain glass over a new, emptier desk: not the
same scene, and the + fan's scrim and held desk make it a whole window either way.

Where the GPU time goes now (last build, per render pass): Home menu open 10.6 ms a frame, of which the
scene pass is 9.2, the copy to the screen 0.7, insides at half resolution 0.3, blur 0.2 (1.4 Mpx
redrawn). + fan open 13.2 ms: scene 10.8 (3.0 Mpx: the held desk composited, the scrim and the drops),
blur 1.2, present 0.8. The GPU clock stays at 220 to 580 MHz through these motions.

Still slow, and why:

- The menu's glass is redrawn whole on every frame because its shape changes (the approved drip and
  jelly); at the lowest GPU clocks that is 9 to 11 ms. Kotlin's menus move a finished picture of the
  menu and cost about 6 ms at 285 MHz. Making it cheaper without changing the look needs the glass
  shader itself made cheaper; a profile of that shader on the phone is the next step.
- A render thread would not help these frames: the drawing thread's own work is 4 to 6 ms (ui plus
  encode), the rest of each long frame is waiting for the GPU's previous frame.
- Not measured again in this round: the Genie move, page transitions, Home scrolling, dark mode,
  first start, and the latest build in Legacy and Experimental.

