//! Everything the user owns: personal markers, favorites and settings, kept in one JSON file.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Lang {
    De,
    En,
}

impl Lang {
    /// Picks the text for this language; both variants sit next to each other at the call site.
    pub fn t<'a>(self, de: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::De => de,
            Lang::En => en,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Marker {
    pub id: u64,
    pub title: String,
    pub note: String,
    /// A [`crate::data::Type`] id, or empty for "other".
    pub kind: String,
    pub pos: [f32; 2],
    pub found: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub markers: Vec<Marker>,
    pub favorites: BTreeSet<String>,
    pub lang: Option<Lang>,
    pub hide_found: bool,
    pub hide_unnamed: bool,
    #[serde(skip)]
    path: PathBuf,
}

impl Store {
    /// Loads the file at `path`; a missing or unreadable file gives an empty store.
    pub fn open(path: PathBuf) -> Self {
        let mut store: Store = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        store.path = path;
        store
    }

    /// Writes atomically: a crash mid-write must not destroy the markers.
    pub fn save(&self) -> io::Result<()> {
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, &self.path)
    }

    pub fn marker(&self, id: u64) -> Option<&Marker> {
        self.markers.iter().find(|m| m.id == id)
    }

    /// Inserts a new marker (id 0) or replaces the one with the same id. Returns its id.
    pub fn upsert(&mut self, mut marker: Marker) -> u64 {
        if let Some(existing) = self.markers.iter_mut().find(|m| m.id == marker.id) {
            *existing = marker;
            return existing.id;
        }
        marker.id = self.markers.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        self.markers.push(marker);
        self.markers.last().map_or(0, |m| m.id)
    }

    /// (found, total) of the markers of one kind.
    pub fn progress(&self, kind: &str) -> (usize, usize) {
        let of_kind = self.markers.iter().filter(|m| m.kind == kind);
        (of_kind.clone().filter(|m| m.found).count(), of_kind.count())
    }

    /// The personal part as text, for sharing with friends or as a backup.
    pub fn export(&self) -> String {
        serde_json::to_string(&(&self.markers, &self.favorites)).unwrap_or_default()
    }

    /// Merges an [`Self::export`] text: markers are added as new ones, favorites united.
    /// Returns how many markers were added.
    pub fn import(&mut self, text: &str) -> serde_json::Result<usize> {
        let (markers, favorites): (Vec<Marker>, BTreeSet<String>) = serde_json::from_str(text.trim())?;
        let before = self.markers.len();
        for marker in markers {
            if !self.markers.iter().any(|have| have.title == marker.title && have.pos == marker.pos) {
                self.upsert(Marker { id: 0, ..marker });
            }
        }
        self.favorites.extend(favorites);
        Ok(self.markers.len() - before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(title: &str, kind: &str, found: bool) -> Marker {
        Marker { title: title.into(), kind: kind.into(), found, pos: [1.0, 2.0], ..Marker::default() }
    }

    #[test]
    fn survives_a_restart() {
        let path = std::env::temp_dir().join(format!("leonida-store-{}.json", std::process::id()));
        let mut store = Store::open(path.clone());
        let id = store.upsert(marker("Golden gun", "weapon", true));
        store.favorites.insert("L1".into());
        store.lang = Some(Lang::De);
        store.save().unwrap();

        let reopened = Store::open(path.clone());
        assert_eq!(reopened.marker(id), store.marker(id));
        assert!(reopened.favorites.contains("L1"));
        assert_eq!(reopened.lang, Some(Lang::De));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn upsert_assigns_ids_and_replaces() {
        let mut store = Store::default();
        let a = store.upsert(marker("a", "weapon", false));
        let b = store.upsert(marker("b", "weapon", true));
        assert_ne!(a, b);
        store.upsert(Marker { id: a, found: true, ..marker("a2", "vehicle", false) });
        assert_eq!(store.markers.len(), 2);
        assert_eq!(store.marker(a).unwrap().title, "a2");
        assert_eq!(store.progress("weapon"), (1, 1));
        assert_eq!(store.progress("vehicle"), (1, 1));
    }

    #[test]
    fn import_merges_without_duplicates() {
        let mut theirs = Store::default();
        theirs.upsert(marker("shared", "weapon", true));
        theirs.favorites.insert("L9".into());
        let text = theirs.export();

        let mut mine = Store::default();
        mine.upsert(marker("own", "", false));
        assert_eq!(mine.import(&text).unwrap(), 1);
        assert_eq!(mine.import(&text).unwrap(), 0);
        assert_eq!(mine.markers.len(), 2);
        assert!(mine.favorites.contains("L9"));
        assert!(mine.import("not json").is_err());
    }

    #[test]
    fn corrupt_file_gives_an_empty_store() {
        let path = std::env::temp_dir().join(format!("leonida-corrupt-{}.json", std::process::id()));
        fs::write(&path, b"{ nope").unwrap();
        assert!(Store::open(path.clone()).markers.is_empty());
        fs::remove_file(path).unwrap();
    }
}
