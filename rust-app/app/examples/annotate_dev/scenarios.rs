//! Scripted states of the annotation tools, written as PNGs. Positions are
//! read from the canvas (`map()`) and the backend's text, so a scenario
//! points at the text and not at pixels.

use artefact_app::backend::Fetch;
use rust_glass::prelude::*;

use super::annotate::{CommentMode, MarkupKind, Tool};
use super::{PHONE, Rig};

pub const ALL: &[&str] = &[
    "viewer", "highlight", "draw", "snap", "pinch", "comment", "text", "select", "forms", "fillsign", "pad",
    "digital", "dark",
];

/// The box of line `n` of `page`, in page points.
fn line(rig: &mut Rig, page: usize, n: usize) -> Rect {
    let doc = rig.app.doc;
    for _ in 0..20 {
        if let Fetch::Ready(t) = rig.app.data.backend.page_text(doc, page as u32) {
            let range = t.lines().nth(n).unwrap_or(0..0);
            let rects = t.rects(range);
            let r = rects.iter().skip(1).fold(rects[0], |a, b| a.union(b));
            return Rect { min: vec2(r.x0, r.y0), max: vec2(r.x1, r.y1) };
        }
        rig.wait(3);
    }
    Rect::default()
}

fn at(rig: &Rig, page: usize, p: Vec2) -> Vec2 {
    rig.app.canvas.map().to_screen(page, p)
}

/// Starts `tool` and lets the bars come in.
fn start(rig: &mut Rig, tool: Tool) {
    rig.app.annot.start(tool);
    rig.wait(2);
    // The first use asks for a name: skip it.
    rig.app.annot.tools.prefs.author = "Ada".into();
    rig.app.annot.tools.prefs.author_asked = true;
    rig.settle(2.0);
}

