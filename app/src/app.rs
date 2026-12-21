//! Application state and behaviour: what a gesture or a tapped control does.
//! Drawing lives in `ui.rs`; both are platform-free so the whole app runs headless in tests.

use std::path::PathBuf;

use crate::data::{self, Place, KINDS, TYPES};
use crate::draw::Draw;
use crate::geom::Rect;
use crate::gesture::{Gesture, Point, Recognizer};
use crate::i18n::{Strings, STRINGS};
use crate::search::search;
use crate::store::{Marker, UserData};
use crate::view::Camera;

/// What the host (Android activity or the headless harness) provides.
pub struct Platform {
    /// Private, persistent directory for the user's data.
    pub data_dir: PathBuf,
    /// Directory the user can reach with a file manager, for backups.
    pub backup_dir: PathBuf,
    /// Index into `i18n::STRINGS`.
    pub device_lang: usize,
    /// Physical px per density-independent px.
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selection {
    None,
    Place(usize),
    Marker(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sheet {
    None,
    Search,
    Filters,
    Mine,
    More,
    /// Editing the note of the selected marker.
    Note,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Open(Sheet),
    Close,
    /// Open the kind wheel for a new marker at the screen centre.
    AddMarker,
    ToggleType(usize),
    AllTypes(bool),
    FavoritesOnly,
    /// Go to a search result (place index).
    Result(usize),
    Key(char),
    Backspace,
    Enter,
    Favorite,
    Reveal,
    Found,
    ChangeKind,
    Delete,
    HideFound,
    /// Jump to the next unfound marker of a kind.
    NextOpen(usize),
    Language(usize),
    ResetView,
    Export,
    Import,
}

/// The kind wheel. Opened by a long press it follows the held finger and commits on release;
/// opened by a button it stays (`sticky`) and commits on a tap.
pub struct Wheel {
    pub center: Point,
    /// World position of the new marker; `None` re-kinds the selected marker instead.
    pub target: Option<(f32, f32)>,
    pub hover: Option<usize>,
    pub sticky: bool,
}

pub const WHEEL_RADIUS_DP: f32 = 96.0;
const TOAST_SECONDS: f64 = 3.5;
const MAX_ZOOM_DP: f32 = 2.2;
const BACKUP_FILE: &str = "leonida-backup.txt";

pub struct App {
    pub(crate) platform: Platform,
    pub(crate) places: &'static [Place],
    pub(crate) type_counts: [usize; TYPES.len()],
    /// Parallel to `places`.
    pub(crate) is_favorite: Vec<bool>,
    pub(crate) data: UserData,
    pub camera: Camera,
    gestures: Recognizer,
    pub(crate) size: (f32, f32),
    /// Height of the system bars drawn over the top and bottom of the window.
    pub(crate) insets: (f32, f32),

    pub(crate) sheet: Sheet,
    pub(crate) selection: Selection,
    pub(crate) revealed: bool,
    /// Search query, or the note being edited.
    pub(crate) input: String,
    pub(crate) results: Vec<usize>,
    pub(crate) wheel: Option<Wheel>,
    pub(crate) toast: Option<(String, f64)>,
    pub(crate) scroll: f32,
    pub(crate) scroll_max: f32,

    /// Rebuilt by every frame: controls, touch-swallowing panels and tappable map markers.
    pub(crate) hits: Vec<(Rect, Action)>,
    pub(crate) panels: Vec<Rect>,
    pub(crate) picks: Vec<(Point, f32, Selection)>,
    touch_on_ui: bool,
    time: f64,
    last_frame: f64,
}

impl App {
    pub fn new(platform: Platform, size: (f32, f32)) -> Self {
        let places: &'static [Place] = data::load().leak();
        let data = UserData::load(&platform.data_dir.join("leonida.txt")).unwrap_or_default();
        let mut camera = Camera::new(size, MAX_ZOOM_DP * platform.scale);
        if let Some((x, y, zoom)) = data.view {
            camera.set(x, y, zoom);
        }
        Self {
            type_counts: std::array::from_fn(|t| places.iter().filter(|p| p.types >> t & 1 == 1).count()),
            is_favorite: places.iter().map(|p| data.favorites.contains(p.id)).collect(),
            gestures: Recognizer::new(8.0 * platform.scale),
            places,
            data,
            camera,
            platform,
            size,
            insets: (0.0, 0.0),
            sheet: Sheet::None,
            selection: Selection::None,
            revealed: false,
            input: String::new(),
            results: Vec::new(),
            wheel: None,
            toast: None,
            scroll: 0.0,
            scroll_max: 0.0,
            hits: Vec::new(),
            panels: Vec::new(),
            picks: Vec::new(),
            touch_on_ui: false,
            time: 0.0,
            last_frame: 0.0,
        }
    }

    pub(crate) fn lang(&self) -> usize {
        self.data.lang.unwrap_or(self.platform.device_lang)
    }

    pub(crate) fn strings(&self) -> &'static Strings {
        &STRINGS[self.lang()]
    }

    pub(crate) fn dp(&self, v: f32) -> f32 {
        v * self.platform.scale
    }

    /// The window size and how much of its top and bottom the system bars cover.
    pub fn resize(&mut self, size: (f32, f32), insets: (f32, f32)) {
        self.size = size;
        self.insets = insets;
        self.camera.size = size;
    }

    /// When the host should call `tick` even without input.
    pub fn wake_at(&self) -> Option<f64> {
        let toast = self.toast.as_ref().map(|t| t.1);
        [self.gestures.deadline(), toast].into_iter().flatten().reduce(f64::min)
    }

    pub fn tick(&mut self, time: f64) {
        self.time = time;
        if let Some(gesture) = self.gestures.poll(time) {
            self.gesture(gesture);
        }
        if self.toast.as_ref().is_some_and(|t| time >= t.1) {
            self.toast = None;
        }
    }

    /// `points`: every finger on the screen after the event.
    pub fn touch(&mut self, points: &[Point], time: f64) {
        self.time = time;
        if let Some(gesture) = self.gestures.touch(points, time) {
            self.gesture(gesture);
        }
    }

    pub fn cancel_touch(&mut self) {
        let gesture = self.gestures.cancel();
        self.gesture(gesture);
    }

    /// The system back button. Returns false when there is nothing left to close.
    pub fn back(&mut self) -> bool {
        if self.wheel.take().is_some() {
            return true;
        }
        let open = self.sheet != Sheet::None || self.selection != Selection::None;
        if open {
            self.act(Action::Close);
        }
        open
    }

    /// The app goes to the background: remember where the user was looking.
    pub fn pause(&mut self) {
        self.data.view = Some((self.camera.x, self.camera.y, self.camera.zoom));
        self.save();
    }

    /// Builds the frame into `draw`. Returns whether an animation needs another frame right away.
    pub fn frame(&mut self, draw: &mut Draw, time: f64) -> bool {
        let dt = (time - self.last_frame).clamp(0.0, 0.05) as f32;
        self.last_frame = time;
        self.time = time;
        let moving = self.camera.step(dt);
        self.hits.clear();
        self.panels.clear();
        self.picks.clear();
        self.draw(draw);
        moving
    }

    fn save(&mut self) {
        if self.data.save(&self.platform.data_dir.join("leonida.txt")).is_err() {
            self.say(self.strings().failed.to_string());
        }
    }

    fn say(&mut self, text: String) {
        self.toast = Some((text, self.time + TOAST_SECONDS));
    }

    fn gesture(&mut self, gesture: Gesture) {
        use Gesture::*;
        if self.wheel.as_ref().is_some_and(|w| w.sticky) {
            if let Tap(p) | DoubleTap(p) | HoldEnd(p) = gesture {
                let kind = self.wheel_kind(p);
                self.finish_wheel(kind);
            }
            return;
        }
        if let Press(p) = gesture {
            self.touch_on_ui = self.panels.iter().any(|r| r.contains(p));
            if !self.touch_on_ui {
                self.camera.grab();
            }
            return;
        }
        if self.touch_on_ui {
            match gesture {
                Tap(p) | DoubleTap(p) | HoldEnd(p) => {
                    if let Some(&(_, action)) = self.hits.iter().rev().find(|(r, _)| r.contains(p)) {
                        self.act(action);
                    }
                }
                Drag(_, dy) => self.scroll = (self.scroll - dy).clamp(0.0, self.scroll_max),
                _ => {}
            }
            return;
        }
        match gesture {
            Tap(_) if self.sheet != Sheet::None => self.act(Action::Close),
            Tap(p) => {
                let picked = self.pick(p);
                self.select(picked, false);
            }
            DoubleTap(p) => {
                let mut zoomed = self.camera.clone();
                zoomed.zoom_about(p, 2.0);
                self.camera.fly_to(zoomed.x, zoomed.y, zoomed.zoom);
            }
            Drag(dx, dy) => self.camera.pan(dx, dy),
            Release(vx, vy) => self.camera.fling((vx, vy)),
            Pinch { focus, scale, dx, dy } => {
                self.camera.pan(dx, dy);
                self.camera.zoom_about(focus, scale);
            }
            ZoomDrag { focus, scale } => self.camera.zoom_about(focus, scale),
            LongPress(p) => {
                let reach = self.dp(WHEEL_RADIUS_DP + 34.0);
                let center = (p.0.clamp(reach, self.size.0 - reach), p.1.clamp(reach, self.size.1 - reach));
                self.wheel = Some(Wheel { center, target: Some(self.camera.to_world(p)), hover: None, sticky: false });
            }
            Hold(p) => {
                let hover = self.wheel_kind(p);
                if let Some(wheel) = &mut self.wheel {
                    wheel.hover = hover;
                }
            }
            HoldEnd(p) => {
                let kind = self.wheel_kind(p);
                self.finish_wheel(kind);
            }
            Cancel => self.wheel = None,
            Press(_) => {}
        }
    }

    /// The wheel sector under `p`: nine 40° slices, the first centred straight up, clockwise.
    fn wheel_kind(&self, p: Point) -> Option<usize> {
        let center = self.wheel.as_ref()?.center;
        let (dx, dy) = (p.0 - center.0, p.1 - center.1);
        let distance = dx.hypot(dy);
        let inside = distance > self.dp(WHEEL_RADIUS_DP * 0.4) && distance < self.dp(WHEEL_RADIUS_DP + 60.0);
        let turn = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0);
        inside.then(|| (turn * KINDS.len() as f32).round() as usize % KINDS.len())
    }

    fn finish_wheel(&mut self, kind: Option<usize>) {
        let Some(wheel) = self.wheel.take() else { return };
        let Some(kind) = kind else { return };
        match (wheel.target, self.selection) {
            (Some((x, y)), _) => {
                self.data.markers.push(Marker { kind, found: false, x, y, note: String::new() });
                self.sheet = Sheet::None;
                self.select(Selection::Marker(self.data.markers.len() - 1), false);
            }
            (None, Selection::Marker(i)) => self.data.markers[i].kind = kind,
            (None, _) => {}
        }
        self.save();
    }

    fn pick(&self, p: Point) -> Selection {
        let reach = self.dp(14.0);
        let gap = |&(at, radius, _): &(Point, f32, Selection)| (at.0 - p.0).hypot(at.1 - p.1) - radius;
        let nearest = self.picks.iter().filter(|pick| gap(pick) < reach).min_by(|a, b| gap(a).total_cmp(&gap(b)));
        nearest.map_or(Selection::None, |pick| pick.2)
    }

    /// Selects something and makes sure the detail card will not cover it.
    /// `travel` also zooms in, for jumps from a list.
    fn select(&mut self, selection: Selection, travel: bool) {
        self.selection = selection;
        self.revealed = false;
        self.scroll = 0.0;
        let (x, y) = match selection {
            Selection::Place(i) if self.places[i].has_position() => (self.places[i].x, self.places[i].y),
            Selection::Marker(i) => (self.data.markers[i].x, self.data.markers[i].y),
            _ => return,
        };
        let zoom = if travel { self.camera.zoom.max(self.dp(0.6)) } else { self.camera.zoom };
        let on_screen = self.camera.to_screen(x, y);
        if travel || on_screen.1 > self.size.1 * 0.42 {
            // Put it in the upper third, clear of the card.
            self.camera.fly_to(x, y - self.size.1 * 0.2 / zoom, zoom);
        }
    }

    fn commit_note(&mut self) {
        if let Selection::Marker(i) = self.selection {
            self.data.markers[i].note = self.input.trim().to_string();
            self.save();
        }
        self.sheet = Sheet::None;
    }

    /// Runs what a tapped control stands for.
    pub fn act(&mut self, action: Action) {
        let s = self.strings();
        match action {
            Action::Open(sheet) => {
                self.input = match (sheet, self.selection) {
                    (Sheet::Note, Selection::Marker(i)) => self.data.markers[i].note.clone(),
                    _ => String::new(),
                };
                self.results.clear();
                self.sheet = sheet;
                self.scroll = 0.0;
            }
            Action::Close if self.sheet == Sheet::Note => self.commit_note(),
            Action::Close if self.sheet != Sheet::None => self.sheet = Sheet::None,
            Action::Close => self.selection = Selection::None,
            Action::AddMarker => {
                let center = (self.size.0 / 2.0, self.size.1 / 2.0);
                self.wheel = Some(Wheel { center, target: Some(self.camera.to_world(center)), hover: None, sticky: true });
            }
            Action::ToggleType(t) => {
                self.data.filters ^= 1 << t;
                self.save();
            }
            Action::AllTypes(on) => {
                self.data.filters = if on { (1 << TYPES.len()) - 1 } else { 0 };
                self.save();
            }
            Action::FavoritesOnly => {
                self.data.favorites_only ^= true;
                self.save();
            }
            Action::Result(i) => {
                self.sheet = Sheet::None;
                self.select(Selection::Place(i), true);
                if !self.places[i].has_position() {
                    self.say(s.no_position.to_string());
                }
            }
            Action::Key(c) if self.input.chars().count() < 80 => {
                // Typing a note starts with a capital; search does not care.
                let start = self.sheet == Sheet::Note && self.input.is_empty();
                self.input.extend(if start { c.to_uppercase().collect::<Vec<_>>() } else { vec![c] });
                self.update_results();
            }
            Action::Key(_) => {}
            Action::Backspace => {
                self.input.pop();
                self.update_results();
            }
            Action::Enter if self.sheet == Sheet::Note => self.commit_note(),
            Action::Enter => {
                if let Some(&best) = self.results.first() {
                    self.act(Action::Result(best));
                }
            }
            Action::Favorite => {
                if let Selection::Place(i) = self.selection {
                    self.is_favorite[i] ^= true;
                    let id = self.places[i].id;
                    if !self.data.favorites.remove(id) {
                        self.data.favorites.insert(id.to_string());
                    }
                    self.save();
                }
            }
            Action::Reveal => self.revealed = true,
            Action::Found => {
                if let Selection::Marker(i) = self.selection {
                    self.data.markers[i].found ^= true;
                    if self.data.hide_found && self.data.markers[i].found {
                        self.selection = Selection::None;
                    }
                    self.save();
                }
            }
            Action::ChangeKind => {
                let center = (self.size.0 / 2.0, self.size.1 * 0.4);
                self.wheel = Some(Wheel { center, target: None, hover: None, sticky: true });
            }
            Action::Delete => {
                if let Selection::Marker(i) = self.selection {
                    self.data.markers.remove(i);
                    self.selection = Selection::None;
                    self.save();
                }
            }
            Action::HideFound => {
                self.data.hide_found ^= true;
                self.save();
            }
            Action::NextOpen(kind) => {
                // Continue after the marker shown now, so repeated taps walk through all of them.
                let count = self.data.markers.len();
                let after = if let Selection::Marker(i) = self.selection { i + 1 } else { 0 };
                let next = (0..count).map(|n| (after + n) % count).find(|&i| self.data.markers[i].kind == kind && !self.data.markers[i].found);
                if let Some(i) = next {
                    self.select(Selection::Marker(i), true);
                }
            }
            Action::Language(lang) => {
                self.data.lang = Some(lang);
                self.save();
            }
            Action::ResetView => {
                let (x, y, zoom) = self.camera.overview();
                self.camera.fly_to(x, y, zoom);
                self.sheet = Sheet::None;
            }
            Action::Export => {
                let path = self.platform.backup_dir.join(BACKUP_FILE);
                let written = std::fs::create_dir_all(&self.platform.backup_dir).and_then(|_| std::fs::write(&path, self.data.to_text()));
                self.say(if written.is_ok() { format!("{} {}", s.exported, path.display()) } else { s.failed.to_string() });
            }
            Action::Import => {
                let backup = UserData::load(&self.platform.backup_dir.join(BACKUP_FILE));
                let restored = backup.is_some();
                if let Some(data) = backup {
                    self.is_favorite = self.places.iter().map(|p| data.favorites.contains(p.id)).collect();
                    self.data = data;
                    self.selection = Selection::None;
                    self.save();
                }
                self.say(if restored { s.imported } else { s.failed }.to_string());
            }
        }
    }

    fn update_results(&mut self) {
        if self.sheet == Sheet::Search {
            self.results = search(self.places, &self.input, 6);
        }
    }
}
