//! The note editor: a big title, the date it was last edited, a body of light
//! markdown (`# ` headings and `**bold**`), the pictures of the note, and a
//! glass toolbar over the keyboard (Bold, Heading, Mind map, Camera, Add a
//! photo). Back and a More menu (Pin, Share, Delete) sit above.
//!
//! Every edit goes straight into `mock::Data`, so the desk card follows. A
//! note that is left empty is thrown away when the page closes.

#[cfg(test)]
mod captures;
mod markdown;

use std::collections::HashMap;

use rust_glass::context::HostCommand;
use rust_glass::input::Key;
use rust_glass::prelude::*;

use crate::kit::editor::{self, Picture};
use crate::kit::field::{self, Field};
use crate::kit::glyphs::Glyph;
use crate::mock::{Data, MapId, MapNode, Note, NoteId, Photo, PhotoId, Stamp};
use crate::shell::{Nav, Route};

/// Which field takes the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Title,
    Body,
}

#[derive(Default)]
pub struct State {
    /// The note the screen showed last, to start afresh for another one.
    opened: Option<NoteId>,
    /// A field that takes the focus in the next frame, and whether the caret
    /// goes to the end of its text.
    focus: Option<(Target, bool)>,
    /// The note as it was drawn last: it is drawn again while its page leaves
    /// after the note was deleted.
    shadow: Option<Note>,
    /// The mind map made from each note.
    maps: HashMap<NoteId, MapId>,
    /// The height of the keyboard in the last frame: when it changes the
    /// caret may be hidden.
    keyboard: f32,
}

/// What a tap asked for that needs more than the note itself.
enum Act {
    Back,
    AddPhoto,
    MindMap,
    Delete,
    Share(String),
    OpenPhoto(PhotoId),
}

