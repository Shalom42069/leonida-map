//! Turns the raw community data in `data/` and `fonts/` into the three files the app uses:
//!   baked/map.bin     basemap as GPU-ready ETC2 mip chains (shipped as an APK asset)
//!   baked/places.bin  places and safes as a flat string table (compiled into the binary)
//!   baked/glyphs.bin  distance-field glyph atlas (compiled into the binary)

mod etc2;
mod sdf;

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// The 10000 px basemap is stored as 2x2 textures of 5000 px so no texture exceeds
/// what a GLES 3 phone GPU accepts, each with this many mip levels (5000 .. 625 px).
const MAP_SIZE: usize = 10000;
const MIP_LEVELS: usize = 4;

fn halve(rgb: &[u8], size: usize) -> Vec<u8> {
    let half = size / 2;
    let mut out = Vec::with_capacity(half * half * 3);
    for y in 0..half {
        for x in 0..half {
            for c in 0..3 {
                let at = |dx: usize, dy: usize| rgb[((y * 2 + dy) * size + x * 2 + dx) * 3 + c] as u32;
                out.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
            }
        }
    }
    out
}

/// `map.bin`: "LMAP", u32 quadrant size, u32 levels, then for each quadrant (NW, NE, SW, SE)
/// its levels from largest to smallest as raw ETC2 RGB8 blocks.
fn bake_map(webp: &Path) -> Vec<u8> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::BufReader::new(std::fs::File::open(webp).expect("basemap"))).expect("webp");
    assert_eq!(decoder.dimensions(), (MAP_SIZE as u32, MAP_SIZE as u32));
    assert!(!decoder.has_alpha());
    let mut levels = vec![vec![0u8; MAP_SIZE * MAP_SIZE * 3]];
    decoder.read_image(&mut levels[0]).expect("decode basemap");
    for level in 1..MIP_LEVELS {
        levels.push(halve(&levels[level - 1], MAP_SIZE >> (level - 1)));
    }

    let quadrant = |q: usize| -> Vec<u8> {
        let mut out = Vec::new();
        for (level, rgb) in levels.iter().enumerate() {
            let (full, size) = (MAP_SIZE >> level, MAP_SIZE >> (level + 1));
            let (x0, y0) = (q % 2 * size, q / 2 * size);
            let cut: Vec<u8> = (0..size).flat_map(|y| &rgb[((y0 + y) * full + x0) * 3..][..size * 3]).copied().collect();
            out.extend(etc2::encode_image(&cut, size, size));
        }
        out
    };
    let quadrants: Vec<Vec<u8>> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4).map(|q| scope.spawn(move || quadrant(q))).collect();
        threads.into_iter().map(|t| t.join().expect("encoder thread")).collect()
    });

    let mut out = b"LMAP".to_vec();
    out.extend(((MAP_SIZE / 2) as u32).to_le_bytes());
    out.extend((MIP_LEVELS as u32).to_le_bytes());
    out.extend(quadrants.concat());
    out
}

struct Record {
    position: Option<(f64, f64)>,
    is_safe: bool,
    /// id, name, region, tags, then four free-form fields (see `write_places`).
    text: [String; 8],
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn landmarks(json: &Value) -> Vec<Record> {
    let list = json["landmarks"].as_array().expect("landmarks");
    list.iter()
        .map(|l| {
            let address = text(&l["inGameAddress"]);
            let (name, region) = address.split_once(", ").unwrap_or((&address, ""));
            let tags: Vec<&str> = l["tags"].as_array().expect("tags").iter().filter_map(Value::as_str).collect();
            Record {
                position: l["inGameCoordinates"].as_array().map(|c| (c[0].as_f64().unwrap(), c[1].as_f64().unwrap())),
                is_safe: false,
                text: [
                    text(&l["id"]),
                    if name == "?" { String::new() } else { name.to_string() },
                    region.to_string(),
                    // "//..." and "@..." tags are editor notes, not properties of the place.
                    tags.iter().filter(|t| !t.starts_with("//") && !t.starts_with('@')).copied().collect::<Vec<_>>().join(" "),
                    text(&l["realWorldAddress"]),
                    String::new(),
                    String::new(),
                    String::new(),
                ],
            }
        })
        .collect()
}

fn safes(json: &Value) -> Vec<Record> {
    let list = json["safes"].as_array().expect("safes");
    list.iter()
        .map(|s| {
            let mut codes = vec![text(&s["code"])];
            codes.extend(s["altCodes"].as_array().expect("altCodes").iter().map(text));
            let region = if s["area"].is_null() { text(&s["region"]) } else { text(&s["area"]) };
            Record {
                position: s["inGameCoordinates"]["x"].as_f64().zip(s["inGameCoordinates"]["y"].as_f64()),
                is_safe: true,
                text: [
                    text(&s["slug"]),
                    text(&s["name"]),
                    region,
                    format!("{} {}", text(&s["kind"]), text(&s["status"])),
                    text(&s["where"]),
                    text(&s["clue"]),
                    codes.join(" / "),
                    text(&s["mission"]),
                ],
            }
        })
        .collect()
}

/// `places.bin`: u32 count, then per record f32 x, f32 y (NaN = no known position),
/// u8 is_safe and eight strings, each as u16 length + UTF-8.
fn write_places(records: &[Record]) -> Vec<u8> {
    let mut out = (records.len() as u32).to_le_bytes().to_vec();
    for r in records {
        let (x, y) = r.position.unwrap_or((f64::NAN, f64::NAN));
        out.extend((x as f32).to_le_bytes());
        out.extend((y as f32).to_le_bytes());
        out.push(r.is_safe as u8);
        for s in &r.text {
            out.extend(u16::try_from(s.len()).expect("string fits u16").to_le_bytes());
            out.extend(s.as_bytes());
        }
    }
    out
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let read = |path: &str| std::fs::read(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let json = |path: &str| serde_json::from_slice::<Value>(&read(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let out = root.join("baked");
    std::fs::create_dir_all(&out).expect("baked/");

    let mut records = landmarks(&json("data/landmarks.json"));
    records.extend(safes(&json("data/safes.json")));
    std::fs::write(out.join("places.bin"), write_places(&records)).expect("places.bin");
    println!("places.bin: {} records", records.len());

    // Latin-1 plus whatever the data and the typography of the UI need.
    let mut chars: BTreeSet<char> = (' '..='~').chain('\u{a1}'..='\u{ff}').chain("…–’·→".chars()).collect();
    chars.extend(records.iter().flat_map(|r| r.text.iter()).flat_map(|s| s.chars()));
    let icon_source = String::from_utf8(read("app/src/icons.rs")).expect("icons.rs");
    let icons = icon_source.split("'\\u{").skip(1).map(|s| {
        let hex = s.split('}').next().unwrap();
        char::from_u32(u32::from_str_radix(hex, 16).expect("icon code point")).expect("icon char")
    });
    let glyphs = sdf::bake(&read("fonts/BarlowSemiCondensed-Medium.ttf"), &read("fonts/materialdesignicons.ttf"), chars.into_iter(), icons);
    std::fs::write(out.join("glyphs.bin"), &glyphs).expect("glyphs.bin");
    println!("glyphs.bin: {} bytes", glyphs.len());

    if std::env::args().any(|a| a == "--skip-map") {
        return;
    }
    let map = bake_map(&root.join("data/basemap.webp"));
    std::fs::write(out.join("map.bin"), &map).expect("map.bin");
    println!("map.bin: {} bytes", map.len());
}
