//! The Power Display process (`toysrust --power-display`), as PowerDisplay.exe: the hidden flyout,
//! the thread that talks to the monitors, the tray icon and the identify numbers.
use super::{
    data::{self, Settings},
    engine::{self, Feature, Hardware, Monitor, Screen},
    hw::Real,
    window::{Cmd, Flyout, Reply, WIDTH},
};
use crate::{
    app::{log_err, tr},
    settings::Store,
    sys,
    ui::{Ui, theme::{Mode, Theme}, window},
};
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{DataExchange::COPYDATASTRUCT, SystemInformation::GetTickCount64, Threading::*},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// Windows tells our icons apart by this number, also those of other processes: ToysRust has 1, ZoomIt 2, Awake 3
/// and `--awake` 5.
const ICON: u32 = 4;
pub const FLAG: &str = "--power-display";
/// After `FLAG`: open the flyout as soon as the process is up.
pub const SHOW: &str = "--show";
const WM_ICON: u32 = WM_APP + 1;

fn class(private: bool) -> PCWSTR {
    if private { w!("ToysRust.PowerDisplay-private") } else { w!("ToysRust.PowerDisplay") }
}

fn running(private: bool) -> Option<HWND> {
    unsafe { FindWindowW(class(private), None) }.ok()
}

pub(super) fn send_to(window: HWND, text: &str) {
    let data = COPYDATASTRUCT { dwData: 0, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
    let _ = unsafe { SendMessageTimeoutW(window, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 2000, None) };
}

/// Sends a message to the process; false if it is not running.
pub fn send(private: bool, text: &str) -> bool {
    let Some(window) = running(private) else { return false };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        // Input of our own lets us hand over the foreground.
        sys::empty_input();
        let _ = AllowSetForegroundWindow(pid);
    }
    send_to(window, text);
    true
}

pub fn spawn(root: &Path, private: bool, show: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut command = std::process::Command::new(exe);
    if private {
        command.arg("--settings-dir").arg(root);
    }
    command.arg(FLAG);
    if show {
        command.arg(SHOW);
    }
    sys::empty_input();
    match command.spawn() {
        Ok(child) => drop(unsafe { AllowSetForegroundWindow(child.id()) }),
        Err(e) => log_err("start Power Display", Err(e)),
    }
}

/// Only the last value asked for each control matters: a slider asks many times as it moves.
fn coalesce(batch: Vec<Cmd>) -> Vec<Cmd> {
    let mut kept: Vec<Cmd> = vec![];
    for cmd in batch {
        if let Cmd::Set(id, f, _) = &cmd {
            kept.retain(|k| !matches!(k, Cmd::Set(i, g, _) if i == id && g == f));
        }
        kept.push(cmd);
    }
    kept
}

/// The side that touches the monitors, on its own thread.
struct Worker<H> {
    hw: H,
    root: PathBuf,
    monitors: Vec<Monitor>,
    /// How many did not say what they can do.
    silent: usize,
    /// Every display plugged in.
    screens: Vec<Screen>,
    /// (when, max compatibility, restore)
    scan: Option<(Instant, bool, bool)>,
}

impl<H: Hardware> Worker<H> {
    /// Returns what the flyout must be told, if anything.
    fn set(&mut self, id: &str, f: Feature, value: u32) -> Option<Reply> {
        let m = self.monitors.iter_mut().find(|m| m.id == id)?;
        if engine::set(&mut self.hw, m, f, value) {
            self.record(id, f, value);
            None
        } else {
            // The flyout shows what the monitor is really at.
            self.scan.is_none().then(|| self.found())
        }
    }

    fn found(&self) -> Reply {
        Reply::Monitors(self.monitors.clone(), self.silent, self.screens.clone())
    }

    /// Adds a monitor to the desktop or takes it out, and then looks again.
    fn connect(&mut self, id: &str, on: bool) -> Option<Reply> {
        if !self.hw.connect(id, on) {
            return Some(Reply::Refused);
        }
        // The monitors need a moment to answer again. Windows' own notice of the change may ask for longer.
        let max_compat = Settings::load(&self.root).is_ok_and(|s| s.max_compat);
        let restore = self.scan.is_some_and(|s| s.2);
        self.scan = Some((Instant::now() + Duration::from_secs(2), max_compat, restore));
        None
    }

