//! The to-do list editor: a title, the date it was last edited, a row for each
//! thing to do with a tick, and "Add an item". Enter in a row makes a new row
//! below it, Backspace in an empty row removes it, "Clear ticked items" in
//! the toolbar moves what is done into a collapsible archive (with Undo). Back and a More menu (Pin, Share, Delete)
//! sit above, the toolbar floats over the keyboard.
//!
//! Every edit goes straight into `mock::Data`, so the desk card follows. A
//! list that is left empty is thrown away when the page closes.

mod archive;
mod quick;
#[cfg(test)]
mod captures;

use std::collections::{HashMap, HashSet};

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::press::flat_press;

use crate::kit::editor::{self, Picture};
use crate::kit::field::Field;
use crate::kit::glyphs::Glyph;
use crate::kit::text::shaded_text;
use crate::mock::{Data, ListId, NoteId, Photo, PhotoId, Stamp, TodoItem, TodoList};
use crate::shell::{Nav, Route};

/// Which field takes the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Title,
    Item(usize),
}

#[derive(Default)]
pub struct State {
    quick: quick::Quick,
    /// The list the screen showed last, to start afresh for another one.
    opened: Option<ListId>,
    /// A field that takes the focus in the next frame, and whether the caret
    /// goes to the end of its text.
    focus: Option<(Target, bool)>,
    /// A key for each row of each list, so a row keeps its state when the
    /// rows around it come and go.
    keys: HashMap<ListId, Vec<u32>>,
    next_key: u32,
    /// The list as it was drawn last: it is drawn again while its page leaves
    /// after the list was deleted.
    shadow: Option<TodoList>,
    /// The height of the keyboard in the last frame.
    keyboard: f32,
    /// The lists whose archive is open.
    expanded: HashSet<ListId>,
    /// The last clear, while its Undo can be taken.
    cleared: Option<(ListId, archive::Cleared)>,
}

impl State {
    fn fresh(&mut self) -> u32 {
        self.next_key += 1;
        self.next_key
    }
}

/// What a tap asked for that needs more than the list itself.
enum Act {
    Back,
    AddPhoto,
    Delete,
    Share(String),
    OpenPhoto(PhotoId),
}

/// A change of the rows, made after they are drawn.
#[derive(Clone, Copy, Debug)]
enum Rows {
    /// A new row below row `i`.
    After(usize),
    /// Row `i` goes.
    Remove(usize),
}

