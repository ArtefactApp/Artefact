# 02 — Mascot

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

## 1. Purpose

A small living bot drawn entirely with vector paths (no bitmaps): one of 18 body shapes, a
glossy lit-plastic body, an expressive face (eyes, lids, brows, mouth, blush, extras) and a mood
accent (thought cloud, sparkles, sweat drop). It breathes, blinks, glances around, hops, and jumps
when tapped. It is not a screen: it is a component used inside other screens.

Code: `ui/mascot/Mascot.kt` (component, motion, accents), `ui/mascot/MascotFace.kt` (face rig),
`ui/mascot/MascotShapes.kt` (body outlines, colours, face placement; generated from the
bot-avatars package, MIT, (c) Jakub Antalik, `ui/mascot/MascotShapes.kt:1-4`).

### Where it appears

| Place | Type | Mood | Size | Source |
|---|---|---|---|---|
| Welcome page 1, picture card | `flower` | Happy | 92 dp (paused off-page) | `ui/onboarding/Onboarding.kt:335` |
| Welcome page 4 | `star` | Happy | 108 dp (paused off-page) | `ui/onboarding/Onboarding.kt:478` |
| Desk empty state, filter Notes | `flower` | NeedsYou | 110 dp | `ui/home/HomeScreen.kt:570, 581` |
| … Todo | `clover` | Idle | 110 dp | `ui/home/HomeScreen.kt:571` |
| … Pdfs | `ghost` | Thinking | 110 dp | `ui/home/HomeScreen.kt:572` |
| … Word | `flower` | Thinking | 110 dp | `ui/home/HomeScreen.kt:573` |
| … Sheets | `clover` | Idle | 110 dp | `ui/home/HomeScreen.kt:574` |
| … Slides | `star` | Happy | 110 dp | `ui/home/HomeScreen.kt:575` |
| … Images | `cloud` | Sleeping | 110 dp | `ui/home/HomeScreen.kt:576` |
| … Audio | `pill` | Happy | 110 dp | `ui/home/HomeScreen.kt:577` |
| … All | `star` | NeedsYou | 110 dp | `ui/home/HomeScreen.kt:578` |
| Quick Preview password card | `ghost` | NeedsYou, or Sad after a wrong password | 96 dp | `preview/QuickPreview.kt:522` |
| Quick Preview failed card | `puddle` | Sad | 100 dp | `preview/QuickPreview.kt:546` |

No other call sites (searched for `Mascot(` across the source). The `still`, `hopSignal`, `label`,
`color` and `interactive = false` options and `LocalMascotHop` are not used by any current caller
(none pass them; `LocalMascotHop` is never provided).

## 2. Layout and drawing

### 2.1 API (`ui/mascot/Mascot.kt:79-98`)

| Parameter | Default | Meaning |
|---|---|---|
| `type` | — | key into `BOT_SHAPES`; unknown → `flower` (line 100) |
| `mood` | — | `MascotMood` |
| `size` | — | square canvas size |
| `modifier` | `Modifier` | |
| `interactive` | true | tap makes it jump |
| `label` | null | accessibility text; default "Artefact mascot, <mood label>" |
| `color` | null | overrides the shape's body colour |
| `still` | false | a portrait: face and accent set once, no clocks |
| `hopSignal` | 0 | changing it (non-zero) makes it hop 14 units |
| `paused` | false | stops reading the clocks (no redraw), keeps last pose |

The canvas has its own graphics layer so only it redraws (lines 270-276).

### 2.2 Coordinate system

Everything is drawn in a 100 × 100 unit box: `unit = min(width, height) / 100` (line 278).

### 2.3 Body shapes (`ui/mascot/MascotShapes.kt:16-163`)

Each shape: an SVG path for the body, an optional `parts` path (drawn darker, behind the body), a
colour, and the face centre (`faceX`, `faceY`) and `faceScale`. Full SVG path strings are in the file
at the lines given; copy them verbatim.

