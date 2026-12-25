//! Saved links: the web addresses kept from the desk menu (Kotlin
//! `desk/SavedLinksScreen.kt`). The store keeps them between starts; the
//! screen itself is still to come.

/// One saved address with an optional name and folder.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedLink {
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub folder: String,
}

/// Every saved link and the folders they are sorted into.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LinkLibrary {
    #[serde(default)]
    pub links: Vec<SavedLink>,
    #[serde(default)]
    pub folders: Vec<String>,
}
