//! The map itself: view transform, basemap tiles and marker clustering.
//!
//! World space is the basemap square in game units with the origin at its north-west corner
//! and y pointing down, so it maps to the screen without flipping.

use crate::data::{NORTH, SIZE, WEST};
use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, Vec2, pos2};
use std::collections::HashMap;

pub const TILE: f32 = 256.0;
/// Deepest tile level: 2^5 tiles of 256 px = 8192 px for the 10000 px source.
pub const MAX_LEVEL: u8 = 5;
/// Screen points per game unit at the closest zoom.
const MAX_SCALE: f32 = 1.5;
/// The part of the basemap that holds land; the rest is open sea and a dark border.
const LAND: Rect = Rect { min: pos2(6000.0, 2200.0), max: pos2(18600.0, 19600.0) };

pub fn world(game: [f32; 2]) -> Pos2 {
    pos2(game[0] - WEST, NORTH - game[1])
}

pub fn game(world: Pos2) -> [f32; 2] {
    [world.x + WEST, NORTH - world.y]
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    /// World point shown at the centre of the screen.
    pub center: Pos2,
    /// Screen points per game unit; 0 until the first frame fits the land to the screen.
    pub scale: f32,
}

impl Default for View {
    fn default() -> Self {
        View { center: LAND.center(), scale: 0.0 }
    }
}

impl View {
    fn min_scale(rect: Rect) -> f32 {
        rect.width().min(rect.height()) / SIZE
    }

    pub fn at_max_zoom(&self) -> bool {
        self.scale >= MAX_SCALE * 0.99
    }

    pub fn to_screen(&self, rect: Rect, world: Pos2) -> Pos2 {
        rect.center() + (world - self.center) * self.scale
    }

    pub fn to_world(&self, rect: Rect, screen: Pos2) -> Pos2 {
        self.center + (screen - rect.center()) / self.scale
    }

    pub fn pan(&mut self, screen_delta: Vec2) {
        self.center -= screen_delta / self.scale;
    }

    /// Zooms by `factor`, keeping the world point under `anchor` where it is.
    pub fn zoom(&mut self, rect: Rect, anchor: Pos2, factor: f32) {
        let fixed = self.to_world(rect, anchor);
        self.scale = (self.scale * factor).clamp(Self::min_scale(rect), MAX_SCALE);
        self.center = fixed - (anchor - rect.center()) / self.scale;
    }

    /// Centres on a world point, zooming in to at least `scale`.
    pub fn focus(&mut self, world: Pos2, scale: f32) {
        self.center = world;
        self.scale = self.scale.max(scale).min(MAX_SCALE);
    }

    /// Keeps scale and centre valid for the current screen; call once per frame.
    pub fn clamp(&mut self, rect: Rect) {
        if self.scale == 0.0 {
            self.scale = (rect.size() / LAND.size()).min_elem();
        }
        self.scale = self.scale.clamp(Self::min_scale(rect), MAX_SCALE);
        self.center = self.center.clamp(Pos2::ZERO, pos2(SIZE, SIZE));
    }

    /// Tile level whose pixels are at least as dense as the screen's.
    fn level(&self, pixels_per_point: f32) -> u8 {
        let map_pixels = self.scale * pixels_per_point * SIZE;
        (map_pixels / TILE).log2().ceil().clamp(0.0, MAX_LEVEL as f32) as u8
    }
}

/// Loads `tiles/{level}/{x}_{y}.jpg` on demand and paints the visible ones.
pub struct Tiles {
    read: fn(&str) -> Option<Vec<u8>>,
    cache: HashMap<(u8, u32, u32), Option<TextureHandle>>,
}

impl Tiles {
    /// Decodes per frame are capped so panning stays smooth while tiles stream in.
    const LOADS_PER_FRAME: usize = 3;
    const CACHE_LIMIT: usize = 160;

    pub fn new(read: fn(&str) -> Option<Vec<u8>>) -> Self {
        Tiles { read, cache: HashMap::new() }
    }

    fn load(&self, ctx: &egui::Context, key: (u8, u32, u32)) -> Option<TextureHandle> {
        let name = format!("tiles/{}/{}_{}.jpg", key.0, key.1, key.2);
        let rgb = image::load_from_memory(&(self.read)(&name)?).ok()?.into_rgb8();
        let size = [rgb.width() as usize, rgb.height() as usize];
        let image = egui::ColorImage::from_rgb(size, rgb.as_raw());
        Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR))
    }

    pub fn loaded(&self) -> usize {
        self.cache.values().flatten().count()
    }

    pub fn paint(&mut self, painter: &egui::Painter, rect: Rect, view: &View) {
        let ctx = painter.ctx();
        let level = view.level(ctx.pixels_per_point());
        let mut loads = 0;
        // The single level-0 tile is always painted first, so a not yet loaded tile shows a
        // blurry map instead of a hole.
        for level in [0, level].into_iter().take(if level == 0 { 1 } else { 2 }) {
            let count = 1u32 << level;
            let span = SIZE / count as f32;
            let from = view.to_world(rect, rect.min) / span;
            let to = view.to_world(rect, rect.max) / span;
            let range = |a: f32, b: f32| (a.floor().max(0.0) as u32)..(b.ceil().min(count as f32) as u32);
            for x in range(from.x, to.x) {
                for y in range(from.y, to.y) {
                    let key = (level, x, y);
                    if !self.cache.contains_key(&key) {
                        if loads == Self::LOADS_PER_FRAME {
                            ctx.request_repaint();
                            continue;
                        }
                        loads += 1;
                        let texture = self.load(ctx, key);
                        self.cache.insert(key, texture);
                    }
                    if let Some(Some(texture)) = self.cache.get(&key) {
                        let min = view.to_screen(rect, pos2(x as f32, y as f32) * span);
                        // Half a point of overlap hides seams between tiles at fractional scales.
                        let tile = Rect::from_min_size(min, Vec2::splat(span * view.scale + 0.5));
                        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        painter.image(texture.id(), tile, uv, Color32::WHITE);
                    }
                }
            }
        }
        if self.cache.len() > Self::CACHE_LIMIT {
            self.cache.retain(|key, _| key.0 == 0 || key.0 == level);
        }
    }
}