| Type | Line | Colour | faceX | faceY | faceScale | parts |
|---|---|---|---|---|---|---|
| clover | 17 | `#35B8FF` | 50 | 50 | 1.00 | — |
| flower | 25 | `#2FCB7A` | 50 | 51 | 0.95 | — |
| triangle | 33 | `#DC48FF` | 50 | 61 | 0.90 | — |
| square | 41 | `#35B8FF` | 50 | 50 | 1.00 | — |
| blob | 49 | `#2FCB7A` | 49.5 | 50 | 1.00 | — |
| ghost | 57 | `#F4F2FA` | 50 | 48 | 0.95 | — |
| circle | 65 | `#9A62FF` | 50 | 50 | 1.00 | — |
| drop | 73 | `#1ED3C6` | 50 | 62 | 0.90 | — |
| star | 81 | `#FFD32B` | 50 | 52 | 0.82 | — |
| droid | 89 | `#D5DBEA` | 50 | 60 | 0.95 | antenna stalk + ball |
| mech | 97 | `#95A6C4` | 50 | 59 | 1.00 | two angled antennae + balls |
| alien | 105 | `#9BE85A` | 50 | 45 | 1.05 | — |
| hexagon | 113 | `#FF2A2A` | 50 | 50 | 0.95 | — |
| cat | 121 | `#FF8C42` | 50 | 58 | 1.00 | — |
| cloud | 129 | `#CFE6FF` | 50 | 58 | 0.95 | — |
| pill | 137 | `#7B77F0` | 50 | 50 | 0.90 | — |
| pebble | 145 | `#2FCB7A` | 50 | 50 | 0.95 | — |
| puddle | 153 | `#FF2A2A` | 50 | 50 | 0.95 | — |

`BOT_TYPES` lists them in this order (`ui/mascot/MascotShapes.kt:163`).

### 2.4 Draw order, back to front (`ui/mascot/Mascot.kt:270-343`)

1. **Contact shadow** (not lifted): oval, width `48 × (1 − clamp(hop/40, 0, 0.5))` units, height 6,
   centred at x 50, top y 90; black at alpha `0.16 × (1 − clamp(hop/30, 0, 0.6))` (lines 294-300).
2. Translate up by `lift = hop + bob` units (line 302).
3. Scale `sx = (2 − squash) × breathe`, `sy = squash × breathe` about (50, 88) (lines 303-305).
4. Rotate `lookX × 1.4 + sway + spin` degrees about (50, 60) (line 306).
5. In unit space (lines 307-333):
   - `parts` path filled with body colour mixed 18 % toward black;
   - body path filled with body colour;
   - key light: body path with a radial gradient white 42 % → white 0 %, centre (34 + lookX, 26), radius 52;
   - belly shade: body path with a vertical gradient transparent → black 20 %, y 48 → 96;
   - rim: body path stroked 0.9 units, white 18 %;
   - the face (§2.5).
6. The accent, in unit space, lifted with the body but not scaled or rotated, only when size ≥ 24 dp (lines 337-341, 256).

Body colour: `lerp(base, #8C9199, grey)`, `grey` animates to 0.32 when Sad else 0 over `tween(900 ms)`
(lines 103-106). Face ink: `#F8F8FA` if body luminance < 0.06, else `#15161A` (`ui/mascot/MascotFace.kt:114`).
`large = size ≥ 36 dp` turns on the mouth, brows and lid lines (line 255).

### 2.5 The face (`ui/mascot/MascotFace.kt:123-230`)

Face scale `s = 0.58 × faceScale`. Centre `cx = faceX + lookX`, `cy = faceY − 3 + lookY`.
`hi` (catchlight) = white when ink is dark, else `#1E1A33` at 55 %. `mouthFill` = `#4A1A33` when ink
is dark, else ink. `raise` = `browBounce × (bump(nudge) + bump(nudge − 0.123))`, `bump(p) = sin(π p / 0.077)`
for 0 ≤ p < 0.077 else 0: two quick brow raises at the start of each 2.6 s cycle (lines 149-151).

Drawn in this order:

