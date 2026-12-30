//! What the tools put above the canvas: the top bar and sub-toolbar of the
//! active tool, the pickers that grow out of it, the bar for a note, the text
//! being typed on a page, the dialog that asks for the author's name, and the
//! hint that says how a tool works.

use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::dialog::modal;
use rust_glass::widgets::popup::popup;

use super::bar::{self, Face, Item, Top};
use super::commit::{NotePrompt, TextPrompt};
use super::glyph::Mark;
use super::host::{EditHost, PageMap};
use super::model::*;
use super::pickers;
use super::suggest;
use super::tools::*;
use super::{Annotator, Chrome, Goto};
use crate::kit::field::Field;

/// Whether typed form values are offered again, put in the context by the
/// app (Settings).
pub const SUGGESTIONS: &str = "pref suggestions";
/// The toast button that opens the Signatures sheet.
const DETAILS: &str = "signature details";

/// What to say on opening a signed document (as Kotlin's
/// `announceSignatures`), or `None` when nothing is signed.
pub(super) fn signature_notice(sigs: &[SigInfo]) -> Option<String> {
    let signed: Vec<&SigInfo> = sigs.iter().filter(|s| s.status != SigStatus::Unsigned).collect();
    if signed.is_empty() {
        return None;
    }
    let one = (signed.len() == 1).then(|| signed[0]);
    let who = one.map(|s| s.signer.trim()).filter(|s| !s.is_empty());
    Some(if signed.iter().any(|s| s.status == SigStatus::Invalid) {
        match one {
            Some(_) => "This document\u{2019}s signature is invalid.".into(),
            None => "At least one signature in this document is invalid.".into(),
        }
    } else if signed.iter().all(|s| s.status == SigStatus::Valid) {
        match (one, who) {
            (Some(_), Some(n)) => format!("Signed by {n}. The signature is valid."),
            (Some(_), None) => "Signed by an unknown signer. The signature is valid.".into(),
            _ => format!("All {} signatures are valid.", signed.len()),
        }
    } else {
        match (one, who) {
            (Some(_), Some(n)) => {
                format!("Signed by {n}. The document hasn\u{2019}t changed since, but the signer isn\u{2019}t verified.")
            }
            (Some(_), None) => "Signed by an unknown signer. The document hasn\u{2019}t changed since, but the signer isn\u{2019}t verified.".into(),
            _ => "Signed. Some of the signers aren\u{2019}t verified.".into(),
        }
    })
}

pub(super) const BLOCKED: &str = "This tool is not available due to the document's security settings.";

fn picker_id(which: &'static str) -> Id {
    Id::new(("annotate picker", which))
}

impl Annotator {
    /// Whether something of the tools would use a Back press.
    pub(crate) fn has_back_work(&self) -> bool {
        self.tool.is_some()
            || self.note.is_some()
            || self.text.is_some()
            || self.author_open
            || self.list.open
            || self.selected.is_some()
            || self.field_edit.is_some()
            || self.pad.is_some()
    }

    // ----- starting and leaving tools

    /// Starts `tool`, or leaves it when it is the one on.
    pub(super) fn start_tool(&mut self, ctx: &mut Context, host: &mut dyn EditHost, tool: Tool) {
        if self.tool == Some(tool) {
            self.leave(host);
            return;
        }
        let allowed = match tool {
            Tool::FillSign => host.can_annotate() || host.can_fill_forms(),
            _ => host.can_annotate(),
        };
        if !allowed {
            let why = host.read_only().unwrap_or_else(|| BLOCKED.to_string());
            ctx.toast(Some(Icon::Warning), why);
            return;
        }
        if self.tool.is_some() {
            self.leave(host);
        }
        self.tool = Some(tool);
        self.last_tool = Some(tool);
        self.selected = None;
        self.close_pickers(ctx);
        self.show_hint(ctx, tool);
        if tool == Tool::Draw && self.prefs.snap && self.prefs.show_snap_hint() {
            ctx.toast(Some(Icon::Check), "Snap to shape on");
        }
        // The first time a tool is used with no name set, ask for it (not
        // for the palette's own: it asks when a note is added).
        if !self.prefs.author_asked && self.prefs.author.is_empty() && !tool.in_markup() {
            self.author_open = true;
        }
    }

