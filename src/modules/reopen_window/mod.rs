//! Reopen Window: a shortcut that brings back the window closed last, and another for a list of them.
//! What was closed is only in memory, and neither titles nor paths go to the log.
mod history;
mod list;

pub use list::{FLAG, run as list_window};

use super::*;
use crate::{app::log_err, sys::WinEventHook, win, workspaces::desktop, zones::Rect};
use history::{Closed, EXPLORER, Place, Rules};
use std::{collections::HashMap, path::Path, process::Child, sync::{Arc, mpsc::{Receiver, Sender, channel}}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::DWMWA_CLOAKED,
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::{Com::*, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, PWSTR, w},
};

pub const KEY: &str = "ReopenWindow";
const T_WAIT: usize = 0;
const T_FOLDER: usize = 1;
const T_LIST: usize = 2;
/// A window that lives less is a splash screen or something that flashed by.
const SHORTEST: u64 = 1500;
/// How long a program has to show its window before we stop waiting to put it back.
const PATIENCE: u32 = 10_000;

/// A window that is open, with what will be needed once it is gone.
struct Seen {
    what: Closed,
    /// When it appeared; 0 if it was already there.
    since: u64,
    /// Hidden, as programs that stay next to the clock do with a closed window: its number in the list, or 0.
    away: Option<u32>,
}

/// A program just started, whose window is to be put back.
struct Waiting {
    what: Closed,
    /// The windows there were, which are not it.
    known: Vec<isize>,
}

/// Signaled by the thread that reads folders.
struct Signal(HANDLE);
// An event can be used from any thread.
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}
impl Drop for Signal {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The folders of Explorer windows, read on a thread that ends: the shell may take long to answer.
struct Folders {
    signal: Arc<Signal>,
    send: Sender<(isize, Option<String>)>,
    receive: Receiver<(isize, Option<String>)>,
    wanted: Vec<isize>,
    reading: bool,
}

pub struct ReopenWindow {
    cx: Cx,
    keys: [Hotkey; 2],
    rules: Rules,
    place_back: bool,
    /// The first shortcut shows the list too, instead of opening the last one.
    ask: bool,
    open: HashMap<isize, Seen>,
    /// Newest first.
    closed: Vec<Closed>,
    last_id: u32,
    /// Ourselves, of whose windows only some are remembered.
    own: String,
    front: isize,
    /// Names and moves of the windows of the thread in front, which are the ones the user changes.
    near: Vec<WinEventHook>,
    hooks: Vec<WinEventHook>,
    waiting: Vec<Waiting>,
    /// New windows, only while one is waited for.
    shows: Option<WinEventHook>,
    folders: Folders,
    list: Option<Child>,
}

impl ReopenWindow {
    pub fn new(cx: Cx) -> Self {
        let mut me = Self::empty(cx);
        me.start();
        me
    }

    /// Hooks and the windows there already are.
    fn start(&mut self) {
        self.hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_DESTROY].iter().filter_map(|e| WinEventHook::new(*e, 0)).collect();
        for w in win::visible_windows() {
            self.meet(w, 0);
        }
        self.follow(unsafe { GetForegroundWindow() });
    }

    /// Without hooks, and knowing no window.
    fn empty(cx: Cx) -> Self {
        let (send, receive) = channel();
        // Without it no folder is read, and Explorer windows are not remembered.
        let signal = Arc::new(Signal(unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default()));
        sys::watch_handle(signal.0, cx.timer(T_FOLDER));
        Self {
            cx,
            keys: Default::default(),
            rules: Rules { keep: 10, folders: true, programs: true, excluded: vec![] },
            place_back: true,
            ask: false,
            open: Default::default(),
            closed: vec![],
            last_id: 0,
            own: std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            front: 0,
            near: vec![],
            hooks: vec![],
            waiting: vec![],
            shows: None,
            folders: Folders { signal, send, receive, wanted: vec![], reading: false },
            list: None,
        }
    }

