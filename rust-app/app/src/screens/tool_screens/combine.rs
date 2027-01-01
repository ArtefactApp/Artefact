//! Combine files: a list of files to drag into order, then one PDF. The list
//! scrolls like any other; a file is picked up by its grip, the six dots.

use std::collections::HashMap;

use rust_glass::prelude::*;

use super::common::{self, card_fill};
use super::deliver;
use super::frame::{self, Action, Foot, Title};
use super::job::{self, Job};
use crate::kit::text;
use crate::kit::tool_icons::{self, ToolGlyph};
use crate::mock::{Data, DocId, Stamp};
use crate::shell::Nav;

/// The id of the screen, for its scroll area.
const SCREEN: &str = "tool combine";
/// Most files that can be joined.
const MOST: usize = 12;
/// Height of a row of the list, and the space between rows.
const ROW: f32 = 62.0;
const GAP: f32 = 8.0;
/// Width of the grip: where a row is picked up.
const GRIP: f32 = 52.0;
/// How near a dragged row must be to an edge of the room before the list
/// scrolls, and how fast it scrolls there at most, in points per frame.
const EDGE: f32 = 64.0;
const SCROLL: f32 = 9.0;

/// A file in the list.
#[derive(Clone)]
struct Entry {
    id: u32,
    name: String,
    badge: String,
    size_kb: u32,
}

/// What the picker offers to join (Tools' Combine tile asks with it too):
/// PDFs as they are, pictures, text and Office files converted on the way.
pub const COMBINE_TYPES: &[&str] = &[
    "application/pdf",
    "image/*",
    "text/plain",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
];

/// The row being carried: where it was taken hold of, and where it is.
struct Drag {
    id: u32,
    /// How far under the top of the row the finger is.
    grab: f32,
    /// Where the top of the row is, from the top of the list.
    y: f32,
}

#[derive(Default)]
pub struct State {
    files: Vec<Entry>,
    seeded: bool,
    /// The next document of the mock that "Add files" picks.
    next: usize,
    naming: bool,
    name: String,
    /// Where each row is, from the top of the list, on its spring.
    ys: HashMap<u32, Spring>,
    drag: Option<Drag>,
    /// The file picker is open.
    picking: bool,
}

impl State {
    /// How many files are listed.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.files.len()
    }

    /// The names, in order.
    #[cfg(test)]
    pub(super) fn names(&self) -> Vec<String> {
        self.files.iter().map(|f| f.name.clone()).collect()
    }

    /// Lists the documents `ids`, each once (the ticked files of Files, or
    /// the ones Tools' picker chose). Returns how many went in.
    fn add_ids(&mut self, data: &mut Data, ids: &[DocId]) -> usize {
        let mut n = 0;
        for id in ids {
            if self.files.iter().any(|f| f.id == id.0) || self.files.len() >= MOST + 1 {
                continue;
            }
            if let Some(doc) = data.doc(*id) {
                let entry =
                    Entry { id: doc.id.0, name: doc.title(), badge: doc.kind.badge().to_string(), size_kb: doc.size_kb };
                self.files.push(entry);
                n += 1;
            } else if let Some(path) = data.backend.path(*id) {
                // Just added to the library: not among the documents yet.
                n += usize::from(self.add_path(data, &path));
            }
        }
        n
    }

    fn add(&mut self, data: &Data) -> bool {
        // The mock's files, in turn, each once.
        while let Some(doc) = data.documents.get(self.next) {
            self.next += 1;
            if self.files.iter().any(|f| f.id == doc.id.0) {
                continue;
            }
            self.files.push(Entry {
                id: doc.id.0,
                name: doc.title(),
                badge: doc.kind.badge().to_string(),
                size_kb: doc.size_kb,
            });
            return true;
        }
        false
    }

    /// Adds the file at `path` once. False when it was already listed or
    /// can't be read.
    fn add_path(&mut self, data: &mut Data, path: &std::path::Path) -> bool {
        let Ok(id) = data.backend.add_path(path) else { return false };
        if self.files.iter().any(|f| f.id == id.0) {
            return false;
        }
        let name = path.file_stem().map_or_else(|| "Document".into(), |s| s.to_string_lossy().into_owned());
        let badge = path.extension().map_or_else(String::new, |e| e.to_string_lossy().to_uppercase());
        let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
        let size_kb = (bytes / 1024).max(1).min(u32::MAX as u64) as u32;
        self.files.push(Entry { id: id.0, name, badge, size_kb });
        true
    }
}

