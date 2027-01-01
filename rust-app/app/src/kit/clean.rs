//! The Clean appearance (the Kotlin app's `ClearAppearance.CLEAN`): every
//! glass of the theme painted as solid paper, as its `solidGlass` does, so
//! the library's buttons, menus, sheets, dialogs and bars are solid too.
//!
//! The theme's glass is also what the user's settings are saved from, so the
//! solid one is worn while a frame is drawn only: [`Clean::take_off`] gives
//! the user's theme back before the next frame reads it.

use rust_glass::prelude::*;

use super::tone;

/// The key of the flag painting code reads: is the app in Clean?
const FLAG: &str = "artefact clean look";

/// Whether this frame is drawn in the Clean appearance.
pub fn on(ctx: &mut Context) -> bool {
    ctx.get::<bool>(Id::new(FLAG))
}

/// Says whether this frame is drawn in Clean.
pub fn set(ctx: &mut Context, clean: bool) {
    ctx.set(Id::new(FLAG), clean);
}

/// A solid panel of `color`: no blur, bend, rim or shadow.
pub fn solid(color: Color) -> Material {
    Material { tint: Some(color), tint_follow: 0.0, ..Material::blur(0.0) }
}

/// The part of the theme Clean changes.
#[derive(Clone, Copy, PartialEq)]
struct Worn {
    glasses: [Material; 5],
    adaptive: bool,
    reduce_transparency: bool,
}

impl Worn {
    fn of(t: &Theme) -> Self {
        Self {
            glasses: [t.regular, t.card, t.thick, t.menu, t.clear],
            adaptive: t.adaptive,
            reduce_transparency: t.reduce_transparency,
        }
    }

    fn put(self, t: &mut Theme) {
        [t.regular, t.card, t.thick, t.menu, t.clear] = self.glasses;
        t.adaptive = self.adaptive;
        t.reduce_transparency = self.reduce_transparency;
    }
}

/// The user's own theme, put aside while the solid one is worn.
#[derive(Default)]
pub struct Clean {
    /// What the user chose, and what was painted over it.
    was: Option<(Worn, Worn)>,
}

impl Clean {
    /// Gives the theme back what the user chose. A value changed since
    /// [`Clean::put_on`] (a setting was tapped) stays as changed.
    pub fn take_off(&mut self, theme: &mut Theme) {
        let Some((user, painted)) = self.was.take() else {
            return;
        };
        let mut now = Worn::of(theme);
        for i in 0..now.glasses.len() {
            if now.glasses[i] == painted.glasses[i] {
                now.glasses[i] = user.glasses[i];
            }
        }
        if now.adaptive == painted.adaptive {
            now.adaptive = user.adaptive;
        }
        if now.reduce_transparency == painted.reduce_transparency {
            now.reduce_transparency = user.reduce_transparency;
        }
        now.put(theme);
    }

    /// Paints the theme's glass as solid paper for the frame to come.
    pub fn put_on(&mut self, theme: &mut Theme) {
        let user = Worn::of(theme);
        let painted = Worn {
            glasses: [solid(tone::paper(theme.dark)); 5],
            // Ink follows the theme, not what is behind a solid panel.
            adaptive: false,
            reduce_transparency: true,
        };
        painted.put(theme);
        self.was = Some((user, painted));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_glass_comes_back_and_a_change_stays() {
        let mut theme = Theme::default();
        let user = theme.clone();
        let mut clean = Clean::default();
        clean.put_on(&mut theme);
        assert_eq!(theme.card, solid(tone::paper(theme.dark)));
        assert!(!theme.adaptive && theme.reduce_transparency);
        clean.take_off(&mut theme);
        assert_eq!(theme.card, user.card);
        assert_eq!((theme.adaptive, theme.reduce_transparency), (user.adaptive, user.reduce_transparency));
        clean.put_on(&mut theme);
        theme.reduce_transparency = false;
        theme.regular.blur = 9.0;
        clean.take_off(&mut theme);
        assert!(!theme.reduce_transparency);
        assert_eq!(theme.regular.blur, 9.0);
        assert_eq!(theme.menu, user.menu);
    }
}
