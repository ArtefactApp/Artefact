//! What the office screen shows, read from the backend: the paragraphs of a
//! Word or text file (page by page, as they arrive) and the pictures of the
//! slides of a deck. The look of a paragraph that the engine does not report
//! (heading, list, alignment, underline) is kept here as the edits are made.

use std::collections::HashMap;

use rust_glass::prelude::*;

use crate::backend::{Backend, DocId, DocInfo, Fetch, PtRect, Scale, TileKey, WordMark};

/// What a paragraph is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ParaStyle {
    #[default]
    Body,
    Heading,
    Bullet,
    Numbered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// How a paragraph looks, as far as the screen knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Look {
    pub style: ParaStyle,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub align: Align,
}

/// One paragraph of a Word or text document, with where it is in the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Para {
    pub text: String,
    pub look: Look,
    /// The engine page and the paragraph's index on it.
    pub src: (u32, u32),
    pub rect: PtRect,
    /// The table cell it is in, if any.
    pub cell: Option<Cell>,
    /// A picture of the page (a paragraph of no text), if it is one.
    pub picture: Option<PtRect>,
}

/// Where a paragraph sits in a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Index in `Words::tables`.
    pub table: usize,
    pub row: usize,
    pub col: usize,
    /// The first paragraph of the table: the one that draws it.
    pub first: bool,
}

/// A table of the document: its columns (fractions of its width) and rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub cols: Vec<f32>,
    pub rows: usize,
    /// The first row is a header (filled or bold in the file).
    pub header: bool,
    /// Fill of the header row, 0xRRGGBB, when the file gives one.
    pub fill: Option<u32>,
}

/// The paragraphs of a document, loaded a page at a time.
#[derive(Default)]
pub struct Words {
    /// The paragraphs of every page loaded, in reading order.
    pub paras: Vec<Para>,
    /// The tables of the pages loaded.
    pub tables: Vec<Table>,
    /// Per engine page: the generation it was read at, and its paragraphs.
    pages: Vec<Option<(u64, Vec<Para>, Vec<Table>)>>,
    looks: HashMap<(u32, u32), Look>,
    /// Bumped when `paras` was rebuilt.
    pub version: u32,
    /// Pages still to read.
    pub loading: bool,
    /// The steps of this edit, to take the look back with the engine's undo.
    steps: Vec<Step>,
    undone: Vec<Step>,
}

/// One undo step of the engine and how it changed a paragraph's look.
struct Step {
    src: (u32, u32),
    before: Look,
    after: Look,
}

