//! PowerToys' Power Display: brightness, contrast and the other monitor controls, over DDC/CI
//! and WMI. Runs in its own process (`toysrust --power-display`), as PowerDisplay.exe does.
pub mod caps;
pub mod data;
pub mod engine;
pub mod hw;
pub mod process;
pub mod window;
mod windows;
