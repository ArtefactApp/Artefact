//! The note editor: a big title, the date it was last edited, a body of light
//! markdown (`# ` headings and `**bold**`), the pictures of the note, and a
//! glass toolbar over the keyboard (Bold, Heading, Mind map, Camera, Add a
//! photo). Back and a More menu (Pin, Share, Delete) sit above.
//!
//! Every edit goes straight into `mock::Data`, so the desk card follows. A
//! note that is left empty is thrown away when the page closes.

#[cfg(test)]
mod captures;
mod links;
mod markdown;
pub mod md_file;
pub mod md_screen;

use std::collections::{HashMap, HashSet};

use rust_glass::context::HostCommand;
use rust_glass::widgets::press::flat_press;
use rust_glass::input::Key;
use rust_glass::prelude::*;

use crate::kit::editor::{self, Picture};
use crate::kit::field::{self, Field};
use crate::kit::doc_shell::{self as shell, Item, Placement, Symbol};
use crate::screens::viewer::icons::Glyph as Art;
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
    /// Locked notes proved to be the owner's, until the app is away a while.
    unlocked: HashSet<NoteId>,
    /// The note whose unlock prompt is up.
    asking: Option<NoteId>,
    /// When the screen was last drawn.
    seen: f64,
    /// A Markdown file open as a note.
    pub md: md_screen::State,
    /// A thought's title and body as it was opened: unchanged, it is being read.
    seed: Option<(String, String)>,
    /// The link whose sheet is up, and whether it is open.
    link: String,
    link_open: bool,
}

/// What a tap asked for that needs more than the note itself.
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Check,
    Camera,
    Photo,
    Draw,
    Format,
    Bold,
    Heading,
    Map,
}

