//! The open tabs: every document the viewers show (PDF, Word, slides, text
//! and Markdown, spreadsheets) and pictures, each where it was left. Two
//! groups, as Safari's and Chrome's: the ordinary tabs, kept between starts
//! by the store, and Incognito tabs, which live only in memory and leave no
//! trace (no Recents, no remembered page, nothing on disk) and are gone when
//! the app closes.
//!
//! The tab overview (`screens::tabs`) shows and changes them; the document
//! screens report where they are (`set_place`) and ask where to start
//! (`place_of`).

use serde::{Deserialize, Serialize};

use crate::mock::{Data, DocId, DocKind, PhotoId};
use crate::shell::Route;

/// What a tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Doc(DocId),
    Photo(PhotoId),
}

impl Target {
    /// The tab of a route, if the route shows a document or a picture.
    pub fn of(route: Route) -> Option<Target> {
        match route {
            Route::Viewer(d) | Route::Office(d) | Route::Sheet(d) => Some(Target::Doc(d)),
            Route::PhotoPreview(p) => Some(Target::Photo(p)),
            _ => None,
        }
    }

    /// The screen that shows it in full.
    pub fn route(self, data: &Data) -> Route {
        match self {
            Target::Doc(d) => data.doc(d).map_or(Route::Viewer(d), |doc| crate::launch::full_route(doc.kind, d)),
            Target::Photo(p) => Route::PhotoPreview(p),
        }
    }
}

/// Where a tab was left. Each screen uses what it needs: the PDF viewer the
/// page and the point at the top of the screen in it, Word and text the
/// scroll offset, slides the slide, a spreadsheet its sheet and pan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub page: u32,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
}

impl Place {
    pub fn page(page: usize) -> Place {
        Place { page: page as u32, x: 0.0, y: 0.0 }
    }
}

/// One tab.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    pub id: u32,
    pub target: Target,
    #[serde(default)]
    pub place: Place,
    /// Pinned: a compact row above the grid, before every unpinned tab.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

/// The two groups.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Group {
    #[default]
    Normal,
    Incognito,
}

/// What the store keeps: the ordinary tabs and the one in front. Incognito
/// tabs are never in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub tabs: Vec<Tab>,
    pub current: Option<u32>,
    #[serde(default)]
    pub next: u32,
}

/// The open tabs of both groups.
#[derive(Clone, Debug, Default)]
pub struct TabSet {
    normal: Vec<Tab>,
    incognito: Vec<Tab>,
    /// The tab in front (the one its screen shows), in either group.
    current: Option<u32>,
    /// The tab each group last had in front.
    last: [Option<u32>; 2],
    next: u32,
}

fn slot(g: Group) -> usize {
    match g {
        Group::Normal => 0,
        Group::Incognito => 1,
    }
}

impl TabSet {
    pub fn tabs(&self, group: Group) -> &[Tab] {
        match group {
            Group::Normal => &self.normal,
            Group::Incognito => &self.incognito,
        }
    }

    fn list(&mut self, group: Group) -> &mut Vec<Tab> {
        match group {
            Group::Normal => &mut self.normal,
            Group::Incognito => &mut self.incognito,
        }
    }

    pub fn len(&self, group: Group) -> usize {
        self.tabs(group).len()
    }

    pub fn is_empty(&self) -> bool {
        self.normal.is_empty() && self.incognito.is_empty()
    }

    /// The tab `id`, and its group.
    pub fn get(&self, id: u32) -> Option<(Tab, Group)> {
        if let Some(t) = self.normal.iter().find(|t| t.id == id) {
            return Some((*t, Group::Normal));
        }
        self.incognito.iter().find(|t| t.id == id).map(|t| (*t, Group::Incognito))
    }

    /// The tab in front.
    pub fn current(&self) -> Option<(Tab, Group)> {
        self.get(self.current?)
    }

    pub fn current_id(&self) -> Option<u32> {
        self.current.filter(|id| self.get(*id).is_some())
    }

    /// The tab `group` last had in front, if it is still open.
    pub fn last_of(&self, group: Group) -> Option<u32> {
        self.last[slot(group)].filter(|id| self.tabs(group).iter().any(|t| t.id == *id))
    }

    /// The tab in front is an Incognito one: what is open leaves no trace.
    pub fn incognito_now(&self) -> bool {
        self.current().is_some_and(|(_, g)| g == Group::Incognito)
    }