impl Words {
    /// Reads the pages that are out of date, in order, until one is still
    /// coming. `keep` is the paragraph being typed in and its text, which a
    /// reload must not take away.
    pub fn pump(
        &mut self,
        be: &mut dyn Backend,
        id: DocId,
        info: &DocInfo,
        keep: Option<((u32, u32), &str)>,
    ) {
        let n = info.pages.len();
        self.pages.resize(n, None);
        let mut changed = false;
        self.loading = false;
        for page in 0..n {
            if self.pages[page].as_ref().is_some_and(|(g, _, _)| *g == info.generation) {
                continue;
            }
            let marks = match be.word_marks(id, page as u32) {
                Fetch::Pending => {
                    self.loading = true;
                    break;
                }
                Fetch::Ready(m) => m,
                Fetch::Failed(_) => Default::default(),
            };
            match be.paragraphs(id, page as u32) {
                Fetch::Pending => {
                    self.loading = true;
                    break;
                }
                Fetch::Failed(_) => self.pages[page] = Some((info.generation, Vec::new(), Vec::new())),
                Fetch::Ready(list) => {
                    // The body size of the page: a paragraph well above it is a heading.
                    let mut sizes: Vec<f32> = list.iter().map(|p| p.size).filter(|s| *s > 0.0).collect();
                    sizes.sort_by(f32::total_cmp);
                    let body = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
                    let mut paras: Vec<Para> = list
                        .iter()
                        .map(|p| {
                            let mut look = self.looks.get(&(p.page, p.index)).copied().unwrap_or_else(|| Look {
                                style: if body > 0.0 && p.size >= body * 1.25 {
                                    ParaStyle::Heading
                                } else {
                                    ParaStyle::Body
                                },
                                ..Look::default()
                            });
                            look.bold |= p.bold;
                            look.italic |= p.italic;
                            let text = match keep {
                                Some((src, t)) if src == (p.page, p.index) => t.to_string(),
                                _ => p.text.clone(),
                            };
                            Para { text, look, src: (p.page, p.index), rect: p.rect, cell: None, picture: None }
                        })
                        .collect();
                    let tables = tables_of(&marks, &mut paras);
                    for m in marks.iter().filter(|m| m.kind == 2 && m.rect.x1 - m.rect.x0 > 8.0) {
                        let at = paras.iter().position(|p| p.rect.y0 > m.rect.y0).unwrap_or(paras.len());
                        let src = (page as u32, 10_000 + at as u32);
                        let look = Look::default();
                        paras.insert(
                            at,
                            Para { text: String::new(), look, src, rect: m.rect, cell: None, picture: Some(m.rect) },
                        );
                    }
                    self.pages[page] = Some((info.generation, paras, tables));
                }
            }
            changed = true;
        }
        if changed {
            self.paras.clear();
            self.tables.clear();
            for (_, ps, ts) in self.pages.iter().flatten() {
                let base = self.tables.len();
                self.tables.extend(ts.iter().cloned());
                self.paras.extend(ps.iter().cloned().map(|mut p| {
                    if let Some(c) = p.cell.as_mut() {
                        c.table += base;
                    }
                    p
                }));
            }
            self.version += 1;
        }
    }

    /// Where the paragraph `src` of the engine is in `paras`.
    pub fn index_of(&self, src: (u32, u32)) -> Option<usize> {
        self.paras.iter().position(|p| p.src == src)
    }

    /// Changes the look of the paragraph at `i`, here and for the reloads.
    pub fn set_look(&mut self, i: usize, f: impl FnOnce(&mut Look)) {
        let Some(p) = self.paras.get_mut(i) else { return };
        f(&mut p.look);
        self.looks.insert(p.src, p.look);
    }
}

impl Words {
    /// Notes one undo step of the engine: `src` went from `before` to `after`.
    pub fn step(&mut self, src: (u32, u32), before: Look, after: Look) {
        self.steps.push(Step { src, before, after });
        self.undone.clear();
    }

    /// The engine took a step back: so does the look.
    pub fn undo_look(&mut self) {
        if let Some(s) = self.steps.pop() {
            self.put(s.src, s.before);
            self.undone.push(s);
        }
    }

    /// The engine took a step forward again.
    pub fn redo_look(&mut self) {
        if let Some(s) = self.undone.pop() {
            self.put(s.src, s.after);
            self.steps.push(s);
        }
    }

    /// The edit is over: the steps are no more.
    pub fn forget_steps(&mut self) {
        self.steps.clear();
        self.undone.clear();
    }

    fn put(&mut self, src: (u32, u32), look: Look) {
        self.looks.insert(src, look);
        if let Some(p) = self.paras.iter_mut().find(|p| p.src == src) {
            p.look = look;
        }
    }
}

/// The picture of a slide in hand.
struct Pic {
    image: ImageId,
    generation: u64,
    scale: Scale,
    born: f64,
}

/// The pictures of the slides of a deck, asked for and uploaded as needed.
#[derive(Default)]
pub struct Pics {
    pics: HashMap<u32, Pic>,
    /// Slides the engine could not draw, at this generation.
    failed: std::collections::HashSet<(u32, u64)>,
}

/// How many slides each side of the one in front keep their picture: a deck
/// of hundreds does not hold hundreds of textures.
const KEEP: u32 = 4;

