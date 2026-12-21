//! The place catalogue: parsed once from the baked string table, classified into filter types.

use crate::icons::*;

/// Game-unit bounds covered by the basemap; y points north.
pub const WEST: f32 = -16000.0;
pub const EAST: f32 = 4000.0;
pub const SOUTH: f32 = -8000.0;
pub const NORTH: f32 = 12000.0;

pub struct Category {
    pub icon: char,
    pub color: u32,
    /// English, German.
    pub name: [&'static str; 2],
    /// Source tags that put a place into this filter type.
    pub tags: &'static [&'static str],
}

const fn cat(icon: char, color: u32, en: &'static str, de: &'static str, tags: &'static [&'static str]) -> Category {
    Category { icon, color, name: [en, de], tags }
}

pub const SAFES: usize = 19;
pub const OTHER: usize = 20;
pub const UNNAMED: usize = 21;

pub const TYPES: [Category; 22] = [
    cat(AMMUNITION, 0xC62828, "Ammu-Nation", "Ammu-Nation", &["#guns"]),
    cat(CAR_WRENCH, 0xE65100, "Mod shops", "Tuning-Werkstätten", &["#modshop"]),
    cat(HOME_LOCK, 0x2E7D32, "Safehouses", "Safehouses", &["#safehouse"]),
    cat(GAS_STATION, 0xC98A00, "Gas stations", "Tankstellen", &["#gas"]),
    cat(POLICE_BADGE, 0x1565C0, "Police", "Polizei", &["#police"]),
    cat(BED, 0x6A1B9A, "Hotels", "Hotels", &["hotel"]),
    cat(SILVERWARE, 0xD84315, "Food", "Essen", &["#food", "restaurant"]),
    cat(GLASS_COCKTAIL, 0xAD1457, "Bars", "Bars", &["#bar"]),
    cat(TSHIRT, 0x00838F, "Clothing", "Kleidung", &["#clothes", "#shoes"]),
    cat(SCISSORS, 0x6D4C41, "Barbers", "Friseure", &["#hair"]),
    cat(NEEDLE, 0x37474F, "Tattoo parlors", "Tattoo-Studios", &["#tattoos"]),
    cat(CART, 0x558B2F, "Stores", "Läden", &["#supermarket", "#electronics", "#vendor"]),
    cat(AIRPLANE, 0x283593, "Airports", "Flughäfen", &["#airport"]),
    cat(ANCHOR, 0x0277BD, "Marinas", "Jachthäfen", &["#marina"]),
    cat(BUS, 0x546E7A, "Public transport", "Nahverkehr", &["#bus", "#train", "#metro", "#metromover"]),
    cat(FLAG_CHECKERED, 0x212121, "Race tracks", "Rennstrecken", &["#racetrack"]),
    cat(PILLAR, 0x9C6B00, "Landmarks", "Wahrzeichen", &["landmark", "#landmark", "#sculpture"]),
    cat(EYE, 0x7B1FA2, "Curiosities", "Kuriositäten", &["#curiosity"]),
    cat(PALM_TREE, 0x00897B, "Leisure & sport", "Freizeit & Sport", &["leisure", "#tennis"]),
    cat(SAFE, 0xD81B60, "Safes & codes", "Tresore & Codes", &[]),
    cat(MAP_MARKER, 0x5D7483, "Other places", "Sonstige Orte", &[]),
    cat(HELP, 0x8A9BA5, "Unnamed spots", "Unbenannte Punkte", &[]),
];

/// Kinds of personal markers.
pub const KINDS: [Category; 9] = [
    cat(PISTOL, 0xD32F2F, "Weapons", "Waffen", &[]),
    cat(CAR_SPORTS, 0x1976D2, "Vehicles", "Fahrzeuge", &[]),
    cat(DIAMOND, 0xE0A100, "Collectibles", "Sammelobjekte", &[]),
    cat(PAW, 0x795548, "Animals", "Tiere", &[]),
    cat(MOTORBIKE, 0xF4511E, "Stunt jumps", "Stunt-Sprünge", &[]),
    cat(EGG_EASTER, 0x8E24AA, "Easter eggs", "Easter Eggs", &[]),
    cat(BRIEFCASE, 0x00796B, "Missions & activities", "Missionen & Aktivitäten", &[]),
    cat(CASH, 0x388E3C, "Money & loot", "Geld & Beute", &[]),
    cat(PIN, 0x546E7A, "Other", "Sonstiges", &[]),
];

pub struct Place {
    /// Game coordinates; NaN when the source has no position (search can still find the place).
    pub x: f32,
    pub y: f32,
    pub id: &'static str,
    /// Empty when the community has not identified the place yet.
    pub name: &'static str,
    pub region: &'static str,
    pub tags: &'static str,
    /// Places: real-world model address. Safes: where, clue, code(s), mission.
    pub fields: [&'static str; 4],
    /// Bit set over `TYPES`.
    pub types: u32,
    /// Higher wins a contested map cell.
    pub rank: u8,
}

impl Place {
    pub fn has_position(&self) -> bool {
        !self.x.is_nan()
    }

