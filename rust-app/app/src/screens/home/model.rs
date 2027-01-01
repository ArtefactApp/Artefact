//! What the desk shows: the cards of a shelf, in order.

use crate::mock::{Category, Data, DocId, DocKind, FolderId, ListId, MapId, NoteId, Stamp, VoiceId};

/// One card of the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Card {
    Note(NoteId),
    Todo(ListId),
    Map(MapId),
    Voice(VoiceId),
    /// A note's first picture, on the Images shelf.
    Picture(NoteId),
    Files,
    Pdfs,
    Recent,
    Highlights,
    Snapshots,
    Doc(DocId),
    /// A folder of notes and documents (its own page).
    Folder(FolderId),
}

impl Card {
    /// A key that stays with the card, for its saved place and its animation.
    pub fn key(self) -> String {
        match self {
            Card::Note(i) => format!("n-{}", i.0),
            Card::Todo(i) => format!("l-{}", i.0),
            Card::Map(i) => format!("m-{}", i.0),
            Card::Voice(i) => format!("v-{}", i.0),
            Card::Picture(i) => format!("p-{}", i.0),
            Card::Files => "files".into(),
            Card::Pdfs => "pdfs".into(),
            Card::Recent => "recent".into(),
            Card::Highlights => "highlights".into(),
            Card::Snapshots => "snapshots".into(),
            Card::Doc(i) => format!("d-{}", i.0),
            Card::Folder(i) => format!("f-{}", i.0),
        }
    }

    /// The card that is one of the user's own notes (it has a long press menu).
    pub fn is_note(self) -> bool {
        matches!(self, Card::Note(_) | Card::Todo(_) | Card::Map(_) | Card::Voice(_) | Card::Picture(_))
    }
}

/// The category a card's note belongs to.
fn insert_at(cards: &mut Vec<Card>, index: usize, card: Card) {
    let at = index.min(cards.len());
    cards.insert(at, card);
}

/// The notes of the desk, newest first and pinned first, with their category.
fn notes(data: &Data) -> Vec<(bool, Stamp, Card, Category)> {
    let mut all = Vec::new();
    for n in &data.notes {
        all.push((n.pinned, n.updated, Card::Note(n.id), Category::Notes));
    }
    for l in &data.todos {
        all.push((l.pinned, l.updated, Card::Todo(l.id), Category::Todo));
    }
    for m in &data.maps {
        all.push((m.pinned, m.updated, Card::Map(m.id), Category::Notes));
    }
    for v in &data.voices {
        all.push((v.pinned, v.updated, Card::Voice(v.id), Category::Audio));
    }
    // Pinned first, then the most recently changed (the smallest minutes ago).
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    all
}

/// The cards of folder `id`: its notes, the pinned first and then the newest,
/// then its documents (as the Kotlin `folderItems`).
pub fn folder_cards(data: &Data, id: FolderId) -> Vec<Card> {
    let Some(folder) = data.folder(id) else { return Vec::new() };
    // Its notes in its own order (the newest put in first, until dragged).
    let mut out: Vec<Card> =
        notes(data).into_iter().map(|n| n.2).filter(|c| folder.notes.contains(&c.key())).collect();
    out.sort_by_key(|c| folder.notes.iter().position(|k| *k == c.key()).unwrap_or(usize::MAX));
    for f in &folder.files {
        if let Some(d) = data.documents.iter().find(|d| d.name == f.name) {
            out.push(Card::Doc(d.id));
        }
    }
    out
}

/// How many things folder `id` holds that are still there.
pub fn folder_count(data: &Data, id: FolderId) -> usize {
    let docs = data.folder(id).map_or(0, |f| f.files.len());
    folder_cards(data, id).iter().filter(|c| !matches!(c, Card::Doc(_))).count() + docs
}

/// The cards of `filter`, before the user's own order is applied.
pub fn cards(data: &Data, filter: Category) -> Vec<Card> {
    let notes = notes(data);
    let hidden = |c: Category| data.hidden_categories.contains(&c);
    let recents = data.recent_docs();
    let any_pictures = data.notes.iter().any(|n| !n.pictures.is_empty());
    let any_scan = recents.iter().any(|d| d.is_scan());
    let mut out: Vec<Card> = Vec::new();
    let office = |out: &mut Vec<Card>, kind: DocKind| {
        let docs: Vec<_> = recents.iter().filter(|d| d.kind == kind).collect();
        if !docs.is_empty() {
            out.push(Card::Files);
            out.extend(docs.iter().map(|d| Card::Doc(d.id)));
        }
    };
    match filter {
        Category::All => {
            // A note in a folder is in its folder instead (the kinds' shelves still show it).
            let kept = |c: &Card| data.folder_holding(&c.key()).is_some();
            out.extend(notes.iter().filter(|n| !hidden(n.3) && !kept(&n.2)).map(|n| n.2));
            if !recents.is_empty() {
                insert_at(&mut out, 1, Card::Recent);
            }
            insert_at(&mut out, 3, Card::Files);
            if !hidden(Category::Images) && any_pictures {
                insert_at(&mut out, 4, Card::Highlights);
            }
            if any_scan {
                insert_at(&mut out, 5, Card::Snapshots);
            }
            insert_at(&mut out, 6, Card::Pdfs);
            // The folders near the top, after the newest note and Recent, the newest first.
            let at = out.len().min(2);
            for (k, f) in data.folders.iter().rev().enumerate() {
                out.insert(at + k, Card::Folder(f.id));
            }
        }
        Category::Folders => out.extend(data.folders.iter().rev().map(|f| Card::Folder(f.id))),
        Category::Notes => {
            out.extend(notes.iter().filter(|n| matches!(n.2, Card::Note(_) | Card::Map(_))).map(|n| n.2))
        }
        Category::Todo => out.extend(notes.iter().filter(|n| matches!(n.2, Card::Todo(_))).map(|n| n.2)),
        Category::Audio => out.extend(notes.iter().filter(|n| matches!(n.2, Card::Voice(_))).map(|n| n.2)),
        Category::Images => {
            for (_, _, card, _) in &notes {
                if let Card::Note(id) = card
                    && data.note(*id).is_some_and(|n| !n.pictures.is_empty())
                {
                    out.push(Card::Picture(*id));
                }
            }
        }
        Category::Pdfs => {
            let docs: Vec<_> = recents.iter().filter(|d| d.kind == DocKind::Pdf).collect();
            if !docs.is_empty() {
                out.push(Card::Files);
                out.push(Card::Pdfs);
                out.extend(docs.iter().map(|d| Card::Doc(d.id)));
            }
        }
        Category::Folders => out.extend(data.folders.iter().rev().map(|f| Card::Folder(f.id))),
        Category::Word => office(&mut out, DocKind::Word),
        Category::Sheets => office(&mut out, DocKind::Sheets),
        Category::Slides => office(&mut out, DocKind::Slides),
    }
    out
}

/// Puts `cards` in the order the user dragged them into: the cards in the
/// saved list take the places that saved cards hold, in the saved order; new
/// cards keep their own place.
pub fn apply_order(cards: &mut [Card], saved: &[String]) {
    let slots: Vec<usize> = (0..cards.len()).filter(|&i| saved.contains(&cards[i].key())).collect();
    let mut ordered: Vec<Card> = Vec::new();
    for key in saved {
        if let Some(c) = cards.iter().find(|c| &c.key() == key) {
            ordered.push(*c);
        }
    }
    for (slot, card) in slots.into_iter().zip(ordered) {
        cards[slot] = card;
    }
}
