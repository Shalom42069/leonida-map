//! Catalogue search over name, tags and region, tolerant of case and accents.

use crate::data::{Place, TYPES};

/// Lower-cases and strips the accents that occur in the data and on the in-app keyboard.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à'..='å' | 'ā' => out.push('a'),
            'ç' => out.push('c'),
            'è'..='ë' => out.push('e'),
            'ì'..='ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ò'..='ö' => out.push('o'),
            'ù'..='ü' => out.push('u'),
            'ß' => out.push_str("ss"),
            _ => out.push(c),
        }
    }
    out
}

/// Lower is better; `None` when a query word is found nowhere.
fn score(place: &Place, words: &[&str]) -> Option<u32> {
    let name = fold(place.name);
    let rest = fold(&format!("{} {}", place.region, place.tags));
    let types = TYPES.iter().enumerate().filter(|(t, _)| place.types >> t & 1 == 1);
    let type_names = fold(&types.map(|(_, t)| t.name.join(" ")).collect::<Vec<_>>().join(" "));
    let mut total = 0;
    for word in words {
        total += if name.starts_with(word) {
            0
        } else if name.split(' ').any(|w| w.starts_with(word)) {
            1
        } else if name.contains(word) {
            2
        } else if type_names.contains(word) {
            3
        } else if rest.contains(word) {
            4
        } else {
            return None;
        };
    }
    Some(total)
}

/// Indices of the best `limit` matches, best first. Named places beat unnamed ones on a tie.
pub fn search(places: &[Place], query: &str, limit: usize) -> Vec<usize> {
    let folded = fold(query);
    let words: Vec<&str> = folded.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u32, std::cmp::Reverse<u8>, usize)> = places
        .iter()
        .enumerate()
        .filter_map(|(i, p)| score(p, &words).map(|s| (s, std::cmp::Reverse(p.rank), i)))
        .collect();
    hits.sort_unstable();
    hits.into_iter().take(limit).map(|(_, _, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::load;

    #[test]
    fn folding_ignores_case_and_accents() {
        assert_eq!(fold("Café Niño Straße ÜBER"), "cafe nino strasse uber");
    }

    #[test]
    fn name_prefix_ranks_first() {
        let places = load();
        let hits = search(&places, "vice regal", 5);
        assert_eq!(places[hits[0]].name, "Vice Regal Hotel");
    }

    #[test]
    fn finds_by_region_tag_and_type_name_in_both_languages() {
        let places = load();
        let names = |query: &str| -> Vec<&str> { search(&places, query, 2000).into_iter().map(|i| places[i].id).collect() };
        assert!(names("washington beach").contains(&"L1"));
        assert!(names("hotel").contains(&"L1"));
        assert!(names("tankstelle").len() >= 20, "German type name finds gas stations");
        assert!(names("gas stations").len() >= 20);
        assert!(names("brooks boat").contains(&"brooks-boatworks"));
    }

    #[test]
    fn every_word_must_match_and_limits_hold() {
        let places = load();
        assert!(search(&places, "vice zzzzqq", 10).is_empty());
        assert!(search(&places, "   ", 10).is_empty());
        assert_eq!(search(&places, "a", 7).len(), 7);
    }
}
