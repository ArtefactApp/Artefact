//! A text note seen as a mind map to look at (Kotlin `MindMapScreen` and
//! `MindMapPreview`): drag and pinch, save it as a picture or a PDF, or make
//! it a mind map to work on. Nothing on it can be edited.

use std::path::PathBuf;

use rust_glass::input::Key;
use rust_glass::paint::Feather;
use rust_glass::prelude::*;

use super::bars;
use super::export;
use super::layout::Layout;
use super::model::{self, Work};
use crate::host;
use crate::kit::canvas::{Canvas, Gesture};
use crate::mock::{Data, MapId};
use crate::shell::Nav;

const OPEN_SAVED: &str = "mind map preview open";

#[derive(Default)]
pub struct Preview {
    current: Option<MapId>,
    seen: f64,
    canvas: Canvas,
    fitted: bool,
    saved: Option<(PathBuf, String)>,
}

fn on_bar<R>(ctx: &mut Context, name: &str, rect: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::new(("mind map preview", name));
    let layer = ctx.layer(id, Order::Bar);
    let mut ui = Ui::new(ctx, layer, id, rect);
    f(&mut ui)
}

/// One frame of the preview of map `id`.
pub fn show(p: &mut Preview, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data, id: MapId) {
    let Some(at) = data.maps.iter().position(|m| m.id == id) else {
        if nav.can_back() {
            nav.back();
        }
        return;
    };
    if p.current != Some(id) || ctx.time - p.seen > 1.0 {
        *p = Preview { current: Some(id), ..Preview::default() };
    }
    p.seen = ctx.time;
    let data_dir = data.data_dir.clone();
    let mut work = Work::default();
    work.sync(&data.maps[at]);
    let layout = Layout::new(ctx, &data.maps[at], &work);

    let screen = ctx.screen;
    let view = Rect { min: vec2(area.min.x, screen.min.y), max: vec2(area.max.x, screen.max.y) };
    let fit_view = Rect {
        min: vec2(area.min.x + 20.0, area.min.y + 80.0),
        max: vec2(area.max.x - 20.0, (area.max.y - 110.0).max(area.min.y + 140.0)),
    };
    let limits = (super::draw::FIT.0, super::draw::FIT.1 * (area.width().min(area.height()) / 412.0).clamp(1.0, 1.7));
    p.canvas.step(ctx);
    if !p.fitted && layout.bounds.is_positive() {
        let (s, pan) = Canvas::fit(layout.bounds, fit_view, limits);
        p.canvas.set(s, pan);
        p.fitted = true;
    }
    let canvas_id = Id::new("mind map preview canvas");
    let mut gesture = Gesture::default();
    region(ctx, "mind map preview canvas", view, |ui| {
        ui.clip = view;
        gesture = p.canvas.gesture(ui, canvas_id, view);
    });
    let _ = gesture;

    let empty = data.maps[at].nodes.len() <= 1;
    let scene = super::draw::Scene {
        layout: &layout,
        canvas: &p.canvas,
        view,
        selected: None,
        target: None,
        lifted: None,
        lift: 0.0,
        found: &[],
    };
    region(ctx, "mind map preview canvas", view, |ui| {
        ui.clip = view;
        let fade = Rect { min: vec2(view.min.x, area.min.y + 10.0), max: vec2(view.max.x, area.max.y - 6.0) };
        let feather = Feather { top: 44.0, bottom: 64.0, ..Default::default() };
        ui.mask = ui.painter().add_mask(fade, 0.0, false, feather);
        super::draw::dots(ui, scene.canvas, view);
        if !empty {
            super::draw::branches(ui, &scene);
            let ideas = ui.make_id("ideas");
            super::draw::ideas(ui, &scene, ideas);
        }
    });

    // The bars.
    let (mut back, mut export_kind, mut make) = (false, None, false);
    let h = ctx.theme.control_height + 4.0;
    let y = area.min.y + 8.0;
    let (left, right) = (area.min.x + bars::MARGIN, area.max.x - bars::MARGIN);
    let button = ctx.theme.control_height;
    let back_rect = Rect::from_min_size(vec2(left, y + (h - button) * 0.5), Vec2::splat(button));
    let name = Rect { min: vec2(back_rect.max.x + 8.0, y), max: vec2(right, y + h) };
    let title = data.maps[at].title.clone();
    on_bar(ctx, "top", Rect { min: vec2(area.min.x, y), max: vec2(area.max.x, y + h) }, |ui| {
        ui.in_rect("back", back_rect, |ui| {
            if ui.add(Button::icon_only(Icon::ChevronLeft).back_beat()).clicked() {
                back = true;
            }
        });
        bars::name_capsule(ui, name, &title);
    });
    let foot_h = button + 12.0;
    let width = (area.width() - 2.0 * bars::MARGIN).min(420.0);
    let foot = Rect::from_min_size(
        vec2(area.center().x - width * 0.5, area.max.y - foot_h - 10.0),
        vec2(width, foot_h),
    );
    on_bar(ctx, "foot", foot, |ui| {
        let gid = ui.make_id("glass");
        ui.interact(gid, foot, Sense::Hover);
        let material = ui.ctx.theme.regular;
        ui.glass(gid, foot, Corner::Capsule, material, true);
        let inner = foot.shrink(6.0);
        let third = inner.width() / 4.0;
        let cells = [
            Rect::from_min_size(inner.min, vec2(third, inner.height())),
            Rect::from_min_size(vec2(inner.min.x + third, inner.min.y), vec2(third, inner.height())),
            Rect::from_min_size(vec2(inner.min.x + 2.0 * third, inner.min.y), vec2(2.0 * third, inner.height())),
        ];
        ui.in_rect("picture", cells[0], |ui| {
            if ui.add(Button::new("PNG")).clicked() {
                export_kind = Some("png");
            }
        });
        ui.in_rect("pdf", cells[1], |ui| {
            if ui.add(Button::new(crate::i18n::tr("format_pdf"))).clicked() {
                export_kind = Some("pdf");
            }
        });
        ui.in_rect("make", cells[2], |ui| {
            if ui.add(Button::new(crate::i18n::tr("mindmap_make")).prominent()).clicked() {
                make = true;
            }
        });
    });

    if let Some(kind) = export_kind {
        let map = &data.maps[at];
        let bytes = match kind {
            "pdf" => export::pdf(&export::picture(map, &layout, 2.0, false)),
            _ => export::png(&export::picture(map, &layout, 3.0, ctx.theme.dark)),
        };
        let name = format!("{}.{kind}", model::file_stem(map));
        let dir = data_dir.as_deref().map_or_else(std::env::temp_dir, |d| d.join("mindmap"));
        let path = dir.join(&name);
        let written = bytes.is_some_and(|b| std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, b).is_ok());
        match written.then(|| host::save_download(ctx, data_dir.as_deref(), &path, &name)).flatten() {
            Some(shown) => {
                p.saved = Some((path, name));
                ctx.toast_with_action(Some(Icon::Check), format!("Saved as {shown} in Downloads"), crate::i18n::tr("common_open"), OPEN_SAVED);
            }
            None => ctx.toast(Some(Icon::Warning), "The map couldn\u{2019}t be saved."),
        }
    }
    if ctx.toast_taken(OPEN_SAVED)
        && let Some((path, name)) = &p.saved
    {
        host::hand_file(ctx, data_dir.as_deref(), path, name, host::Hand::OpenWith);
    }
    if make {
        // The same map goes on as one to work on.
        data.map_preview = None;
        ctx.toast(Some(Icon::Check), "Now a mind map you can edit");
    }
    if ctx.input.take_key(Key::Escape) {
        back = true;
    }
    if back && nav.can_back() {
        if data.map_preview == Some(id) {
            drop_preview(data);
        }
        nav.back();
        ctx.request_repaint();
        ctx.request_relayout();
    }
}

/// A preview map left behind is dropped, so it never joins the desk.
pub fn drop_preview(data: &mut Data) {
    if let Some(id) = data.map_preview.take() {
        data.maps.retain(|m| m.id != id);
    }
}
