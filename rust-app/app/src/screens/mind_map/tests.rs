//! The mind map's data work and layouts, without a window.

use super::layout::Layout;
use super::model::{self, Direction, MapLayout, Work};
use crate::mock::{Data, MindMap};
use crate::shell::Route;
use crate::soft::Soft;

/// Launch plan: centre, Marketing (left), Design, Engineering (right), Hire under Engineering.
fn sample() -> MindMap {
    Data::new().maps.remove(0)
}

#[test]
fn every_layout_places_every_idea_without_overlap() {
    let mut s = Soft::open(Route::Home);
    let map = sample();
    for l in MapLayout::ALL {
        let mut work = Work::default();
        work.sync(&map);
        work.layout = l;
        let lay = Layout::new(&mut s.ctx, &map, &work);
        assert_eq!(lay.order.len(), map.nodes.len(), "{l:?}");
        for a in 0..lay.nodes.len() {
            for b in a + 1..lay.nodes.len() {
                let (ra, rb) = (lay.nodes[a].rect, lay.nodes[b].rect);
                assert!(!ra.shrink(1.0).intersects(&rb.shrink(1.0)), "{l:?}: {a} and {b} overlap: {ra:?} {rb:?}");
            }
        }
        assert!(lay.bounds.is_positive());
    }
}

#[test]
fn org_hangs_ideas_under_the_centre_and_tree_steps_them_in() {
    let mut s = Soft::open(Route::Home);
    let map = sample();
    let mut work = Work::default();
    work.sync(&map);
    work.layout = MapLayout::Org;
    let lay = Layout::new(&mut s.ctx, &map, &work);
    for i in 1..map.nodes.len() {
        let p = map.nodes[i].parent.unwrap();
        assert!(lay.nodes[i].rect.min.y > lay.nodes[p].rect.max.y, "org: {i} under {p}");
    }
    work.layout = MapLayout::Tree;
    let lay = Layout::new(&mut s.ctx, &map, &work);
    for i in 1..map.nodes.len() {
        let p = map.nodes[i].parent.unwrap();
        assert!(lay.nodes[i].rect.min.x > lay.nodes[p].rect.min.x, "tree: {i} stepped in from {p}");
        assert!(lay.nodes[i].rect.min.y > lay.nodes[p].rect.min.y);
    }
    work.layout = MapLayout::Logic;
    let lay = Layout::new(&mut s.ctx, &map, &work);
    for i in 1..map.nodes.len() {
        assert!(lay.nodes[i].rect.min.x > lay.nodes[0].rect.max.x, "logic: {i} right of the centre");
    }
}

#[test]
fn right_to_left_mirrors_the_map() {
    let mut s = Soft::open(Route::Home);
    let map = sample();
    let mut work = Work::default();
    work.sync(&map);
    work.layout = MapLayout::Logic;
    let ltr = Layout::new(&mut s.ctx, &map, &work);
    work.direction = Direction::Rtl;
    let rtl = Layout::new(&mut s.ctx, &map, &work);
    assert!(rtl.rtl && !ltr.rtl);
    for i in 0..map.nodes.len() {
        let (a, b) = (ltr.nodes[i].rect, rtl.nodes[i].rect);
        assert!((a.center().x + b.center().x).abs() < 0.5, "{i}: {a:?} {b:?}");
        assert!((a.center().y - b.center().y).abs() < 0.5);
    }
    // Auto reads the words: Hebrew at the centre turns it.
    let mut hebrew = map.clone();
    hebrew.nodes[0].text = "\u{05E9}\u{05DC}\u{05D5}\u{05DD}".into();
    assert!(model::reads_rtl(&hebrew, Direction::Auto));
    assert!(!model::reads_rtl(&map, Direction::Auto));
    assert!(!model::reads_rtl(&hebrew, Direction::Ltr));
}

#[test]
fn a_style_changes_the_box_and_is_kept_with_the_map() {
    let mut s = Soft::open(Route::Home);
    let mut map = sample();
    let mut work = Work::default();
    work.sync(&map);
    let plain = Layout::new(&mut s.ctx, &map, &work).nodes[2].rect;
    model::set_style(&mut map, &mut work, 2, |e| {
        e.size = model::size_step(e.size, true).unwrap();
        e.underline = true;
    });
    let big = Layout::new(&mut s.ctx, &map, &work);
    assert!(big.nodes[2].rect.height() > plain.height());
    assert!(!big.nodes[2].lines.is_empty(), "an underline needs the lines");
    work.store(&mut map);
    assert_eq!(map.look.ideas.len(), map.nodes.len());
    assert!(map.look.ideas[2].underline);
    // A new visit reads it back.
    let mut again = Work::default();
    again.sync(&map);
    assert!(again.extras[2].underline);
    assert_eq!(model::size_step(1.85, true), None);
    assert_eq!(model::size_step(1.0, false), Some(0.8));
}

#[test]
fn layout_and_direction_are_kept_and_undone() {
    let mut map = sample();
    let mut work = Work::default();
    work.sync(&map);
    work.keep(&map);
    model::set_layout(&mut map, &mut work, MapLayout::Radial);
    work.keep(&map);
    model::set_direction(&mut map, &mut work, Direction::Rtl);
    work.store(&mut map);
    assert_eq!((map.look.layout.as_str(), map.look.dir.as_str()), ("radial", "rtl"));
    assert!(work.undo(&mut map));
    assert_eq!(work.direction, Direction::Auto);
    assert!(work.undo(&mut map));
    assert_eq!(work.layout, MapLayout::Balanced);
    work.store(&mut map);
    assert!(map.look.layout.is_empty() && map.look.dir.is_empty());
}