1. **Blush** if > 0.02: two ovals 8.8 s × 5 s at (cx ± 19 s, cy + 9 s), colour `#FF7096` at 85 % × blush (lines 153-159).
2. **Mouth** (large only) at (cx + mouthX·s, cy + 13.5 s), rotated `mouthTilt` radians, scaled by s; see §2.6 (lines 161-169).
3. **Sleep bubble** if > 0.02: radius `r = (2.4 + 5.6 × (0.5 + 0.5 × breath)) × s × bubble`; centre right of the
   mouth (large) or (cx + 4.5 s + 0.75 r, cy + 10 s) (small). Radial gradient `#40E1F5FF` → `#80A0D2FF`
   (centre offset −0.3 r, radius 1.2 r), white rim 0.9 s at 85 %, white highlight oval 0.5 r × 0.32 r at 90 % (lines 171-187).
4. **Eyes**, for side −1 (left) and +1 (right) at (cx + side × 12.5 s, cy) (lines 189-217):
   - radii `rx = 6.3 s k`, `ry = 8.6 s k`, `k = scale × (1 + 0.07 raise)`;
   - `arcUp = happy × (1 − closed)`; open-eye alpha `1 − max(arcUp, closed)`;
   - top lid `lidTop (+ lidTopR on the right)`, bottom lid `lidBot`; blink closes the gap:
     `lidT = lidTop + (1 − lidTop − lidBot) × (1 − eyeOpen)`;
   - open eye (§2.7), `^` arc eyes when happy, `‿` arc eyes when closed;
   - brow (large, brow > 0.02): centre (eye x, eye y − ry − (3.6 + lift) s), lift = browLift (+ browLiftL on the left) + 2.8 raise;
     rotated ±browTilt rad (mirrored per side); quadratic arc from (−4.6 s, +1.1 s) through (0, −1.8 s) to (+4.6 s, +1.1 s);
     stroke 2.5 s round, ink at 62 % × brow.
5. **Tear** if > 0.02: near the right eye at (cx + 19 s, cy + (6 + fall) s), `fall = ((nudge × 2.6 / 1.6) mod 1) × 3`;
   a drop of two quadratics (height 5.4 s, width 4.8 s); colour `#7CCBFF` at tear × (1 − fall/4) (lines 219-229).

### 2.6 Mouths (`ui/mascot/MascotFace.kt:346-383`), in face units, cross-faded by weight

Stroke for lines: 3.2 round.

| Weight | Shape | Colour |
|---|---|---|
| smile | quad (−5w, −1) → ctrl (0, 4.6) → (5w, −1), stroke | ink × smile |
| grin | filled D: line (−6.2w, −1.8) → (6.2w, −1.8), quad ctrl (0, 10.5) back; inside a tongue oval at (−3.8w, 2.8) size 7.6w × 5.2 in `#FF7D93`; outline stroke 1.6 in ink | mouthFill × grin |
| flat | line (−3.8w, 0.4) → (3.8w, 0.4) | ink × flat |
| frown | quad (−4.6w, 2.4) → ctrl (0, −2.8) → (4.6w, 2.4) | ink × frown |
| oh | oval at (−2.6w, −2) size 5.2w × 6.4 | mouthFill × oh |
| tongue | tongue oval at (0.5, −0.1) size 3.8 × 4.6 `#FF7D93`, then line (−3.6, 0.3) → (3, 0.3) stroke 3 | ink × tongue |

`w = mouthW`.

### 2.7 Open eye (`drawEye`, `ui/mascot/MascotFace.kt:232-328`)

- Lid edges: top `yT = −ry + 2 ry lidT`, bottom `yB = ry − 2 ry lidB`. Top edge curve:
  `yT − slant × ry × 0.55 × q × inner − (lidT > 0.02 ? 0.1 ry (1 − q²) : 0)`, q = x / rx, inner = −side
  (so slant lifts or drops the inner ends). Bottom: `yB − min(1, 4 lidB) × 0.5 ry × (1 − min(1, q²))`.