pub fn show(
    state: &mut State,
    job: &mut Option<Job>,
    ctx: &mut Context,
    area: Rect,
    nav: &mut Nav,
    data: &mut Data,
    start: Option<DocId>,
) {
    let mock = data.backend.name() == "mock";
    if !state.seeded {
        state.seeded = true;
        let chosen = std::mem::take(&mut data.combine_files);
        if !chosen.is_empty() {
            state.add_ids(data, &chosen);
        } else if mock {
            for _ in 0..2 {
                state.add(data);
            }
        } else if let Some(path) = start.and_then(|id| data.backend.path(id)) {
            // Asked for on one document (the viewer's More): it starts the list.
            state.add_path(data, &path);
        }
    }
    // The picker answered.
    if state.picking {
        match crate::host::take_files("combine") {
            Some(files) => {
                state.picking = false;
                for path in &files {
                    state.add_path(data, path);
                }
                // The picked files join the lists too.
                data.pull_library = true;
            }
            None => ctx.request_repaint(),
        }
    }
    let busy = job.is_some();
    let count = state.files.len();
    let title = if count > 1 { format!("{count} files") } else { "Combine files".to_string() };
    let ready = (2..=MOST).contains(&count) && !busy;
    let action = Action { label: "Combine as PDF", enabled: ready, foot: Foot::Wide };
    let mut add = false;
    let mut removed: Option<u32> = None;
    let out = frame::show(
        ctx,
        area,
        SCREEN,
        Title::Bar(&title, 140.0),
        action,
        |ui| {
            let b = Button::new("Add files").icon(Icon::Plus);
            add = ui.add_enabled(!busy, |ui| ui.add(b)).clicked();
        },
        |ui, _| {
            if count > MOST {
                let w = ui.available_width() - 20.0;
                ui.padded(vec2(10.0, 4.0), |ui| {
                    let style = TextStyle::new(ui.ctx.theme.caption_size + 1.0).wrap(w);
                    ui.styled_text("Remove some files: up to 12 can be combined.", style, Color::RED);
                });
            }
            if state.files.is_empty() {
                ui.space(6.0);
                text::intro(ui, "Add the files you want to join into one PDF.");
                return;
            }
            ui.space(6.0);
            list(state, ui, busy, &mut removed);
        },
    );
    if out.back && !busy {
        nav.back();
    }
    if add {
        if mock {
            if !state.add(data) {
                ctx.toast(Some(Icon::Folder), "No more files to add");
            }
        } else {
            state.picking = true;
            crate::host::pick_files(ctx, "combine", COMBINE_TYPES, true);
        }
    }
    if let Some(id) = removed {
        state.files.retain(|f| f.id != id);
        state.ys.remove(&id);
        ctx.toast(Some(Icon::Minus), "File removed");
    }
    if out.action {
        state.name = format!("Combine {}", Stamp::now().short_date());
        state.naming = true;
    }
    // The name of the new file.
    let mut save = false;
    name_panel(ctx, &mut state.naming, &mut state.name, &mut save);
    if save {
        let name =
            if state.name.trim().is_empty() { "Combine".to_string() } else { state.name.trim().to_string() };
        let paths: Vec<String> = state
            .files
            .iter()
            .filter_map(|f| data.backend.path(DocId(f.id)))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let first_doc = state.files.first().map_or(DocId(1), |f| DocId(f.id));
        let out_path = deliver::out_path(data, &name, "pdf");
        let args = serde_json::json!({
            "paths": paths,
            "out": out_path.to_string_lossy(),
            "mode": "combine",
        });
        // Only PDFs are joined as they are; other files are converted on the way.
        let tool = if state.files.iter().all(|f| f.badge.eq_ignore_ascii_case("pdf")) {
            "doc_combine"
        } else {
            "doc_create_multiple"
        };
        let ticket = data.backend.tool(first_doc, tool, &args.to_string());
        let done = crate::i18n::trf("msg_saved_downloads", &[&format!("{name}.pdf")]);
        *job = Some(Job::ticket(ctx, "Combining\u{2026}", ticket, Icon::Check, done).with_output(out_path));
    }
    if let Some(done) = job::show(ctx, job, data.backend.as_mut()) {
        if done.ok {
            nav.back();
        }
        match done.output.as_deref().filter(|p| p.is_file()) {
            Some(path) => {
                deliver::file(ctx, data, path);
            }
            None => ctx.toast(Some(done.icon), done.message),
        }
    }
}