#[test]
fn outline_rows_indent_and_outdent() {
    let mut map = sample();
    let mut work = Work::default();
    work.sync(&map);
    let rows = model::outline_rows(&map.nodes);
    let order: Vec<&str> = rows.iter().map(|r| map.nodes[r.node].text.as_str()).collect();
    assert_eq!(order, ["Launch plan", "Marketing", "Design", "Engineering", "Hire"]);
    assert_eq!(rows[4].depth, 2);
    // Design goes under Marketing, the idea before it.
    let design = 2;
    model::indent(&mut map, &mut work, design).unwrap();
    let d = map.nodes.iter().position(|n| n.text == "Design").unwrap();
    let m = map.nodes.iter().position(|n| n.text == "Marketing").unwrap();
    assert_eq!(map.nodes[d].parent, Some(m));
    assert_eq!(map.nodes[d].color, map.nodes[m].color);
    // The first of its parent's cannot be indented.
    assert!(model::indent(&mut map, &mut work, m).is_none() || map.nodes[m].parent == Some(0));
    // And out again, after Marketing.
    let d = map.nodes.iter().position(|n| n.text == "Design").unwrap();
    model::outdent(&mut map, &mut work, d).unwrap();
    let rows = model::outline_rows(&map.nodes);
    let order: Vec<&str> = rows.iter().map(|r| map.nodes[r.node].text.as_str()).collect();
    assert_eq!(order, ["Launch plan", "Marketing", "Design", "Engineering", "Hire"]);
    let d = map.nodes.iter().position(|n| n.text == "Design").unwrap();
    assert_eq!(map.nodes[d].parent, Some(0));
    // A first idea cannot go out past the centre.
    assert!(model::outdent(&mut map, &mut work, d).is_none());
    // A new line after the centre is its first idea.
    let (new, _) = model::outline_new(&mut map, &mut work, 0).unwrap();
    assert_eq!(map.nodes[new].parent, Some(0));
    assert_eq!(model::outline_rows(&map.nodes)[1].node, new);
    assert_eq!(work.extras.len(), map.nodes.len());
}

#[test]
fn search_finds_folded_ideas_and_opens_their_branch() {
    let mut map = sample();
    let mut work = Work::default();
    work.sync(&map);
    let eng = map.nodes.iter().position(|n| n.text == "Engineering").unwrap();
    model::toggle_fold(&mut map, &mut work, eng);
    let found = model::matches(&map.nodes, "  hIRe ");
    assert_eq!(found.len(), 1);
    assert_eq!(model::matches(&map.nodes, "n").len(), 4);
    assert!(model::matches(&map.nodes, " ").is_empty());
    assert!(model::unfold_to(&map, &mut work, found[0]));
    assert!(!work.extras[eng].collapsed);
    assert!(!model::unfold_to(&map, &mut work, found[0]));
}

#[test]
fn opml_is_well_formed_and_escaped() {
    let mut map = sample();
    map.nodes[1].text = "R&D <\"x\">".into();
    let o = model::opml(&map);
    assert!(o.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">"));
    assert!(o.contains("<head><title>Launch plan</title></head>"));
    assert!(o.contains("<outline text=\"R&amp;D &lt;&quot;x&quot;&gt;\"/>"));
    assert!(o.contains("      <outline text=\"Engineering\">\n        <outline text=\"Hire\"/>\n      </outline>"));
    assert_eq!(o.matches("<outline").count(), map.nodes.len());
}

#[test]
fn the_map_saves_as_a_capped_png_and_a_one_page_pdf() {
    use super::export;
    let mut s = Soft::open(Route::Home);
    let mut map = sample();
    let mut work = Work::default();
    work.sync(&map);
    model::set_style(&mut map, &mut work, 1, |e| {
        e.underline = true;
        e.mark = Some(0xFFE66D);
    });
    let layout = Layout::new(&mut s.ctx, &map, &work);
    let p = export::picture(&map, &layout, 100.0, false);
    assert!(p.width.max(p.height) <= 4096 && p.width.min(p.height) > 100);
    assert!(export::png(&p).unwrap().starts_with(b"\x89PNG"));
    if let Ok(to) = std::env::var("MIND_PNG") {
        std::fs::write(to, export::png(&export::picture(&map, &layout, 2.0, false)).unwrap()).unwrap();
    }
    let pdf = export::pdf(&export::picture(&map, &layout, 2.0, false)).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
}

#[test]
fn search_outline_and_style_work_on_the_screen() {
    let mut s = Soft::open(Route::MindMap(crate::mock::MapId(1)));
    s.wait(120);
    let tap = |s: &mut Soft, label: &str| {
        let r = s.ctx.access_nodes().iter().rev().find(|n| n.label == label).map(|n| n.rect);
        let all: Vec<_> = s.ctx.access_nodes().iter().map(|n| n.label.clone()).collect();
        s.click(r.unwrap_or_else(|| panic!("no button {label} in {all:?}")).center());
        s.wait(90);
    };
    tap(&mut s, "Ellipsis");
    tap(&mut s, "Search in map");
    tap(&mut s, "Close");
    tap(&mut s, "Ellipsis");
    tap(&mut s, "Outline view");
    tap(&mut s, "Indent");
    tap(&mut s, "Map view");
}