fn empty_item() -> TodoItem {
    TodoItem { text: String::new(), done: false, completed_at: None }
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::Todo(id) = nav.current() else { return };
    if state.opened != Some(id) {
        state.opened = Some(id);
        state.shadow = None;
        state.keyboard = 0.0;
        // A new list has one empty row, and its title takes the keyboard.
        if let Some(l) = data.todo_mut(id)
            && l.items.is_empty()
        {
            l.items.push(empty_item());
        }
        let empty =
            data.todo(id).is_some_and(|l| l.title.is_empty() && l.items.iter().all(|i| i.text.is_empty()));
        state.focus = empty.then_some((Target::Title, false));
    }
    let title_id = Id::new(("list title", id));

    // The toast's Undo: what was cleared comes back.
    if ctx.toast_taken(UNDO)
        && let Some((list, cleared)) = state.cleared.take()
        && let Some(l) = data.todo_mut(list)
    {
        archive::undo(l, cleared);
        l.updated = Stamp::now();
        state.keys.remove(&list);
    }

    let pics: Vec<(PhotoId, crate::screens::photo_editor::thumb::Thumb)> = data
        .todo(id)
        .map(|l| {
            l.pictures
                .iter()
                .filter_map(|p| data.photo(*p))
                .map(|p| (p.id, crate::screens::photo_editor::thumb::Thumb::of(data, p)))
                .collect()
        })
        .unwrap_or_default();
    let seeds: Vec<_> = pics.iter().map(|p| p.1).collect();

    let live = data.todo(id).is_some();
    let mut ghost = if live { None } else { state.shadow.clone() };
    let Some(list) = data.todos.iter_mut().find(|l| l.id == id).or(ghost.as_mut()) else {
        // A list that is gone closes its page.
        if nav.can_back() {
            nav.back();
        }
        return;
    };

    // One key per row.
    let n = list.items.len();
    let mut keys = state.keys.remove(&id).unwrap_or_default();
    while keys.len() < n {
        keys.push(state.fresh());
    }
    keys.truncate(n);

    // A press on the toolbar must not take the keyboard from a row.
    let bar = editor::toolbar_rect(ctx, area, 4).expand(10.0);
    crate::kit::field::keep_focus(ctx, title_id, bar);
    for k in &keys {
        crate::kit::field::keep_focus(ctx, row_id(id, *k), bar);
    }

    let want = state.focus.take();
    let mut acts: Vec<Act> = Vec::new();
    let mut rows: Option<Rows> = None;
    let mut caret = None;
    let mut focused = false;
    let mut title_enter = false;
    let mut add_row = false;
    let mut reveal = want.is_some() || (state.keyboard - ctx.keyboard_height).abs() > 1.0;
    state.keyboard = ctx.keyboard_height;

    editor::page(ctx, area, "list page", |ui| {
        let pinned = list.pinned;
        let text = share_text(list);
        let mut close_menu = false;
        let (back, menu) = editor::header(ui, |ui| {
            let label = if pinned { "Unpin" } else { "Pin to the top" };
            if ui.add(MenuItem::new(label).icon(Icon::Heart)).clicked() {
                list.pinned = !list.pinned;
                close_menu = true;
            }
            if ui.add(MenuItem::new("Share").icon(Icon::Share)).clicked() {
                acts.push(Act::Share(text.clone()));
                close_menu = true;
            }
            if ui.add(MenuItem::new("Delete").icon(Icon::Trash).destructive()).clicked() {
                acts.push(Act::Delete);
                close_menu = true;
            }
        });
        if close_menu {
            ui.ctx.set_popup(menu, false);
        }
        if back {
            acts.push(Act::Back);
        }
        ui.space(34.0);

        // The title.
        let out = editor::title(ui, title_id, &mut list.title, "List name")
            .focus(want.is_some_and(|w| w.0 == Target::Title))
            .caret_at_end(want.is_some_and(|w| w.1))
            .show(ui);
        if out.changed {
            list.updated = Stamp::now();
            reveal = true;
        }
        title_enter = out.enter;
        focused |= out.response.focused;
        if out.response.focused {
            caret = out.caret;
        }
        editor::date_line(ui, list.updated);
        ui.space(18.0);

        // The rows.
        let size = ui.ctx.theme.body_size + 2.0;
        let ink = editor::ink(ui.ctx);
        for (i, key) in keys.iter().enumerate() {
            let rid = ui.make_id(("list row", *key));
            ui.scope_id(rid, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing = 10.0;
                    let mut done = list.items[i].done;
                    if round_check(ui, &mut done).changed {
                        archive::set_done(&mut list.items[i], done);
                        list.updated = Stamp::now();
                    }
                    let t = ui.ctx.animate_bool(rid.with("done"), done, Tuning::SMOOTH);
                    let width = ui.available_width();
                    let out = Field::new(row_id(id, *key), &mut list.items[i].text)
                        .style(TextStyle::new(size))
                        .ink(ink.fade(1.0 - 0.55 * t))
                        .shaded(true)
                        .strike(t)
                        .width(width)
                        .focus(want.is_some_and(|w| w.0 == Target::Item(i)))
                        .caret_at_end(want.is_some_and(|w| w.1))
                        .show(ui);
                    if out.changed {
                        list.updated = Stamp::now();
                        reveal = true;
                    }
                    if out.enter {
                        rows = Some(Rows::After(i));
                    }
                    if out.backspace_empty && n > 1 {
                        rows = Some(Rows::Remove(i));
                    }
                    focused |= out.response.focused;
                    if out.response.focused {
                        caret = out.caret;
                    }
                });
            });
            completion_line(ui, rid, &list.items[i]);
            ui.space(6.0);
        }
        add_row = add_item_row(ui);
        if !list.archived.is_empty() {
            let open = state.expanded.contains(&id);
            if archive_header(ui, list.archived.len(), open) {
                if open {
                    state.expanded.remove(&id);
                } else {
                    state.expanded.insert(id);
                }
            }
            archived_rows(ui, id, &list.archived, state.expanded.contains(&id));
        }

        match editor::pictures(ui, &seeds) {
            Some(Picture::Open(i)) => acts.push(Act::OpenPhoto(pics[i].0)),
            Some(Picture::Remove(i)) => {
                list.pictures.retain(|p| *p != pics[i].0);
                list.updated = Stamp::now();
            }
            None => {}
        }
        ui.space(16.0);
        if reveal && let Some(c) = caret.filter(|_| focused) {
            editor::reveal(ui.ctx, c);
        }
    });

    // The title's Enter goes to the first row.
    if title_enter {
        state.focus = Some((Target::Item(0), false));
    }
    // "Add an item" below the last row.
    if add_row && rows.is_none() {
        rows = Some(Rows::After(list.items.len().saturating_sub(1)));
        if list.items.last().is_none_or(|l| l.text.trim().is_empty()) {
            // The last row is empty already: go to it.
            rows = None;
            state.focus = Some((Target::Item(list.items.len().saturating_sub(1)), true));
        }
    }

    // The toolbar.
    let items = [
        (Glyph::Plus, "Add an item", true),
        (Glyph::Broom, "Clear ticked items", true),
        (Glyph::Camera, "Take a photo", true),
        (Glyph::ImagePlus, "Add a photo", true),
    ];
    match editor::toolbar(ctx, area, &items) {
        Some(0) => {
            if list.items.last().is_none_or(|l| l.text.trim().is_empty()) {
                state.focus = Some((Target::Item(list.items.len().saturating_sub(1)), true));
            } else {
                rows = Some(Rows::After(list.items.len() - 1));
            }
        }
        Some(1) => {
            if let Some(cleared) = archive::clear_ticked(list) {
                list.updated = Stamp::now();
                if list.items.is_empty() {
                    list.items.push(empty_item());
                }
                state.cleared = Some((id, cleared));
                // Rows moved: each takes a fresh key.
                keys = (0..list.items.len()).map(|_| state.fresh()).collect();
                ctx.toast_with_action(Some(Icon::Check), "Completed tasks archived", "Undo", UNDO);
            } else {
                ctx.toast(Some(Icon::Check), "Nothing is ticked yet");
            }
        }
        Some(_) => acts.push(Act::AddPhoto),
        None => {}
    }

    // Rows that come and go.
    match rows {
        Some(Rows::After(i)) => {
            let at = (i + 1).min(list.items.len());
            list.items.insert(at, empty_item());
            keys.insert(at, state.fresh());
            list.updated = Stamp::now();
            state.focus = Some((Target::Item(at), false));
        }
        Some(Rows::Remove(i)) if list.items.len() > 1 => {
            list.items.remove(i);
            keys.remove(i);
            list.updated = Stamp::now();
            if i > 0 {
                state.focus = Some((Target::Item(i - 1), true));
            } else {
                ctx.set_focus(None);
            }
        }
        _ => {}
    }

    // Back hides the keyboard first, then leaves.
    if ctx.input.key(Key::Escape) && nav.can_back() {
        ctx.input.take_key(Key::Escape);
        if focused {
            ctx.set_focus(None);
        } else {
            acts.push(Act::Back);
        }
    }

    if live {
        state.shadow = Some(list.clone());
    }
    state.keys.insert(id, keys);
    let live_nav = nav.can_back();
    for act in acts {
        match act {
            Act::Back => {
                if live_nav {
                    ctx.set_focus(None);
                    close(data, id);
                    nav.back();
                }
            }
            Act::AddPhoto => add_photo(ctx, data, id),
            Act::Delete => {
                if live_nav {
                    ctx.set_focus(None);
                    delete_list(data, id);
                    nav.back();
                    ctx.toast(Some(Icon::Trash), "List deleted");
                }
            }
            Act::Share(text) => crate::host::share_text(ctx, &text),
            Act::OpenPhoto(p) => {
                if live_nav {
                    nav.push(Route::PhotoEditor(p));
                }
            }
        }
    }
}