pub fn run(name: &str, out: &str, dark: bool) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let suffix = if dark { "-dark" } else { "" };
    let save = |rig: &Rig, tag: &str| -> Result<(), String> {
        let path = format!("{out}/{tag}{suffix}.png");
        rig.save(&path)?;
        println!("{path}");
        Ok(())
    };
    let new = |doc: u32| -> Result<Rig, String> {
        let mut rig = Rig::new(doc, dark, PHONE)?;
        rig.app.annot.tools.prefs.author = "Ada".into();
        rig.app.annot.tools.prefs.author_asked = true;
        rig.app.annot.tools.prefs.hints_off();
        Ok(rig)
    };
    match name {
        "list" => {
            for n in ALL {
                println!("{n}");
            }
            Ok(())
        }
        "dark" => run("highlight", out, true),
        "viewer" => {
            let rig = new(1)?;
            save(&rig, "viewer")
        }
        "highlight" => {
            let mut rig = new(1)?;
            start(&mut rig, Tool::Markup(MarkupKind::Highlight));
            save(&rig, "highlight-tool")?;
            let l = line(&mut rig, 0, 6);
            let a = at(&rig, 0, l.min + vec2(40.0, 4.0));
            let b = at(&rig, 0, vec2(l.max.x - 60.0, l.center().y));
            rig.down(a);
            rig.drag_to(a.lerp(b, 0.5));
            rig.drag_to(b);
            rig.wait(3);
            save(&rig, "highlight-dragging")?;
            rig.up(b);
            rig.settle(2.0);
            save(&rig, "highlight-done")?;
            // The colour picker out of the dot.
            let dot = vec2(rig.host.ctx.screen.width() * 0.5 + 80.0, 892.0 - 10.0 - 26.0);
            rig.tap(dot);
            rig.wait(70);
            save(&rig, "highlight-colour")?;
            Ok(())
        }
        "draw" => {
            let mut rig = new(1)?;
            start(&mut rig, Tool::Draw);
            save(&rig, "draw-tool")?;
            let c = vec2(206.0, 400.0);
            let pts: Vec<Vec2> = (0..40)
                .map(|i| {
                    let t = i as f32 / 39.0;
                    c + vec2(-120.0 + 240.0 * t, (t * 9.0).sin() * 40.0)
                })
                .collect();
            rig.stroke(&pts);
            rig.wait(3);
            save(&rig, "draw-stroke")?;
            // The thickness picker.
            rig.tap(vec2(206.0 - 24.0, 892.0 - 36.0));
            rig.wait(70);
            save(&rig, "draw-thickness")?;
            Ok(())
        }
        "snap" => {
            let mut rig = new(1)?;
            start(&mut rig, Tool::Draw);
            // A rough rectangle, the finger held at the end.
            let o = vec2(90.0, 330.0);
            let corners = [o, o + vec2(200.0, 4.0), o + vec2(204.0, 130.0), o + vec2(-2.0, 126.0), o + vec2(1.0, 2.0)];
            rig.down(corners[0]);
            for w in corners.windows(2) {
                for k in 1..=10 {
                    rig.drag_to(w[0].lerp(w[1], k as f32 / 10.0) + vec2((k as f32).sin(), (k as f32 * 1.7).cos()));
                }
            }
            rig.wait(45);
            save(&rig, "snap-preview")?;
            rig.up(corners[4]);
            rig.settle(1.0);
            save(&rig, "snap-done")?;
            // Undo takes the stroke back.
            Ok(())
        }
        "pinch" => {
            let mut rig = new(1)?;
            start(&mut rig, Tool::Draw);
            let c = vec2(206.0, 450.0);
            rig.stroke(&[c, c + vec2(60.0, 20.0), c + vec2(120.0, -10.0)]);
            let zoom0 = rig.app.canvas.zoom();
            // A second finger lands while the first draws: the stroke goes,
            // the canvas zooms.
            rig.pinch(c, 80.0, 200.0, 14);
            rig.settle(2.0);
            let strokes = rig.app.annot.tools.pending_strokes();
            println!("zoom {zoom0:.2} -> {:.2}, strokes in progress: {strokes}", rig.app.canvas.zoom());
            save(&rig, "pinch")?;
            Ok(())
        }
        "comment" => {
            let mut rig = new(1)?;
            start(&mut rig, Tool::Comment(CommentMode::Text));
            save(&rig, "comment-tool")?;
            let l = line(&mut rig, 0, 3);
            let p = at(&rig, 0, l.min + vec2(180.0, -4.0));
            rig.tap(p);
            rig.settle(1.5);
            rig.text("Check this figure");
            rig.settle(1.0);
            save(&rig, "comment-typing")?;
            // Post (the paper plane at the right of the bar).
            rig.tap(vec2(295.0, 830.0));
            rig.settle(2.0);
            save(&rig, "comment-posted")?;
            // Leave the tool, tap the note: its panel.
            rig.tap(vec2(32.0, 66.0));
            rig.settle(2.0);
            rig.tap(p);
            rig.wait(5);
            rig.settle(2.0);
            save(&rig, "comment-panel")?;
            Ok(())
        }
        "text" => {
            let mut rig = new(1)?;
            start(&mut rig, Tool::Text);
            rig.tap(vec2(120.0, 420.0));
            rig.settle(1.0);
            rig.text("Approved by Ada");
            rig.settle(1.0);
            save(&rig, "text-typing")?;
            rig.tap(vec2(300.0, 600.0));
            rig.settle(2.0);
            save(&rig, "text-placed")?;
            Ok(())
        }
        "select" => {
            let mut rig = new(1)?;
            start(&mut rig, Tool::Draw);
            let o = vec2(120.0, 400.0);
            rig.stroke(&[o, o + vec2(60.0, 30.0), o + vec2(120.0, 10.0), o + vec2(160.0, 70.0)]);
            rig.settle(1.0);
            rig.app.annot.leave_tool();
            rig.settle(3.0);
            save(&rig, "select-none")?;
            // Tap the stroke: its panel rises.
            rig.tap(o + vec2(60.0, 30.0));
            rig.settle(2.0);
            save(&rig, "select-panel")?;
            Ok(())
        }
        "forms" => {
            let mut rig = new(7)?;
            rig.app.canvas.go_to_page(8);
            rig.settle(3.0);
            let doc = rig.app.doc;
            let fields = loop {
                if let Fetch::Ready(f) = rig.app.data.backend.form_fields(doc) {
                    break f;
                }
                rig.wait(3);
            };
            save(&rig, "forms-page")?;
            let f = fields.iter().find(|f| f.name == "Full name").map(|f| f.rect).unwrap_or_default();
            let c = at(&rig, 8, vec2((f.x0 + f.x1) * 0.5, (f.y0 + f.y1) * 0.5));
            rig.tap(c);
            rig.settle(1.5);
            rig.text("Ada Lovelace");
            rig.settle(1.0);
            save(&rig, "forms-editing")?;
            rig.tap(vec2(206.0, 700.0));
            rig.settle(2.0);
            save(&rig, "forms-filled")?;
            Ok(())
        }
        "fillsign" => {
            let mut rig = new(8)?;
            start(&mut rig, Tool::FillSign);
            save(&rig, "fillsign-tool")?;
            let x = |i: usize| 45.0 + 46.0 * i as f32;
            let y = 856.0;
            rig.tap(vec2(160.0, 330.0));
            rig.settle(1.0);
            rig.text("Ada Lovelace");
            rig.settle(1.0);
            save(&rig, "fillsign-typing")?;
            rig.tap(vec2(330.0, 560.0));
            rig.settle(1.5);
            rig.tap(vec2(x(1), y));
            rig.settle(0.5);
            rig.tap(vec2(120.0, 420.0));
            rig.settle(0.5);
            rig.tap(vec2(x(2), y));
            rig.tap(vec2(200.0, 420.0));
            rig.tap(vec2(x(4), y));
            rig.tap(vec2(280.0, 470.0));
            rig.settle(1.5);
            rig.tap(vec2(280.0, 470.0));
            rig.settle(1.5);
            save(&rig, "fillsign-marks")?;
            rig.tap(vec2(x(7), y));
            rig.settle(2.0);
            save(&rig, "fillsign-panel")?;
            Ok(())
        }
        "pad" => {
            let mut rig = new(8)?;
            start(&mut rig, Tool::FillSign);
            rig.app.annot.tools.open_pad_for_capture();
            rig.settle(2.0);
            save(&rig, "pad-empty")?;
            let c = vec2(206.0, 380.0);
            let pts: Vec<Vec2> = (0..50)
                .map(|i| {
                    let t = i as f32 / 49.0;
                    c + vec2(-130.0 + 260.0 * t, (t * 14.0).sin() * 30.0 - t * 20.0)
                })
                .collect();
            rig.stroke(&pts);
            rig.settle(0.5);
            save(&rig, "pad-drawn")?;
            Ok(())
        }
        "digital" => {
            let mut rig = new(7)?;
            rig.app.canvas.go_to_page(8);
            rig.settle(3.0);
            rig.app.annot.open_signatures();
            rig.settle(2.0);
            save(&rig, "signatures-sheet")?;
            Ok(())
        }
        other => Err(format!("no scenario named {other}")),
    }
}
