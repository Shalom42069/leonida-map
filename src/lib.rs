//! Leonida — an offline map of the GTA VI game world with places, filters and collect-tracking.

pub mod app;
pub mod data;
pub mod map;
pub mod platform;
pub mod store;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: android_activity::AndroidApp) {
    platform::init(android.clone());
    let options = eframe::NativeOptions { android_app: Some(android), ..Default::default() };
    let app = |cc: &eframe::CreationContext| Ok(Box::new(app::App::new(&cc.egui_ctx, platform::data_dir())) as _);
    let _ = eframe::run_native("Leonida", options, Box::new(app));
}
