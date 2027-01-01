//! The dialogs of Settings: a name asked for, and the "Leaving Artefact"
//! alert before a web page opens. Both are rust-glass's own: `modal` with a
//! text field, and `alert`.

use crate::i18n::tr;
use rust_glass::context::HostCommand;
use rust_glass::prelude::*;

use crate::kit::rows;

/// What the person did with a dialog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Cancel,
    Confirm,
}

/// A dialog that asks for one line of text: an icon, a title, the field and
/// two buttons. Call it every frame; `open` decides whether it shows.
#[allow(clippy::too_many_arguments)]
pub fn ask(
    ctx: &mut Context,
    id: &'static str,
    open: &mut bool,
    icon: Icon,
    tint: Color,
    title: &str,
    hint: &str,
    confirm: &str,
    text: &mut String,
) -> Option<Answer> {
    let mut answer = None;
    modal(ctx, Id::new(id), open, 320.0, |ui| {
        ui.spacing = 12.0;
        ui.align = Align::Center;
        let tile = ui.allocate(Vec2::splat(rows::TILE + 8.0));
        rows::icon_tile(ui, tile.center(), icon, tint);
        let style = TextStyle::new(17.0).weight(Weight::Semibold).align(rust_glass::text::TextAlign::Center);
        let ink = ui.surface.text_color();
        ui.styled_text(title, style, ink);
        ui.align = Align::Start;
        let width = ui.available_width();
        ui.add(TextEdit::new(text).hint(hint).width(width));
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new(tr("common_cancel")).width(each)).clicked() {
                answer = Some(Answer::Cancel);
            }
            if ui.add(Button::new(confirm).prominent().width(each)).clicked() {
                answer = Some(Answer::Confirm);
            }
        });
    });
    if answer.is_some() {
        *open = false;
    }
    answer
}

/// "Leaving Artefact": the alert before a web page opens. Continue opens
/// `url` in the browser.
pub fn leaving(ctx: &mut Context, open: &mut bool, url: &str) {
    let buttons = [tr("common_cancel"), tr("home_continue")];
    let message = tr("home_leaving_body");
    let id = Id::new("settings leaving alert");
    if alert(ctx, id, open, tr("home_leaving_title"), message, &buttons) == Some(1) {
        ctx.host_commands.push(HostCommand::OpenUrl(url.into()));
    }
}
