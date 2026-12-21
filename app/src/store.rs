//! Everything personal: own markers, favourites, filter and view state.
//! Kept as a small line-based text file so a backup stays readable and hand-editable.

use std::collections::BTreeSet;
use std::path::Path;

use crate::data::{KINDS, TYPES, UNNAMED};

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    /// Index into `KINDS`.
    pub kind: usize,
    pub found: bool,
    pub x: f32,
    pub y: f32,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UserData {
    /// 0 = English, 1 = German; `None` follows the device.
    pub lang: Option<usize>,
    pub hide_found: bool,
    pub favorites_only: bool,
    /// Bit set over `TYPES`.
    pub filters: u32,
    /// Stable place ids, so favourites survive a data update.
    pub favorites: BTreeSet<String>,
    pub markers: Vec<Marker>,
    /// Camera x, y, zoom at last save.
    pub view: Option<(f32, f32, f32)>,
}

impl Default for UserData {
    fn default() -> Self {
        Self {
            lang: None,
            hide_found: false,
            favorites_only: false,
            // Thousands of unidentified pins would bury the map; they are one tap away in the filters.
            filters: (1 << TYPES.len()) - 1 & !(1 << UNNAMED),
            favorites: BTreeSet::new(),
            markers: Vec::new(),
            view: None,
        }
    }
}

const HEADER: &str = "leonida-b 1";

impl UserData {
    pub fn to_text(&self) -> String {
        let mut out = format!("{HEADER}\nfilters {:x}\n", self.filters);
        if let Some(lang) = self.lang {
            out += &format!("lang {lang}\n");
        }
        if self.hide_found {
            out += "hide_found\n";
        }
        if self.favorites_only {
            out += "favorites_only\n";
        }
        if let Some((x, y, zoom)) = self.view {
            out += &format!("view {x} {y} {zoom}\n");
        }
        for id in &self.favorites {
            out += &format!("fav {id}\n");
        }
        for m in &self.markers {
            out += &format!("mark {} {} {} {} {}\n", m.kind, m.found as u8, m.x, m.y, m.note);
        }
        out
    }

    /// Reads what `to_text` wrote. Unknown or damaged lines are skipped, so a file from a
    /// newer version or a hand-edited backup still loads; `None` only if it is not our file.
    pub fn from_text(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()?.split(' ').next()? != "leonida-b" {
            return None;
        }
        let mut data = Self::default();
        for line in lines {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            match key {
                "filters" => data.filters = u32::from_str_radix(rest, 16).unwrap_or(data.filters),
                "lang" => data.lang = rest.parse().ok().filter(|l| *l < 2),
                "hide_found" => data.hide_found = true,
                "favorites_only" => data.favorites_only = true,
                "view" => {
                    let v: Vec<f32> = rest.split(' ').filter_map(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).collect();
                    if let [x, y, zoom] = v[..] {
                        data.view = Some((x, y, zoom));
                    }
                }
                "fav" => {
                    data.favorites.insert(rest.to_string());
                }
                "mark" => data.markers.extend(parse_marker(rest)),
                _ => {}
            }
        }
        Some(data)
    }

    pub fn load(path: &Path) -> Option<Self> {
        Self::from_text(&std::fs::read_to_string(path).ok()?)
    }

    /// Writes via a temporary file so a crash mid-write cannot destroy the previous state.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_text())?;
        std::fs::rename(tmp, path)
    }

    /// (found, total) of the personal markers of `kind`.
    pub fn progress(&self, kind: usize) -> (usize, usize) {
        let of_kind = self.markers.iter().filter(|m| m.kind == kind);
        (of_kind.clone().filter(|m| m.found).count(), of_kind.count())
    }
}

fn parse_marker(rest: &str) -> Option<Marker> {
    let mut parts = rest.splitn(5, ' ');
    let kind = parts.next()?.parse().ok().filter(|k| *k < KINDS.len())?;
    let found = parts.next()? == "1";
    let x: f32 = parts.next()?.parse().ok()?;
    let y: f32 = parts.next()?.parse().ok()?;
    (x.is_finite() && y.is_finite()).then(|| Marker { kind, found, x, y, note: parts.next().unwrap_or("").to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> UserData {
        let mut data = UserData { lang: Some(1), hide_found: true, favorites_only: true, filters: 0x5a5a5, view: Some((-1500.5, 320.25, 1.75)), ..Default::default() };
        data.favorites.extend(["L1".to_string(), "brooks-boatworks".to_string()]);
        data.markers.push(Marker { kind: 0, found: true, x: -1234.5, y: 678.25, note: "hinter dem Motel, 2. Stock".into() });
        data.markers.push(Marker { kind: 8, found: false, x: 10.0, y: -20.0, note: String::new() });
        data
    }

    #[test]
    fn text_round_trip_is_lossless() {
        let data = sample();
        assert_eq!(UserData::from_text(&data.to_text()), Some(data));
        assert_eq!(UserData::from_text(&UserData::default().to_text()), Some(UserData::default()));
    }

    #[test]
    fn foreign_files_are_rejected_and_bad_lines_skipped() {
        assert_eq!(UserData::from_text(""), None);
        assert_eq!(UserData::from_text("{\"json\": true}"), None);
        let text = "leonida-b 9\nmark 99 0 1 2\nmark 1 1 nan 2\nmark 2 1 5 6 ok\nview 1 2\nfuture stuff\nlang 7\n";
        let data = UserData::from_text(text).unwrap();
        assert_eq!(data.markers, [Marker { kind: 2, found: true, x: 5.0, y: 6.0, note: "ok".into() }]);
        assert_eq!((data.view, data.lang), (None, None));
    }

    #[test]
    fn unnamed_spots_are_filtered_out_by_default() {
        let data = UserData::default();
        assert_eq!(data.filters >> UNNAMED & 1, 0);
        assert_eq!(data.filters.count_ones() as usize, TYPES.len() - 1);
    }

    #[test]
    fn progress_counts_per_kind() {
        let mut data = sample();
        data.markers.push(Marker { kind: 0, found: false, x: 0.0, y: 0.0, note: String::new() });
        assert_eq!(data.progress(0), (1, 2));
        assert_eq!(data.progress(8), (0, 1));
        assert_eq!(data.progress(3), (0, 0));
    }

    #[test]
    fn save_and_load_survive_a_restart() {
        let path = std::env::temp_dir().join(format!("leonida-b-test-{}.txt", std::process::id()));
        sample().save(&path).unwrap();
        assert_eq!(UserData::load(&path), Some(sample()));
        std::fs::remove_file(path).unwrap();
    }
}