/// The id of the toast that takes a clear back.
const UNDO: &str = "todo undo clear";

/// Deletes a list and its pictures, records and files.
fn delete_list(data: &mut Data, id: ListId) {
    let photos = data.todo(id).map(|l| l.pictures.clone()).unwrap_or_default();
    data.todos.retain(|l| l.id != id);
    crate::screens::note::forget_photos(data, &photos);
}

/// Apple's tick box: a ring that fills when the item is done.
fn round_check(ui: &mut Ui, on: &mut bool) -> Response {
    let ring = editor::ink(ui.ctx);
    crate::kit::tick::check(ui, on, ring)
}

/// "Completed Dec 23, 2026, 14:05", faded in under a ticked row.
fn completion_line(ui: &mut Ui, rid: Id, item: &TodoItem) {
    let known = item.done && item.completed_at.is_some();
    let t = ui.ctx.animate_bool(rid.with("when"), known, Tuning::SMOOTH);
    if t < 0.01 {
        return;
    }
    let words = when(item);
    let ink = editor::ink(ui.ctx).fade(0.55 * t);
    let style = TextStyle::new(ui.ctx.theme.caption_size);
    let label = ui.layout_text(&words, &style);
    let rect = ui.allocate(vec2(ui.available_width(), label.size.y * t));
    ui.painter().text(vec2(rect.min.x + 40.0, rect.min.y), &label, ink);
}