- If the gap < 0.14 ry: draw a closed-eye line: quad from (−rx, m) via (0, m + 0.3 ry) to (rx, m), stroke 3.4 s round.
- Else, clip to the eye oval and to the lid opening (11-sample polyline each side across ±1.5 rx) and draw:
  1. eye oval filled with ink;
  2. gloss: radial gradient `#735A6390` (dark ink) or `#1F000000` → transparent, centre (−0.35 rx, −0.45 ry), radius 1.1 ry;
  3. main catchlight circle radius `max(1.6 s, 0.36 rx) × (1 + 0.45 shine)` at (−0.3 rx, −0.36 ry) in `hi`;
  4. second catchlight (large or shine > 0.3) radius `0.17 rx × (1 + 0.7 shine)` at (0.32 rx, 0.36 ry), 85 %;
  5. puppy twinkle (shine > 0.05): a 4-point star of radius `0.24 rx × shine × (0.75 + 0.25 sin(6π nudge))` at (0.16 rx, −0.6 ry);
  6. thinking swirl (large, swirl > 0.02): arc radius 0.5 rx, centre (0, 0.12 ry), start 0°, sweep 261°, stroke 1.4 s round,
     rotated by `−720° × nudge` (two turns per 2.6 s).
- Lid lines (large, a lid > 0.05), clipped to an oval 1.12 rx × 1.06 ry: top lid edge stroke 2 s ink; bottom 1.4 s ink 55 %.

Arc eyes (`drawArcEye`, lines 332-344): `^`: quad (−0.95 rx, 0.25 ry) via (0, −1.05 ry) to (0.95 rx, 0.25 ry);
`‿`: quad (−rx, −0.05 ry) via (0, 0.6 ry) to (rx, −0.05 ry). Stroke 4.2 s round, ink × weight.

## 3. Moods (expressions)

`MascotMood` = Idle, Thinking, Working, NeedsYou, Happy, Sad, Sleeping (`ui/mascot/Mascot.kt:50-63`).
Face numbers per mood (`ui/mascot/MascotFace.kt:73-92`; unspecified fields take the defaults in
`Face`, lines 38-71: all 0 except `scale 1`, `smile 1`, `mouthW 1`, `blush 0.4`):

| Mood | Face values | Look target | Movement | Accent | Accessibility word |
|---|---|---|---|---|---|
| Idle | lidBot 0.2, blush 0.6 | wanders: every 1.4–4.0 s to random x ∈ ±3.2, y ∈ ±1.8 | bob `1.2 sin(breath)`; a 9-unit hop every 7–13 s | none | "ready" |
| Thinking | lidTop 0.04, lidTopR 0.32, swirl 1, brow 1, browLiftL 3.5, browTilt −0.12, smile 0, flat 1, mouthW 0.8, mouthX 2.5, mouthTilt −0.18 | up-right: x 2.4–3.2, y −2.6 to −2.0, re-picked every 1.8–3.2 s | sway `3.5° sin(breath)` | thought cloud with 3 dots | "thinking" |
| Working | lidTop 0.3, slant −0.22, brow 0.95, browTilt −0.24, browLift −1, smile 0, tongue 1, blush 0.25 | wanders (as Idle) | jump 12 units, wait 260 ms, repeat | none | "working" |
| NeedsYou | scale 1.12, shine 1, brow 0.9, browLift 2.4, browTilt 0.2, browBounce 1, lidBot 0.08, mouthW 0.72, blush 0.75 | straight at you: (0, −0.5) | jump 7, jump 5, wait 1 500 ms, repeat | none | "needs you" |
| Happy | happy 1, smile 0, grin 1, blush 0.9 | (0, −0.5) | 360° spin (620 ms FastOutSlowIn) with a 22-unit jump; then a 10-unit jump every 2 600 ms | 3 sparkles | "done" |
| Sad | lidTop 0.32, slant 0.36, brow 1, browTilt 0.38, smile 0, frown 1, blush 0.15, tear 1 | (−1, 2.2) | none; slow breath; body 32 % grey | sweat drop | "hit a problem" |
| Sleeping | closed 1, smile 0, oh 0.75, mouthW 0.7, blush 0.3, bubble 1 | (0, 2.5) | none; slow breath; eyes shut (no blinking) | none (the sleep bubble is part of the face) | "asleep" |