    /// Notes a window not known yet, if it is one the user would call a window.
    fn meet(&mut self, w: HWND, since: u64) {
        let key = w.0 as isize;
        if self.open.contains_key(&key) {
            return;
        }
        let Some(what) = look(w, &self.own) else { return };
        let explorer = what.class == EXPLORER;
        self.arrived(w, &what);
        self.open.insert(key, Seen { what, since, away: None });
        if explorer {
            self.ask_folder(w);
        }
    }

    /// Its title or place may have changed.
    fn refresh(&mut self, w: HWND) {
        let Some(seen) = self.open.get_mut(&(w.0 as isize)) else { return self.meet(w, sys::now()) };
        let title = sys::window_text(w);
        let renamed = !title.is_empty() && title != seen.what.title;
        if renamed {
            seen.what.title = title;
        }
        if let Some(place) = place_of(w) {
            seen.what.place = place;
        }
        if renamed && seen.what.class == EXPLORER {
            self.ask_folder(w);
        }
    }

    /// Another window came to the front.
    fn follow(&mut self, w: HWND) {
        let before = std::mem::replace(&mut self.front, w.0 as isize);
        if before != 0 && before != self.front && self.open.contains_key(&before) {
            self.refresh(HWND(before as _));
        }
        self.refresh(w);
        self.sweep();
        let thread = win::thread_and_process(w).0;
        self.near.clear();
        // Also for one not known yet: some are shown or named only after coming to the front.
        if thread != 0 {
            self.near = [EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_LOCATIONCHANGE].iter().filter_map(|e| WinEventHook::new(*e, thread)).collect();
        }
    }

    fn gone(&mut self, w: isize) {
        // One that was hidden before was dealt with then.
        if let Some(seen) = self.open.remove(&w) && seen.away.is_none() {
            self.remember(seen.what, seen.since);
        }
    }

    /// Adds it to the list, unless it flashed by, and gives its number there.
    fn remember(&mut self, what: Closed, since: u64) -> u32 {
        if since != 0 && sys::now().saturating_sub(since) < SHORTEST {
            return 0;
        }
        self.last_id += 1;
        let shared = self.open.values().any(|o| o.away.is_none() && o.what.exe == what.exe && o.what.line == what.line);
        let closed = Closed { id: self.last_id, at: crate::workspaces::editor::now(), shared, ..what };
        history::push(&mut self.closed, closed, &self.rules);
        self.last_id
    }

