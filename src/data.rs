//! The catalogue: place types, places from the GTADB landmark file and the safe-code file.
//! Both files are shipped unmodified (CC BY 4.0) and parsed at start-up.

use serde::Deserialize;

/// Map bounds in game units. The basemap is a square; y points north.
pub const WEST: f32 = -16000.0;
pub const NORTH: f32 = 12000.0;
pub const SIZE: f32 = 20000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Collect,
    Services,
    Shops,
    Travel,
    Sights,
}

impl Group {
    pub const ALL: [Group; 5] = [Group::Collect, Group::Services, Group::Shops, Group::Travel, Group::Sights];

    pub fn name(self) -> (&'static str, &'static str) {
        match self {
            Group::Collect => ("Sammeln & Finden", "Collect & find"),
            Group::Services => ("Dienste", "Services"),
            Group::Shops => ("Läden & Essen", "Shops & food"),
            Group::Travel => ("Unterwegs", "Travel"),
            Group::Sights => ("Sehenswertes", "Sights"),
        }
    }

    pub fn color(self) -> [u8; 3] {
        match self {
            Group::Collect => [255, 79, 163],
            Group::Services => [255, 159, 69],
            Group::Shops => [255, 209, 102],
            Group::Travel => [63, 224, 208],
            Group::Sights => [171, 130, 255],
        }
    }
}

/// A place type. Catalogue places get their types from GTADB `tags`;
/// types without tags in [`Group::Collect`] are the kinds of personal markers.
pub struct Type {
    pub id: &'static str,
    pub icon: &'static str,
    pub de: &'static str,
    pub en: &'static str,
    pub group: Group,
    pub tags: &'static [&'static str],
}

const fn ty(
    id: &'static str,
    icon: &'static str,
    de: &'static str,
    en: &'static str,
    group: Group,
    tags: &'static [&'static str],
) -> Type {
    Type { id, icon, de, en, group, tags }
}

/// At most 32 entries: a place's types are a `u32` bit set indexed by position here.
pub const TYPES: &[Type] = &[
    ty("weapon", "🔫", "Waffen", "Weapons", Group::Collect, &[]),
    ty("vehicle", "🚗", "Fahrzeuge", "Vehicles", Group::Collect, &[]),
    ty("collectible", "⭐", "Sammelobjekte", "Collectibles", Group::Collect, &[]),
    ty("animal", "🐾", "Tiere", "Animals", Group::Collect, &[]),
    ty("stunt", "🏁", "Stuntsprünge", "Stunt jumps", Group::Collect, &[]),
    ty("easter-egg", "👽", "Easter Eggs", "Easter eggs", Group::Collect, &[]),
    ty("mission", "❗", "Missionen & Aktivitäten", "Missions & activities", Group::Collect, &[]),
    ty("money", "💰", "Geld & Beute", "Money & loot", Group::Collect, &[]),
    ty("safe", "🔒", "Tresore & Codes", "Safes & codes", Group::Collect, &[]),
    ty("ammunation", "🎯", "Ammu-Nation", "Ammu-Nation", Group::Services, &["#guns"]),
    ty("modshop", "🔧", "Tuning-Werkstätten", "Mod shops", Group::Services, &["#modshop"]),
    ty("safehouse", "🏠", "Safehouses", "Safehouses", Group::Services, &["#safehouse"]),
    ty("gas", "⛽", "Tankstellen", "Gas stations", Group::Services, &["#gas"]),
    ty("police", "🚓", "Polizei", "Police", Group::Services, &["#police"]),
    ty("hotel", "🏨", "Hotels", "Hotels", Group::Services, &["hotel"]),
    ty("food", "🍔", "Essen", "Food", Group::Shops, &["#food", "restaurant"]),
    ty("bar", "🍸", "Bars", "Bars", Group::Shops, &["#bar"]),
    ty("clothing", "👕", "Kleidung", "Clothing", Group::Shops, &["#clothes", "#shoes"]),
    ty("barber", "✂", "Friseure", "Barbers", Group::Shops, &["#hair"]),
    ty("tattoo", "✒", "Tattoo-Studios", "Tattoo parlors", Group::Shops, &["#tattoos"]),
    ty("store", "🏪", "Läden", "Stores", Group::Shops, &["#supermarket", "#electronics", "#vendor"]),
    ty("airport", "✈", "Flughäfen", "Airports", Group::Travel, &["#airport"]),
    ty("marina", "⚓", "Häfen", "Marinas", Group::Travel, &["#marina"]),
    ty("transit", "🚆", "Öffentlicher Verkehr", "Public transport", Group::Travel, &["#bus", "#train", "#metro", "#metromover"]),
    ty("racetrack", "🏆", "Rennstrecken", "Race tracks", Group::Travel, &["#racetrack"]),
    ty("sight", "🗿", "Sehenswürdigkeiten", "Landmarks", Group::Sights, &["landmark", "#landmark", "#sculpture"]),
    ty("curiosity", "🔍", "Kuriositäten", "Curiosities", Group::Sights, &["#curiosity"]),
    ty("leisure", "🎾", "Freizeit & Sport", "Leisure & sport", Group::Sights, &["leisure", "#tennis"]),
];

