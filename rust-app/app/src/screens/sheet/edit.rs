//! Doing things to the workbook, and keeping what the bars show in step with
//! it: typing into a cell, what the screen asked of the workbook (`Act`s),
//! the results of edits, the numbers of a range, Find.

use std::time::Duration;

use rust_glass::haptics::Feel;
use rust_glass::input::Key;
use rust_glass::prelude::*;

use super::data::{Book, Deliver, Fetch, Span, parse_ref};
use super::{Act, Core, Pending};
use crate::shell::Nav;

/// Find runs this long after the query or the sheet last changed.
const FIND_WAIT: f64 = 0.18;
/// The numbers of a range are read this long after it settles.
const STATS_WAIT: f64 = 0.12;
/// A search keeps this many hits.
const MAX_HITS: usize = 1000;

impl Core {
    /// Opens the formula bar for typing into the chosen cell.
    pub(super) fn start_editing(&mut self, ctx: &mut Context) {
        if self.editing || self.grid.sel.is_none() {
            return;
        }
        self.editing = true;
        self.focus = true;
        self.text_for = None;
        if let Some(s) = self.grid.sel {
            self.want_cell = Some((s.active.0, s.active.1, false));
        }
        ctx.request_repaint();
        ctx.request_relayout();
    }

    /// Ends typing. With `write` the text goes into the cell it was typed
    /// for (once the screen has read the frame), unless it did not change.
    pub(super) fn end_typing(&mut self, ctx: &mut Context, write: bool) {
        if !self.editing {
            return;
        }
        self.editing = false;
        self.focus = false;
        ctx.set_focus(None);
        if write
            && self.text != self.text_orig
            && let Some(s) = self.grid.sel
        {
            self.actions.push(Act::Commit {
                sheet: self.grid.current,
                row: s.active.0,
                col: s.active.1,
                text: self.text.clone(),
            });
        } else {
            // What the cell holds comes back from the workbook.
            self.text_for = None;
        }
    }

    /// The formula bar's text follows the chosen cell, and stays put while
    /// it is typed into.
    pub(super) fn follow_cell(&mut self, book: &mut dyn Book) {
        let Some(sel) = self.grid.sel else {
            self.text.clear();
            self.text_for = None;
            return;
        };
        let key = (self.grid.current, sel.active.0, sel.active.1, self.grid.version);
        if self.text_for == Some(key) || (self.editing && self.text_for.is_some()) {
            return;
        }
        let was_typing = self.editing;
        self.apply_fetch(book.input(key.0, key.1, key.2), key);
        if was_typing && self.text_for.is_some() {
            self.text_orig = self.text.clone();
        }
    }

    /// Edits the screen asked of the workbook have finished: a failure is said.
    pub(super) fn drain(&mut self, ctx: &mut Context, book: &mut dyn Book) {
        let mut keep = Vec::new();
        for (op, pending) in std::mem::take(&mut self.ops) {
            match book.take_done(op) {
                None => keep.push((op, pending)),
                Some(Ok(name)) => match pending {
                    Pending::File => ctx.toast(Some(Icon::Check), format!("Saved {name}")),
                    Pending::Hand(how) => match book.directory() {
                        Some(dir) => crate::host::hand_file(ctx, self.data_dir.as_deref(), &dir.join(&name), &name, how),
                        // A stand-in workbook has no file to hand on.
                        None => ctx.toast(
                            Some(if how == crate::host::Hand::Print { Icon::Info } else { Icon::Share }),
                            if how == crate::host::Hand::Print { "The print dialog opens here" } else { "The share sheet opens here" },
                        ),
                    },
                    Pending::Edit | Pending::Save => {}
                },
                Some(Err(e)) => {
                    ctx.haptic(Feel::Reject);
                    ctx.toast(Some(Icon::Warning), e);
                }
            }
        }
        self.ops = keep;
    }

    /// Does what the frame asked: writes cells, runs commands, exports, goes
    /// to places, leaves.
    pub(super) fn run(&mut self, ctx: &mut Context, nav: &mut Nav, book: &mut dyn Book) {
        for act in std::mem::take(&mut self.actions) {
            match act {
                Act::Commit { sheet, row, col, text } => {
                    let op = book.set_cell(sheet, row, col, &text);
                    self.ops.push((op, Pending::Edit));
                }
                Act::Command(c) => {
                    let area = self.grid.sel.map_or(Span::cell(0, 0), |s| s.span);
                    let op = book.command(self.grid.current, area, &c);
                    self.ops.push((op, Pending::Edit));
                }
                Act::CommandAt(area, c) => {
                    let op = book.command(self.grid.current, area, &c);
                    self.ops.push((op, Pending::Edit));
                }
                Act::Export(format) => {
                    let op = book.export(&format);
                    self.ops.push((op, Pending::File));
                }
                Act::Print => {
                    let op = book.deliver(Deliver::Print);
                    self.ops.push((op, Pending::Hand(crate::host::Hand::Print)));
                }
                Act::Share => {
                    let op = book.deliver(Deliver::Share);
                    self.ops.push((op, Pending::Hand(crate::host::Hand::Share)));
                }
                Act::Link(link) => self.go_to(ctx, &link),
                Act::Hit(i) => self.go_to_hit(ctx, i),
                Act::Back => {
                    if book.state().dirty {
                        let op = book.save();
                        self.ops.push((op, Pending::Save));
                    }
                    nav.back();
                    ctx.request_repaint();
                    ctx.request_relayout();
                }
            }
        }
    }