    /// Finds the windows that went without a word: closed ones Windows did not tell us of, and those whose
    /// program only hides them and goes on next to the clock. One that is back leaves the list.
    fn sweep(&mut self) {
        for w in self.open.keys().copied().collect::<Vec<_>>() {
            let hwnd = HWND(w as _);
            if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
                self.gone(w);
                continue;
            }
            let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
            let Some(seen) = self.open.get(&w) else { continue };
            let away = match (visible, seen.away) {
                (true, Some(id)) => {
                    self.closed.retain(|c| c.id != id);
                    None
                }
                (false, None) => {
                    let (what, since) = (seen.what.clone(), seen.since);
                    // A program that changes one window for another, as after signing in, was not closed.
                    let another = self.open.iter().any(|(k, o)| *k != w && o.what.exe == what.exe && unsafe { IsWindowVisible(HWND(*k as _)) }.as_bool());
                    Some(if another { 0 } else { self.remember(what, since) })
                }
                _ => continue,
            };
            if let Some(seen) = self.open.get_mut(&w) {
                seen.away = away;
                if away.is_none() {
                    seen.since = sys::now();
                }
            }
        }
    }

    fn ask_folder(&mut self, w: HWND) {
        if !self.folders.wanted.contains(&(w.0 as isize)) {
            self.folders.wanted.push(w.0 as isize);
        }
        self.read_folders();
    }

    fn read_folders(&mut self) {
        let f = &mut self.folders;
        if f.reading || f.wanted.is_empty() || f.signal.0.is_invalid() {
            return;
        }
        f.reading = true;
        let (windows, send, signal) = (std::mem::take(&mut f.wanted), f.send.clone(), f.signal.clone());
        std::thread::spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            for w in windows {
                let _ = send.send((w, crate::peek::folder_of(HWND(w as _))));
            }
            if com {
                unsafe { CoUninitialize() };
            }
            let _ = unsafe { SetEvent(signal.0) };
        });
    }

    fn take_folders(&mut self) {
        while let Ok((w, folder)) = self.folders.receive.try_recv() {
            if let (Some(seen), Some(folder)) = (self.open.get_mut(&w), folder) {
                seen.what.folder = folder;
            }
        }
        self.folders.reading = false;
        self.read_folders();
    }

    /// A window that appeared may be the one waited for.
    fn arrived(&mut self, w: HWND, new: &Closed) {
        let found = self.waiting.iter().position(|x| !x.known.contains(&(w.0 as isize)) && is_it(&x.what, new));
        if let Some(i) = found {
            put(w, &self.waiting.remove(i).what.place);
            if self.waiting.is_empty() {
                self.stop_waiting();
            }
        }
    }

    fn stop_waiting(&mut self) {
        sys::kill_timer(self.cx.timer(T_WAIT));
        self.waiting.clear();
        self.shows = None;
    }

    fn reopen(&mut self, i: usize) {
        if i >= self.closed.len() {
            return;
        }
        let what = self.closed.remove(i);
        if self.place_back {
            self.waiting.push(Waiting { what: what.clone(), known: self.open.keys().copied().collect() });
            self.shows = self.shows.take().or_else(|| WinEventHook::new(EVENT_OBJECT_SHOW, 0));
            sys::set_timer(self.cx.timer(T_WAIT), PATIENCE);
        }
        // Without input of our own, what we start could not come to the front.
        sys::empty_input();
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        std::thread::spawn(move || start(&what));
    }

    fn show_list(&mut self) {
        if self.list.is_some() {
            return;
        }
        sys::empty_input();
        match list::spawn(&self.closed, &self.cx.store.root, self.cx.private) {
            Ok(child) => {
                let _ = unsafe { AllowSetForegroundWindow(child.id()) };
                sys::watch_handle(handle(&child), self.cx.timer(T_LIST));
                self.list = Some(child);
            }
            Err(e) => log_err("open the list of closed windows", Err(e)),
        }
    }

    fn list_ended(&mut self) {
        let Some(mut child) = self.list.take() else { return };
        sys::unwatch_handle(handle(&child));
        let id = child.wait().ok().and_then(|s| s.code()).map_or(0, |c| c - list::CHOSEN);
        if let Some(i) = self.closed.iter().position(|c| c.id as i32 == id) {
            self.reopen(i);
        }
    }
}

fn handle(child: &Child) -> HANDLE {
    HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(child))
}

impl Module for ReopenWindow {
    fn configure(&mut self, p: &Props) {
        self.keys = [p.hotkey("reopen_shortcut", keys(true, true, true, false, b'Z')), p.hotkey("list_shortcut", keys(true, true, true, false, b'H'))];
        self.rules = Rules { keep: p.int("remember", 10, 1..=50) as usize, folders: p.bool("folders", true), programs: p.bool("programs", true), excluded: p.excluded_apps() };
        self.place_back = p.bool("restore_place", true);
        self.ask = p.int("reopen_action", 0, 0..=1) == 1;
        self.closed.retain(|c| history::allowed(c, &self.rules));
        self.closed.truncate(self.rules.keep);
        if !self.place_back {
            self.stop_waiting();
        }
    }
    fn hotkeys(&self) -> Vec<(u8, Hotkey, bool)> {
        vec![(0, self.keys[0], false), (1, self.keys[1], false)]
    }
    fn event(&mut self, ev: &Event) {
        match *ev {
            Event::Hotkey { id, .. } => {
                self.sweep();
                if id == 0 && !self.ask { self.reopen(0) } else { self.show_list() }
            }
            Event::Win { event, hwnd, object, child } if object == OBJID_WINDOW.0 && child == 0 => match event {
                EVENT_SYSTEM_FOREGROUND => self.follow(hwnd),
                EVENT_OBJECT_NAMECHANGE => self.refresh(hwnd),
                EVENT_OBJECT_LOCATIONCHANGE if hwnd.0 as isize == self.front => self.refresh(hwnd),
                EVENT_OBJECT_SHOW if !self.waiting.is_empty() => self.meet(hwnd, sys::now()),
                // Only one that is really gone; a hidden one is not.
                EVENT_OBJECT_DESTROY if !unsafe { IsWindow(Some(hwnd)) }.as_bool() => self.gone(hwnd.0 as isize),
                _ => {}
            },
            Event::Timer(t) if t == self.cx.timer(T_WAIT) => self.stop_waiting(),
            Event::Timer(t) if t == self.cx.timer(T_FOLDER) => self.take_folders(),
            Event::Timer(t) if t == self.cx.timer(T_LIST) => self.list_ended(),
            _ => {}
        }
    }
}