/// Index of the safe type in [`TYPES`].
pub const SAFE: usize = 8;

/// Types a personal marker can have (everything collectable except safes, which come with data).
pub fn marker_kinds() -> impl Iterator<Item = (usize, &'static Type)> {
    TYPES.iter().enumerate().filter(|(i, t)| t.group == Group::Collect && *i != SAFE)
}

pub fn type_index(id: &str) -> Option<usize> {
    TYPES.iter().position(|t| t.id == id)
}

fn types_for_tags(tags: &[String]) -> u32 {
    TYPES
        .iter()
        .enumerate()
        .filter(|(_, t)| t.tags.iter().any(|tag| tags.iter().any(|have| have == tag)))
        .fold(0, |bits, (i, _)| bits | 1 << i)
}

/// First set type of a bit set, for the icon on the map.
pub fn first_type(types: u32) -> Option<&'static Type> {
    (types != 0).then(|| &TYPES[types.trailing_zeros() as usize])
}

#[derive(Clone, Debug)]
pub struct Safe {
    pub code: String,
    pub alt_codes: Vec<String>,
    pub clue: String,
    pub status: String,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub id: String,
    /// Empty for records whose name is unknown in the source.
    pub name: String,
    pub region: String,
    /// Game coordinates; a few records have none and are only searchable.
    pub pos: Option<[f32; 2]>,
    pub types: u32,
    pub note: String,
    pub safe: Option<Safe>,
    /// Lower-cased text the search runs against.
    pub hay: String,
}

