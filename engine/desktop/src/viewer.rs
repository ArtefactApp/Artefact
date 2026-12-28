//! The document viewer: continuous pages, glass bars, the dock, text selection, search,
//! markup, editing and the tool panels, all through the engine's `MobileSession`.
use std::collections::{HashMap, HashSet};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Path, Stroke};
use iced::widget::{column, container, image, mouse_area, row, scrollable, slider, stack, text, text_editor, text_input, Space};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Task};
use serde_json::{json, Value};

use crate::store;
use crate::theme::*;
use crate::{App, MenuItem, Msg, Pop, PopAt};

pub use artefact::DocumentKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetKind { Pages, Edit, FillSign, Comment, ReadAloud, Organize, Crop, Compress, Export, Protect, Recognize, Split, Watermark, Search, Info, Outline, Tools, Signature }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillEl { Text, Date, Check, Cross, Signature }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool { Read, Highlight, Underline, Draw, Note, Edit, Fill(FillEl) }

#[derive(Clone, Debug)]
pub enum VMsg {
    Scrolled(f32),
    Rendered(u32, u64, Option<(u32, u32, Vec<u8>)>),
    PageThumb(u32, Option<(u32, u32, Vec<u8>)>),
    Zoom(f32),
    FitWidth,
    GoPage(u32),
    Slide(f32),
    Step(i32),
    SetTool(Tool),
    Sheet(Option<SheetKind>),
    Down(u32, f32, f32),
    Drag(u32, f32, f32),
    Up(u32, f32, f32),
    Done(Result<String, String>),
    SearchInput(String),
    SearchRun,
    SearchHits(Vec<(u32, Vec<f32>, String)>),
    SearchStep(i32),
    Undo,
    Redo,
    Save,
    SaveCopy,
    SaveTo(Option<String>),
    Text1(String),
    Text2(String),
    Num(f32),
    Color(usize),
    Run(SheetKind),
    ExportAs(&'static str),
    OutPicked(SheetKind, Option<String>),
    PromptText(String),
    PromptOk,
    PromptCancel,
    Para(text_editor::Action),
    ParaSave,
    ParaCancel,
    SelAction(SelAct),
    PageSel(u32),
    Rotate(i32),
    DeletePages,
    InsertBlank,
    ExtractPages,
    ReadPage(bool),
    ReadStop,
    SigDown(f32, f32),
    SigDrag(f32, f32),
    SigUp,
    SigClear,
    SigSave,
    Key(iced::keyboard::Key, iced::keyboard::Modifiers),
    PwText(String),
    GridClick(f32, f32),
    GridFormula(String),
    GridCommit,
    GridSave,
    GridTab(u32),
    PwSubmit,
    PwCancel,
    RecToggle,
    PlayVoice(String),
    Noop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelAct { Copy, Highlight, Underline, Strike, Note, Search }

pub const COLORS: [u32; 7] = [0xFFEB3B, 0xFF9F0A, 0xFF5B4F, 0xFF4F8B, 0x34C759, 0x0A84FF, 0x5E5CE6];
const GAP: f32 = 16.0;
const TOP: f32 = 96.0;
const DPR: f32 = 2.0;

pub struct Prompt { pub kind: PromptKind, pub page: u32, pub at: (f32, f32), pub text: String }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PromptKind { Note, FillText }

pub struct Para { pub page: u32, pub number: u64, pub rect: [f32; 4], pub text: String }

pub struct ViewerState {
    pub doc: artefact::DocumentInfo,
    pub zoom: f32,
    pub fit: bool,
    pub scroll_y: f32,
    pub page: u32,
    pub rendered: HashMap<u32, (u64, image::Handle)>,
    pub inflight: HashSet<(u32, u64)>,
    pub tool: Tool,
    pub sheet: Option<SheetKind>,
    // selection
    pub sel_anchor: Option<(u32, u32)>,
    pub sel: Option<artefact::TextRange>,
    pub sel_rects: Vec<[f32; 4]>,
    pub dragging: bool,
    // ink
    pub stroke: Vec<(f32, f32)>,
    pub stroke_page: u32,
    // search
    pub query: String,
    pub hits: Vec<(u32, Vec<f32>, String)>,
    pub hit: usize,
    pub searched: bool,
    // sheets' inputs
    pub t1: String,
    pub t2: String,
    pub num: f32,
    pub color: usize,
    pub picked: HashSet<u32>,
    pub page_thumbs: HashMap<u32, image::Handle>,
    pub prompt: Option<Prompt>,
    pub paras: HashMap<u32, Vec<Para>>,
    pub editing: Option<Para>,
    pub edit_content: text_editor::Content,
    pub outline: Vec<artefact::OutlineEntry>,
    pub tts: Option<std::process::Child>,
    pub playing_note: Option<String>,
    pub sig: Vec<Vec<(f32, f32)>>,
    pub busy: Option<String>,
    pub grid: Option<crate::grid::GridData>,
}

fn page_dims(v: &ViewerState, i: usize) -> (f32, f32) {
    v.doc.pages.get(i).map(|p| (p.width, p.height)).unwrap_or((612.0, 792.0))
}

impl ViewerState {
    fn rows(&self, two: bool) -> Vec<Vec<usize>> {
        let n = self.doc.pages.len();
        if two { (0..n).step_by(2).map(|i| (i..(i + 2).min(n)).collect()).collect() } else { (0..n).map(|i| vec![i]).collect() }
    }
    fn row_h(&self, r: &[usize]) -> f32 { r.iter().map(|&i| page_dims(self, i).1 * self.zoom).fold(0.0, f32::max) }
    pub fn page_top(&self, page: u32, two: bool) -> f32 {
        let mut y = TOP;
        for r in self.rows(two) {
            if r.contains(&(page as usize)) { return y; }
            y += self.row_h(&r) + GAP;
        }
        y
    }
    pub fn color(&self) -> Color { rgb(COLORS[self.color % COLORS.len()]) }
    pub fn hex(&self) -> String { format!("#{:06X}", COLORS[self.color % COLORS.len()]) }
    pub fn is_pdf(&self) -> bool { self.doc.kind == DocumentKind::Pdf }
}

impl App {
    pub fn viewer_subscription(&self) -> iced::Subscription<Msg> {
        iced::event::listen_with(|ev, _st, _w| match ev {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => Some(Msg::Viewer(VMsg::Key(key, modifiers))),
            _ => None,
        })
    }

    pub fn begin_viewer(&mut self, d: artefact::DocumentInfo) {
        if let Some(old) = self.v.take() { let _ = self.session.close(old.doc.id, true); }
        let outline = self.session.outline(d.id).unwrap_or_default();
        let (w, _) = (self.size.width, self.size.height);
        let pw = d.pages.iter().map(|p| p.width).fold(100.0, f32::max);
        let zoom = ((w - 80.0) / pw).clamp(0.4, 3.0);
        let mut v = ViewerState {
            doc: d, zoom, fit: true, scroll_y: 0.0, page: 0, rendered: HashMap::new(), inflight: HashSet::new(), tool: Tool::Read, sheet: None,
            sel_anchor: None, sel: None, sel_rects: vec![], dragging: false, stroke: vec![], stroke_page: 0,
            query: String::new(), hits: vec![], hit: 0, searched: false, t1: String::new(), t2: String::new(), num: 0.0, color: 0,
            picked: HashSet::new(), page_thumbs: HashMap::new(), prompt: None, paras: HashMap::new(), editing: None, edit_content: text_editor::Content::new(),
            outline, tts: None, playing_note: None, sig: vec![], busy: None, grid: None,
        };
        if v.doc.kind == DocumentKind::Sheets { v.grid = crate::grid::GridData::load(&self.session, v.doc.id, 0); }
        if self.pending.is_none() {
            self.pending = match std::env::var("ARTEFACT_SHEET").as_deref() {
                Ok("search") => Some(SheetKind::Search), Ok("pages") => Some(SheetKind::Pages), Ok("tools") => Some(SheetKind::Tools), Ok("comment") => Some(SheetKind::Comment),
                Ok("protect") => Some(SheetKind::Protect), Ok("info") => Some(SheetKind::Info), Ok("read") => Some(SheetKind::ReadAloud), _ => None };
        }
        if let Some(k) = self.pending.take() { v.sheet = Some(k); if k == SheetKind::Edit { v.tool = Tool::Edit; } if k == SheetKind::Comment { v.tool = Tool::Highlight; } if k == SheetKind::FillSign { v.tool = Tool::Fill(FillEl::Text); } }
        self.v = Some(v);
    }

    pub fn close_viewer(&mut self) {
        if let Some(mut v) = self.v.take() {
            if let Some(c) = v.tts.as_mut() { let _ = c.kill(); }
            let _ = self.session.close(v.doc.id, true);
        }
        self.session.release_memory();
        crate::relieve_memory();
        self.thumbs.retain(|_, h| h.is_some());
        if self.thumbs.len() > 400 { self.thumbs.clear(); }
    }

    fn two(&self) -> bool { self.store.settings.two_pages }

    /// Render the pages in (and just around) the window that aren't drawn yet; drop the far ones.
    pub fn request_visible(&mut self) -> Task<Msg> {
        let two = self.two();
        let Some(v) = self.v.as_mut() else { return Task::none() };
        let key = ((v.doc.generation as u64) << 24) | (v.zoom * 100.0).round() as u64;
        let (top, bot) = (v.scroll_y - 400.0, v.scroll_y + self.size.height + 400.0);
        let mut want = vec![];
        let mut y = TOP;
        for r in v.rows(two) {
            let h = v.row_h(&r);
            if y + h >= top && y <= bot { want.extend(r.iter().map(|&i| i as u32)); }
            y += h + GAP;
        }
        // memory: keep only the pages in view (one more each side while scrolling), never a whole book
        v.rendered.retain(|p, _| want.iter().any(|w| (*w as i64 - *p as i64).abs() <= 1));
        let mut tasks = vec![];
        for p in want {
            if v.rendered.get(&p).map(|(k, _)| *k == key).unwrap_or(false) || v.inflight.contains(&(p, key)) { continue; }
            if v.inflight.len() >= 3 { break; }
            v.inflight.insert((p, key));
            // sharp on a Retina screen, but never more than ~2400 px on a side
            let (pw, ph) = page_dims(v, p as usize);
            let scale = (v.zoom * DPR).min(2400.0 / pw.max(ph).max(1.0));
            let (s, id) = (self.session.clone(), v.doc.id);
            tasks.push(Task::perform(
                async move { tokio::task::spawn_blocking(move || s.render_page(id, p, scale, None).ok().map(|i| (i.width, i.height, i.rgba))).await.ok().flatten() },
                move |r| Msg::Viewer(VMsg::Rendered(p, key, r)),
            ));
        }
        Task::batch(tasks)
    }

    fn call(&self, name: &str, args: Value) -> Result<Value, String> {
        self.session.execute(name.into(), args.to_string()).map_err(|e| e.to_string()).map(|s| serde_json::from_str(&s).unwrap_or(Value::Null))
    }

    /// Run a tool off the UI thread, then refresh.
    fn run_tool(&mut self, name: &'static str, args: Value, ok: String) -> Task<Msg> {
        let s = self.session.clone();
        if let Some(v) = self.v.as_mut() { v.busy = Some(ok.clone()); }
        Task::perform(
            async move { tokio::task::spawn_blocking(move || s.execute(name.into(), args.to_string()).map(|_| ok).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())? },
            |r| Msg::Viewer(VMsg::Done(r)),
        )
    }

    fn refresh_doc(&mut self) -> Task<Msg> {
        let Some(v) = self.v.as_mut() else { return Task::none() };
        if let Ok(d) = self.session.document(v.doc.id) { v.doc = d; }
        v.rendered.clear();
        v.inflight.clear();
        v.page_thumbs.clear();
        v.paras.clear();
        v.sel = None;
        v.sel_rects.clear();
        v.outline = self.session.outline(v.doc.id).unwrap_or_default();
        if v.page as usize >= v.doc.pages.len() { v.page = v.doc.pages.len().saturating_sub(1) as u32; }
        self.request_visible()
    }

    fn goto(&mut self, page: u32) -> Task<Msg> {
        let two = self.two();
        let Some(v) = self.v.as_mut() else { return Task::none() };
        let page = page.min(v.doc.pages.len().saturating_sub(1) as u32);
        v.page = page;
        v.scroll_y = (v.page_top(page, two) - TOP).max(0.0);
        let y = v.scroll_y;
        let t = iced::widget::operation::scroll_to(SCROLL_ID.clone(), scrollable::AbsoluteOffset { x: 0.0, y });
        Task::batch([t, self.request_visible()])
    }

    fn set_zoom(&mut self, z: f32, fit: bool) -> Task<Msg> {
        if let Some(v) = self.v.as_mut() {
            let keep = v.page;
            v.zoom = z.clamp(0.3, 6.0);
            v.fit = fit;
            v.rendered.retain(|_, _| false);
            v.inflight.clear();
            v.sel_rects.clear();
            return Task::batch([self.goto(keep)]);
        }
        Task::none()
    }

    pub fn viewer_update(&mut self, m: VMsg) -> Task<Msg> {
        let author = if self.store.settings.author.trim().is_empty() { None } else { Some(self.store.settings.author.clone()) };
        match m {
            VMsg::Noop => Task::none(),
            VMsg::Scrolled(y) => {
                let two = self.two();
                if let Some(v) = self.v.as_mut() {
                    v.scroll_y = y;
                    let mid = y + self.size.height * 0.35;
                    let mut cur = 0;
                    let mut yy = TOP;
                    for (i, r) in v.rows(two).iter().enumerate() {
                        if yy <= mid { cur = r[0]; let _ = i; }
                        yy += v.row_h(r) + GAP;
                    }
                    v.page = cur as u32;
                }
                self.request_visible()
            }
            VMsg::Rendered(p, key, img) => {
                if let Some(v) = self.v.as_mut() {
                    v.inflight.retain(|(ip, _)| *ip != p);
                    if let Some((w, h, px)) = img { v.rendered.insert(p, (key, image::Handle::from_rgba(w, h, px))); }
                }
                // more pages may be waiting for a free slot
                self.request_visible()
            }
            VMsg::PageThumb(p, img) => { if let (Some(v), Some((w, h, px))) = (self.v.as_mut(), img) { v.page_thumbs.insert(p, image::Handle::from_rgba(w, h, px)); } Task::none() }
            VMsg::Zoom(f) => { let z = self.v.as_ref().map(|v| v.zoom * f).unwrap_or(1.0); self.set_zoom(z, false) }
            VMsg::FitWidth => {
                let pw = self.v.as_ref().map(|v| v.doc.pages.iter().map(|p| p.width).fold(100.0, f32::max)).unwrap_or(612.0);
                let cols = if self.two() { 2.0 } else { 1.0 };
                let w = self.size.width;
                let sheet_w = if self.v.as_ref().and_then(|v| v.sheet).is_some() { 392.0 } else { 0.0 };
                self.set_zoom(((w - sheet_w - 80.0) / cols / pw).clamp(0.3, 4.0), true)
            }
            VMsg::GoPage(p) => self.goto(p),
            VMsg::Slide(f) => self.goto(f.round() as u32),
            VMsg::Step(d) => { let p = self.v.as_ref().map(|v| (v.page as i32 + d).max(0) as u32).unwrap_or(0); self.goto(p) }
            VMsg::SetTool(t) => {
                if let Some(v) = self.v.as_mut() { v.tool = t; v.sel = None; v.sel_rects.clear(); v.editing = None; v.prompt = None; }
                Task::none()
            }
            VMsg::Sheet(s) => {
                self.pop = None;
                let mut extra = Task::none();
                if let Some(v) = self.v.as_mut() {
                    v.sheet = if v.sheet == s { None } else { s };
                    match v.sheet {
                        Some(SheetKind::Edit) => v.tool = Tool::Edit,
                        Some(SheetKind::Comment) => if !matches!(v.tool, Tool::Highlight | Tool::Underline | Tool::Draw | Tool::Note) { v.tool = Tool::Highlight },
                        Some(SheetKind::FillSign) => v.tool = Tool::Fill(FillEl::Text),
                        Some(SheetKind::Pages | SheetKind::Organize) => {
                            let (n, id) = (v.doc.pages.len() as u32, v.doc.id);
                            let tasks: Vec<_> = (0..n.min(200)).filter(|p| !v.page_thumbs.contains_key(p)).map(|p| {
                                let sess = self.session.clone();
                                Task::perform(async move { tokio::task::spawn_blocking(move || sess.render_page(id, p, 0.28, None).ok().map(|i| (i.width, i.height, i.rgba))).await.ok().flatten() }, move |r| Msg::Viewer(VMsg::PageThumb(p, r)))
                            }).collect();
                            extra = Task::batch(tasks);
                        }
                        Some(SheetKind::Protect | SheetKind::Watermark) => { v.t1.clear(); v.t2.clear(); v.num = 0.35; }
                        Some(SheetKind::Split) => v.num = 1.0,
                        Some(SheetKind::Crop) => v.num = 18.0,
                        _ => {}
                    }
                }
                Task::batch([extra, Task::done(Msg::Viewer(VMsg::FitWidth))])
            }
            VMsg::Done(r) => {
                if let Some(v) = self.v.as_mut() { v.busy = None; }
                match r { Ok(m) => self.toast = Some(m), Err(e) => self.toast = Some(e) }
                self.refresh_doc()
            }
            VMsg::Text1(s) => { if let Some(v) = self.v.as_mut() { v.t1 = s; } Task::none() }
            VMsg::Text2(s) => { if let Some(v) = self.v.as_mut() { v.t2 = s; } Task::none() }
            VMsg::Num(n) => { if let Some(v) = self.v.as_mut() { v.num = n; } Task::none() }
            VMsg::Color(c) => { if let Some(v) = self.v.as_mut() { v.color = c; } Task::none() }
            VMsg::Undo => { let id = self.v.as_ref().map(|v| v.doc.id); if let Some(id) = id { let _ = self.call("edit_undo", json!({"doc": id})); } self.refresh_doc() }
            VMsg::Redo => { let id = self.v.as_ref().map(|v| v.doc.id); if let Some(id) = id { let _ = self.call("edit_redo", json!({"doc": id})); } self.refresh_doc() }
            VMsg::Save => {
                let Some(id) = self.v.as_ref().map(|v| v.doc.id) else { return Task::none() };
                let is_office = self.v.as_ref().map(|v| !v.is_pdf()).unwrap_or(false);
                if is_office { self.toast = Some("Use Save a copy for Word and slides".into()); return Task::none(); }
                self.run_tool("doc_save", json!({ "doc": id }), "Saved".into())
            }
            VMsg::SaveCopy => {
                self.pop = None;
                let name = self.v.as_ref().map(|v| v.doc.name.clone()).unwrap_or_else(|| "Copy.pdf".into());
                Task::perform(async move { rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|f| f.path().to_string_lossy().into_owned()) }, |p| Msg::Viewer(VMsg::SaveTo(p)))
            }
            VMsg::SaveTo(None) => Task::none(),
            VMsg::SaveTo(Some(path)) => {
                let Some(v) = self.v.as_ref() else { return Task::none() };
                let id = v.doc.id;
                if v.is_pdf() { self.run_tool("doc_save", json!({ "doc": id, "path": path, "full": true }), format!("Saved {}", path.rsplit('/').next().unwrap_or(""))) }
                else {
                    let ext = crate::files::ext(&path);
                    let s = self.session.clone();
                    Task::perform(async move { tokio::task::spawn_blocking(move || s.export_office(id, ext, path.clone()).map(|_| "Saved".to_string()).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())? }, |r| Msg::Viewer(VMsg::Done(r)))
                }
            }
            VMsg::SearchInput(s) => { if let Some(v) = self.v.as_mut() { v.query = s; } Task::none() }
            VMsg::SearchRun => {
                let Some(v) = self.v.as_ref() else { return Task::none() };
                let (q, id, n) = (v.query.trim().to_string(), v.doc.id, v.doc.pages.len() as u32);
                if q.is_empty() { return Task::none(); }
                let s = self.session.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let mut out = vec![];
                            for p in 0..n {
                                if let Ok(h) = s.find_in_page(id, p, q.clone(), false, false) { for x in h { out.push((p, x.rects, x.context)); if out.len() > 500 { return out; } } }
                            }
                            out
                        })
                        .await
                        .unwrap_or_default()
                    },
                    |h| Msg::Viewer(VMsg::SearchHits(h)),
                )
            }
            VMsg::SearchHits(h) => {
                let first = h.first().map(|x| x.0);
                if let Some(v) = self.v.as_mut() { v.hits = h; v.hit = 0; v.searched = true; }
                match first { Some(p) => self.goto(p), None => Task::none() }
            }
            VMsg::SearchStep(d) => {
                let mut page = None;
                if let Some(v) = self.v.as_mut() { if !v.hits.is_empty() { let n = v.hits.len() as i32; v.hit = ((v.hit as i32 + d).rem_euclid(n)) as usize; page = Some(v.hits[v.hit].0); } }
                match page { Some(p) => self.goto(p), None => Task::none() }
            }
            VMsg::Down(page, x, y) => self.pointer_down(page, x, y),
            VMsg::Drag(page, x, y) => self.pointer_drag(page, x, y),
            VMsg::Up(page, x, y) => self.pointer_up(page, x, y, author),
            VMsg::PromptText(s) => { if let Some(p) = self.v.as_mut().and_then(|v| v.prompt.as_mut()) { p.text = s; } Task::none() }
            VMsg::PromptCancel => { if let Some(v) = self.v.as_mut() { v.prompt = None; } Task::none() }
            VMsg::PromptOk => {
                let Some(v) = self.v.as_mut() else { return Task::none() };
                let Some(p) = v.prompt.take() else { return Task::none() };
                let (id, hex) = (v.doc.id, v.hex());
                if p.text.trim().is_empty() { return Task::none(); }
                match p.kind {
                    PromptKind::Note => self.run_tool("comment_add", json!({ "doc": id, "page": p.page + 1, "type": "note", "at": [p.at.0, p.at.1], "contents": p.text, "author": author, "color": hex }), "Note added".into()),
                    PromptKind::FillText => self.run_tool("fill_sign_add", json!({ "doc": id, "page": p.page + 1, "type": "text", "at": [p.at.0, p.at.1], "text": p.text, "font_size": 14, "author": author }), "Added".into()),
                }
            }
            VMsg::Para(a) => { if let Some(v) = self.v.as_mut() { v.edit_content.perform(a); } Task::none() }
            VMsg::ParaCancel => { if let Some(v) = self.v.as_mut() { v.editing = None; } Task::none() }
            VMsg::ParaSave => {
                let Some(v) = self.v.as_mut() else { return Task::none() };
                let Some(p) = v.editing.take() else { return Task::none() };
                let text = v.edit_content.text().trim_end_matches('\n').to_string();
                let id = v.doc.id;
                if text == p.text { return Task::none(); }
                self.run_tool("text_edit", json!({ "doc": id, "page": p.page + 1, "paragraph": p.number, "text": text }), "Text updated".into())
            }
            VMsg::SelAction(a) => self.sel_action(a, author),
            VMsg::PageSel(p) => { if let Some(v) = self.v.as_mut() { if !v.picked.remove(&p) { v.picked.insert(p); } } Task::none() }
            VMsg::Rotate(deg) => {
                let Some(v) = self.v.as_ref() else { return Task::none() };
                let pages: Vec<u32> = if v.picked.is_empty() { (1..=v.doc.pages.len() as u32).collect() } else { v.picked.iter().map(|p| p + 1).collect() };
                let id = v.doc.id;
                self.run_tool("page_rotate", json!({ "doc": id, "degrees": deg, "pages": pages }), "Rotated".into())
            }
            VMsg::DeletePages => {
                let Some(v) = self.v.as_mut() else { return Task::none() };
                if v.picked.is_empty() { return Task::none(); }
                let pages: Vec<u32> = v.picked.drain().map(|p| p + 1).collect();
                let id = v.doc.id;
                self.run_tool("page_delete", json!({ "doc": id, "pages": pages }), "Pages deleted".into())
            }
            VMsg::InsertBlank => {
                let Some(v) = self.v.as_ref() else { return Task::none() };
                let at = v.picked.iter().max().map(|p| p + 2).unwrap_or(v.page + 2);
                let id = v.doc.id;
                self.run_tool("page_insert_blank", json!({ "doc": id, "at": at }), "Blank page added".into())
            }
            VMsg::ExtractPages => {
                let Some(v) = self.v.as_ref() else { return Task::none() };
                if v.picked.is_empty() { return Task::none(); }
                let pages: Vec<u32> = v.picked.iter().map(|p| p + 1).collect();
                let id = v.doc.id;
                let name = format!("Extract of {}", v.doc.name);
                Task::perform(async move { rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|f| (f.path().to_string_lossy().into_owned(), pages, id)) }, |r| match r {
                    Some((out, pages, id)) => Msg::Viewer(VMsg::OutPicked(SheetKind::Organize, Some(format!("{id}|{out}|{}", pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(","))))),
                    None => Msg::Noop,
                })
            }
            VMsg::OutPicked(kind, Some(arg)) => self.out_picked(kind, arg),
            VMsg::OutPicked(_, None) => Task::none(),
            VMsg::Run(kind) => self.run_sheet(kind, author),
            VMsg::ExportAs(ext) => {
                let name = self.v.as_ref().map(|v| format!("{}.{ext}", v.doc.name.trim_end_matches(".pdf"))).unwrap_or_default();
                Task::perform(async move { rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|f| f.path().to_string_lossy().into_owned()) }, |p| Msg::Viewer(VMsg::OutPicked(SheetKind::Export, p)))
            }
            VMsg::ReadPage(all) => {
                let Some(v) = self.v.as_mut() else { return Task::none() };
                if let Some(c) = v.tts.as_mut() { let _ = c.kill(); }
                let mut text = String::new();
                let start = v.page;
                let end = if all { v.doc.pages.len() as u32 } else { start + 1 };
                for p in start..end { text.push_str(&self.session.page_plain_text(v.doc.id, p).unwrap_or_default()); text.push('\n'); }
                let rate = (170.0 + v.num * 100.0).to_string();
                v.tts = std::process::Command::new("say").args(["-r", &rate]).arg(text).spawn().ok();
                Task::none()
            }
            VMsg::ReadStop => { if let Some(v) = self.v.as_mut() { if let Some(c) = v.tts.as_mut() { let _ = c.kill(); } v.tts = None; } Task::none() }
            VMsg::SigDown(x, y) => { if let Some(v) = self.v.as_mut() { v.sig.push(vec![(x, y)]); } Task::none() }
            VMsg::SigDrag(x, y) => { if let Some(l) = self.v.as_mut().and_then(|v| v.sig.last_mut()) { l.push((x, y)); } Task::none() }
            VMsg::SigUp => Task::none(),
            VMsg::SigClear => { if let Some(v) = self.v.as_mut() { v.sig.clear(); } Task::none() }
            VMsg::SigSave => {
                let Some(v) = self.v.as_mut() else { return Task::none() };
                if v.sig.is_empty() { return Task::none(); }
                match save_signature(&v.sig) { Ok(_) => { v.sheet = Some(SheetKind::FillSign); v.tool = Tool::Fill(FillEl::Signature); self.toast = Some("Signature saved: click the page to place it".into()); } Err(e) => self.toast = Some(e) }
                Task::none()
            }
            VMsg::Key(k, mods) => self.key(k, mods),
            VMsg::GridClick(x, y) => self.grid_click(x, y),
            VMsg::GridFormula(s) => { if let Some(g) = self.v.as_mut().and_then(|v| v.grid.as_mut()) { g.formula = s; } Task::none() }
            VMsg::GridCommit => self.grid_commit(),
            VMsg::GridSave => self.grid_save(),
            VMsg::GridTab(i) => self.grid_tab(i),
            VMsg::PwText(s) => { if let Some(p) = self.pw.as_mut() { p.1 = s; } Task::none() }
            VMsg::PwSubmit => {
                if let Some((path, pw)) = self.pw.take() { return self.open_with_password(path, Some(pw)); }
                Task::none()
            }
            VMsg::PwCancel => { self.pw = None; Task::none() }
            VMsg::RecToggle => self.rec_toggle(),
            VMsg::PlayVoice(id) => self.play_voice(id),
        }
    }

    fn key(&mut self, k: iced::keyboard::Key, m: iced::keyboard::Modifiers) -> Task<Msg> {
        use iced::keyboard::key::Named;
        use iced::keyboard::Key;
        if !matches!(self.screen(), crate::Screen::Viewer) { return Task::none(); }
        match (k.as_ref(), m.command()) {
            (Key::Character("f"), true) => Task::done(Msg::Viewer(VMsg::Sheet(Some(SheetKind::Search)))),
            (Key::Character("="), true) | (Key::Character("+"), true) => Task::done(Msg::Viewer(VMsg::Zoom(1.2))),
            (Key::Character("-"), true) => Task::done(Msg::Viewer(VMsg::Zoom(1.0 / 1.2))),
            (Key::Character("0"), true) => Task::done(Msg::Viewer(VMsg::FitWidth)),
            (Key::Character("z"), true) if m.shift() => Task::done(Msg::Viewer(VMsg::Redo)),
            (Key::Character("z"), true) => Task::done(Msg::Viewer(VMsg::Undo)),
            (Key::Character("s"), true) => Task::done(Msg::Viewer(VMsg::Save)),
            (Key::Character("c"), true) => Task::done(Msg::Viewer(VMsg::SelAction(SelAct::Copy))),
            (Key::Named(Named::Escape), _) => { if self.v.as_ref().map(|v| v.prompt.is_some() || v.editing.is_some()).unwrap_or(false) { Task::done(Msg::Viewer(VMsg::PromptCancel)) } else { Task::done(Msg::Back) } }
            (Key::Named(Named::PageDown), _) | (Key::Named(Named::ArrowRight), _) => Task::done(Msg::Viewer(VMsg::Step(1))),
            (Key::Named(Named::PageUp), _) | (Key::Named(Named::ArrowLeft), _) => Task::done(Msg::Viewer(VMsg::Step(-1))),
            _ => Task::none(),
        }
    }

    fn glyph_at(&self, page: u32, x: f32, y: f32) -> Option<u32> {
        let v = self.v.as_ref()?;
        self.session.nearest_glyph(v.doc.id, page, x, y).ok().flatten()
    }

    fn pointer_down(&mut self, page: u32, x: f32, y: f32) -> Task<Msg> {
        let Some(tool) = self.v.as_ref().map(|v| v.tool) else { return Task::none() };
        match tool {
            Tool::Read | Tool::Highlight | Tool::Underline => {
                let g = self.glyph_at(page, x, y);
                if let Some(v) = self.v.as_mut() { v.sel = None; v.sel_rects.clear(); v.sel_anchor = g.map(|g| (page, g)); v.dragging = true; }
                Task::none()
            }
            Tool::Draw => { if let Some(v) = self.v.as_mut() { v.stroke = vec![(x, y)]; v.stroke_page = page; } Task::none() }
            Tool::Note => { if let Some(v) = self.v.as_mut() { v.prompt = Some(Prompt { kind: PromptKind::Note, page, at: (x, y), text: String::new() }); } Task::none() }
            Tool::Fill(FillEl::Text) => { if let Some(v) = self.v.as_mut() { v.prompt = Some(Prompt { kind: PromptKind::FillText, page, at: (x, y), text: String::new() }); } Task::none() }
            Tool::Fill(el) => {
                let Some(v) = self.v.as_ref() else { return Task::none() };
                let id = v.doc.id;
                let author = Some(self.store.settings.author.clone()).filter(|a| !a.trim().is_empty());
                let mut args = json!({ "doc": id, "page": page + 1, "at": [x, y], "author": author });
                args["type"] = json!(match el { FillEl::Date => "date", FillEl::Check => "check", FillEl::Cross => "cross", _ => "signature" });
                if el == FillEl::Signature {
                    let path = store::data_dir().join("signature.png");
                    if !path.exists() { if let Some(v) = self.v.as_mut() { v.sheet = Some(SheetKind::Signature); } return Task::none(); }
                    args["path"] = json!(path.to_string_lossy());
                }
                self.run_tool("fill_sign_add", args, "Added".into())
            }
            Tool::Edit => {
                let Some(v) = self.v.as_mut() else { return Task::none() };
                if !v.paras.contains_key(&page) {
                    let r = self.session.execute("text_paragraphs".into(), json!({ "doc": v.doc.id, "page": page + 1 }).to_string()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
                    let list = r.and_then(|r| r.get("paragraphs").and_then(Value::as_array).cloned()).unwrap_or_default();
                    let paras = list.iter().filter_map(|o| {
                        let rect = o.get("rect")?.as_array()?;
                        let rc = [rect.first()?.as_f64()? as f32, rect.get(1)?.as_f64()? as f32, rect.get(2)?.as_f64()? as f32, rect.get(3)?.as_f64()? as f32];
                        Some(Para { page, number: o.get("paragraph")?.as_u64()?, rect: rc, text: o.get("edit_text").or_else(|| o.get("text"))?.as_str()?.to_string() })
                    }).collect();
                    v.paras.insert(page, paras);
                }
                let hit = v.paras.get(&page).and_then(|l| l.iter().find(|p| x >= p.rect[0] - 2.0 && x <= p.rect[2] + 2.0 && y >= p.rect[1] - 2.0 && y <= p.rect[3] + 2.0));
                if let Some(h) = hit { v.edit_content = text_editor::Content::with_text(&h.text); v.editing = Some(Para { page, number: h.number, rect: h.rect, text: h.text.clone() }); }
                Task::none()
            }
        }
    }

    fn pointer_drag(&mut self, page: u32, x: f32, y: f32) -> Task<Msg> {
        let g = self.glyph_at(page, x, y);
        let Some(v) = self.v.as_mut() else { return Task::none() };
        if matches!(v.tool, Tool::Draw) { if v.stroke_page == page && !v.stroke.is_empty() { v.stroke.push((x, y)); } return Task::none(); }
        if !v.dragging { return Task::none(); }
        if let (Some((ap, a)), Some(b)) = (v.sel_anchor, g) {
            if ap == page {
                let (s, e) = (a.min(b), a.max(b) + 1);
                let range = artefact::TextRange { page, start: s, end: e };
                let flat = self.session.text_rects(v.doc.id, range.clone()).unwrap_or_default();
                v.sel_rects = flat.chunks(4).filter(|c| c.len() == 4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
                v.sel = Some(range);
            }
        }
        Task::none()
    }

    fn pointer_up(&mut self, _page: u32, _x: f32, _y: f32, author: Option<String>) -> Task<Msg> {
        let Some(v) = self.v.as_mut() else { return Task::none() };
        v.dragging = false;
        match v.tool {
            Tool::Draw if v.stroke.len() > 1 => {
                let pts: Vec<[f32; 2]> = v.stroke.drain(..).map(|(x, y)| [x, y]).collect();
                let (id, page, hex) = (v.doc.id, v.stroke_page, v.hex());
                self.run_tool("comment_add", json!({ "doc": id, "page": page + 1, "type": "ink", "strokes": [pts], "color": hex, "width": 2.0, "author": author }), "Drawing added".into())
            }
            Tool::Highlight if v.sel.is_some() => self.sel_action(SelAct::Highlight, author),
            Tool::Underline if v.sel.is_some() => self.sel_action(SelAct::Underline, author),
            _ => Task::none(),
        }
    }

    fn sel_action(&mut self, a: SelAct, author: Option<String>) -> Task<Msg> {
        let Some(v) = self.v.as_mut() else { return Task::none() };
        let Some(range) = v.sel.clone() else { return Task::none() };
        let id = v.doc.id;
        let rects = v.sel_rects.clone();
        match a {
            SelAct::Copy => { let t = self.session.text_of(id, range).unwrap_or_default(); self.toast = Some("Copied".into()); iced::clipboard::write(t) }
            SelAct::Search => { let t = self.session.text_of(id, range).unwrap_or_default(); v.query = t; v.sheet = Some(SheetKind::Search); Task::done(Msg::Viewer(VMsg::SearchRun)) }
            SelAct::Note => { v.prompt = Some(Prompt { kind: PromptKind::Note, page: range.page, at: rects.first().map(|r| (r[0], r[1])).unwrap_or((20.0, 20.0)), text: String::new() }); Task::none() }
            SelAct::Highlight | SelAct::Underline | SelAct::Strike => {
                let quads: Vec<Vec<f32>> = rects.iter().map(|r| vec![r[0], r[1], r[2], r[1], r[0], r[3], r[2], r[3]]).collect();
                let ty = match a { SelAct::Highlight => "highlight", SelAct::Underline => "underline", _ => "strikeout" };
                let (hex, page) = (v.hex(), range.page);
                v.sel = None;
                v.sel_rects.clear();
                self.run_tool("comment_add", json!({ "doc": id, "page": page + 1, "type": ty, "quads": quads, "color": hex, "opacity": if a == SelAct::Highlight { 0.4 } else { 1.0 }, "author": author }), "Marked".into())
            }
        }
    }

    fn out_picked(&mut self, kind: SheetKind, arg: String) -> Task<Msg> {
        let Some(v) = self.v.as_ref() else { return Task::none() };
        let id = v.doc.id;
        match kind {
            SheetKind::Organize => {
                let mut it = arg.splitn(3, '|');
                let (_, out, pages) = (it.next(), it.next().unwrap_or("").to_string(), it.next().unwrap_or(""));
                let pages: Vec<u32> = pages.split(',').filter_map(|s| s.parse().ok()).collect();
                self.run_tool("page_extract", json!({ "doc": id, "pages": pages, "out": out }), "Pages extracted".into())
            }
            SheetKind::Export => {
                let ext = crate::files::ext(&arg);
                if v.is_pdf() { self.run_tool("doc_export_office", json!({ "doc": id, "path": arg }), format!("Exported .{ext}")) }
                else {
                    let s = self.session.clone();
                    Task::perform(async move { tokio::task::spawn_blocking(move || s.export_office(id, ext, arg).map(|_| "Exported".to_string()).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())? }, |r| Msg::Viewer(VMsg::Done(r)))
                }
            }
            SheetKind::Compress => self.run_tool("doc_reduce", json!({ "doc": id, "path": arg }), "Saved a smaller copy".into()),
            SheetKind::Protect => {
                let pw = v.t1.clone();
                let s = self.session.clone();
                Task::perform(async move {
                    tokio::task::spawn_blocking(move || {
                        s.execute("doc_protect".into(), json!({ "doc": id, "open_password": pw, "compatibility": "aes-256" }).to_string()).map_err(|e| e.to_string())?;
                        s.execute("doc_save".into(), json!({ "doc": id, "path": arg, "full": true }).to_string()).map_err(|e| e.to_string())?;
                        let _ = s.execute("edit_undo".into(), json!({ "doc": id }).to_string());
                        Ok::<String, String>("Saved a protected copy".into())
                    }).await.map_err(|e| e.to_string())?
                }, |r| Msg::Viewer(VMsg::Done(r)))
            }
            SheetKind::Split => self.run_tool("doc_split", json!({ "doc": id, "out_dir": arg, "every": v.num.max(1.0) as u32 }), "Split into files".into()),
            _ => Task::none(),
        }
    }

    fn run_sheet(&mut self, kind: SheetKind, author: Option<String>) -> Task<Msg> {
        let Some(v) = self.v.as_ref() else { return Task::none() };
        let id = v.doc.id;
        let _ = author;
        match kind {
            SheetKind::Compress => {
                let name = format!("{} (smaller).pdf", v.doc.name.trim_end_matches(".pdf"));
                Task::perform(async move { rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|f| f.path().to_string_lossy().into_owned()) }, |p| Msg::Viewer(VMsg::OutPicked(SheetKind::Compress, p)))
            }
            SheetKind::Protect => {
                if v.t1.len() < 6 { self.toast = Some("Use at least 6 characters".into()); return Task::none(); }
                if v.t1 != v.t2 { self.toast = Some("The passwords don't match".into()); return Task::none(); }
                let name = format!("{} (protected).pdf", v.doc.name.trim_end_matches(".pdf"));
                Task::perform(async move { rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|f| f.path().to_string_lossy().into_owned()) }, |p| Msg::Viewer(VMsg::OutPicked(SheetKind::Protect, p)))
            }
            SheetKind::Split => Task::perform(async { rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_string_lossy().into_owned()) }, |p| Msg::Viewer(VMsg::OutPicked(SheetKind::Split, p))),
            SheetKind::Recognize => self.run_tool("ocr_recognize", json!({ "doc": id }), "Text recognized".into()),
            SheetKind::Watermark => {
                if v.t1.trim().is_empty() { return Task::none(); }
                let (t, op) = (v.t1.clone(), v.num);
                self.run_tool("doc_watermark", json!({ "doc": id, "text": t, "opacity": op, "font_size": 64 }), "Watermark added".into())
            }
            SheetKind::Crop => {
                let m = v.num;
                self.run_tool("page_set_box", json!({ "doc": id, "box": "crop", "margins": [m, m, m, m] }), "Pages cropped".into())
            }
            _ => Task::none(),
        }
    }

    pub fn viewer_more_items(&self) -> (Vec<MenuItem>, PopAt) {
        let two = self.store.settings.two_pages;
        let pdf = self.v.as_ref().map(|v| v.is_pdf()).unwrap_or(true);
        let mut v = vec![
            MenuItem::new("Pages", "layout-grid", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Pages)))),
            MenuItem::new("Bookmarks", "bookmark", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Outline)))),
            MenuItem::new("Two pages", "columns-2", Msg::Toggle(crate::settings_ui::Flag::TwoPages)).checked(two),
            MenuItem::new("Fit to width", "maximize", Msg::Viewer(VMsg::FitWidth)),
            MenuItem::new("Read aloud", "audio-lines", Msg::Viewer(VMsg::Sheet(Some(SheetKind::ReadAloud)))),
        ];
        if pdf {
            v.push(MenuItem::new("Undo", "undo-2", Msg::Viewer(VMsg::Undo)));
            v.push(MenuItem::new("Redo", "redo-2", Msg::Viewer(VMsg::Redo)));
            v.push(MenuItem::new("Save", "save", Msg::Viewer(VMsg::Save)));
        }
        v.push(MenuItem::new("Properties", "info", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Info)))));
        v.push(MenuItem::new("More tools", "wrench", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Tools)))));
        (v, PopAt::TopRight)
    }

    pub fn viewer_share_items(&self) -> (Vec<MenuItem>, PopAt) {
        let path = self.v.as_ref().and_then(|v| v.doc.path.clone()).unwrap_or_default();
        (
            vec![
                MenuItem::new("Save a copy…", "save", Msg::Viewer(VMsg::SaveCopy)),
                MenuItem::new("Show in Finder", "folder-open", Msg::Reveal(path.clone())),
                MenuItem::new("Print…", "printer", Msg::Viewer(VMsg::Noop)),
                MenuItem::new("Copy path", "copy", Msg::CopyPath(path)),
            ],
            PopAt::TopRight,
        )
    }
}

