//! Paths under a mark (PdfCraft F-008 #4577, #6996, #5876, and d25b3b284): a hit path goes whole,
//! its outline included; a stroke is tested by the ink it paints; line-state and colour operators
//! inside a path don't let it escape the test.

use super::*;

/// Every byte a reader can get at in the saved file: raw, and each stream decoded.
fn saved_bytes(doc: &Document) -> Vec<u8> {
    let bytes = write_full(doc, &SaveOptions::default()).unwrap();
    let reopened = Document::open(Arc::new(bytes.clone())).unwrap();
    let mut all = bytes;
    for n in reopened.object_numbers() {
        if let Object::Stream(s) = &*reopened.get(ObjRef::new(n, 0))
            && let Ok(d) = s.decoded()
        {
            all.extend_from_slice(b"\n");
            all.extend_from_slice(&d);
        }
    }
    all
}

fn holds(all: &[u8], s: &str) -> bool {
    all.windows(s.len()).any(|w| w == s.as_bytes())
}

#[test]
fn partially_covered_vector_paths_do_not_leak_drawing_commands() {
    // A vector path with detailed drawing commands (outlined text or confidential geometry) only
    // partly under a mark must be removed whole, not kept behind a clipping path (F-008).
    let src = b"0 g 100 100 m 150 150 l 200 100 l h f 10 10 m 20 20 l W b 300 300 m 350 350 l S";
    let mut doc = one_page(src, "", vec![]);
    mark(&mut doc, 0, &[[120.0, 120.0, 160.0, 160.0], [15.0, 15.0, 25.0, 25.0]], "");
    let r = apply(&mut doc, None).unwrap();
    assert_eq!(r.paths_removed, 2, "both partially intersected paths removed");
    assert_eq!(r.paths_clipped, 0, "no paths retained via clipping");
    let c = content(&doc, 0);
    for gone in ["100 100 m", "150 150 l", "200 100 l", "10 10 m", "20 20 l"] {
        assert!(!c.contains(gone), "{gone} must not stay: {c}");
    }
    assert!(c.contains("300 300 m\n350 350 l\nS"), "unaffected vector path must be kept: {c}");
    let all = saved_bytes(&doc);
    assert!(!holds(&all, "150 150 l") && !holds(&all, "200 100 l"), "the outline is in no stream of the saved file");
    assert!(holds(&all, "350 350 l"), "the untouched path is saved");
}

#[test]
fn a_covered_clip_and_paint_path_leaves_an_empty_clip_not_its_outline() {
    // What follows is hidden as the covered clip would have hidden it.
    let src = b"q 100 100 m 150 180 l 200 100 l h W f 300 300 50 50 re f Q";
    let mut doc = one_page(src, "", vec![]);
    mark(&mut doc, 0, &[[90.0, 90.0, 210.0, 190.0]], "");
    let r = apply(&mut doc, None).unwrap();
    assert_eq!(r.paths_removed, 1);
    let c = content(&doc, 0);
    assert!(!c.contains("150 180 l") && !c.contains("100 100 m"), "outline must not stay: {c}");
    assert!(c.contains("0 0 0 0 re\nW\nn"), "an empty clip stays: {c}");
    assert!(c.contains("300 300 50 50 re"), "{c}");
    assert!(!holds(&saved_bytes(&doc), "150 180 l"));
}

/// A horizontal stroke's construction box has no area, so it overlapped nothing and stayed under
/// the mark. A 12 pt line centred 5 pt above the mark reaches into it and goes; a 1 pt line there
/// does not and stays.
#[test]
fn a_stroke_is_removed_by_its_painted_width() {
    let src = b"12 w 10 60 m 100 60 l S 1 w 10 60 m 100 60 l S 4 w 10 50 m 100 50 l S";
    let mut doc = one_page(src, "", vec![]);
    mark(&mut doc, 0, &[[40.0, 45.0, 60.0, 55.0]], "");
    let r = apply(&mut doc, None).unwrap();
    assert_eq!(r.paths_removed, 2, "{r:?}");
    let c = content(&doc, 0);
    assert!(!c.contains("12 w\n10 60 m"), "the wide line reaches the mark: {c}");
    assert!(c.contains("1 w\n10 60 m\n100 60 l\nS"), "the thin line beside it stays: {c}");
    assert!(!c.contains("10 50 m"), "the line through the mark goes: {c}");
    assert!(!holds(&saved_bytes(&doc), "10 50 m"), "the line through the mark is in no stream of the saved file");
}

/// The line width can come from an ExtGState's `/LW` too.
#[test]
fn a_stroke_width_from_an_extgstate_counts() {
    let src = b"/W12 gs 10 60 m 100 60 l S";
    let mut doc = one_page(src, "/ExtGState << /W12 << /LW 12 >> >>", vec![]);
    mark(&mut doc, 0, &[[40.0, 45.0, 60.0, 55.0]], "");
    assert_eq!(apply(&mut doc, None).unwrap().paths_removed, 1);
    assert!(!content(&doc, 0).contains("100 60 l"));
}