    fn record(&self, id: &str, f: Feature, value: u32) {
        let path = data::state_path(&self.root);
        let saved = Store::update(&path, |state| engine::record(state, id, f, value, &data::now()));
        log_err("save the monitor state", saved);
    }

    fn scan(&mut self, max_compat: bool, restore: bool) -> Reply {
        let lock = data::lock_path(&self.root);
        // A crash in a driver while looking leaves this behind, and the module is turned off.
        log_err("write the discovery lock", std::fs::create_dir_all(data::dir(&self.root)).and_then(|_| std::fs::write(&lock, data::now())));
        (self.monitors, self.silent) = engine::discover(&mut self.hw, max_compat);
        self.screens = self.hw.screens();
        let _ = std::fs::remove_file(&lock);
        let now = data::now();
        match Settings::load(&self.root) {
            Ok(settings) => {
                let found = self.monitors.iter().map(|m| m.entry(&now)).collect();
                let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                let list = data::rebuild_monitors(found, &settings.monitors, secs);
                log_err("save the monitors", data::save_property(&self.root, "monitors", json!(list)));
                if restore && let Ok(state) = Store::read(&data::state_path(&self.root)) {
                    let settings = Settings { monitors: list, ..settings };
                    for (id, f, v) in engine::restore_changes(&self.monitors, &settings, &state) {
                        if let Some(m) = self.monitors.iter_mut().find(|m| m.id == id) {
                            engine::set(&mut self.hw, m, f, v);
                        }
                    }
                }
            }
            Err(e) => log_err("read the settings", Err(e)),
        }
        self.found()
    }