/// The rows. Each sits on a spring, so the others make room for the one that
/// is carried; only the grip carries, a finger on the rest scrolls.
fn list(state: &mut State, ui: &mut Ui, busy: bool, removed: &mut Option<u32>) {
    let n = state.files.len();
    let pitch = ROW + GAP;
    let total = n as f32 * pitch - GAP;
    let width = ui.available_width();
    let area = ui.allocate(vec2(width, total));
    let (dt, pointer) = (ui.ctx.dt, ui.ctx.input.pointer);
    let tuning = ui.ctx.tuning(Tuning::new(0.30, 0.86));
    let mut moving = false;

    // Where each row is: on its slot, or under the finger.
    let mut ys = Vec::with_capacity(n);
    for (i, f) in state.files.iter().enumerate() {
        let slot = i as f32 * pitch;
        let spring = state.ys.entry(f.id).or_insert_with(|| Spring::new(slot));
        match &state.drag {
            Some(d) if d.id == f.id => spring.set(d.y),
            _ => moving |= spring.step(slot, tuning, dt),
        }
        ys.push(spring.value);
    }

    // The rows in their places, then the carried one above them.
    let carried = state.drag.as_ref().map(|d| d.id);
    let order: Vec<usize> = (0..n)
        .filter(|i| Some(state.files[*i].id) != carried)
        .chain((0..n).filter(|i| Some(state.files[*i].id) == carried))
        .collect();
    let mut picked: Option<(u32, f32)> = None;
    let mut released = false;
    for i in order {
        let f = state.files[i].clone();
        let rect = Rect::from_min_size(area.min + vec2(0.0, ys[i]), vec2(width, ROW));
        let lift = ui.ctx.animate_bool(
            ui.make_id(("combine lift", f.id)),
            carried == Some(f.id),
            Tuning::new(0.22, 0.74),
        );
        if lift > 0.002 && lift < 0.998 {
            moving = true;
        }
        row(ui, &f, rect, lift.clamp(0.0, 1.0));
        // The grip: the only part that picks the row up.
        let grip = Rect::from_min_size(rect.min, vec2(GRIP, ROW));
        let r = ui.interact(ui.make_id(("combine grip", f.id)), grip, Sense::Drag);
        if r.hovered && carried.is_none() {
            ui.ctx.cursor = rust_glass::context::Cursor::Grab;
        }
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, grip) {
            n.label("Drag to reorder");
        }
        if r.pressed && carried.is_none() {
            picked = pointer.map(|p| (f.id, p.y - rect.min.y));
        }
        if carried == Some(f.id) {
            if let (true, Some(p), Some(d)) = (r.held, pointer, state.drag.as_mut()) {
                d.y = (p.y - d.grab - area.min.y).clamp(0.0, (total - ROW).max(0.0));
            } else if !r.held {
                released = true;
            }
        }
        // Remove.
        let size = ui.ctx.theme.control_height * 0.8;
        let at =
            Rect::from_center_size(vec2(rect.max.x - 14.0 - size * 0.5, rect.center().y), Vec2::splat(size));
        let clicked = ui.in_rect(("remove file", f.id), at, |ui| {
            let b = Button::icon_only(Icon::Minus).small().tinted(Color::RED);
            ui.add_enabled(!busy && carried.is_none(), |ui| ui.add(b)).clicked()
        });
        if clicked {
            *removed = Some(f.id);
        }
    }

    if let Some((id, grab)) = picked {
        let y = state.ys.get(&id).map_or(0.0, |s| s.value);
        state.drag = Some(Drag { id, grab, y });
        ui.ctx.haptic(Feel::Press);
    }
    if released {
        state.drag = None;
        ui.ctx.haptic(Feel::Confirm);
    }
    // The carried row takes the place its middle is over; the others move.
    if let Some(d) = &state.drag {
        let target = (((d.y + ROW * 0.5) / pitch).floor().max(0.0) as usize).min(n - 1);
        if let Some(from) = state.files.iter().position(|f| f.id == d.id)
            && from != target
        {
            let item = state.files.remove(from);
            state.files.insert(target, item);
            ui.ctx.haptic(Feel::Tick);
        }
        // Near an edge of the room the list scrolls under the finger.
        if let (Some(p), Some(view)) = (pointer, frame::body_of(ui.ctx, SCREEN)) {
            let push = |near: f32| ((EDGE - near) / EDGE).clamp(0.0, 1.0) * SCROLL;
            let dy = push(view.max.y - p.y) - push(p.y - view.min.y);
            if dy != 0.0 {
                frame::scroll_by(ui.ctx, SCREEN, dy);
            }
        }
        moving = true;
    }
    if moving {
        ui.ctx.request_repaint();
    }
}

