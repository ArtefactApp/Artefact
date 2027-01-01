//! What the Files screen lists: the tab, the filters, the search, and the
//! groups of rows they make from the mock documents.

use crate::i18n::tr;
use super::State;
use super::glyphs::{Glyph, Mark};
use crate::mock::{Data, DocId, DocKind, Document};
use rust_glass::icon::Icon;

/// The three tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Recent,
    Starred,
    Device,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Recent, Tab::Starred, Tab::Device];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Recent => tr("home_list_recent"),
            Tab::Starred => tr("home_list_starred"),
            Tab::Device => tr("home_list_on_device"),
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn at(i: usize) -> Tab {
        Tab::ALL[i.min(2)]
    }
}

/// The kind filter of the ⋯ menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    All,
    Pdfs,
    Word,
    Slides,
    Sheets,
    Text,
    Pictures,
    MindMaps,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::All,
        Kind::Pdfs,
        Kind::Word,
        Kind::Slides,
        Kind::Sheets,
        Kind::Text,
        Kind::Pictures,
        Kind::MindMaps,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Kind::All => tr("files_kind_all"),
            Kind::Pdfs => tr("files_kind_pdf"),
            Kind::Word => tr("files_kind_word"),
            Kind::Slides => tr("files_kind_slides"),
            Kind::Sheets => tr("files_kind_sheets"),
            Kind::Text => tr("files_kind_text"),
            Kind::Pictures => tr("files_kind_images"),
            Kind::MindMaps => tr("files_kind_mindmaps"),
        }
    }

    pub fn mark(self) -> Mark {
        match self {
            Kind::All => Icon::Layers.into(),
            Kind::Pdfs => Glyph::FileText.into(),
            Kind::Word => Glyph::EditNote.into(),
            Kind::Slides => Glyph::Presentation.into(),
            Kind::Sheets => Icon::Grid.into(),
            Kind::Text => Glyph::TextType.into(),
            Kind::Pictures => Icon::Photo.into(),
            Kind::MindMaps => Glyph::MindMap.into(),
        }
    }

    /// Whether a document of `kind` passes the filter. The mock has no
    /// pictures or mind maps among its documents.
    pub fn allows(self, kind: DocKind) -> bool {
        match self {
            Kind::All => true,
            Kind::Pdfs => kind == DocKind::Pdf,
            Kind::Word => kind == DocKind::Word,
            Kind::Slides => kind == DocKind::Slides,
            Kind::Sheets => kind == DocKind::Sheets,
            Kind::Text => kind == DocKind::Text,
            Kind::Pictures | Kind::MindMaps => false,
        }
    }
}

/// The folders of the mock phone, in the order they can be added.
pub const FOLDERS: [&str; 3] = ["Documents", "Downloads", "Scans"];

/// The group of the documents the app keeps itself (made by its tools,
/// scanned, opened from other apps), set by the library sync.
pub const APP_FOLDER: &str = "Artefact";

/// On device lists the folders the person added and, with a real library,
/// every document the app keeps or lists (the desktop's Documents and
/// Downloads, the app's own files): a file made by a tool is always there.
fn listed_on_device(state: &State, data: &Data, d: &Document) -> bool {
    state.folders.contains(&d.folder) || data.backend.name() != "mock"
}

/// A group of rows under an optional title.
pub struct Group {
    pub title: Option<String>,
    pub docs: Vec<DocId>,
}

/// The documents a screen with this state shows, in groups.
pub fn groups(state: &State, data: &Data) -> Vec<Group> {
    let query = state.query.trim().to_lowercase();
    let searching = !query.is_empty();
    let mut docs: Vec<&Document> = if searching {
        // Every document the app knows, once each: on device, in Recent, starred,
        // made by a tool (a file that left Recent must still be found).
        let mut found: Vec<&Document> = data
            .documents
            .iter()
            .filter(|d| listed_on_device(state, data, d) || data.recents.contains(&d.id) || d.starred)
            .filter(|d| d.name.to_lowercase().contains(&query))
            .collect();
        found.sort_by_key(|d| (!d.name.to_lowercase().starts_with(&query), std::cmp::Reverse(d.modified)));
        found
    } else {
        match state.tab {
            Tab::Recent => data.recent_docs(),
            Tab::Starred => {
                let mut v = data.starred_docs();
                v.sort_by_key(|d| std::cmp::Reverse(d.modified));
                v
            }
            Tab::Device => {
                let mut v: Vec<&Document> = data.documents.iter().filter(|d| listed_on_device(state, data, d)).collect();
                v.sort_by_key(|d| std::cmp::Reverse(d.modified));
                v
            }
        }
    };
    if !searching && state.sort_by_name {
        docs.sort_by_key(|d| d.name.to_lowercase());
    }
    if !searching && state.reverse {
        docs.reverse();
    }
    docs.retain(|d| state.kind.allows(d.kind));
    if docs.is_empty() {
        return Vec::new();
    }
    if searching {
        let n = docs.len();
        let title = if n == 1 {
            "1 result on this device".to_string()
        } else {
            format!("{n} results on this device")
        };
        return vec![Group { title: Some(title), docs: docs.iter().map(|d| d.id).collect() }];
    }
    match state.tab {
        Tab::Starred => vec![Group { title: None, docs: docs.iter().map(|d| d.id).collect() }],
        Tab::Recent => {
            if state.sort_by_name || state.reverse {
                return vec![Group { title: None, docs: docs.iter().map(|d| d.id).collect() }];
            }
            let mut out: Vec<Group> = Vec::new();
            for bucket in 0..4 {
                let docs: Vec<DocId> =
                    docs.iter().filter(|d| day_bucket(d) == bucket).map(|d| d.id).collect();
                if !docs.is_empty() {
                    let title = [tr("common_today"), tr("common_yesterday"), tr("files_this_week"), tr("files_earlier")][bucket];
                    out.push(Group { title: Some(title.into()), docs });
                }
            }
            out
        }
        Tab::Device => {
            // By folder, the app's own first, then in the order they are first seen.
            let mut out: Vec<(String, Vec<DocId>)> = Vec::new();
            if docs.iter().any(|d| d.folder == APP_FOLDER) {
                out.push((APP_FOLDER.to_string(), Vec::new()));
            }
            for d in &docs {
                let name =
                    if d.folder.is_empty() { tr("home_internal_storage").to_string() } else { d.folder.clone() };
                match out.iter_mut().find(|g| g.0 == name) {
                    Some(g) => g.1.push(d.id),
                    None => out.push((name, vec![d.id])),
                }
            }
            out.into_iter().map(|(title, docs)| Group { title: Some(title), docs }).collect()
        }
    }
}

/// 0 today, 1 yesterday, 2 within the six days before, 3 earlier. "Now" of
/// the mock is 14:30.
fn day_bucket(d: &Document) -> usize {
    match d.modified.days_ago() {
        ..=0 => 0,
        1 => 1,
        2..=6 => 2,
        _ => 3,
    }
}

/// "Today, 14:05" style meta of a row: when, and the size.
pub fn meta(d: &Document) -> String {
    format!("{}  \u{b7}  {}", d.modified.when_label(), d.size_label())
}

/// The count shown in the eyebrow.
pub fn count(groups: &[Group]) -> usize {
    groups.iter().map(|g| g.docs.len()).sum()
}
