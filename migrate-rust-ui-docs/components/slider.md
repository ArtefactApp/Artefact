# Glass slider

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`. The thumb is shared with the
toggle and described in `toggle.md`.

## API

`GlassSlider(value, onChange, modifier = Modifier, range = 0f..1f, accent = Candy.Sky)`
(`ui/glass/Controls.kt:170-178`).

| Param | Default | Meaning |
|---|---|---|
| `value` | required | Current value (clamped to `range` for display) |
| `onChange(Float)` | required | Called continuously while dragging and once on tap |
| `modifier` | Modifier | The slider always fills max width (`Controls.kt:182`) |
| `range` | 0..1 | Value range |
| `accent` | `Candy.Sky` `#0A84FF` | Fill colour |

No steps, no disabled state, no value label.

## Anatomy (`Controls.kt:179-239`)

`BoxWithConstraints(fillMaxWidth, CenterStart)`; `W` = max width px.

| Part | Size | Look | Source |
|---|---|---|---|
| Track | full width × 6 dp, capsule | dark `#787880` α0.36; light `#787878` α0.20 | `Controls.kt:180`, `210-221` |
| Fill | `W × progress` × 6 dp, capsule, from start | `accent` | `Controls.kt:222-227` |
| Track + fill recording | both drawn inside one box recorded as `trackLayer` for the thumb's lens | | `Controls.kt:209` |
| Thumb | 40 × 24 dp | `thumb(drag, trackLayer, lensHeight 10, lensAmount 14, trackScale 1)` | `Controls.kt:229-238` |
| Thumb x | | `(−thumbW/2 + W × progress).coerceIn(−thumbW/4, W − thumbW × 3/4)`, negated in RTL | `Controls.kt:231-233` |

So the thumb's centre sits on the value, but it may overhang each end by at most a quarter of its width.

## Physics

`DampedDragAnimation(scope, value, range, threshold 0.001, initialScale 1, pressedScale 1.5)`
(`Controls.kt:189-203`), rebuilt if direction, width or range change.

- Drag on the thumb: `delta = (range span) × dx / W`; new value = `targetValue ± delta` (RTL inverts), clamped;
  `updateValue(next)` and `onChange(next)` on every move (`Controls.kt:194-201`).
- Tap on the track: value at the tap point (`start + span × x/W`, RTL from the end), `animateToValue`
  (thumb lifts into glass, glides, drops) and `onChange(target)` (`Controls.kt:212-219`).
- While not dragging, an external `value` change more than 0.001 from the target moves the thumb
  (`updateValue`) (`Controls.kt:206-208`).
- Liquid stretch: `rememberLiquidStretchState(0.4, 0.85, 1.2)` fed `progress × W` (`Controls.kt:204-205`,
  `235`).
- The thumb grows 1.5× while pressed and becomes a clear lens (see `toggle.md`).

## States

| State | Look |
|---|---|
| Rest | grey track, accent fill to the value, opaque white capsule thumb |
| Dragging / pressed | thumb 1.5×, clear prismatic lens magnifying the track and fill, inner shadow, ambient rim, velocity squash/stretch |

## Haptics

None (no haptic calls in `GlassSlider`).

## Accessibility

No semantics are set on the slider (no progress range info, no label) — grep of `Controls.kt:170-240` shows
no `semantics` block. Unclear whether a parent row supplies one; the Settings `SliderRow` wraps it
(`ui/desk/GlassMotionSettings.kt:367-379`).

## Where used

`ui/desk/GlassMotionSettings.kt` (all glass and motion tuning rows), `ui/viewer/Edit.kt`, `ui/viewer/Tools.kt`.

## Rust port notes

rust-glass `widgets/slider.rs` (`Slider`, stepper, drag value) with `widgets/thumb.rs`. Check: 6 dp track,
fill from start, 40×24 thumb overhanging up to ¼ width, lens 10/14 dp, pressed scale 1.5, tap animates to
point, continuous `onChange`, track/fill colours. Add accessibility (value range) that the Kotlin app lacks.
