use std::sync::Arc;

use pdfcraft_engine::{Edit, NewAnnotation, ObjRef, Session, Shape, Style};

fn page_pdf() -> Vec<u8> {
    pdfcraft_testkit::Pdf::new()
        .obj("<< /Type /Catalog /Pages 2 0 R >>")
        .obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
        .obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>")
        .stream("", "1 0 0 rg 10 10 20 20 re f")
        .build()
}

#[test]
fn layers_without_ocproperties_support_annotations_serialization_and_undo() {
    let mut session = Session::new();
    let id = session.open("plain.pdf", None, Arc::new(page_pdf()), None).expect("open PDF without OCProperties");
    session.apply(id, Edit::CreateLayer { name: "Review notes".into() }).expect("create layer");
    let layer = session.get(id).expect("document").info.layers[0].clone();
    assert_eq!(layer.name, "Review notes");
    assert!(layer.visible && layer.initial);

    let shape = Shape::Rectangle { rect: [20.0, 20.0, 80.0, 60.0] };
    session
        .apply(
            id,
            Edit::AddAnnotation(NewAnnotation {
                page: 0,
                style: Style::default_for(&shape),
                shape,
                contents: "Layered comment".into(),
                author: "Test".into(),
            }),
        )
        .expect("add editable comment");
    let group = ObjRef::new(layer.id.0, layer.id.1);
    session.apply(id, Edit::SetAnnotationLayer { page: 0, index: 0, layer: Some(group) }).expect("assign comment layer");

    let saved = session.save_bytes(id).expect("save");
    let cos = pdfcraft_cos::Document::open(saved.clone()).expect("saved PDF reopens");
    let catalog = cos.get(cos.root().expect("catalog reference"));
    let properties = cos.resolve(catalog.as_dict().expect("catalog").get(b"OCProperties").expect("created properties"));
    let properties = properties.as_dict().expect("OCProperties dictionary");
    let groups = cos.resolve(properties.get(b"OCGs").expect("OCGs"));
    assert!(groups.as_array().is_some_and(|groups| groups.iter().any(|o| o.as_ref() == Some(group))));
    let page = pdfcraft_annot::page_refs(&cos).expect("page tree")[0];
    let page_dict = cos.get(page);
    let annots = cos.resolve(page_dict.as_dict().expect("page").get(b"Annots").expect("annotation array"));
    let annot = cos.resolve(&annots.as_array().expect("annotations")[0]);
    assert_eq!(annot.as_dict().and_then(|d| d.get(b"OC")).and_then(pdfcraft_cos::Object::as_ref), Some(group));

    let mut reopened = Session::new();
    let reopened_id = reopened.open("saved.pdf", None, saved, None).expect("saved document opens");
    assert_eq!(reopened.get(reopened_id).expect("reopened document").info.layers[0].name, "Review notes");
    assert_eq!(reopened.get(reopened_id).expect("reopened document").info.annotations.len(), 1);

    session.apply(id, Edit::RenameLayer { layer: group, name: "Reviewed".into() }).expect("rename layer");
    assert_eq!(session.get(id).expect("document").info.layers[0].name, "Reviewed");
    session.undo(id).expect("undo rename");
    session.apply(id, Edit::DeleteLayer { layer: group }).expect("delete layer");
    assert!(session.get(id).expect("document").info.layers.is_empty());
    session.undo(id).expect("undo delete");
    assert_eq!(session.get(id).expect("document").info.layers[0].name, "Review notes");
    session.undo(id).expect("undo assignment");
    let cos = pdfcraft_cos::Document::open(session.save_bytes(id).expect("save undo state")).expect("undo state reopens");
    let page = pdfcraft_annot::page_refs(&cos).expect("page tree")[0];
    let annots = cos.resolve(cos.get(page).as_dict().expect("page").get(b"Annots").expect("annotations"));
    let annot = cos.resolve(&annots.as_array().expect("annotation list")[0]);
    assert!(annot.as_dict().is_some_and(|d| !d.contains(b"OC")));
}

