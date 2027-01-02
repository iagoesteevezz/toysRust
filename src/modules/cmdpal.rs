//! Command Palette in the resident process: its shortcuts and PowerToys' events show the palette,
//! which runs on its own.
use super::{Cx, Module};
use crate::{cmdpal::{dock, settings::{self, Config}, window}, settings::{Hotkey, Props}, sys::{self, Event}};
use windows::Win32::Foundation::RECT;

/// PowerToys' two events come first, then the shortcut, then those of single commands.
pub(crate) const SHORTCUT: u8 = 2;
/// The id of its OS hotkey in the host window (WM_HOTKEY): unlike the module index, any number.
pub(crate) const OS_HOTKEY: i32 = 0x7A01;
/// The shortcut of the dock, after those of up to 200 commands.
const DOCK: u8 = 250;
const T_SCREENS: usize = 0;

pub struct CmdPal {
    cx: Cx,
    cfg: Config,
    /// The settings the dock was started with, if it was.
    dock: Option<DockLook>,
    /// The activation shortcut, while Windows holds it as an OS hotkey (PowerToys' low-level hook off).
    os_hotkey: Option<Hotkey>,
}

/// What the dock has to be started again for: its settings and options, and the screens it may be on.
#[derive(PartialEq)]
struct DockLook(settings::Dock, [bool; 2], Option<Hotkey>, Vec<(RECT, [u16; 32], f32)>);

impl CmdPal {
    pub fn new(cx: Cx) -> Self {
        Self { cx, cfg: Config::default(), dock: None, os_hotkey: None }
    }

    fn restart_dock(&mut self) {
        let screens = || sys::Monitor::all().iter().map(|m| (m.area, m.device, m.scale)).collect();
        let dock = self.cfg.enable_dock.then(|| DockLook(self.cfg.dock.clone(), [self.cfg.dock_across, self.cfg.dock_remember], self.cfg.dock_hotkey, screens()));
        if dock != self.dock {
            dock::close(self.cx.private);
            if dock.is_some() {
                dock::start(&self.cx.store.root, self.cx.private);
            }
            self.dock = dock;
        }
    }
}

/// What Windows is to hold. Nothing while shortcuts may be left to the program in front: an OS hotkey
/// never reaches it, and the hook can let it through.
fn os_hotkey(cfg: &Config, may_leave: bool) -> Option<Hotkey> {
    cfg.hotkey.filter(|h| h.key != 0 && !cfg.use_low_level_hook && !may_leave)
}

impl Module for CmdPal {
    /// Its options are in Command Palette's own file; PowerToys' only says that they changed.
    fn configure(&mut self, _: &Props) {
        self.cfg = Config::load(&settings::folder(&self.cx.store.root, self.cx.private));
        self.restart_dock();
    }

    /// PowerToys' "Use low-level keyboard hook", off by default: the shortcut is an OS hotkey,
    /// matched by Windows itself. It still fires when another program swallows the modifier key
    /// first (a bare-Alt dictation tool); the keyboard hook never sees the chord there.
    /// Here and not in `configure`: it also depends on the shortcuts left to other programs.
    fn files_changed(&mut self) {
        let wanted = os_hotkey(&self.cfg, sys::may_leave_shortcuts());
        if wanted != self.os_hotkey {
            if self.os_hotkey.take().is_some() {
                sys::unregister_os_hotkey(OS_HOTKEY);
            }
            self.os_hotkey = wanted.filter(|h| sys::register_os_hotkey(OS_HOTKEY, *h));
        }
    }

    fn hotkeys(&self) -> Vec<(u8, Hotkey, bool)> {
        // While Windows holds it as an OS hotkey the hook must not answer to it too.
        let own = if self.os_hotkey.is_some() { None } else { self.cfg.hotkey.map(|h| (SHORTCUT, h, false)) };
        let commands = self.cfg.command_hotkeys.iter().take(200).enumerate().map(|(i, h)| (SHORTCUT + 1 + i as u8, h.0, false));
        let dock = self.cfg.dock_hotkey.filter(|_| self.cfg.enable_dock).map(|h| (DOCK, h, false));
        own.into_iter().chain(commands).chain(dock).collect()
    }

    fn event(&mut self, ev: &Event) {
        let id = match *ev {
            Event::Hotkey { id, .. } => id,
            // Several arrive together, also when a dock takes its place, and the screens need a moment to settle.
            Event::DisplayChange if self.dock.is_some() => return sys::set_timer(self.cx.timer(T_SCREENS), 700),
            Event::Timer(t) if t == self.cx.timer(T_SCREENS) => {
                sys::kill_timer(t);
                return self.restart_dock();
            }
            _ => return,
        };
        match id {
            0 => window::toggle(&self.cx.store.root, self.cx.private),
            1 => window::close(self.cx.private),
            _ if self.cfg.ignore_full_screen && crate::sys::full_screen() => {}
            SHORTCUT => window::toggle(&self.cx.store.root, self.cx.private),
            DOCK => dock::focus(self.cx.private, self.cfg.dock_primary_first),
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
        if self.os_hotkey.is_some() {
            sys::unregister_os_hotkey(OS_HOTKEY);
        }
        window::close(self.cx.private);
        dock::close(self.cx.private);
    }
}

#[cfg(test)]
#[test]
fn windows_holds_the_shortcut_only_if_nothing_else_may_need_it() {
    let keys = Hotkey { alt: true, key: 0x20, ..Default::default() };
    let cfg = |low| Config { hotkey: Some(keys), use_low_level_hook: low, ..Default::default() };
    assert_eq!((os_hotkey(&cfg(false), false), os_hotkey(&cfg(true), false), os_hotkey(&cfg(false), true)), (Some(keys), None, None));
    assert_eq!(os_hotkey(&Config { hotkey: Some(Hotkey::default()), ..Default::default() }, false), None);
}
