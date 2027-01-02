//! The real window around a `View`: messages, title bar, backdrop, painting and the message loop.
use super::{access, gfx::Renderer, glass::{self, Glass}, hotkey, quiet, theme::Theme, *};
use crate::{app::log_err, material::{self, Kind}, prefs, sys};
use std::{cell::RefCell, mem::size_of_val};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{DataExchange::*, Memory::*, SystemInformation::GetTickCount64, Threading::INFINITE},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::Ime::*, Shell::ABN_FULLSCREENAPP, WindowsAndMessaging::*},
    },
    core::*,
};

pub const CAPTION: f32 = 48.;
pub const CAP_MIN: Id = 2;
pub const CAP_MAX: Id = 4;
pub const CAP_CLOSE: Id = 6;
/// What Windows tells a bar of the screen's edge (`APPBARDATA::uCallbackMessage`).
pub const APPBAR: u32 = WM_APP + 40;
/// Asks a window of `run_quiet` to come back to the front.
pub const COME: u32 = WM_APP + 41;
/// A key taken for a window without the focus, or 0 when the user goes on with something else.
pub(super) const KEY: u32 = WM_APP + 42;
pub(super) const WM_ACTIONS: u32 = WM_APP + 10;
const T_PAINT: usize = 1;
const T_CLOSE: usize = 2;

pub struct Options {
    pub class: PCWSTR,
    pub title: String,
    /// In device-independent pixels.
    pub size: (f32, f32),
    pub min: (f32, f32),
    pub icon: HICON,
    /// A borderless panel next to this rectangle that closes when something else is clicked.
    pub flyout: Option<RECT>,
    /// Never shown to the user nor activated: for tests.
    pub hidden: bool,
    /// Wakes the view with `Notice::Signal`.
    pub signal: Option<HANDLE>,
    pub on_signal: fn(HANDLE),
}

/// The part of the screen being covered, and the frame and style to go back to.
type Cover = ((i32, i32, i32, i32), RECT, isize);

struct Window {
    ui: Ui,
    view: Box<dyn View>,
    renderer: Option<Renderer>,
    min: (f32, f32),
    flyout: bool,
    /// What shows behind what we leave transparent; `Solid` is nothing.
    material: Kind,
    glass: Option<Glass>,
    /// What the glass is made of.
    look: material::Glass,
    themed: Option<(bool, Kind, u8, u8)>,
    full: Option<Cover>,
    hidden: bool,
    /// Never takes the focus from the program in front unless it has to.
    quiet: bool,
    /// A quiet one that stays over the rest until it is closed.
    stays: bool,
}

thread_local!(static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) });

/// None while the window is already busy, as in messages sent by our own calls.
fn with<R>(f: impl FnOnce(&mut Window) -> R) -> Option<R> {
    WINDOW.with(|w| w.try_borrow_mut().ok()?.as_mut().map(f))
}

pub(super) fn clipboard_text() -> String {
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(Some(sys::host())).is_err() {
            return String::new();
        }
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h| {
            let mem = HGLOBAL(h.0);
            let p = GlobalLock(mem) as *const u16;
            if p.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(p, GlobalSize(mem) / 2);
            let s = String::from_utf16_lossy(&all[..all.iter().position(|c| *c == 0).unwrap_or(all.len())]);
            let _ = GlobalUnlock(mem);
            Some(s)
        });
        let _ = CloseClipboard();
        text.unwrap_or_default()
    }
}

fn set_attribute<T>(hwnd: HWND, which: DWMWINDOWATTRIBUTE, v: T) -> bool {
    unsafe { DwmSetWindowAttribute(hwnd, which, &v as *const _ as *const _, size_of_val(&v) as u32) }.is_ok()
}