use std::sync::LazyLock;
pub static SCROLL_ID: LazyLock<iced::widget::Id> = LazyLock::new(|| iced::widget::Id::new("pages"));

fn save_signature(strokes: &[Vec<(f32, f32)>]) -> Result<(), String> {
    // a 3x-sized raster of the pad (460x180), black ink on transparent
    let (w, h) = (460usize, 180usize);
    let mut px = vec![0u8; w * h * 4];
    let mut dot = |cx: f32, cy: f32| {
        for dy in -2i32..=2 { for dx in -2i32..=2 {
            if dx * dx + dy * dy > 5 { continue; }
            let (x, y) = (cx as i32 + dx, cy as i32 + dy);
            if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { let i = (y as usize * w + x as usize) * 4; px[i..i + 4].copy_from_slice(&[10, 20, 60, 255]); }
        } }
    };
    for s in strokes {
        for pair in s.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let n = ((x1 - x0).abs().max((y1 - y0).abs()) as usize).max(1);
            for i in 0..=n { let t = i as f32 / n as f32; dot(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t); }
        }
        if s.len() == 1 { dot(s[0].0, s[0].1); }
    }
    let file = std::fs::File::create(store::data_dir().join("signature.png")).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut wr| wr.write_image_data(&px)).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- overlay canvas

