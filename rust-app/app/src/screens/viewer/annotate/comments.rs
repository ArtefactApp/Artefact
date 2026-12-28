//! The comments that exist: the Comment List (a full screen of threads by
//! page), the comment panel (one thread, its colour, replies) and the rows
//! they share.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_4, PI};

use rust_glass::Painter;
use rust_glass::input::Key;
use rust_glass::path::Path;
use rust_glass::prelude::*;
use rust_glass::widgets::menu::MenuItem;
use rust_glass::widgets::popup::popup;
use rust_glass::widgets::press::flat_press;

use super::bar::{self, Face};
use super::commit::NotePrompt;
use super::drawer::{self, Drawer};
use super::glyph::Mark;
use super::host::{EditHost, PageMap};
use super::model::*;
use super::pickers;
use super::suggest;
use super::{Annotator, Goto};
use crate::i18n::tr;
use crate::kit::field::Field;
use crate::kit::menu::menu_divider;
use crate::voice::player::Player;

/// The state of the comment panel.
#[derive(Default)]
pub(super) struct PanelState {
    /// Which comment the state below belongs to.
    pub for_comment: Option<AnnotId>,
    pub reply: String,
    pub editing: Option<AnnotId>,
    pub edit_text: String,
    pub palette: bool,
    /// The player of the voice comment in the panel.
    pub voice: Option<Voice>,
}

/// The player of one voice comment.
pub(super) struct Voice {
    of: AnnotId,
    player: Player,
    /// `None` while the file is being written; then whether it opened.
    ready: Option<bool>,
}

