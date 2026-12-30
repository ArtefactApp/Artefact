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

/// Handle commands after the controls have had a chance to consume editor keys.
pub(super) fn editing(
    state: &mut State,
    ctx: &mut Context,
    data: &mut Data,
    info: &super::DocInfo,
    actions: &mut Vec<super::Action>,
) {
    use super::{Action, MenuAction};
    if state.edit.is_typing() || ctx.ime_area.is_some() {
        return;
    }
    let tools = state.edit.is_on() || state.annot.as_ref().is_some_and(|a| a.owns_bars());
    for (key, m) in ctx.input.keys.clone() {
        if m.alt {
            continue;
        }
        match (key, m.ctrl || m.command, m.shift) {
            (Key::Char('z'), true, false) => actions.push(Action::Undo),
            (Key::Char('y'), true, false) | (Key::Char('z'), true, true) => actions.push(Action::Redo),
            (Key::Delete, false, false) => {
                if state.edit.is_on() && info.read_only.is_none() {
                    state.edit.delete_selected(ctx);
                } else if let Some(a) = &mut state.annot {
                    a.delete_selected();
                }
            }
            _ if tools => continue,
            (Key::Char('c'), true, false) => state.select.copy_selection(),
            (Key::Char('a'), true, false) => state.select.select_page(state.page()),
            (Key::Escape, false, false) if state.select.is_active() => state.select.clear(),
            (Key::Char('f'), true, false) => {
                state.set_bars(true);
                actions.push(Action::Find);
            }
            (Key::Char('o'), true, false) => actions.push(Action::Open),
            (Key::Char('s'), true, shift) if shift || info.read_only.is_some() => {
                actions.push(Action::Menu(MenuAction::SaveCopy))
            }
            (Key::Char('s'), true, false) if state.saving.is_none() => {
                state.saving = Some(data.backend.save(info.id));
            }
            (Key::Space, false, shift) => state.canvas.turn_page(if shift { -1 } else { 1 }),
            _ => continue,
        }
        ctx.input.take_key(key);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod editing_tests {
    use super::*;
    use crate::backend::Fetch;
    use crate::screens::viewer::Action;

    #[test]
    fn keyboard_shortcuts_respect_text_focus_and_modifiers() {
        let mut state = State::default();
        let mut data = Data::new();
        assert!(data.prefs.shortcuts);
        let Fetch::Ready(info) = data.backend.info(DocId(1)) else { panic!("mock PDF") };
        let mut ctx = Context::new();
        let mut actions = Vec::new();
        let ctrl = Modifiers { ctrl: true, ..Default::default() };
        ctx.input.keys.push((Key::Char('z'), ctrl));
        ctx.ime_area = Some(Rect::NOTHING);
        editing(&mut state, &mut ctx, &mut data, &info, &mut actions);
        assert!(actions.is_empty());
        ctx.ime_area = None;
        ctx.input.keys.push((Key::Char('z'), Modifiers { shift: true, ..ctrl }));
        ctx.input.keys.push((Key::Char('f'), ctrl));
        ctx.input.keys.push((Key::Char('o'), ctrl));
        ctx.input.keys.push((Key::Char('s'), Modifiers { shift: true, ..ctrl }));
        editing(&mut state, &mut ctx, &mut data, &info, &mut actions);
        assert!(matches!(
            actions.as_slice(),
            [Action::Undo, Action::Redo, Action::Find, Action::Open, Action::Menu(_)]
        ));
    }
}