    /// Whether `target` is open in front as an Incognito tab.
    pub fn is_incognito(&self, target: Target) -> bool {
        self.current().is_some_and(|(t, g)| g == Group::Incognito && t.target == target)
    }

    /// Brings `id` to the front.
    pub fn select(&mut self, id: u32) {
        if let Some((_, g)) = self.get(id) {
            self.current = Some(id);
            self.last[slot(g)] = Some(id);
        }
    }

    /// Opens `target` in `group`: the tab it already has there comes to the
    /// front, else a new one is added at the end. Returns its id.
    pub fn open(&mut self, target: Target, group: Group) -> u32 {
        if let Some(t) = self.tabs(group).iter().find(|t| t.target == target) {
            let id = t.id;
            self.select(id);
            return id;
        }
        self.open_new(target, group, Place::default())
    }

    /// A new tab at the end of `group`, in front.
    pub fn open_new(&mut self, target: Target, group: Group, place: Place) -> u32 {
        self.next = self.next.max(self.max_id()) + 1;
        let id = self.next;
        self.list(group).push(Tab { id, target, place, pinned: false });
        self.select(id);
        id
    }

    fn max_id(&self) -> u32 {
        self.normal.iter().chain(&self.incognito).map(|t| t.id).max().unwrap_or(0)
    }

    /// The screen on top shows `target`: it becomes the tab in front. The
    /// tab in front already showing it stays; else an ordinary tab is opened
    /// (a document opened from Files, Home or a link is an ordinary tab).
    pub fn track(&mut self, target: Target) {
        if self.current().is_some_and(|(t, _)| t.target == target) {
            return;
        }
        self.open(target, Group::Normal);
    }

    /// Closes `id`. The tab in front, closed, gives the front to its
    /// neighbour in the same group (none when it was the last).
    pub fn close(&mut self, id: u32) {
        let Some((_, g)) = self.get(id) else { return };
        let list = self.list(g);
        let Some(i) = list.iter().position(|t| t.id == id) else { return };
        list.remove(i);
        let next = list.get(i).or_else(|| i.checked_sub(1).and_then(|j| list.get(j))).map(|t| t.id);
        if self.current == Some(id) {
            self.current = next;
        }
        if self.last[slot(g)] == Some(id) {
            self.last[slot(g)] = next;
        }
    }

    /// How many tabs of `group` are pinned (they come first).
    pub fn pinned_len(&self, group: Group) -> usize {
        self.tabs(group).iter().take_while(|t| t.pinned).count()
    }

    /// Moves `id` to `index` of its own part of its group (the pinned tabs,
    /// or the others), keeping the pinned ones first.
    pub fn move_to(&mut self, id: u32, index: usize) {
        let Some((tab, g)) = self.get(id) else { return };
        let pinned = self.pinned_len(g);
        let list = self.list(g);
        let Some(from) = list.iter().position(|t| t.id == id) else { return };
        let (lo, hi) = if tab.pinned { (0, pinned - 1) } else { (pinned, list.len() - 1) };
        let to = (lo + index).min(hi);
        let t = list.remove(from);
        list.insert(to, t);
    }

    /// Pins or unpins `id`: a pinned tab goes to the end of the pinned ones,
    /// an unpinned one to the start of the others.
    pub fn set_pinned(&mut self, id: u32, pinned: bool) {
        let Some((tab, g)) = self.get(id) else { return };
        if tab.pinned == pinned {
            return;
        }
        let count = self.pinned_len(g);
        let list = self.list(g);
        let Some(from) = list.iter().position(|t| t.id == id) else { return };
        let mut t = list.remove(from);
        t.pinned = pinned;
        let to = if pinned { count } else { count - 1 };
        list.insert(to.min(list.len()), t);
    }

    /// Moves `id` to the other group, at its end, unpinned. The tab in front
    /// stays the tab in front.
    pub fn move_to_group(&mut self, id: u32, to: Group) {
        let Some((mut tab, g)) = self.get(id) else { return };
        if g == to {
            return;
        }
        let was_current = self.current == Some(id);
        let was_last = self.last[slot(g)] == Some(id);
        let list = self.list(g);
        let Some(i) = list.iter().position(|t| t.id == id) else { return };
        list.remove(i);
        let next = list.get(i).or_else(|| i.checked_sub(1).and_then(|j| list.get(j))).map(|t| t.id);
        if was_last {
            self.last[slot(g)] = next;
        }
        tab.pinned = false;
        // Incognito keeps no place.
        if to == Group::Incognito {
            tab.place = Place::default();
        }
        self.list(to).push(tab);
        if was_current {
            self.select(id);
        }
    }