enum Act {
    Back,
    AddPhoto,
    TakePhoto,
    MindMap,
    Delete,
    Share(String),
    OpenPhoto(PhotoId),
    Draw,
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
        state.seed = data.note(id).filter(|n| n.thought).map(|n| (n.title.clone(), n.body.clone()));
        state.link_open = false;
    }
    // Away for a minute: locked notes ask again.
    if ctx.time - state.seen > 60.0 {
        state.unlocked.clear();
    }
    state.seen = ctx.time;
    if data.note(id).is_some_and(|n| n.locked) && !state.unlocked.contains(&id) {
        locked(state, ctx, area, nav, data, id);
        return;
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
    let bar = shell::Metrics::new(ctx, area).bottom_row().expand(10.0);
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
        let reading = state
            .seed
            .as_ref()
            .is_some_and(|(t, b)| *t == note.title && *b == note.body && note.pictures.is_empty());
        let found = if note.body.contains("http") || note.body.contains("HTTP") {
            links::web_links(&note.body)
        } else {
            Vec::new()
        };
        let ranges: Vec<(usize, usize)> = found.iter().map(|l| l.at).collect();
        let before_body = ui.ctx.input.key(Key::Enter).then(|| note.body.clone());
        let out = Field::new(body_id, &mut note.body)
            .hint("Tap here to continue…")
            .style(TextStyle::new(body_size))
            .markdown(head_size)
            .checks()
            .newline()
            .ink(ink)
            .hint_ink(ink.fade(0.38))
            .shaded(true)
            .min_height(220.0)
            .links(&ranges)
            .focus(want.is_some_and(|w| w.0 == Target::Body))
            .caret_at_end(want.is_some_and(|w| w.1))
            .show(ui);
        if out.changed {
            if let Some(before) = before_body.as_deref()
                && let Some(at) = inserted_newline(before, &note.body)
            {
                let caret = at + 1;
                field::apply(ui.ctx, body_id, &mut note.body, |text, range| {
                    (range == (caret, caret)).then(|| continue_list_after_enter(text, range)).flatten()
                });
            }
            note.updated = Stamp::now();
            reveal = true;
        }
        focused |= out.response.focused;
        if out.response.focused {
            caret = out.caret;
        }
        if let Some(l) = out.link.and_then(|i| found.get(i)) {
            state.link.clone_from(&l.url);
            state.link_open = true;
            ui.ctx.haptic(Feel::Tap);
        }
        if continue_row(ui, reading) {
            note.body.push_str("\n\n");
            state.focus = Some((Target::Body, true));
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
    link_sheet(state, ctx);

    // The toolbar, as Apple's Notes has it, with the gallery beside the camera.
    let items = [
        Item::new(Tool::Check, "Checklist", Symbol::Glyph(Art::Checklist), Placement::BottomLeading),
        Item::new(Tool::Camera, "Take a photo", Symbol::Glyph(Art::Camera), Placement::BottomLeading),
        Item::new(Tool::Photo, "Add a photo", Symbol::Glyph(Art::ImagePlus), Placement::BottomLeading),
        Item::new(Tool::Draw, "Markup", Symbol::Glyph(Art::Markup), Placement::BottomLeading),
        Item::new(Tool::Format, "Format", Symbol::Glyph(Art::TextFormat), Placement::BottomTrailing).menu(220.0),
    ];
    let mut style = None;
    let m = shell::Metrics::new(ctx, area);
    let out = shell::bottom_bar_as(ctx, "note bar", &m, 1.0, &items, 0.0, 0.0, &mut |ui, _| {
        for (label, tool) in [("Bold", Tool::Bold), ("Heading", Tool::Heading), ("Mind map", Tool::Map)] {
            if ui.add(MenuItem::new(label)).clicked() {
                style = Some(tool);
            }
        }
        style.is_some()
    });
    match style.or(out.hit) {
        Some(tool @ (Tool::Check | Tool::Bold | Tool::Heading)) => {
            let change = match tool {
                Tool::Check => markdown::toggle_check,
                Tool::Bold => markdown::toggle_bold,
                _ => markdown::toggle_heading,
            };
            field::apply(ctx, body_id, &mut note.body, change);
            note.updated = Stamp::now();
            state.focus = Some((Target::Body, false));
        }
        Some(Tool::Map) => acts.push(Act::MindMap),
        Some(Tool::Camera) => acts.push(Act::TakePhoto),
        Some(Tool::Photo) => acts.push(Act::AddPhoto),
        Some(Tool::Draw) => acts.push(Act::Draw),
        Some(Tool::Format) | None => {}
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
            Act::Draw => {
                if live_nav {
                    draw_page(ctx, data, nav, id);
                }
            }
            Act::TakePhoto => {
                if !crate::store::request_camera(ctx, data, crate::store::Target::Note(id)) {
                    add_photo(ctx, data, id);
                }
            }
            Act::MindMap => open_map(state, ctx, data, nav, id),
            Act::Delete => {
                if live_nav {
                    ctx.set_focus(None);
                    delete_note(data, id);
                    nav.back();
                    ctx.toast(Some(Icon::Trash), "Note deleted");
                }
            }
            Act::Share(text) => crate::host::share_text(ctx, &text),
            Act::OpenPhoto(p) => {
                if live_nav {
                    nav.push(Route::PhotoPreview(p));
                }
            }
        }
    }
}

/// The link's sheet: where it goes, to open or to copy.
fn link_sheet(state: &mut State, ctx: &mut Context) {
    let id = Id::new("note link");
    let title = links::host(&state.link).unwrap_or("Link").to_string();
    let url = state.link.clone();
    let picked = alert(ctx, id, &mut state.link_open, &title, &url, &["Copy", "Open"]);
    match picked {
        Some(0) => {
            ctx.copy_text(url);
            ctx.toast(Some(Icon::Copy), "Link copied");
        }
        Some(_) => ctx.host_commands.push(HostCommand::OpenUrl(url)),
        None => {}
    }
}

