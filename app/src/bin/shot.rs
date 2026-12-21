//! Headless harness: drives the real app through its touch and action interface, renders
//! with the real OpenGL ES code on an off-screen surface and writes the frames as PPM images.
//!
//!   EGL_PLATFORM=surfaceless cargo run --bin shot -- <output dir> [width height scale]

use std::path::{Path, PathBuf};

use leonida::app::{Action, App, Platform, Sheet};
use leonida::draw::{Draw, Font};
use leonida::gl::{Egl, Renderer};

struct Stage<'a> {
    app: App,
    font: &'a Font,
    renderer: Renderer,
    egl: Egl,
    out: PathBuf,
    time: f64,
    started: std::time::Instant,
}

impl Stage<'_> {
    /// Runs frames until every animation has settled, then saves the last one.
    fn shot(&mut self, name: &str) {
        let size = self.egl.size();
        loop {
            self.time += 1.0 / 60.0;
            self.app.tick(self.time);
            let mut draw = Draw::new(self.font);
            let moving = self.app.frame(&mut draw, self.time);
            if !moving {
                self.renderer.render(size, &self.app.camera, &draw);
                break;
            }
        }
        let mut ppm = format!("P6\n{} {}\n255\n", size.0, size.1).into_bytes();
        ppm.extend(self.renderer.read_pixels(size));
        std::fs::write(self.out.join(format!("{name}.ppm")), ppm).expect("write frame");
        println!("{name} at {:.1} s", self.started.elapsed().as_secs_f32());
    }

    fn act(&mut self, actions: &[Action]) {
        for action in actions {
            self.app.act(*action);
        }
    }

    fn tap(&mut self, at: (f32, f32)) {
        self.app.touch(&[at], self.time);
        self.app.touch(&[], self.time + 0.05);
        self.time += 0.5;
    }

    fn type_text(&mut self, text: &str) {
        self.act(&text.chars().map(Action::Key).collect::<Vec<_>>());
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).ok_or("usage: shot <output dir> [width height scale]")?);
    let number = |i: usize, default: f32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(default);
    let (width, height, scale) = (number(2, 1080.0), number(3, 2400.0), number(4, 2.625));
    let insets = (30.0 * scale, 20.0 * scale); // roughly a phone's status and gesture bars
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let data_dir = out.join("userdata");
    let _ = std::fs::remove_dir_all(&data_dir);
    std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;

    let mut egl = Egl::new()?;
    egl.attach_offscreen(width as i32, height as i32)?;
    let font = Font::load();
    let map = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../baked/map.bin")).map_err(|e| format!("baked/map.bin: {e}"))?;
    let renderer = Renderer::new(&map, &font)?;
    let platform = Platform { data_dir: data_dir.clone(), backup_dir: data_dir, device_lang: 1, scale };
    let mut app = App::new(platform, (width, height));
    app.resize((width, height), insets);
    let mut stage = Stage { app, font: &font, renderer, egl, out, time: 0.0, started: std::time::Instant::now() };
    let center = (width / 2.0, height / 2.0);

    stage.shot("01-overview");
    stage.act(&[Action::Open(Sheet::Filters)]);
    stage.shot("02-filters");
    stage.act(&[Action::Close, Action::Open(Sheet::Search)]);
    stage.type_text("vice reg");
    stage.shot("03-search");
    stage.act(&[Action::Enter]);
    stage.shot("04-place");
    stage.act(&[Action::Favorite, Action::Close]);
    stage.app.camera.fly_to(-700.0, -900.0, 1.1 * scale);
    stage.shot("05-city");
    stage.app.camera.fly_to(-700.0, -900.0, 0.25 * scale);
    stage.shot("06-district");

    // Long press on the map, slide to the first kind (straight up), release.
    stage.app.touch(&[center], stage.time);
    stage.time += 0.6;
    stage.app.tick(stage.time);
    stage.app.touch(&[(center.0, center.1 - 96.0 * scale)], stage.time);
    stage.shot("07-wheel");
    stage.app.touch(&[], stage.time);
    stage.act(&[Action::Open(Sheet::Note)]);
    stage.type_text("hinterm motel");
    stage.shot("08-note");
    stage.act(&[Action::Enter, Action::Found]);
    stage.shot("09-marker");
    stage.act(&[Action::Close, Action::AddMarker]);
    stage.shot("10-wheel-button");
    stage.tap((center.0 + 96.0 * scale, center.1)); // a kind on the right of the wheel
    stage.act(&[Action::Close, Action::Open(Sheet::Mine)]);
    stage.shot("11-mine");
    stage.act(&[Action::Close, Action::Open(Sheet::Search)]);
    stage.type_text("brooks");
    stage.act(&[Action::Enter]);
    stage.shot("12-safe-hidden");
    stage.act(&[Action::Reveal]);
    stage.shot("13-safe-revealed");
    stage.act(&[Action::Close, Action::Open(Sheet::More), Action::Export]);
    stage.shot("14-more");
    stage.act(&[Action::Language(0), Action::Close, Action::AllTypes(true), Action::ResetView]);
    stage.time += 5.0;
    stage.shot("15-english-all-types");
    Ok(())
}
