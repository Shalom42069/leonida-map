//! The user interface: a full-screen map, a search bar on top and one sheet at the bottom.

use crate::{
    data::{self, Group, Place, SAFE, TYPES},
    map::{self, Cluster, Tiles, View},
    platform,
    store::{Lang, Marker, Store},
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Key as Button, Margin, Panel, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui, vec2,
};
use std::path::PathBuf;

const IGN_MAP: &str = "https://www.ign.com/maps/gta-6/leonida";
const LATEST_APK: &str = "https://github.com/Shalom42069/leonida-map/raw/apk-rust-a/LeonidaRustA.apk";
const ATTRIBUTION: &str = "Map & places: GTADB / Map GTA community reconstruction (Yanis v16), CC BY 4.0, \
    https://map.gtadb.org · Safe codes: GTA6SafeCode, CC BY 4.0 · Approximate community data, not an official \
    Rockstar map. Not affiliated with Rockstar Games or Take-Two.";

const INK: Color32 = Color32::from_rgb(15, 30, 42);
const TEAL: Color32 = Color32::from_rgb(115, 203, 187);
const PINK: Color32 = Color32::from_rgb(255, 79, 163);

/// Something on the map: a catalogue place (by index) or a personal marker (by id).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Place(usize),
    Marker(u64),
}

/// What the bottom sheet shows; with `None` it shows the selected item, if any.
#[derive(Default)]
enum Sheet {
    #[default]
    None,
    Menu,
    List(Vec<Key>),
    Edit(Marker),
}

/// The fields of a place or marker the map and the lists need.
struct Item<'a> {
    key: Key,
    name: &'a str,
    region: &'a str,
    pos: Option<Pos2>,
    types: u32,
    personal: bool,
    found: bool,
}

pub struct App {
    places: Vec<Place>,
    /// Catalogue places per type, for the filter chips.
    counts: Vec<usize>,
    store: Store,
    lang: Lang,
    view: View,
    /// Where an animated move is heading.
    target: Option<View>,
    tiles: Tiles,
    query: String,
    results_open: bool,
    /// Active type filter as a bit set over [`TYPES`]; 0 shows everything.
    types: u32,
    favorites_only: bool,
    selected: Option<Key>,
    code_revealed: bool,
    sheet: Sheet,
    last_kind: String,
    notice: String,
    /// What was painted last frame, for hit-testing taps.
    hits: Vec<(Pos2, f32, Vec<Key>)>,
}