/// Places that fall into the same grid cell and are drawn as one.
#[derive(Debug, PartialEq)]
pub struct Cluster<K> {
    /// Mean world position of the members.
    pub pos: Pos2,
    pub members: Vec<K>,
}

/// Groups `(key, world position)` items on a grid of `cell` world units.
/// The grid is anchored to the world, so clusters do not jump while panning.
pub fn cluster<K>(items: impl Iterator<Item = (K, Pos2)>, cell: f32) -> Vec<Cluster<K>> {
    let mut cells: HashMap<(i32, i32), (Vec2, Vec<K>)> = HashMap::new();
    for (key, pos) in items {
        let slot = cells.entry(((pos.x / cell) as i32, (pos.y / cell) as i32)).or_default();
        slot.0 += pos.to_vec2();
        slot.1.push(key);
    }
    cells
        .into_values()
        .map(|(sum, members)| Cluster { pos: (sum / members.len() as f32).to_pos2(), members })
        .collect()
}

/// Grid cell size in world units for clusters about `points` wide on screen.
/// Snapped to powers of two so the grid only changes at discrete zoom steps.
pub fn cluster_cell(view: &View, points: f32) -> f32 {
    2f32.powf((points / view.scale).log2().ceil())
}

/// World rectangle visible in `rect`, grown by `margin` screen points.
pub fn visible_world(view: &View, rect: Rect, margin: f32) -> Rect {
    let rect = rect.expand(margin);
    Rect::from_min_max(view.to_world(rect, rect.min), view.to_world(rect, rect.max))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(400.0, 800.0))
    }

    #[test]
    fn game_and_world_coordinates_round_trip() {
        assert_eq!(world([WEST, NORTH]), Pos2::ZERO);
        assert_eq!(world([WEST + SIZE, NORTH - SIZE]), pos2(SIZE, SIZE));
        assert_eq!(game(world([1409.5, 2803.25])), [1409.5, 2803.25]);
    }

    #[test]
    fn zoom_keeps_the_anchor_fixed() {
        let mut view = View { center: pos2(9000.0, 7000.0), scale: 0.1 };
        let anchor = pos2(300.0, 150.0);
        let before = view.to_world(screen(), anchor);
        view.zoom(screen(), anchor, 3.0);
        let after = view.to_world(screen(), anchor);
        assert!((before - after).length() < 0.01, "{before:?} vs {after:?}");
        assert!((view.scale - 0.3).abs() < 1e-6);
    }

    #[test]
    fn view_is_clamped_to_the_map() {
        let mut view = View::default();
        view.clamp(screen());
        assert_eq!(view.scale, 400.0 / LAND.width()); // starts fitted to the land
        view.zoom(screen(), pos2(0.0, 0.0), 1e-9);
        assert_eq!(view.scale, 400.0 / SIZE); // and zooms out to the whole basemap
        view.zoom(screen(), pos2(0.0, 0.0), 1e9);
        assert!(view.at_max_zoom());
        view.pan(vec2(1e9, 1e9));
        view.clamp(screen());
        assert_eq!(view.center, Pos2::ZERO);
    }

    #[test]
    fn tile_level_follows_pixel_density() {
        let fit = View { center: Pos2::ZERO, scale: 400.0 / SIZE };
        assert_eq!(fit.level(1.0), 1); // 400 px wide map needs the 512 px level
        assert_eq!(fit.level(3.0), 3); // 1200 px -> 2048 px level
        assert_eq!(View { scale: 1.5, ..fit }.level(3.0), MAX_LEVEL);
    }

    #[test]
    fn clustering_groups_neighbours_and_keeps_everyone() {
        let items = [(1, pos2(10.0, 10.0)), (2, pos2(30.0, 20.0)), (3, pos2(900.0, 900.0))];
        let mut clusters = cluster(items.into_iter(), 100.0);
        clusters.sort_by_key(|c| c.members.len());
        assert_eq!(clusters.len(), 2);
        assert_eq!(clusters[0].members, [3]);
        assert_eq!(clusters[1].members, [1, 2]);
        assert_eq!(clusters[1].pos, pos2(20.0, 15.0));
        assert_eq!(cluster(items.into_iter(), 8.0).len(), 3);
    }

    #[test]
    fn cluster_cell_is_a_power_of_two() {
        let view = View { center: Pos2::ZERO, scale: 0.03 };
        assert_eq!(cluster_cell(&view, 48.0), 2048.0);
    }
}