    /// Closes every tab of `group`.
    pub fn close_all(&mut self, group: Group) {
        let ids: Vec<u32> = self.tabs(group).iter().map(|t| t.id).collect();
        for id in ids {
            self.close(id);
        }
    }

    /// The screen showing the tab in front reports where it is.
    pub fn set_place(&mut self, target: Target, place: Place) {
        let Some(id) = self.current else { return };
        for t in self.normal.iter_mut().chain(self.incognito.iter_mut()) {
            if t.id == id && t.target == target {
                t.place = place;
            }
        }
    }

    /// Where the tab in front showing `target` was left.
    pub fn place_of(&self, target: Target) -> Option<Place> {
        self.current().filter(|(t, _)| t.target == target).map(|(t, _)| t.place)
    }

    /// Drops tabs whose document or picture is gone.
    pub fn prune(&mut self, exists: impl Fn(Target) -> bool) {
        let gone: Vec<u32> =
            self.normal.iter().chain(&self.incognito).filter(|t| !exists(t.target)).map(|t| t.id).collect();
        for id in gone {
            self.close(id);
        }
    }

    /// The app closes: the Incognito tabs go, with their places.
    pub fn forget_incognito(&mut self) {
        if self.incognito_now() {
            self.current = self.last_of(Group::Normal);
        }
        self.incognito.clear();
        self.last[1] = None;
    }

    /// What the store keeps: the ordinary tabs only.
    pub fn saved(&self) -> Saved {
        let current = self.current.filter(|id| self.normal.iter().any(|t| t.id == *id)).or(self.last[0]);
        Saved { tabs: self.normal.clone(), current, next: self.next }
    }

    /// Takes back what was kept (the Incognito tabs of this run stay).
    pub fn restore(&mut self, saved: Saved) {
        self.normal = saved.tabs;
        self.next = self.next.max(saved.next).max(self.max_id());
        self.last[0] = saved.current.filter(|id| self.normal.iter().any(|t| t.id == *id));
        if !self.incognito_now() {
            self.current = self.last[0];
        }
    }
}

/// The name a tab is shown with: the file's name without its extension, or
/// the picture's.
pub fn title(data: &Data, target: Target) -> String {
    match target {
        Target::Doc(d) => data.doc(d).map(|d| d.title()).unwrap_or_else(|| "Document".into()),
        Target::Photo(p) => crate::screens::photo_preview::name_of(data, p),
    }
}

/// The kind of a tab's document, `None` for a picture.
pub fn kind(data: &Data, target: Target) -> Option<DocKind> {
    match target {
        Target::Doc(d) => data.doc(d).map(|d| d.kind),
        Target::Photo(_) => None,
    }
}

/// Whether what a tab shows still exists.
pub fn exists(data: &Data, target: Target) -> bool {
    match target {
        Target::Doc(d) => data.doc(d).is_some(),
        Target::Photo(p) => data.photo(p).is_some(),
    }
}

