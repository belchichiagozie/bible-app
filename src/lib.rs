//! Study Bible: a personal, offline Bible study app.
#[cfg(target_os = "android")]
mod android;
pub mod app;
pub mod doc;
pub mod find;
pub mod library;
#[cfg(target_os = "macos")]
pub mod menu;
pub mod pages;
pub mod plan;
pub mod platform;
pub mod refs;
pub mod search;
pub mod store;
pub mod theme;
pub mod translations;
#[cfg(target_os = "macos")]
pub mod windows;

pub const TITLE: &str = "Study Bible";
