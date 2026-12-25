//! Keyboard shortcuts of the viewer (Kotlin `AppViewModel.viewerKey`): Ctrl
//! +/- zoom, Ctrl P print, N or Page Down and P or Page Up turn pages, the
//! arrows scroll.

use rust_glass::input::{Key, Modifiers};
use rust_glass::prelude::*;

use super::State;
use crate::mock::{Data, DocId};

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Zoom(i32),
    Print,
    Page(i32),
    /// Scroll by a share of the view.
    Scroll(f32, f32),
}

/// The command of a key, if it is one.
pub fn command(key: Key, m: Modifiers) -> Option<Command> {
    let ctrl = m.ctrl || m.command;
    if m.alt {
        return None;
    }
    Some(match key {
        Key::Char('p') if ctrl => Command::Print,
        Key::Char('=' | '+') if ctrl => Command::Zoom(1),
        Key::Char('-' | '_') if ctrl => Command::Zoom(-1),
        _ if ctrl => return None,
        Key::Char('n') | Key::PageDown => Command::Page(1),
        Key::Char('p') | Key::PageUp => Command::Page(-1),
        Key::Down => Command::Scroll(0.0, 0.1),
        Key::Up => Command::Scroll(0.0, -0.1),
        Key::Right => Command::Scroll(0.1, 0.0),
        Key::Left => Command::Scroll(-0.1, 0.0),
        _ => return None,
    })
}

/// Runs this frame's shortcuts. Call after everything that takes keys.
pub(super) fn handle(state: &mut State, ctx: &mut Context, data: &mut Data, doc: DocId) {
    let keys: Vec<_> = ctx.input.keys.clone();
    for (key, mods) in keys {
        let Some(c) = command(key, mods) else { continue };
        ctx.input.take_key(key);
        match c {
            Command::Zoom(d) => state.canvas.zoom_step(ctx, d),
            Command::Print => crate::host::hand_doc(ctx, data, doc, crate::host::Hand::Print),
            Command::Page(d) => state.canvas.turn_page(d),
            Command::Scroll(x, y) => state.canvas.scroll_by(vec2(x, y)),
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kotlin_shortcuts() {
        let none = Modifiers::default();
        let ctrl = Modifiers { ctrl: true, ..none };
        assert_eq!(command(Key::Char('='), ctrl), Some(Command::Zoom(1)));
        assert_eq!(command(Key::Char('-'), ctrl), Some(Command::Zoom(-1)));
        assert_eq!(command(Key::Char('p'), ctrl), Some(Command::Print));
        assert_eq!(command(Key::Char('p'), none), Some(Command::Page(-1)));
        assert_eq!(command(Key::PageDown, none), Some(Command::Page(1)));
        assert_eq!(command(Key::Char('n'), ctrl), None);
        assert_eq!(command(Key::Char('x'), none), None);
    }
}
