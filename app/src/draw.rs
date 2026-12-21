//! Display list: every frame is a flat run of quads that one shader resolves into either
//! an analytically anti-aliased rounded rectangle or a distance-field glyph (text and icons).

use crate::geom::Rect;
use std::borrow::Cow;

/// 0xRRGGBBAA.
pub type Color = u32;

pub const fn opaque(rgb: u32) -> Color {
    rgb << 8 | 0xff
}

pub const fn alpha(color: Color, a: f32) -> Color {
    color & !0xff | ((color & 0xff) as f32 * a) as u32
}

#[derive(Clone, Copy)]
pub struct Glyph {
    /// Atlas rectangle in texels and the same rectangle relative to the pen, in px at `Font::em`.
    atlas: Rect,
    left: f32,
    top: f32,
    advance: f32,
}

/// The baked glyph atlas (format documented in `bake/src/sdf.rs`).
pub struct Font {
    pub atlas: &'static [u8],
    pub atlas_size: (u32, u32),
    glyphs: Vec<(u32, Glyph)>,
    em: f32,
    spread: f32,
}

impl Font {
    pub fn load() -> Self {
        let bytes: &'static [u8] = include_bytes!("../../baked/glyphs.bin");
        let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let f32_at = |i: usize| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let u16_at = |i: usize| u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap()) as f32;
        let count = u32_at(8) as usize;
        let glyphs = (0..count)
            .map(|g| {
                let i = 28 + g * 24;
                let atlas = Rect::new(u16_at(i + 4), u16_at(i + 6), u16_at(i + 8), u16_at(i + 10));
                (u32_at(i), Glyph { atlas, left: f32_at(i + 12), top: f32_at(i + 16), advance: f32_at(i + 20) })
            })
            .collect();
        Self { atlas: &bytes[28 + count * 24..], atlas_size: (u32_at(0), u32_at(4)), glyphs, em: f32_at(12), spread: f32_at(16) }
    }

    fn glyph(&self, c: char) -> Glyph {
        let find = |c: char| self.glyphs.binary_search_by_key(&(c as u32), |g| g.0).ok();
        self.glyphs[find(c).or(find('?')).expect("the atlas always holds '?'")].1
    }

    pub fn width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.glyph(c).advance).sum::<f32>() * size / self.em
    }

    /// Greedy word wrap; a single word wider than `max_width` keeps its own line.
    pub fn wrap<'t>(&self, text: &'t str, size: f32, max_width: f32) -> Vec<&'t str> {
        let mut lines = Vec::new();
        let (mut start, mut end) = (0, 0);
        for word in text.split(' ') {
            let word_start = word.as_ptr() as usize - text.as_ptr() as usize;
            let word_end = word_start + word.len();
            if end > start && self.width(&text[start..word_end], size) > max_width {
                lines.push(&text[start..end]);
                start = word_start;
            }
            end = word_end;
        }
        if end > start {
            lines.push(&text[start..end]);
        }
        lines
    }

    /// Cuts `text` so it fits `max_width`, marking the cut with an ellipsis.
    pub fn fit<'t>(&self, text: &'t str, size: f32, max_width: f32) -> Cow<'t, str> {
        if self.width(text, size) <= max_width {
            return Cow::Borrowed(text);
        }
        let mut cut = String::new();
        for c in text.chars() {
            if self.width(&cut, size) + self.width("…", size) + self.glyph(c).advance * size / self.em > max_width {
                break;
            }
            cut.push(c);
        }
        Cow::Owned(cut.trim_end().to_string() + "…")
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pub pos: [f32; 2],
    /// Glyph: atlas texel. Rectangle: px offset from its centre.
    pub uv: [f32; 2],
    /// Glyph: [distance range in screen px, outline bias, -1]. Rectangle: [half width, half height, corner radius].
    pub shape: [f32; 3],
    pub color: [u8; 4],
}

pub struct Draw<'f> {
    pub font: &'f Font,
    pub verts: Vec<Vertex>,
    /// Scissor changes: from this vertex on, clip to the rectangle (or not at all).
    pub clips: Vec<(usize, Option<Rect>)>,
}

impl<'f> Draw<'f> {
    pub fn new(font: &'f Font) -> Self {
        Self { font, verts: Vec::new(), clips: Vec::new() }
    }

    pub fn clip(&mut self, to: Option<Rect>) {
        self.clips.push((self.verts.len(), to));
    }