    /// Markup's sub-tool changes while Markup stays on.
    pub(super) fn switch_markup(&mut self, ctx: &mut Context, kind: MarkupKind) {
        self.tool = Some(Tool::Markup(kind));
        self.last_tool = self.tool;
        self.markup.rects.clear();
        self.close_pickers(ctx);
        self.show_hint(ctx, Tool::Markup(kind));
    }

    fn show_hint(&mut self, ctx: &mut Context, tool: Tool) {
        if self.prefs.show_hint(tool.title()) {
            self.hint.show(tool.hint(), ctx.time);
        } else {
            self.hint.clear();
        }
    }

    fn close_pickers(&mut self, ctx: &mut Context) {
        for w in ["color", "width", "size", "eraser"] {
            ctx.set_popup(picker_id(w), false);
        }
    }

    /// Whether the tool on is Markup's (or the one leaving was).
    fn in_markup(&self) -> bool {
        self.tool.or(self.last_tool).is_some_and(Tool::in_markup)
    }

    /// Leaves the tool: Draw adds its strokes, a text being typed is placed.
    pub(crate) fn leave(&mut self, host: &mut dyn EditHost) {
        let Some(tool) = self.tool else { return };
        match tool {
            Tool::Draw => self.commit_ink(host, self.clock),
            Tool::Text | Tool::FillSign => {
                self.finish_text(host);
                self.fill.sign_panel = false;
                self.fill.palette = false;
                self.fill.pending = None;
                self.fill_pending_scribble = None;
                self.cert.placing = false;
                self.cert.drag = None;
            }
            _ => {}
        }
        self.text_fill = false;
        self.note = None;
        self.note_text.clear();
        self.text = None;
        self.text_text.clear();
        self.tool = None;
        self.hint.clear();
    }

    /// Places the text being typed as a text box.
    fn finish_text(&mut self, host: &mut dyn EditHost) {
        if let Some(prompt) = self.text.take() {
            let text = std::mem::take(&mut self.text_text);
            let size = self.page_size_of(prompt.page);
            if std::mem::take(&mut self.text_fill) {
                self.place_fill_text(host, prompt.page, prompt.at, &text);
            } else {
                self.commit_text(host, prompt.page, prompt.at, size, &text);
            }
        }
        self.text_text.clear();
    }

    /// The size of a page, as the last frame knew it.
    pub(super) fn page_size_of(&self, page: usize) -> Vec2 {
        self.page_sizes.get(page).copied().unwrap_or(vec2(612.0, 792.0))
    }

    // ----- taps of the Comment and Text tools

    pub(super) fn comment_tap(&mut self, mode: CommentMode, page: usize, at: Vec2, _now: f64) {
        match mode {
            CommentMode::Text => {
                self.note = Some(NotePrompt { page, at, selection: Vec::new(), reply_to: None });
                self.note_text.clear();
                self.note_focus = true;
            }
            CommentMode::Voice => self.voice_start = Some((page, at)),
        }
    }

    pub(super) fn text_tap(&mut self, page: usize, at: Vec2) {
        // A tap while text is being typed places it, then starts the next.
        self.pending_text_start = Some(TextPrompt { page, at });
    }

    // ----- the frame