/// One row: a grip, the name, what kind of file it is and how big. It lifts
/// on a plate of glass while it is carried. Room is left at the end for the
/// remove button.
fn row(ui: &mut Ui, entry: &Entry, rect: Rect, lift: f32) {
    let dark = ui.ctx.theme.dark;
    let fill = card_fill(ui.ctx, dark);
    let (mut ink, mut soft, faint) =
        (ui.surface.text_color(), ui.surface.secondary_color(), ui.surface.tertiary_color());
    let width = rect.width();
    let name = ui.layout_text(
        &entry.name,
        &TextStyle::new(ui.ctx.theme.body_size + 1.0).weight(Weight::Semibold).truncate(width - 130.0),
    );
    let about = format!("{} \u{2022} {}", entry.badge, common::size_text(entry.size_kb));
    let about = ui.layout_text(&about, &TextStyle::new(ui.ctx.theme.caption_size + 1.0));
    if lift > 0.002 {
        // The library's lifted look: a plate of glass that swells.
        let plate = rect.expand2(vec2(8.0 * lift, 5.0 * lift));
        let mut g = Glass::new(plate, Corner::Radius(20.0 + 6.0 * lift), ui.ctx.theme.regular).presence(lift);
        let id = ui.make_id(("combine plate", entry.id));
        let a = ui.ctx.prepare_glass(id, &mut g, true);
        ui.painter().fill(rect, 20.0, fill.fade(1.0 - lift));
        ui.painter().glass(&g);
        if lift > 0.35 {
            (ink, soft) = (a.surface().text_color(), a.surface().secondary_color());
        }
    } else {
        ui.painter().fill(rect, 20.0, fill);
    }
    let mut p = ui.painter();
    let total = name.size.y + 2.0 + about.size.y;
    let y = rect.center().y - total * 0.5;
    p.text(vec2(rect.min.x + 52.0, y), &name, ink);
    p.text(vec2(rect.min.x + 52.0, y + name.size.y + 2.0), &about, soft);
    tool_icons::draw(ui, vec2(rect.min.x + 26.0, rect.center().y), 20.0, ToolGlyph::Grip, faint);
}

/// "Name the combined file": a field and two buttons.
fn name_panel(ctx: &mut Context, open: &mut bool, name: &mut String, save: &mut bool) {
    let mut cancel = false;
    modal(ctx, Id::new("name combined file"), open, 320.0, |ui| {
        ui.spacing = 12.0;
        let ink = ui.surface.text_color();
        ui.styled_text("Name the combined file", TextStyle::new(20.0).weight(Weight::Bold), ink);
        let width = ui.available_width();
        ui.add(TextEdit::new(name).hint("File name").width(width));
        ui.space(2.0);
        let gap = 10.0;
        let each = (width - gap) / 2.0;
        ui.spacing = gap;
        ui.horizontal(|ui| {
            if ui.add(Button::new("Cancel").width(each)).clicked() {
                cancel = true;
            }
            let ready = !name.trim().is_empty();
            if ui.add_enabled(ready, |ui| ui.add(Button::new("Save").prominent().width(each))).clicked() {
                *save = true;
            }
        });
    });
    if cancel || *save {
        *open = false;
    }
}