/// A hairline under a shrinking CTM still paints about a device pixel: its pad must not shrink
/// with the CTM, or a mark on that ink misses it.
#[test]
fn a_hairline_under_a_shrinking_ctm_is_padded_by_half_a_unit() {
    let mut doc = one_page(b"0.01 0 0 0.01 0 0 cm 0 w 1000 1000 m 5000 1000 l S", "", vec![]);
    mark(&mut doc, 0, &[[20.0, 10.2, 30.0, 10.4]], "");
    assert_eq!(apply(&mut doc, None).unwrap().paths_removed, 1);
}

/// One `re` has four mitred corners: it is padded by the miter limit like any joined path.
#[test]
fn a_rectangle_stroke_is_padded_for_its_mitred_corners() {
    let mut doc = one_page(b"2 w 100 100 50 50 re S", "", vec![]);
    mark(&mut doc, 0, &[[155.0, 120.0, 160.0, 130.0]], "");
    assert_eq!(apply(&mut doc, None).unwrap().paths_removed, 1);
}

/// A projecting square cap's outer corner reaches lw/2 x sqrt(2) from the endpoint.
#[test]
fn a_square_cap_corner_under_a_shear_is_inside_the_pad() {
    let mut doc = one_page(b"1 0 1 1 0 0 cm 2 J 2 w 0 0 m 10 0 l S", "", vec![]);
    mark(&mut doc, 0, &[[11.8, 0.8, 11.9, 0.95]], "");
    assert_eq!(apply(&mut doc, None).unwrap().paths_removed, 1);
}

/// A line width set between the path and its `S` still applies to that stroke; the width itself
/// stays, the path goes.
#[test]
fn a_width_set_between_the_path_and_its_stroke_does_not_hide_it_from_the_test() {
    let mut doc = one_page(b"10 60 m 100 60 l 12 w S 5 5 m 9 9 l S", "", vec![]);
    mark(&mut doc, 0, &[[40.0, 45.0, 60.0, 55.0]], "");
    let r = apply(&mut doc, None).unwrap();
    assert_eq!(r.paths_removed, 1, "{r:?}");
    let c = content(&doc, 0);
    assert!(!c.contains("10 60 m") && !c.contains("100 60 l"), "the wide line reaches the mark: {c}");
    assert!(c.contains("12 w"), "the width stays: {c}");
    assert!(c.contains("5 5 m"), "the line elsewhere stays: {c}");
}

/// The renderer takes a line-state operator's operand from the end: `1 12 w` strokes 12 points
/// wide, so the stroke is tested at that width.
#[test]
fn a_surplus_operand_before_the_line_width_does_not_hide_the_stroke() {
    let mut doc = one_page(b"1 12 w 10 60 m 100 60 l S", "", vec![]);
    mark(&mut doc, 0, &[[40.0, 45.0, 60.0, 55.0]], "");
    let r = apply(&mut doc, None).unwrap();
    assert_eq!(r.paths_removed, 1, "{r:?}");
    assert!(!content(&doc, 0).contains("100 60 l"));
}

/// A colour operator between a path's construction and its paint is read by renderers as the
/// colour the paint uses. It must not end the path early: the path stayed in the stream, under
/// the mark, and the paint after it filled it.
#[test]
fn a_colour_operator_inside_a_path_does_not_keep_the_path() {
    for colour in ["1 0 0 rg", "0 g", "0 0 0 1 k", "/DeviceRGB cs 1 0 0 sc", "0 0 1 RG", "/P1 scn"] {
        let src = format!("100 100 m 160 100 l 160 120 l 100 120 l h {colour} f 200 200 m 250 250 l S");
        let mut doc = one_page(src.as_bytes(), "", vec![]);
        mark(&mut doc, 0, &[[90.0, 95.0, 170.0, 125.0]], "");
        let r = apply(&mut doc, None).unwrap();
        assert_eq!(r.paths_removed, 1, "{colour}");
        let c = content(&doc, 0);
        assert!(!c.contains("160 100 l") && !c.contains("160 120 l"), "{colour}: {c}");
        assert!(c.contains("250 250 l"), "{colour}: the path elsewhere stays: {c}");
    }
}

/// A path under a mark left open by other content: where its paint is can't be followed, so the
/// page is refused instead of the path being written out.
#[test]
fn a_path_left_open_under_a_mark_by_other_content_refuses_the_page() {
    let mut doc = one_page(b"100 100 m 160 100 l 160 120 l 100 120 l h BT ET f", "", vec![]);
    mark(&mut doc, 0, &[[90.0, 95.0, 170.0, 125.0]], "");
    assert_eq!(apply(&mut doc, None), Err(RedactError::Unreadable(1)));
    // Away from the marks it passes through as before.
    let mut doc = one_page(b"100 100 m 160 100 l 160 120 l 100 120 l h BT ET f 10 10 m 20 20 l S", "", vec![]);
    mark(&mut doc, 0, &[[5.0, 5.0, 25.0, 25.0]], "");
    assert_eq!(apply(&mut doc, None).unwrap().paths_removed, 1);
    assert!(content(&doc, 0).contains("160 120 l"));
}