    /// The tools' bars, pickers and prompts above the canvas.
    pub(crate) fn chrome(
        &mut self,
        ctx: &mut Context,
        info: &Chrome,
        map: &dyn PageMap,
        host: &mut dyn EditHost,
    ) {
        self.clock = ctx.time;
        self.page_sizes.clear();
        self.page_sizes.extend((0..map.page_count()).map(|p| map.page_size(p)));
        if let Some(t) = self.queued_tool.take() {
            self.start_tool(ctx, host, t);
        }
        // A tap of the Text tool: place what was typed, start a new box.
        if let Some(p) = self.pending_text_start.take() {
            let fill = self.text_fill;
            self.finish_text(host);
            self.text_fill = fill;
            self.text = Some(p);
            self.text_text.clear();
            self.text_focus = true;
        }
        self.flush_toasts(ctx);
        self.suggest_on = ctx.try_get(Id::new(SUGGESTIONS)).unwrap_or(true);
        self.announce_signatures(ctx, host);

        let on = self.tool.is_some();
        let appear = ctx.animate(Id::new("annotate bars"), on as u32 as f32, Tuning::new(0.42, 1.0));
        if !on && appear < 0.003 {
            self.last_tool = None;
        }
        if let Some(tool) = self.tool.or(self.last_tool)
            && appear > 0.002
            && !tool.in_markup()
            && tool != Tool::FillSign
        {
            self.bars(ctx, info, host, tool, appear);
        }
        // Markup: the palette takes the bottom bar's place.
        if info.mode > 0.002 || self.in_markup() {
            self.markup_chrome(ctx, info, map, host);
            self.edit_menu(ctx, map, host);
        }
        self.field_ui(ctx, info, map, host);
        self.fill_menu(ctx, map, host, info);
        self.fill_add_menu(ctx, map, host);
        self.sign_panel(ctx, host);
        self.signature_pad(ctx, host);
        self.digital_ui(ctx, info, host);
        self.comment_panel(ctx, info.area, host, map);
        self.comment_list(ctx, info.area, host);
        self.note_bar(ctx, host);
        self.text_entry(ctx, map, host);
        self.author_dialog(ctx);
        self.voice_ui(ctx, host);
        self.hint.draw(ctx, info.area);

        // Back, or Escape that nothing above took.
        let escape = self.has_back_work() && ctx.input.take_key(Key::Escape);
        if (escape || self.back_pressed) && self.has_back_work() {
            self.back_pressed = false;
            if self.author_open {
                self.author_open = false;
            } else if self.list.open {
                self.list.open = false;
            } else if self.note.is_some() {
                self.note = None;
                self.note_text.clear();
            } else if self.text.is_some() {
                self.finish_text(host);
            } else if self.tool.is_some() {
                self.leave(host);
            } else {
                self.selected = None;
            }
        }
        self.back_pressed = false;
    }