pub fn show(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    let Route::Note(id) = nav.current() else { return };
    if state.opened != Some(id) {
        state.opened = Some(id);
        state.shadow = None;
        state.keyboard = 0.0;
        // A note that opens empty takes the keyboard on its title.
        let empty = data.note(id).is_some_and(|n| n.title.is_empty() && n.body.is_empty());
        state.focus = empty.then_some((Target::Title, false));
    }
    let title_id = Id::new(("note title", id));
    let body_id = Id::new(("note body", id));

    // The pictures of the note: their ids and what they look like.
    let pics: Vec<(PhotoId, crate::screens::photo_editor::thumb::Thumb)> = data
        .note(id)
        .map(|n| {
            n.pictures
                .iter()
                .filter_map(|p| data.photo(*p))
                .map(|p| (p.id, crate::screens::photo_editor::thumb::Thumb::of(data, p)))
                .collect()
        })
        .unwrap_or_default();
    let seeds: Vec<_> = pics.iter().map(|p| p.1).collect();

    let live = data.note(id).is_some();
    let mut ghost = if live { None } else { state.shadow.clone() };
    let Some(note) = data.notes.iter_mut().find(|n| n.id == id).or(ghost.as_mut()) else {
        // A note that is gone closes its page.
        if nav.can_back() {
            nav.back();
        }
        return;
    };

    // A press on the toolbar must not take the keyboard from the body.
    let bar = editor::toolbar_rect(ctx, area, 5).expand(10.0);
    field::keep_focus(ctx, title_id, bar);
    field::keep_focus(ctx, body_id, bar);

    let want = state.focus.take();
    let mut acts: Vec<Act> = Vec::new();
    let mut caret = None;
    let mut focused = false;
    let mut title_enter = false;
    let reveal_all = (state.keyboard - ctx.keyboard_height).abs() > 1.0;
    state.keyboard = ctx.keyboard_height;
    let mut reveal = want.is_some() || reveal_all;

    editor::page(ctx, area, "note page", |ui| {
        let pinned = note.pinned;
        let text = markdown::plain(&note.title, &note.body);
        let mut close_menu = false;
        let (back, menu) = editor::header(ui, |ui| {
            let label = if pinned { "Unpin" } else { "Pin to the top" };
            if ui.add(MenuItem::new(label).icon(Icon::Heart)).clicked() {
                note.pinned = !note.pinned;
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
        let out = editor::title(ui, title_id, &mut note.title, "Title")
            .focus(want.is_some_and(|w| w.0 == Target::Title))
            .caret_at_end(want.is_some_and(|w| w.1))
            .show(ui);
        if out.changed {
            note.updated = Stamp::now();
            reveal = true;
        }
        title_enter = out.enter;
        focused |= out.response.focused;
        caret = caret.or(out.caret);
        editor::date_line(ui, note.updated);
        ui.space(14.0);

        // The body.
        let body_size = ui.ctx.theme.body_size + 2.0;
        let head_size = ui.ctx.theme.title_size;
        let ink = editor::ink(ui.ctx);
        let out = Field::new(body_id, &mut note.body)
            .hint("Tap here to continue…")
            .style(TextStyle::new(body_size))
            .markdown(head_size)
            .newline()
            .ink(ink)
            .hint_ink(ink.fade(0.38))
            .shaded(true)
            .min_height(220.0)
            .focus(want.is_some_and(|w| w.0 == Target::Body))
            .caret_at_end(want.is_some_and(|w| w.1))
            .show(ui);
        if out.changed {
            note.updated = Stamp::now();
            reveal = true;
        }
        focused |= out.response.focused;
        if out.response.focused {
            caret = out.caret;
        }

        // Its pictures.
        match editor::pictures(ui, &seeds) {
            Some(Picture::Open(i)) => acts.push(Act::OpenPhoto(pics[i].0)),
            Some(Picture::Remove(i)) => {
                note.pictures.retain(|p| *p != pics[i].0);
                note.updated = Stamp::now();
            }
            None => {}
        }
        ui.space(16.0);
        if reveal && let Some(c) = caret.filter(|_| focused) {
            editor::reveal(ui.ctx, c);
        }
    });
    if title_enter {
        state.focus = Some((Target::Body, false));
    }

    // The toolbar.
    let items = [
        (Glyph::Bold, "Bold", true),
        (Glyph::Heading, "Heading", true),
        (Glyph::MindMap, "Mind map", true),
        (Glyph::Camera, "Take a photo", true),
        (Glyph::ImagePlus, "Add a photo", true),
    ];
    match editor::toolbar(ctx, area, &items) {
        Some(0) => {
            field::apply(ctx, body_id, &mut note.body, markdown::toggle_bold);
            note.updated = Stamp::now();
            state.focus = Some((Target::Body, false));
        }
        Some(1) => {
            field::apply(ctx, body_id, &mut note.body, markdown::toggle_heading);
            note.updated = Stamp::now();
            state.focus = Some((Target::Body, false));
        }
        Some(2) => acts.push(Act::MindMap),
        Some(_) => acts.push(Act::AddPhoto),
        None => {}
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
        state.shadow = Some(note.clone());
    }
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
            Act::MindMap => open_map(state, ctx, data, nav, id),
            Act::Delete => {
                if live_nav {
                    ctx.set_focus(None);
                    data.notes.retain(|n| n.id != id);
                    nav.back();
                    ctx.toast(Some(Icon::Trash), "Note deleted");
                }
            }
            Act::Share(text) => {
                ctx.host_commands.push(HostCommand::Copy(text));
                ctx.toast(Some(Icon::Share), "Copied, ready to share");
            }
            Act::OpenPhoto(p) => {
                if live_nav {
                    nav.push(Route::PhotoEditor(p));
                }
            }
        }
    }
}

/// A note left empty is thrown away when its page closes.
fn close(data: &mut Data, id: NoteId) {
    let empty = data
        .note(id)
        .is_some_and(|n| n.title.trim().is_empty() && n.body.trim().is_empty() && n.pictures.is_empty());
    if empty {
        data.notes.retain(|n| n.id != id);
    }
}

/// A new picture in the note: the camera and the picker are the phone's, so
/// the mock makes one up.
fn add_photo(ctx: &mut Context, data: &mut Data, note: NoteId) {
    if crate::store::request_photo(ctx, data, crate::store::Target::Note(note)) {
        return;
    }
    let id = PhotoId(data.new_id());
    let seed = id.0.wrapping_mul(37) % 97 + 3;
    data.photos.push(Photo { id, note, list: None, seed });
    if let Some(n) = data.note_mut(note) {
        n.pictures.push(id);
        n.updated = Stamp::now();
    }
    ctx.toast(Some(Icon::Photo), "Photo added");
}

/// The note drawn as a mind map: its title in the middle and a branch for
/// each line.
fn open_map(state: &mut State, ctx: &mut Context, data: &mut Data, nav: &mut Nav, note: NoteId) {
    let existing = state.maps.get(&note).copied().filter(|m| data.map(*m).is_some());
    let map = match existing {
        Some(m) => m,
        None => {
            let Some(n) = data.note(note) else { return };
            let title = n.display_title();
            let lines: Vec<String> = n
                .body
                .lines()
                .map(|l| l.trim().trim_start_matches("# ").replace("**", ""))
                .filter(|l| !l.is_empty() && *l != title)
                .take(6)
                .collect();
            let m = data.new_map();
            if let Some(map) = data.map_mut(m) {
                map.title = title.clone();
                map.nodes[0].text = title;
                const COLORS: [u32; 4] = [0xFF4F8B, 0x0A84FF, 0x12B886, 0xFF9F0A];
                for (i, line) in lines.into_iter().enumerate() {
                    map.nodes.push(MapNode {
                        text: line,
                        parent: Some(0),
                        side: if i % 2 == 0 { 1 } else { -1 },
                        color: COLORS[i % COLORS.len()],
                    });
                }
            }
            state.maps.insert(note, m);
            m
        }
    };
    if nav.can_back() {
        ctx.set_focus(None);
        nav.push(Route::MindMap(map));
    }
}