/// "Tap here to continue…" under a thought still being read, fading away once
/// it is written on. Returns `true` when tapped.
fn continue_row(ui: &mut Ui, reading: bool) -> bool {
    let t = ui.ctx.animate_bool(Id::new("note continue"), reading, Tuning::SMOOTH);
    if t < 0.01 {
        return false;
    }
    let rect = ui.allocate(vec2(ui.available_width(), 44.0 * t));
    let r = ui.interact(ui.make_id("continue writing"), rect, Sense::Click);
    let sink = flat_press(ui.ctx, &r);
    let ink = editor::ink(ui.ctx).fade(0.6 * t);
    let size = ui.ctx.theme.body_size + 2.0;
    let label = ui.layout_text("Tap here to continue…", &TextStyle::new(size));
    let at = rect.scale_from_center(sink, sink);
    ui.painter().text(vec2(at.min.x, at.center().y - label.size.y * 0.5), &label, ink);
    if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rect) {
        n.label("Tap here to continue");
    }
    r.clicked && reading
}

/// A locked note before the owner is known: its title and "Locked", with a
/// button that asks again.
fn locked(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data, id: NoteId) {
    const PROMPT: &str = "Unlock this note";
    if let Some(passed) = crate::host::take_auth()
        && state.asking == Some(id)
    {
        state.asking = None;
        if passed {
            state.unlocked.insert(id);
            ctx.request_repaint();
        } else if nav.can_back() {
            nav.back();
            ctx.request_repaint();
        }
    }
    if state.asking != Some(id) && !state.unlocked.contains(&id) {
        if crate::host::authenticate(ctx, PROMPT) {
            state.asking = Some(id);
        } else {
            // Nothing to check against: it opens.
            state.unlocked.insert(id);
            ctx.request_repaint();
        }
    }
    let title = data.note(id).map(|n| n.display_title()).unwrap_or_default();
    let mut back = false;
    editor::page(ctx, area, "locked note", |ui| {
        ui.space(10.0);
        back = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked();
        ui.space(34.0);
        let size = ui.ctx.theme.title_size + 12.0;
        let style = TextStyle::new(size).weight(Weight::ExtraBold).wrap(ui.available_width());
        crate::kit::text::on_wallpaper(ui, &title, style, 1.0);
        ui.space(14.0);
        crate::kit::text::on_wallpaper(ui, "Locked", TextStyle::new(ui.ctx.theme.body_size + 2.0), 0.6);
        ui.space(22.0);
        if ui.add(Button::new("Unlock").prominent()).clicked() {
            state.asking = None;
        }
    });
    if (back || ctx.input.take_key(Key::Escape)) && nav.can_back() {
        state.asking = None;
        nav.back();
        ctx.request_repaint();
        ctx.request_relayout();
    }
}

/// Deletes a note and its attached photos. File removal runs off the frame;
/// the note and its photo records leave the live data at once.
fn delete_note(data: &mut Data, id: NoteId) {
    let photos = data.note(id).map(|n| n.pictures.clone()).unwrap_or_default();
    data.notes.retain(|n| n.id != id);
    forget_photos(data, &photos);
}