impl Pics {
    /// Uploads the tiles that came. `true` when something did.
    pub fn receive(&mut self, ctx: &mut Context, be: &mut dyn Backend, id: DocId, generation: u64) -> bool {
        let mut any = false;
        for (key, image) in be.take_tiles(id) {
            let Ok(image) = image else {
                any |= self.failed.insert((key.page, key.generation));
                continue;
            };
            if key.generation != generation || image.width == 0 || image.height == 0 {
                continue;
            }
            if self.pics.get(&key.page).is_some_and(|p| p.generation == generation && p.scale >= key.scale) {
                continue;
            }
            let new = ctx.add_dynamic_image(image.width, image.height, image.rgba);
            let born = if self.pics.contains_key(&key.page) { ctx.time - 1.0 } else { ctx.time };
            if let Some(old) =
                self.pics.insert(key.page, Pic { image: new, generation, scale: key.scale, born })
            {
                ctx.remove_image(old.image);
            }
            any = true;
        }
        any
    }

    /// Asks for `pages` (the one in front first), each to fill `width` points.
    pub fn want(
        &mut self,
        ctx: &Context,
        be: &mut dyn Backend,
        id: DocId,
        info: &DocInfo,
        pages: &[u32],
        width: f32,
    ) {
        let ppp = ctx.pixels_per_point;
        let keys: Vec<TileKey> = pages
            .iter()
            .filter_map(|&page| {
                if self.failed.contains(&(page, info.generation)) {
                    return None;
                }
                let w = info.page(page)?.width.max(1.0);
                // In quarter steps, so a slide is not drawn again for a few points.
                let s = ((width * ppp / w) * 4.0).ceil() / 4.0;
                let scale = Scale::new(s.clamp(0.25, 4.0));
                let have =
                    self.pics.get(&page).is_some_and(|p| p.generation == info.generation && p.scale >= scale);
                (!have).then_some(TileKey { page, scale, rect: None, generation: info.generation })
            })
            .collect();
        be.request_tiles(id, &keys);
    }

    /// The picture of `page`, and how much of it shows (it fades in).
    pub fn get(&self, ctx: &mut Context, page: usize) -> Option<(ImageId, f32)> {
        let p = self.pics.get(&(page as u32))?;
        let a = ((ctx.time - p.born) / 0.22).clamp(0.0, 1.0) as f32;
        if a < 1.0 {
            ctx.request_repaint();
        }
        Some((p.image, a))
    }

    /// Whether the engine gave up on `page`.
    pub fn failed(&self, page: usize, generation: u64) -> bool {
        self.failed.contains(&(page as u32, generation))
    }

    /// Lets go of the pictures far from `page`.
    pub fn trim(&mut self, ctx: &mut Context, page: usize) {
        let page = page as u32;
        self.pics.retain(|&p, pic| {
            let near = p.abs_diff(page) <= KEEP;
            if !near {
                ctx.remove_image(pic.image);
            }
            near
        });
    }

    /// Lets the pictures go (the deck changed or the screen closed).
    pub fn clear(&mut self, ctx: &mut Context) {
        for (_, p) in self.pics.drain() {
            ctx.remove_image(p.image);
        }
        self.failed.clear();
    }
}