    /// The top bar, the sub-toolbar and the pickers of `tool`.
    fn bars(&mut self, ctx: &mut Context, info: &Chrome, host: &mut dyn EditHost, tool: Tool, appear: f32) {
        let can_undo = (tool == Tool::Draw && self.draw.can_undo()) || host.undo_label().is_some();
        let can_redo = (tool == Tool::Draw && self.draw.can_redo()) || host.redo_label().is_some();
        let top = Top {
            title: info.title,
            subtitle: info.subtitle,
            back: matches!(tool, Tool::Comment(_)),
            can_undo,
            can_redo,
        };
        let out = bar::top_bar(ctx, info.area, Id::new("annotate top"), &top, appear);
        if out.done {
            self.leave(host);
        }
        if out.undo {
            if tool == Tool::Draw && self.draw.can_undo() {
                if self.draw.undo() {
                    host.undo();
                }
            } else if let Some(label) = host.undo_label() {
                host.undo();
                ctx.toast(Some(Icon::Check), format!("{label} undone"));
            }
        }
        if out.redo {
            if tool == Tool::Draw && self.draw.can_redo() {
                if self.draw.redo() {
                    host.redo();
                }
            } else if let Some(label) = host.redo_label() {
                host.redo();
                ctx.toast(Some(Icon::Check), format!("{label} redone"));
            }
        }

        let color_id = picker_id("color");
        let width_id = picker_id("width");
        let size_id = picker_id("size");
        let mark = |m| Face::Mark(m);
        let (style, _) = match tool {
            Tool::Markup(k) => (Some(k.style()), ()),
            Tool::Draw => (Some(Style::Ink), ()),
            Tool::Text => (Some(Style::FreeText), ()),
            _ => (None, ()),
        };
        let dot_rgb = style.map_or(0, |s| self.prefs.color(s));
        let items: Vec<Item> = match tool {
            Tool::Markup(k) => vec![
                Item::Tool {
                    face: mark(Mark::Highlighter),
                    label: "Highlight",
                    on: k == MarkupKind::Highlight,
                },
                Item::Tool {
                    face: mark(Mark::Underline),
                    label: "Underline",
                    on: k == MarkupKind::Underline,
                },
                Item::Tool {
                    face: mark(Mark::Strikethrough),
                    label: "Strikethrough",
                    on: k == MarkupKind::Strike,
                },
                Item::Divider,
                Item::Dot { rgb: dot_rgb, label: "Colour", popup: Some(color_id) },
            ],
            Tool::Draw => vec![
                Item::Tool { face: mark(Mark::PenLine), label: "Draw freeform", on: !self.draw.erasing },
                Item::Tool { face: mark(Mark::Eraser), label: "Eraser", on: self.draw.erasing },
                Item::Divider,
                if self.draw.erasing {
                    Item::Prop { face: mark(Mark::Eraser), label: "Eraser size", popup: Some(picker_id("eraser")) }
                } else {
                    Item::Prop { face: mark(Mark::Weights), label: "Line thickness", popup: Some(width_id) }
                },
                Item::Dot { rgb: dot_rgb, label: "Colour", popup: Some(color_id) },
                Item::Divider,
                Item::Tool { face: mark(Mark::Shapes), label: "Snap to shape", on: self.prefs.snap },
            ],
            Tool::Comment(m) => vec![
                Item::Tool { face: mark(Mark::Comment), label: "Text comment", on: m == CommentMode::Text },
                Item::Tool { face: mark(Mark::Mic), label: "Voice comment", on: m == CommentMode::Voice },
            ],
            Tool::Text => vec![
                Item::Tool { face: mark(Mark::Type), label: "Text", on: true },
                Item::Divider,
                Item::Prop { face: mark(Mark::TextSize), label: "Text size", popup: Some(size_id) },
                Item::Dot { rgb: dot_rgb, label: "Colour", popup: Some(color_id) },
            ],
            // Fill & Sign has the viewer's bars, Markup's palette has its own.
            Tool::FillSign | Tool::Select => Vec::new(),
        };
        // The note bar takes the foot of the screen: the sub-toolbar steps
        // aside while it is there.
        let aside =
            ctx.animate_bool(Id::new("annotate sub aside"), self.note.is_some(), Tuning::new(0.34, 1.0));
        let bar_out =
            bar::sub_bar(ctx, info.area, Id::new("annotate sub bar"), &items, appear * (1.0 - aside));
        if let Some(i) = bar_out.tapped {
            self.bar_tap(ctx, host, tool, &items, i);
        }

        // The pickers grow out of their buttons.
        for (i, item) in items.iter().enumerate() {
            let Some(rect) = bar_out.rects.get(i).copied() else { continue };
            match item {
                Item::Dot { popup: Some(id), .. } => {
                    let anchor = Rect::from_center_size(rect.center(), Vec2::splat(34.0));
                    let with_opacity = tool != Tool::Text;
                    let Some(style) = style else { continue };
                    let (rgb, mut opacity) = self.prefs.style(style);
                    let title = style.picker_title();
                    let mut chosen = None;
                    let mut moved = false;
                    popup(ctx, *id, anchor, pickers::WIDTH, |ui| {
                        let (c, m) =
                            pickers::color_picker(ui, title, rgb, with_opacity.then_some(&mut opacity));
                        chosen = c;
                        moved = m;
                    });
                    if let Some(c) = chosen {
                        self.prefs.set_color(style, c);
                    }
                    if moved {
                        self.prefs.set_opacity(style, opacity);
                    }
                }
                Item::Prop { popup: Some(id), .. } => {
                    let anchor = Rect::from_center_size(rect.center(), Vec2::splat(40.0));
                    if tool == Tool::Draw && self.draw.erasing {
                        let mut radius = self.prefs.eraser_radius;
                        popup(ctx, *id, anchor, pickers::WIDTH, |ui| {
                            pickers::eraser_picker(ui, &mut radius);
                        });
                        self.prefs.eraser_radius = radius;
                    } else if tool == Tool::Draw {
                        let current = self.prefs.ink_width;
                        let mut chosen = None;
                        popup(ctx, *id, anchor, pickers::WIDTH, |ui| {
                            chosen = pickers::width_picker(ui, current)
                        });
                        if let Some(w) = chosen {
                            self.prefs.ink_width = w;
                        }
                    } else {
                        let mut size = self.prefs.text_size;
                        popup(ctx, *id, anchor, pickers::WIDTH, |ui| {
                            pickers::size_picker(ui, &mut size);
                        });
                        self.prefs.text_size = size;
                    }
                }
                _ => {}
            }
        }
    }