Look and movement: `ui/mascot/Mascot.kt:215-252`. Accessibility: `ui/mascot/Mascot.kt:276, 346-354`.

### 3.1 Accents (`drawAccent`, `ui/mascot/Mascot.kt:356-394`)

All in the 100-unit box; `pop` (0…1) is the accent's pop-in progress; nothing drawn when pop ≤ 0.01.

- **Thinking**: scaled by `pop` about (80, 16): white circle r 3 at (66, 28) at 92 %; white rounded rect at (69, 6)
  size 24 × 13, corner 7, at 95 %; three dots r 2 at (75 + 6i, 12.5 − up), colour `#55595F` at `0.55 + up/5`,
  where `t = ((3 beat − i) mod 3)`, `up = t < 1 ? 2.2 sin(π t) : 0` (dots bounce in turn over the 1.3 s beat).
- **Happy**: three 4-point sparkles: (84, 12) r 7 `#FFD24A`; (14, 22) r 5 `#FFD24A`; (72, 2) r 4 `#7FD8FF`.
  For sparkle i: `t = (sin(2π (beat + 0.33 i)) + 1) / 2`; radius `r × pop × (0.45 + 0.7 t)`; rotated `45° × t`;
  alpha `0.55 + 0.45 t`. Sparkle path: 4 quadratic curves through (±r, 0), (0, ±r) with control points at ±0.18 r (lines 396-406).
- **Sad**: sweat drop: `t = (0.6 beat) mod 1`, `y = 18 + 12 t`; alpha fades in over the first 15 % and out over the last 20 %, × pop;
  path two cubics from (86, y − 6) down to (86, y + 4) (width ~9); colour `#7CC4F5`; a white dot r 1 at (84.6, y) at 70 %.

## 4. Motion

### 4.1 Clocks (`ui/mascot/Mascot.kt:121-142`)

Three infinite linear 0→1 loops (none when `still`):

| Clock | Period | Used for |
|---|---|---|
| breath | 3 000 ms; 4 200 ms when Sleeping or Sad | `breathe = 1 + 0.012 sin(2π breath)` (slow moods: 0.025); Idle bob; Thinking sway; sleep bubble |
| beat | 1 300 ms | thought dots, sparkles, sweat drop |
| nudge | 2 600 ms | brow double-raise, swirl rotation, twinkle pulse, tear fall |

Clocks are read only during drawing (no recomposition); while `paused` the last values are kept and
the canvas is not redrawn (lines 279-284).

### 4.2 Mood change (`ui/mascot/Mascot.kt:144-157, 189-193`)

- The face morphs: from = the current blended face, to = the new mood's face, mix 0→1 over
  `tween(380 ms, FastOutSlowIn)` (snaps when `still`). All numeric fields lerp (`lerpFace`, `ui/mascot/MascotFace.kt:96-107`).
- The accent pops: snap 0, then `spring(dampingRatio = 0.5 (MediumBouncy), stiffness = 400 (MediumLow))`.

### 4.3 Blink (`ui/mascot/Mascot.kt:195-213`)

On mood change: Sleeping → eyes close over `tween(400)` and no blinking; otherwise open over
`tween(250)`, then loop: wait 2 200 + random(0…3 200) ms; close to 0.08 in 70 ms; reopen in 120 ms;
one time in five, wait 120 ms and blink again (60 ms / 110 ms). Random source is seeded by
`type.hashCode()` so each bot type has its own rhythm (line 111).

### 4.4 Look (`ui/mascot/Mascot.kt:215-237`)

Spring `dampingRatio 0.7, stiffness 200 (StiffnessLow)` for Sad, NeedsYou, Happy, Thinking and the
wander. Sleeping uses the default spring (Compose `spring()`: damping 1, stiffness 1 500). `lookX` also
shifts the face, the key light and tilts the body by 1.4° per unit.

