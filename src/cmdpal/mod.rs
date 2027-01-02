//! Command Palette. The files are Command Palette's own (`settings.json`, `state.json` and
//! `bookmarks.json`), so both programs share them. The window is a process of its own.
pub mod options;
pub mod pages;
pub mod settings;
#[cfg(windows)]
pub mod os;
#[cfg(windows)]
pub mod ext;
#[cfg(windows)]
pub mod dock;
#[cfg(windows)]
mod back;
#[cfg(windows)]
mod screens;
/// The extension SDK of Command Palette, generated from its `.winmd` with `windows-bindgen`.
#[cfg(windows)]
#[rustfmt::skip]
#[allow(warnings, clippy::all)]
mod sdk;
#[cfg(windows)]
pub mod window;
#[cfg(windows)]
pub mod settings_window;
#[cfg(test)]
mod tests;

/// Name of the module in PowerToys' `enabled` map and of its folder.
pub const KEY: &str = "CmdPal";
pub const SHOW_EVENT: &str = "PowerToysCmdPal-ShowEvent-62336fcd-8611-4023-9b30-091a6af4cc5a";
pub const EXIT_EVENT: &str = "PowerToysCmdPal-ExitEvent-eb73f6be-3f22-4b36-aee3-62924ba40bfd";
pub const FLAG: &str = "--cmdpal";
pub const SETTINGS_FLAG: &str = "--cmdpal-settings";
pub const DOCK_FLAG: &str = "--cmdpal-dock";
