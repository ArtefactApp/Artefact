//! A protected PDF asks for its password before any tool works on it, as
//! opening it would in the Kotlin app.

use rust_glass::prelude::*;

use super::common::{Card, file_card};
use super::frame::{self, Action, Foot, Title};
use super::password;
use crate::kit::text;
use crate::mock::{Data, DocId};
use crate::shell::Nav;

#[derive(Default)]
pub struct State {
    password: String,
    visible: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    state: &mut State,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
    doc: DocId,
    title: &str,
    card: &Card,
    wrong: bool,
) {
    let action = Action { label: crate::i18n::tr("common_open"), enabled: !state.password.is_empty(), foot: Foot::Right };
    let State { password: pw, visible } = &mut *state;
    let out = frame::show(
        ctx,
        area,
        "tool unlock",
        Title::Large(title),
        action,
        |_| {},
        |ui, _| {
            ui.space(6.0);
            file_card(ui, card);
            ui.space(8.0);
            text::intro(ui, crate::i18n::tr("rs_unlock_hint"));
            if password::show(ui, "open password", pw, crate::i18n::tr("common_password"), *visible, wrong) {
                *visible = !*visible;
            }
            if wrong {
                let style = TextStyle::new(ui.ctx.theme.caption_size);
                ui.padded(vec2(10.0, 0.0), |ui| ui.styled_text("That password didn\u{2019}t work.", style, Color::RED));
            }
        },
    );
    if out.back {
        nav.back();
    }
    if out.action {
        data.backend.unlock(doc, &state.password);
        ctx.request_repaint();
    }
}