impl Drop for ReopenWindow {
    fn drop(&mut self) {
        self.stop_waiting();
        sys::unwatch_handle(self.folders.signal.0);
        if let Some(mut child) = self.list.take() {
            sys::unwatch_handle(handle(&child));
            let _ = child.kill();
        }
    }
}

/// What is needed to open `w` again, if it is a window the user sees in Alt+Tab and not part of Windows.
fn look(w: HWND, own: &str) -> Option<Closed> {
    unsafe {
        if !IsWindowVisible(w).as_bool() || GetAncestor(w, GA_ROOT) != w {
            return None;
        }
        let ex = win::ex_style(w);
        let app_window = ex.contains(WS_EX_APPWINDOW);
        if !app_window && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || GetWindow(w, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return None;
        }
        let class = win::class(w);
        // Dialogs, the desktop and the taskbar.
        if ["#32770", "Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow"].contains(&class.as_str()) {
            return None;
        }
        // Hidden by Windows, unless it is only on another virtual desktop.
        if win::dwm::<u32>(w, DWMWA_CLOAKED).is_some_and(|c| c != 0) && win::on_current_desktop(w) {
            return None;
        }
        let exe = sys::process_path(w);
        if exe.is_empty() || (class != EXPLORER && history::stem(&exe) == "explorer") {
            return None;
        }
        let pid = win::thread_and_process(w).1;
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok();
        let (mut line, mut aumid, mut admin) = (String::new(), String::new(), true);
        if let Some(p) = process {
            line = desktop::command_line(p);
            admin = win::elevated_process(p).unwrap_or(true);
            // A packaged program cannot be started by its file.
            if exe.to_lowercase().contains("\\windowsapps\\") {
                let mut id = [0u16; 256];
                let mut length = id.len() as u32;
                if GetApplicationUserModelId(p, &mut length, Some(PWSTR(id.as_mut_ptr()))).is_ok() {
                    aumid = String::from_utf16_lossy(&id[..(length as usize).saturating_sub(1)]);
                }
            }
            let _ = CloseHandle(p);
        }
        let ours = exe.eq_ignore_ascii_case(own);
        if ours && !split(&line).iter().any(|a| history::OURS.contains(&a.as_str())) {
            return None;
        }
        // Store apps live in a frame of Windows, and sites installed as apps in the browser: both say who they are.
        let own_id = desktop::window_aumid(w);
        let mut menu = String::new();
        if class == "ApplicationFrameWindow" {
            // The command line is that of the frame's host or of no use to start it.
            (line, aumid, admin) = (String::new(), own_id, false);
            if aumid.is_empty() {
                return None;
            }
        } else if own_id.contains("_crx_") || own_id.ends_with("!App") {
            aumid = own_id;
        } else {
            menu = own_id;
        }
        let folder = String::new();
        Some(Closed { title: sys::window_text(w), exe, line, aumid, menu, ours, folder, class, admin, shared: false, place: place_of(w).unwrap_or_default(), id: 0, at: 0 })
    }
}

fn to_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

fn place_of(w: HWND) -> Option<Place> {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { GetWindowPlacement(w, &mut p) }.ok()?;
    let normal = to_rect(p.rcNormalPosition);
    Some(if unsafe { IsIconic(w) }.as_bool() {
        Place { normal, shown: normal, maximized: p.flags.contains(WPF_RESTORETOMAXIMIZED) }
    } else {
        Place { normal, shown: to_rect(win::rect(w)?), maximized: unsafe { IsZoomed(w) }.as_bool() }
    })
}