    fn run(mut self, commands: mpsc::Receiver<Cmd>, replies: mpsc::Sender<Reply>, wake: impl Fn()) {
        let answer = |reply| {
            if replies.send(reply).is_ok() {
                wake();
            }
        };
        loop {
            let first = match self.scan {
                Some((at, ..)) => commands.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => commands.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            };
            match first {
                Ok(first) => {
                    let batch = std::iter::once(first).chain(commands.try_iter()).collect();
                    for cmd in coalesce(batch) {
                        match cmd {
                            Cmd::Set(id, f, v) => self.set(&id, f, v).into_iter().for_each(&answer),
                            Cmd::Connect(id, on) => self.connect(&id, on).into_iter().for_each(&answer),
                            Cmd::Discover { max_compat, restore, delay } => {
                                let restore = restore || self.scan.is_some_and(|s| s.2);
                                self.scan = Some((Instant::now() + Duration::from_secs(delay as u64), max_compat, restore));
                            }
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if let Some((at, max_compat, restore)) = self.scan
                && Instant::now() >= at
            {
                self.scan = None;
                answer(self.scan(max_compat, restore));
            }
        }
    }
}

// ---- the flyout window -------------------------------------------------

thread_local! {
    /// When the flyout last lost the focus, to tell the click on the tray icon that closed it.
    static HIDDEN_AT: Cell<u64> = const { Cell::new(0) };
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

pub(super) fn deactivated() {
    HIDDEN_AT.set(unsafe { GetTickCount64() });
}

fn work_area(monitor: HMONITOR) -> (RECT, f32) {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    (info.rcWork, x as f32 / 96.)
}

/// The screen the flyout is on, or the one it is about to open on.
fn screen() -> HMONITOR {
    let window = sys::host();
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(window, &mut r) };
    // Parked far to the left until first shown.
    if unsafe { IsWindowVisible(window) }.as_bool() && r.left > -10_000 {
        unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY) }
    } else {
        unsafe { MonitorFromPoint(sys::cursor(), MONITOR_DEFAULTTOPRIMARY) }
    }
}

/// Puts the flyout in the bottom right corner of the work area, this tall.
pub(super) fn place(height: f32) {
    let (work, scale) = work_area(screen());
    let (w, h, gap) = ((WIDTH * scale) as i32, (height * scale).ceil() as i32, (12. * scale) as i32);
    let _ = unsafe { SetWindowPos(sys::host(), Some(HWND_TOPMOST), work.right - w - gap, work.bottom - h - gap, w, h, SWP_NOACTIVATE) };
}

fn show(view: &mut Flyout, ui: &mut Ui) {
    ui.close_popup();
    view.read();
    let (work, scale) = work_area(unsafe { MonitorFromPoint(sys::cursor(), MONITOR_DEFAULTTOPRIMARY) });
    view.max_height = ((work.bottom - work.top) as f32 / scale * 0.75).min(650.);
    let height = view.wanted.max(100.).min(view.max_height);
    ui.after.push(Box::new(move || unsafe {
        let window = sys::host();
        let ex = GetWindowLongPtrW(window, GWL_EXSTYLE);
        SetWindowLongPtrW(window, GWL_EXSTYLE, ex & !(WS_EX_NOACTIVATE.0 as isize));
        // Twice: the first move may change the scale.
        place(height);
        place(height);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let _ = InvalidateRect(Some(window), None, false);
    }));
}

/// A message from the resident process, the settings or our own tray icon.
pub(super) fn message(view: &mut Flyout, ui: &mut Ui, text: &str) {
    match text {
        "toggle" => {
            let window = sys::host();
            if view.real && unsafe { IsWindowVisible(window).as_bool() && GetForegroundWindow() == window } {
                view.hide(ui);
            } else {
                show(view, ui);
            }
        }
        "show" => show(view, ui),
        t if let Some(Ok(id)) = t.strip_prefix("apply ").map(str::parse) => {
            view.read();
            view.apply_profile(id);
        }
        "light" => view.theme_changed(false),
        "dark" => view.theme_changed(true),
        "rescan" => view.discover(false, view.settings.refresh_delay),
        "settings" => {
            let before = view.settings.max_compat;
            view.read();
            if view.settings.max_compat != before {
                view.discover(false, 0);
            }
            if view.real {
                tray(&view.settings);
            }
        }
        "brighter" => view.keys(true, &primary()),
        "darker" => view.keys(false, &primary()),
        "wheel up" => view.wheel(true, &primary()),
        "wheel down" => view.wheel(false, &primary()),
        "exit" => ui.after.push(Box::new(|| unsafe {
            let _ = DestroyWindow(sys::host());
        })),
        _ => {}
    }
}

fn gdi_of(monitor: HMONITOR) -> String {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) };
    let n = info.szDevice.iter().position(|c| *c == 0).unwrap_or(info.szDevice.len());
    String::from_utf16_lossy(&info.szDevice[..n])
}

fn primary() -> String {
    gdi_of(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) })
}

// ---- tray icon ---------------------------------------------------------

struct Tray {
    window: HWND,
    icon: HICON,
    root: PathBuf,
    private: bool,
    shown: bool,
    wheel: bool,
    hook: Option<HHOOK>,
    turned: crate::logic::Notches,
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: ICON, ..Default::default() }
}

fn add_icon(window: HWND, icon: HICON) {
    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_ICON;
    data.hIcon = icon;
    data.szTip.iter_mut().zip("Power Display".encode_utf16()).for_each(|(d, s)| *d = s);
    let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
}

/// Shows or hides the icon as the settings ask.
fn tray(settings: &Settings) {
    let change = TRAY.with_borrow_mut(|t| {
        let t = t.as_mut()?;
        t.wheel = settings.wheel_mode != data::WheelMode::Off;
        (std::mem::replace(&mut t.shown, settings.tray_icon) != settings.tray_icon).then_some((t.window, t.icon))
    });
    // Outside the borrow: the shell may call back.
    if let Some((window, icon)) = change {
        match settings.tray_icon {
            true => add_icon(window, icon),
            false => drop(unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) }),
        }
    }
}

fn icon_rect(window: HWND) -> Option<RECT> {
    let id = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: window, uID: ICON, ..Default::default() };
    unsafe { Shell_NotifyIconGetRect(&id) }.ok()
}

fn unhook() {
    if let Some(hook) = TRAY.with_borrow_mut(|t| t.as_mut()?.hook.take()) {
        let _ = unsafe { UnhookWindowsHookEx(hook) };
    }
}