    pub fn is_safe(&self) -> bool {
        self.types == 1 << SAFES
    }

    pub fn first_type(&self) -> usize {
        self.types.trailing_zeros() as usize
    }
}

pub fn classify(is_safe: bool, name: &str, tags: &str) -> u32 {
    if is_safe {
        return 1 << SAFES;
    }
    let tagged = TYPES.iter().enumerate().filter(|(_, t)| tags.split(' ').any(|tag| t.tags.contains(&tag)));
    match tagged.fold(0, |mask, (i, _)| mask | 1 << i) {
        0 if name.is_empty() => 1 << UNNAMED,
        0 => 1 << OTHER,
        mask => mask,
    }
}

fn rank(types: u32, name: &str) -> u8 {
    match types.trailing_zeros() as usize {
        UNNAMED => 0,
        OTHER => 2,
        _ if name.is_empty() => 1,
        14 => 3,                    // bus stops are many and all alike
        0 | 1 | 2 | 4 | 12 | 16 => 5, // what players navigate by: guns, garages, safehouses, police, airports, landmarks
        _ => 4,
    }
}

/// Parses `places.bin` (format documented in `bake`). The strings borrow from the binary itself.
pub fn load() -> Vec<Place> {
    parse(include_bytes!("../../baked/places.bin"))
}

fn parse(mut bytes: &'static [u8]) -> Vec<Place> {
    let mut take = |n: usize| {
        let (head, tail) = bytes.split_at(n);
        bytes = tail;
        head
    };
    let count = u32::from_le_bytes(take(4).try_into().unwrap());
    (0..count)
        .map(|_| {
            let x = f32::from_le_bytes(take(4).try_into().unwrap());
            let y = f32::from_le_bytes(take(4).try_into().unwrap());
            let is_safe = take(1)[0] != 0;
            let text: [&str; 8] = std::array::from_fn(|_| {
                let len = u16::from_le_bytes(take(2).try_into().unwrap()) as usize;
                std::str::from_utf8(take(len)).expect("baked strings are UTF-8")
            });
            let types = classify(is_safe, text[1], text[3]);
            Place { x, y, id: text[0], name: text[1], region: text[2], tags: text[3], fields: [text[4], text[5], text[6], text[7]], types, rank: rank(types, text[1]) }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_select_every_matching_type() {
        assert_eq!(classify(false, "Vice Regal", "hotel l1"), 1 << 5);
        assert_eq!(classify(false, "Mall", "#clothes #food retail"), 1 << 6 | 1 << 8);
        assert_eq!(classify(false, "Stop", "#metromover"), 1 << 14);
        assert_eq!(classify(false, "Statue", "#sculpture"), 1 << 16);
    }

    #[test]
    fn untagged_places_fall_back_by_name() {
        assert_eq!(classify(false, "Bridge", "residential"), 1 << OTHER);
        assert_eq!(classify(false, "", ""), 1 << UNNAMED);
        assert_eq!(classify(false, "", "#gas"), 1 << 3);
        assert_eq!(classify(true, "Safe", "safe verified"), 1 << SAFES);
    }

    #[test]
    fn baked_catalogue_is_complete_and_inside_the_map() {
        let places = load();
        assert_eq!(places.len(), 5742 + 114);
        assert_eq!(places.iter().filter(|p| !p.has_position() && !p.is_safe()).count(), 94);
        assert_eq!(places.iter().filter(|p| !p.has_position() && p.is_safe()).count(), 15);
        assert_eq!(places.iter().filter(|p| p.is_safe()).count(), 114);
        assert!(places.iter().all(|p| p.types != 0 && !p.id.is_empty()));
        for t in 0..SAFES {
            assert!(places.iter().any(|p| p.types >> t & 1 == 1), "no place of type {}", TYPES[t].name[0]);
        }
        let first = &places[0];
        assert_eq!((first.id, first.name, first.region), ("L1", "Vice Regal Hotel", "Washington Beach, Vice Beach"));
        // A handful of community pins sit just off the southern map edge; nothing is far outside.
        assert!(places.iter().filter(|p| p.has_position()).all(|p| p.x > WEST && p.x < EAST && p.y > SOUTH - 500.0 && p.y < NORTH));
    }

    #[test]
    fn safes_carry_their_code_separately() {
        let places = load();
        let safe = places.iter().find(|p| p.id == "brooks-boatworks").unwrap();
        assert_eq!(safe.fields[2], "6823");
        assert!(!safe.name.contains("6823"));
    }
}
