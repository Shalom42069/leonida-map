//! Builds the app's assets from a checkout of the data source:
//! `cargo run --release -p prep -- <gta6-leonida-atlas checkout> assets`
//!
//! Cuts the 10000 px basemap into a pyramid of 256 px JPEG tiles (level n has 2^n × 2^n tiles)
//! and copies the two place files unchanged.

use image::{codecs::jpeg::JpegEncoder, imageops::FilterType};
use std::{error::Error, fs, io::BufWriter, path::Path};

const TILE: u32 = 256;
const MAX_LEVEL: u32 = 5;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(source), Some(out)) = (args.next(), args.next()) else {
        return Err("usage: prep <atlas checkout> <output directory>".into());
    };
    let (source, out) = (Path::new(&source).join("public/assets"), Path::new(&out));

    fs::create_dir_all(out)?;
    for (from, to) in [
        ("street-leonida/maps/gtadb-landmarks-7c64dae.json", "landmarks.json"),
        ("street-leonida/maps/safes-bd1ba66.json", "safes.json"),
    ] {
        fs::copy(source.join(from), out.join(to))?;
    }

    let mut reader = image::ImageReader::open(source.join("gta6-leonida-atlas/basemap.webp"))?;
    reader.no_limits();
    let basemap = reader.decode()?.into_rgb8();
    for level in (0..=MAX_LEVEL).rev() {
        let count = 1 << level;
        let scaled = image::imageops::resize(&basemap, count * TILE, count * TILE, FilterType::Lanczos3);
        let dir = out.join(format!("tiles/{level}"));
        fs::create_dir_all(&dir)?;
        for x in 0..count {
            for y in 0..count {
                let tile = image::imageops::crop_imm(&scaled, x * TILE, y * TILE, TILE, TILE).to_image();
                let file = BufWriter::new(fs::File::create(dir.join(format!("{x}_{y}.jpg")))?);
                tile.write_with_encoder(JpegEncoder::new_with_quality(file, 82))?;
            }
        }
        println!("level {level}: {} tiles", count * count);
    }
    Ok(())
}