/// Installed only while the pointer is over the icon.
unsafe extern "system" fn wheel_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let e = unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) };
        let inside = TRAY.with_borrow(|t| t.as_ref().map(|t| t.window)).and_then(icon_rect).is_some_and(|r| sys::inside(&r, e.pt));
        if !inside {
            unhook();
        } else if wp.0 as u32 == WM_MOUSEWHEEL {
            let delta = (e.mouseData >> 16) as i16 as i32;
            // Posted: a hook must answer at once.
            if let Some((window, notches)) = TRAY.with_borrow_mut(|t| t.as_mut().map(|t| (t.window, t.turned.turn(delta)))) {
                for _ in 0..notches.abs() {
                    let _ = unsafe { PostMessageW(Some(window), WM_ICON, WPARAM((notches > 0) as usize), LPARAM(WM_MOUSEWHEEL as isize)) };
                }
            }
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

fn menu(window: HWND) {
    let Some((root, private)) = TRAY.with_borrow(|t| t.as_ref().map(|t| (t.root.clone(), t.private))) else { return };
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for (id, text) in [(1, tr("Settings", "Ajustes")), (2, tr("Exit", "Salir"))] {
            let text = sys::wide(text);
            let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(text.as_ptr()));
        }
        sys::show_menu(menu, sys::cursor(), window, crate::comp::dark())
    };
    match chosen {
        1 => crate::settings_ui::open_page(&root, private, Default::default(), data::KEY),
        2 => _ = send(private, "exit"),
        _ => {}
    }
}

unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let flyout = sys::host();
    if msg == WM_ICON {
        match lp.0 as u32 {
            WM_LBUTTONUP => {
                // The press that took the focus from the flyout already closed it.
                if unsafe { GetTickCount64() } - HIDDEN_AT.get() > 300 {
                    send_to(flyout, "toggle");
                }
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
            WM_MOUSEMOVE => {
                if TRAY.with_borrow(|t| t.as_ref().is_some_and(|t| t.wheel && t.hook.is_none())) {
                    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(wheel_hook), Some(sys::instance()), 0) }.ok();
                    TRAY.with_borrow_mut(|t| t.iter_mut().for_each(|t| t.hook = hook));
                }
            }
            WM_MOUSEWHEEL => send_to(flyout, if wp.0 != 0 { "wheel up" } else { "wheel down" }),
            _ => {}
        }
        return LRESULT(0);
    }
    if msg == unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
        && let Some((window, icon)) = TRAY.with_borrow(|t| t.as_ref().filter(|t| t.shown).map(|t| (t.window, t.icon)))
    {
        add_icon(window, icon);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn create_tray(root: &Path, private: bool) -> Result<()> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let png = include_bytes!("../../assets/icons/PowerDisplay.png");
    let icon = unsafe { CreateIconFromResourceEx(png, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR) }?;
    let class = w!("ToysRust.PowerDisplay.Tray");
    let window = unsafe {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray_proc), hInstance: sys::instance(), lpszClassName: class, ..Default::default() });
        CreateWindowExW(WS_EX_TOOLWINDOW, class, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(sys::instance()), None)?
    };
    TRAY.set(Some(Tray { window, icon, root: root.into(), private, shown: false, wheel: false, hook: None, turned: Default::default() }));
    Ok(())
}

fn remove_tray() {
    unhook();
    if let Some(t) = TRAY.take() {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(t.window)) };
        let _ = unsafe { DestroyWindow(t.window) };
        let _ = unsafe { DestroyIcon(t.icon) };
    }
}

// ---- identify ----------------------------------------------------------

thread_local!(static NUMBERS: RefCell<Vec<(isize, String)>> = const { RefCell::new(Vec::new()) });