fn when(item: &TodoItem) -> String {
    item.completed_at
        .map_or_else(|| crate::i18n::tr("rs_completion_unknown").into(), |s| crate::i18n::trf("rs_completed_at", &[&s.date_time()]))
}

/// "Archive (N)" with a chevron. Returns `true` when it is tapped.
fn archive_header(ui: &mut Ui, count: usize, open: bool) -> bool {
    let rect = ui.allocate(vec2(ui.available_width(), 48.0));
    let r = ui.interact(ui.make_id("archive header"), rect, Sense::Click);
    ui.ctx.focusable(r.id);
    let sink = flat_press(ui.ctx, &r);
    let shown = rect.scale_from_center(sink, sink);
    let ink = editor::ink(ui.ctx);
    let dark = ui.ctx.theme.dark;
    let title = crate::i18n::trf("rs_archive_n", &[&count]);
    let size = ui.ctx.theme.body_size + 1.0;
    let label = ui.layout_text(&title, &TextStyle::new(size));
    shaded_text(ui, vec2(shown.min.x, shown.center().y - label.size.y * 0.5), &label, ink, dark);
    let turn = ui.ctx.animate_bool(r.id.with("open"), open, Tuning::SNAP);
    let at = vec2(shown.max.x - 14.0, shown.center().y);
    ui.painter().icon(at, 18.0, Icon::ChevronDown, ink.fade(1.0 - turn));
    ui.painter().icon(at, 18.0, Icon::ChevronUp, ink.fade(turn));
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
        n.label(&title).expanded(open);
    }
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    r.clicked
}

/// The archived items, newest done first, growing and fading in.
fn archived_rows(ui: &mut Ui, list: ListId, archived: &[TodoItem], open: bool) {
    let t = ui.ctx.animate_bool(Id::new(("archive rows", list)), open, Tuning::SMOOTH);
    if t < 0.01 {
        return;
    }
    let ink = editor::ink(ui.ctx);
    let dark = ui.ctx.theme.dark;
    let body = TextStyle::new(ui.ctx.theme.body_size + 1.0);
    let small = TextStyle::new(ui.ctx.theme.caption_size);
    let width = ui.available_width();
    for item in archive::by_time(archived) {
        let text = ui.layout_text(&item.text, &body.wrap(width));
        let time = ui.layout_text(&when(item), &small);
        let h = text.size.y + time.size.y + 12.0;
        let rect = ui.allocate(vec2(width, h * t));
        let old = ui.clip;
        ui.clip = ui.clip.intersect(rect);
        shaded_text(ui, rect.min + vec2(0.0, 6.0), &text, ink.fade(t), dark);
        ui.painter().text(rect.min + vec2(0.0, 6.0 + text.size.y), &time, ink.fade(0.55 * t));
        ui.clip = old;
    }
}