    fn bar_tap(&mut self, ctx: &mut Context, host: &mut dyn EditHost, tool: Tool, items: &[Item], i: usize) {
        match (tool, items[i]) {
            (_, Item::Dot { popup: Some(id), .. }) | (_, Item::Prop { popup: Some(id), .. }) => {
                let open = ctx.popup_open(id);
                self.close_pickers(ctx);
                if !open {
                    ctx.set_popup(id, true);
                }
            }
            (Tool::Markup(_), Item::Tool { label, .. }) => {
                let kind = match label {
                    "Underline" => MarkupKind::Underline,
                    "Strikethrough" => MarkupKind::Strike,
                    _ => MarkupKind::Highlight,
                };
                self.switch_markup(ctx, kind);
            }
            (Tool::Draw, Item::Tool { label: "Eraser", .. }) => {
                self.draw.erasing = true;
                ctx.toast(Some(Icon::Check), "Eraser: drag over a stroke to remove it");
            }
            (Tool::Draw, Item::Tool { label: "Draw freeform", .. }) => self.draw.erasing = false,
            (Tool::Draw, Item::Tool { label: "Snap to shape", .. }) => {
                self.prefs.snap = !self.prefs.snap;
                ctx.toast(
                    Some(Icon::Check),
                    if self.prefs.snap { "Snap to shape on" } else { "Snap to shape off" },
                );
            }
            (Tool::Comment(_), Item::Tool { label, .. }) => {
                let mode = if label == "Voice comment" { CommentMode::Voice } else { CommentMode::Text };
                self.tool = Some(Tool::Comment(mode));
                self.last_tool = self.tool;
                self.note = None;
            }
            _ => {}
        }
    }

    /// On opening a signed document: whether its signatures hold, with the
    /// details a tap away.
    fn announce_signatures(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        if ctx.toast_taken(DETAILS) {
            self.open_signatures();
        }
        if self.announced || !host.signatures_settled() {
            return;
        }
        let sigs = host.signatures();
        if sigs.is_empty() {
            return;
        }
        self.announced = true;
        if let Some(text) = signature_notice(&sigs) {
            let bad = sigs.iter().any(|s| s.status == SigStatus::Invalid);
            let icon = if bad { Icon::Warning } else { Icon::Check };
            ctx.toast_with_action(Some(icon), text, "Details", DETAILS);
        }
    }

    // ----- the note bar

    /// The bar for a note or a reply: a field over the keyboard, a microphone
    /// and Post.
    fn note_bar(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        let id = Id::new("annotate note bar");
        let open = self.note.is_some();
        let t = ctx.animate(id.with("rise"), open as u32 as f32, Tuning::new(0.4, 1.0));
        if !open && t < 0.004 {
            return;
        }
        // While it leaves, the prompt is gone; its look stays.
        let prompt = self.note.clone().or_else(|| ctx.get::<Option<NotePrompt>>(id.with("last")));
        ctx.set(id.with("last"), prompt.clone());
        let Some(prompt) = prompt else { return };
        let usable = ctx.usable_area();
        let w = (usable.width() - 16.0).min(560.0);
        let h: f32 = ctx.try_get(id.with("h")).unwrap_or(104.0);
        let bottom = usable.max.y - 8.0;
        let rect = Rect::from_min_size(
            vec2(usable.center().x - w * 0.5, bottom - h + (1.0 - t) * (h + 40.0)),
            vec2(w, h),
        );
        let layer = ctx.layer(id, if self.list.open { Order::Popup } else { Order::Bar });
        // A tap above the bar cancels.
        let mut cancel = false;
        if open {
            cancel = ctx
                .interact(id.with("catch"), Rect::EVERYTHING, Rect::EVERYTHING, layer, Sense::Click)
                .clicked;
        }
        ctx.interact(id.with("block"), rect, Rect::EVERYTHING, layer, Sense::Hover);
        let mut g = Glass::new(rect, Corner::Radius(28.0), ctx.theme.thick).presence(t.clamp(0.0, 1.0));
        let a = ctx.prepare_glass(id, &mut g, false);
        ctx.painter(layer, Rect::EVERYTHING).glass(&g);
        let mut ui = Ui::new(ctx, layer, id, rect.shrink2(vec2(18.0, 8.0)));
        ui.surface = a.surface();
        ui.opacity = t.clamp(0.0, 1.0);
        ui.max_rect.max.y = 1.0e5;
        let hint = if prompt.reply_to.is_some() { "Write a reply" } else { "Write a note" };
        let mut text = std::mem::take(&mut self.note_text);
        let field_id = ui.make_id("field");
        ui.space(6.0);
        let wrong = suggest::spelling(ui.ctx, field_id, &mut text, rect.min.y - 8.0, open);
        let _ = Field::new(field_id, &mut text)
            .hint(hint)
            .style(TextStyle::new(17.0))
            .newline()
            .min_height(26.0)
            .focus(open && self.note_focus)
            .squiggles(&wrong)
            .show(&mut ui);
        self.note_focus = false;
        ui.space(2.0);
        let blank = text.trim().is_empty();
        let mut post = false;
        let mut mic = false;
        ui.horizontal_right(|ui| {
            let accent = ui.ctx.theme.accent;
            post = bar::flat_button(ui, Face::Mark(Mark::Send), "Post", !blank, Some(accent)).clicked;
            let can_mic = prompt.reply_to.is_none() && prompt.selection.is_empty();
            if can_mic {
                ui.space(2.0);
                let r = ui.allocate(vec2(1.0, 22.0));
                let c = ui.surface.fill_color();
                ui.painter().fill(r, 0.0, c);
                ui.space(2.0);
                mic =
                    bar::flat_button(ui, Face::Mark(Mark::Mic), "Record voice comment", blank, None).clicked;
            }
        });
        let used = ui.used().height() + 20.0;
        self.note_text = text;
        if (used - h).abs() > 0.5 {
            ctx.set(id.with("h"), used);
            ctx.request_relayout();
        }
        if post && open {
            let text = std::mem::take(&mut self.note_text);
            self.commit_note(host, &prompt, &text);
            self.note = None;
        } else if mic && open {
            self.note = None;
            self.note_text.clear();
            self.voice_start = Some((prompt.page, prompt.at));
        } else if cancel {
            self.note = None;
            self.note_text.clear();
        }
    }

