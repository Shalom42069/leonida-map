//! ETC2 RGB8 block encoder (ETC1 individual/differential + ETC2 T and H modes).
//!
//! The basemap is a class map: almost every 4x4 block is either flat or holds two
//! colours (coast, road on grass). ETC1 handles the first, T/H the second, so the
//! planar mode is not needed. Bit layouts follow the Khronos data format spec §ETC2.

pub type Px = [i32; 3];
pub type Block = [Px; 16]; // row-major: index = y * 4 + x

const TABLES: [[i32; 2]; 8] =
    [[2, 8], [5, 17], [9, 29], [13, 42], [18, 60], [24, 80], [33, 106], [47, 183]];
const DISTANCES: [i32; 8] = [3, 6, 11, 16, 23, 32, 41, 64];
/// ETC1 error below which a block is accepted without trying T/H (about 1.4 levels RMS).
const GOOD_ENOUGH: u32 = 96;

fn dist2(a: Px, b: Px) -> u32 {
    (0..3).map(|c| ((a[c] - b[c]) * (a[c] - b[c])) as u32).sum()
}

fn shifted(c: Px, d: i32) -> Px {
    c.map(|v| (v + d).clamp(0, 255))
}

fn expand4(c: Px) -> Px {
    c.map(|v| v * 17)
}

fn expand5(c: Px) -> Px {
    c.map(|v| (v << 3) | (v >> 2))
}

fn quantize(c: Px, levels: i32) -> Px {
    c.map(|v| (v * levels + 127) / 255)
}

/// Bit position of pixel `p` (row-major) in the selector words: ETC orders pixels column-major.
fn selector_bit(p: usize) -> usize {
    (p % 4) * 4 + p / 4
}

/// Picks the nearest of four paint colours for every pixel in `pixels`.
/// Returns the summed error and the 32 selector bits (msb plane in bits 16.., lsb plane in bits 0..).
fn paint(block: &Block, pixels: impl Iterator<Item = usize>, paints: [Px; 4]) -> (u32, u32) {
    let (mut err, mut bits) = (0, 0);
    for p in pixels {
        let (e, i) = (0..4).map(|i| (dist2(block[p], paints[i]), i as u32)).min().unwrap();
        err += e;
        bits |= (i >> 1) << (16 + selector_bit(p)) | (i & 1) << selector_bit(p);
    }
    (err, bits)
}

/// The eight pixels of sub-block `half` (0 or 1); `flip` splits top/bottom instead of left/right.
fn half_pixels(flip: bool, half: usize) -> impl Iterator<Item = usize> + Clone {
    (0..16).filter(move |p| (if flip { p / 8 } else { p % 4 / 2 }) == half)
}

fn etc1(block: &Block) -> (u32, u64) {
    let mut best = (u32::MAX, 0);
    for flip in [false, true] {
        let avg = [0, 1].map(|half| {
            let sum = half_pixels(flip, half).fold([0; 3], |s, p| [0, 1, 2].map(|c| s[c] + block[p][c]));
            sum.map(|v| (v + 4) / 8)
        });
        let (q0, q1) = (quantize(avg[0], 31), quantize(avg[1], 31));
        let delta = [0, 1, 2].map(|c| q1[c] - q0[c]);
        let differential = delta.iter().all(|d| (-4..=3).contains(d));
        let (bases, mut hi) = if differential {
            let bits = (0..3).fold(0u32, |b, c| b | (q0[c] as u32) << (27 - 8 * c) | (delta[c] as u32 & 7) << (24 - 8 * c));
            ([expand5(q0), expand5(q1)], bits | 2)
        } else {
            let (i0, i1) = (quantize(avg[0], 15), quantize(avg[1], 15));
            let bits = (0..3).fold(0u32, |b, c| b | (i0[c] as u32) << (28 - 8 * c) | (i1[c] as u32) << (24 - 8 * c));
            ([expand4(i0), expand4(i1)], bits)
        };
        hi |= flip as u32;
        let (mut err, mut lo) = (0, 0);
        for half in 0..2 {
            let (e, table, bits) = (0..8)
                .map(|t| {
                    let [small, large] = TABLES[t];
                    let paints = [small, large, -small, -large].map(|m| shifted(bases[half], m));
                    let (e, bits) = paint(block, half_pixels(flip, half), paints);
                    (e, t as u32, bits)
                })
                .min()
                .unwrap();
            err += e;
            lo |= bits;
            hi |= table << (5 - 3 * half);
        }
        best = best.min((err, (hi as u64) << 32 | lo as u64));
    }
    best
}

/// Two representative colours (4 bits per channel) from a luminance-seeded 2-means.
fn two_colours(block: &Block) -> [Px; 2] {
    let luma = |p: &Px| p[0] * 2 + p[1] * 5 + p[2];
    let mut c = [*block.iter().min_by_key(|p| luma(p)).unwrap(), *block.iter().max_by_key(|p| luma(p)).unwrap()];
    for _ in 0..3 {
        let mut sum = [[0; 4]; 2];
        for p in block {
            let k = (dist2(*p, c[1]) < dist2(*p, c[0])) as usize;
            sum[k] = [sum[k][0] + p[0], sum[k][1] + p[1], sum[k][2] + p[2], sum[k][3] + 1];
        }
        for k in 0..2 {
            if sum[k][3] > 0 {
                c[k] = [0, 1, 2].map(|i| sum[k][i] / sum[k][3]);
            }
        }
    }
    c.map(|c| quantize(c, 15))
}

