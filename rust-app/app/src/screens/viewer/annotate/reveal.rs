//! Keeping the box being typed clear of the keyboard: a port of Kotlin's
//! `revealScroll` (Reveal.kt).

/// The gap kept between a box being typed in and the bar above the keyboard.
pub const GAP: f32 = 10.0;

/// How far to scroll (further into the document) so a box ending `bottom`
/// below the top of the view clears the keyboard (`ime` high) and the bar
/// (`bar` high), `GAP` between them. The least that does it, never more than
/// `room` is left to scroll; zero when the box is already clear.
pub fn reveal_scroll(bottom: f32, view_h: f32, ime: f32, bar: f32, room: f32) -> f32 {
    if view_h <= 0.0 {
        return 0.0;
    }
    let clear = view_h - ime - bar - GAP;
    if clear <= 0.0 {
        return 0.0;
    }
    (bottom - clear).clamp(0.0, room.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_the_least_and_never_past_the_room() {
        // Clear space is 800 - 300 - 50 - 10 = 440.
        assert_eq!(reveal_scroll(400.0, 800.0, 300.0, 50.0, 1000.0), 0.0);
        assert_eq!(reveal_scroll(500.0, 800.0, 300.0, 50.0, 1000.0), 60.0);
        assert_eq!(reveal_scroll(500.0, 800.0, 300.0, 50.0, 20.0), 20.0);
        assert_eq!(reveal_scroll(500.0, 0.0, 300.0, 50.0, 20.0), 0.0);
        assert_eq!(reveal_scroll(500.0, 300.0, 300.0, 50.0, 20.0), 0.0);
    }
}