    fn quad(&mut self, r: Rect, uv: Rect, shape: [f32; 3], color: Color) {
        let color = color.to_be_bytes();
        let corner = |cx: f32, cy: f32| Vertex { pos: [r.x + r.w * cx, r.y + r.h * cy], uv: [uv.x + uv.w * cx, uv.y + uv.h * cy], shape, color };
        let (a, b, c, d) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0));
        self.verts.extend([a, b, c, a, c, d]);
    }

    /// Filled rectangle with rounded corners.
    pub fn rect(&mut self, r: Rect, radius: f32, color: Color) {
        let grown = r.inset(-1.0); // room for the anti-aliased edge
        let local = Rect::new(-grown.w / 2.0, -grown.h / 2.0, grown.w, grown.h);
        self.quad(grown, local, [r.w / 2.0, r.h / 2.0, radius.min(r.w / 2.0).min(r.h / 2.0)], color);
    }

    pub fn circle(&mut self, (x, y): (f32, f32), radius: f32, color: Color) {
        self.rect(Rect::new(x - radius, y - radius, 2.0 * radius, 2.0 * radius), radius, color);
    }

    fn glyph(&mut self, g: Glyph, x: f32, baseline: f32, size: f32, bias: f32, color: Color) {
        let k = size / self.font.em;
        let on_screen = Rect::new(x + g.left * k, baseline + g.top * k, g.atlas.w * k, g.atlas.h * k);
        self.quad(on_screen, g.atlas, [2.0 * self.font.spread * k, bias, -1.0], color);
    }

    /// Icon glyph centred on a point.
    pub fn icon(&mut self, (x, y): (f32, f32), size: f32, color: Color, icon: char) {
        let g = self.font.glyph(icon);
        let k = size / self.font.em;
        self.glyph(g, x - (g.left + g.atlas.w / 2.0) * k, y - (g.top + g.atlas.h / 2.0) * k, size, 0.0, color);
    }

    fn run(&mut self, mut x: f32, baseline: f32, size: f32, bias: f32, color: Color, text: &str) {
        for c in text.chars() {
            let g = self.font.glyph(c);
            if c != ' ' {
                self.glyph(g, x, baseline, size, bias, color);
            }
            x += g.advance * size / self.font.em;
        }
    }

    /// One line of text, vertically centred on `y`. `align` 0 starts at `x`, 0.5 centres, 1 ends there.
    pub fn text(&mut self, (x, y): (f32, f32), align: f32, size: f32, color: Color, text: &str) {
        let x = x - self.font.width(text, size) * align;
        self.run(x, y + size * 0.35, size, 0.0, color, text);
    }

    /// Text with a contrasting outline, for labels on top of the map.
    pub fn outlined(&mut self, at: (f32, f32), align: f32, size: f32, color: Color, outline: Color, text: &str) {
        let x = at.0 - self.font.width(text, size) * align;
        self.run(x, at.1 + size * 0.35, size, 0.3, outline, text);
        self.run(x, at.1 + size * 0.35, size, 0.0, color, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_holds_text_accents_and_icons() {
        let font = Font::load();
        assert_eq!(font.atlas.len(), (font.atlas_size.0 * font.atlas_size.1) as usize);
        let has = |c: char| font.glyphs.binary_search_by_key(&(c as u32), |g| g.0).is_ok();
        assert!("AZaz09 ?äöüÄÖÜßéñā…".chars().all(has));
        assert!([crate::icons::SAFE, crate::icons::MAGNIFY, crate::icons::PIN].into_iter().all(has));
        // Unknown characters fall back to '?' instead of panicking.
        assert_eq!(font.width("\u{4e2d}", 20.0), font.width("?", 20.0));
    }

    #[test]
    fn width_scales_with_size() {
        let font = Font::load();
        let w = font.width("Leonida", 20.0);
        assert!(w > 40.0 && w < 80.0, "{w}");
        assert!((font.width("Leonida", 40.0) - 2.0 * w).abs() < 0.01);
    }

    #[test]
    fn wrap_breaks_at_spaces_and_loses_no_word() {
        let font = Font::load();
        let text = "Office safe upstairs, near the pool table, inside the waterfront boat yard";
        let lines = font.wrap(text, 16.0, 150.0);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|l| font.width(l, 16.0) <= 150.0));
        assert_eq!(lines.join(" "), text);
        assert_eq!(font.wrap("Supercalifragilistic", 16.0, 10.0), ["Supercalifragilistic"]);
        assert!(font.wrap("", 16.0, 100.0).is_empty());
    }

    #[test]
    fn fit_cuts_with_an_ellipsis_only_when_needed() {
        let font = Font::load();
        assert_eq!(font.fit("Bar", 16.0, 200.0), "Bar");
        let cut = font.fit("Ningyo Authentic American Sushi", 16.0, 90.0);
        assert!(cut.ends_with('…') && font.width(&cut, 16.0) <= 90.0, "{cut}");
    }

    #[test]
    fn shapes_emit_two_triangles_and_clips_mark_their_start() {
        let font = Font::load();
        let mut draw = Draw::new(&font);
        draw.rect(Rect::new(0.0, 0.0, 10.0, 10.0), 3.0, 0xff0000ff);
        draw.clip(Some(Rect::new(0.0, 0.0, 5.0, 5.0)));
        draw.text((0.0, 0.0), 0.0, 16.0, 0xffffffff, "a b");
        assert_eq!(draw.verts.len(), 6 + 2 * 6);
        assert_eq!(draw.clips, [(6, Some(Rect::new(0.0, 0.0, 5.0, 5.0)))]);
        assert_eq!(draw.verts[0].color, [0xff, 0, 0, 0xff]);
    }
}
