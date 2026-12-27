//! Which items the + menu offers and in what order, and the sheet that
//! arranges them (Settings, Home): a switch for each item and a grip to drag
//! it by. The dock reads the choice every frame, so a change shows at once.
//!
//! Only what the user touched is kept: an item they never switched follows the
//! default, and one added to the menu later joins at its usual place, shown.

use std::collections::HashMap;

use rust_glass::context::Cursor;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::sheet;
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};

use super::dock::{Face, ITEMS, Item};
use crate::i18n::tt;
use crate::kit::glyphs;
use crate::kit::tool_icons::{self, ToolGlyph};
use crate::mock::{Data, SettingsPrefs};

/// Narrower windows than this are phones.
pub(super) const PHONE_WIDTH: f32 = 600.0;
/// What a phone leaves out of the menu until it is switched on.
const PHONE_OFF: [&str; 3] = ["folder", "photos_pdf", "combine"];

const OPEN: &str = "create menu editor open";
const ID: &str = "create menu editor";
const LIST: &str = "create menu list";
/// Height of a row, and its grip's width.
const ROW: f32 = 54.0;
const GRIP: f32 = 40.0;
/// How near an edge of the list a carried row starts to scroll it, and how fast.
const EDGE: f32 = 48.0;
const SCROLL: f32 = 420.0;

/// Every item, in the user's order.
pub(super) fn ordered(prefs: &SettingsPrefs) -> Vec<&'static Item> {
    let mut out: Vec<&'static Item> = Vec::with_capacity(ITEMS.len());
    for key in &prefs.create_order {
        if let Some(item) = ITEMS.iter().find(|i| i.key == key)
            && !out.iter().any(|o| o.key == item.key)
        {
            out.push(item);
        }
    }
    // What the kept order does not name goes after its usual neighbour.
    for (i, item) in ITEMS.iter().enumerate() {
        if !out.iter().any(|o| o.key == item.key) {
            let at = ITEMS[..i]
                .iter()
                .rev()
                .find_map(|before| out.iter().position(|o| o.key == before.key))
                .map_or(0, |p| p + 1);
            out.insert(at, item);
        }
    }
    out
}

/// The item's switch, on a screen `width` points wide.
fn switched_on(prefs: &SettingsPrefs, item: &Item, width: f32) -> bool {
    let default = !(width < PHONE_WIDTH && PHONE_OFF.contains(&item.key));
    prefs.create_switched.get(item.key).copied().unwrap_or(default)
}

/// Its category is not hidden from Home.
fn in_use(data: &Data, item: &Item) -> bool {
    item.needs.is_none_or(|c| !data.hidden_categories.contains(&c))
}

/// What the + fans out, top to bottom.
pub(super) fn offered(data: &Data, width: f32) -> Vec<&'static Item> {
    ordered(&data.prefs)
        .into_iter()
        .filter(|i| switched_on(&data.prefs, i, width) && in_use(data, i))
        .collect()
}

/// Opens the sheet; [`overlay`] draws it.
pub fn request(ctx: &mut Context) {
    ctx.set(Id::new(OPEN), true);
}