/// "0:07".
fn clock(ms: u32) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The player row of a voice comment: a clean rounded card with play or pause,
/// progress track (tap or drag to seek), how far and how long.
fn voice_row(ui: &mut Ui, v: &mut Voice) {
    let (ink, sec) = (ui.surface.text_color(), ui.surface.secondary_color());
    let dark = ui.ctx.theme.dark;
    let slot = ui.allocate(vec2(ui.available_width(), 64.0));
    let card = Rect { min: vec2(slot.min.x + 56.0, slot.min.y + 4.0), max: vec2(slot.max.x - 16.0, slot.max.y - 4.0) };
    let card_bg = if dark { Color::white(0.07) } else { Color::black(0.045) };
    let card_rim = if dark { Color::white(0.10) } else { Color::black(0.06) };
    ui.painter().fill(card, 16.0, card_bg);
    ui.painter().stroke(card, 16.0, 1.0, card_rim);

    if v.ready == Some(false) {
        let icon_at = vec2(card.min.x + 22.0, card.center().y);
        ui.painter().icon(icon_at, 18.0, Icon::Warning, sec);
        let l = ui.layout_text(
            "This recording can\u{2019}t be played.",
            &TextStyle::new(14.0).truncate((card.width() - 52.0).max(40.0)),
        );
        ui.painter().text(vec2(card.min.x + 40.0, card.center().y - l.size.y * 0.5), &l, sec);
        return;
    }
    if v.ready.is_none() {
        let l = ui.layout_text("Loading recording\u{2026}", &TextStyle::new(14.0));
        ui.painter().text(vec2(card.min.x + 16.0, card.center().y - l.size.y * 0.5), &l, sec);
        return;
    }
    let accent = ui.ctx.theme.accent;
    let c = vec2(card.min.x + 28.0, card.center().y);
    let button = Rect::from_center_size(c, Vec2::splat(38.0));
    let res = ui.interact(ui.make_id("voice play"), button, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    let playing = v.player.is_playing();
    if res.clicked && v.ready == Some(true) {
        ui.ctx.haptic(Feel::Tap);
        if playing { v.player.pause() } else { v.player.play() }
    }
    if let Some(n) = ui.access(res.id, rust_glass::accessibility::Role::Button, button) {
        n.label(if playing { "Pause" } else { "Play audio" });
    }
    let (dur, pos) = (v.player.duration_ms(), v.player.position_ms());
    let time = ui.layout_text(&format!("{} / {}", clock(pos), clock(dur)), &TextStyle::new(12.5).weight(Weight::Medium));
    let track_end = card.max.x - 14.0 - time.size.x - 10.0;
    let track = Rect { min: vec2(button.max.x + 12.0, card.center().y - 14.0), max: vec2(track_end.max(button.max.x + 24.0), card.center().y + 14.0) };
    let tres = ui.interact(ui.make_id("voice track"), track, Sense::Drag);
    if (tres.clicked || tres.held)
        && v.ready == Some(true)
        && let Some(at) = tres.pointer
    {
        v.player.seek_ms((dur as f32 * ((at.x - track.min.x) / track.width()).clamp(0.0, 1.0)) as u32);
    }
    let done = if dur > 0 { (pos as f32 / dur as f32).clamp(0.0, 1.0) } else { 0.0 };
    let mut p = ui.painter();
    p.fill(button.scale_from_center(k, k), Corner::Capsule, accent);
    p.icon(c, 16.0, if playing { Icon::Pause } else { Icon::Play }, Color::WHITE);
    let bar = Rect::from_min_size(vec2(track.min.x, card.center().y - 2.0), vec2(track.width(), 4.0));
    p.fill(bar, Corner::Capsule, ink.fade(0.14));
    let fill_w = (bar.width() * done).max(if done > 0.0 { 4.0 } else { 0.0 });
    p.fill(Rect::from_min_size(bar.min, vec2(fill_w, 4.0)), Corner::Capsule, accent);
    let thumb = vec2(bar.min.x + bar.width() * done, card.center().y);
    p.fill(Rect::from_center_size(thumb, Vec2::splat(10.0)), Corner::Capsule, accent);
    p.text(vec2(card.max.x - 14.0 - time.size.x, card.center().y - time.size.y * 0.5), &time, sec);
    if playing {
        ui.ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// The state of the Comment List.
#[derive(Default)]
pub(super) struct ListState {
    pub open: bool,
    pub folded: HashSet<usize>,
    pub menu: Option<AnnotId>,
}

// ------------------------------------------------------------------ data

/// The comments of the list and the navigator: no marks of Fill & Sign, no
/// unknown kinds, no replies.
pub fn is_listed(a: &Annot) -> bool {
    a.reply_to.is_none() && !a.kind.is_fill() && a.kind != Kind::Other && !(a.kind == Kind::Stamp && a.locked)
}

/// The thread of `root`: the comment, then every reply under it, in order.
pub fn thread(annots: &[Annot], root: &Annot) -> Vec<Annot> {
    let page = super::paint::on_page(annots, root.id.page);
    let mut ids = vec![root.id.index];
    let mut out = vec![root.clone()];
    for a in page {
        if a.reply_to.is_some_and(|r| ids.contains(&r)) {
            ids.push(a.id.index);
            out.push(a.clone());
        }
    }
    out
}

/// The root of the thread `a` is in.
pub fn root_of(annots: &[Annot], a: &Annot) -> Annot {
    let page = super::paint::on_page(annots, a.id.page);
    let mut cur = a.clone();
    while let Some(parent) = cur.reply_to.and_then(|r| page.iter().find(|x| x.id.index == r)) {
        cur = parent.clone();
    }
    cur
}

/// Days since 1970-01-01 to (year, month, day).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// "Today", "Yesterday", or "Dec 23, 2026".
pub fn date_label(time: i64, now: i64) -> String {
    if time <= 0 {
        return String::new();
    }
    let (day, today) = (time.div_euclid(86_400), now.div_euclid(86_400));
    if day == today {
        return "Today".into();
    }
    if day == today - 1 {
        return "Yesterday".into();
    }
    let (y, m, d) = civil(day);
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {d}, {y}", MONTHS[(m as usize - 1) % 12])
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The text of the page under the rectangles of a marked-text comment.
fn marked_text(glyphs: &PageGlyphs, a: &Annot) -> String {
    let mut s = String::new();
    for q in &a.quads {
        for g in &glyphs.glyphs {
            if q.contains(g.rect.center()) {
                s.push(g.ch);
            }
        }
    }
    s
}

// ------------------------------------------------------------------ a row

/// How a row sits in its thread.
#[derive(Clone, Copy)]
pub(super) struct RowOpts {
    pub first: bool,
    pub last: bool,
    /// In the panel: no snippet, no Reply link.
    pub panel: bool,
    pub reply_link: bool,
    pub end_of_page: bool,
}

/// What a row did.
#[derive(Default)]
pub(super) struct RowOut {
    pub open: bool,
    pub menu: Option<Rect>,
    pub reply: bool,
}

/// The avatar: a lavender disc whose lower right half is darker.
fn avatar(p: &mut Painter, c: Vec2) {
    let r = 16.0;
    p.fill(Rect::from_center_size(c, Vec2::splat(r * 2.0)), Corner::Capsule, Color::hex(0x9B80FF));
    let mut half = Path::new();
    half.arc(c, r, -FRAC_PI_4, PI).close();
    p.fill_path(&half, Color::hex(0x7460BF));
}

/// One comment of a thread.
pub(super) fn comment_row(ui: &mut Ui, a: &Annot, glyphs: Option<&PageGlyphs>, o: RowOpts) -> RowOut {
    let mut out = RowOut::default();
    let id = ui.make_id(("comment row", a.id.page, a.id.index));
    let width = ui.available_width();
    let text_w = (width - 56.0 - 16.0).max(60.0);
    let ink = ui.surface.text_color();
    let sec = ui.surface.secondary_color();
    let faint = ui.surface.tertiary_color();
    let accent = ui.ctx.theme.accent;
    let name = if a.author.trim().is_empty() { "Guest" } else { a.author.as_str() };
    let author = ui.layout_text(name, &TextStyle::new(16.0).weight(Weight::Semibold).truncate(200.0));
    let date = ui.layout_text(&date_label(a.time, now_secs()), &TextStyle::new(16.0));
    let snippet = (!o.panel && a.kind.is_markup() && a.reply_to.is_none())
        .then(|| glyphs.map(|g| marked_text(g, a)))
        .flatten();
    // The action line: always without text; in the list, for thread starters
    // without a snippet too.
    let action = a.text.trim().is_empty() || (!o.panel && snippet.is_none() && a.reply_to.is_none());
    let action_t = action.then(|| ui.layout_text(a.kind.action(), &TextStyle::new(14.5).italic()));
    let body =
        (!a.text.trim().is_empty()).then(|| ui.layout_text(&a.text, &TextStyle::new(16.0).wrap(text_w)));
    let mut h = 8.0 + author.size.y + date.size.y + 6.0;
    if snippet.is_some() {
        h += 12.0 + 20.0;
    }
    if let Some(t) = &action_t {
        h += if snippet.is_some() { 8.0 } else { 12.0 } + t.size.y;
    }
    if let Some(t) = &body {
        h += 16.0 + t.size.y;
    }
    h = h.max(64.0);
    let reply_h = 40.0;
    h += if o.reply_link {
        16.0 + reply_h + if o.end_of_page { 14.0 } else { 6.0 }
    } else if o.end_of_page {
        12.0
    } else {
        8.0
    };
    let rect = ui.allocate(vec2(width, h));
    let res = ui.interact(id, rect, Sense::Click);
    let k = flat_press(ui.ctx, &res);
    if res.clicked {
        out.open = true;
    }
    // The ⋮ button, 40 points, at the right.
    let more = Rect::from_center_size(vec2(rect.max.x - 36.0, rect.min.y + 8.0 + 24.0), Vec2::splat(40.0));
    let mr = ui.interact(id.with("more"), more, Sense::Click);
    if mr.clicked {
        out.menu = Some(more);
        ui.ctx.haptic(Feel::Tap);
        out.open = false;
    }
    {
        let sink = rect.scale_from_center(1.0, 1.0);
        let _ = (sink, k);
        let line = ui.surface.strong_fill_color();
        let mut p = ui.painter();
        let x = rect.min.x + 32.0;
        if !o.first {
            p.fill(Rect::from_min_size(vec2(x - 1.0, rect.min.y), vec2(2.0, 6.0)), 0.0, line);
        }
        if !o.last {
            p.fill(
                Rect::from_min_size(vec2(x - 1.0, rect.min.y + 50.0), vec2(2.0, (h - 50.0).max(0.0))),
                0.0,
                line,
            );
        }
        avatar(&mut p, vec2(x, rect.min.y + 28.0));
        let tx = rect.min.x + 56.0;
        p.text(vec2(tx, rect.min.y + 8.0), &author, ink);
        p.text(vec2(tx, rect.min.y + 8.0 + author.size.y), &date, faint);
        dots_icon(&mut p, more.center(), sec);
    }
    let mut y = rect.min.y + 8.0 + author.size.y + date.size.y + 6.0;
    let tx = rect.min.x + 56.0;
    if let Some(text) = &snippet {
        y += 12.0;
        let strip = Rect::from_min_size(vec2(tx, y), vec2(width - 56.0, 20.0));
        let t = ui.layout_text(text.trim(), &TextStyle::new(13.0).truncate(strip.width() - 8.0));
        let mut p = ui.painter();
        let m = p.add_mask(strip, 0.0, false, Default::default());
        p.with_mask(m, |p| {
            match a.kind {
                Kind::Highlight => p.fill(strip, 0.0, a.color().fade(a.opacity)),
                _ => p.fill(strip, 0.0, Color::white(0.9)),
            }
            let c = Color::BLACK;
            p.text(vec2(strip.min.x + 2.0, strip.center().y - t.size.y * 0.5), &t, c);
            let ly = if a.kind == Kind::Underline { strip.max.y - 3.0 } else { strip.center().y };
            if matches!(a.kind, Kind::Underline | Kind::StrikeOut) {
                p.line(vec2(strip.min.x, ly), vec2(strip.min.x + t.size.x + 4.0, ly), 2.0, a.color());
            }
        });
        y += 20.0;
    }
    if let Some(t) = &action_t {
        y += if snippet.is_some() { 8.0 } else { 12.0 };
        ui.painter().text(vec2(tx, y), t, sec);
        y += t.size.y;
    }
    if let Some(t) = &body {
        y += 16.0;
        ui.painter().text(vec2(tx, y), t, ink);
    }
    if o.reply_link {
        let ry = rect.max.y - (if o.end_of_page { 14.0 } else { 6.0 }) - reply_h;
        let rr = Rect::from_min_size(vec2(tx - 8.0, ry), vec2(76.0, reply_h));
        let r = ui.interact(id.with("reply"), rr, Sense::Click);
        let t = ui.layout_text("Reply", &TextStyle::new(15.0).weight(Weight::Semibold));
        let c = accent.fade(if r.held { 0.6 } else { 1.0 });
        ui.painter().text(vec2(tx, rr.center().y - t.size.y * 0.5), &t, c);
        if r.clicked {
            out.reply = true;
            out.open = false;
        }
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, rr) {
            n.label("Reply");
        }
    }
    out
}

/// Draws a vertical ellipsis in place of the horizontal one the library has:
/// three dots in a column. Used by the ⋮ buttons.
fn dots_icon(p: &mut Painter, c: Vec2, color: Color) {
    for dy in [-6.0, 0.0, 6.0] {
        p.fill(Rect::from_center_size(c + vec2(0.0, dy), Vec2::splat(3.4)), Corner::Capsule, color);
    }
}

impl Annotator {
    /// Opens the Comment List.
    pub fn open_comments(&mut self) {
        self.list.open = true;
    }

    /// Selects a comment and takes the reading to it.
    pub(super) fn open_comment(&mut self, a: &Annot, from_top: f32) {
        self.selected = Some(a.id);
        self.goto = Some(Goto { page: a.id.page, at: a.rect.min, from_top });
    }

    // ----- the comment list

    pub(super) fn comment_list(&mut self, ctx: &mut Context, area: Rect, host: &mut dyn EditHost) {
        let id = Id::new("annotate comment list");
        let open = self.list.open;
        let t = ctx.animate(id.with("show"), open as u32 as f32, Tuning::new(0.36, 0.92));
        if !open && t < 0.004 {
            return;
        }
        let annots = host.annots();
        let roots: Vec<&Annot> = annots.iter().filter(|a| is_listed(a)).collect();
        let screen = ctx.screen;
        let layer = ctx.layer(id, Order::Modal);
        ctx.interact(id.with("block"), screen, Rect::EVERYTHING, layer, Sense::Hover);
        let dark = ctx.theme.dark;
        {
            let (a, b) = if dark {
                (Color::rgb(0.07, 0.08, 0.18), Color::rgb(0.12, 0.09, 0.22))
            } else {
                (Color::rgb(0.80, 0.84, 0.95), Color::rgb(0.74, 0.77, 0.93))
            };
            let mut p = ctx.painter(layer, screen.expand(64.0));
            p.opacity = t.clamp(0.0, 1.0);
            p.gradient(screen.expand(64.0), 0.0, a, b, vec2(0.3, 1.0));
        }
        let rect = Rect { min: area.min + vec2(0.0, (1.0 - t) * 24.0), max: area.max };
        let mut ui = Ui::new(ctx, layer, id, rect);
        ui.surface = Surface::Content { dark };
        ui.opacity = t.clamp(0.0, 1.0);
        let title = match roots.len() {
            0 => "No comments".to_string(),
            1 => "1 comment thread".to_string(),
            n => format!("{n} comment threads"),
        };
        let mut back = false;
        ui.padded(vec2(12.0, 4.0), |ui| {
            ui.horizontal(|ui| {
                back = ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked;
                ui.space(10.0);
                let c = ui.surface.text_color();
                let tl = ui.layout_text(&title, &TextStyle::new(20.0).weight(Weight::Semibold));
                let r = ui.allocate(tl.size);
                ui.painter().text(r.min, &tl, c);
            });
        });
        let mut open_it: Option<Annot> = None;
        let mut reply_to: Option<Annot> = None;
        let mut menu: Option<(Annot, Rect)> = None;
        if roots.is_empty() {
            let h = rect.height() * 0.5;
            let c = vec2(rect.center().x, rect.min.y + h - 40.0);
            let (ink, sec) = (ui.surface.text_color(), ui.surface.secondary_color());
            let title = ui.layout_text("Get started", &TextStyle::new(17.0).weight(Weight::Semibold));
            let body = ui.layout_text(
                "Comments you add with the commenting tools show up here.",
                &TextStyle::new(17.0).wrap((rect.width() - 128.0).max(120.0)).align(TextAlign::Center),
            );
            let mut p = ui.painter();
            glyph_messages(&mut p, c - vec2(0.0, 64.0), sec);
            p.text(c + vec2(-title.size.x * 0.5, 10.0), &title, ink);
            p.text(c + vec2(-body.size.x * 0.5, 10.0 + title.size.y + 8.0), &body, sec);
        } else {
            let mut pages: Vec<usize> = roots.iter().map(|a| a.id.page).collect();
            pages.dedup();
            ScrollArea::new().id("comment list").fade(14.0, 20.0).hide_bars().insets(4.0, 24.0).show(
                &mut ui,
                |ui| {
                    ui.spacing = 0.0;
                    for (n, page) in pages.iter().enumerate() {
                        let folded = self.list.folded.contains(page);
                        // The page header folds its threads.
                        let hr = ui.allocate_response(
                            vec2(ui.available_width(), 44.0 + if n > 0 { 4.0 } else { 0.0 }),
                            Sense::Click,
                        );
                        if hr.clicked {
                            if folded {
                                self.list.folded.remove(page);
                            } else {
                                self.list.folded.insert(*page);
                            }
                        }
                        let turn = ui.ctx.animate_bool(hr.id.with("turn"), folded, Tuning::SMOOTH);
                        let ink = ui.surface.text_color();
                        let line = ui.surface.strong_fill_color();
                        let label = ui.layout_text(
                            &format!("Page {}", page + 1),
                            &TextStyle::new(15.0).weight(Weight::Semibold),
                        );
                        let mut p = ui.painter();
                        if n > 0 {
                            p.fill(
                                Rect::from_min_size(
                                    hr.rect.min + vec2(16.0, 0.0),
                                    vec2(hr.rect.width() - 32.0, 2.0),
                                ),
                                0.0,
                                line,
                            );
                        }
                        let cy = hr.rect.max.y - 22.0;
                        p.text(vec2(hr.rect.min.x + 16.0, cy - label.size.y * 0.5), &label, ink);
                        let chev = Rect::from_center_size(vec2(hr.rect.max.x - 34.0, cy), Vec2::splat(22.0));
                        let mut path = Path::new();
                        let a = 1.0 - 2.0 * turn;
                        path.move_to(chev.center() + vec2(-6.0, 3.0 * a))
                            .line_to(chev.center() + vec2(0.0, -3.0 * a))
                            .line_to(chev.center() + vec2(6.0, 3.0 * a));
                        p.stroke_path(
                            &path,
                            &rust_glass::path::Stroke::new(2.0)
                                .cap(rust_glass::path::LineCap::Round)
                                .join(rust_glass::path::LineJoin::Round),
                            ink,
                        );
                        if folded {
                            continue;
                        }
                        let glyphs = host.page_glyphs(*page);
                        let page_roots: Vec<&&Annot> = roots.iter().filter(|a| a.id.page == *page).collect();
                        for (ri, root) in page_roots.iter().enumerate() {
                            let rows = thread(&annots, root);
                            let last_root = ri + 1 == page_roots.len();
                            for (i, row) in rows.iter().enumerate() {
                                let last = i + 1 == rows.len();
                                let o = RowOpts {
                                    first: i == 0,
                                    last,
                                    panel: false,
                                    reply_link: last,
                                    end_of_page: last && last_root,
                                };
                                let out = comment_row(ui, row, glyphs.as_deref(), o);
                                if out.open {
                                    open_it = Some((***root).clone());
                                }
                                if let Some(m) = out.menu {
                                    menu = Some((row.clone(), m));
                                }
                                if out.reply {
                                    reply_to = Some((***root).clone());
                                }
                            }
                        }
                    }
                },
            );
        }
        // Back, from the button or the key.
        let escape =
            open && self.note.is_none() && self.list.menu.is_none() && ctx.input.take_key(Key::Escape);
        if (back || escape) && open {
            self.list.open = false;
        }
        if let Some(a) = open_it {
            self.list.open = false;
            self.open_comment(&a, 40.0);
        }
        if let Some(a) = reply_to {
            self.note = Some(NotePrompt {
                page: a.id.page,
                at: a.rect.min,
                selection: Vec::new(),
                reply_to: Some(a.id),
            });
            self.note_text.clear();
            self.note_focus = true;
        }
        if let Some((a, anchor)) = menu {
            self.list.menu = Some(a.id);
            ctx.set(id.with("menu anchor"), anchor);
            ctx.set_popup(id.with("menu"), true);
        }
        // The ⋮ menu: copy, edit, delete.
        let anchor: Rect = ctx
            .try_get(id.with("menu anchor"))
            .unwrap_or(Rect::from_center_size(rect.center(), Vec2::splat(40.0)));
        let target = self.list.menu.and_then(|m| annots.iter().find(|a| a.id == m).cloned());
        let mut act = None;
        popup(ctx, id.with("menu"), anchor, 230.0, |ui| {
            let Some(a) = &target else { return };
            if !a.text.trim().is_empty() && ui.add(MenuItem::new(tr("comments_copy_text")).icon(Icon::Copy)).clicked {
                act = Some(0);
            }
            if !a.text.trim().is_empty()
                && !a.locked
                && ui.add(MenuItem::new(tr("comments_edit")).icon(Icon::Pencil)).clicked
            {
                act = Some(1);
            }
            if !a.locked {
                menu_divider(ui);
                if ui.add(MenuItem::new(tr("common_delete")).icon(Icon::Trash).destructive()).clicked {
                    act = Some(2);
                }
            }
        });
        if let (Some(a), Some(act)) = (target, act) {
            match act {
                0 => ctx.copy_text(a.text.clone()),
                1 => {
                    self.list.open = false;
                    self.open_comment(&a, 80.0);
                    self.panel.editing = Some(a.id);
                    self.panel.edit_text = a.text.clone();
                }
                _ => {
                    host.delete(a.id);
                    if self.selected == Some(a.id) {
                        self.selected = None;
                    }
                }
            }
        }
    }

    // ----- the comment panel

    pub(super) fn comment_panel(
        &mut self,
        ctx: &mut Context,
        area: Rect,
        host: &mut dyn EditHost,
        map: &dyn PageMap,
    ) {
        let id = Id::new("annotate comment panel");
        let annots = host.annots();
        let current = self.selected.and_then(|s| annots.iter().find(|a| a.id == s)).cloned();
        let open = current.is_some() && self.tool.is_none() && !self.list.open;
        // The comment shown while it leaves.
        let shown = current.or_else(|| ctx.get::<Option<Annot>>(id.with("last")));
        ctx.set(id.with("last"), shown.clone());
        let Some(root_sel) = shown else { return };
        if self.panel.for_comment != Some(root_sel.id) {
            if self.panel.editing.is_some_and(|e| e != root_sel.id) {
                self.panel.editing = None;
            }
            self.panel.reply.clear();
            self.panel.palette = false;
            self.panel.voice = None;
            self.panel.for_comment = Some(root_sel.id);
        }
        let root = root_of(&annots, &root_sel);
        let rows = thread(&annots, &root);
        let can_edit = !root.locked && host.can_annotate();
        // Opens at 36 percent of the screen, 60 once the thread was scrolled.
        let scrolled: f32 = ctx.try_get::<f32>(id.with("scrolled")).unwrap_or(0.0);
        let portrait = ctx.screen.height() >= ctx.screen.width();
        let base = if portrait { 0.36 } else { 0.50 };
        let frac =
            ctx.animate(id.with("frac"), if scrolled > 1.0 { 0.60 } else { base }, Tuning::new(0.4, 0.9));
        let screen_h = ctx.screen.height();
        let height = (screen_h * frac).max(260.0) + if self.panel.palette { 120.0 } else { 0.0 };
        let d = Drawer { id, open, height, gap: 0.0, max_width: 620.0 };
        // The recording of a voice comment, for its player.
        if open && root.kind == Kind::Sound {
            if self.panel.voice.as_ref().is_none_or(|v| v.of != root.id) {
                self.panel.voice = Some(Voice { of: root.id, player: Player::new(), ready: None });
            }
            if let Some(v) = self.panel.voice.as_mut().filter(|v| v.ready.is_none()) {
                match host.sound_file(root.id) {
                    Some(Ok(path)) => v.ready = Some(v.player.open(&path).is_ok()),
                    Some(Err(_)) => v.ready = Some(false),
                    None => ctx.request_repaint_after(std::time::Duration::from_millis(60)),
                }
            }
        }
        if !open {
            self.panel.voice = None;
        }
        // Skip glyph lookup while closing so exit frames stay instant.
        let glyphs = if open { host.page_glyphs(root.id.page) } else { None };
        let list: Vec<&Annot> = annots.iter().filter(|a| is_listed(a)).collect();
        let pos = list.iter().position(|a| a.id == root.id);
        let mut nav: Option<isize> = None;
        let mut open_menu: Option<(Annot, Rect)> = None;
        let mut recolor: Option<Rgb> = None;
        let mut opacity: Option<f32> = None;
        let mut width: Option<f32> = None;
        let mut post = false;
        let mut save_edit = false;
        let mut cancel_edit = false;
        let panel = &mut self.panel;
        let sel_id = root_sel.id;
        let out = drawer::show(ctx, &d, |ui| {
            let ink = ui.surface.text_color();
            let sec = ui.surface.secondary_color();
            // Navigator: ‹ 1 of 3 ›, and the colour button at the right.
            let nav_rect = ui.allocate(vec2(ui.available_width(), 44.0));
            let n = list.len().max(1);
            let at = pos.map_or(1, |p| p + 1);
            let label = ui.layout_text(
                &format!("{} of {}", at, if pos.is_none() { n + 1 } else { n }),
                &TextStyle::new(15.0).weight(Weight::Semibold),
            );
            let c = nav_rect.center();
            let prev = Rect::from_center_size(vec2(c.x - 46.0, c.y), Vec2::splat(36.0));
            let next = Rect::from_center_size(vec2(c.x + 46.0, c.y), Vec2::splat(36.0));
            ui.painter().text(c - label.size * 0.5, &label, ink);
            for (r, icon, label, enabled, step) in [
                (prev, Icon::ChevronLeft, "Previous comment", pos.is_some_and(|p| p > 0), -1),
                (next, Icon::ChevronRight, "Next comment", pos.is_some_and(|p| p + 1 < n), 1),
            ] {
                let res = ui.interact(ui.make_id(label), r, Sense::Click);
                if res.clicked && enabled {
                    nav = Some(step);
                    ui.ctx.haptic(Feel::Tap);
                }
                if let Some(nd) = ui.access(res.id, rust_glass::accessibility::Role::Button, r) {
                    nd.label(label);
                }
                ui.painter().icon(r.center(), 18.0, icon, ink.fade(if enabled { 0.9 } else { 0.25 }));
            }
            // Subtle hairline separating the navigator from the thread.
            ui.painter().fill(
                Rect::from_min_size(
                    vec2(nav_rect.min.x + 16.0, nav_rect.max.y - 1.0),
                    vec2((nav_rect.width() - 32.0).max(0.0), 1.0),
                ),
                0.0,
                ink.fade(0.08),
            );
            let colorable = can_edit && !root.kind.is_note();
            if colorable {
                let r = Rect::from_center_size(vec2(nav_rect.max.x - 36.0, c.y), Vec2::splat(40.0));
                let res = ui.interact(ui.make_id("colour button"), r, Sense::Click);
                if res.clicked {
                    panel.palette = !panel.palette;
                }
                let on = ui.ctx.animate_bool(res.id.with("on"), panel.palette, Tuning::SMOOTH);
                let mut p = ui.painter();
                p.fill(r.shrink(2.0), 12.0, sec.fade(0.18 * on));
                p.fill(Rect::from_center_size(r.center(), Vec2::splat(20.0)), Corner::Capsule, root.color());
                p.stroke(
                    Rect::from_center_size(r.center(), Vec2::splat(20.0)),
                    Corner::Capsule,
                    1.0,
                    Color::black(0.12),
                );
            }
            if panel.palette && can_edit {
                ui.space(8.0);
                ui.padded(vec2(8.0, 0.0), |ui| {
                    if let Some(c) = pickers::color_grid(ui, root.rgb) {
                        recolor = Some(c);
                    }
                    if root.kind != Kind::FreeText && !root.kind.is_note() {
                        let mut o = root.opacity;
                        if pickers::opacity_slider(ui, recolor.unwrap_or(root.rgb), &mut o) {
                            opacity = Some(o);
                        }
                    }
                    if matches!(root.kind, Kind::Ink | Kind::Square | Kind::Circle) {
                        let t =
                            ui.layout_text("Line thickness", &TextStyle::new(15.0).weight(Weight::Semibold));
                        let r = ui.allocate(t.size + vec2(0.0, 4.0));
                        ui.painter().text(r.min + vec2(10.0, 2.0), &t, ink);
                        width = pickers::width_row(ui, root.width);
                    }
                });
                ui.space(6.0);
            }
            // The thread, and the reply box under it.
            let box_h = if can_edit { 66.0 } else { 6.0 };
            let room = (ui.available_height() - box_h).max(60.0);
            ScrollArea::new().id("comment thread").height(room).fade(8.0, 12.0).hide_bars().show(ui, |ui| {
                ui.spacing = 0.0;
                for (i, row) in rows.iter().enumerate() {
                    if panel.editing == Some(row.id) {
                        // Edit in place: a field, Cancel and Save.
                        ui.padded(vec2(16.0, 6.0), |ui| {
                            let mut text = std::mem::take(&mut panel.edit_text);
                            let fid = ui.make_id("edit field");
                            let bottom = ui.ctx.usable_area().max.y - 8.0;
                            let wrong = suggest::spelling(ui.ctx, fid, &mut text, bottom, true);
                            Field::new(fid, &mut text)
                                .squiggles(&wrong)
                                .style(TextStyle::new(16.0))
                                .newline()
                                .min_height(70.0)
                                .focus(true)
                                .show(ui);
                            panel.edit_text = text;
                            ui.space(6.0);
                            ui.horizontal_right(|ui| {
                                if ui.add(Button::new("Cancel")).clicked {
                                    cancel_edit = true;
                                }
                                ui.space(6.0);
                                if ui.add(Button::new("Save").prominent()).clicked {
                                    save_edit = true;
                                }
                            });
                        });
                        continue;
                    }
                    let o = RowOpts {
                        first: i == 0,
                        last: i + 1 == rows.len(),
                        panel: true,
                        reply_link: false,
                        end_of_page: i + 1 == rows.len(),
                    };
                    let out = comment_row(ui, row, glyphs.as_deref(), o);
                    if let Some(m) = out.menu {
                        open_menu = Some((row.clone(), m));
                    }
                    if row.kind == Kind::Sound
                        && let Some(v) = panel.voice.as_mut().filter(|v| v.of == row.id)
                    {
                        voice_row(ui, v);
                    }
                }
                ui.space(4.0);
            });
            let scrolled_y = off_y(ui, "comment thread");
            ui.ctx.set(id.with("scrolled"), scrolled_y);
            if can_edit {
                // The reply box: a soft rounded filled well, Send button once typed.
                ui.padded(vec2(16.0, 8.0), |ui| {
                    let w = ui.available_width();
                    let rect = ui.allocate(vec2(w, 44.0));
                    let dark = ui.ctx.theme.dark;
                    let fill = if dark { Color::white(0.08) } else { Color::black(0.05) };
                    let rim = if dark { Color::white(0.11) } else { Color::black(0.08) };
                    ui.painter().fill(rect, Corner::Capsule, fill);
                    ui.painter().stroke(rect, Corner::Capsule, 1.0, rim);
                    let typed = !panel.reply.trim().is_empty();
                    let inner = Rect {
                        min: rect.min + vec2(16.0, 0.0),
                        max: rect.max - vec2(if typed { 48.0 } else { 16.0 }, 0.0),
                    };
                    let mut text = std::mem::take(&mut panel.reply);
                    ui.in_rect(ui.make_id("reply box"), inner, |ui| {
                        let fid = ui.make_id("reply field");
                        let bottom = rect.min.y - 8.0;
                        let wrong = if open && !text.is_empty() {
                            suggest::spelling(ui.ctx, fid, &mut text, bottom, true)
                        } else {
                            std::sync::Arc::new(Vec::new())
                        };
                        Field::new(fid, &mut text)
                            .squiggles(&wrong)
                            .hint("Reply")
                            .style(TextStyle::new(15.5))
                            .newline()
                            .min_height(inner.height())
                            .centered()
                            .show(ui);
                    });
                    panel.reply = text;
                    if typed {
                        let accent = ui.ctx.theme.accent;
                        let r = Rect::from_center_size(
                            vec2(rect.max.x - 22.0, rect.center().y),
                            Vec2::splat(34.0),
                        );
                        let res = ui.interact(ui.make_id("post reply"), r, Sense::Click);
                        let k = flat_press(ui.ctx, &res);
                        ui.painter().fill(r.scale_from_center(k, k), Corner::Capsule, accent);
                        bar::face_draw(ui, r.center(), 17.0, Face::Mark(Mark::Send), Color::WHITE);
                        if res.clicked {
                            post = true;
                            ui.ctx.haptic(Feel::Tap);
                        }
                    }
                });
            }
        });
        // What the panel asked for.
        if let Some(step) = nav {
            let to = pos.and_then(|p| list.get((p as isize + step).max(0) as usize)).map(|a| (*a).clone());
            if let Some(a) = to {
                self.open_comment(&a, 80.0);
            }
        }
        if let Some(c) = recolor {
            host.edit(sel_id, Edit::Color(c));
        }
        if let Some(o) = opacity
            && !ctx.input.down
        {
            host.edit(sel_id, Edit::Opacity(o));
        }
        if let Some(w) = width {
            host.edit(sel_id, Edit::Width(w));
        }
        if post && let Some(a) = Some(root.clone()) {
            let text = std::mem::take(&mut self.panel.reply);
            host.reply(a.id, text.trim(), self.prefs.author_name().unwrap_or_default());
        }
        if save_edit && let Some(e) = self.panel.editing.take() {
            host.edit(e, Edit::Text(std::mem::take(&mut self.panel.edit_text)));
        }
        if cancel_edit {
            self.panel.editing = None;
        }
        // The ⋮ menu of a row.
        if let Some((a, r)) = open_menu {
            self.panel_menu = Some(a.id);
            ctx.set(id.with("menu anchor"), r);
            ctx.set_popup(id.with("menu"), true);
        }
        let anchor: Rect = ctx
            .try_get(id.with("menu anchor"))
            .unwrap_or(Rect::from_center_size(area.center(), Vec2::splat(40.0)));
        let target = self.panel_menu.and_then(|m| annots.iter().find(|a| a.id == m).cloned());
        let mut act = None;
        popup(ctx, id.with("menu"), anchor, 230.0, |ui| {
            let Some(a) = &target else { return };
            if !a.text.trim().is_empty() && ui.add(MenuItem::new(tr("comments_copy_text")).icon(Icon::Copy)).clicked {
                act = Some(0);
            }
            if can_edit && !a.locked {
                let label = if a.text.trim().is_empty() && a.reply_to.is_none() {
                    tr("comments_add")
                } else {
                    tr("comments_edit")
                };
                if ui.add(MenuItem::new(label).icon(Icon::Pencil)).clicked {
                    act = Some(1);
                }
                menu_divider(ui);
                if ui.add(MenuItem::new(tr("common_delete")).icon(Icon::Trash).destructive()).clicked {
                    act = Some(2);
                }
            }
        });
        if let (Some(a), Some(act)) = (target, act) {
            match act {
                0 => ctx.copy_text(a.text.clone()),
                1 => {
                    self.panel.editing = Some(a.id);
                    self.panel.edit_text = a.text.clone();
                }
                _ => {
                    host.delete(a.id);
                    if self.selected == Some(a.id) || root.id == a.id {
                        self.selected = None;
                    }
                }
            }
        }
        if out.pulled || out.escape {
            self.selected = None;
        }
        let _ = map;
    }
}

/// The vertical scroll offset of the area `id`, for the panel to grow once
/// its thread was scrolled.
fn off_y(ui: &mut Ui, id: &'static str) -> f32 {
    rust_glass::widgets::scroll::scroll_offset(ui, id).y
}

/// A speech bubble pair: the empty list's picture.
fn glyph_messages(p: &mut Painter, c: Vec2, color: Color) {
    let mut path = Path::new();
    let r = Rect::from_center_size(c, vec2(56.0, 44.0));
    path.rect(r.shrink(0.0));
    let pen = rust_glass::path::Stroke::new(3.0).join(rust_glass::path::LineJoin::Round);
    p.stroke_path(&path, &pen, color.fade(0.5));
    for dy in [-8.0, 0.0, 8.0] {
        p.fill(Rect::from_center_size(c + vec2(0.0, dy), vec2(30.0, 3.0)), Corner::Capsule, color.fade(0.5));
    }
}