struct Overlay { page: u32, zoom: f32, sel: Vec<[f32; 4]>, hits: Vec<([f32; 4], bool)>, stroke: Vec<(f32, f32)>, color: Color, tool: Tool }

#[derive(Default)]
struct OverlayState { down: bool }

impl canvas::Program<Msg> for Overlay {
    type State = OverlayState;

    fn update(&self, st: &mut OverlayState, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Msg>> {
        let pos = cursor.position_in(bounds);
        let z = self.zoom;
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = pos?;
                st.down = true;
                Some(canvas::Action::publish(Msg::Viewer(VMsg::Down(self.page, p.x / z, p.y / z))).and_capture())
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if st.down => {
                let p = cursor.position()? - iced::Vector::new(bounds.x, bounds.y);
                Some(canvas::Action::publish(Msg::Viewer(VMsg::Drag(self.page, p.x / z, p.y / z))))
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.down => {
                st.down = false;
                let (px, py) = cursor.position().map(|p| (p.x - bounds.x, p.y - bounds.y)).unwrap_or((0.0, 0.0));
                Some(canvas::Action::publish(Msg::Viewer(VMsg::Up(self.page, px / z, py / z))))
            }
            _ => None,
        }
    }

    fn draw(&self, _st: &OverlayState, renderer: &iced::Renderer, _th: &iced::Theme, bounds: Rectangle, _c: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, bounds.size());
        let z = self.zoom;
        for (r, cur) in &self.hits {
            let col = if *cur { Color::from_rgba(1.0, 0.55, 0.0, 0.55) } else { Color::from_rgba(1.0, 0.92, 0.2, 0.45) };
            f.fill_rectangle(Point::new(r[0] * z, r[1] * z), iced::Size::new((r[2] - r[0]) * z, (r[3] - r[1]) * z), col);
        }
        for r in &self.sel {
            f.fill_rectangle(Point::new(r[0] * z, r[1] * z), iced::Size::new((r[2] - r[0]) * z, (r[3] - r[1]) * z), Color::from_rgba(0.04, 0.52, 1.0, 0.3));
        }
        if self.stroke.len() > 1 {
            let path = Path::new(|b| { b.move_to(Point::new(self.stroke[0].0 * z, self.stroke[0].1 * z)); for (x, y) in &self.stroke[1..] { b.line_to(Point::new(x * z, y * z)); } });
            f.stroke(&path, Stroke::default().with_color(self.color).with_width(2.0 * z).with_line_cap(canvas::LineCap::Round).with_line_join(canvas::LineJoin::Round));
        }
        vec![f.into_geometry()]
    }