unsafe extern "system" fn identify_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let back = CreateSolidBrush(COLORREF(0x0020_2020));
            FillRect(dc, &r, back);
            let _ = DeleteObject(back.into());
            let text = NUMBERS.with_borrow(|n| n.iter().find(|n| n.0 == hwnd.0 as isize).map(|n| n.1.clone())).unwrap_or_default();
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            // As large as fits, with PowerToys' margin of 24 in 280.
            let height = ((r.bottom - r.top) * 232 / 280).min((r.right - r.left) * 232 / 140 / wide.len().max(1) as i32);
            let font = CreateFontW(height, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            let old = SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            DrawTextW(dc, &mut wide, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SelectObject(dc, old);
            let _ = DeleteObject(font.into());
            let _ = EndPaint(hwnd, &paint);
            LRESULT(0)
        },
        WM_TIMER => unsafe {
            let _ = DestroyWindow(hwnd);
            NUMBERS.with_borrow_mut(|n| n.retain(|n| n.0 != hwnd.0 as isize));
            LRESULT(0)
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

/// The text of each screen's window: mirrored monitors share one, as "1|2".
fn numbers(shown: &[(String, u32)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for (gdi, number) in shown {
        match out.iter_mut().find(|o| o.0 == *gdi) {
            Some(o) => o.1 = format!("{}|{number}", o.1),
            None => out.push((gdi.clone(), number.to_string())),
        }
    }
    out
}

/// Each monitor's number, large, in its middle for three seconds.
pub(super) fn identify(shown: Vec<(String, u32)>) {
    let screens = sys::monitors();
    let class = w!("ToysRust.PowerDisplay.Identify");
    unsafe { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(identify_proc), hInstance: sys::instance(), lpszClassName: class, ..Default::default() }) };
    for (gdi, text) in numbers(&shown) {
        let Some((monitor, _)) = screens.iter().find(|s| gdi_of(s.0).eq_ignore_ascii_case(&gdi)) else { continue };
        let (work, scale) = work_area(*monitor);
        let (w, h) = ((300. * scale) as i32, (280. * scale) as i32);
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let (x, y) = ((work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2);
        let Ok(window) = (unsafe { CreateWindowExW(ex, class, w!(""), WS_POPUP, x, y, w, h, None, None, Some(sys::instance()), None) }) else { continue };
        NUMBERS.with_borrow_mut(|n| n.push((window.0 as isize, text)));
        unsafe {
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4);
            SetTimer(Some(window), 1, 3000, None);
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        }
    }
}

// ---- the process -------------------------------------------------------

/// PowerToys' answer to a driver that crashed while monitors were being looked for: the module
/// stays off until the user has read about it in the settings.
fn crashed(root: &Path) -> bool {
    let lock = data::lock_path(root);
    if !lock.exists() {
        return false;
    }
    log_err("write the crash flag", std::fs::write(data::crash_flag(root), data::now()));
    let _ = std::fs::remove_file(lock);
    log_err("turn Power Display off", Store { root: root.into() }.set_enabled(data::KEY, false));
    true
}

/// Closes the process of a ToysRust that is gone. The ones up to 0.3.3 do not listen while hidden.
fn close_leftover(window: HWND) {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) else { return };
        send_to(window, "exit");
        if WaitForSingleObject(process, 2000) != WAIT_OBJECT_0 {
            log_err("close the previous Power Display", TerminateProcess(process, 0));
            WaitForSingleObject(process, 2000);
        }
        let _ = CloseHandle(process);
    }
}

pub fn run(root: PathBuf, private: bool, icon: HICON, show_now: bool) -> Result<()> {
    if let Some(window) = running(private) {
        if show_now {
            send(private, "toggle");
            return Ok(());
        }
        // The resident process starts one as it starts itself: any other is a leftover.
        close_leftover(window);
    }
    if crashed(&root) {
        return Ok(());
    }
    let event = unsafe { CreateEventW(None, false, false, None) }?;
    let (commands, to_do) = mpsc::channel();
    let (done, replies) = mpsc::channel();
    let (wake, worker_root) = (event.0 as isize, root.clone());
    std::thread::spawn(move || {
        let worker = Worker { hw: Real::new(), root: worker_root, monitors: vec![], silent: 0, screens: vec![], scan: None };
        worker.run(to_do, done, move || unsafe {
            let _ = SetEvent(HANDLE(wake as *mut _));
        });
    });
    let mut view = Flyout::new(root.clone(), private, Box::new(move |cmd| drop(commands.send(cmd))), Some(replies));
    view.real = true;
    view.discover(view.settings.restore, 0);
    create_tray(&root, private)?;
    tray(&view.settings);
    let anchor = RECT::default();
    // Parked off screen until asked for.
    let options = window::Options { class: class(private), title: "Power Display".into(), size: (WIDTH, 100.), min: (0., 0.), icon, flyout: Some(anchor), hidden: true, signal: Some(event), on_signal: |_| {} };
    let view: Box<dyn crate::ui::View> = Box::new(Started { view, show: show_now });
    let result = window::run(options, Theme::load(Mode::System), view);
    remove_tray();
    // Leaving in the middle of a look is not a crash.
    let _ = std::fs::remove_file(data::lock_path(&root));
    result
}