fn pack444(c: Px) -> u32 {
    (c[0] << 8 | c[1] << 4 | c[2]) as u32
}

fn t_mode(block: &Block, [a, b]: [Px; 2]) -> (u32, u64) {
    let mut best = (u32::MAX, 0);
    for (c1, c2) in [(a, b), (b, a)] {
        let (e1, e2) = (expand4(c1), expand4(c2));
        for (di, d) in DISTANCES.into_iter().enumerate() {
            let (err, lo) = paint(block, 0..16, [e1, shifted(e2, d), e2, shifted(e2, -d)]);
            let (r_hi, r_lo) = ((c1[0] >> 2) as u32, (c1[0] & 3) as u32);
            // Force the 5-bit red + 3-bit delta of the differential layout to overflow: that selects T.
            let overflow = if r_hi + r_lo < 4 { 1 << 26 } else { 7 << 29 };
            let hi = overflow | r_hi << 27 | r_lo << 24 | (c1[1] as u32) << 20 | (c1[2] as u32) << 16
                | pack444(c2) << 4 | (di as u32 >> 1) << 2 | 2 | (di as u32 & 1);
            best = best.min((err, (hi as u64) << 32 | lo as u64));
        }
    }
    best
}

fn h_mode(block: &Block, [a, b]: [Px; 2]) -> (u32, u64) {
    let mut best = (u32::MAX, 0);
    for (di, d) in DISTANCES.into_iter().enumerate() {
        // The lowest distance bit is not stored: it is the order of the two base colours.
        let (c1, c2) = if (pack444(a) >= pack444(b)) == (di & 1 == 1) { (a, b) } else { (b, a) };
        if c1 == c2 && di & 1 == 0 {
            continue;
        }
        let (e1, e2) = (expand4(c1), expand4(c2));
        let (err, lo) = paint(block, 0..16, [shifted(e1, d), shifted(e1, -d), shifted(e2, d), shifted(e2, -d)]);
        let [r1, g1, b1] = c1.map(|v| v as u32);
        // Red must not overflow, green must: that selects H.
        let red_pad = (g1 >> 3) << 31;
        let green_overflow = if ((g1 & 1) << 1 | b1 >> 3) + (b1 >> 1 & 3) < 4 { 1 << 18 } else { 7 << 21 };
        let hi = red_pad | green_overflow | r1 << 27 | (g1 >> 1) << 24 | (g1 & 1) << 20 | (b1 >> 3) << 19 | (b1 & 7) << 15
            | pack444(c2) << 3 | (di as u32 >> 2) << 2 | 2 | (di as u32 >> 1 & 1);
        best = best.min((err, (hi as u64) << 32 | lo as u64));
    }
    best
}

/// Encodes one 4x4 block; returns the 8 bytes in stream order.
pub fn encode(block: &Block) -> [u8; 8] {
    let mut best = etc1(block);
    if best.0 > GOOD_ENOUGH {
        let colours = two_colours(block);
        best = best.min(t_mode(block, colours)).min(h_mode(block, colours));
    }
    best.1.to_be_bytes()
}

