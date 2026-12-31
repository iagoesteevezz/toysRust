//! The windows of a monitor that is disconnected here go back to it when it is connected again.
//! Windows does so by itself only sometimes.
use crate::{sys::{self, Monitor}, win};
use std::{thread::sleep, time::Duration};
use windows::Win32::{Foundation::*, Graphics::{Dwm::DWMWA_CLOAKED, Gdi::*}, UI::WindowsAndMessaging::*};

struct Window {
    handle: isize,
    /// Handles are used again by other windows.
    process: u32,
    placement: WINDOWPLACEMENT,
    rect: RECT,
    /// Where Windows left it without its monitor.
    landed: Option<RECT>,
}

/// The windows that were on a monitor, front to back.
pub struct Left {
    area: RECT,
    windows: Vec<Window>,
}

fn placement(w: HWND) -> Option<WINDOWPLACEMENT> {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { GetWindowPlacement(w, &mut p) }.ok().map(|_| p)
}

/// The windows of programs: not the taskbar, the desktop, our own flyout nor those that only exist for Windows.
fn is_program(w: HWND) -> bool {
    const SHELL: [&str; 6] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW", "Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow"];
    // 2: the shell hides it because it is on another virtual desktop. 1: its program does.
    let hidden = win::dwm::<u32>(w, DWMWA_CLOAKED).is_some_and(|c| c & 1 != 0);
    !hidden && !win::ex_style(w).contains(WS_EX_TOOLWINDOW) && !sys::window_text(w).is_empty() && !SHELL.contains(&win::class(w).as_str())
}

fn shifted(r: RECT, (x, y): (i32, i32)) -> RECT {
    RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }
}

impl Left {
    /// To be called before the monitor goes.
    pub fn take(device: &str) -> Option<Self> {
        let own = std::process::id();
        Self::of(device, win::visible_windows().into_iter().filter(|w| win::thread_and_process(*w).1 != own && is_program(*w)))
    }

    fn of(device: &str, windows: impl Iterator<Item = HWND>) -> Option<Self> {
        let monitor = find(device)?;
        let there = windows.filter(|w| unsafe { MonitorFromWindow(*w, MONITOR_DEFAULTTONULL) } == monitor.handle);
        let windows = there.filter_map(|w| Some(Window { handle: w.0 as isize, process: win::thread_and_process(w).1, placement: placement(w)?, rect: win::rect(w)?, landed: None })).collect();
        Some(Self { area: monitor.area, windows })
    }

    /// Once Windows has moved them to another monitor.
    pub fn land(&mut self) {
        self.windows.iter_mut().for_each(|w| w.landed = win::rect(HWND(w.handle as _)));
    }

    /// Forgets those that are closed or that someone has moved since. To be called before the monitor comes back.
    pub fn keep_untouched(&mut self) {
        self.windows.retain(|w| {
            let handle = HWND(w.handle as _);
            unsafe { IsWindow(Some(handle)) }.as_bool() && win::thread_and_process(handle).1 == w.process && (w.landed.is_none() || win::rect(handle) == w.landed)
        });
    }

    /// Puts them where they were. Nothing if the monitor has another size now.
    pub fn restore(&self, device: &str) {
        let Some(area) = find(device).map(|m| m.area) else { return };
        let size = |r: &RECT| (r.right - r.left, r.bottom - r.top);
        if size(&area) != size(&self.area) {
            return;
        }
        let by = (area.left - self.area.left, area.top - self.area.top);
        // From back to front, so the order stays.
        for w in self.windows.iter().rev() {
            w.put(by);
        }
    }
}

impl Window {
    fn put(&self, by: (i32, i32)) {
        let w = HWND(self.handle as _);
        let state = SHOW_WINDOW_CMD(self.placement.showCmd as i32);
        // None of these waits for a program that does not answer.
        let mut p = WINDOWPLACEMENT { rcNormalPosition: shifted(self.placement.rcNormalPosition, by), ..self.placement };
        p.flags |= WPF_ASYNCWINDOWPLACEMENT;
        let mut show = |how: SHOW_WINDOW_CMD| {
            p.showCmd = how.0 as u32;
            let _ = unsafe { SetWindowPlacement(w, &p) };
        };
        match state {
            SW_SHOWMINIMIZED => show(SW_SHOWMINNOACTIVE),
            SW_SHOWMAXIMIZED => {
                // It maximizes on the monitor it is on.
                show(SW_SHOWNOACTIVATE);
                show(SW_SHOWMAXIMIZED);
            }
            _ => {
                show(SW_SHOWNOACTIVATE);
                // One that is snapped to a side is not at its normal position.
                let r = shifted(self.rect, by);
                let _ = unsafe { SetWindowPos(w, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
            }
        }
    }
}

fn find(device: &str) -> Option<Monitor> {
    Monitor::all().into_iter().find(|m| String::from_utf16_lossy(&m.device).trim_end_matches('\0') == device)
}

/// Waits for Windows to finish moving windows after a monitor comes or goes, which it does on its own time.
pub fn settle() {
    // shortcut: a fixed wait; follow EVENT_OBJECT_LOCATIONCHANGE if slow computers need longer.
    sleep(Duration::from_millis(1200));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{Win32::UI::Input::KeyboardAndMouse::GetActiveWindow, core::w};

    /// With windows of its own, on whatever monitors there are.
    #[test]
    fn windows_go_back_to_where_they_were() {
        let screens = Monitor::all();
        let (home, away) = (&screens[0], &screens[screens.len() - 1]);
        let device = String::from_utf16_lossy(&home.device).trim_end_matches('\0').to_string();
        let make = |style: WINDOW_STYLE| unsafe { CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_LAYERED, w!("STATIC"), w!("back"), style | WS_OVERLAPPEDWINDOW, home.area.left + 100, home.area.top + 120, 300, 200, None, None, None, None) }.unwrap();
        let (normal, moved, small) = (make(WS_VISIBLE), make(WS_VISIBLE), make(WS_VISIBLE));
        let _ = unsafe { ShowWindow(small, SW_SHOWMINNOACTIVE) };
        let before = win::rect(normal);
        let mut left = Left::of(&device, [normal, moved, small].into_iter()).unwrap();
        assert_eq!(left.windows.len(), 3);
        // The monitor goes: they are somewhere else, and the user moves one.
        let push = |w, x: i32| unsafe { SetWindowPos(w, None, away.area.left + x, away.area.top + 30, 250, 180, SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
        push(normal, 10);
        push(moved, 10);
        left.land();
        push(moved, 60);
        let by_user = win::rect(moved);
        left.keep_untouched();
        assert_eq!(left.windows.len(), 2);
        let active = unsafe { GetActiveWindow() };
        left.restore(&device);
        // The requests are asynchronous.
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&msg) };
        }
        assert_eq!((win::rect(normal), win::rect(moved)), (before, by_user));
        assert!(unsafe { IsIconic(small) }.as_bool());
        assert_eq!(unsafe { GetActiveWindow() }, active, "it does not take the focus");
        // Another size: they stay.
        left.area.right += 10;
        push(normal, 40);
        let here = win::rect(normal);
        left.restore(&device);
        assert_eq!(win::rect(normal), here);
        for w in [normal, moved, small] {
            let _ = unsafe { DestroyWindow(w) };
        }
    }
}