impl App {
    pub fn new(ctx: &egui::Context, data_dir: PathBuf) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|style| {
            for font in style.text_styles.values_mut() {
                font.size *= 1.25;
            }
            style.spacing.interact_size.y = 44.0;
            style.spacing.button_padding = vec2(12.0, 10.0);
            style.spacing.item_spacing = vec2(8.0, 8.0);
            style.visuals.panel_fill = INK;
            style.visuals.selection.bg_fill = TEAL.gamma_multiply(0.45);
        });
        let places = platform::asset("landmarks.json")
            .zip(platform::asset("safes.json"))
            .and_then(|(landmarks, safes)| data::load(&landmarks, &safes).ok())
            .unwrap_or_default();
        let counts = (0..TYPES.len()).map(|i| places.iter().filter(|p| p.types & 1 << i != 0).count()).collect();
        let store = Store::open(data_dir.join("leonida.json"));
        let lang = store.lang.unwrap_or(if platform::german() { Lang::De } else { Lang::En });
        App {
            places,
            counts,
            store,
            lang,
            view: View::default(),
            target: None,
            tiles: Tiles::new(platform::asset),
            query: String::new(),
            results_open: false,
            types: 0,
            favorites_only: false,
            selected: None,
            code_revealed: false,
            sheet: Sheet::None,
            last_kind: String::new(),
            notice: String::new(),
            hits: Vec::new(),
        }
    }

    fn save(&mut self) {
        if let Err(error) = self.store.save() {
            self.notice = format!("{}: {error}", self.lang.t("Speichern fehlgeschlagen", "Saving failed"));
        }
    }

    fn item(&self, key: Key) -> Option<Item<'_>> {
        match key {
            Key::Place(index) => self.places.get(index).map(|p| Item {
                key,
                name: &p.name,
                region: &p.region,
                pos: p.pos.map(map::world),
                types: p.types,
                personal: false,
                found: false,
            }),
            Key::Marker(id) => self.store.marker(id).map(|m| Item {
                key,
                name: &m.title,
                region: "",
                pos: Some(map::world(m.pos)),
                types: data::type_index(&m.kind).map_or(0, |i| 1 << i),
                personal: true,
                found: m.found,
            }),
        }
    }

    fn items(&self) -> impl Iterator<Item = Item<'_>> {
        let places = (0..self.places.len()).map(Key::Place);
        let markers = self.store.markers.iter().map(|m| Key::Marker(m.id));
        places.chain(markers).filter_map(|key| self.item(key))
    }

    /// Applies the type filter, the toggles and the search text.
    fn shown(&self, item: &Item) -> bool {
        let favorite = matches!(item.key, Key::Place(i) if self.store.favorites.contains(&self.places[i].id));
        let hay = match item.key {
            Key::Place(i) => std::borrow::Cow::Borrowed(self.places[i].hay.as_str()),
            Key::Marker(_) => {
                let kind = data::first_type(item.types).map_or(("", ""), |t| (t.de, t.en));
                format!("{} {} {}", item.name, kind.0, kind.1).to_lowercase().into()
            }
        };
        (self.types == 0 || item.types & self.types != 0)
            && (!self.favorites_only || favorite)
            && !(self.store.hide_found && item.found)
            && !(self.store.hide_unnamed && item.name.is_empty() && item.types == 0)
            && data::matches(&hay, &self.query)
    }

    fn title<'a>(&self, item: &Item<'a>) -> &'a str {
        if item.name.is_empty() { self.lang.t("Unbenannter Ort", "Unnamed place") } else { item.name }
    }

    fn select(&mut self, key: Key) {
        self.selected = Some(key);
        self.code_revealed = false;
        self.results_open = false;
        self.sheet = Sheet::None;
        if let Some(pos) = self.item(key).and_then(|item| item.pos) {
            let mut target = self.view;
            target.focus(pos, 0.25);
            self.target = Some(target);
        }
    }

    /// Closes the topmost thing. False when nothing was open, so Back may leave the app.
    fn back(&mut self) -> bool {
        if !matches!(self.sheet, Sheet::None) {
            self.sheet = Sheet::None;
        } else if self.selected.take().is_some() {
        } else if self.results_open {
            self.results_open = false;
        } else if !self.query.is_empty() {
            self.query.clear();
        } else {
            return false;
        }
        true
    }

    fn paint_map(&mut self, ui: &Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(23, 59, 71)); // the basemap's border colour
        self.tiles.paint(&painter, rect, &self.view);

        let visible = map::visible_world(&self.view, rect, 24.0);
        let on_screen = self
            .items()
            .filter(|item| self.shown(item))
            .filter_map(|item| item.pos.filter(|pos| visible.contains(*pos)).map(|pos| (item.key, pos)));
        let clusters = map::cluster(on_screen, map::cluster_cell(&self.view, 52.0));
        let labels = clusters.len() <= 36;
        let mut hits = Vec::with_capacity(clusters.len());
        for Cluster { pos, members } in clusters {
            let center = self.view.to_screen(rect, pos);
            let radius = match members[..] {
                [key] => self.paint_single(&painter, center, key, labels),
                _ => {
                    let radius = 15.0 + (members.len() as f32).log10() * 4.0;
                    painter.circle(center, radius, INK, Stroke::new(2.0, TEAL));
                    let count = members.len().to_string();
                    painter.text(center, Align2::CENTER_CENTER, count, FontId::proportional(14.0), Color32::WHITE);
                    radius
                }
            };
            hits.push((center, radius, members));
        }
        self.hits = hits;
    }

    /// Paints one place or marker and returns its radius.
    fn paint_single(&self, painter: &egui::Painter, center: Pos2, key: Key, label: bool) -> f32 {
        let Some(item) = self.item(key) else { return 0.0 };
        let kind = data::first_type(item.types);
        let alpha = if item.found { 0.45 } else { 1.0 };
        let color = match kind {
            Some(kind) => {
                let [r, g, b] = kind.group.color();
                Color32::from_rgb(r, g, b)
            }
            None if item.personal => PINK,
            None if item.name.is_empty() => Color32::from_rgb(160, 150, 130),
            None => TEAL,
        };
        let radius = match (kind, item.name.is_empty()) {
            (Some(_), _) => 13.0,
            (None, false) => 7.0,
            (None, true) => 4.0,
        };
        if self.selected == Some(key) {
            painter.circle_stroke(center, radius + 5.0, Stroke::new(3.0, Color32::WHITE));
        }
        let outline = if item.personal { PINK } else { INK };
        let fill = if kind.is_some() { INK } else { color };
        painter.circle(center, radius, fill.gamma_multiply(alpha), Stroke::new(2.0, outline.gamma_multiply(alpha)));
        if let Some(kind) = kind {
            let icon = if item.found { "✔" } else { kind.icon };
            painter.text(center, Align2::CENTER_CENTER, icon, FontId::proportional(14.0), color.gamma_multiply(alpha));
        }
        if label && !item.name.is_empty() {
            let at = center + vec2(radius + 5.0, 0.0);
            let font = FontId::proportional(13.0);
            painter.text(at + vec2(1.0, 1.0), Align2::LEFT_CENTER, item.name, font.clone(), Color32::BLACK);
            painter.text(at, Align2::LEFT_CENTER, item.name, font, Color32::WHITE);
        }
        radius
    }

    /// Pan, pinch, double tap, tap and long press on the part of the map no panel covers.
    fn map_input(&mut self, ui: &mut Ui, screen: Rect) {
        let response = ui.interact(ui.available_rect_before_wrap(), ui.scope_id().with("map"), Sense::click_and_drag());
        if let Some(touch) = ui.input(|i| i.multi_touch()) {
            self.target = None;
            self.view.pan(touch.translation_delta);
            self.view.zoom(screen, touch.center_pos, touch.zoom_delta);
        } else if response.dragged() {
            self.target = None;
            self.view.pan(response.drag_delta());
        }
        let Some(pos) = response.interact_pointer_pos() else { return };
        if response.double_clicked() {
            let mut target = self.view;
            target.zoom(screen, pos, 2.5);
            self.target = Some(target);
        } else if response.long_touched() || response.secondary_clicked() {
            let pos = map::game(self.view.to_world(screen, pos));
            self.sheet = Sheet::Edit(Marker { pos, kind: self.last_kind.clone(), ..Marker::default() });
        } else if response.clicked() {
            self.results_open = false;
            let hit = self
                .hits
                .iter()
                .filter(|(center, radius, _)| center.distance(pos) <= radius + 12.0)
                .min_by(|a, b| a.0.distance(pos).total_cmp(&b.0.distance(pos)));
            match hit {
                Some((_, _, members)) if members.len() == 1 => self.select(members[0]),
                Some((_, _, members)) if self.view.at_max_zoom() => self.sheet = Sheet::List(members.clone()),
                Some((center, _, _)) => {
                    let mut target = self.view;
                    target.zoom(screen, *center, 2.5);
                    self.target = Some(target);
                }
                None => {
                    self.back();
                }
            }
        }
    }

    /// Moves the view a step towards the animation target.
    fn animate(&mut self, ctx: &egui::Context) {
        let Some(target) = self.target else { return };
        let step = (ctx.input(|i| i.stable_dt) * 10.0).min(1.0);
        self.view.center += (target.center - self.view.center) * step;
        self.view.scale *= (target.scale / self.view.scale).powf(step);
        let arrived = (target.center - self.view.center).length() * self.view.scale < 0.5
            && (target.scale / self.view.scale - 1.0).abs() < 0.005;
        if arrived {
            self.view = target;
            self.target = None;
        }
        ctx.request_repaint();
    }

    fn search_bar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            let filters = self.types.count_ones() + self.favorites_only as u32;
            let menu = if filters == 0 { "☰".to_owned() } else { format!("☰ {filters}") };
            let width = ui.available_width() - 64.0 - if self.query.is_empty() { 0.0 } else { 52.0 };
            let edit = TextEdit::singleline(&mut self.query)
                .hint_text(lang.t("Orte, Typen, Regionen suchen", "Search places, types, regions"))
                .desired_width(width);
            let edit = ui.add(edit);
            if edit.changed() || edit.gained_focus() {
                self.results_open = !self.query.is_empty();
            }
            if !self.query.is_empty() && ui.button("✖").clicked() {
                self.query.clear();
                self.results_open = false;
            }
            if ui.button(menu).clicked() {
                self.sheet = if matches!(self.sheet, Sheet::Menu) { Sheet::None } else { Sheet::Menu };
            }
        });
        if self.results_open {
            let keys: Vec<Key> = self.items().filter(|item| self.shown(item)).take(60).map(|item| item.key).collect();
            if keys.is_empty() {
                ui.weak(lang.t("Keine Treffer", "No results"));
            }
            let height = ui.ctx().content_rect().height() * 0.4;
            ScrollArea::vertical().max_height(height).show(ui, |ui| self.list(ui, &keys));
        }
    }

    /// Rows of items; tapping one selects it.
    fn list(&mut self, ui: &mut Ui, keys: &[Key]) {
        let mut chosen = None;
        for &key in keys {
            let Some(item) = self.item(key) else { continue };
            let icon = data::first_type(item.types).map_or("•", |t| t.icon);
            let mut text = format!("{icon}  {}", self.title(&item));
            if !item.region.is_empty() {
                text += &format!("\n     {}", item.region);
            }
            let row = egui::Button::new(text).frame(false).wrap();
            if ui.add_sized(vec2(ui.available_width(), 44.0), row).clicked() {
                chosen = Some(key);
            }
        }
        if let Some(key) = chosen {
            ui.ctx().memory_mut(|memory| memory.stop_text_input());
            self.select(key);
        }
    }

    fn details(&mut self, ui: &mut Ui, key: Key) {
        let lang = self.lang;
        let Some(item) = self.item(key) else {
            self.selected = None;
            return;
        };
        let (title, pos) = (self.title(&item).to_owned(), item.pos);
        let kinds: Vec<&str> = (0..TYPES.len())
            .filter(|i| item.types & 1 << i != 0)
            .map(|i| lang.t(TYPES[i].de, TYPES[i].en))
            .chain((!item.region.is_empty()).then_some(item.region))
            .collect();
        let kinds = kinds.join(" · ");
        ui.horizontal(|ui| {
            ui.heading(&title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("✖").clicked() {
                    self.selected = None;
                }
            });
        });
        if !kinds.is_empty() {
            ui.label(RichText::new(kinds).color(TEAL));
        }
        let mut share = title;
        if let Some(pos) = pos {
            let [x, y] = map::game(pos);
            let coordinates = format!("{x:.0}, {y:.0}");
            ui.weak(format!("{} {coordinates}", lang.t("Spielkoordinaten", "Game coordinates")));
            share += &format!(" ({coordinates})");
        } else {
            ui.weak(lang.t("Keine Position bekannt", "No known position"));
        }
        match key {
            Key::Place(index) => {
                let place = &self.places[index];
                if !place.note.is_empty() {
                    ui.label(&place.note);
                }
                if let Some(safe) = &place.safe {
                    ui.weak(format!("Status: {}", safe.status));
                    if self.code_revealed {
                        let codes = std::iter::once(&safe.code).chain(&safe.alt_codes);
                        let codes = codes.map(String::as_str).collect::<Vec<_>>().join(" / ");
                        ui.label(RichText::new(codes).monospace().size(28.0).color(Color32::WHITE));
                        ui.label(&safe.clue);
                    } else if ui.button(lang.t("Code zeigen (Spoiler)", "Show code (spoiler)")).clicked() {
                        self.code_revealed = true;
                    }
                }
                let id = place.id.clone();
                ui.horizontal(|ui| {
                    let mut favorite = self.store.favorites.contains(&id);
                    if ui.toggle_value(&mut favorite, lang.t("★ Favorit", "★ Favorite")).changed() {
                        if favorite {
                            self.store.favorites.insert(id);
                        } else {
                            self.store.favorites.remove(&id);
                        }
                        self.save();
                    }
                    if ui.button(lang.t("Teilen", "Share")).clicked() {
                        platform::share(&format!("📍 {share} · Leonida"));
                    }
                });
            }
            Key::Marker(id) => {
                let Some(mut marker) = self.store.marker(id).cloned() else { return };
                if !marker.note.is_empty() {
                    ui.label(&marker.note);
                }
                ui.horizontal(|ui| {
                    if ui.toggle_value(&mut marker.found, lang.t("✔ Gefunden", "✔ Found")).changed() {
                        self.store.upsert(marker.clone());
                        self.save();
                    }
                    if ui.button(lang.t("Bearbeiten", "Edit")).clicked() {
                        self.sheet = Sheet::Edit(marker);
                    }
                });
            }
        }
    }

    /// The marker editor. Returns the sheet to show next.
    fn editor(&mut self, ui: &mut Ui, mut marker: Marker) -> Sheet {
        let lang = self.lang;
        ui.heading(if marker.id == 0 { lang.t("Neuer Marker", "New marker") } else { lang.t("Marker bearbeiten", "Edit marker") });
        ui.add(TextEdit::singleline(&mut marker.title).hint_text(lang.t("Titel", "Title")).desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut marker.kind, String::new(), lang.t("📌 Sonstiges", "📌 Other"));
            for (_, kind) in data::marker_kinds() {
                let text = format!("{} {}", kind.icon, lang.t(kind.de, kind.en));
                ui.selectable_value(&mut marker.kind, kind.id.to_owned(), text);
            }
        });
        ui.checkbox(&mut marker.found, lang.t("Gefunden / erledigt", "Found / done"));
        let note = TextEdit::multiline(&mut marker.note).hint_text(lang.t("Notiz", "Note")).desired_rows(2);
        ui.add(note.desired_width(f32::INFINITY));
        let mut next = None;
        ui.horizontal(|ui| {
            if ui.button(RichText::new(lang.t("Speichern", "Save")).strong()).clicked() {
                if marker.title.trim().is_empty() {
                    let kind = data::type_index(&marker.kind).map(|i| &TYPES[i]);
                    marker.title = kind.map_or(lang.t("Marker", "Marker"), |k| lang.t(k.de, k.en)).to_owned();
                }
                self.last_kind = marker.kind.clone();
                let id = self.store.upsert(marker.clone());
                self.save();
                self.selected = Some(Key::Marker(id));
                next = Some(Sheet::None);
            }
            if ui.button(lang.t("Abbrechen", "Cancel")).clicked() {
                next = Some(Sheet::None);
            }
            if marker.id != 0 && ui.button(lang.t("Löschen", "Delete")).clicked() {
                self.store.markers.retain(|m| m.id != marker.id);
                self.save();
                self.selected = None;
                next = Some(Sheet::None);
            }
        });
        next.unwrap_or(Sheet::Edit(marker))
    }

    fn menu(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.heading(lang.t("Was anzeigen?", "What to show"));
            if self.types != 0 && ui.button(lang.t("Alle", "All")).clicked() {
                self.types = 0;
            }
        });
        for group in Group::ALL {
            ui.label(RichText::new(lang.t(group.name().0, group.name().1)).color(TEAL).small());
            ui.horizontal_wrapped(|ui| {
                for (i, kind) in TYPES.iter().enumerate().filter(|(_, t)| t.group == group) {
                    let count = if group == Group::Collect && i != SAFE {
                        let (found, total) = self.store.progress(kind.id);
                        format!("{found}/{total}")
                    } else {
                        self.counts[i].to_string()
                    };
                    let text = format!("{} {}  {count}", kind.icon, lang.t(kind.de, kind.en));
                    if ui.selectable_label(self.types & 1 << i != 0, text).clicked() {
                        self.types ^= 1 << i;
                    }
                }
            });
        }
        ui.checkbox(&mut self.favorites_only, lang.t("Nur Favoriten", "Favorites only"));
        let hide_found = ui.checkbox(&mut self.store.hide_found, lang.t("Gefundene ausblenden", "Hide found"));
        let hide_unnamed =
            ui.checkbox(&mut self.store.hide_unnamed, lang.t("Unbenannte Orte ausblenden", "Hide unnamed places"));

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(lang.t("Sprache", "Language"));
            let de = ui.selectable_value(&mut self.lang, Lang::De, "Deutsch");
            let en = ui.selectable_value(&mut self.lang, Lang::En, "English");
            if de.changed() || en.changed() {
                self.store.lang = Some(self.lang);
            }
        });
        if hide_found.changed() || hide_unnamed.changed() || self.lang != lang {
            self.save();
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(lang.t("Meine Marker teilen", "Share my markers")).clicked() {
                platform::share(&self.store.export());
            }
            if ui.button(lang.t("Aus Zwischenablage importieren", "Import from clipboard")).clicked() {
                let imported = platform::clipboard().ok_or(()).and_then(|text| self.store.import(&text).map_err(drop));
                self.notice = match imported {
                    Ok(added) => {
                        self.save();
                        format!("{added} {}", lang.t("Marker importiert", "markers imported"))
                    }
                    Err(()) => lang.t("Kein gültiges Backup in der Zwischenablage", "No valid backup in the clipboard").into(),
                };
            }
            if ui.button(lang.t("IGN-Karte (online)", "IGN map (online)")).clicked() {
                platform::open_url(IGN_MAP);
            }
            if ui.button(lang.t("Neueste Version laden", "Get latest version")).clicked() {
                platform::open_url(LATEST_APK);
            }
        });
        if !self.notice.is_empty() {
            ui.label(RichText::new(&self.notice).color(PINK));
        }
        ui.weak(format!("Leonida {} · {ATTRIBUTION}", env!("CARGO_PKG_VERSION")));
    }
}