impl Window {
    /// Matches the frame and the backdrop to the theme the view chose.
    fn dress(&mut self, hwnd: HWND) {
        let mut choice = prefs::material();
        if let Some(own) = self.ui.material {
            (choice.window, choice.flyout) = (own, own);
        }
        let plain = self.ui.th.contrast || self.full.is_some() || material::system_plain() || self.ui.th.black && !self.flyout;
        let kind = choice.now(self.flyout, self.ui.maximized, plain);
        let layer = material::layer(kind, self.flyout, choice.glass);
        self.look = layer.unwrap_or(choice.glass);
        let kind = if layer.is_some() { Kind::Glass } else { kind };
        let (frost, saturation) = layer.map_or((0, 0), |g| (g.frost, g.saturation));
        let look = (self.ui.th.dark, kind, frost, saturation);
        if self.themed.replace(look) == Some(look) {
            return;
        }
        set_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, BOOL::from(look.0));
        // Fails before Windows 11 22H2: then the background is solid.
        self.material = if glass::dress(hwnd, kind, frost, saturation, &mut self.glass) { kind } else { Kind::Solid };
    }

    /// The color under everything that is drawn.
    fn background(&self) -> Argb {
        let th = &self.ui.th;
        match self.material {
            // Dimmed, with the screen still visible behind.
            _ if self.full.is_some() => Argb { a: 120, r: 0, g: 0, b: 0 },
            Kind::Solid if self.ui.under.is_some_and(|c| c.a > 0) => self.ui.under.unwrap().solid(),
            _ if self.ui.under.is_some() => self.ui.under.unwrap(),
            Kind::Mica | Kind::MicaAlt => th.back.alpha(0.),
            // Acrylic is lighter than a window, so it is toned down.
            Kind::Acrylic => th.back.alpha(0.6),
            Kind::Glass => material::glass_back(self.look, th.dark, th.back, th.card).0,
            Kind::Solid | Kind::Default => th.back,
        }
    }

    fn paint(&mut self, hwnd: HWND) {
        self.ui.now = unsafe { GetTickCount64() } as f64;
        if unsafe { IsIconic(hwnd) }.as_bool() {
            return;
        }
        // Over glass the faint texts are stronger.
        let had = self.material;
        let inks = (had == Kind::Glass).then(|| {
            let th = &mut self.ui.th;
            let (ink2, ink3) = material::glass_inks(th.dark);
            (std::mem::replace(&mut th.ink2, ink2), std::mem::replace(&mut th.ink3, ink3))
        });
        self.ui.pass(&mut *self.view);
        self.ui.drop_recorder();
        if let Some((ink2, ink3)) = inks {
            (self.ui.th.ink2, self.ui.th.ink3) = (ink2, ink3);
        }
        self.dress(hwnd);
        // The pass used the inks of the material that was there.
        if (had == Kind::Glass) != (self.material == Kind::Glass) {
            repaint(hwnd);
        }
        let size = ((self.ui.size.0 * self.ui.scale).round() as u32, (self.ui.size.1 * self.ui.scale).round() as u32);
        let back = self.background();
        // A lost graphics device is replaced once; if that fails too, the next paint tries again.
        for _ in 0..2 {
            if self.renderer.is_none() {
                match Renderer::for_window(hwnd, size) {
                    Ok(r) => self.renderer = Some(r),
                    Err(e) => return log_err("create the graphics device", Err(e)),
                }
            }
            let r = self.renderer.as_mut().unwrap();
            match r.resize(size).and_then(|_| r.draw(self.ui.layers(), back, self.ui.scale)) {
                Ok(()) => break,
                Err(e) => {
                    log_err("draw", Err(&e));
                    self.renderer = None;
                }
            }
        }
        unsafe {
            match self.ui.next_paint() {
                Some(t) if t <= self.ui.now => {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                Some(t) => {
                    SetTimer(Some(hwnd), T_PAINT, (t - self.ui.now).max(10.) as u32, None);
                }
                None => {
                    let _ = KillTimer(Some(hwnd), T_PAINT);
                }
            }
        }
    }

    /// What must be done to the window after the view asked to cover the screen, or to stop.
    fn reframe(&mut self, hwnd: HWND) -> Option<Box<dyn FnOnce()>> {
        let want = self.ui.full;
        if want == self.full.map(|f| f.0) {
            return None;
        }
        let mut old = RECT::default();
        let _ = unsafe { GetWindowRect(hwnd, &mut old) };
        let (frame, style) = self.full.map_or((old, unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) }), |f| (f.1, f.2));
        self.full = want.map(|w| (w, frame, style));
        // Painting it again restores the backdrop.
        self.themed = None;
        if want.is_some() {
            self.material = Kind::Solid;
        }
        let hidden = self.hidden;
        // Outside the borrow, because these send messages.
        Some(Box::new(move || unsafe {
            let (mut x, y, w, h, style) = match want {
                Some((l, t, r, b)) => (l, t, r - l, b - t, (WS_POPUP | WS_VISIBLE).0 as isize),
                None => (frame.left, frame.top, frame.right - frame.left, frame.bottom - frame.top, style),
            };
            if hidden {
                x = -20_000;
            }
            if want.is_some() {
                set_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
            }
            set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, if want.is_some() { DWMWCP_DONOTROUND } else { DWMWCP_DEFAULT });
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);
            let above = if want.is_some() && !hidden { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let flags = SWP_FRAMECHANGED | if hidden { SWP_NOACTIVATE } else { SET_WINDOW_POS_FLAGS(0) };
            let _ = SetWindowPos(hwnd, Some(above), x, y, w, h, flags);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }))
    }

    fn resized(&mut self, hwnd: HWND) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(hwnd, &mut r) };
        self.ui.scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.;
        self.ui.size = (r.right as f32 / self.ui.scale, r.bottom as f32 / self.ui.scale);
        self.ui.maximized = unsafe { IsZoomed(hwnd) }.as_bool();
    }
}