/// Encodes an RGB8 image (any size; edge pixels are repeated into partial blocks).
pub fn encode_image(rgb: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w.div_ceil(4) * h.div_ceil(4) * 8);
    let mut flat_cache: Option<(Px, [u8; 8])> = None;
    for by in (0..h).step_by(4) {
        for bx in (0..w).step_by(4) {
            let block: Block = std::array::from_fn(|p| {
                let i = ((by + p / 4).min(h - 1) * w + (bx + p % 4).min(w - 1)) * 3;
                [rgb[i] as i32, rgb[i + 1] as i32, rgb[i + 2] as i32]
            });
            let flat = block.iter().all(|p| *p == block[0]);
            let bytes = match flat_cache {
                Some((colour, bytes)) if flat && colour == block[0] => bytes,
                _ => encode(&block),
            };
            if flat {
                flat_cache = Some((block[0], bytes));
            }
            out.extend_from_slice(&bytes);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference decoder written from the spec's decoding rules (mode detection by overflow).
    fn decode(bytes: [u8; 8]) -> (Block, &'static str) {
        let v = u64::from_be_bytes(bytes);
        let (hi, lo) = ((v >> 32) as u32, v as u32);
        let selector = |p: usize| (lo >> (16 + selector_bit(p)) & 1) << 1 | lo >> selector_bit(p) & 1;
        let field = |shift: u32, bits: u32| (hi >> shift & ((1 << bits) - 1)) as i32;
        let signed3 = |shift: u32| (field(shift, 3) ^ 4) - 4;
        let two_base = |paints: [Px; 4], mode| (std::array::from_fn(|p| paints[selector(p) as usize]), mode);
        if hi & 2 != 0 {
            let sums = [27, 19, 11].map(|s| field(s, 5) + signed3(s - 3));
            if !(0..32).contains(&sums[0]) {
                let c1 = expand4([field(27, 2) << 2 | field(24, 2), field(20, 4), field(16, 4)]);
                let c2 = expand4([field(12, 4), field(8, 4), field(4, 4)]);
                let d = DISTANCES[(field(2, 2) << 1 | field(0, 1)) as usize];
                return two_base([c1, shifted(c2, d), c2, shifted(c2, -d)], "T");
            }
            if !(0..32).contains(&sums[1]) {
                let c1 = [field(27, 4), field(24, 3) << 1 | field(20, 1), field(19, 1) << 3 | field(15, 3)];
                let c2 = [field(11, 4), field(7, 4), field(3, 4)];
                let d = DISTANCES[(field(2, 1) << 2 | field(0, 1) << 1 | (pack444(c1) >= pack444(c2)) as i32) as usize];
                let (e1, e2) = (expand4(c1), expand4(c2));
                return two_base([shifted(e1, d), shifted(e1, -d), shifted(e2, d), shifted(e2, -d)], "H");
            }
            assert!((0..32).contains(&sums[2]), "planar mode is never emitted");
        }
        let bases = if hi & 2 != 0 {
            let b0 = [27, 19, 11].map(|s| field(s, 5));
            let b1 = [27, 19, 11].map(|s| field(s, 5) + signed3(s - 3));
            [expand5(b0), expand5(b1)]
        } else {
            [expand4([28, 20, 12].map(|s| field(s, 4))), expand4([24, 16, 8].map(|s| field(s, 4)))]
        };
        let flip = hi & 1 != 0;
        let block = std::array::from_fn(|p| {
            let half = if flip { p / 8 } else { p % 4 / 2 };
            let [small, large] = TABLES[field(5 - 3 * half as u32, 3) as usize];
            shifted(bases[half], [small, large, -small, -large][selector(p) as usize])
        });
        (block, "ETC1")
    }

    fn rms(a: &Block, b: &Block) -> f64 {
        (a.iter().zip(b).map(|(p, q)| dist2(*p, *q)).sum::<u32>() as f64 / 48.0).sqrt()
    }

    const WATER: Px = [60, 104, 125];
    const SAND: Px = [229, 219, 181];
    const GRASS: Px = [168, 180, 124];
    const ROAD: Px = [249, 241, 219];

    #[test]
    fn flat_blocks_are_near_exact() {
        for colour in [WATER, SAND, GRASS, ROAD, [0, 0, 0], [255, 255, 255]] {
            let block = [colour; 16];
            assert!(rms(&block, &decode(encode(&block)).0) < 3.0, "{colour:?}");
        }
    }

    #[test]
    fn two_colour_blocks_keep_both_hues() {
        // A diagonal coastline and a thin road: the cases ETC1 alone smears.
        for (a, b) in [(WATER, SAND), (GRASS, ROAD), (WATER, GRASS)] {
            let diagonal: Block = std::array::from_fn(|p| if p % 4 + p / 4 < 4 { a } else { b });
            let stripe: Block = std::array::from_fn(|p| if p % 4 == 1 { b } else { a });
            for block in [diagonal, stripe] {
                let (decoded, mode) = decode(encode(&block));
                assert!(rms(&block, &decoded) < 9.0, "{a:?}/{b:?} via {mode}: {}", rms(&block, &decoded));
            }
        }
    }

    #[test]
    fn gradients_stay_smooth() {
        let block: Block = std::array::from_fn(|p| shifted(WATER, (p % 4 + p / 4) as i32 * 3));
        assert!(rms(&block, &decode(encode(&block)).0) < 4.0);
    }

    #[test]
    fn t_and_h_bit_layouts_round_trip_for_every_base_colour() {
        // Exhaustive over the first colour, which carries the mode-selecting overflow bits.
        let c2 = [3, 9, 12];
        for packed in 0..4096 {
            let c1 = [packed >> 8, packed >> 4 & 15, packed & 15];
            let block: Block = std::array::from_fn(|p| if p < 5 { expand4(c1) } else { expand4(c2) });
            let (decoded, mode) = decode(t_mode(&block, [c1, c2]).1.to_be_bytes());
            assert_eq!((mode, decoded), ("T", block), "T {c1:?}");
            if c1 != c2 {
                let (decoded, mode) = decode(h_mode(&block, [c1, c2]).1.to_be_bytes());
                assert_eq!(mode, "H", "H {c1:?}");
                assert!(rms(&block, &decoded) <= 3.0, "H {c1:?}");
            }
        }
    }

    #[test]
    fn image_encoder_pads_partial_blocks() {
        let rgb: Vec<u8> = (0..5 * 6).flat_map(|_| [10u8, 200, 90]).collect();
        assert_eq!(encode_image(&rgb, 5, 6).len(), 2 * 2 * 8);
    }
}
