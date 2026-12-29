//! `accepted_generations` names the generation of each live slot: a file row, an edit, an object
//! stream member; and none for a freed slot, a free row or an unknown number.

use std::sync::Arc;

use pdfcraft_cos::{Document, ObjRef, Object, SaveOptions, XrefEntry, write_full};

/// A classic-xref file whose object 3 is written, and listed, at generation 2, whose object 4 is
/// a free row, and whose object 5 is damaged: its header says generation 5, its row 0.
fn file() -> Vec<u8> {
    let objs = [(1, 0, "<< /Type /Catalog /Pages 2 0 R >>"), (2, 0, "<< /Type /Pages /Kids [] /Count 0 >>"), (3, 2, "<< /Note (x) >>")];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut rows = String::from("xref\n0 6\n0000000000 65535 f \n");
    for (num, generation, body) in objs {
        rows.push_str(&format!("{:010} {generation:05} n \n", out.len()));
        out.extend_from_slice(format!("{num} {generation} obj\n{body}\nendobj\n").as_bytes());
    }
    rows.push_str("0000000000 00007 f \n");
    rows.push_str(&format!("{:010} 00000 n \n", out.len()));
    out.extend_from_slice(b"5 5 obj\n<< /Note (y) >>\nendobj\n");
    let at = out.len();
    out.extend_from_slice(rows.as_bytes());
    out.extend_from_slice(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn accepted_generations_follow_the_slot() {
    let doc = Document::open(Arc::new(file())).unwrap();
    assert_eq!(doc.accepted_generations(1), [0]);
    assert_eq!(doc.accepted_generations(3), [2]);
    // The damaged slot: its row's generation and its header's.
    assert_eq!(doc.accepted_generations(5), [0, 5]);
    // A free row and a number the file never had.
    assert!(doc.accepted_generations(4).is_empty());
    assert!(doc.accepted_generations(9).is_empty());
    // An edit at another generation is that generation's slot; a freed one accepts none.
    let mut edited = doc.clone();
    edited.set(ObjRef::new(3, 5), Object::Int(1));
    assert_eq!(edited.accepted_generations(3), [5]);
    let mut freed = doc.clone();
    freed.free(ObjRef::new(3, 2));
    assert!(freed.accepted_generations(3).is_empty());
    // An object stream member is generation 0.
    let clean = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n";
    let mut doc = Document::open(Arc::new(clean.to_vec())).unwrap();
    let member = doc.add(Object::Dict(Default::default()));
    doc.update_dict(ObjRef::new(1, 0), |c| c.set(b"Extra".to_vec(), Object::Ref(member))).unwrap();
    let packed = Document::open(Arc::new(write_full(&doc, &SaveOptions { object_streams: true, ..SaveOptions::default() }).unwrap())).unwrap();
    assert!(matches!(packed.xref_entry(member.num), Some(XrefEntry::InStream { .. })), "the member is in an object stream");
    assert_eq!(packed.accepted_generations(member.num), [0]);
}