#[derive(Clone, Default)]
struct Work {
    ys: HashMap<&'static str, Spring>,
    /// The carried row: its item, where the finger holds it, its top.
    drag: Option<(&'static str, f32, f32)>,
}

/// Draws the sheet while it is open or leaving.
pub fn overlay(ctx: &mut Context, data: &mut Data) {
    let mut open: bool = ctx.get(Id::new(OPEN));
    let id = Id::new(ID);
    let mut work: Work = ctx.get(id.with("work"));
    if !open {
        work.drag = None;
    }
    let width = 440.0;
    let height = (ROW * ITEMS.len() as f32 + 160.0).min(ctx.screen.height() * 0.92);
    sheet(ctx, id, &mut open, width, height, |ui| {
        let ink = ui.surface.text_color();
        let soft = ui.surface.secondary_color();
        let head = ui.allocate(vec2(ui.available_width(), 40.0));
        let title = ui.layout_text("+ menu", &TextStyle::new(20.0).weight(Weight::Bold));
        ui.painter().text(vec2(head.min.x + 4.0, head.center().y - title.size.y * 0.5), &title, ink);
        let reset = Rect::from_min_size(vec2(head.max.x - 92.0, head.min.y), vec2(92.0, head.height()));
        let changed = !data.prefs.create_order.is_empty() || !data.prefs.create_switched.is_empty();
        let pressed = ui.in_rect("create menu reset", reset, |ui| {
            ui.add_enabled(changed, |ui| ui.add(Button::new("Reset").small().width(92.0))).clicked()
        });
        if pressed {
            data.prefs.create_order.clear();
            data.prefs.create_switched.clear();
            ui.ctx.haptic(Feel::Confirm);
        }

        // The hint; with nothing on the menu it says so. One leaves before
        // the other arrives.
        let none = offered(data, ui.ctx.screen.width()).is_empty();
        let k = ui.ctx.animate_bool(id.with("none"), none, Tuning::SNAP).clamp(0.0, 1.0);
        let line = ui.allocate(vec2(ui.available_width(), 40.0));
        let hints = [
            ("Switch items on or off. Drag the dots to reorder.", 1.0 - 2.0 * k),
            ("Nothing is on the menu, so + opens this list. Switch an item on.", 2.0 * k - 1.0),
        ];
        for (words, alpha) in hints {
            if alpha > 0.01 {
                let text = ui.layout_text(words, &TextStyle::new(13.0).wrap(line.width() - 8.0));
                ui.painter().text(vec2(line.min.x + 4.0, line.min.y + 4.0), &text, soft.fade(alpha.min(1.0)));
            }
        }

        let room = (ui.max_rect.max.y - ui.next_pos().y).max(ROW * 2.0);
        ScrollArea::new().id(LIST).height(room).hide_bars().fade(12.0, 16.0).show(ui, |ui| {
            let view =
                Rect::from_min_size(vec2(ui.next_pos().x, line.max.y), vec2(ui.available_width(), room));
            rows(ui, data, &mut work, view);
        });
        // Near an edge the list scrolls under a carried row.
        if work.drag.is_some()
            && let Some(p) = ui.ctx.input.pointer
        {
            let push = |near: f32| ((EDGE - near) / EDGE).clamp(0.0, 1.0) * SCROLL;
            let top = ui.next_pos().y - room;
            let dy = push(top + room - p.y) - push(p.y - top);
            if dy != 0.0 {
                let mut at = scroll_offset(ui, LIST);
                let most = (ROW * ITEMS.len() as f32 - room).max(0.0);
                at.y = (at.y + dy * ui.ctx.dt).clamp(0.0, most);
                set_scroll_offset(ui, LIST, at);
                ui.ctx.request_repaint();
            }
        }
    });
    ctx.set(id.with("work"), work);
    ctx.set(Id::new(OPEN), open);
}

/// The rows, each on a spring so the others make room for the carried one.
/// Only the grip carries; a finger elsewhere scrolls.
fn rows(ui: &mut Ui, data: &mut Data, work: &mut Work, view: Rect) {
    let items = ordered(&data.prefs);
    let width = ui.available_width();
    let total = ROW * items.len() as f32;
    let area = ui.allocate(vec2(width, total));
    let (dt, pointer) = (ui.ctx.dt, ui.ctx.input.pointer);
    let tuning = ui.ctx.tuning(Tuning::new(0.30, 0.86));
    let screen_w = ui.ctx.screen.width();
    let mut moving = false;
    let carried = work.drag.map(|d| d.0);
    let mut picked = None;
    let mut released = false;
    // The carried row is drawn last, above the others.
    let draw = items
        .iter()
        .enumerate()
        .filter(|(_, i)| Some(i.key) != carried)
        .chain(items.iter().enumerate().filter(|(_, i)| Some(i.key) == carried));
    for (n, item) in draw {
        let slot = n as f32 * ROW;
        let spring = work.ys.entry(item.key).or_insert_with(|| Spring::new(slot));
        match work.drag {
            Some(d) if d.0 == item.key => spring.set(d.2),
            _ => moving |= spring.step(slot, tuning, dt),
        }
        let rect = Rect::from_min_size(area.min + vec2(0.0, spring.value), vec2(width, ROW));
        let lift = ui
            .ctx
            .animate_bool(
                ui.make_id(("create menu lift", item.key)),
                carried == Some(item.key),
                Tuning::new(0.22, 0.74),
            )
            .clamp(0.0, 1.0);
        if lift > 0.002 && lift < 0.998 {
            moving = true;
        }
        let (mut ink, mut soft, faint) =
            (ui.surface.text_color(), ui.surface.secondary_color(), ui.surface.tertiary_color());
        if lift > 0.002 {
            let plate = rect.expand2(vec2(6.0 * lift, 2.0 * lift));
            let mut g = Glass::new(plate, Corner::Radius(20.0), ui.ctx.theme.regular).presence(lift);
            let a = ui.ctx.prepare_glass(ui.make_id(("create menu plate", item.key)), &mut g, true);
            ui.painter().glass(&g);
            if lift > 0.35 {
                (ink, soft) = (a.surface().text_color(), a.surface().secondary_color());
            }
        }

        let cy = rect.center().y;
        tool_icons::draw(ui, vec2(rect.min.x + GRIP * 0.5, cy), 20.0, ToolGlyph::Grip, faint);
        let grip = Rect::from_min_size(rect.min, vec2(GRIP, ROW));
        let r = ui.interact(ui.make_id(("create menu grip", item.key)), grip, Sense::Drag);
        if r.hovered && carried.is_none() {
            ui.ctx.cursor = Cursor::Grab;
        }
        if let Some(node) = ui.access(r.id, rust_glass::accessibility::Role::Button, grip) {
            node.label(format!("Reorder {}", tt(item.label)));
        }
        if r.pressed && carried.is_none() {
            picked = pointer.map(|p| (item.key, p.y - rect.min.y));
        }
        if carried == Some(item.key) {
            if let (true, Some(p), Some(d)) = (r.held, pointer, work.drag.as_mut()) {
                // Kept inside what is on show, so the row never leaves the list.
                let y = p.y.clamp(view.min.y, view.max.y) - d.1 - area.min.y;
                d.2 = y.clamp(0.0, total - ROW);
            } else if !r.held {
                released = true;
            }
        }

        let on = switched_on(&data.prefs, item, screen_w);
        let used = in_use(data, item);
        let seen = ui.ctx.animate_bool(ui.make_id(("create menu on", item.key)), on && used, Tuning::SNAP);
        let dim = 0.45 + 0.55 * seen.clamp(0.0, 1.0);
        let disc = vec2(rect.min.x + GRIP + 18.0, cy);
        ui.painter().fill(
            Rect::from_center_size(disc, Vec2::splat(36.0)),
            Corner::Capsule,
            item.color.fade(dim),
        );
        match item.face {
            Face::Icon(icon) => ui.painter().icon(disc, 18.0, icon, Color::WHITE),
            Face::Glyph(glyph) => glyphs::draw(ui, disc, 18.0, glyph, Color::WHITE),
        }
        let text_x = disc.x + 30.0;
        let text_w = (rect.max.x - text_x - 72.0).max(40.0);
        let name = ui.layout_text(tt(item.label), &TextStyle::new(ui.ctx.theme.body_size).truncate(text_w));
        let note = (!used).then(|| {
            let style = TextStyle::new(ui.ctx.theme.caption_size).truncate(text_w);
            ui.layout_text("Its category is hidden", &style)
        });
        let h = name.size.y + note.as_ref().map_or(0.0, |n| n.size.y);
        ui.painter().text(vec2(text_x, cy - h * 0.5), &name, if on && used { ink } else { soft });
        if let Some(note) = &note {
            ui.painter().text(vec2(text_x, cy - h * 0.5 + name.size.y), note, soft);
        }

        let at = Rect::from_min_size(vec2(rect.max.x - 62.0, cy - 15.5), vec2(60.0, 31.0));
        let mut value = on;
        let from = ui.ctx.access_nodes().len();
        if ui
            .in_rect(("create menu switch", item.key), at, |ui| {
                ui.add(Toggle::new(&mut value).tint(Color::TEAL))
            })
            .changed
        {
            data.prefs.create_switched.insert(item.key.to_string(), value);
        }
        ui.ctx.access_label_since(from, tt(item.label));
    }

    if let Some((key, grab)) = picked {
        let y = work.ys.get(key).map_or(0.0, |s| s.value);
        work.drag = Some((key, grab, y));
        ui.ctx.haptic(Feel::Press);
        moving = true;
    }
    if released {
        work.drag = None;
        ui.ctx.haptic(Feel::Confirm);
        moving = true;
    }
    // The carried row takes the place its middle is over.
    if let Some((key, _, y)) = work.drag {
        let target = (((y + ROW * 0.5) / ROW).floor().max(0.0) as usize).min(items.len() - 1);
        let mut keys: Vec<&str> = items.iter().map(|i| i.key).collect();
        if let Some(from) = keys.iter().position(|k| *k == key)
            && from != target
        {
            let k = keys.remove(from);
            keys.insert(target, k);
            data.prefs.create_order = keys.into_iter().map(String::from).collect();
            ui.ctx.haptic(Feel::Tick);
        }
        moving = true;
    }
    if moving {
        ui.ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::tr;
    use crate::shell::Route;
    use crate::soft::Soft;

    fn keys(items: &[&Item]) -> Vec<&'static str> {
        items.iter().map(|i| i.key).collect()
    }

    #[test]
    fn the_order_is_kept_and_new_items_join_shown() {
        let mut prefs = SettingsPrefs::default();
        assert_eq!(keys(&ordered(&prefs)), keys(&ITEMS.iter().collect::<Vec<_>>()));
        // An order from before "todo" and "my_qr" were on the menu, with a
        // name that no longer exists.
        prefs.create_order =
            ["combine", "note", "gone", "mindmap", "folder", "qr_scan", "scan", "open", "photos_pdf"]
                .map(String::from)
                .to_vec();
        let got = keys(&ordered(&prefs));
        assert_eq!(got[..4], ["combine", "note", "todo", "mindmap"]);
        assert_eq!(got.len(), ITEMS.len());
        assert_eq!(
            got.iter().position(|k| *k == "my_qr"),
            got.iter().position(|k| *k == "qr_scan").map(|p| p + 1)
        );
    }

    #[test]
    fn switches_and_order_survive_a_save() {
        let mut prefs = SettingsPrefs::default();
        prefs.create_order = vec!["open".into()];
        prefs.create_switched.insert("note".into(), false);
        let text = serde_json::to_string(&prefs).unwrap();
        assert_eq!(serde_json::from_str::<SettingsPrefs>(&text).unwrap(), prefs);
        let old: SettingsPrefs = serde_json::from_str("{}").unwrap();
        assert!(old.create_order.is_empty() && old.create_switched.is_empty());
    }

    #[test]
    fn a_phone_starts_without_three_and_can_switch_them_on() {
        let mut data = Data::new();
        assert_eq!(offered(&data, 412.0).len(), 7);
        assert_eq!(offered(&data, 700.0).len(), 10);
        data.prefs.create_switched.insert("folder".into(), true);
        data.prefs.create_switched.insert("note".into(), false);
        let got = keys(&offered(&data, 412.0));
        assert!(got.contains(&"folder") && !got.contains(&"note"), "{got:?}");
    }

    #[test]
    fn with_everything_off_the_plus_opens_the_list() {
        let mut s = Soft::open(Route::Home);
        s.app.data.onboarded = true;
        for item in &ITEMS {
            s.app.data.prefs.create_switched.insert(item.key.into(), false);
        }
        s.wait(30);
        let plus =
            s.ctx.access_nodes().iter().find(|n| n.label == tr("common_create")).unwrap().rect.center();
        s.click(plus);
        s.wait(90);
        assert!(!s.app.screens.home.dock.is_open());
        assert!(s.ctx.get::<bool>(Id::new(OPEN)));
        // Switching one on there puts it on the menu.
        let switch =
            s.ctx.access_nodes().iter().find(|n| n.label == tr("create_note")).unwrap().rect.center();
        s.click(switch);
        s.wait(30);
        assert_eq!(keys(&offered(&s.app.data, 412.0)), ["note"]);
    }

    #[test]
    fn the_grip_carries_an_item_up() {
        let mut s = Soft::open(Route::Home);
        s.app.data.onboarded = true;
        s.wait(30);
        request(&mut s.ctx);
        s.wait(120);
        let grip = |s: &Soft, name: &str| {
            let label = format!("Reorder {name}");
            s.ctx.access_nodes().iter().find(|n| n.label == label).unwrap().rect.center()
        };
        let from = grip(&s, tr("create_list"));
        let to = grip(&s, tr("create_note")) - vec2(0.0, 10.0);
        s.press(from);
        s.wait(3);
        s.drag(from, to, 16);
        s.release();
        s.wait(60);
        assert_eq!(keys(&ordered(&s.app.data.prefs))[..2], ["todo", "note"]);
    }
}