    fn mouse_interaction(&self, _st: &OverlayState, bounds: Rectangle, c: mouse::Cursor) -> mouse::Interaction {
        if !c.is_over(bounds) { return mouse::Interaction::default(); }
        match self.tool { Tool::Read | Tool::Highlight | Tool::Underline => mouse::Interaction::Text, _ => mouse::Interaction::Crosshair }
    }
}

struct SigPad<'a> { strokes: &'a [Vec<(f32, f32)>] }
impl canvas::Program<Msg> for SigPad<'_> {
    type State = OverlayState;
    fn update(&self, st: &mut OverlayState, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Msg>> {
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => { let p = cursor.position_in(bounds)?; st.down = true; Some(canvas::Action::publish(Msg::Viewer(VMsg::SigDown(p.x, p.y))).and_capture()) }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if st.down => { let p = cursor.position()? - iced::Vector::new(bounds.x, bounds.y); Some(canvas::Action::publish(Msg::Viewer(VMsg::SigDrag(p.x, p.y)))) }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if st.down => { st.down = false; Some(canvas::Action::publish(Msg::Viewer(VMsg::SigUp))) }
            _ => None,
        }
    }
    fn draw(&self, _st: &OverlayState, renderer: &iced::Renderer, _th: &iced::Theme, bounds: Rectangle, _c: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, bounds.size());
        for s in self.strokes {
            if s.len() < 2 { continue; }
            let path = Path::new(|b| { b.move_to(Point::new(s[0].0, s[0].1)); for (x, y) in &s[1..] { b.line_to(Point::new(*x, *y)); } });
            f.stroke(&path, Stroke::default().with_color(rgb(0x0A143C)).with_width(4.0).with_line_cap(canvas::LineCap::Round).with_line_join(canvas::LineJoin::Round));
        }
        vec![f.into_geometry()]
    }
}