### 4.5 Jump (`jump(height)`, `ui/mascot/Mascot.kt:159-167`)

1. squash → 0.86 in 90 ms FastOutSlowIn (crouch);
2. in parallel squash → 1.1 in 160 ms, while hop → height in 220 ms FastOutSlowIn (rise, stretched);
3. in parallel squash → 1 in 180 ms, while hop → 0 in 240 ms FastOutSlowIn (fall);
4. squash → 0.9 in 70 ms (landing);
5. squash → 1 with `spring(0.5, 1 500)` (MediumBouncy / StiffnessMedium) (wobble).

`squash` < 1 squashes (wider, since `sx = 2 − squash`), > 1 stretches. Jump heights: tap 18,
hopSignal 14, Happy 22 then 10, Working 12, NeedsYou 7 + 5, Idle 9.

### 4.6 Tap (`ui/mascot/Mascot.kt:257-268`)

When `interactive`: on tap, call `LocalMascotHop` (default no-op), play `Feel.Rise` (quick-rise 0.55 +
click 0.7 after 10 ms; fallback `GESTURE_START`), jump 18 units, then play `Feel.Thud` (thud primitive
0.7, or click 1.0 where thud is unsupported; fallback `LONG_PRESS`) once the whole jump, including the
landing wobble spring, has finished
(`ui/glass/Haptics.kt:102, 109, 123, 125`). Hit area = the whole square canvas.

### 4.7 Still mode (`ui/mascot/Mascot.kt:173-187`)

Accent fully shown, eyes open (shut if Sleeping), look set to the mood's target at once; no clocks, no
blinking, no wander, no mood movement. A tap still jumps.

## 5. State

All local (`remember`): Animatables `hop`, `squash`, `eyeOpen`, `lookX`, `lookY`, `spin`, `accent`,
`faceMix`; `faceFrom`/`faceTo`; the clock cache (lines 99, 113-119, 145-147). Nothing is saved.

## 6. Backend

None (haptics only).

## 7. Edge cases

- Below 36 dp: no mouth, brows, lid lines, swirl, second catchlight (unless shine > 0.3). Below 24 dp: no accent (lines 255-256).
- Unknown type falls back to `flower` (line 100).
- A near-black custom colour flips the face ink to light (`ui/mascot/MascotFace.kt:109-114`).
- Pager pages out of sight pass `paused = true` so they cost no frames (`ui/onboarding/Onboarding.kt:127-128, 294-298`).
- Dark mode: no change; the mascot uses fixed colours. The contact shadow is black 16 % on any background.
- Accessibility label is English and hard-coded ("Artefact mascot, …"), not a string resource (line 276).

## 8. Screenshots

(filled in on the second pass)

## 9. Rust port notes

| Need | rust-glass | Status |
|---|---|---|
| Fill and stroke arbitrary SVG paths (arcs `A`, cubics `C`, quads `Q`), even-odd/non-zero | `Painter` has rects, rounded rects, lines, arcs, gradients, images, text, blur, glass (`paint.rs:523-743`) | MISSING: general path fill/stroke and an SVG path parser |
| Radial and linear gradients clipped to a path | `Painter::gradient` (`paint.rs:532`) for rects | MISSING for paths |
| Clip to path (eye oval ∩ lid polygon) | `Painter::add_mask` rounded-rect masks (`paint.rs:498`) | MISSING: path masks |
| Transforms (translate, non-uniform scale about a pivot, rotate) | none per draw | MISSING |
| Springs / tweens / FastOutSlowIn | `animation.rs:55`, `motion.rs:16, 319`, `Curve` | add FastOutSlowIn = cubic-bezier(0.4, 0, 0.2, 1) |
| Haptics Rise / Thud | `haptics.rs:14` | present |
| Tap detection | `widgets/press.rs` | present |

A practical route: tessellate the 18 body paths once (100-unit box) into triangle meshes, and draw
the face from circles, ovals, quadratic strokes and clip masks; or render the mascot with a small CPU
vector rasteriser into a texture per frame at its (small) size.