    // ----- text on the page

    /// The text of the Text tool as it is typed, at the place that was
    /// tapped. A tap anywhere else places it.
    fn text_entry(&mut self, ctx: &mut Context, map: &dyn PageMap, host: &mut dyn EditHost) {
        let Some(prompt) = self.text.clone() else { return };
        let id = Id::new("annotate text entry");
        let layer = ctx.layer(id, Order::Bar);
        let scale = map.scale(prompt.page);
        let at = map.to_screen(prompt.page, prompt.at);
        let (size_pt, rgb) = if self.text_fill {
            (self.prefs.fill_size, self.prefs.fill_color)
        } else {
            (self.prefs.text_size, self.prefs.color(Style::FreeText))
        };
        let size = size_pt * scale;
        let color = color_of(rgb);
        let usable = ctx.usable_area();
        let w = (usable.max.x - at.x - 8.0).clamp(80.0, 320.0);
        let h: f32 = ctx.try_get(id.with("h")).unwrap_or(size * 1.4 + 8.0);
        let top = at.y.min(usable.max.y - h - 8.0).max(usable.min.y);
        let rect = Rect::from_min_size(vec2(at.x.min(usable.max.x - w - 8.0).max(8.0), top), vec2(w, h));
        // A tap anywhere else places the text.
        let catch = ctx.interact(id.with("catch"), Rect::EVERYTHING, Rect::EVERYTHING, layer, Sense::Click);
        ctx.interact(id.with("block"), rect, Rect::EVERYTHING, layer, Sense::Hover);
        let mut ui = Ui::new(ctx, layer, id, rect.shrink(4.0));
        ui.max_rect.max.y = 1.0e5;
        ui.painter().fill(rect, 4.0, Color::white(0.6));
        let mut text = std::mem::take(&mut self.text_text);
        let field_id = ui.make_id("field");
        let bottom = ui.ctx.usable_area().max.y - 8.0;
        let wrong = suggest::spelling(ui.ctx, field_id, &mut text, bottom, true);
        let _ = Field::new(field_id, &mut text)
            .squiggles(&wrong)
            .hint("Add text")
            .hint_ink(color.fade(0.5))
            .ink(color)
            .caret_color(ui.ctx.theme.accent)
            .style(TextStyle::new(size.max(8.0)))
            .newline()
            .focus(self.text_focus)
            .show(&mut ui);
        self.text_focus = false;
        let used = ui.used().height() + 8.0;
        self.text_text = text;
        // The keyboard came up: the page rises so the box stays where it is
        // on the page, clear of the keyboard and the suggestion row (Reveal).
        let revealed_key = id.with("revealed");
        let up = ctx.keyboard_height > 1.0;
        let revealed: bool = ctx.try_get(revealed_key).unwrap_or(false);
        if up && !revealed {
            let view = map.view();
            let shift = super::reveal::reveal_scroll(
                at.y + h - view.min.y,
                view.height(),
                (view.max.y - usable.max.y).max(0.0),
                56.0,
                f32::MAX,
            );
            if shift > 0.5 {
                self.goto = Some(Goto { page: prompt.page, at: prompt.at, from_top: at.y - view.min.y - shift });
            }
            ctx.set(revealed_key, true);
        } else if !up && revealed {
            ctx.set(revealed_key, false);
        }
        if (used - h).abs() > 0.5 {
            ctx.set(id.with("h"), used);
            ctx.request_relayout();
        }
        if catch.clicked {
            self.finish_text(host);
        }
    }