/// Hides the window after its first painting, or shows it if the process was started to do so.
struct Started {
    view: Flyout,
    show: bool,
}

impl crate::ui::View for Started {
    fn view(&mut self, ui: &mut Ui) {
        static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
        self.view.view(ui);
        if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
            ui.after.push(Box::new(|| unsafe {
                let _ = ShowWindow(sys::host(), SW_HIDE);
            }));
            if std::mem::take(&mut self.show) {
                show(&mut self.view, ui);
            }
        }
    }
    fn notice(&mut self, ui: &mut Ui, n: crate::ui::Notice) {
        if matches!(n, crate::ui::Notice::Active(false)) {
            deactivated();
        }
        self.view.notice(ui, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power_display::engine::tests::Fake;
    use serde_json::Value;

    #[test]
    fn a_dragged_slider_asks_once() {
        let set = |v| Cmd::Set("a".into(), Feature::Brightness, v);
        let other = Cmd::Set("a".into(), Feature::Contrast, 3);
        assert_eq!(coalesce(vec![set(1), other, set(2)]), [Cmd::Set("a".into(), Feature::Contrast, 3), set(2)]);
        assert_eq!(numbers(&[("x".into(), 1), ("y".into(), 3), ("x".into(), 2)]), [("x".to_string(), "1|2".to_string()), ("y".to_string(), "3".to_string())]);
    }

    #[test]
    fn the_worker_saves_what_it_finds_and_sets_and_restores_it() {
        let root = std::env::temp_dir().join(format!("toysrust-pd-worker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut worker = Worker { hw: Fake::desk(), root: root.clone(), monitors: vec![], silent: 0, screens: vec![], scan: None };
        let Reply::Monitors(found, ..) = worker.scan(false, false) else { panic!() };
        assert_eq!(found.len(), 3);
        assert!(!data::lock_path(&root).exists());
        assert_eq!(Settings::load(&root).unwrap().monitors.len(), 3);
        let id = found[1].id.clone();
        assert!(worker.set(&id, Feature::Brightness, 30).is_none());
        assert_eq!(Store::read(&data::state_path(&root)).unwrap()["monitors"][&id]["brightness"], 30);
        // What cannot be done is answered with the truth.
        assert!(matches!(worker.set(&id, Feature::InputSource, 99), Some(Reply::Monitors(..))));
        worker.hw.writes.clear();
        worker.scan(false, true);
        assert_eq!(worker.hw.writes, [(id.clone(), 0x10, 24)]);
        // A monitor leaves the desktop: it is still among the screens, and it is looked for again.
        assert!(worker.connect(&id, false).is_none() && worker.scan.is_some());
        let Reply::Monitors(found, _, screens) = worker.scan(false, false) else { panic!() };
        assert_eq!((found.len(), screens.iter().filter(|s| s.on).count(), screens.len()), (2, 2, 3));
        assert!(worker.connect(&id, true).is_none());
        assert!(matches!(worker.connect("nobody", false), Some(Reply::Refused)));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_lock_left_behind_turns_the_module_off() {
        let root = std::env::temp_dir().join(format!("toysrust-pd-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(data::dir(&root)).unwrap();
        assert!(!crashed(&root));
        std::fs::write(data::lock_path(&root), "x").unwrap();
        assert!(crashed(&root) && data::crash_flag(&root).exists() && !data::lock_path(&root).exists());
        let general = Store::read(&Store { root: root.clone() }.general_path()).unwrap();
        assert_eq!(general["enabled"][data::KEY], Value::Bool(false));
        let _ = std::fs::remove_dir_all(root);
    }
}
