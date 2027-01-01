//! App lock (Kotlin `AppLock`, `ClearApp.kt`): with the switch on, the app
//! asks for the fingerprint, face or phone PIN when it opens, and a cover
//! hides everything until the answer is yes. Java answers through
//! `host::take_auth`; with no screen lock on the phone it answers yes at once.
//! Desktops have nothing to ask, so they never lock.

use rust_glass::context::{Id, Order, Sense};
use rust_glass::prelude::*;

use crate::i18n::tr;
use crate::mock::Data;

#[derive(Clone, Copy, Default)]
struct Lock {
    /// The question was put this run.
    asked: bool,
    /// The cover is up.
    locked: bool,
    /// The question is out and the answer not in.
    waiting: bool,
}

#[cfg(target_os = "android")]
pub(crate) fn locked(ctx: &mut Context) -> bool {
    ctx.get::<Lock>(Id::new("artefact app lock")).locked
}

/// Call every frame after the screens. Puts the cover over the app while locked.
pub fn cover(ctx: &mut Context, data: &Data) {
    let id = Id::new("artefact app lock");
    let mut s: Lock = ctx.get(id);
    if !s.asked && data.prefs.app_lock && crate::host::ANDROID {
        s.asked = true;
        s.locked = true;
    }
    if s.locked && !s.waiting && crate::host::authenticate(ctx, tr("lock_unlock_title")) {
        s.waiting = true;
    } else if s.locked && !s.waiting {
        s.locked = false;
    }
    if s.waiting
        && let Some(passed) = crate::host::take_auth()
    {
        s.waiting = false;
        s.locked = !passed;
        ctx.request_repaint();
    }
    if s.locked {
        draw(ctx, id, &mut s);
    }
    ctx.set(id, s);
}

fn draw(ctx: &mut Context, id: Id, s: &mut Lock) {
    let screen = ctx.screen;
    let layer = ctx.layer(id, Order::Modal);
    ctx.interact(id.with("block"), screen, Rect::EVERYTHING, layer, Sense::Click);
    let dark = ctx.theme.dark;
    let bg = if dark { Color::gray(0.07) } else { Color::gray(0.96) };
    let ink = if dark { Color::gray(0.95) } else { Color::gray(0.1) };
    let mut p = ctx.painter(layer, screen.expand(64.0));
    p.fill(screen.expand(64.0), 0.0, bg);
    let mid = ctx.usable_area().center();
    let mut ui = Ui::new(ctx, layer, id, Rect::from_center_size(mid, vec2(280.0, 220.0)));
    ui.align = Align::Center;
    ui.spacing = 16.0;
    let icon = ui.allocate(vec2(ui.available_width(), 56.0));
    ui.painter().icon(icon.center(), 44.0, Icon::Eye, ink.fade(0.8));
    ui.styled_text(tr("lock_locked"), TextStyle::new(20.0).weight(Weight::Semibold).align(TextAlign::Center), ink);
    if ui.add(Button::new(tr("lock_unlock")).prominent().width(200.0)).clicked {
        s.waiting = false;
    }
}