/// Finds the tables of a page from its lines: lines that touch make one table, its vertical
/// lines are the column edges, its horizontal ones the row edges. The paragraphs inside get
/// their cell. Tables come in reading order.
fn tables_of(marks: &[WordMark], paras: &mut [Para]) -> Vec<Table> {
    let lines: Vec<&WordMark> = marks.iter().filter(|m| m.kind == 1).collect();
    let mut group: Vec<usize> = (0..lines.len()).collect();
    fn root(g: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while g[r] != r {
            r = g[r];
        }
        g[i] = r;
        r
    }
    let touch = |a: &WordMark, b: &WordMark| {
        a.rect.x0.min(a.rect.x1) <= b.rect.x0.max(b.rect.x1) + 1.5
            && b.rect.x0.min(b.rect.x1) <= a.rect.x0.max(a.rect.x1) + 1.5
            && a.rect.y0.min(a.rect.y1) <= b.rect.y0.max(b.rect.y1) + 1.5
            && b.rect.y0.min(b.rect.y1) <= a.rect.y0.max(a.rect.y1) + 1.5
    };
    for i in 0..lines.len() {
        for j in 0..i {
            if touch(lines[i], lines[j]) {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[a] = b;
            }
        }
    }
    let mut roots: Vec<usize> = (0..lines.len()).map(|i| root(&mut group, i)).collect();
    let mut kinds = roots.clone();
    kinds.sort_unstable();
    kinds.dedup();
    let mut found: Vec<(PtRect, Vec<f32>, Vec<f32>)> = Vec::new();
    for r in kinds {
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        let mut bb = PtRect::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (i, m) in lines.iter().enumerate().filter(|(i, _)| roots[*i] == r) {
            let _ = i;
            bb = PtRect::new(bb.x0.min(m.rect.x0.min(m.rect.x1)), bb.y0.min(m.rect.y0.min(m.rect.y1)), bb.x1.max(m.rect.x0.max(m.rect.x1)), bb.y1.max(m.rect.y0.max(m.rect.y1)));
            if (m.rect.x0 - m.rect.x1).abs() < 1.0 && (m.rect.y0 - m.rect.y1).abs() > 2.0 {
                xs.push(m.rect.x0);
            } else if (m.rect.y0 - m.rect.y1).abs() < 1.0 && (m.rect.x0 - m.rect.x1).abs() > 2.0 {
                ys.push(m.rect.y0);
            }
        }
        let edges = |mut v: Vec<f32>| {
            v.sort_by(f32::total_cmp);
            let mut out: Vec<f32> = Vec::new();
            for x in v {
                if out.last().is_none_or(|l| x - l > 2.0) {
                    out.push(x);
                }
            }
            out
        };
        let (xs, ys) = (edges(xs), edges(ys));
        if xs.len() >= 2 && ys.len() >= 2 {
            found.push((bb, xs, ys));
        }
    }
    roots.clear();
    found.sort_by(|a, b| a.0.y0.total_cmp(&b.0.y0));
    let fills: Vec<&WordMark> = marks.iter().filter(|m| m.kind == 0).collect();
    let mut tables = Vec::new();
    for (bb, xs, ys) in found {
        let t = tables.len();
        let at = |edges: &[f32], v: f32| edges.windows(2).position(|w| v < w[1]).unwrap_or(edges.len() - 2);
        let mut any = false;
        for p in paras.iter_mut().filter(|p| p.cell.is_none() && p.picture.is_none()) {
            let (cx, cy) = ((p.rect.x0 + p.rect.x1) * 0.5, (p.rect.y0 + p.rect.y1) * 0.5);
            if cx >= bb.x0 - 1.0 && cx <= bb.x1 + 1.0 && cy >= bb.y0 - 1.0 && cy <= bb.y1 + 1.0 {
                p.cell = Some(Cell { table: t, row: at(&ys, cy), col: at(&xs, cx), first: !any });
                any = true;
            }
        }
        if !any {
            continue;
        }
        let w = (xs[xs.len() - 1] - xs[0]).max(1.0);
        let head_fill = fills
            .iter()
            .find(|f| f.rect.y0 >= ys[0] - 2.0 && f.rect.y1 <= ys[1] + 2.0 && f.rect.x0 >= xs[0] - 2.0)
            .map(|f| f.color);
        let head: Vec<&Para> = paras.iter().filter(|p| p.cell.is_some_and(|c| c.table == t && c.row == 0)).collect();
        let header = ys.len() > 2 && (head_fill.is_some() || head.iter().all(|p| p.look.bold || p.look.style == ParaStyle::Heading));
        tables.push(Table { cols: xs.windows(2).map(|x| (x[1] - x[0]) / w).collect(), rows: ys.len() - 1, header, fill: head_fill });
    }
    tables
}
