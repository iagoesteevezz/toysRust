//! The keys of a window that is used without the focus, so that the program in front does not close what it had open.
use super::{window::KEY, *};
use crate::{sys, win};
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

#[derive(PartialEq, Debug)]
enum Take {
    /// For our window.
    Ours,
    /// Closes our window, and not the program in front.
    Close,
    /// Not for us, and says nothing about what the user is doing.
    Pass,
    /// The user went on with their program.
    Leave,
}

fn take(vk: u16, m: Mods, win: bool) -> Take {
    let key = VIRTUAL_KEY(vk);
    let modifier = matches!(key, VK_LWIN | VK_RWIN | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_MENU | VK_LMENU | VK_RMENU);
    // 0xFF is the key that keeps Start from opening.
    if win || modifier || matches!(vk, 0 | 0xFF) {
        return Take::Pass;
    }
    match key {
        VK_F4 if m.alt && !m.ctrl => Take::Close,
        _ if (b'1' as u16..=b'9' as u16).contains(&vk) && m.ctrl && !m.alt && !m.shift => Take::Ours,
        VK_TAB | VK_RETURN | VK_SPACE | VK_ESCAPE | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT if !m.ctrl && !m.alt => Take::Ours,
        _ => Take::Leave,
    }
}

struct Keys {
    hook: HHOOK,
    hwnd: HWND,
    /// The window the user is in.
    front: HWND,
    /// The key of the shortcut that opened ours, which may still be down.
    opened: u16,
    /// Keys whose press was taken: the release must be taken too.
    taken: Vec<u16>,
}

thread_local!(static KEYS: RefCell<Option<Keys>> = const { RefCell::new(None) });

/// Whether the key must not reach any program.
fn on_key(vk: u16, down: bool) -> bool {
    KEYS.with_borrow_mut(|k| {
        let Some(k) = k else { return false };
        if !down {
            if vk == k.opened {
                k.opened = 0;
            }
            return k.taken.iter().position(|t| *t == vk).map(|i| k.taken.swap_remove(i)).is_some();
        }
        let front = unsafe { GetForegroundWindow() };
        // With the focus, the keys come as to any window.
        if vk == k.opened || front == k.hwnd {
            return false;
        }
        let mods = Mods { ctrl: sys::is_down(VK_CONTROL), shift: sys::is_down(VK_SHIFT), alt: sys::is_down(VK_MENU) };
        let what = if front == k.front { take(vk, mods, sys::win_down()) } else { Take::Leave };
        let post = |msg, wp, lp| {
            let _ = unsafe { PostMessageW(Some(k.hwnd), msg, WPARAM(wp), LPARAM(lp)) };
        };
        match what {
            Take::Ours => post(KEY, vk as usize, mods.ctrl as isize | (mods.shift as isize) << 1),
            Take::Close => post(WM_CLOSE, 0, 0),
            Take::Pass => return false,
            Take::Leave => {
                post(KEY, 0, 0);
                return false;
            }
        }
        if !k.taken.contains(&vk) {
            k.taken.push(vk);
        }
        true
    })
}

unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let vk = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) }.vkCode as u16;
        if on_key(vk, matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// Whether our window has to take the focus to be of any use.
fn needs_focus(front: HWND) -> bool {
    let mut reader = windows::core::BOOL(0);
    let _ = unsafe { SystemParametersInfoW(SPI_GETSCREENREADER, 0, Some(&mut reader as *mut _ as *mut _), Default::default()) };
    // The keys of a program run as administrator do not reach us, and Start and the search cover every window.
    reader.as_bool() || win::out_of_reach(front) || ["STARTMENUEXPERIENCEHOST.EXE", "SHELLEXPERIENCEHOST.EXE", "SEARCHHOST.EXE"].iter().any(|p| sys::process_path(front).to_uppercase().ends_with(p))
}

/// Starts taking the keys. False if the window needs the focus instead.
pub(super) fn start(hwnd: HWND, opened: u16) -> bool {
    stop();
    let front = unsafe { GetForegroundWindow() };
    if front == hwnd || needs_focus(front) {
        return false;
    }
    // Installed last, it sees the keys before the resident process does.
    let Ok(hook) = (unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(sys::instance()), 0) }) else { return false };
    KEYS.set(Some(Keys { hook, hwnd, front, opened, taken: vec![] }));
    true
}

/// The window is gone: a key still held must not go on repeating in the program that comes back.
pub(super) fn drain() {
    let end = Instant::now() + Duration::from_secs(1);
    let mut msg = MSG::default();
    while Instant::now() < end && KEYS.with_borrow(|k| k.as_ref().is_some_and(|k| !k.taken.is_empty())) {
        unsafe {
            MsgWaitForMultipleObjectsEx(None, 50, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
    stop();
}

/// Whether it was taking them.
pub(super) fn stop() -> bool {
    KEYS.take().map(|k| unsafe { UnhookWindowsHookEx(k.hook) }).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_keys_that_choose_are_taken() {
        let none = Mods::default();
        let ctrl = Mods { ctrl: true, ..none };
        let alt = Mods { alt: true, ..none };
        for k in [VK_DOWN, VK_TAB, VK_RETURN, VK_ESCAPE] {
            assert_eq!(take(k.0, none, false), Take::Ours);
        }
        assert_eq!((take(VK_1.0, ctrl, false), take(VK_1.0, none, false), take(VK_0.0, ctrl, false)), (Take::Ours, Take::Leave, Take::Leave));
        assert_eq!((take(VK_TAB.0, alt, false), take(VK_F4.0, alt, false), take(VK_C.0, ctrl, false)), (Take::Leave, Take::Close, Take::Leave));
        // The shortcut that opened it, still down.
        assert_eq!((take(VK_V.0, Mods { shift: true, ..none }, true), take(VK_LSHIFT.0, none, false), take(0xFF, none, false)), (Take::Pass, Take::Pass, Take::Pass));
    }
}
