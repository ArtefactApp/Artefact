//! Ticking, clearing ticked items into the archive, and taking a clear back
//! (the Kotlin app's `archiveCompleted` and `undoArchive`).

use crate::mock::{Stamp, TodoItem, TodoList};

/// Ticks or unticks `item`, keeping when it was done.
pub fn set_done(item: &mut TodoItem, done: bool) {
    item.done = done;
    item.completed_at = done.then(Stamp::now);
}

/// What one clear moved away, to take it back.
pub struct Cleared {
    /// The rows as they were before the clear.
    previous: Vec<TodoItem>,
    /// How many went to the front of the archive.
    pub count: usize,
}

/// Moves the ticked items to the front of the archive. `None` when nothing
/// is ticked.
pub fn clear_ticked(list: &mut TodoList) -> Option<Cleared> {
    if !list.items.iter().any(|i| i.done) {
        return None;
    }
    let previous = list.items.clone();
    let (done, open): (Vec<_>, Vec<_>) = std::mem::take(&mut list.items).into_iter().partition(|i| i.done);
    let count = done.len();
    list.items = open;
    list.archived.splice(0..0, done);
    Some(Cleared { previous, count })
}

/// Puts back what `cleared` took, each after the item it followed, keeping
/// the edits and additions made since.
pub fn undo(list: &mut TodoList, cleared: Cleared) {
    if list.archived.len() < cleared.count {
        return;
    }
    list.archived.drain(..cleared.count);
    // A row left blank only so the list had one goes again.
    if list.items.len() == 1 && list.items[0].text.is_empty() && cleared.previous.iter().all(|i| i.done) {
        list.items.clear();
    }
    let mut at = 0;
    for item in cleared.previous {
        if item.done {
            let i = at.min(list.items.len());
            list.items.insert(i, item);
            at = i + 1;
        } else if let Some(i) = list.items.iter().position(|x| !x.done && x.text == item.text) {
            at = i + 1;
        }
    }
}

/// The archive by when each was done, newest first; unknown times last.
pub fn by_time(archived: &[TodoItem]) -> Vec<&TodoItem> {
    let mut out: Vec<&TodoItem> = archived.iter().collect();
    out.sort_by_key(|i| std::cmp::Reverse(i.completed_at));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::ListId;

    fn list(items: &[(&str, bool)]) -> TodoList {
        TodoList {
            id: ListId(1),
            title: String::new(),
            items: items
                .iter()
                .map(|(t, d)| TodoItem { text: (*t).into(), done: *d, completed_at: None })
                .collect(),
            updated: Stamp::now(),
            pinned: false,
            pictures: Vec::new(),
            archived: Vec::new(),
        }
    }

    fn texts(items: &[TodoItem]) -> Vec<&str> {
        items.iter().map(|i| i.text.as_str()).collect()
    }

    #[test]
    fn clearing_archives_and_undo_keeps_later_additions() {
        let mut l = list(&[("a", true), ("b", false), ("c", true), ("d", false)]);
        let cleared = clear_ticked(&mut l).unwrap();
        assert_eq!(texts(&l.items), ["b", "d"]);
        assert_eq!(texts(&l.archived), ["a", "c"]);
        l.items.push(TodoItem { text: "e".into(), done: false, completed_at: None });
        undo(&mut l, cleared);
        assert_eq!(texts(&l.items), ["a", "b", "c", "d", "e"]);
        assert!(l.archived.is_empty());
    }

    #[test]
    fn nothing_ticked_clears_nothing() {
        let mut l = list(&[("a", false)]);
        assert!(clear_ticked(&mut l).is_none());
    }

    #[test]
    fn ticking_keeps_the_time_and_unticking_drops_it() {
        let mut l = list(&[("a", false)]);
        set_done(&mut l.items[0], true);
        assert!(l.items[0].completed_at.is_some());
        set_done(&mut l.items[0], false);
        assert!(l.items[0].completed_at.is_none());
    }
}