    /// Follows a link: a place of the workbook, or an address.
    fn go_to(&mut self, ctx: &mut Context, link: &str) {
        if let Some((sheet, row, col)) = parse_ref(link) {
            let index = match sheet {
                Some(name) => self.grid.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(&name)),
                None => Some(self.grid.current),
            };
            if let Some(i) = index {
                if i != self.grid.current {
                    self.grid.show(i);
                }
                self.want_cell = Some((row, col, true));
                ctx.haptic(Feel::Tick);
                return;
            }
        }
        if link.starts_with("http") || link.starts_with("mailto:") || link.starts_with("tel:") {
            ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(link.to_string()));
        } else {
            ctx.toast(Some(Icon::Info), "That link goes to a file Artefact can't open from here");
        }
    }

    pub(super) fn go_to_hit(&mut self, ctx: &mut Context, i: usize) {
        let Some(&(row, col)) = self.grid.hits.get(i) else { return };
        self.grid.hit = i;
        self.want_cell = Some((row, col, true));
        ctx.haptic(Feel::Tick);
    }

    /// The cell the search is on, for it to be marked.
    pub(super) fn search_hit(&self) -> Option<(u32, u32)> {
        if !self.searching {
            return None;
        }
        self.grid.hits.get(self.grid.hit).copied()
    }

    /// The numbers of a range once it has settled, and Find once the query has.
    pub(super) fn refresh(&mut self, ctx: &mut Context, book: &mut dyn Book) {
        let now = ctx.time;
        self.follow_cell(book);

        // The numbers of a range.
        match self.grid.sel {
            Some(sel) if !self.grid.single() => {
                let key = (self.grid.current, sel.span, self.grid.version);
                if self.stats_want != Some(key) {
                    self.stats_want = Some(key);
                    self.stats = None;
                    self.stats_since = Some(now);
                }
                if self.stats_for != Some(key) {
                    let since = self.stats_since.unwrap_or(now);
                    if now - since < STATS_WAIT {
                        ctx.request_repaint_after(Duration::from_secs_f64(
                            STATS_WAIT - (now - since) + 0.002,
                        ));
                    } else {
                        match book.stats(key.0, key.1) {
                            Fetch::Ready(s) => {
                                self.stats = Some(s);
                                self.stats_for = Some(key);
                            }
                            Fetch::Pending => ctx.request_repaint_after(Duration::from_millis(30)),
                            Fetch::Failed(_) => self.stats_for = Some(key),
                        }
                    }
                }
            }
            _ => {
                self.stats = None;
                self.stats_for = None;
                self.stats_want = None;
            }
        }

        // Find.
        if !self.searching {
            return;
        }
        let q = self.query.trim().to_string();
        let key = (q.clone(), self.grid.current);
        if q.is_empty() {
            self.find_key = Some(key);
            self.find_pending = false;
            self.find_done = false;
            self.grid.hits.clear();
            self.grid.hit = 0;
            return;
        }
        if self.find_key.as_ref() != Some(&key) {
            let since = *self.find_since.get_or_insert(now);
            if now - since < FIND_WAIT {
                ctx.request_repaint_after(Duration::from_secs_f64(FIND_WAIT - (now - since) + 0.002));
                return;
            }
            self.find_since = None;
            self.find_key = Some(key);
            self.find_pending = true;
            self.find_done = false;
            self.find_reset = true;
        } else if self.find_done && self.find_version != Some(self.grid.version) {
            // An edit: the same search again, keeping the place.
            self.find_pending = true;
        }
        self.find_version = Some(self.grid.version);
        if self.find_pending {
            match book.find(self.grid.current, &q, MAX_HITS) {
                Fetch::Ready(hits) => {
                    self.grid.hits = hits;
                    self.find_pending = false;
                    self.find_done = true;
                    if self.find_reset {
                        self.find_reset = false;
                        self.grid.hit = 0;
                        if !self.grid.hits.is_empty() {
                            self.go_to_hit(ctx, 0);
                        }
                    } else {
                        self.grid.hit = self.grid.hit.min(self.grid.hits.len().saturating_sub(1));
                    }
                }
                Fetch::Pending => ctx.request_repaint_after(Duration::from_millis(30)),
                Fetch::Failed(_) => {
                    self.grid.hits.clear();
                    self.find_pending = false;
                    self.find_done = true;
                }
            }
        }
    }

    /// Typing ends when the keyboard goes away, and with Escape.
    pub(super) fn keyboard(&mut self, ctx: &mut Context) {
        if !self.editing {
            self.keyboard_up = false;
            self.keyboard_gone = None;
            return;
        }
        if ctx.input.take_key(Key::Escape) {
            self.end_typing(ctx, false);
            return;
        }
        if ctx.keyboard_height > 1.0 {
            self.keyboard_up = true;
            self.keyboard_gone = None;
        } else if self.keyboard_up {
            // A grace, so moving between cells does not end it.
            let since = *self.keyboard_gone.get_or_insert(ctx.time);
            if ctx.time - since > 0.35 {
                self.end_typing(ctx, true);
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }
}