fn panel_frame(top: f32, bottom: f32) -> Frame {
    Frame::new().fill(INK.gamma_multiply(0.96)).inner_margin(Margin {
        left: 12,
        right: 12,
        top: 10 + top as i8,
        bottom: 10 + bottom as i8,
    })
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let (top, bottom) = platform::insets();
        let (top, bottom) = (top / ctx.pixels_per_point(), bottom / ctx.pixels_per_point());

        if ctx.input(|i| i.key_pressed(Button::BrowserBack) || i.key_pressed(Button::Escape)) && !self.back() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.view.clamp(screen);
        self.animate(&ctx);
        self.paint_map(ui, screen);

        Panel::top("search").frame(panel_frame(top, 0.0)).show_separator_line(false).show(ui, |ui| self.search_bar(ui));

        let sheet = std::mem::take(&mut self.sheet);
        if !matches!(sheet, Sheet::None) || self.selected.is_some() {
            let frame = panel_frame(0.0, bottom).corner_radius(CornerRadius { nw: 18, ne: 18, sw: 0, se: 0 });
            Panel::bottom("sheet").frame(frame).show_separator_line(false).show(ui, |ui| {
                let height = screen.height() * 0.55;
                ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
                    self.sheet = match sheet {
                        Sheet::Menu => {
                            self.menu(ui);
                            Sheet::Menu
                        }
                        Sheet::List(keys) => {
                            self.list(ui, &keys);
                            if self.selected.is_some() { Sheet::None } else { Sheet::List(keys) }
                        }
                        Sheet::Edit(marker) => self.editor(ui, marker),
                        Sheet::None => {
                            if let Some(key) = self.selected {
                                self.details(ui, key);
                            }
                            std::mem::take(&mut self.sheet)
                        }
                    };
                });
            });
        }
        self.map_input(ui, screen);
    }
}

#[cfg(test)]
mod tests;
