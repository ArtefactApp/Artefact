//! What the office screen shows, read from the backend: the paragraphs of a
//! Word or text file (page by page, as they arrive) and the pictures of the
//! slides of a deck. The look of a paragraph that the engine does not report
//! (heading, list, alignment, underline) is kept here as the edits are made.

use std::collections::HashMap;

use rust_glass::prelude::*;

use crate::backend::{Backend, DocId, DocInfo, Fetch, PtRect, Scale, TileKey};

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
}

/// The paragraphs of a document, loaded a page at a time.
#[derive(Default)]
pub struct Words {
    /// The paragraphs of every page loaded, in reading order.
    pub paras: Vec<Para>,
    /// Per engine page: the generation it was read at, and its paragraphs.
    pages: Vec<Option<(u64, Vec<Para>)>>,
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
            if self.pages[page].as_ref().is_some_and(|(g, _)| *g == info.generation) {
                continue;
            }
            match be.paragraphs(id, page as u32) {
                Fetch::Pending => {
                    self.loading = true;
                    break;
                }
                Fetch::Failed(_) => self.pages[page] = Some((info.generation, Vec::new())),
                Fetch::Ready(list) => {
                    // The body size of the page: a paragraph well above it is a heading.
                    let mut sizes: Vec<f32> = list.iter().map(|p| p.size).filter(|s| *s > 0.0).collect();
                    sizes.sort_by(f32::total_cmp);
                    let body = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
                    let paras = list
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
                            Para { text, look, src: (p.page, p.index), rect: p.rect }
                        })
                        .collect();
                    self.pages[page] = Some((info.generation, paras));
                }
            }
            changed = true;
        }
        if changed {
            self.paras = self.pages.iter().flatten().flat_map(|(_, p)| p.iter().cloned()).collect();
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
}

impl Pics {
    /// Uploads the tiles that came. `true` when something did.
    pub fn receive(&mut self, ctx: &mut Context, be: &mut dyn Backend, id: DocId, generation: u64) -> bool {
        let mut any = false;
        for (key, image) in be.take_tiles(id) {
            let Ok(image) = image else { continue };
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

    /// Lets the pictures go (the deck changed or the screen closed).
    pub fn clear(&mut self, ctx: &mut Context) {
        for (_, p) in self.pics.drain() {
            ctx.remove_image(p.image);
        }
    }
}