#[derive(Deserialize)]
struct LandmarkFile {
    landmarks: Vec<Landmark>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Landmark {
    id: String,
    in_game_address: String,
    in_game_coordinates: Option<[f32; 2]>,
    real_world_address: String,
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct SafeFile {
    safes: Vec<SafeRecord>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SafeRecord {
    slug: String,
    name: String,
    code: String,
    #[serde(default)]
    alt_codes: Vec<String>,
    #[serde(default)]
    region: Option<String>,
    #[serde(rename = "where", default)]
    location: Option<String>,
    #[serde(default)]
    clue: Option<String>,
    status: String,
    in_game_coordinates: Option<Xy>,
}

#[derive(Deserialize)]
struct Xy {
    x: f32,
    y: f32,
}

fn hay(name: &str, region: &str, types: u32, tags: &[String]) -> String {
    let mut text = format!("{name} {region} {}", tags.join(" "));
    for (i, t) in TYPES.iter().enumerate() {
        if types & 1 << i != 0 {
            text.extend([" ", t.de, " ", t.en]);
        }
    }
    text.to_lowercase()
}

/// Parses the two source files into one list of places.
pub fn load(landmarks: &[u8], safes: &[u8]) -> serde_json::Result<Vec<Place>> {
    let landmarks: LandmarkFile = serde_json::from_slice(landmarks)?;
    let safes: SafeFile = serde_json::from_slice(safes)?;
    let mut places: Vec<Place> = landmarks
        .landmarks
        .into_iter()
        .map(|l| {
            // "Name, District, City"; the name is "?" when unknown.
            let (name, region) = l.in_game_address.split_once(", ").unwrap_or((&l.in_game_address, ""));
            let name = if name == "?" { "" } else { name };
            let types = types_for_tags(&l.tags);
            Place {
                hay: hay(name, region, types, &l.tags),
                id: l.id,
                name: name.to_owned(),
                region: region.to_owned(),
                pos: l.in_game_coordinates,
                types,
                note: l.real_world_address,
                safe: None,
            }
        })
        .collect();
    places.extend(safes.safes.into_iter().map(|s| {
        let region = s.region.unwrap_or_default();
        let types = 1 << SAFE;
        Place {
            hay: hay(&s.name, &region, types, &[]),
            id: format!("safe:{}", s.slug),
            name: s.name,
            region,
            pos: s.in_game_coordinates.map(|c| [c.x, c.y]),
            types,
            note: s.location.unwrap_or_default(),
            safe: Some(Safe {
                code: s.code,
                alt_codes: s.alt_codes,
                clue: s.clue.unwrap_or_default(),
                status: s.status,
            }),
        }
    }));
    Ok(places)
}

/// True when every whitespace-separated term of `query` occurs in `hay`.
pub fn matches(hay: &str, query: &str) -> bool {
    query.split_whitespace().all(|term| hay.contains(&term.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANDMARKS: &str = r##"{"landmarks":[
        {"id":"L1","inGameAddress":"Vice Regal Hotel, Washington Beach, Vice Beach","inGameCoordinates":[1409.4,2803.2],"realWorldAddress":"x","tags":["hotel"]},
        {"id":"L2","inGameAddress":"?, Ocean Beach, Vice Beach","inGameCoordinates":null,"realWorldAddress":"","tags":["#guns","#food"]}]}"##;
    const SAFES: &str = r#"{"safes":[{"slug":"boat","name":"Brooks Boatworks","code":"6823","altCodes":[],"kind":"safe","region":"Port Gellhorn","where":"Office","clue":"Map","status":"verified","inGameCoordinates":{"x":-6560,"y":3700}}]}"#;

    #[test]
    fn parses_landmarks_and_safes() {
        let places = load(LANDMARKS.as_bytes(), SAFES.as_bytes()).unwrap();
        assert_eq!(places.len(), 3);
        assert_eq!(places[0].name, "Vice Regal Hotel");
        assert_eq!(places[0].region, "Washington Beach, Vice Beach");
        assert_eq!(first_type(places[0].types).unwrap().id, "hotel");
        assert_eq!(places[1].name, "");
        assert_eq!(places[1].pos, None);
        assert_eq!(places[1].types.count_ones(), 2);
        assert_eq!(places[2].pos, Some([-6560.0, 3700.0]));
        assert_eq!(places[2].safe.as_ref().unwrap().code, "6823");
    }

    #[test]
    fn search_is_case_insensitive_and_needs_every_term() {
        let places = load(LANDMARKS.as_bytes(), SAFES.as_bytes()).unwrap();
        assert!(matches(&places[0].hay, "REGAL beach"));
        assert!(matches(&places[0].hay, "hotels"));
        assert!(!matches(&places[0].hay, "regal airport"));
        assert!(matches(&places[1].hay, "ammu"));
        assert!(matches(&places[2].hay, "tresore"));
    }

    #[test]
    fn type_table_fits_the_bit_set() {
        assert!(TYPES.len() <= 32);
        assert_eq!(TYPES[SAFE].id, "safe");
        assert_eq!(marker_kinds().count(), 8);
    }
}
