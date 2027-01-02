//! Drop Shelf: a small shelf that holds what is dragged, to take it somewhere else later. Shaking the mouse
//! while dragging shows it, and so does a shortcut.
mod items;
mod ole;
mod shake;
#[cfg(test)]
mod tests;
mod window;

use super::*;
use crate::{app::log_err, win};
use shake::Shake;
use std::{sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, thread::JoinHandle};
use window::{Asks, Shared, Wake};
use windows::Win32::UI::WindowsAndMessaging::{GUI_INMOVESIZE, GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP};

pub const KEY: &str = "DropShelf";
/// After the mouse is let go, what was dropped has this long to arrive before an empty shelf that a shake showed goes.
const T_LET_GO: usize = 0;

struct Open {
    asks: Arc<Asks>,
    thread: JoinHandle<()>,
}

impl Open {
    fn alive(&self) -> bool {
        !self.thread.is_finished() && !self.asks.close.load(SeqCst)
    }
    fn close(&self) {
        self.asks.close.store(true, SeqCst);
        self.asks.wake.set();
    }
}

pub struct DropShelf {
    cx: Cx,
    hotkey: Hotkey,
    by_shaking: bool,
    sensitivity: usize,
    excluded: Vec<String>,
    shared: Arc<Shared>,
    shake: Shake,
    /// Buttons of the mouse that are down, as bits.
    held: u32,
    /// A shake showed the shelf and the mouse has not been let go.
    shaken: bool,
    open: Option<Open>,
}

/// Whether the mouse is dragging something right now.
fn dragging() -> bool {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // 0: the thread in front.
    unsafe { GetGUIThreadInfo(0, &mut info) }.is_ok() && !info.hwndCapture.is_invalid() && shake::is_drag(info.flags.0 & GUI_INMOVESIZE.0 != 0, &win::class(info.hwndCapture))
}

impl DropShelf {
    pub fn new(cx: Cx) -> Self {
        let dir = cx.store.root.join(KEY).join("Items");
        // What was left by a run that did not end well.
        items::sweep(&dir);
        Self { cx, hotkey: Hotkey::default(), by_shaking: true, sensitivity: 1, excluded: vec![], shared: Arc::new(Shared::new(dir)), shake: Shake::default(), held: 0, shaken: false, open: None }
    }

    /// Beside the pointer. With `keys`, the shortcut's key, it can be used with the keyboard at once.
    fn show(&mut self, keys: Option<u8>) {
        // What is dragged out of the shelf does not move it.
        if self.shared.dragging.load(SeqCst) || sys::is_excluded(unsafe { GetForegroundWindow() }, &self.excluded) {
            return;
        }
        let at = window::place(sys::cursor());
        if let Some(open) = self.open.as_ref().filter(|o| o.alive()) {
            *open.asks.go.lock().unwrap_or_else(|e| e.into_inner()) = Some(at);
            return open.asks.wake.set();
        }
        let wake = match Wake::new() {
            Ok(w) => w,
            Err(e) => return log_err("show the drop shelf", Err(e)),
        };
        let asks = Arc::new(Asks { close: AtomicBool::new(false), close_if_empty: AtomicBool::new(false), go: Default::default(), wake });
        let (shared, theirs) = (self.shared.clone(), asks.clone());
        let thread = std::thread::Builder::new().name("drop shelf".into()).spawn(move || log_err("show the drop shelf", window::run(shared, theirs, at, keys)));
        match thread {
            Ok(thread) => self.open = Some(Open { asks, thread }),
            Err(e) => log_err("show the drop shelf", Err::<(), _>(e)),
        }
    }

    fn mouse(&mut self, dx: i32, dy: i32, buttons: u32) {
        for (n, (down, up)) in [(RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP), (RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP)].into_iter().enumerate() {
            if buttons & down != 0 {
                if self.held == 0 {
                    self.shake = Shake::new(self.sensitivity, sys::Monitor::at(sys::cursor()).scale);
                }
                self.held |= 1 << n;
            }
            if buttons & up != 0 {
                self.held &= !(1 << n);
                if self.held == 0 && std::mem::take(&mut self.shaken) && self.shared.close_empty.load(SeqCst) {
                    sys::set_timer(self.cx.timer(T_LET_GO), 500);
                }
            }
        }
        // With no button down this is all that a movement costs.
        if self.held != 0 && (dx, dy) != (0, 0) && self.shake.moved(sys::cursor().x, sys::now()) && dragging() {
            self.shaken = true;
            self.show(None);
        }
    }
}

impl Module for DropShelf {
    fn configure(&mut self, p: &Props) {
        self.hotkey = p.hotkey("activation_shortcut", keys(true, false, true, false, b'B'));
        self.by_shaking = p.bool("shake", true);
        self.sensitivity = p.int("sensitivity", 1, 0..=2) as usize;
        self.excluded = p.excluded_apps();
        self.shared.keep.store(p.bool("keep", false), SeqCst);
        self.shared.close_empty.store(p.bool("close_empty", true), SeqCst);
        (self.held, self.shaken) = (0, false);
        sys::use_raw_mouse(self.cx.index, self.by_shaking);
    }
    fn hotkeys(&self) -> Vec<(u8, Hotkey, bool)> {
        vec![(0, self.hotkey, false)]
    }
    fn event(&mut self, ev: &Event) {
        match *ev {
            Event::Hotkey { .. } => match self.open.as_ref().filter(|o| o.alive()) {
                Some(open) => open.close(),
                None => self.show(Some(self.hotkey.key)),
            },
            Event::RawMouse { dx, dy, buttons } if self.by_shaking => self.mouse(dx, dy, buttons),
            Event::Timer(t) if t == self.cx.timer(T_LET_GO) => {
                sys::kill_timer(t);
                if let Some(open) = &self.open {
                    open.asks.close_if_empty.store(true, SeqCst);
                    open.asks.wake.set();
                }
            }
            _ => {}
        }
    }
}

impl Drop for DropShelf {
    fn drop(&mut self) {
        sys::use_raw_mouse(self.cx.index, false);
        sys::kill_timer(self.cx.timer(T_LET_GO));
        // Not waited for: it may be in the middle of a drag, and this thread must not stop.
        if let Some(open) = &self.open {
            open.close();
        }
        self.shared.items().clear();
        items::sweep(&self.shared.dir);
        let _ = std::fs::remove_dir(&self.shared.dir);
        let _ = self.shared.dir.parent().map(std::fs::remove_dir);
    }
}