/// Whether `new` is the window of what was started.
fn is_it(started: &Closed, new: &Closed) -> bool {
    let program = if started.aumid.is_empty() { started.exe.eq_ignore_ascii_case(&new.exe) } else { started.aumid == new.aumid || started.exe.eq_ignore_ascii_case(&new.exe) };
    program && history::same_class(&started.class, &new.class)
}

/// Puts a window where the closed one was. The program is not waited for.
fn put(w: HWND, place: &Place) {
    // The screen at the corner of the desktop goes first.
    let mut screens = sys::Monitor::all();
    screens.sort_by_key(|m| (m.area.left, m.area.top) != (0, 0));
    let screens: Vec<Rect> = screens.iter().map(|m| to_rect(m.work)).collect();
    let rect = |r: Rect| RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    unsafe {
        if place.maximized {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            if GetWindowPlacement(w, &mut p).is_err() {
                return;
            }
            p.rcNormalPosition = rect(history::fit(place.normal, &screens));
            p.flags |= WPF_ASYNCWINDOWPLACEMENT;
            // On its screen first, then maximized there.
            for show in [SW_SHOWNOACTIVATE, SW_SHOWMAXIMIZED] {
                p.showCmd = show.0 as u32;
                let _ = SetWindowPlacement(w, &p);
            }
        } else {
            if IsZoomed(w).as_bool() {
                let _ = ShowWindowAsync(w, SW_SHOWNOACTIVATE);
            }
            let r = history::fit(place.shown, &screens);
            let size = if win::style(w).contains(WS_THICKFRAME) { Default::default() } else { SWP_NOSIZE };
            // Twice: on a screen with another scale, Windows resizes it after the first.
            for _ in 0..2 {
                let _ = SetWindowPos(w, None, r.left, r.top, r.width(), r.height(), SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | size);
            }
        }
    }
}

/// The arguments of a command line, as the program that got it would read them.
fn split(line: &str) -> Vec<String> {
    if line.is_empty() {
        return vec![];
    }
    let line = sys::wide(line);
    let mut n = 0;
    let all = unsafe { CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut n) };
    if all.is_null() {
        return vec![];
    }
    let list = (0..n as usize).filter_map(|i| unsafe { (*all.add(i)).to_string() }.ok()).collect();
    let _ = unsafe { LocalFree(Some(HLOCAL(all as _))) };
    list
}

/// Opens it again, on a thread of its own: the shell, or Windows' question about administrators, may take long.
fn start(c: &Closed) {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    // A window of a part of the program, which is not what the user opens: the Start menu knows what is.
    let by_menu = !c.menu.is_empty() && c.folder.is_empty() && desktop::menu_target(&c.menu).is_some_and(|t| !t.eq_ignore_ascii_case(&c.exe));
    let c = &if by_menu { Closed { aumid: c.menu.clone(), admin: false, ..c.clone() } } else { c.clone() };
    let (file, args, dir) = history::command(c, &split(&c.line), &home, |p| Path::new(p).exists());
    let admin = c.admin && c.folder.is_empty();
    let result = if sys::elevated() && !admin {
        // We run as administrator and it did not: Explorer, which does not either, starts it.
        super::keyboard_manager::explorer_execute(&super::keyboard_manager::Command { file, args, dir, show: SW_SHOWNORMAL }, "")
    } else {
        let (file, args, dir) = (sys::wide(&file), sys::wide(&args), sys::wide(&dir));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpVerb: if admin && !sys::elevated() { w!("runas") } else { PCWSTR::null() },
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            lpDirectory: if dir.len() > 1 { PCWSTR(dir.as_ptr()) } else { PCWSTR::null() },
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut info) }
    };
    // Only the code: the message could carry a path. A "No" to Windows' question is not an error.
    if let Err(e) = result && e.code() != ERROR_CANCELLED.to_hresult() {
        log_err("reopen a window", Err::<(), _>(format!("{:#010x}", e.code().0)));
    }
    if com {
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
mod tests;
