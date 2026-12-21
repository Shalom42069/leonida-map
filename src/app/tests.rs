//! Drives the real UI with the real data through egui_kittest and renders frames to
//! `target/shots/*.png`. Needs the assets (`cargo run -p prep`) and a Vulkan adapter
//! (a software one such as lavapipe is enough).

use super::*;
use egui_kittest::{Harness, kittest::Queryable};

fn harness(name: &str) -> (Harness<'static, App>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("leonida-ui-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let data_dir = dir.clone();
    let mut harness = Harness::builder()
        .with_size(vec2(412.0, 892.0))
        .with_pixels_per_point(2.0)
        .with_max_steps(64) // tiles stream in over several frames
        .wgpu()
        .build_eframe(move |cc| App::new(&cc.egui_ctx, data_dir));
    harness.run();
    assert!(harness.state().places.len() > 5000, "assets missing: run `cargo run -p prep` first");
    (harness, dir)
}

fn shot(harness: &mut Harness<'static, App>, name: &str) {
    harness.run();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/shots");
    std::fs::create_dir_all(&dir).unwrap();
    harness.render().unwrap().save(dir.join(format!("{name}.png"))).unwrap();
}

/// The editor's title field; the first text input is the search bar.
fn title_field<'a>(harness: &'a Harness<'static, App>) -> egui_kittest::Node<'a> {
    harness.get_all_by_role(egui::accesskit::Role::TextInput).nth(1).unwrap()
}

#[test]
fn every_icon_has_a_glyph() {
    let (harness, _) = harness("glyphs");
    let font = FontId::proportional(14.0);
    let icons = TYPES.iter().map(|kind| kind.icon).chain(["☰", "✖", "✔", "★", "📌", "📍", "•"]);
    let missing: Vec<&str> = icons.filter(|icon| !harness.ctx.fonts_mut(|f| f.has_glyphs(&font, icon))).collect();
    assert!(missing.is_empty(), "no glyph for {missing:?}");
}

#[test]
fn map_shows_tiles_and_clusters() {
    let (mut harness, _) = harness("map");
    shot(&mut harness, "1-start");
    let app = harness.state();
    assert!(!app.hits.is_empty());
    let shown: usize = app.hits.iter().map(|hit| hit.2.len()).sum();
    assert!(shown > 5000, "only {shown} places on the fitted map");
    assert!(app.tiles.loaded() > 0);
}

#[test]
fn type_filter_narrows_the_map() {
    let (mut harness, _) = harness("filter");
    harness.get_by_label("☰").click();
    harness.run();
    shot(&mut harness, "2-menu");
    harness.get_by_label_contains("Tankstellen").click();
    harness.get_by_label_contains("Ammu-Nation").click();
    harness.run();
    let app = harness.state();
    let wanted = 1 << data::type_index("gas").unwrap() | 1 << data::type_index("ammunation").unwrap();
    let expected = app.places.iter().filter(|place| place.pos.is_some() && place.types & wanted != 0).count();
    let shown: usize = app.hits.iter().map(|hit| hit.2.len()).sum();
    assert!(expected > 20, "{expected}");
    assert_eq!(shown, expected);
    harness.key_press(Button::Escape);
    shot(&mut harness, "3-filtered");
}

#[test]
fn search_finds_and_selects_a_place() {
    let (mut harness, _) = harness("search");
    harness.get_by_role(egui::accesskit::Role::TextInput).click();
    harness.run();
    harness.get_by_role(egui::accesskit::Role::TextInput).type_text("vice regal");
    harness.run();
    shot(&mut harness, "4-search");
    harness.get_by_label_contains("Vice Regal Hotel").click();
    harness.run_steps(40);
    shot(&mut harness, "5-details");
    let app = harness.state();
    let Some(Key::Place(index)) = app.selected else { panic!("nothing selected") };
    assert_eq!(app.places[index].name, "Vice Regal Hotel");
    assert!(app.view.scale >= 0.25);
}

#[test]
fn safe_code_stays_hidden_until_asked() {
    let (mut harness, _) = harness("safe");
    let index = harness.state().places.iter().position(|p| p.safe.is_some()).unwrap();
    let code = harness.state().places[index].safe.as_ref().unwrap().code.clone();
    harness.state_mut().select(Key::Place(index));
    harness.run_steps(40);
    assert_eq!(harness.query_all_by_label_contains(&code).count(), 0);
    harness.get_by_label_contains("Spoiler").click();
    harness.run();
    assert!(harness.query_all_by_label_contains(&code).count() > 0);
    shot(&mut harness, "6-safe");
}

#[test]
fn personal_marker_is_created_found_and_persisted() {
    let (mut harness, dir) = harness("marker");
    harness.state_mut().sheet = Sheet::Edit(Marker { pos: [-3000.0, 1000.0], ..Marker::default() });
    harness.run();
    title_field(&harness).click();
    harness.run();
    title_field(&harness).type_text("Goldene Pistole");
    harness.get_by_label_contains("Waffen").click();
    harness.run();
    shot(&mut harness, "7-editor");
    harness.get_by_label("Speichern").click();
    harness.run();
    harness.get_by_label_contains("Gefunden").click();
    harness.run();
    shot(&mut harness, "8-marker");
    assert_eq!(harness.state().store.progress("weapon"), (1, 1));

    let reopened = Store::open(dir.join("leonida.json"));
    assert_eq!(reopened.markers.len(), 1);
    assert_eq!(reopened.markers[0].title, "Goldene Pistole");
    assert!(reopened.markers[0].found);
}

#[test]
fn back_closes_one_layer_at_a_time() {
    let (mut harness, _) = harness("back");
    let app = harness.state_mut();
    app.query = "hotel".into();
    app.select(Key::Place(0));
    app.sheet = Sheet::Menu;
    assert!(app.back() && matches!(app.sheet, Sheet::None));
    assert!(app.back() && app.selected.is_none());
    assert!(app.back() && app.query.is_empty());
    assert!(!app.back());
}
