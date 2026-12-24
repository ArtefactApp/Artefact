//! Scrolling a box that is being typed in above the keyboard (Kotlin
//! `Reveal.kt`): the page moves the least that clears the keyboard and the
//! tool bar, and never past what is left to scroll.

/// The gap kept between a box being typed in and the tool bar above it.
pub const REVEAL_GAP: f32 = 10.0;

/// How far to scroll (screen points, further into the document) so that a
/// box ending at `bottom` clears the keyboard (`ime` high) and the tool bar
/// (`bar` high), keeping [`REVEAL_GAP`] between them. `room` is how far the
/// document can still scroll. Zero when the box is already clear.
pub fn reveal_scroll(bottom: f32, view_h: f32, ime: f32, bar: f32, room: f32) -> f32 {
    if view_h <= 0.0 {
        return 0.0;
    }
    let clear = view_h - ime - bar - REVEAL_GAP;
    if clear <= 0.0 {
        return 0.0;
    }
    (bottom - clear).clamp(0.0, room.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_that_is_clear_stays() {
        assert_eq!(reveal_scroll(300.0, 800.0, 300.0, 60.0, 1000.0), 0.0);
    }

    #[test]
    fn a_box_under_the_keyboard_moves_the_least() {
        // clear = 800 - 300 - 60 - 10 = 430
        assert_eq!(reveal_scroll(500.0, 800.0, 300.0, 60.0, 1000.0), 70.0);
    }

    #[test]
    fn it_never_scrolls_past_the_end() {
        assert_eq!(reveal_scroll(700.0, 800.0, 300.0, 60.0, 40.0), 40.0);
        assert_eq!(reveal_scroll(700.0, 800.0, 300.0, 60.0, -5.0), 0.0);
    }

    #[test]
    fn nothing_to_do_without_a_view() {
        assert_eq!(reveal_scroll(700.0, 0.0, 300.0, 60.0, 100.0), 0.0);
        assert_eq!(reveal_scroll(700.0, 300.0, 300.0, 60.0, 100.0), 0.0);
    }
}