fn point(lp: LPARAM) -> POINT {
    POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 }
}

fn mods() -> Mods {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    Mods { ctrl: down(VK_CONTROL), shift: down(VK_SHIFT), alt: down(VK_MENU) }
}

fn track_leave(hwnd: HWND, flags: TRACKMOUSEEVENT_FLAGS) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | flags, hwndTrack: hwnd, dwHoverTime: 0 };
    let _ = unsafe { TrackMouseEvent(&mut t) };
}

fn repaint(hwnd: HWND) {
    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
}

/// Caption button under a hit-test code.
fn caption_id(hit: u32) -> Option<(Id, u32)> {
    match hit {
        HTMINBUTTON => Some((CAP_MIN, SC_MINIMIZE)),
        HTMAXBUTTON => Some((CAP_MAX, SC_MAXIMIZE)),
        HTCLOSE => Some((CAP_CLOSE, SC_CLOSE)),
        _ => None,
    }
}

fn system_command(hwnd: HWND, mut command: u32) {
    if command == SC_MAXIMIZE && unsafe { IsZoomed(hwnd) }.as_bool() {
        command = SC_RESTORE;
    }
    let _ = unsafe { PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(command as usize), LPARAM(0)) };
}

/// What the view left to do once nobody holds it.
fn work() {
    for work in with(|w| std::mem::take(&mut w.ui.after)).into_iter().flatten() {
        work();
    }
}

/// Input for the view, in its own coordinates.
fn input(hwnd: HWND, f: impl FnOnce(&mut Ui, &mut dyn View)) {
    let close = with(|w| {
        w.ui.now = unsafe { GetTickCount64() } as f64;
        f(&mut w.ui, &mut *w.view);
        std::mem::take(&mut w.ui.close)
    });
    repaint(hwnd);
    // A hidden window is never painted, so what it was asked (to show itself, to leave) is done now.
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        work();
    }
    if close == Some(true) {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

/// What is under a point of a flyout that can be moved and resized.
fn strip_hit((x, y): (f32, f32), (w, h): (f32, f32), (top, bottom): (f32, f32), empty: bool) -> u32 {
    const EDGE: f32 = 6.;
    match (x < EDGE, x >= w - EDGE, y < EDGE, y >= h - EDGE) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, ..) => HTLEFT,
        (_, true, ..) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (.., true) => HTBOTTOM,
        _ if empty && (y < top || y >= h - bottom) => HTCAPTION,
        _ => HTCLIENT,
    }
}