// ---------------------------------------------------------------- view

impl App {
    pub fn viewer_view(&self) -> Element<'_, Msg> {
        let p = self.p;
        let Some(v) = self.v.as_ref() else { return self.screen_header(true, None) };
        let pages: Element<'_, Msg> = if v.grid.is_some() { self.grid_element(v) } else { iced::widget::responsive(move |size| self.pages_scroll(v, size.width)).into() };
        let mut layers: Vec<Element<'_, Msg>> = vec![container(pages).style(move |_| container::Style { background: Some(iced::Background::Color(al(p.desk, if p.dark { 0.9 } else { 0.78 }))), ..Default::default() }).width(Length::Fill).height(Length::Fill).into(), self.viewer_top_bar(v)];
        if v.grid.is_none() { layers.push(self.viewer_bottom(v)); }
        if v.sel.is_some() && v.tool == Tool::Read { layers.push(self.selection_bar()); }
        if let Some(pr) = &v.prompt { layers.push(self.prompt_dialog(pr)); }
        if let Some(e) = &v.editing { layers.push(self.edit_dialog(v, e)); }
        if let Some(b) = self.busy.as_ref().or(v.busy.as_ref()) {
            layers.push(container(container(t::<Msg>(b.as_str(), 16.0, p.ink).font(medium())).padding([12, 22]).style(frost(p, 999.0))).center_x(Length::Fill).padding(iced::Padding { top: 96.0, ..Default::default() }).into());
        }
        let main: Element<'_, Msg> = stack(layers).width(Length::Fill).height(Length::Fill).into();
        match v.sheet {
            Some(k) => row![main, self.sheet_panel(v, k)].into(),
            None => main,
        }
    }

    /// The pages, centred in the space there is (and scrollable both ways when zoomed past it).
    fn pages_scroll<'a>(&'a self, v: &'a ViewerState, avail_w: f32) -> Element<'a, Msg> {
        let p = self.p;
        let two = self.two();
        let rows = v.rows(two);
        let hits_on = |page: u32| -> Vec<([f32; 4], bool)> {
            v.hits.iter().enumerate().filter(|(_, h)| h.0 == page).flat_map(|(i, h)| h.1.chunks(4).filter(|c| c.len() == 4).map(move |c| ([c[0], c[1], c[2], c[3]], i == v.hit))).collect()
        };
        let mut col = column![Space::new().height(TOP)].spacing(GAP).align_x(Alignment::Center);
        let mut widest = 0.0f32;
        for r in &rows {
            let mut rw = row![].spacing(GAP).align_y(Alignment::Start);
            let mut row_w = 0.0;
            for &i in r {
                let (pw, ph) = page_dims(v, i);
                let (w, h) = (pw * v.zoom, ph * v.zoom);
                row_w += w + GAP;
                let img: Element<'_, Msg> = match v.rendered.get(&(i as u32)) {
                    Some((_, hd)) => image(hd.clone()).width(w).height(h).filter_method(image::FilterMethod::Linear).into(),
                    None => container("").width(w).height(h).into(),
                };
                let ov = Overlay {
                    page: i as u32, zoom: v.zoom,
                    sel: v.sel.as_ref().filter(|s| s.page == i as u32).map(|_| v.sel_rects.clone()).unwrap_or_default(),
                    hits: hits_on(i as u32),
                    stroke: if v.stroke_page == i as u32 { v.stroke.clone() } else { vec![] },
                    color: v.color(), tool: v.tool,
                };
                let page = container(stack![img, Canvas::new(ov).width(w).height(h)]).width(w).height(h).style(move |_| container::Style {
                    background: Some(iced::Background::Color(Color::WHITE)),
                    shadow: shadow(al(Color::BLACK, if p.dark { 0.5 } else { 0.2 }), 18.0, 6.0),
                    ..Default::default()
                });
                rw = rw.push(page);
            }
            widest = widest.max(row_w);
            col = col.push(rw);
        }
        col = col.push(Space::new().height(170));
        let wrapper = (widest + 60.0).max(avail_w);
        scrollable(container(col).center_x(Length::Fixed(wrapper))).style(crate::theme::invisible_scroll)
            .id(SCROLL_ID.clone())
            .direction(scrollable::Direction::Both { vertical: scrollable::Scrollbar::new(), horizontal: scrollable::Scrollbar::new() })
            .on_scroll(|vp| Msg::Viewer(VMsg::Scrolled(vp.absolute_offset().y)))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn viewer_top_bar<'a>(&'a self, v: &'a ViewerState) -> Element<'a, Msg> {
        let p = self.p;
        let title = row![
            column![
                t::<Msg>(v.doc.name.clone(), 18.0, p.ink).font(semibold()).wrapping(text::Wrapping::None),
                t::<Msg>(if v.grid.is_some() { format!("{} sheet(s)", v.doc.pages.len()) } else { format!("Page {} of {}", v.page + 1, v.doc.pages.len()) }, 14.0, p.ink_soft),
            ].width(Length::Fill),
            pad_btn(container(icon("search", 20.0, p.ink)).padding(8), 18.0, Msg::Viewer(VMsg::Sheet(Some(SheetKind::Search)))),
        ].align_y(Alignment::Center).spacing(8);
        let pill = container(title).padding([8, 20]).width(Length::Fill).style(frost(p, 30.0));
        let bar = row![
            solid_circle(p, "chevron-left", 48.0, Msg::Back),
            pill,
            solid_circle(p, "share-2", 48.0, Msg::Pop(Some(Pop::ViewerShare))),
            solid_circle(p, "ellipsis", 48.0, Msg::Pop(Some(Pop::ViewerMore))),
        ].spacing(12).align_y(Alignment::Center).width(Length::Fill);
        container(container(bar).max_width(980)).center_x(Length::Fill).padding(iced::Padding { top: 34.0, left: 24.0, right: 24.0, bottom: 0.0 }).into()
    }

    fn viewer_bottom<'a>(&'a self, v: &'a ViewerState) -> Element<'a, Msg> {
        let p = self.p;
        let n = v.doc.pages.len().max(1);
        let slider_row = row![
            container(t::<Msg>(format!("{}", v.page + 1), 18.0, p.ink).font(semibold())).padding([8, 18]).style(frost(p, 999.0)),
            slider(0.0..=(n.saturating_sub(1)) as f32, v.page as f32, |f| Msg::Viewer(VMsg::Slide(f))).step(1.0).width(Length::Fill),
            pad_btn(container(icon("minus", 18.0, p.ink)).padding(10).style(glass(p, 999.0)), 999.0, Msg::Viewer(VMsg::Zoom(1.0 / 1.2))),
            pad_btn(container(icon("plus", 18.0, p.ink)).padding(10).style(glass(p, 999.0)), 999.0, Msg::Viewer(VMsg::Zoom(1.2))),
        ].spacing(12).align_y(Alignment::Center);

        let tbtn = |name: &'static str, tool: Tool, on: bool, msg: Msg| -> Element<'a, Msg> {
            let _ = tool;
            let ink = if on { candy::sky() } else { p.ink };
            pad_btn(container(icon(name, 26.0, ink)).padding(12).style(move |_| container::Style { background: if on { Some(iced::Background::Color(al(candy::sky(), 0.16))) } else { None }, border: iced::Border { radius: 22.0.into(), ..Default::default() }, ..Default::default() }), 22.0, msg).into()
        };
        let sheet = v.sheet;
        let dock: Element<'a, Msg> = if v.is_pdf() {
            let tools = row![
                tbtn("pen-line", Tool::Edit, v.tool == Tool::Edit, Msg::Viewer(VMsg::Sheet(Some(SheetKind::Edit)))),
                tbtn("message-square-text", Tool::Note, sheet == Some(SheetKind::Comment), Msg::Viewer(VMsg::Sheet(Some(SheetKind::Comment)))),
                tbtn("highlighter", Tool::Highlight, v.tool == Tool::Highlight, Msg::Viewer(VMsg::SetTool(if v.tool == Tool::Highlight { Tool::Read } else { Tool::Highlight }))),
                tbtn("pencil", Tool::Draw, v.tool == Tool::Draw, Msg::Viewer(VMsg::SetTool(if v.tool == Tool::Draw { Tool::Read } else { Tool::Draw }))),
                tbtn("signature", Tool::Fill(FillEl::Text), matches!(v.tool, Tool::Fill(_)), Msg::Viewer(VMsg::Sheet(Some(SheetKind::FillSign)))),
            ].spacing(6);
            row![container(tools).padding([6, 14]).style(frost(p, 34.0)), solid_circle(p, "layout-grid", 60.0, Msg::Viewer(VMsg::Sheet(Some(SheetKind::Tools))))].spacing(12).align_y(Alignment::Center).into()
        } else {
            let tools = row![
                tbtn("search", Tool::Read, sheet == Some(SheetKind::Search), Msg::Viewer(VMsg::Sheet(Some(SheetKind::Search)))),
                tbtn("audio-lines", Tool::Read, sheet == Some(SheetKind::ReadAloud), Msg::Viewer(VMsg::Sheet(Some(SheetKind::ReadAloud)))),
                tbtn("file-output", Tool::Read, sheet == Some(SheetKind::Export), Msg::Viewer(VMsg::Sheet(Some(SheetKind::Export)))),
            ].spacing(6);
            container(tools).padding([6, 14]).style(frost(p, 34.0)).into()
        };
        let col = column![container(slider_row).padding([8, 16]).max_width(620).style(frost(p, 28.0)), dock].spacing(14).align_x(Alignment::Center);
        let w = if v.sheet.is_some() { Length::Fill } else { Length::Fill };
        container(col).center_x(w).align_bottom(Length::Fill).padding(iced::Padding { bottom: 26.0, left: 20.0, right: 20.0, top: 0.0 }).into()
    }

    fn selection_bar(&self) -> Element<'_, Msg> {
        let p = self.p;
        let b = |label: &'static str, ic: &'static str, a: SelAct| pad_btn(row![icon(ic, 17.0, p.ink), t::<Msg>(label, 15.0, p.ink).font(medium())].spacing(6).padding([9, 14]).align_y(Alignment::Center), 16.0, Msg::Viewer(VMsg::SelAction(a)));
        let bar = row![b("Copy", "copy", SelAct::Copy), b("Highlight", "highlighter", SelAct::Highlight), b("Underline", "underline", SelAct::Underline), b("Strike", "minus", SelAct::Strike), b("Note", "message-square-plus", SelAct::Note), b("Search", "search", SelAct::Search)].spacing(2);
        container(container(bar).padding(6).style(frost(p, 26.0))).center_x(Length::Fill).align_bottom(Length::Fill).padding(iced::Padding { bottom: 170.0, ..Default::default() }).into()
    }

    fn prompt_dialog<'a>(&'a self, pr: &'a Prompt) -> Element<'a, Msg> {
        let p = self.p;
        let title = match pr.kind { PromptKind::Note => "Add a note", PromptKind::FillText => "Type the text" };
        let field = text_input("Write here…", &pr.text).on_input(|s| Msg::Viewer(VMsg::PromptText(s))).on_submit(Msg::Viewer(VMsg::PromptOk)).size(18).padding(12).width(360).style(input_style(p));
        let card = column![t::<Msg>(title, 22.0, p.ink).font(bold()), field, row![pad_btn(container(t::<Msg>("Cancel", 16.0, p.ink).font(medium())).padding([10, 18]), 14.0, Msg::Viewer(VMsg::PromptCancel)), Space::new().width(Length::Fill), pill("Add", candy::sky(), Msg::Viewer(VMsg::PromptOk))].align_y(Alignment::Center)].spacing(14);
        stack![mouse_area(container("").width(Length::Fill).height(Length::Fill).style(|_| container::Style { background: Some(iced::Background::Color(al(Color::BLACK, 0.25))), ..Default::default() })).on_press(Msg::Viewer(VMsg::PromptCancel)), container(container(card).padding(24).style(frost(p, 30.0))).center(Length::Fill)].into()
    }

    fn edit_dialog<'a>(&'a self, v: &'a ViewerState, e: &'a Para) -> Element<'a, Msg> {
        let p = self.p;
        let ed = text_editor(&v.edit_content).on_action(|a| Msg::Viewer(VMsg::Para(a))).size(17).height(Length::Fixed(220.0)).padding(10);
        let _ = e;
        let card = column![t::<Msg>("Edit text", 22.0, p.ink).font(bold()), ed, row![pad_btn(container(t::<Msg>("Cancel", 16.0, p.ink).font(medium())).padding([10, 18]), 14.0, Msg::Viewer(VMsg::ParaCancel)), Space::new().width(Length::Fill), pill("Save", candy::sky(), Msg::Viewer(VMsg::ParaSave))].align_y(Alignment::Center)].spacing(14).width(520);
        stack![mouse_area(container("").width(Length::Fill).height(Length::Fill).style(|_| container::Style { background: Some(iced::Background::Color(al(Color::BLACK, 0.25))), ..Default::default() })).on_press(Msg::Viewer(VMsg::ParaCancel)), container(container(card).padding(24).style(frost(p, 30.0))).center(Length::Fill)].into()
    }

    // ---- tool panels (a frosted inspector on the right)
    fn sheet_panel<'a>(&'a self, v: &'a ViewerState, k: SheetKind) -> Element<'a, Msg> {
        let p = self.p;
        let title = match k {
            SheetKind::Pages | SheetKind::Organize => "Pages", SheetKind::Edit => "Edit PDF", SheetKind::FillSign => "Fill & Sign", SheetKind::Comment => "Comment", SheetKind::ReadAloud => "Read aloud",
            SheetKind::Crop => "Crop pages", SheetKind::Compress => "Compress", SheetKind::Export => "Export", SheetKind::Protect => "Set password", SheetKind::Recognize => "Recognize text",
            SheetKind::Split => "Split", SheetKind::Watermark => "Watermark", SheetKind::Search => "Find", SheetKind::Info => "Properties", SheetKind::Outline => "Bookmarks", SheetKind::Tools => "Tools", SheetKind::Signature => "Your signature",
        };
        let head = row![t::<Msg>(title, 24.0, p.ink).font(bold()), Space::new().width(Length::Fill), pad_btn(container(icon("x", 18.0, p.ink)).padding(8).style(glass(p, 999.0)), 999.0, Msg::Viewer(VMsg::Sheet(None)))].align_y(Alignment::Center);
        let body: Element<'a, Msg> = self.sheet_body(v, k);
        let panel = container(column![head, scrollable(container(body).padding(iced::Padding { right: 6.0, ..Default::default() })).style(crate::theme::invisible_scroll).height(Length::Fill)].spacing(16)).padding(22).width(364).height(Length::Fill).style(frost(p, 30.0));
        container(panel).padding(iced::Padding { top: 34.0, right: 16.0, bottom: 16.0, left: 6.0 }).height(Length::Fill).into()
    }

    fn lab<'a>(&self, s: &'a str) -> Element<'a, Msg> { t::<Msg>(s, 14.0, self.p.ink_soft).into() }

    fn big_btn<'a>(&self, label: &'a str, ic: &'static str, msg: Msg) -> Element<'a, Msg> {
        let p = self.p;
        pad_btn(container(row![icon(ic, 20.0, p.ink), t::<Msg>(label, 17.0, p.ink).font(medium())].spacing(12).align_y(Alignment::Center)).padding([13, 16]).width(Length::Fill).style(move |_| container::Style { background: Some(iced::Background::Color(al(p.ink, 0.06))), border: iced::Border { radius: 16.0.into(), ..Default::default() }, ..Default::default() }), 16.0, msg).width(Length::Fill).into()
    }

    fn colors<'a>(&self, v: &ViewerState) -> Element<'a, Msg> {
        let p = self.p;
        row(COLORS.iter().enumerate().map(|(i, c)| {
            let on = i == v.color;
            pad_btn(container("").width(30).height(30).style(move |_| container::Style { background: Some(iced::Background::Color(rgb(*c))), border: iced::Border { color: if on { p.ink } else { al(Color::WHITE, 0.6) }, width: if on { 3.0 } else { 1.0 }, radius: 15.0.into() }, ..Default::default() }), 15.0, Msg::Viewer(VMsg::Color(i))).into()
        })).spacing(10).into()
    }

    fn field<'a>(&self, ph: &'a str, val: &'a str, secure: bool, f: fn(String) -> VMsg) -> Element<'a, Msg> {
        text_input(ph, val).on_input(move |s| Msg::Viewer(f(s))).secure(secure).size(17).padding(12).style(input_style(self.p)).into()
    }

    fn sheet_body<'a>(&'a self, v: &'a ViewerState, k: SheetKind) -> Element<'a, Msg> {
        let p = self.p;
        match k {
            SheetKind::Tools => {
                let mut c = column![].spacing(8);
                let items: Vec<(&str, &'static str, Msg)> = vec![
                    ("Edit PDF", "file-pen-line", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Edit)))),
                    ("Fill & Sign", "signature", Msg::Viewer(VMsg::Sheet(Some(SheetKind::FillSign)))),
                    ("Comment", "message-square-text", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Comment)))),
                    ("Organize pages", "layout-grid", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Pages)))),
                    ("Crop pages", "crop", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Crop)))),
                    ("Recognize text", "scan-text", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Recognize)))),
                    ("Read aloud", "audio-lines", Msg::Viewer(VMsg::Sheet(Some(SheetKind::ReadAloud)))),
                    ("Compress", "file-archive", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Compress)))),
                    ("Export", "file-output", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Export)))),
                    ("Set password", "lock", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Protect)))),
                    ("Split", "scissors", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Split)))),
                    ("Watermark", "droplet", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Watermark)))),
                ];
                for (l, i, m) in items { c = c.push(self.big_btn(l, i, m)); }
                c.into()
            }
            SheetKind::Pages | SheetKind::Organize => {
                let mut grid = column![].spacing(12);
                let n = v.doc.pages.len();
                for chunk in (0..n).collect::<Vec<_>>().chunks(3) {
                    let mut r = row![].spacing(12);
                    for &i in chunk {
                        let on = v.picked.contains(&(i as u32));
                        let th: Element<'_, Msg> = match v.page_thumbs.get(&(i as u32)) { Some(h) => image(h.clone()).width(96).filter_method(image::FilterMethod::Linear).into(), None => container("").width(96).height(124).style(|_| container::Style { background: Some(iced::Background::Color(Color::WHITE)), ..Default::default() }).into() };
                        let cell = column![container(th).padding(3).style(move |_| container::Style { border: iced::Border { color: if on { candy::sky() } else { Color::TRANSPARENT }, width: 3.0, radius: 6.0.into() }, ..Default::default() }), t::<Msg>(format!("{}", i + 1), 13.0, p.ink_soft)].align_x(Alignment::Center).spacing(4);
                        r = r.push(pad_btn(cell, 8.0, Msg::Viewer(VMsg::PageSel(i as u32))));
                    }
                    grid = grid.push(r);
                }
                let acts = column![
                    row![self.big_btn("Rotate", "rotate-cw", Msg::Viewer(VMsg::Rotate(90))), self.big_btn("Delete", "trash-2", Msg::Viewer(VMsg::DeletePages))].spacing(8),
                    row![self.big_btn("Blank page", "file-plus-2", Msg::Viewer(VMsg::InsertBlank)), self.big_btn("Extract", "file-output", Msg::Viewer(VMsg::ExtractPages))].spacing(8),
                ].spacing(8);
                column![self.lab("Click pages to select them. With none selected, Rotate turns every page."), acts, grid].spacing(14).into()
            }
            SheetKind::Search => {
                let mut c = column![
                    row![self.field("Find in document", &v.query, false, VMsg::SearchInput), pad_btn(container(icon("search", 18.0, p.ink)).padding(12).style(glass(p, 14.0)), 14.0, Msg::Viewer(VMsg::SearchRun))].spacing(8).align_y(Alignment::Center),
                ].spacing(12);
                if v.searched {
                    c = c.push(row![t::<Msg>(if v.hits.is_empty() { "No matches".to_string() } else { format!("{} of {}", v.hit + 1, v.hits.len()) }, 15.0, p.ink_soft).width(Length::Fill),
                        pad_btn(container(icon("chevron-up", 18.0, p.ink)).padding(8), 12.0, Msg::Viewer(VMsg::SearchStep(-1))), pad_btn(container(icon("chevron-down", 18.0, p.ink)).padding(8), 12.0, Msg::Viewer(VMsg::SearchStep(1)))].align_y(Alignment::Center));
                    for (i, h) in v.hits.iter().enumerate().take(80) {
                        c = c.push(pad_btn(column![t::<Msg>(format!("Page {}", h.0 + 1), 12.0, p.ink_faint).font(bold()), t::<Msg>(h.2.clone(), 15.0, p.ink)].spacing(2).padding(8).width(Length::Fill), 12.0, Msg::Viewer(VMsg::GoPage(h.0))).width(Length::Fill));
                        let _ = i;
                    }
                }
                c.into()
            }
            SheetKind::Outline => {
                if v.outline.is_empty() { return self.lab("This document has no bookmarks."); }
                let mut c = column![].spacing(2);
                for o in &v.outline {
                    let b = t::<Msg>(o.title.clone(), 16.0, p.ink).font(medium());
                    let r = row![Space::new().width(o.level as f32 * 16.0), b].padding([8, 8]);
                    c = c.push(match o.page { Some(pg) => pad_btn(r, 10.0, Msg::Viewer(VMsg::GoPage(pg))).width(Length::Fill).into(), None => Element::from(r) });
                }
                c.into()
            }
            SheetKind::Info => {
                let d = &v.doc;
                let kv = |k: &'static str, val: String| -> Element<'a, Msg> { column![t::<Msg>(k, 12.0, p.ink_faint).font(bold()), t::<Msg>(val, 16.0, p.ink)].spacing(1).into() };
                column![
                    kv("NAME", d.name.clone()), kv("PAGES", d.pages.len().to_string()), kv("SIZE", store::human_size(d.file_size)),
                    kv("TITLE", d.title.clone().unwrap_or_else(|| "—".into())), kv("AUTHOR", d.author.clone().unwrap_or_else(|| "—".into())),
                    kv("CREATED WITH", d.creator.clone().unwrap_or_else(|| "—".into())), kv("PDF VERSION", d.pdf_version.clone()),
                    kv("PROTECTED", if d.encrypted { "Yes" } else { "No" }.into()), kv("FORM FIELDS", d.fields.to_string()), kv("SIGNED", if d.signed { "Yes" } else { "No" }.into()),
                ].spacing(12).into()
            }
            SheetKind::Comment => column![
                self.lab("Pick a tool, then use the page."),
                row![self.tool_chip("Highlight", "highlighter", v, Tool::Highlight), self.tool_chip("Underline", "underline", v, Tool::Underline)].spacing(8),
                row![self.tool_chip("Draw", "pencil", v, Tool::Draw), self.tool_chip("Note", "message-square-plus", v, Tool::Note)].spacing(8),
                self.lab("Colour"), self.colors(v),
                self.lab("Select text with the Read tool to copy it, mark it or add a note."),
                self.big_btn("Back to reading", "eye", Msg::Viewer(VMsg::SetTool(Tool::Read))),
            ].spacing(14).into(),
            SheetKind::Edit => column![
                self.lab("Click a paragraph on the page to change its words. The font, size and colour stay."),
                self.big_btn("Undo", "undo-2", Msg::Viewer(VMsg::Undo)), self.big_btn("Redo", "redo-2", Msg::Viewer(VMsg::Redo)), self.big_btn("Save", "save", Msg::Viewer(VMsg::Save)),
            ].spacing(12).into(),
            SheetKind::FillSign => column![
                self.lab("Pick what to place, then click the page."),
                row![self.tool_chip("Text", "type", v, Tool::Fill(FillEl::Text)), self.tool_chip("Date", "clock", v, Tool::Fill(FillEl::Date))].spacing(8),
                row![self.tool_chip("Check", "check", v, Tool::Fill(FillEl::Check)), self.tool_chip("Cross", "x", v, Tool::Fill(FillEl::Cross))].spacing(8),
                self.tool_chip("Signature", "signature", v, Tool::Fill(FillEl::Signature)),
                self.big_btn("Draw a new signature", "pencil", Msg::Viewer(VMsg::Sheet(Some(SheetKind::Signature)))),
            ].spacing(12).into(),
            SheetKind::Signature => column![
                self.lab("Draw your signature with the mouse or trackpad."),
                container(Canvas::new(SigPad { strokes: &v.sig }).width(Length::Fill).height(180)).style(|_| container::Style { background: Some(iced::Background::Color(Color::WHITE)), border: iced::Border { radius: 16.0.into(), ..Default::default() }, ..Default::default() }),
                row![self.big_btn("Clear", "rotate-ccw", Msg::Viewer(VMsg::SigClear)), pill("Save", candy::sky(), Msg::Viewer(VMsg::SigSave))].spacing(10).align_y(Alignment::Center),
            ].spacing(12).into(),
            SheetKind::ReadAloud => {
                let speaking = v.tts.is_some();
                column![
                    self.lab("Artefact reads the page aloud with this Mac's voice."),
                    self.big_btn("Read this page", "play", Msg::Viewer(VMsg::ReadPage(false))),
                    self.big_btn("Read from here to the end", "audio-lines", Msg::Viewer(VMsg::ReadPage(true))),
                    if speaking { self.big_btn("Stop", "pause", Msg::Viewer(VMsg::ReadStop)) } else { Space::new().into() },
                    self.lab("Speed"),
                    slider(-0.6..=1.2, v.num, |f| Msg::Viewer(VMsg::Num(f))).step(0.05),
                ].spacing(12).into()
            }
            SheetKind::Crop => column![self.lab("Trim every page by the same margin (points)."), slider(0.0..=120.0, v.num, |f| Msg::Viewer(VMsg::Num(f))).step(1.0), t::<Msg>(format!("{:.0} pt", v.num), 16.0, p.ink), pill("Crop all pages", candy::sky(), Msg::Viewer(VMsg::Run(SheetKind::Crop)))].spacing(14).into(),
            SheetKind::Compress => column![self.lab("Saves a smaller copy: pictures are brought down to 150 ppi and recompressed, and unused parts dropped."), pill("Save a smaller copy", candy::sky(), Msg::Viewer(VMsg::Run(SheetKind::Compress)))].spacing(14).into(),
            SheetKind::Export => {
                let mut c = column![self.lab("Choose a format; the text, headings, bold and italic come with it.")].spacing(8);
                let fmts: &[(&str, &'static str, &'static str)] = if v.is_pdf() { &[("Word (docx)", "docx", "file-pen-line"), ("Excel (xlsx)", "xlsx", "sheet"), ("PowerPoint (pptx)", "pptx", "presentation"), ("HTML", "html", "globe"), ("Rich Text (rtf)", "rtf", "file-text")] } else { &[("PDF", "pdf", "file-text"), ("Plain text (txt)", "txt", "type"), ("HTML", "html", "globe"), ("Markdown (md)", "md", "type"), ("Word (docx)", "docx", "file-pen-line"), ("Rich Text (rtf)", "rtf", "file-text"), ("OpenDocument (odt)", "odt", "file-text")] };
                for (l, e, i) in fmts { c = c.push(self.big_btn(l, i, Msg::Viewer(VMsg::ExportAs(e)))); }
                c.into()
            }
            SheetKind::Protect => column![
                self.lab("A protected copy is saved with AES-256. Keep the password safe: it can't be recovered."),
                self.field("New password", &v.t1, true, VMsg::Text1), self.field("Repeat the password", &v.t2, true, VMsg::Text2),
                self.lab("Use 6 or more characters."), pill("Save protected copy", candy::sky(), Msg::Viewer(VMsg::Run(SheetKind::Protect))),
            ].spacing(12).into(),
            SheetKind::Recognize => column![self.lab("Reads the words in scanned pages and adds them as invisible text, so the pages become searchable and selectable."), pill("Recognize text", candy::sky(), Msg::Viewer(VMsg::Run(SheetKind::Recognize)))].spacing(14).into(),
            SheetKind::Split => column![self.lab("Every how many pages?"), slider(1.0..=50.0, v.num, |f| Msg::Viewer(VMsg::Num(f))).step(1.0), t::<Msg>(format!("Every {:.0} page(s)", v.num), 16.0, p.ink), pill("Choose a folder and split", candy::sky(), Msg::Viewer(VMsg::Run(SheetKind::Split)))].spacing(14).into(),
            SheetKind::Watermark => column![self.field("Watermark text", &v.t1, false, VMsg::Text1), self.lab("Opacity"), slider(0.05..=1.0, v.num, |f| Msg::Viewer(VMsg::Num(f))).step(0.05), pill("Add to every page", candy::sky(), Msg::Viewer(VMsg::Run(SheetKind::Watermark)))].spacing(14).into(),
        }
    }

    fn tool_chip<'a>(&self, label: &'a str, ic: &'static str, v: &ViewerState, tool: Tool) -> Element<'a, Msg> {
        let p = self.p;
        let on = v.tool == tool;
        let ink = if on { Color::WHITE } else { p.ink };
        pad_btn(container(row![icon(ic, 18.0, ink), t::<Msg>(label, 16.0, ink).font(medium())].spacing(8).align_y(Alignment::Center)).padding([12, 14]).width(Length::Fill).style(move |_| container::Style { background: Some(iced::Background::Color(if on { candy::sky() } else { al(p.ink, 0.07) })), border: iced::Border { radius: 16.0.into(), ..Default::default() }, ..Default::default() }), 16.0, Msg::Viewer(VMsg::SetTool(tool))).width(Length::Fill).into()
    }

    pub fn pw_dialog(&self) -> Option<Element<'_, Msg>> {
        let p = self.p;
        let (path, pw) = self.pw.as_ref()?;
        let name = path.rsplit('/').next().unwrap_or("");
        let field = text_input("Password", pw).secure(true).on_input(|s| Msg::Viewer(VMsg::PwText(s))).on_submit(Msg::Viewer(VMsg::PwSubmit)).size(18).padding(12).width(340).style(input_style(p));
        let card = column![t::<Msg>("This file is password-protected", 21.0, p.ink).font(bold()), t::<Msg>(name.to_string(), 15.0, p.ink_soft), field, row![pad_btn(container(t::<Msg>("Cancel", 16.0, p.ink).font(medium())).padding([10, 18]), 14.0, Msg::Viewer(VMsg::PwCancel)), Space::new().width(Length::Fill), pill("Open", candy::sky(), Msg::Viewer(VMsg::PwSubmit))].align_y(Alignment::Center)].spacing(14);
        Some(stack![mouse_area(container("").width(Length::Fill).height(Length::Fill).style(|_| container::Style { background: Some(iced::Background::Color(al(Color::BLACK, 0.3))), ..Default::default() })).on_press(Msg::Viewer(VMsg::PwCancel)), container(container(card).padding(26).style(frost(p, 30.0))).center(Length::Fill)].into())
    }
}
