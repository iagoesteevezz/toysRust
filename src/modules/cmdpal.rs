//! Command Palette in the resident process: its shortcuts and PowerToys' events show the palette,
//! which runs on its own.
use super::{Cx, Module};
use crate::{cmdpal::{dock, settings::{self, Config}, window}, settings::{Hotkey, Props}, sys::{self, Event}};

/// PowerToys' two events come first, then the shortcut, then those of single commands.
pub(crate) const SHORTCUT: u8 = 2;
/// The id of its OS hotkey in the host window (WM_HOTKEY): unlike the module index, any number.
pub(crate) const OS_HOTKEY: i32 = 0x7A01;

pub struct CmdPal {
    cx: Cx,
    cfg: Config,
    /// The settings the dock was started with, if it was.
    dock: Option<settings::Dock>,
    /// Whether Windows holds the activation shortcut as an OS hotkey (PowerToys' low-level hook off).
    os_hotkey: bool,
}

impl CmdPal {
    pub fn new(cx: Cx) -> Self {
        Self { cx, cfg: Config::default(), dock: None, os_hotkey: false }
    }
}

impl Module for CmdPal {
    /// Its options are in Command Palette's own file; PowerToys' only says that they changed.
    fn configure(&mut self, _: &Props) {
        self.cfg = Config::load(&settings::folder(&self.cx.store.root, self.cx.private));
        // Started again when its settings change.
        let dock = self.cfg.enable_dock.then(|| self.cfg.dock.clone());
        if dock != self.dock {
            dock::close(self.cx.private);
            if dock.is_some() {
                dock::start(&self.cx.store.root, self.cx.private);
            }
            self.dock = dock;
        }
        // PowerToys' "Use low-level keyboard hook", off by default: the shortcut is an OS hotkey,
        // matched by Windows itself. It still fires when another program swallows the modifier key
        // first (a bare-Alt dictation tool); the keyboard hook never sees the chord there.
        if self.os_hotkey {
            sys::unregister_os_hotkey(OS_HOTKEY);
            self.os_hotkey = false;
        }
        if !self.cfg.use_low_level_hook && let Some(h) = self.cfg.hotkey.filter(|h| h.key != 0) {
            self.os_hotkey = sys::register_os_hotkey(OS_HOTKEY, h);
        }
    }

    fn hotkeys(&self) -> Vec<(u8, Hotkey, bool)> {
        // While Windows holds it as an OS hotkey the hook must not answer to it too.
        let own = if self.os_hotkey { None } else { self.cfg.hotkey.map(|h| (SHORTCUT, h, false)) };
        let commands = self.cfg.command_hotkeys.iter().take(200).enumerate().map(|(i, h)| (SHORTCUT + 1 + i as u8, h.0, false));
        own.into_iter().chain(commands).collect()
    }

    fn event(&mut self, ev: &Event) {
        let Event::Hotkey { id, .. } = *ev else { return };
        match id {
            0 => window::toggle(&self.cx.store.root, self.cx.private),
            1 => window::close(self.cx.private),
            _ if self.cfg.ignore_full_screen && crate::sys::full_screen() => {}
            SHORTCUT => window::toggle(&self.cx.store.root, self.cx.private),
            n => {
                if let Some((_, command)) = self.cfg.command_hotkeys.get((n - SHORTCUT - 1) as usize) {
                    window::command(&self.cx.store.root, self.cx.private, command);
                }
            }
        }
    }
}

/// Turning it off ends the palette.
impl Drop for CmdPal {
    fn drop(&mut self) {
        if self.os_hotkey {
            sys::unregister_os_hotkey(OS_HOTKEY);
        }
        window::close(self.cx.private);
        dock::close(self.cx.private);
    }
}