fn hit_test(hwnd: HWND, screen: POINT, normal: LRESULT) -> LRESULT {
    if normal.0 != HTCLIENT as isize {
        return normal;
    }
    let mut p = screen;
    let _ = unsafe { ScreenToClient(hwnd, &mut p) };
    let hit = with(|w| {
        // Hidden ones are never dragged; Command Palette's dock is one of them until it places itself.
        let at = (p.x as f32 / w.ui.scale, p.y as f32 / w.ui.scale);
        if let (true, Some(strips)) = (w.flyout, w.ui.strips) {
            return strip_hit(at, w.ui.size, strips, w.ui.node_at(w.ui.flip(at)).is_none());
        }
        if w.flyout || w.hidden || w.full.is_some() {
            return HTCLIENT;
        }
        match w.ui.node_at(w.ui.flip(at)).map(|n| n.id) {
            // The thin top border goes first: it is the only way to grab it.
            Some(CAP_CLOSE | CAP_MAX | CAP_MIN) | None if at.1 < 5. && !w.ui.maximized => HTTOP,
            Some(CAP_CLOSE) => HTCLOSE,
            // Windows shows its Snap Layouts over this one.
            Some(CAP_MAX) => HTMAXBUTTON,
            Some(CAP_MIN) => HTMINBUTTON,
            Some(_) => HTCLIENT,
            None if at.1 < CAPTION && !w.ui.light_popup() => HTCAPTION,
            None => HTCLIENT,
        }
    });
    LRESULT(hit.unwrap_or(HTCLIENT) as isize)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let default = || unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.;
    let client = |p: POINT| (p.x as f32 / scale, p.y as f32 / scale);
    let from_screen = |mut p: POINT| {
        let _ = unsafe { ScreenToClient(hwnd, &mut p) };
        client(p)
    };
    match msg {
        WM_NCCALCSIZE if wp.0 != 0 => {
            if with(|w| w.flyout || w.stays || w.full.is_some()).unwrap_or(false) {
                return LRESULT(0);
            }
            // The normal frame, except that our title bar takes the place of Windows'.
            let r = unsafe { &mut (*(lp.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0] };
            let top = r.top;
            default();
            r.top = top;
            if unsafe { IsZoomed(hwnd) }.as_bool() {
                // A maximized window hangs over the edges of the screen.
                let dpi = unsafe { GetDpiForWindow(hwnd) };
                r.top += unsafe { GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
            }
        }
        WM_NCHITTEST => return hit_test(hwnd, point(lp), default()),
        WM_GETMINMAXINFO => {
            let (w, h) = with(|w| w.min).unwrap_or_default();
            let info = unsafe { &mut *(lp.0 as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT { x: (w * scale) as i32, y: (h * scale) as i32 };
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            with(|w| w.paint(hwnd));
            if let Some(Some(change)) = with(|w| w.reframe(hwnd)) {
                change();
            }
            work();
            let active = with(|w| {
                access::update(hwnd, &w.ui);
                w.ui.active_window
            });
            hotkey::sync_hook(hwnd, active == Some(true));
        }
        WM_SIZE => {
            if wp.0 as u32 == SIZE_MINIMIZED {
                leave(hwnd);
            }
            with(|w| w.resized(hwnd));
            repaint(hwnd);
            // Painted now, so the contents follow the edge being dragged.
            let _ = unsafe { UpdateWindow(hwnd) };
        }
        WM_MOVE => {
            input(hwnd, |ui, v| v.notice(ui, Notice::Moved));
            return default();
        }
        WM_ENTERSIZEMOVE => {
            with(|w| w.ui.sizing = true);
        }
        WM_EXITSIZEMOVE => {
            input(hwnd, |ui, v| {
                ui.sizing = false;
                v.notice(ui, Notice::Placed);
            });
        }
        WM_DPICHANGED => {
            let r = unsafe { &*(lp.0 as *const RECT) };
            // A window that covers a monitor keeps doing so.
            let r = match with(|w| w.full).flatten() {
                Some(((left, top, right, bottom), ..)) if !with(|w| w.hidden).unwrap_or(false) => &RECT { left, top, right, bottom },
                _ => r,
            };
            let _ = unsafe { SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
            with(|w| w.resized(hwnd));
            repaint(hwnd);
        }
        WM_TIMER => match wp.0 {
            T_CLOSE => {
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            _ => {
                let _ = unsafe { KillTimer(Some(hwnd), T_PAINT) };
                repaint(hwnd);
            }
        },
        WM_MOUSEMOVE => {
            let released = wp.0 & 1 == 0;
            let changed = with(|w| {
                w.ui.now = unsafe { GetTickCount64() } as f64;
                if released {
                    w.ui.mouse_cancel();
                }
                w.ui.mouse_move(&mut *w.view, w.ui.flip(client(point(lp))))
            });
            track_leave(hwnd, Default::default());
            if changed == Some(true) {
                repaint(hwnd);
            }
        }
        WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
            with(|w| w.ui.mouse_leave());
            repaint(hwnd);
        }
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(hwnd) };
            input(hwnd, |ui, v| ui.mouse_down(v, ui.flip(client(point(lp))), wp.0 & 4 != 0));
        }
        WM_LBUTTONUP => {
            input(hwnd, |ui, v| ui.mouse_up(v, ui.flip(client(point(lp)))));
            let _ = unsafe { ReleaseCapture() };
        }
        WM_RBUTTONUP => input(hwnd, |ui, v| ui.right_click(v, ui.flip(client(point(lp))))),
        WM_CAPTURECHANGED => {
            with(|w| w.ui.mouse_cancel());
        }
        WM_NCMOUSEMOVE => {
            let on_button = caption_id(wp.0 as u32).is_some();
            let changed = with(|w| if on_button { w.ui.mouse_move(&mut *w.view, w.ui.flip(from_screen(point(lp)))) } else { w.ui.mouse_move(&mut *w.view, (-1., -1.)) });
            track_leave(hwnd, TME_NONCLIENT);
            if changed == Some(true) {
                repaint(hwnd);
            }
            return default();
        }
        WM_NCLBUTTONDOWN => {
            if caption_id(wp.0 as u32).is_none() {
                return default();
            }
            input(hwnd, |ui, v| ui.mouse_down(v, ui.flip(from_screen(point(lp))), false));
        }
        WM_NCLBUTTONUP => {
            let Some((id, command)) = caption_id(wp.0 as u32) else { return default() };
            if with(|w| std::mem::take(&mut w.ui.active) == id) == Some(true) {
                system_command(hwnd, command);
            }
            repaint(hwnd);
        }
        WM_MOUSEWHEEL => {
            let mut lines = 3u32;
            let _ = unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut lines as *mut _ as *mut _), Default::default()) };
            let notches = (wp.0 >> 16) as i16 as f32 / 120.;
            input(hwnd, |ui, _| ui.wheel(ui.flip(from_screen(point(lp))), notches * lines.min(20) as f32, notches));
        }
        WM_KEYUP | WM_SYSKEYUP => {
            let was = with(|w| wp.0 as u16 == VK_MENU.0 && std::mem::take(&mut w.ui.alt));
            if was == Some(true) {
                repaint(hwnd);
            }
            return default();
        }
        // Alt and a number is used as a key: Windows would beep for a menu that is not there.
        WM_SYSCHAR if with(|w| w.flyout) == Some(true) && (0x30..=0x39).contains(&wp.0) => {}
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mut used = false;
            input(hwnd, |ui, v| {
                let mods = mods();
                ui.alt = mods.alt && !mods.ctrl;
                used = ui.key(v, wp.0 as u16, mods);
            });
            if !used {
                if wp.0 as u16 == VK_ESCAPE.0 && with(|w| w.flyout) == Some(true) {
                    let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
                return default();
            }
        }
        // Asked again for a window that has a box to type in.
        COME if with(|w| w.quiet) == Some(false) => {
            sys::empty_input();
            let _ = unsafe { SetForegroundWindow(hwnd) };
        }
        COME => come(hwnd, 0),
        KEY if wp.0 == 0 => leave(hwnd),
        KEY => input(hwnd, |ui, v| {
            ui.key(v, wp.0 as u16, Mods { ctrl: lp.0 & 1 != 0, shift: lp.0 & 2 != 0, alt: false });
        }),
        WM_MOUSEACTIVATE if with(|w| w.quiet) == Some(true) => {
            // One that stays only takes keys if its shortcut showed it: after a click they are the program's.
            if with(|w| w.ui.active_window || w.stays) == Some(false) {
                come(hwnd, 0);
            }
            return LRESULT(MA_NOACTIVATE as isize);
        }
        // Ctrl+Space is a shortcut, but Windows gives its space too.
        WM_CHAR if wp.0 == 0x20 && sys::is_down(VK_CONTROL) && !sys::is_down(VK_MENU) => {}
        WM_CHAR => input(hwnd, |ui, v| ui.char(v, wp.0 as u16)),
        WM_IME_STARTCOMPOSITION => {
            if let Some(Some(c)) = with(|w| w.ui.caret) {
                unsafe {
                    let ime = ImmGetContext(hwnd);
                    let at = POINT { x: (c.x * scale) as i32, y: (c.y * scale) as i32 };
                    let _ = ImmSetCompositionWindow(ime, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: at, ..Default::default() });
                    let _ = ImmReleaseContext(hwnd, ime);
                }
            }
            return default();
        }
        WM_SETCURSOR if lp.0 as u32 & 0xFFFF == HTCLIENT => {
            let shape = match with(|w| w.ui.hot_role().cloned()).flatten() {
                Some(Role::Edit(_)) => IDC_IBEAM,
                Some(Role::Link) => IDC_HAND,
                _ => IDC_ARROW,
            };
            unsafe { SetCursor(LoadCursorW(None, shape).ok()) };
            return LRESULT(1);
        }
        WM_ACTIVATE => {
            let on = wp.0 & 0xFFFF != 0;
            quiet::stop();
            // A window kept alive between uses takes what was changed meanwhile.
            if on {
                prefs::refresh();
            }
            let flyout = with(|w| w.flyout) == Some(true);
            input(hwnd, |ui, v| {
                (ui.active_window, ui.alt) = (on, false);
                v.notice(ui, Notice::Active(on));
            });
            if !on {
                hotkey::sync_hook(hwnd, false);
                if flyout {
                    dismiss(hwnd);
                } else if with(|w| w.quiet && !w.stays) == Some(true) {
                    let _ = unsafe { SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
                }
            }
            return default();
        }
        WM_SETTINGCHANGE if sys::names(lp, "Environment") => sys::renew_environment(),
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
            input(hwnd, |ui, v| {
                ui.motion = crate::comp::animations();
                ui.th = Theme::load(ui.mode);
                v.notice(ui, Notice::SystemColors);
            });
            with(|w| w.themed = None);
            return default();
        }
        WM_COPYDATA => {
            let data = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
            let bytes = if data.lpData.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize) } };
            let text = String::from_utf8_lossy(bytes).into_owned();
            input(hwnd, |ui, v| v.notice(ui, Notice::Message(text)));
            return LRESULT(1);
        }
        WM_SHOWWINDOW => {
            // Only one window of a program can be told about the mouse: one that stays leaves that to the rest of it.
            if with(|w| (w.flyout || w.quiet && !w.stays) && !w.hidden) == Some(true) {
                sys::raw_mouse_to(hwnd, wp.0 != 0);
            }
            return default();
        }
        // Windows does not always give a flyout the foreground, and then a click elsewhere does not deactivate it.
        WM_INPUT => {
            if let Some(Some(moved)) = with(|w| w.ui.moved) {
                moved();
            }
            if sys::raw_press(lp) && with(|w| w.flyout || w.quiet && w.ui.active_window) == Some(true) && unsafe { IsWindowVisible(hwnd).as_bool() && GetForegroundWindow() != hwnd } {
                let mut r = RECT::default();
                let _ = unsafe { GetWindowRect(hwnd, &mut r) };
                if unsafe { PtInRect(&r, sys::cursor()) }.as_bool() {
                } else if with(|w| w.quiet) == Some(true) {
                    leave(hwnd);
                } else {
                    input(hwnd, |ui, v| v.notice(ui, Notice::Active(false)));
                    dismiss(hwnd);
                }
            }
            return default();
        }
        WM_ACTIONS => {
            for ev in access::take_actions() {
                match ev {
                    Ev::Click(CAP_MIN) => system_command(hwnd, SC_MINIMIZE),
                    Ev::Click(CAP_MAX) => system_command(hwnd, SC_MAXIMIZE),
                    Ev::Click(CAP_CLOSE) => system_command(hwnd, SC_CLOSE),
                    Ev::Click(id) => input(hwnd, |ui, v| ui.click(v, id)),
                    // How assistive programs ask for the focus.
                    Ev::Press { id, .. } => input(hwnd, |ui, v| ui.focus_to(v, id, true)),
                    ev => input(hwnd, |ui, v| ui.set_value(v, ev)),
                }
            }
        }
        WM_GETOBJECT => {
            let answer = WINDOW.with(|w| match w.try_borrow() {
                Ok(w) => access::answer(hwnd, wp, lp, w.as_ref().map(|w| &w.ui)),
                Err(_) => access::answer(hwnd, wp, lp, None),
            });
            return answer.unwrap_or_else(default);
        }
        APPBAR if wp.0 as u32 == ABN_FULLSCREENAPP => input(hwnd, |ui, v| v.notice(ui, Notice::FullScreen(lp.0 != 0))),
        WM_CLOSE => {
            input(hwnd, |ui, v| v.notice(ui, Notice::Closing));
            if with(|w| std::mem::take(&mut w.ui.keep)) != Some(true) {
                let _ = unsafe { DestroyWindow(hwnd) };
            }
        }
        // Windows is shutting down: nothing may be left unsaved.
        WM_ENDSESSION if wp.0 != 0 => input(hwnd, |ui, v| v.notice(ui, Notice::Closing)),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return default(),
    }
    LRESULT(0)
}