fn row_id(list: ListId, key: u32) -> Id {
    Id::new(("list item", list, key))
}

/// "Add an item": a plus and the words, straight on the wallpaper. Returns
/// `true` when it is tapped.
fn add_item_row(ui: &mut Ui) -> bool {
    let h = 46.0;
    let rect = ui.allocate(vec2(ui.available_width(), h));
    let r = ui.interact(ui.make_id("add an item"), rect, Sense::Click);
    ui.ctx.focusable(r.id);
    let sink = flat_press(ui.ctx, &r);
    let shown = rect.scale_from_center(sink, sink);
    let dark = ui.ctx.theme.dark;
    let ink = editor::ink(ui.ctx).fade(0.6);
    let size = ui.ctx.theme.body_size + 2.0;
    let label = ui.layout_text("Add an item", &TextStyle::new(size));
    ui.painter().icon(vec2(shown.min.x + 11.0, shown.center().y), 20.0, Icon::Plus, ink);
    shaded_text(ui, vec2(shown.min.x + 41.0, shown.center().y - label.size.y * 0.5), &label, ink, dark);
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
        n.label("Add an item");
    }
    if r.clicked {
        ui.ctx.haptic(Feel::Tap);
    }
    r.clicked
}

/// The list as plain text, for sharing: the title, then a line per row.
fn share_text(list: &TodoList) -> String {
    let mut out = String::new();
    if !list.title.trim().is_empty() {
        out.push_str(list.title.trim());
        out.push_str("\n\n");
    }
    for item in list.items.iter().filter(|i| !i.text.trim().is_empty()) {
        out.push_str(if item.done { "\u{2611} " } else { "\u{2610} " });
        out.push_str(item.text.trim());
        out.push('\n');
    }
    out.trim_end().to_string()
}

/// A list left empty is thrown away when its page closes.
fn close(data: &mut Data, id: ListId) {
    let empty = data.todo(id).is_some_and(|l| {
        l.title.trim().is_empty()
            && l.items.iter().all(|i| i.text.trim().is_empty())
            && l.pictures.is_empty()
            && l.archived.is_empty()
    });
    if empty {
        data.todos.retain(|l| l.id != id);
    }
}

/// A new picture on the list: the camera and the picker are the phone's, so
/// the mock makes one up.
fn add_photo(ctx: &mut Context, data: &mut Data, list: ListId) {
    if crate::store::request_photo(ctx, data, crate::store::Target::List(list)) {
        return;
    }
    let id = PhotoId(data.new_id());
    let seed = id.0.wrapping_mul(37) % 97 + 3;
    data.photos.push(Photo { id, note: NoteId(0), list: Some(list), seed });
    if let Some(l) = data.todo_mut(list) {
        l.pictures.push(id);
        l.updated = Stamp::now();
    }
    ctx.toast(Some(Icon::Photo), "Photo added");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[(&str, bool)]) -> TodoList {
        TodoList {
            id: ListId(1),
            title: "Groceries".into(),
            items: items
                .iter()
                .map(|(t, d)| TodoItem { text: (*t).into(), done: *d, completed_at: None })
                .collect(),
            updated: Stamp::now(),
            pinned: false,
            pictures: Vec::new(),
            archived: Vec::new(),
        }
    }

    #[test]
    fn sharing_lists_the_rows_with_their_ticks() {
        let l = list(&[("Milk", true), ("", false), ("Eggs", false)]);
        assert_eq!(share_text(&l), "Groceries\n\n\u{2611} Milk\n\u{2610} Eggs");
    }
}