/// Drops the records of `photos` and removes their files, off the frame.
pub(crate) fn forget_photos(data: &mut Data, photos: &[PhotoId]) {
    let mut files = Vec::new();
    for photo in photos {
        if let Some(path) = crate::store::photo_path(data, *photo) {
            files.push(path);
        }
        if let Some(dir) = &data.data_dir {
            files.push(dir.join("photos").join(format!("{}.t.jpg", photo.0)));
        }
    }
    data.photos.retain(|p| !photos.contains(&p.id));
    data.photo_files.retain(|p, _| !photos.contains(p));
    data.photo_edits.retain(|p, _| !photos.contains(p));
    if !files.is_empty() {
        let _ = std::thread::Builder::new().name("delete-note-media".into()).spawn(move || {
            rust_glass::worker_thread();
            for file in files {
                let _ = std::fs::remove_file(file);
            }
        });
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

/// Markup: a blank page on the note, opened in the photo editor's pen.
fn draw_page(ctx: &mut Context, data: &mut Data, nav: &mut Nav, note: NoteId) {
    let id = PhotoId(data.new_id());
    let blank = std::env::temp_dir().join("artefact-blank-page.png");
    let page = image::RgbImage::from_pixel(1240, 1650, image::Rgb([255, 255, 255]));
    if page.save(&blank).is_err() || !crate::store::keep_photo(data, id, &blank) {
        ctx.toast(Some(Icon::Warning), "Could not start a drawing");
        return;
    }
    data.photos.push(Photo { id, note, list: None, seed: 3 });
    if let Some(n) = data.note_mut(note) {
        n.pictures.push(id);
        n.updated = Stamp::now();
    }
    crate::screens::photo_editor::start_in(ctx, crate::screens::photo_editor::Start::Markup);
    nav.push(Route::PhotoEditor(id));
}

/// Continues a Markdown list after Enter. An empty item exits the list.
fn continue_list_after_enter(text: &str, (a, b): (usize, usize)) -> markdown::Edit {
    if a != b || a == 0 || !text.is_char_boundary(a) || !text[..a].ends_with('\n') {
        return None;
    }
    let line_end = a - 1;
    let line_start = text[..line_end].rfind('\n').map_or(0, |p| p + 1);
    let line = &text[line_start..line_end];
    if inside_fence(&text[..line_start]) {
        return None;
    }

    let indent_len = line.bytes().take_while(|b| matches!(*b, b' ' | b'\t')).count();
    let indent = &line[..indent_len];
    let rest = &line[indent_len..];
    let (marker_len, marker) = if rest
        .as_bytes()
        .first()
        .is_some_and(|b| matches!(*b, b'-' | b'+' | b'*'))
    {
        (1, &rest[..1])
    } else {
        let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if (1..=9).contains(&digits)
            && rest.as_bytes().get(digits).is_some_and(|b| matches!(*b, b'.' | b')'))
        {
            (digits + 1, &rest[..digits + 1])
        } else {
            return None;
        }
    };
    let after_marker = &rest[marker_len..];
    let gap = after_marker.bytes().take_while(|b| matches!(*b, b' ' | b'\t')).count();
    if gap == 0 {
        return None;
    }
    let mut content = &after_marker[gap..];
    let task = content.len() >= 4
        && content.as_bytes()[0] == b'['
        && matches!(content.as_bytes()[1], b' ' | b'x' | b'X')
        && content.as_bytes()[2] == b']'
        && matches!(content.as_bytes()[3], b' ' | b'\t');
    if task {
        let spaces = content.bytes().skip(4).take_while(|b| matches!(*b, b' ' | b'\t')).count();
        content = &content[4 + spaces..];
    }
    if content.trim().is_empty() {
        return Some((format!("{}{}", &text[..line_start], &text[a..]), (line_start, line_start)));
    }

    let numbered = marker.len() > 1
        && marker.as_bytes()[..marker.len() - 1].iter().all(|b| b.is_ascii_digit())
        && matches!(marker.as_bytes()[marker.len() - 1], b'.' | b')');
    let next_marker = if numbered {
        let (number, tail) = marker.split_at(marker.len() - 1);
        let value = number.parse::<u32>().ok()?;
        if value >= 999_999_999 {
            return None;
        }
        format!("{}{tail}", value + 1)
    } else {
        marker.to_string()
    };
    let prefix = format!("{indent}{next_marker} {}", if task { "[ ] " } else { "" });
    let caret = a + prefix.len();
    Some((format!("{}{}{}", &text[..a], prefix, &text[a..]), (caret, caret)))
}

/// Whether text before the current list line is inside a fenced code block.
fn inside_fence(before: &str) -> bool {
    let mut open: Option<(u8, usize)> = None;
    for line in before.lines() {
        let spaces = line.bytes().take_while(|b| *b == b' ').count();
        if spaces > 3 {
            continue;
        }
        let rest = &line[spaces..];
        let Some(&mark) = rest.as_bytes().first() else { continue };
        if !matches!(mark, b'`' | b'~') {
            continue;
        }
        let count = rest.bytes().take_while(|b| *b == mark).count();
        if count < 3 {
            continue;
        }
        let tail = rest[count..].trim();
        match open {
            Some((was, n)) if was == mark && count >= n && tail.is_empty() => open = None,
            None => open = Some((mark, count)),
            _ => {}
        }
    }
    open.is_some()
}

/// Finds one newline inserted into the old text this frame.
fn inserted_newline(before: &str, after: &str) -> Option<usize> {
    if after.len() != before.len() + 1 {
        return None;
    }
    let at = before.bytes().zip(after.bytes()).take_while(|(a, b)| a == b).count();
    (after.as_bytes().get(at) == Some(&b'\n') && before.get(at..) == after.get(at + 1..)).then_some(at)
}

/// The note drawn as a mind map to look at (read-only, like Kotlin's
/// `MindMapScreen`): its title in the middle and a branch for each line. The
/// preview offers to make it a mind map to work on.
fn open_map(_state: &mut State, ctx: &mut Context, data: &mut Data, nav: &mut Nav, note: NoteId) {
    if !nav.can_back() {
        return;
    }
    crate::screens::mind_map::drop_preview(data);
    let Some(n) = data.note(note) else { return };
    let title = n.display_title();
    let body = n.body.clone();
    let m = data.new_map();
    if let Some(map) = data.map_mut(m) {
        let root_color = map.nodes[0].color;
        map.title = title.clone();
        map.nodes = parse_outline(&title, &body, root_color);
    }
    data.map_preview = Some(m);
    ctx.set_focus(None);
    nav.push(Route::MindMap(m));
}

/// Turns the note body into the same heading, bullet, and indentation tree as
/// the Kotlin note-to-map path. The root is the note title; at most 400 ideas
/// are loaded beneath it.
fn parse_outline(title: &str, body: &str, root_color: u32) -> Vec<MapNode> {
    const COLORS: [u32; 4] = [0xFF4F8B, 0x0A84FF, 0x12B886, 0xFF9F0A];
    let mut nodes = vec![MapNode {
        text: title.trim().to_owned(),
        parent: None,
        side: 0,
        color: root_color,
    }];
    let mut path = vec![(0usize, -1isize)];
    let mut base = 0isize;
    let mut ideas = 0usize;

    for raw in body.lines() {
        if raw.trim().is_empty() {
            continue;
        }
        let indent = raw
            .chars()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .map(|c| if c == '\t' { 2 } else { 1 })
            .sum::<usize>();
        let mut line = raw.trim();
        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        let level = if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
            base = hashes as isize;
            line = &line[hashes..];
            hashes as isize - 1
        } else {
            if let Some(marker) = outline_marker_len(line) {
                line = &line[marker..];
            }
            base + (indent / 2) as isize
        };
        let text = line.replace("**", "").replace("__", "");
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        ideas += 1;
        if ideas > 400 {
            break;
        }

        while path.len() > 1 && path.last().is_some_and(|(_, depth)| *depth >= level) {
            path.pop();
        }
        let (parent, depth) = *path.last().expect("the outline path keeps its root");
        let (side, color) = if parent == 0 {
            let branch = nodes.iter().filter(|n| n.parent == Some(0)).count();
            (
                if branch % 2 == 0 { 1 } else { -1 },
                COLORS[branch % COLORS.len()],
            )
        } else {
            let mut branch = parent;
            while nodes[branch].parent != Some(0) {
                branch = nodes[branch].parent.expect("a non-root idea has a parent");
            }
            (nodes[branch].side, nodes[branch].color)
        };
        let index = nodes.len();
        nodes.push(MapNode {
            text: text.to_owned(),
            parent: Some(parent),
            side,
            color,
        });
        path.push((index, depth + 1));
    }
    nodes
}

/// Length of a Kotlin `parseOutline` bullet prefix, including its whitespace.
fn outline_marker_len(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let marker_end = if line.starts_with('•') {
        '•'.len_utf8()
    } else {
        match bytes.first().copied()? {
            b'-' | b'*' | b'+' => 1,
            b'0'..=b'9' => {
                let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
                if !(1..=3).contains(&digits)
                    || !bytes
                        .get(digits)
                        .is_some_and(|b| matches!(*b, b'.' | b')'))
                {
                    return None;
                }
                digits + 1
            }
            _ => return None,
        }
    };
    let gap = line[marker_end..]
        .chars()
        .take_while(|c| c.is_ascii_whitespace())
        .count();
    (gap > 0).then_some(marker_end + gap)
}

#[cfg(test)]
mod small_gap_tests {
    use super::*;

    fn after_enter(line: &str) -> (String, usize) {
        let text = format!("{line}\n");
        let caret = text.len();
        (text, caret)
    }

    #[test]
    fn list_markers_continue_and_numbered_markers_increment() {
        let (text, caret) = after_enter("- one");
        assert_eq!(
            continue_list_after_enter(&text, (caret, caret)),
            Some(("- one\n- ".into(), (8, 8)))
        );
        let (text, caret) = after_enter("9) first");
        assert_eq!(
            continue_list_after_enter(&text, (caret, caret)),
            Some(("9) first\n10) ".into(), (13, 13)))
        );
    }

    #[test]
    fn task_lists_continue_unchecked_and_empty_markers_exit() {
        let (text, caret) = after_enter("  * [x] done");
        assert_eq!(
            continue_list_after_enter(&text, (caret, caret)),
            Some(("  * [x] done\n  * [ ] ".into(), (21, 21)))
        );
        assert_eq!(
            continue_list_after_enter("- \nnext", (3, 3)),
            Some(("next".into(), (0, 0)))
        );
    }

    #[test]
    fn prose_and_fenced_code_do_not_continue_as_lists() {
        let (text, caret) = after_enter("a sentence");
        assert_eq!(continue_list_after_enter(&text, (caret, caret)), None);
        let text = "```\n- code\n";
        assert_eq!(continue_list_after_enter(text, (text.len(), text.len())), None);
    }

    #[test]
    fn deleting_a_note_drops_its_photo_records_and_files() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("artefact-note-delete-{}-{nonce}", std::process::id()));
        let photo_dir = dir.join("photos");
        std::fs::create_dir_all(&photo_dir).unwrap();
        let photo = PhotoId(900);
        let note = NoteId(900);
        let full = photo_dir.join("900.jpg");
        let thumb = photo_dir.join("900.t.jpg");
        std::fs::write(&full, b"photo").unwrap();
        std::fs::write(&thumb, b"thumb").unwrap();

        let mut data = Data::new();
        data.data_dir = Some(dir.clone());
        data.notes.push(Note {
            id: note,
            title: "Photo note".into(),
            body: String::new(),
            updated: Stamp::now(),
            pinned: false,
            thought: false,
            pictures: vec![photo],
            locked: false,
        });
        data.photos.push(Photo { id: photo, note, list: None, seed: 4 });
        data.photo_files.insert(photo, "900.jpg".into());
        data.photo_edits.insert(photo, Default::default());

        delete_note(&mut data, note);

        assert!(data.note(note).is_none());
        assert!(data.photo(photo).is_none());
        assert!(!data.photo_files.contains_key(&photo));
        assert!(!data.photo_edits.contains_key(&photo));
        for _ in 0..100 {
            if !full.exists() && !thumb.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(!full.exists());
        assert!(!thumb.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn outline_headings_bullets_and_indentation_build_a_tree() {
        let nodes = parse_outline(
            " Centre ",
            "# Plan\n- Draft\n  - First\n## Details\n1. Ship **it**\n### Deep\n# More\n",
            0x1C2433,
        );
        assert_eq!(nodes[0].text, "Centre");
        assert_eq!(
            nodes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(),
            ["Centre", "Plan", "Draft", "First", "Details", "Ship it", "Deep", "More"]
        );
        assert_eq!(
            nodes.iter().map(|n| n.parent).collect::<Vec<_>>(),
            [None, Some(0), Some(1), Some(2), Some(1), Some(4), Some(4), Some(0)]
        );
        assert_eq!(nodes[1].side, 1);
        assert_eq!(nodes[4].side, nodes[1].side);
        assert_eq!(nodes[7].side, -1);
        assert_eq!(nodes[2].color, nodes[1].color);
    }

    #[test]
    fn outline_is_capped_at_400_ideas() {
        let body = (0..420).map(|n| format!("Idea {n}")).collect::<Vec<_>>().join("\n");
        let nodes = parse_outline("Centre", &body, 0x1C2433);
        assert_eq!(nodes.len(), 401);
        assert_eq!(nodes.last().unwrap().text, "Idea 399");
    }
}