#[test]
fn edits_preserve_existing_indirect_ocg_configuration_and_page_content() {
    let pdf = pdfcraft_testkit::Pdf::new()
        .obj("<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>")
        .obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
        .obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>")
        .stream("", "1 0 0 rg 10 10 20 20 re f")
        .obj("<< /Type /OCG /Name (First) /Intent /View /Usage << /View << /ViewState /ON >> >> >>")
        .obj("<< /Type /OCG /Name (Second) >>")
        .obj("<< /OCGs 8 0 R /D 9 0 R /CustomProperties (preserve) >>")
        .obj("[5 0 R 6 0 R]")
        .obj("<< /BaseState /OFF /ON [5 0 R] /OFF [6 0 R] /Order 10 0 R /RBGroups [[5 0 R 6 0 R]] /AS 11 0 R /CustomState 42 >>")
        .obj("[(Existing layers) 5 0 R 6 0 R]")
        .obj("[<< /Event /View /Category [/View] /OCGs [5 0 R 6 0 R] >>]")
        .build();
    let mut session = Session::new();
    let id = session.open("existing.pdf", None, Arc::new(pdf), None).expect("open layered PDF");
    let pixel = |bytes: Arc<Vec<u8>>| {
        let mut renderer = pdfcraft_render::PageRenderer::new(bytes, pdfcraft_render::RenderConfig::default());
        let page = renderer.render(pdfcraft_render::RenderRequest { page: 0, scale: 1.0, ..Default::default() });
        let at = (15 * page.width as usize + 15) * 4;
        page.rgba[at..at + 4].to_vec()
    };
    let original_pixel = pixel(session.get(id).expect("document").bytes.clone());
    session.apply(id, Edit::CreateLayer { name: "New".into() }).expect("create layer");
    let created = session.get(id).expect("document").info.layers.iter().find(|l| l.name == "New").expect("new layer");
    assert!(created.initial);
    assert!(session.get(id).expect("document").info.layers.iter().find(|l| l.name == "First").is_some_and(|l| l.initial));
    assert!(!session.get(id).expect("document").info.layers.iter().find(|l| l.name == "Second").expect("second layer").initial);

    session.apply(id, Edit::RenameLayer { layer: ObjRef::new(5, 0), name: "Renamed".into() }).expect("rename");
    session.apply(id, Edit::DeleteLayer { layer: ObjRef::new(5, 0) }).expect("delete");
    let saved = session.save_bytes(id).expect("save edited PDF");
    let cos = pdfcraft_cos::Document::open(saved.clone()).expect("edited PDF reopens");
    let catalog = cos.get(cos.root().expect("catalog"));
    let properties_ref =
        catalog.as_dict().and_then(|d| d.get(b"OCProperties")).and_then(pdfcraft_cos::Object::as_ref).expect("indirect OCProperties preserved");
    let properties = cos.get(properties_ref);
    let properties = properties.as_dict().expect("OCProperties");
    let custom_properties = properties.get(b"CustomProperties").map(|v| cos.resolve(v));
    assert_eq!(custom_properties.as_deref().and_then(pdfcraft_cos::Object::as_string).map(|s| s.to_text()).as_deref(), Some("preserve"));
    let ocgs = cos.resolve(properties.get(b"OCGs").expect("OCGs"));
    assert_eq!(ocgs.as_array().map(Vec::len), Some(2));
    assert!(!ocgs.as_array().expect("layer array").iter().any(|o| o.as_ref() == Some(ObjRef::new(5, 0))));
    let config = cos.resolve(properties.get(b"D").expect("default configuration"));
    let config = config.as_dict().expect("configuration");
    assert_eq!(config.get(b"CustomState").and_then(|v| cos.resolve(v).as_int()), Some(42));
    let order = cos.resolve(config.get(b"Order").expect("indirect order"));
    assert!(!order.as_array().expect("order array").iter().any(|o| o.as_ref() == Some(ObjRef::new(5, 0))));
    let radio = cos.resolve(config.get(b"RBGroups").expect("radio groups"));
    assert!(radio.as_array().expect("radio group list").is_empty());
    let applications = cos.resolve(config.get(b"AS").expect("automatic state changes"));
    let action = cos.resolve(&applications.as_array().expect("AS array")[0]);
    let action_groups = cos.resolve(action.as_dict().expect("AS entry").get(b"OCGs").expect("AS OCGs"));
    assert_eq!(action_groups.as_array().map(Vec::len), Some(1));
    assert_eq!(pixel(saved.clone()), original_pixel);

    let mut reopened = Session::new();
    let reopened_id = reopened.open("saved.pdf", None, saved, None).expect("edited PDF opens in engine");
    let layers = &reopened.get(reopened_id).expect("reopened document").info.layers;
    assert!(layers.iter().any(|l| l.name == "Second"));
    assert!(layers.iter().any(|l| l.name == "New"));
    assert!(!layers.iter().any(|l| l.name == "Renamed"));
}
