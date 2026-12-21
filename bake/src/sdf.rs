//! Bakes text and icon glyphs into one signed-distance-field atlas.
//!
//! Layout of `glyphs.bin` (little endian):
//!   u32 atlas_w, u32 atlas_h, u32 glyph_count, f32 em, f32 spread, f32 ascent, f32 descent
//!   glyph_count x { u32 code point, u16 x, y, w, h (atlas rect), f32 left, f32 top, f32 advance }
//!   atlas_w * atlas_h distance bytes (128 = outline, 255 = `spread` px inside)
//! `left`/`top` place the rect relative to the pen on the baseline; all lengths are px at `em`.

use fontdue::Font;

const EM: f32 = 40.0;
const SPREAD: i32 = 5;
/// Glyphs are rasterised this many times larger, then measured down to the atlas resolution.
const SUPER: i32 = 4;
const ATLAS_W: usize = 1024;

struct Glyph {
    code: char,
    w: usize,
    h: usize,
    left: f32,
    top: f32,
    advance: f32,
    field: Vec<u8>,
}

fn glyph(font: &Font, code: char) -> Glyph {
    let (m, coverage) = font.rasterize(code, EM * SUPER as f32);
    let (cw, ch) = (m.width as i32, m.height as i32);
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < cw && y < ch && coverage[(y * cw + x) as usize] >= 128;
    let (w, h) = ((cw + SUPER - 1) / SUPER + 2 * SPREAD, (ch + SUPER - 1) / SUPER + 2 * SPREAD);
    let reach = SPREAD * SUPER;
    let mut field = Vec::with_capacity((w * h) as usize);
    for j in 0..h {
        for i in 0..w {
            let (x, y) = ((i - SPREAD) * SUPER + SUPER / 2, (j - SPREAD) * SUPER + SUPER / 2);
            let here = inside(x, y);
            let mut nearest = reach * reach;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    if dx * dx + dy * dy < nearest && inside(x + dx, y + dy) != here {
                        nearest = dx * dx + dy * dy;
                    }
                }
            }
            let distance = (nearest as f32).sqrt() / reach as f32; // 0..1 over the spread
            field.push((127.5 + 127.5 * if here { distance } else { -distance }) as u8);
        }
    }
    Glyph {
        code,
        w: w as usize,
        h: h as usize,
        left: m.xmin as f32 / SUPER as f32 - SPREAD as f32,
        top: -(m.ymin + ch) as f32 / SUPER as f32 - SPREAD as f32,
        advance: m.advance_width / SUPER as f32,
        field,
    }
}

pub fn bake(text_font: &[u8], icon_font: &[u8], text: impl Iterator<Item = char>, icons: impl Iterator<Item = char>) -> Vec<u8> {
    let load = |bytes| Font::from_bytes(bytes, fontdue::FontSettings::default()).expect("font");
    let (text_font, icon_font) = (load(text_font), load(icon_font));
    let mut glyphs: Vec<Glyph> = text.filter(|c| text_font.has_glyph(*c)).map(|c| glyph(&text_font, c)).collect();
    for code in icons {
        assert!(icon_font.has_glyph(code), "icon U+{:X} is not in the icon font", code as u32);
        glyphs.push(glyph(&icon_font, code));
    }

    // Shelf packing, tallest first.
    let mut order: Vec<usize> = (0..glyphs.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(glyphs[i].h));
    let mut position = vec![(0, 0); glyphs.len()];
    let (mut x, mut y, mut shelf) = (0, 0, 0);
    for i in order {
        if x + glyphs[i].w > ATLAS_W {
            (x, y, shelf) = (0, y + shelf, 0);
        }
        position[i] = (x, y);
        x += glyphs[i].w;
        shelf = shelf.max(glyphs[i].h);
    }
    let atlas_h = y + shelf;
    let mut atlas = vec![0u8; ATLAS_W * atlas_h];
    for (g, &(x, y)) in glyphs.iter().zip(&position) {
        for row in 0..g.h {
            atlas[(y + row) * ATLAS_W + x..][..g.w].copy_from_slice(&g.field[row * g.w..][..g.w]);
        }
    }

    let line = text_font.horizontal_line_metrics(EM).expect("line metrics");
    let mut out = Vec::new();
    for v in [ATLAS_W as u32, atlas_h as u32, glyphs.len() as u32] {
        out.extend(v.to_le_bytes());
    }
    for v in [EM, SPREAD as f32, line.ascent, -line.descent] {
        out.extend(v.to_le_bytes());
    }
    let mut table: Vec<_> = glyphs.iter().zip(&position).collect();
    table.sort_by_key(|(g, _)| g.code);
    for (g, &(x, y)) in table {
        out.extend((g.code as u32).to_le_bytes());
        for v in [x, y, g.w, g.h] {
            out.extend((v as u16).to_le_bytes());
        }
        for v in [g.left, g.top, g.advance] {
            out.extend(v.to_le_bytes());
        }
    }
    out.extend(atlas);
    out
}
