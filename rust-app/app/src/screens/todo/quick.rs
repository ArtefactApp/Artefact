//! The Quick to-do panel (Kotlin `QuickTodo.kt`): from the launcher shortcut
//! or the Quick Settings tile, a dim over what was there and the list on a
//! sage card rising from the bottom: its name with Open in Artefact and
//! Close, a row of chips to switch list, the items, and a field that adds.
//! The floating, see-through window is the Android lane's; this draws the
//! panel in the app's own window. Open in Artefact turns it into the list.

use rust_glass::context::HostCommand;
use rust_glass::input::Key;
use rust_glass::prelude::*;

use crate::host;
use crate::kit::field::Field;
use crate::mock::{Data, ListId, Stamp, TodoItem};
use crate::shell::Nav;

#[derive(Default)]
pub struct Quick {
    list: Option<ListId>,
    draft: String,
    naming: bool,
    opened: f64,
}

/// The host command that ends the floating window.
pub const CLOSE: &str = "quick_todo_close";

fn close(ctx: &mut Context, data: &mut Data, nav: &mut Nav) {
    data.quick_todo = false;
    if nav.can_back() {
        nav.back();
    } else {
        ctx.host_commands.push(HostCommand::OpenUrl(format!("{}{CLOSE}", host::PREFIX)));
    }
    ctx.request_repaint();
}

pub fn show(q: &mut Quick, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data, shown: ListId) {
    if ctx.time - q.opened > 1.0 {
        *q = Quick::default();
        q.list = Some(shown);
    }
    q.opened = ctx.time;
    let mut list = q.list.filter(|l| data.todo(*l).is_some()).or_else(|| data.todos.first().map(|l| l.id));
    q.list = list;
    let making = q.naming || list.is_none();
    let dark = ctx.theme.dark;
    let rise = ctx.animate_bool(Id::new("quick todo rise"), true, Tuning::SMOOTH);
    let ink = if dark { Color::white(0.92) } else { Color::rgb(0.14, 0.2, 0.14) };

    let id = Id::new("quick todo");
    let layer = ctx.layer(id, Order::Bar);
    let screen = ctx.screen;
    {
        let mut p = ctx.painter(layer, Rect::EVERYTHING);
        p.fill(screen, 0.0, Color::black((if dark { 0.5 } else { 0.32 }) * rise));
    }
    // A tap on the dim closes it.
    let dim = ctx.interact(id.with("dim"), screen, Rect::EVERYTHING, layer, Sense::Click);
    let width = (area.width() - 20.0).min(480.0);
    let items_n = list.and_then(|l| data.todo(l)).map_or(0, |l| l.items.len());
    let height = (190.0 + 40.0 * items_n as f32).min(area.height() * 0.68).max(200.0);
    let slide = (1.0 - rise) * (height + 40.0);
    let card = Rect::from_min_size(
        vec2(area.center().x - width * 0.5, area.max.y - height - 10.0 + slide),
        vec2(width, height),
    );
    let (mut open_app, mut shut, mut pick, mut toggle, mut remove, mut add, mut new_list) =
        (false, false, None, None, None, None, None::<String>);
    let mut ui = Ui::new(ctx, layer, id, card);
    let sage = if dark { Color::rgb(0.18, 0.23, 0.18) } else { Color::rgb(0.86, 0.91, 0.84) };
    ui.interact(id.with("card"), card, Sense::Hover);
    ui.painter().fill(card, Corner::Radius(28.0), sage);
    let inner = card.shrink(16.0);
    ui.in_rect("content", inner, |ui| {
        ui.horizontal(|ui| {
            ui.spacing = 8.0;
            let title = if making {
                crate::i18n::tr("quick_todo_new_list").to_string()
            } else {
                list.and_then(|l| data.todo(l))
                    .map(|l| if l.title.trim().is_empty() { crate::i18n::tr("rs_untitled_list").to_string() } else { l.title.clone() })
                    .unwrap_or_default()
            };
            let size = ui.ctx.theme.body_size + 6.0;
            ui.styled_text(&title, TextStyle::new(size).weight(Weight::Bold), ink);
            ui.space(ui.available_width() - 2.0 * (ui.ctx.theme.control_height + 8.0));
            if !making && ui.add(Button::icon_only(Icon::Share)).clicked() {
                open_app = true;
            }
            if ui.add(Button::icon_only(Icon::Close)).clicked() {
                shut = true;
            }
        });
        ui.space(8.0);
        ui.horizontal(|ui| {
            ui.spacing = 8.0;
            for l in &data.todos {
                let name = if l.title.trim().is_empty() { crate::i18n::tr("rs_untitled_list") } else { l.title.as_str() };
                let mut b = Button::new(name);
                if Some(l.id) == list && !making {
                    b = b.prominent();
                }
                if ui.add(b).clicked() {
                    pick = Some(l.id);
                }
            }
            if ui.add(Button::new(crate::i18n::tr("quick_todo_new_list")).icon(Icon::Plus)).clicked() {
                q.naming = !q.naming;
            }
        });
        ui.space(8.0);
        if !making && let Some(l) = list.and_then(|l| data.todo(l)) {
            for (i, it) in l.items.iter().enumerate() {
                if it.text.trim().is_empty() {
                    continue;
                }
                ui.horizontal(|ui| {
                    let mut done = it.done;
                    if { let ring = ui.surface.text_color(); crate::kit::tick::check(ui, &mut done, ring) }.changed {
                        toggle = Some(i);
                    }
                    let size = ui.ctx.theme.body_size + 1.0;
                    ui.styled_text(&it.text, TextStyle::new(size), ink.fade(if it.done { 0.5 } else { 1.0 }));
                    if ui.add(Button::icon_only(Icon::Close)).clicked() {
                        remove = Some(i);
                    }
                });
            }
        }
        ui.space(6.0);
        let width = ui.available_width();
        let out = Field::new(id.with("add"), &mut q.draft)
            .hint(if making { crate::i18n::tr("notes_list_title_hint") } else { crate::i18n::tr("notes_add_item") })
            .style(TextStyle::new(ui.ctx.theme.body_size + 1.0))
            .ink(ink)
            .width(width)
            .show(ui);
        if out.enter && !q.draft.trim().is_empty() {
            let text = std::mem::take(&mut q.draft).trim().to_string();
            if making {
                new_list = Some(text);
            } else {
                add = Some(text);
            }
        }
    });
    drop(ui);

    if let Some(l) = pick {
        q.list = Some(l);
        q.naming = false;
        list = Some(l);
    }
    if let Some(name) = new_list {
        let l = data.new_todo();
        if let Some(t) = data.todo_mut(l) {
            t.title = name;
            t.items.clear();
        }
        q.list = Some(l);
        q.naming = false;
        list = Some(l);
    }
    if let Some(l) = list.and_then(|l| data.todo_mut(l)) {
        if let Some(i) = toggle.filter(|i| *i < l.items.len()) {
            let done = !l.items[i].done;
            super::archive::set_done(&mut l.items[i], done);
            l.updated = Stamp::now();
        }
        if let Some(i) = remove.filter(|i| *i < l.items.len()) {
            l.items.remove(i);
            l.updated = Stamp::now();
        }
        if let Some(text) = add {
            l.items.push(TodoItem { text, done: false, completed_at: None });
            l.updated = Stamp::now();
        }
    }
    if open_app {
        data.quick_todo = false;
        ctx.request_repaint();
    } else if shut || dim.clicked() || ctx.input.take_key(Key::Escape) {
        close(ctx, data, nav);
    }
}
