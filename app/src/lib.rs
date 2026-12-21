//! Leonida B: an offline map of Leonida as a single native Rust library.
//!
//! `app` + `ui` are the whole application and know nothing about Android; `gl` draws what
//! they produce; `android` is the thin activity glue. The same code renders headless on a
//! desktop through `src/bin/shot.rs`, which is how the UI is tested without a device.

pub mod app;
pub mod data;
pub mod declutter;
pub mod draw;
pub mod geom;
pub mod gesture;
pub mod gl;
pub mod i18n;
pub mod icons;
pub mod search;
pub mod store;
mod ui;
pub mod view;

#[cfg(target_os = "android")]
mod android;
