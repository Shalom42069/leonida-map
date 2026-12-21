//! Map camera: world <-> screen mapping, gestures applied as pan/zoom, fling and fly-to animation.

use crate::data::{EAST, NORTH, SOUTH};

/// West of this the basemap has no geographic content, so the camera centre stays east of it.
const LAND_WEST: f32 = -11000.0;
/// Bounding box of the islands (west, east, south, north), with a little air around them.
const LAND: [f32; 4] = [-10600.0, 3700.0, -8600.0, 9500.0];

#[derive(Clone, Debug)]
pub struct Camera {
    /// World point at the screen centre.
    pub x: f32,
    pub y: f32,
    /// Screen px per game unit.
    pub zoom: f32,
    pub size: (f32, f32),
    pub max_zoom: f32,
    /// Fling speed in px/s.
    velocity: (f32, f32),
    target: Option<(f32, f32, f32)>,
}

impl Camera {
    pub fn new(size: (f32, f32), max_zoom: f32) -> Self {
        let mut camera = Self { x: 0.0, y: 0.0, zoom: 1.0, size, max_zoom, velocity: (0.0, 0.0), target: None };
        (camera.x, camera.y, camera.zoom) = camera.overview();
        camera
    }

    /// The view that shows the whole landmass.
    pub fn overview(&self) -> (f32, f32, f32) {
        let [west, east, south, north] = LAND;
        let zoom = (self.size.0 / (east - west)).min(self.size.1 / (north - south));
        ((west + east) / 2.0, (south + north) / 2.0, zoom)
    }

    pub fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (self.size.0 / 2.0 + (x - self.x) * self.zoom, self.size.1 / 2.0 - (y - self.y) * self.zoom)
    }

    pub fn to_world(&self, (sx, sy): (f32, f32)) -> (f32, f32) {
        (self.x + (sx - self.size.0 / 2.0) / self.zoom, self.y - (sy - self.size.1 / 2.0) / self.zoom)
    }

    fn clamp(&mut self) {
        self.zoom = self.zoom.clamp(self.overview().2 * 0.8, self.max_zoom);
        self.x = self.x.clamp(LAND_WEST, EAST);
        self.y = self.y.clamp(SOUTH, NORTH);
    }

    pub fn set(&mut self, x: f32, y: f32, zoom: f32) {
        (self.x, self.y, self.zoom) = (x, y, zoom);
        self.clamp();
    }

    /// A finger starts steering: whatever was animating stops.
    pub fn grab(&mut self) {
        self.velocity = (0.0, 0.0);
        self.target = None;
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.x -= dx / self.zoom;
        self.y += dy / self.zoom;
        self.clamp();
    }

    /// Zooms by `factor`, keeping the world point under `focus` in place.
    pub fn zoom_about(&mut self, focus: (f32, f32), factor: f32) {
        let anchor = self.to_world(focus);
        self.zoom = (self.zoom * factor).clamp(self.overview().2 * 0.8, self.max_zoom);
        let moved = self.to_screen(anchor.0, anchor.1);
        self.pan(focus.0 - moved.0, focus.1 - moved.1);
    }

    pub fn fling(&mut self, velocity: (f32, f32)) {
        self.velocity = velocity;
    }

    pub fn fly_to(&mut self, x: f32, y: f32, zoom: f32) {
        self.velocity = (0.0, 0.0);
        self.target = Some((x, y, zoom.clamp(self.overview().2 * 0.8, self.max_zoom)));
    }

    /// Advances animations by `dt` seconds; returns whether another frame is needed.
    pub fn step(&mut self, dt: f32) -> bool {
        if let Some((x, y, zoom)) = self.target {
            let k = 1.0 - (-dt * 9.0).exp();
            self.x += (x - self.x) * k;
            self.y += (y - self.y) * k;
            self.zoom *= (zoom / self.zoom).powf(k);
            let arrived = ((x - self.x).abs() + (y - self.y).abs()) * self.zoom < 0.5 && (zoom / self.zoom).ln().abs() < 0.002;
            if arrived {
                self.target = None;
                self.set(x, y, zoom);
            }
            return !arrived;
        }
        let speed = self.velocity.0.hypot(self.velocity.1);
        if speed < 30.0 {
            self.velocity = (0.0, 0.0);
            return false;
        }
        self.pan(self.velocity.0 * dt, self.velocity.1 * dt);
        let decay = (-dt * 4.5).exp();
        self.velocity = (self.velocity.0 * decay, self.velocity.1 * decay);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        Camera::new((1080.0, 2400.0), 6.0)
    }

    #[test]
    fn screen_and_world_are_inverse() {
        let mut c = camera();
        c.set(-1500.0, 300.0, 0.7);
        let (sx, sy) = c.to_screen(-1234.0, 987.0);
        let (x, y) = c.to_world((sx, sy));
        assert!((x + 1234.0).abs() < 0.01 && (y - 987.0).abs() < 0.01);
        // North is up: a larger y is higher on screen.
        assert!(c.to_screen(0.0, 1000.0).1 < c.to_screen(0.0, 0.0).1);
    }

    #[test]
    fn overview_shows_the_whole_landmass() {
        let c = camera();
        // The westernmost and easternmost community pins.
        let (left, _) = c.to_screen(-9832.0, 0.0);
        let (right, _) = c.to_screen(3147.0, 0.0);
        assert!(left >= 0.0 && right <= 1080.0);
    }

    #[test]
    fn zoom_keeps_the_focus_point_fixed() {
        let mut c = camera();
        let focus = (700.0, 900.0);
        let before = c.to_world(focus);
        c.zoom_about(focus, 3.0);
        let after = c.to_world(focus);
        assert!((before.0 - after.0).abs() < 0.5 && (before.1 - after.1).abs() < 0.5);
    }

    #[test]
    fn zoom_and_position_are_clamped() {
        let mut c = camera();
        c.zoom_about((0.0, 0.0), 1e6);
        assert_eq!(c.zoom, 6.0);
        c.zoom_about((0.0, 0.0), 1e-9);
        assert!(c.zoom > 0.0 && c.zoom < c.overview().2);
        c.pan(-1e9, 1e9);
        assert_eq!((c.x, c.y), (EAST, NORTH)); // dragging down-left reveals what lies up and to the right
    }

    #[test]
    fn fly_to_arrives_and_fling_dies_out() {
        let mut c = camera();
        c.fly_to(1400.0, 2800.0, 2.0);
        let mut frames = 0;
        while c.step(1.0 / 60.0) {
            frames += 1;
            assert!(frames < 240, "fly-to never settles");
        }
        assert_eq!((c.x, c.y, c.zoom), (1400.0, 2800.0, 2.0));
        c.fling((2000.0, 0.0));
        let start = c.x;
        while c.step(1.0 / 60.0) {
            frames += 1;
            assert!(frames < 1000, "fling never stops");
        }
        assert!(c.x < start);
    }
}
