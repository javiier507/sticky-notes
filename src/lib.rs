//! Offline sticky notes desktop application.

pub mod app;
mod icon;
pub mod layout;
pub mod logging;
mod native;
pub mod store;
pub mod ui;

pub use ui::run;