    // ----- voice comments

    /// The voice sheet of a voice comment. It records a WAV (a mock when
    /// there is no microphone), and Post saves it to the document as a sound
    /// annotation at the tapped point.
    fn voice_ui(&mut self, ctx: &mut Context, host: &mut dyn EditHost) {
        use crate::screens::audio::voice_sheet::{self, Outcome};
        if let Some(at) = self.voice_start.take() {
            self.voice_at = at;
            self.voice.begin(ctx);
        }
        match voice_sheet::show(&mut self.voice, ctx) {
            Outcome::Posted { path: Some(path), .. } => {
                let (page, at) = self.voice_at;
                if host.add_sound(page, at, &path) {
                    ctx.toast(Some(Icon::Check), "Voice comment added.");
                } else {
                    ctx.toast(Some(Icon::Info), "This document cannot keep voice comments.");
                }
            }
            Outcome::Posted { path: None, .. } => {
                ctx.toast(Some(Icon::Info), "No microphone: the voice comment was not saved.");
            }
            Outcome::Deleted | Outcome::None => {}
        }
    }

    // ----- the author's name

    /// Asks once for the name on comments.
    fn author_dialog(&mut self, ctx: &mut Context) {
        let id = Id::new("annotate author");
        let mut open = self.author_open;
        let mut save = false;
        let mut skip = false;
        let mut text = std::mem::take(&mut self.author_text);
        modal(ctx, id, &mut open, 320.0, |ui| {
            ui.align = Align::Center;
            let c = ui.surface.text_color();
            ui.styled_text(
                "Your name on comments",
                TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center),
                c,
            );
            let s = ui.surface.secondary_color();
            ui.styled_text(
                "Add a name to show who made each comment. You can change it later in Preferences.",
                TextStyle::new(14.0).align(TextAlign::Center),
                s,
            );
            ui.space(6.0);
            ui.text_edit(&mut text, "Your name");
            ui.space(6.0);
            let gap = 10.0;
            let bw = (ui.available_width() - gap) * 0.5;
            ui.spacing = gap;
            ui.horizontal(|ui| {
                skip = ui.add(Button::new("Skip").width(bw)).clicked;
                save = ui.add(Button::new("Save").prominent().width(bw)).clicked;
            });
        });
        // Escape or a tap on the dim closes it too.
        let closed = !open && self.author_open;
        self.author_text = text;
        if save {
            self.prefs.author = self.author_text.trim().to_string();
            self.prefs.author_asked = true;
            self.author_open = false;
        } else if skip || closed {
            self.prefs.author_asked = true;
            self.author_open = false;
        }
    }
}

#[cfg(test)]
mod notice_tests {
    use super::*;

    fn sig(status: SigStatus, signer: &str) -> SigInfo {
        SigInfo {
            field: "s".into(),
            status,
            signer: signer.into(),
            date: String::new(),
            reason: String::new(),
            location: String::new(),
            page: None,
            rect: None,
            certified: false,
            self_signed: true,
            issuer: String::new(),
            valid_until: String::new(),
            trusted: false,
            details: Vec::new(),
        }
    }

    #[test]
    fn signatures_are_announced_as_they_check_out() {
        assert_eq!(signature_notice(&[sig(SigStatus::Unsigned, "")]), None);
        assert_eq!(
            signature_notice(&[sig(SigStatus::Valid, "Ada")]).as_deref(),
            Some("Signed by Ada. The signature is valid.")
        );
        let two = [sig(SigStatus::Valid, "Ada"), sig(SigStatus::Invalid, "Bo")];
        assert!(signature_notice(&two).unwrap().contains("At least one"));
        let two = [sig(SigStatus::Valid, "Ada"), sig(SigStatus::Valid, "Bo")];
        assert_eq!(signature_notice(&two).as_deref(), Some("All 2 signatures are valid."));
    }
}