/// This thread's quiet window stops taking keys, as when the user goes on with their program.
pub fn leave_keys() {
    let _ = unsafe { PostMessageW(Some(sys::host()), KEY, WPARAM(0), LPARAM(0)) };
}

/// A window of `run_quiet` that now has a box to type in: from here on it is like any other.
pub fn take_focus() {
    let hwnd = sys::host();
    if with(|w| {
        w.quiet = false;
        w.hidden
    }) != Some(false)
    {
        return;
    }
    quiet::stop();
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize));
        // Nor is it over the rest any more.
        if with(|w| w.flyout) != Some(true) {
            let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        sys::empty_input();
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Shows a quiet window over the rest and takes the keys that are for it, or the focus if that is not enough.
fn come(hwnd: HWND, opened: u16) {
    let over = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, over);
    }
    if quiet::start(hwnd, opened) {
        input(hwnd, |ui, v| {
            ui.active_window = true;
            v.notice(ui, Notice::Active(true));
        });
    // One that stays never takes the focus.
    } else if with(|w| w.stays) != Some(true) {
        sys::empty_input();
        let _ = unsafe { SetForegroundWindow(hwnd) };
    }
}

/// The user went on with their program: the window stops taking keys and being over the rest.
fn leave(hwnd: HWND) {
    // A flyout also goes when Windows did not give it the focus it needed.
    if !quiet::stop() && with(|w| w.flyout) != Some(true) {
        return;
    }
    input(hwnd, |ui, v| {
        ui.active_window = false;
        v.notice(ui, Notice::Active(false));
    });
    if with(|w| w.flyout) == Some(true) {
        dismiss(hwnd);
    } else if with(|w| w.stays) != Some(true) {
        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

/// A flyout that is no longer wanted.
fn dismiss(hwnd: HWND) {
    // A view that wants to stay only hides.
    let stays = with(|w| std::mem::take(&mut w.ui.keep)) == Some(true);
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        // It lingers so that the click on the tray icon that closed it does not open it again.
        if !stays {
            SetTimer(Some(hwnd), T_CLOSE, 300, None);
        }
    }
}

/// Where a window of this size goes: the middle of the screen in use, or next to the tray icon.
fn place(o: &Options, scale: f32, monitor: HMONITOR) -> RECT {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut mi) };
    let work = mi.rcWork;
    let (w, h) = ((o.size.0 * scale) as i32, (o.size.1 * scale) as i32);
    let (w, h) = (w.min(work.right - work.left), h.min(work.bottom - work.top));
    let (x, y) = match o.flyout {
        _ if o.hidden => (-20_000, 0),
        None => ((work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2),
        Some(a) => {
            let gap = (12. * scale) as i32;
            let fit = |v: i32, lo: i32, hi: i32| v.clamp(lo + gap, (hi - gap).max(lo + gap));
            (fit((a.left + a.right - w) / 2, work.left, work.right - w), fit(if a.top > (work.top + work.bottom) / 2 { a.top - h - gap } else { a.bottom + gap }, work.top, work.bottom - h))
        }
    };
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// Creates the window and runs until it is closed.
pub fn run(o: Options, th: Theme, view: Box<dyn View>) -> Result<()> {
    show(o, th, view, None, None)
}

/// The same without taking the focus from the program in front, so its menus and dialogs stay open. `opened` is
/// the key of the shortcut that asked for it. Only the keys to choose arrive:
/// a view that shows a text box calls `take_focus` first.
pub fn run_quiet(o: Options, th: Theme, view: Box<dyn View>, opened: u8) -> Result<()> {
    show(o, th, view, Some(opened), None)
}

/// A borderless window at `at` (screen pixels) that is over the rest until it is closed and never takes the focus.
/// The keys to choose
/// arrive only with `keys`, the key of the shortcut that asked for it.
pub fn run_stays(o: Options, th: Theme, view: Box<dyn View>, at: RECT, keys: Option<u8>) -> Result<()> {
    show(o, th, view, keys, Some(at))
}

fn show(o: Options, th: Theme, view: Box<dyn View>, quiet: Option<u8>, stays: Option<RECT>) -> Result<()> {
    let mut ui = Ui::new(th)?;
    ui.motion = crate::comp::animations();
    let near = stays.or(o.flyout).map_or(sys::cursor(), |r| POINT { x: r.left, y: r.top });
    let monitor = unsafe { MonitorFromPoint(near, MONITOR_DEFAULTTOPRIMARY) };
    let (mut dx, mut dy) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
    let r = stays.unwrap_or_else(|| place(&o, dx as f32 / 96., monitor));
    let title = sys::wide(&o.title);
    let hwnd = unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: sys::instance(), lpszClassName: o.class, hIcon: o.icon, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        // Another thread may have one of these.
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Error::from_thread());
        }
        WINDOW.set(Some(Window { ui, view, renderer: None, min: o.min, flyout: o.flyout.is_some(), material: Kind::Solid, glass: None, look: Default::default(), themed: None, full: None, hidden: o.hidden, quiet: quiet.is_some() || stays.is_some(), stays: stays.is_some() }));
        if stays.is_some() && quiet.is_none() {
            with(|w| w.ui.active_window = false);
        }
        let style = if o.flyout.is_some() || stays.is_some() { WS_POPUP } else { WS_OVERLAPPEDWINDOW };
        let mut ex = WS_EX_NOREDIRECTIONBITMAP;
        if o.flyout.is_some() {
            ex |= WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        }
        if o.hidden {
            ex |= WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        }
        if stays.is_some() {
            ex |= WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        } else if quiet.is_some() {
            // Without the second one a window with a title bar would have no button in the taskbar.
            ex |= WS_EX_NOACTIVATE | if o.flyout.is_some() { Default::default() } else { WS_EX_APPWINDOW };
        }
        CreateWindowExW(ex, o.class, PCWSTR(title.as_ptr()), style, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(sys::instance()), None)?
    };
    sys::set_host(hwnd);
    if o.flyout.is_some() || stays.is_some() {
        set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    }
    with(|w| {
        w.resized(hwnd);
        w.dress(hwnd);
    });
    unsafe {
        // The frame is recalculated without Windows' title bar.
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        // Drawn before it is shown, so it never appears empty.
        with(|w| {
            w.resized(hwnd);
            w.paint(hwnd);
        });
        if let Some(opened) = quiet {
            come(hwnd, opened as u16);
        } else {
            let _ = ShowWindow(hwnd, if o.hidden || stays.is_some() { SW_SHOWNOACTIVATE } else { SW_SHOW });
        }
        if !o.hidden && quiet.is_none() && stays.is_none() {
            // Input of our own lets us take the foreground.
            sys::empty_input();
            let _ = SetForegroundWindow(hwnd);
        }
    }

    let handles: Vec<HANDLE> = o.signal.into_iter().collect();
    let mut msg = MSG::default();
    loop {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    quiet::drain();
                    WINDOW.set(None);
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let woke = MsgWaitForMultipleObjectsEx(Some(&handles), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if let (WAIT_OBJECT_0, Some(h)) = (woke, o.signal) {
                (o.on_signal)(h);
                input(hwnd, |ui, v| v.notice(ui, Notice::Signal));
            }
        }
    }
}