/// Opens `target` as a tab of `group` and returns its route. An ordinary tab
/// joins Recents, as any opened document does; an Incognito one does not.
pub fn open_in(data: &mut Data, target: Target, group: Group) -> Route {
    data.tabs.open(target, group);
    if group == Group::Normal
        && let Target::Doc(d) = target
    {
        data.touch_recent(d);
    }
    target.route(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(n: u32) -> Target {
        Target::Doc(DocId(n))
    }

    #[test]
    fn opening_again_selects_the_same_tab() {
        let mut t = TabSet::default();
        let a = t.open(doc(1), Group::Normal);
        let b = t.open(doc(2), Group::Normal);
        assert_ne!(a, b);
        assert_eq!(t.open(doc(1), Group::Normal), a);
        assert_eq!(t.current_id(), Some(a));
        assert_eq!(t.len(Group::Normal), 2);
        // The same document in Incognito is a tab of its own.
        let c = t.open(doc(1), Group::Incognito);
        assert_ne!(c, a);
        assert!(t.incognito_now());
    }

    #[test]
    fn closing_the_front_tab_gives_the_front_to_a_neighbour() {
        let mut t = TabSet::default();
        let a = t.open(doc(1), Group::Normal);
        let b = t.open(doc(2), Group::Normal);
        let c = t.open(doc(3), Group::Normal);
        t.select(b);
        t.close(b);
        assert_eq!(t.current_id(), Some(c));
        t.close(c);
        assert_eq!(t.current_id(), Some(a));
        t.close(a);
        assert_eq!(t.current_id(), None);
        assert!(t.is_empty());
    }

    #[test]
    fn places_follow_the_front_tab() {
        let mut t = TabSet::default();
        t.open(doc(1), Group::Normal);
        t.set_place(doc(1), Place { page: 7, x: 0.0, y: 120.0 });
        t.set_place(doc(2), Place::page(3)); // not in front: ignored
        assert_eq!(t.place_of(doc(1)).map(|p| p.page), Some(7));
        assert_eq!(t.place_of(doc(2)), None);
    }

    #[test]
    fn saved_tabs_come_back_in_order_on_their_pages() {
        let mut t = TabSet::default();
        t.open(doc(1), Group::Normal);
        t.set_place(doc(1), Place::page(4));
        let b = t.open(doc(2), Group::Normal);
        t.set_place(doc(2), Place { page: 9, x: 0.0, y: 33.0 });
        t.open(Target::Photo(PhotoId(5)), Group::Normal);
        t.select(b);
        let json = serde_json::to_string(&t.saved()).unwrap();
        let back: Saved = serde_json::from_str(&json).unwrap();
        let mut u = TabSet::default();
        u.restore(back);
        let tabs = u.tabs(Group::Normal);
        assert_eq!(tabs.len(), 3);
        assert_eq!(tabs[0].place.page, 4);
        assert_eq!(tabs[1].place, Place { page: 9, x: 0.0, y: 33.0 });
        assert_eq!(tabs[2].target, Target::Photo(PhotoId(5)));
        assert_eq!(u.current_id(), Some(b));
        assert_eq!(u.place_of(doc(2)).map(|p| p.page), Some(9));
        // New ids never take an old one.
        let n = u.open(doc(8), Group::Normal);
        assert!(tabs_ids(&u).iter().filter(|i| **i == n).count() == 1);
    }

    fn tabs_ids(t: &TabSet) -> Vec<u32> {
        t.tabs(Group::Normal).iter().map(|t| t.id).collect()
    }

    #[test]
    fn incognito_tabs_are_never_saved_and_go_when_the_app_closes() {
        let mut t = TabSet::default();
        let a = t.open(doc(1), Group::Normal);
        t.open(doc(2), Group::Incognito);
        t.set_place(doc(2), Place::page(12));
        let saved = t.saved();
        assert_eq!(saved.tabs.len(), 1);
        assert_eq!(saved.current, Some(a));
        let json = serde_json::to_string(&saved).unwrap();
        assert!(!json.contains("\"page\":12"));
        t.forget_incognito();
        assert_eq!(t.len(Group::Incognito), 0);
        assert_eq!(t.current_id(), Some(a));
    }

    #[test]
    fn tracking_a_screen_opens_an_ordinary_tab_once() {
        let mut t = TabSet::default();
        t.track(doc(1));
        t.track(doc(1));
        assert_eq!(t.len(Group::Normal), 1);
        // An Incognito tab in front stays in front while its screen shows.
        t.open(doc(2), Group::Incognito);
        t.track(doc(2));
        assert_eq!(t.len(Group::Normal), 1);
        assert!(t.incognito_now());
    }

    #[test]
    fn prune_drops_tabs_of_files_that_are_gone() {
        let mut t = TabSet::default();
        t.open(doc(1), Group::Normal);
        t.open(doc(2), Group::Normal);
        t.prune(|x| x != doc(2));
        assert_eq!(t.len(Group::Normal), 1);
        assert_eq!(t.current_id(), t.tabs(Group::Normal).first().map(|t| t.id));
    }

    #[test]
    fn pinned_tabs_stay_first_and_keep_their_pin_between_starts() {
        let mut t = TabSet::default();
        let a = t.open(doc(1), Group::Normal);
        let b = t.open(doc(2), Group::Normal);
        let c = t.open(doc(3), Group::Normal);
        t.set_pinned(c, true);
        t.set_pinned(b, true);
        assert_eq!(tabs_ids(&t), vec![c, b, a]);
        assert_eq!(t.pinned_len(Group::Normal), 2);
        // Moves stay inside their own part.
        t.move_to(a, 0);
        assert_eq!(tabs_ids(&t), vec![c, b, a]);
        t.move_to(b, 0);
        assert_eq!(tabs_ids(&t), vec![b, c, a]);
        t.set_pinned(b, false);
        assert_eq!(tabs_ids(&t), vec![c, b, a]);
        assert_eq!(t.pinned_len(Group::Normal), 1);
        let json = serde_json::to_string(&t.saved()).unwrap();
        let mut u = TabSet::default();
        u.restore(serde_json::from_str(&json).unwrap());
        assert!(u.tabs(Group::Normal)[0].pinned && !u.tabs(Group::Normal)[1].pinned);
        // Older files, without the flag, read as unpinned.
        let old: Tab = serde_json::from_str(r#"{"id":4,"target":{"Doc":9}}"#).unwrap();
        assert!(!old.pinned);
    }

    #[test]
    fn reordering_moves_a_tab_among_the_others() {
        let mut t = TabSet::default();
        let a = t.open(doc(1), Group::Normal);
        let b = t.open(doc(2), Group::Normal);
        let c = t.open(doc(3), Group::Normal);
        t.move_to(a, 2);
        assert_eq!(tabs_ids(&t), vec![b, c, a]);
        t.move_to(c, 0);
        assert_eq!(tabs_ids(&t), vec![c, b, a]);
    }

    #[test]
    fn a_tab_moved_to_incognito_leaves_the_saved_tabs() {
        let mut t = TabSet::default();
        let a = t.open(doc(1), Group::Normal);
        let b = t.open(doc(2), Group::Normal);
        t.set_place(doc(2), Place::page(6));
        t.set_pinned(b, true);
        t.move_to_group(b, Group::Incognito);
        assert_eq!(t.len(Group::Normal), 1);
        let moved = t.tabs(Group::Incognito)[0];
        assert!(!moved.pinned && moved.place == Place::default());
        assert!(t.incognito_now());
        assert_eq!(t.saved().tabs.len(), 1);
        assert_eq!(t.saved().current, Some(a));
        t.move_to_group(b, Group::Normal);
        assert_eq!(tabs_ids(&t), vec![a, b]);
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("artefact-tabs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_store_keeps_ordinary_tabs_and_never_incognito_ones() {
        let dir = temp_dir("store");
        let mut data = Data::new();
        let docs: Vec<DocId> = data.documents.iter().take(3).map(|d| d.id).collect();
        open_in(&mut data, Target::Doc(docs[0]), Group::Normal);
        data.tabs.set_place(Target::Doc(docs[0]), Place::page(5));
        open_in(&mut data, Target::Doc(docs[1]), Group::Normal);
        open_in(&mut data, Target::Doc(docs[2]), Group::Incognito);
        data.tabs.set_place(Target::Doc(docs[2]), Place::page(11));
        let mut store = crate::store::Store::new(&dir);
        store.flush(&data);
        let text = std::fs::read_to_string(dir.join("artefact-data.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let saved = &v["tabs"]["tabs"];
        assert_eq!(saved.as_array().map(|a| a.len()), Some(2));
        assert!(!saved.to_string().contains(&format!("{{\"Doc\":{}}}", docs[2].0)));
        assert!(!text.contains("\"page\":11"));

        // The next start: the two ordinary tabs, the first on its page.
        let mut again = Data::new();
        crate::store::Store::new(&dir).load(&mut again);
        let tabs = again.tabs.tabs(Group::Normal);
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs[0].target, Target::Doc(docs[0]));
        assert_eq!(tabs[0].place.page, 5);
        assert_eq!(again.tabs.len(Group::Incognito), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_incognito_tab_does_not_join_recents() {
        let mut data = Data::new();
        let d = data.documents.iter().find(|d| !d.starred && !data.recents.contains(&d.id)).map(|d| d.id).unwrap();
        let before = data.recents.clone();
        let route = open_in(&mut data, Target::Doc(d), Group::Incognito);
        assert_eq!(Target::of(route), Some(Target::Doc(d)));
        assert_eq!(data.recents, before);
        assert!(data.tabs.is_incognito(Target::Doc(d)));
        // The widgets read the recents: nothing of it reaches them.
        assert!(!crate::widgets::export(&data, false).contains(&data.doc(d).unwrap().name));
        // An ordinary tab does.
        open_in(&mut data, Target::Doc(d), Group::Normal);
        assert_eq!(data.recents.first(), Some(&d));
    }
}
