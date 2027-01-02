//! Command Palette's dock: a bar along an edge of the screen, which Windows keeps other windows off,
//! with the bands of `DockSettings`. A process of its own that ends when the dock is turned off, with a thread for the bar
//! of each screen.
use super::{back, ext, os, pages::{Art, Ctx, Do, Item, Sys}, screens, settings::{self, Band, Config, Pin, Which}, window::{self, spawn}, DOCK_FLAG};
use crate::{
    app::{log_err, tr},
    run::{self, Icon, plugins::Host},
    settings::{Argb, Store},
    sys,
    ui::{gfx::*, theme::{Mode, Theme}, window as frame, *},
    workspaces::desktop,
};
use serde_json::Value;
use std::{cell::Cell, path::{Path, PathBuf}, rc::Rc, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, mpsc}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        NetworkManagement::IpHelper::*,
        System::{Com::*, SystemInformation::*, Threading::*},
        UI::{Controls::*, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::VK_ESCAPE, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// Thickness in device-independent pixels, for a horizontal and a vertical dock.
const HIGH: f32 = 40.;
const COMPACT: f32 = 24.;
const WIDE: f32 = 120.;
/// A space for programs, but not for Unicode: extensions keep room for a picture with a title made of them.
const BLANK: char = '\u{2800}';
/// Followed by the place, from 1, of what was chosen in the menu of a tile.
const MENU: &str = "menu:";
/// From here on, the dock's own commands in that menu.
const TITLES: usize = 1001;
const SUBTITLES: usize = 1002;
const UNPIN: usize = 1003;
const SETTINGS: usize = 1004;
/// Followed by `next`, `first` or `start` and how many more docks it may go through.
const FOCUS: &str = "focus:";
/// The pointer went over the taskbar, which may be between a hidden dock and its edge.
const EDGE: &str = "edge";
/// How long a dock that hides waits for the pointer to come back, and how much of it is left to touch.
const WAIT: f64 = 250.;
const STRIP: f32 = 2.;
/// The docks of this process are closing.
static LEAVING: AtomicBool = AtomicBool::new(false);
/// The window that had the keyboard before the docks.
static BEFORE: AtomicUsize = AtomicUsize::new(0);

fn class(private: bool) -> PCWSTR {
    if private { w!("ToysRust.CmdPalDock-private") } else { w!("ToysRust.CmdPalDock") }
}

pub fn start(root: &Path, private: bool) {
    spawn(&[DOCK_FLAG], root, private);
}

pub fn close(private: bool) {
    for (w, _) in docks(private) {
        let _ = unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

/// The docks from left to right, each with its screen.
fn docks(private: bool) -> Vec<(HWND, sys::Monitor)> {
    let (mut found, mut last) = (vec![], None);
    while let Ok(w) = unsafe { FindWindowExW(None, last, class(private), None) } {
        // The order may change meanwhile.
        if found.iter().any(|(f, _)| *f == w) {
            break;
        }
        found.push((w, sys::Monitor::new(unsafe { MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) })));
        last = Some(w);
    }
    found.sort_by_key(|(_, m)| (m.area.left, m.area.top));
    found
}

/// The shortcut of the dock: gives the keyboard to the one of the screen in use, or goes on with the one that has it.
pub fn focus(private: bool, primary_first: bool) {
    let all = docks(private);
    let (front, at) = (unsafe { GetForegroundWindow() }, sys::cursor());
    let primary = all.iter().find(|d| d.1.primary);
    let here = all.iter().find(|d| sys::inside(&d.1.area, at));
    let (to, what) = match all.iter().find(|d| d.0 == front) {
        Some(d) => (Some(d), "next"),
        None => (primary.filter(|_| primary_first).or(here).or(primary).or(all.first()), "start"),
    };
    if let Some((w, _)) = to {
        window::send(*w, &format!("{FOCUS}{what}:{}", all.len()));
    }
}

/// The mouse moved, with a hidden dock whose edge has the taskbar.
fn moved() {
    thread_local!(static THERE: Cell<bool> = const { Cell::new(false) });
    let at = sys::cursor();
    let m = sys::Monitor::at(at);
    let there = sys::inside(&m.area, at) && !sys::inside(&m.work, at);
    if THERE.replace(there) != there && there {
        for (w, _) in [docks(false), docks(true)].iter().flatten().filter(|d| d.1.handle == m.handle) {
            window::send(*w, EDGE);
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Tile {
    /// Opens the palette.
    Home,
    Clock,
    /// Processor and memory in use.
    Performance,
    Network,
    /// A command: (id, title, picture, what it does).
    Command(String, String, Art, Do),
    /// Something of a third-party extension, with the id that the palette finds it by.
    Extension { item: ext::Entry, id: String, art: Option<Art> },
}

/// Whether a pin is of a third-party extension: those are named as the application they are in.
fn third(pin: &Pin) -> bool {
    pin.0.contains('!')
}

/// The tiles of one part of the dock, each with its band. Bands of things we do not have are left out.
pub fn tiles(bands: &[Band], commands: &[Item], extensions: &[ext::Shown]) -> Vec<(Tile, Band)> {
    let extension = |band: &Band, e: &ext::Entry| {
        let id = if e.id.is_empty() { &band.pin.1 } else { &e.id };
        Tile::Extension { item: e.clone(), id: id.clone(), art: (!e.icon.is_empty()).then(|| window::extension_art(e)) }
    };
    let own = |id: &str| match id {
        "com.microsoft.cmdpal.home" => Some(Tile::Home),
        "com.microsoft.cmdpal.timedate.dockBand" => Some(Tile::Clock),
        "com.microsoft.cmdpal.performanceWidget" => Some(Tile::Performance),
        "com.microsoft.cmdpal.performanceWidget.networkSpeed" => Some(Tile::Network),
        id => commands.iter().find(|c| c.id == id).map(|c| Tile::Command(c.id.clone(), c.title.clone(), c.art.clone(), c.primary.does.clone())),
    };
    bands
        .iter()
        .flat_map(|band| match extensions.iter().find(|e| e.pin == band.pin) {
            Some(found) => found.items.iter().map(|e| extension(band, e)).collect(),
            None => Vec::from_iter(own(&band.pin.1)),
        }.into_iter().map(|t| (t, band.clone())))
        .collect()
}

#[derive(Default)]
struct Readings {
    /// Idle and total processor time.
    times: (u64, u64),
    cpu: u32,
    memory: u32,
    /// Bytes received and sent, and when.
    bytes: (u64, u64, f64),
    down: u64,
    up: u64,
}

fn number(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

impl Readings {
    fn take(&mut self, now: f64) {
        let (mut idle, mut kernel, mut user) = Default::default();
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok() {
            // The kernel's time includes the idle one.
            let (idle, total) = (number(idle), number(kernel) + number(user));
            let (was_idle, was_total) = self.times;
            if total > was_total {
                self.cpu = 100 - ((idle - was_idle) * 100 / (total - was_total)).min(100) as u32;
            }
            self.times = (idle, total);
        }
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() {
            self.memory = memory.dwMemoryLoad;
        }
        let mut table = std::ptr::null_mut();
        if unsafe { GetIfTable2(&mut table) }.is_ok() {
            let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
            // Only real adapters that are up: filters and tunnels would count the same bytes again.
            let (received, sent) = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus.0 == 1).fold((0u64, 0u64), |(a, b), r| (a + r.InOctets, b + r.OutOctets));
            unsafe { FreeMibTable(table.cast()) };
            let (was_received, was_sent, when) = self.bytes;
            let seconds = ((now - when) / 1000.).max(0.5);
            if when > 0. {
                self.down = (received.saturating_sub(was_received) as f64 / seconds) as u64;
                self.up = (sent.saturating_sub(was_sent) as f64 / seconds) as u64;
            }
            self.bytes = (received, sent, now);
        }
    }
}

struct DockView {
    root: PathBuf,
    private: bool,
    cfg: Config,
    host: Rc<os::Windows>,
    start: Vec<(Tile, Band)>,
    center: Vec<(Tile, Band)>,
    end: Vec<(Tile, Band)>,
    readings: Readings,
    next: f64,
    placed: bool,
    /// Its screen.
    screen: Option<sys::Monitor>,
    /// The id of its screen, if it has things of its own.
    own: Option<String>,
    /// Where it goes when it is seen, if it hides: once Windows has given it that edge.
    edge: Rc<Cell<Option<RECT>>>,
    hide: Hide,
    /// The last tile with the keyboard, to go back to it.
    last: Id,
    /// The size in pixels that the picture behind was made for, and the picture if it could be read.
    picture: Option<((u32, u32), Option<Image>)>,
    /// The applications, listed on another thread when one is pinned.
    apps: Option<mpsc::Receiver<Vec<run::plugins::App>>>,
    /// The thread of the extensions, when something of theirs is pinned.
    extensions: Option<(mpsc::Sender<ext::Request>, mpsc::Receiver<ext::Reply>)>,
    shown: Vec<ext::Shown>,
    /// The tile whose menu is open.
    menu: Option<(Id, Tile, Band)>,
    /// The tile explained, where it is and what is said of it.
    hint: Option<(Rect, String)>,
    /// The window that says it.
    tip: Rc<Cell<HWND>>,
}

/// A dock that hides.
#[derive(Default)]
struct Hide {
    /// It is in sight, or coming.
    out: bool,
    /// When there was last a reason to be in sight.
    since: f64,
    /// When something of it opened the palette.
    page: Option<f64>,
    at: RECT,
}

/// A bar of a screen's edge partly slid out of it: `seen` goes from 0, with only `strip` pixels left, to 1.
fn slid(full: RECT, side: i64, seen: f32, strip: i32) -> RECT {
    let whole = if matches!(side, 0 | 2) { full.right - full.left } else { full.bottom - full.top };
    let thick = strip.min(whole) + ((whole - strip).max(0) as f32 * seen).round() as i32;
    thickness(full, side, thick)
}

/// The same rectangle with another thickness from its side of the screen.
fn thickness(mut r: RECT, side: i64, thick: i32) -> RECT {
    match side {
        0 => r.right = r.left + thick,
        1 => r.bottom = r.top + thick,
        2 => r.left = r.right - thick,
        _ => r.top = r.bottom - thick,
    }
    r
}

/// What is between the inner side of a bar and the edge of the screen, with the taskbar if it is there.
fn outwards(mut r: RECT, side: i64, screen: &RECT) -> RECT {
    match side {
        0 => r.left = screen.left,
        1 => r.top = screen.top,
        2 => r.right = screen.right,
        _ => r.bottom = screen.bottom,
    }
    r
}

impl DockView {
    fn new(root: PathBuf, private: bool) -> Self {
        let system = Rc::new(run::os::System::new(root.clone()));
        let host = Rc::new(os::Windows::new(system));
        let dir = settings::folder(&root, private);
        let cfg = Config::load(&dir);
        let mut dock = Self { root, private, cfg, host, start: vec![], center: vec![], end: vec![], readings: Default::default(), next: 0., placed: false, screen: None, own: None, edge: Default::default(), hide: Default::default(), last: 0, picture: None, apps: None, extensions: None, shown: vec![], menu: None, hint: None, tip: Default::default() };
        dock.read();
        dock
    }

    /// The dock's pins: provider and command.
    fn pins(&self) -> Vec<Pin> {
        [&self.cfg.dock.start, &self.cfg.dock.center, &self.cfg.dock.end].into_iter().flatten().map(|b| b.pin.clone()).collect()
    }

    /// Starts the extensions of the pins. `wake` is signalled when there is something to read of them.
    fn start_extensions(&mut self, wake: HANDLE) {
        let pins = self.pins().into_iter().filter(|p| third(p) && self.cfg.enabled(&p.0)).collect();
        let (replies, inbox) = mpsc::channel();
        let requests = ext::start(ext::Outbox { replies, wake: wake.0 as usize });
        let _ = requests.send(ext::Request::Bands(pins));
        self.extensions = Some((requests, inbox));
    }

    /// Lets go of the extensions, which may work only while something shows their bands. One that hangs is not waited for.
    fn leave_extensions(&mut self) {
        let Some((requests, replies)) = self.extensions.take() else { return };
        replies.try_iter().for_each(drop);
        let _ = requests.send(ext::Request::Bands(vec![]));
        while let Ok(reply) = replies.recv_timeout(std::time::Duration::from_millis(300)) {
            if matches!(reply, ext::Reply::Bands(shown) if shown.is_empty()) {
                break;
            }
        }
    }

    /// What the extensions' thread sends back.
    fn replies(&mut self, ui: &mut Ui) {
        let Some((requests, replies)) = &self.extensions else { return };
        let mut questions = vec![];
        for reply in replies.try_iter() {
            match reply {
                ext::Reply::Bands(shown) => self.shown = shown,
                ext::Reply::Done(ext::Outcome::Confirm { question, handle }) => questions.push((question, handle, requests.clone())),
                _ => {}
            }
        }
        for (question, handle, requests) in questions {
            ui.after.push(Box::new(move || {
                if confirmed(&question) {
                    let _ = requests.send(ext::Request::Run(handle));
                }
            }));
        }
        self.read();
    }

    fn run(&self, handle: u32) {
        if let Some((requests, _)) = &self.extensions {
            let _ = requests.send(ext::Request::Run(handle));
        }
    }

    /// Does what was chosen in the menu, `n` from 1.
    fn chosen(&mut self, ui: &mut Ui, n: usize) {
        let Some((at, tile, band)) = self.menu.take() else { return };
        if n >= TITLES {
            return self.change(&band, n);
        }
        let Tile::Extension { item: old, id: old_id, .. } = tile else { return };
        // Signals wait while a menu is open. An item read again meanwhile has other handles.
        self.replies(ui);
        let parts = [&self.start, &self.center, &self.end];
        let tile = parts.iter().enumerate().find_map(|(part, tiles)| tiles.iter().enumerate().find(|(n, _)| id_of(1, (part, *n)) == at)).map(|t| &t.1.0);
        let Some(Tile::Extension { item, id, .. }) = tile else { return };
        let (Some(was), Some(now)) = (old.more.get(n.wrapping_sub(1)), item.more.get(n.wrapping_sub(1))) else { return };
        // Another item may have taken its place.
        if *id != old_id || (&was.id, &was.name) != (&now.id, &now.name) {
            return;
        }
        if now.page { window::command(&self.root, self.private, &now.id) } else { self.run(now.handle) }
    }

    /// One of the dock's own commands. The dock starts again with what it changes.
    fn change(&self, band: &Band, n: usize) {
        let command = band.pin.1.as_str();
        let which = self.own.as_deref().map_or(Which::Shared, Which::Own);
        let change = |d: &mut Value| match n {
            TITLES => settings::set_label(d, which, command, "ShowTitles", !band.titles),
            SUBTITLES => settings::set_label(d, which, command, "ShowSubtitles", !band.subtitles),
            _ => settings::pin_to_dock(d, which, &band.pin.0, command, false),
        };
        if n == SETTINGS {
            // Inherited by the window about to open.
            unsafe { std::env::set_var(super::settings_window::DOCK_TAB, "1") };
            return window::outside(&Do::Settings, &self.root, self.private);
        }
        log_err("save the settings", Store::update(&settings::path(&settings::folder(&self.root, self.private)), change));
        super::settings_window::poke(&self.root);
    }

    fn read(&mut self) {
        let (host, cfg, root) = (&self.host, &self.cfg, &self.root);
        let dir = settings::folder(root, self.private);
        let ctx = Ctx { sys: &**host as &dyn Sys, cfg, state: &Value::Null, dir: &dir, root: root.clone(), extra: &[], bands: &[] };
        let mut commands = ctx.top_level();
        commands.extend(ctx.inside(&self.pins()));
        [self.start, self.center, self.end] = [&cfg.dock.start, &cfg.dock.center, &cfg.dock.end].map(|b| tiles(b, &commands, &self.shown));
    }

    fn vertical(&self) -> bool {
        matches!(self.cfg.dock.side, 0 | 2)
    }

    fn high(&self) -> f32 {
        if self.cfg.dock.small() { COMPACT } else { HIGH }
    }

    fn thick(&self) -> f32 {
        if self.vertical() { WIDE } else { self.high() }
    }

    /// The tiles in order, by their ids.
    fn order(&self) -> Vec<Id> {
        [&self.start, &self.center, &self.end].iter().enumerate().flat_map(|(part, tiles)| (0..tiles.len()).map(move |n| id_of(1, (part, n)))).collect()
    }

    /// Gives the keyboard to the first tile, to the last that had it or to the next one. `hops` is how many more docks
    /// it may go through.
    fn focus(&mut self, ui: &mut Ui, what: &str, hops: usize) {
        let order = self.order();
        let place = |id: Id| order.iter().position(|i| *i == id);
        let to = match what {
            "next" => place(ui.focus).map_or(0, |n| n + 1),
            "start" if self.cfg.dock_remember => place(self.last).unwrap_or(0),
            _ => 0,
        };
        if to >= order.len() && self.cfg.dock_across && hops > 0 {
            let all = docks(self.private);
            if let Some(at) = all.iter().position(|d| d.0 == sys::host()).filter(|_| all.len() > 1) {
                let next = all[(at + 1) % all.len()].0.0 as usize;
                self.last = 0;
                ui.set_focus(0, false);
                // Nobody may hold this window while the other one takes the keyboard from it.
                return ui.after.push(Box::new(move || window::send(HWND(next as *mut _), &format!("{FOCUS}first:{}", hops - 1))));
            }
        }
        let Some(id) = order.get(to).or(order.first()) else { return };
        ui.set_focus(*id, true);
        let private = self.private;
        ui.after.push(Box::new(move || unsafe {
            let front = GetForegroundWindow();
            if docks(private).iter().all(|d| d.0 != front) {
                BEFORE.store(front.0 as usize, Relaxed);
            }
            // Input of our own lets us take the foreground.
            sys::empty_input();
            let _ = SetForegroundWindow(sys::host());
        }));
    }

    /// Whether it has the keyboard for real, and not because of a click.
    fn focused(ui: &Ui) -> bool {
        ui.active_window && ui.focus != 0 && ui.focus_ring
    }

    /// Moves a dock that hides. Nothing is asked while it is hidden: Windows tells when the pointer touches it.
    fn slide(&mut self, ui: &mut Ui) {
        let (Some(full), Some(screen)) = (self.edge.get(), self.screen) else { return };
        let side = self.cfg.dock.side;
        let strip = (STRIP * screen.scale).round() as i32;
        let now = if self.hide.out { full } else { slid(full, side, 0., strip) };
        let palette = self.hide.page.is_some_and(|t| ui.now < t + 1500. || window::visible(self.private));
        if !palette {
            self.hide.page = None;
        }
        if palette || self.menu.is_some() || Self::focused(ui) || sys::inside(&outwards(now, side, &screen.area), sys::cursor()) {
            (self.hide.out, self.hide.since) = (true, ui.now);
        } else if ui.now >= self.hide.since + WAIT {
            self.hide.out = false;
        }
        ui.follow = !self.hide.out;
        ui.moved = Some(moved);
        if self.hide.out {
            ui.wake_at(ui.now + WAIT);
        }
        let seen = ui.anim(id_of(1, "slide"), self.hide.out as u8 as f32, 180.);
        let r = slid(full, side, seen, strip);
        if r != std::mem::replace(&mut self.hide.at, r) {
            ui.after.push(Box::new(move || {
                let _ = unsafe { SetWindowPos(sys::host(), None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
            }));
        }
    }

    /// The color and the picture of the settings. Mica has neither, as in PowerToys.
    fn backdrop(&mut self, ui: &mut Ui, whole: Rect) {
        let dock = &self.cfg.dock;
        let clear = dock.backdrop == 3 && !ui.th.contrast;
        ui.material = if clear { Some(crate::material::Kind::Solid) } else { window::own_material(dock.backdrop) };
        let plain = matches!(dock.backdrop, 1 | 2) || ui.th.contrast;
        let tint = back::tint(&dock.back, &ui.th).filter(|_| !plain);
        ui.under = match tint {
            Some(c) => Some(c.alpha(if clear { dock.back.intensity as f32 / 100. } else { 0.8 })),
            None => clear.then_some(Argb { a: 0, r: 0, g: 0, b: 0 }),
        };
        if dock.back.mode == 3 && !plain && !dock.back.image.is_empty() {
            let size = ((whole.w * ui.scale).round().max(1.) as u32, (whole.h * ui.scale).round().max(1.) as u32);
            if self.picture.as_ref().is_none_or(|p| p.0 != size) {
                let made = back::picture(&dock.back, size);
                log_err("read the picture of the dock", made.as_ref().map(drop));
                self.picture = Some((size, made.ok()));
            }
            if let Some((_, Some(image))) = &self.picture {
                ui.image(whole, image);
            }
        }
        if !clear {
            ui.fill(whole, 0., ui.th.card);
        }
    }

    /// The lines a tile shows: its title and its subtitle.
    fn text(&self, tile: &Tile, band: &Band) -> Vec<String> {
        let r = &self.readings;
        let first = |text: &str| text.lines().next().unwrap_or("").to_string();
        let lines = match tile {
            Tile::Home => vec![],
            Tile::Clock => {
                let now = self.host.now();
                vec![self.host.time_text(&now, false), self.host.date_text(&now, false)]
            }
            Tile::Performance => vec![format!("CPU {}%", r.cpu), format!("RAM {}%", r.memory)],
            Tile::Network => vec![format!("\u{2193} {}/s", crate::peek::kind::size_text(r.down)), format!("\u{2191} {}/s", crate::peek::kind::size_text(r.up))],
            Tile::Command(_, title, ..) => vec![title.clone()],
            Tile::Extension { item, .. } => vec![first(&item.title), first(&item.sub)],
        };
        let shown = [band.titles, band.subtitles && !self.cfg.dock.small()];
        lines.into_iter().zip(shown).filter(|(l, on)| *on && !l.is_empty()).map(|l| l.0).collect()
    }

    /// The sign of a tile; of some, only when they have no text.
    fn glyph(tile: &Tile, bare: bool) -> Option<char> {
        match tile {
            Tile::Home => Some('\u{E721}'),
            Tile::Clock if bare => Some('\u{E823}'),
            Tile::Performance if bare => Some('\u{E9D9}'),
            Tile::Network if bare => Some('\u{E968}'),
            Tile::Command(_, _, Art::Glyph(g), _) | Tile::Extension { art: Some(Art::Glyph(g)), .. } => Some(*g),
            _ => None,
        }
    }

    /// The tile's room along the dock.
    fn length(&self, ui: &mut Ui, (tile, band): &(Tile, Band)) -> f32 {
        if self.vertical() {
            return HIGH;
        }
        let text = self.text(tile, band).iter().map(|l| ui.measure(l, CAPTION).min(180.)).fold(0., f32::max);
        let art = if Self::glyph(tile, false).is_some() || matches!(tile, Tile::Command(..) | Tile::Extension { art: Some(_), .. }) { 24. } else { 0. };
        if text > 0. { art + text + 20. } else { 36. }
    }

    fn tile(&mut self, ui: &mut Ui, id: Id, (tile, band): &(Tile, Band), r: Rect) {
        let lines = self.text(tile, band);
        let name = match tile {
            Tile::Home => "Command Palette".to_string(),
            Tile::Command(_, title, ..) => title.clone(),
            Tile::Extension { item, .. } => format!("{}\n{}", item.title, item.sub).trim_matches(|c: char| c.is_whitespace() || c == BLANK).to_string(),
            // All of it, whatever is shown.
            _ => self.text(tile, &Band { titles: true, subtitles: true, ..band.clone() }).join(", "),
        };
        // One group, so that the arrows go through it.
        let st = ui.node(id, r, Role::Button, &name, true, id_of(1, "tiles"));
        if st.hover {
            ui.fill(r, 4., ui.th.hover);
        }
        if st.focus && ui.focus_ring {
            ui.stroke(r, 4., ui.th.ink, 2.);
        }
        let (x, y) = ui.flip((r.cx(), r.y));
        let at = rect(x - r.w / 2., y, r.w, r.h);
        if ui.rested(id) && self.menu.is_none() && !name.is_empty() {
            self.hint = Some((at, name));
        }
        let mut x = r.x + 10.;
        let glyph = Self::glyph(tile, lines.is_empty());
        // Alone, a picture goes in the middle.
        let centre = |x: f32| if lines.is_empty() { r.x + r.w / 2. } else { x + 8. };
        if let Some(glyph) = glyph {
            ui.icon(glyph, 16., centre(x), r.cy(), ui.th.ink);
            x += 24.;
        } else if let Tile::Command(_, _, Art::Image(icon), _) | Tile::Extension { art: Some(Art::Image(icon)), .. } = tile {
            let image = match icon {
                Icon::Picture(name) => run::window::picture(name, ui.th.dark),
                Icon::Shell(path) => desktop::icon(path, "", (16. * ui.scale) as i32),
                // Only the plugins of the community have these, and the dock has none.
                Icon::File(_) | Icon::Png(_) => None,
            };
            if let Some(image) = image {
                ui.image(rect(centre(x) - 8., r.cy() - 8., 16., 16.), &image);
            }
            x += 24.;
        } else if let Tile::Extension { art: Some(art), .. } = tile {
            window::draw_extension_art(ui, art, centre(x), r.cy(), 16., r);
            x += 24.;
        }
        let step = 15.;
        let top = r.cy() - step * (lines.len().saturating_sub(1)) as f32 / 2.;
        for (n, line) in lines.iter().enumerate() {
            ui.say(line, CAPTION, x, top + n as f32 * step, r.right() - x - 4., if n == 0 { ui.th.ink } else { ui.th.ink2 });
        }
        if ui.clicked(id) {
            self.act(ui, tile, at);
        }
        if ui.right_clicked(id) {
            self.menu = Some((id, tile.clone(), band.clone()));
            let more = if let Tile::Extension { item, .. } = tile { item.more.clone() } else { vec![] };
            let own = own_commands(tile, band, self.cfg.dock.small());
            let (dark, tip) = (ui.th.dark, self.tip.clone());
            ui.after.push(Box::new(move || {
                let _ = unsafe { DestroyWindow(tip.take()) };
                let chosen = show_menu(&more, &own, dark);
                window::send(sys::host(), &format!("{MENU}{chosen}"));
            }));
        }
    }

    /// `at` is where the tile is on the bar.
    fn act(&mut self, ui: &Ui, tile: &Tile, at: Rect) {
        self.hide.page = Some(ui.now);
        // Pages drop from the tile.
        let page = |id: &str| window::page(&self.root, self.private, id, window::Beside(self.cfg.dock.side, on_screen(sys::host(), rect(at.x - 8., at.y - 8., at.w + 16., at.h + 16.))));
        match tile {
            Tile::Home => window::toggle(&self.root, self.private),
            Tile::Clock => page("com.microsoft.cmdpal.timedate"),
            Tile::Command(id, _, _, Do::Go(_)) => page(id),
            // What needs no page or question of the palette is done from here.
            Tile::Command(_, _, _, does @ (Do::Act(run::Action::Open { .. }) | Do::Signal(_) | Do::Own(_))) => window::outside(does, &self.root, self.private),
            Tile::Command(id, ..) => window::command(&self.root, self.private, id),
            Tile::Extension { item, id, .. } if item.page => page(id),
            Tile::Extension { item, .. } => self.run(item.handle),
            Tile::Performance | Tile::Network => log_err("open Task Manager", std::process::Command::new("taskmgr").spawn().map(drop)),
        }
    }
}

/// The dock's own commands for a tile: number, name and whether it is ticked.
fn own_commands(tile: &Tile, band: &Band, compact: bool) -> Vec<(usize, &'static str, bool)> {
    let mut own = vec![];
    if !matches!(tile, Tile::Home) {
        own.push((TITLES, tr("Show title", "Mostrar el título"), band.titles));
        // A compact dock has one line, and a command of the palette only its title.
        if !compact && !matches!(tile, Tile::Command(..)) {
            own.push((SUBTITLES, tr("Show subtitle", "Mostrar el subtítulo"), band.subtitles));
        }
    }
    own.extend([(UNPIN, tr("Unpin from dock", "Desanclar del dock"), false), (SETTINGS, tr("Dock settings", "Ajustes del dock"), false)]);
    own
}

/// Where a part of a window's inside is on the screen.
fn on_screen(w: HWND, r: Rect) -> RECT {
    let mut at = POINT::default();
    let scale = unsafe {
        let _ = ClientToScreen(w, &mut at);
        GetDpiForWindow(w).max(96) as f32 / 96.
    };
    let px = |v: f32| (v * scale) as i32;
    RECT { left: at.x + px(r.x), top: at.y + px(r.y), right: at.x + px(r.right()), bottom: at.y + px(r.bottom()) }
}

/// The commands of an item's menu and the dock's own, and the place from 1 or the number of the one chosen, or 0. The
/// bar has no room for a menu of ours.
fn show_menu(more: &[ext::More], own: &[(usize, &str, bool)], dark: bool) -> usize {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return 0 };
    for (n, command) in more.iter().enumerate() {
        // The palette opens pages by their id.
        let state = if command.page && command.id.is_empty() { MF_GRAYED } else { MF_ENABLED };
        let _ = unsafe { AppendMenuW(menu, MF_STRING | state, n + 1, &HSTRING::from(command.name.replace('&', "&&"))) };
    }
    if !more.is_empty() {
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, None) };
    }
    for (n, name, ticked) in own {
        let _ = unsafe { AppendMenuW(menu, MF_STRING | if *ticked { MF_CHECKED } else { MF_UNCHECKED }, *n, &HSTRING::from(*name)) };
    }
    sys::show_menu(menu, sys::cursor(), sys::host(), dark)
}

/// Where a tip or a page of this size goes: on the inner side of the tile of a bar at `side`, without leaving the screen.
pub(super) fn beside(tile: RECT, (w, h): (i32, i32), screen: RECT, side: i64) -> (i32, i32) {
    let (x, y) = ((tile.left + tile.right - w) / 2, (tile.top + tile.bottom - h) / 2);
    let (x, y) = match side {
        0 => (tile.right, y),
        1 => (x, tile.bottom),
        2 => (tile.left - w, y),
        _ => (x, tile.top - h),
    };
    (x.min(screen.right - w).max(screen.left), y.min(screen.bottom - h).max(screen.top))
}

/// Windows' own tooltip, because the bar has no room for one of ours.
fn show_tip(owner: HWND, r: Rect, text: &str, side: i64, dark: bool) -> Result<HWND> {
    let mut text = sys::wide(text);
    unsafe {
        let style = WS_POPUP | WINDOW_STYLE(TTS_NOPREFIX | TTS_ALWAYSTIP);
        let tip = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TRANSPARENT, TOOLTIPS_CLASSW, None, style, 0, 0, 0, 0, Some(owner), None, Some(sys::instance()), None)?;
        let _ = SetWindowTheme(tip, if dark { w!("DarkMode_Explorer") } else { w!("Explorer") }, None);
        let flags = TTF_TRACK | TTF_ABSOLUTE | TTF_TRANSPARENT | if crate::lang::rtl() { TTF_RTLREADING } else { Default::default() };
        let tool = TTTOOLINFOW { cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32, uFlags: flags, hwnd: owner, lpszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
        let ask = |msg, wp, lp| SendMessageW(tip, msg, Some(WPARAM(wp)), Some(LPARAM(lp))).0;
        let about = &tool as *const _ as isize;
        let scale = GetDpiForWindow(owner).max(96) as f32 / 96.;
        // Lines are broken only if there is a width to keep.
        ask(TTM_SETMAXTIPWIDTH, 0, (360. * scale) as isize);
        ask(TTM_ADDTOOLW, 0, about);
        let mut size = Default::default();
        let tile = on_screen(owner, rect(r.x - 8., r.y - 8., r.w + 16., r.h + 16.));
        let place = |x: i32, y: i32| ask(TTM_TRACKPOSITION, 0, (y << 16 | x & 0xFFFF) as isize);
        // It has a size only once shown.
        place(tile.left, tile.top);
        ask(TTM_TRACKACTIVATE, 1, about);
        GetWindowRect(tip, &mut size)?;
        let (x, y) = beside(tile, (size.right - size.left, size.bottom - size.top), sys::Monitor::at(POINT { x: tile.left, y: tile.top }).area, side);
        place(x, y);
        Ok(tip)
    }
}

fn confirmed(question: &str) -> bool {
    let style = sys::reading() | MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND;
    unsafe { MessageBoxW(None, &HSTRING::from(question), w!("Command Palette"), style) == IDYES }
}

const EDGES: [u32; 4] = [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM];

/// Whether the taskbar hides at that edge, which then is its own.
fn taskbar_hides(edge: u32) -> bool {
    let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE != 0 && SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) != 0 && data.uEdge == edge }
}

/// Makes the window a bar of the screen's edge and asks Windows to keep others off it. One that hides leaves them alone,
/// and its place is given to `edge`; it does not hide if the edge belongs to another that does.
fn dock(hwnd: HWND, screen: sys::Monitor, settings: &settings::Dock, thick: f32, edge: &Cell<Option<RECT>>) {
    let side = settings.side;
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
        let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, uCallbackMessage: frame::APPBAR, ..Default::default() };
        SHAppBarMessage(ABM_NEW, &mut data);
        data.rc = screen.area;
        data.uEdge = EDGES[side as usize];
        data.lParam = LPARAM(1);
        let hides = settings.auto_hide && !taskbar_hides(data.uEdge) && SHAppBarMessage(ABM_SETAUTOHIDEBAREX, &mut data) != 0;
        let thick = (thick * screen.scale) as i32;
        data.rc = thickness(screen.area, side, thick);
        // Windows moves it off the taskbar and other bars; then it takes its thickness again.
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
        data.rc = thickness(data.rc, side, thick);
        if !hides {
            SHAppBarMessage(ABM_SETPOS, &mut data);
        }
        let r = data.rc;
        // Under other windows, a hidden one could not be touched.
        let above = if settings.always_on_top || hides { HWND_TOPMOST } else { HWND_NOTOPMOST };
        // First it goes to its screen: one with another scale changes its size.
        let _ = SetWindowPos(hwnd, Some(above), r.left, r.top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE);
        let _ = SetWindowPos(hwnd, Some(above), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW);
        if hides {
            edge.set(Some(r));
            // With the taskbar in between, the pointer at the edge of the screen does not touch the dock.
            if outwards(r, side, &screen.area) != r {
                sys::raw_mouse_to(hwnd, true);
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// `hid` is the edge where it hid and the screen of that edge.
fn undock(hwnd: HWND, hid: Option<(i64, RECT)>) {
    let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() };
    if let Some((side, screen)) = hid {
        (data.uEdge, data.rc) = (EDGES[side as usize], screen);
        unsafe { SHAppBarMessage(ABM_SETAUTOHIDEBAREX, &mut data) };
    }
    unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
}

impl View for DockView {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_mode([Mode::System, Mode::Light, Mode::Dark][self.cfg.dock.theme.clamp(0, 2) as usize]);
        if let Some(screen) = self.screen.filter(|_| !self.placed) {
            self.placed = true;
            let (settings, thick, edge) = (self.cfg.dock.clone(), self.thick(), self.edge.clone());
            self.hide.since = ui.now + 1000.;
            self.hide.out = true;
            ui.after.push(Box::new(move || {
                dock(sys::host(), screen, &settings, thick, &edge);
                // Another was told to close before this one could be.
                if LEAVING.load(Relaxed) {
                    let _ = unsafe { PostMessageW(Some(sys::host()), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            }));
        }
        self.slide(ui);
        // Nothing to read for a dock out of sight.
        if self.edge.get().is_none() || self.hide.out {
            if ui.now >= self.next {
                self.readings.take(ui.now);
                self.next = ui.now + 1000.;
            }
            ui.wake_at(self.next);
        }
        let vertical = self.vertical();
        // Partly out, it is drawn whole, next to its inner side.
        let (w, h) = match self.edge.get() {
            None => ui.size,
            Some(_) if vertical => (WIDE, ui.size.1),
            Some(_) => (ui.size.0, self.high()),
        };
        let (dx, dy) = (if self.cfg.dock.side == 0 { ui.size.0 - w } else { 0. }, if self.cfg.dock.side == 1 { ui.size.1 - h } else { 0. });
        self.backdrop(ui, rect(dx, dy, w, h));
        if Self::focused(ui) && ui.shortcut(VK_ESCAPE, false) {
            let before = BEFORE.load(Relaxed);
            ui.after.push(Box::new(move || {
                let _ = unsafe { SetForegroundWindow(HWND(before as *mut _)) };
            }));
        }
        // The shortcut with Shift goes back; without it, it never gets here.
        if let Some(Ev::Key { vk, mods }) = ui.event.clone()
            && self.cfg.dock_hotkey.is_some_and(|k| vk == k.key as u16 && !k.shift && mods == Mods { ctrl: k.ctrl, alt: k.alt, shift: true })
        {
            ui.take_key();
            let order = self.order();
            let at = order.iter().position(|i| *i == ui.focus).unwrap_or(0);
            if let Some(id) = order.get((at + order.len().saturating_sub(1)) % order.len().max(1)) {
                ui.set_focus(*id, true);
            }
        }
        let parts = [self.start.clone(), self.center.clone(), self.end.clone()];
        let lengths: Vec<Vec<f32>> = parts.iter().map(|p| p.iter().map(|t| self.length(ui, t)).collect()).collect();
        let along = if vertical { h } else { w };
        let was = self.hint.take();
        for (part, tiles) in parts.iter().enumerate() {
            let total: f32 = lengths[part].iter().map(|l| l + 4.).sum();
            let mut at = match part {
                0 => 4.,
                1 => (along - total) / 2.,
                _ => along - total,
            };
            for (n, tile) in tiles.iter().enumerate() {
                let l = lengths[part][n];
                let gap = if self.cfg.dock.small() { 1. } else { 4. };
                let r = if vertical { rect(dx + 4., at, w - 8., l) } else { rect(at, dy + gap, l, h - 2. * gap) };
                self.tile(ui, id_of(1, (part, n)), tile, r);
                at += l + 4.;
            }
        }
        if self.hint != was {
            let (hint, tip, side, dark) = (self.hint.clone(), self.tip.clone(), self.cfg.dock.side, ui.th.dark);
            ui.after.push(Box::new(move || {
                let _ = unsafe { DestroyWindow(tip.take()) };
                if let Some((r, text)) = hint {
                    tip.set(show_tip(sys::host(), r, &text, side, dark).unwrap_or_default());
                }
            }));
        }
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Closing => {
                LEAVING.store(true, Relaxed);
                undock(sys::host(), self.screen.filter(|_| self.edge.get().is_some()).map(|s| (self.cfg.dock.side, s.area)));
                self.leave_extensions();
                ui.close = true;
            }
            Notice::Signal => {
                if let Some(apps) = self.apps.as_ref().and_then(|a| a.try_recv().ok()) {
                    *self.host.base.apps.borrow_mut() = Rc::new(apps);
                    self.read();
                }
                self.replies(ui);
            }
            Notice::Message(m) if m.starts_with(MENU) => self.chosen(ui, m[MENU.len()..].parse().unwrap_or(0)),
            Notice::Message(m) if m.starts_with(FOCUS) => {
                let (what, hops) = m[FOCUS.len()..].split_once(':').unwrap_or_default();
                self.focus(ui, what, hops.parse().unwrap_or(0));
            }
            Notice::Active(false) if ui.focus != 0 => {
                self.last = ui.focus;
                ui.set_focus(0, false);
            }
            // A film or a game in full screen is not covered.
            Notice::FullScreen(on) => {
                let place = if on { HWND_BOTTOM } else if self.cfg.dock.always_on_top || self.edge.get().is_some() { HWND_TOPMOST } else { HWND_TOP };
                let _ = unsafe { SetWindowPos(sys::host(), Some(place), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
            _ => {}
        }
    }
}

/// Waits for the docks of another process to go, telling them to: one that was starting may not have heard. Theirs is the
/// name until their process ends.
fn alone(private: bool) -> bool {
    let Ok(turn) = (unsafe { CreateMutexW(None, false, w!("Local\\ToysRust.CmdPalDock")) }) else { return false };
    for _ in 0..250 {
        let wait = unsafe { WaitForSingleObject(turn, 20) };
        if wait == WAIT_OBJECT_0 || wait == WAIT_ABANDONED {
            return true;
        }
        close(private);
    }
    false
}

/// The dock's process. Private mode shows no dock: it would move the windows of the real desktop.
pub fn run(root: PathBuf, private: bool, icon: HICON) -> Result<()> {
    if private || !alone(private) {
        return Ok(());
    }
    // Read now, and not before waiting.
    let cfg = Config::load(&settings::folder(&root, private));
    if !cfg.enable_dock {
        return Ok(());
    }
    let found = screens::all();
    let keys: Vec<_> = found.iter().map(|s| s.key.clone()).collect();
    let bars: Vec<_> = found.iter().enumerate().filter_map(|(n, s)| {
        let own = settings::places(&cfg.dock.monitors, &keys)[n].map(|at| &cfg.dock.monitors[at]).filter(|p| p.own.is_some()).map(|p| p.screen.id.clone());
        Some((s.monitor, cfg.dock.on(&keys, n)?, own))
    }).collect();
    if bars.iter().any(|(_, dock, _)| [&dock.start, &dock.center, &dock.end].into_iter().flatten().any(|b| third(&b.pin))) {
        window::write_metadata();
    }
    let icon = icon.0 as usize;
    std::thread::scope(|all| {
        for (monitor, dock, own) in bars {
            let (root, handle) = (root.clone(), monitor.handle.0 as usize);
            all.spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                let screen = sys::Monitor::new(HMONITOR(handle as *mut _));
                log_err("show the dock", show(root, private, HICON(icon as *mut _), screen, dock, own));
                unsafe { CoUninitialize() };
            });
        }
    });
    Ok(())
}

/// The dock of a screen, until it closes.
fn show(root: PathBuf, private: bool, icon: HICON, screen: sys::Monitor, dock: settings::Dock, own: Option<String>) -> Result<()> {
    let mut view = DockView::new(root, private);
    (view.screen, view.cfg.dock, view.own) = (Some(screen), dock, own);
    view.read();
    let size = (640., view.high());
    let pins = view.pins();
    let (apps, extensions) = (pins.iter().any(|p| p.0 == "AllApps"), pins.iter().any(third));
    let signal = if apps || extensions { Some(unsafe { CreateEventW(None, false, false, None) }?) } else { None };
    if let Some(event) = signal.filter(|_| apps) {
        let (sender, receiver) = mpsc::channel();
        window::list_apps(settings::folder(&view.root, private), sender, event);
        view.apps = Some(receiver);
    }
    if let Some(event) = signal.filter(|_| extensions) {
        view.start_extensions(event);
    }
    let options = frame::Options { class: class(private), title: tr("Command Palette dock", "Dock de Command Palette").into(), size, min: (0., 0.), icon, flyout: None, hidden: true, signal, on_signal: |_| {} };
    frame::run(options, Theme::load(Mode::System), Box::new(view))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_pins_the_bands_as_command_palette_does() {
        let cfg = Config::read(&Value::Null);
        assert!(!cfg.enable_dock);
        let only = |bands: &[Band]| tiles(bands, &[], &[]).into_iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(only(&cfg.dock.start), [Tile::Home]);
        assert_eq!(only(&cfg.dock.end), [Tile::Performance, Tile::Network, Tile::Clock]);
        let mut doc = serde_json::json!({"EnableDock": true, "DockSettings": {"Side": "Bottom"}});
        settings::pin_to_dock(&mut doc, Which::All, "Bookmarks", "b1", true);
        let cfg = Config::read(&doc);
        assert_eq!((cfg.enable_dock, cfg.dock.side, cfg.dock.start.len()), (true, 3, 2));
        assert!(cfg.dock.has("b1") && cfg.dock.has("com.microsoft.cmdpal.timedate.dockBand"));
        settings::pin_to_dock(&mut doc, Which::All, "Bookmarks", "b1", false);
        assert!(!Config::read(&doc).dock.has("b1"));
    }

    #[test]
    fn the_menu_of_a_tile_changes_its_texts_and_the_bar() {
        let root = std::env::temp_dir().join(format!("toysrust-dock-menu-{}", std::process::id()));
        let path = settings::path(&settings::folder(&root, true));
        let view = |doc: Value| {
            Store::write(&path, &doc).unwrap();
            DockView::new(root.clone(), true)
        };
        let dock = view(serde_json::json!({"DockSettings": {"DockSize": "Compact", "Backdrop": "Mica", "Theme": "Dark"}}));
        assert_eq!((dock.high(), dock.cfg.dock.backdrop, dock.cfg.dock.theme), (COMPACT, 1, 2));
        // One line, and along the sides there is no compact size.
        assert_eq!(dock.text(&dock.end[0].0, &dock.end[0].1), ["CPU 0%"]);
        assert_eq!(view(serde_json::json!({"DockSettings": {"DockSize": "Compact", "Side": "Left"}})).high(), HIGH);
        let dock = view(Value::Null);
        let (tile, band) = dock.end[0].clone();
        assert_eq!(dock.text(&tile, &band).len(), 2);
        assert_eq!(own_commands(&tile, &band, true).iter().map(|c| c.0).collect::<Vec<_>>(), [TITLES, UNPIN, SETTINGS]);
        assert_eq!(own_commands(&Tile::Home, &band, false).len(), 2);
        dock.change(&band, SUBTITLES);
        let dock = DockView::new(root.clone(), true);
        assert_eq!(dock.text(&tile, &dock.end[0].1), ["CPU 0%"]);
        assert_eq!(dock.end.len(), 3);
        dock.change(&band, UNPIN);
        assert_eq!(DockView::new(root.clone(), true).end.len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_dock_that_hides_leaves_a_strip_at_its_edge() {
        let rc = |left, top, right, bottom| RECT { left, top, right, bottom };
        let screen = rc(0, 0, 1000, 800);
        // The taskbar takes 48 at the bottom.
        for (side, full, hidden, half) in [
            (0, rc(0, 0, 120, 752), rc(0, 0, 2, 752), rc(0, 0, 61, 752)),
            (1, rc(0, 0, 1000, 40), rc(0, 0, 1000, 2), rc(0, 0, 1000, 21)),
            (2, rc(880, 0, 1000, 752), rc(998, 0, 1000, 752), rc(939, 0, 1000, 752)),
            (3, rc(0, 712, 1000, 752), rc(0, 750, 1000, 752), rc(0, 731, 1000, 752)),
        ] {
            assert_eq!((slid(full, side, 0., 2), slid(full, side, 0.5, 2), slid(full, side, 1., 2)), (hidden, half, full));
        }
        // The pointer over the taskbar also brings it out.
        assert_eq!(outwards(rc(0, 750, 1000, 752), 3, &screen), rc(0, 750, 1000, 800));
        assert_eq!(outwards(rc(0, 0, 1000, 2), 1, &screen), rc(0, 0, 1000, 2));
    }

    #[test]
    fn the_shortcut_goes_through_the_tiles() {
        let root = std::env::temp_dir().join(format!("toysrust-dock-keys-{}", std::process::id()));
        let mut view = DockView::new(root, true);
        let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion) = ((900., HIGH), false);
        ui.pass(&mut view);
        let order = view.order();
        assert_eq!(order, ui.nodes.iter().map(|n| n.id).collect::<Vec<_>>());
        let press = |view: &mut DockView, ui: &mut Ui, what: &str| {
            view.notice(ui, Notice::Message(format!("{FOCUS}{what}:1")));
            ui.after.clear();
            order.iter().position(|i| *i == ui.focus)
        };
        assert_eq!(["start", "next", "next", "next", "next"].map(|w| press(&mut view, &mut ui, w)), [Some(0), Some(1), Some(2), Some(3), Some(0)]);
        press(&mut view, &mut ui, "next");
        // Gone and back, it is where it was, unless the user does not want that.
        view.notice(&mut ui, Notice::Active(false));
        assert_eq!((ui.focus, press(&mut view, &mut ui, "start")), (0, Some(1)));
        view.notice(&mut ui, Notice::Active(false));
        view.cfg.dock_remember = false;
        assert_eq!(press(&mut view, &mut ui, "start"), Some(0));
        ui.pass(&mut view);
        ui.key(&mut view, 0x27, Mods::default());
        assert_eq!(ui.focus, order[1]);
        ui.key(&mut view, 0x4A, Mods { shift: true, alt: true, ctrl: false });
        assert_eq!(ui.focus, order[0]);
    }

    fn band(items: &[(&str, &str, &str)]) -> Vec<ext::Shown> {
        let items = items.iter().enumerate().map(|(i, (id, title, sub))| ext::Entry { handle: i as u32, id: id.to_string(), title: title.to_string(), sub: sub.to_string(), icon: "\u{E000}".into(), font: "Meters".into(), ..Default::default() }).collect();
        vec![ext::Shown { pin: ("a!b".into(), "a.band".into()), items }]
    }

    #[test]
    fn a_band_of_an_extension_is_a_tile_for_each_item() {
        let doc = |pin: Value| serde_json::json!({"DockSettings": {"ShowLabels": true, "StartBands": [{"ProviderId": "x!y", "CommandId": "gone"}, pin]}});
        let cfg = Config::read(&doc(serde_json::json!({"ProviderId": "a!b", "CommandId": "a.band", "ShowSubtitles": false})));
        let found = tiles(&cfg.dock.start, &[], &band(&[("one", "Claude", "5h"), ("", "Codex", "")]));
        // One without an id is found by that of its band.
        let ids: Vec<_> = found.iter().map(|t| if let (Tile::Extension { id, art: Some(Art::Font(..)), .. }, Band { titles: true, subtitles: false, .. }) = t { id.as_str() } else { panic!("{t:?}") }).collect();
        assert_eq!(ids, ["one", "a.band"]);
        // What the pin does not say is what the dock says.
        let cfg = Config::read(&doc(serde_json::json!({"ProviderId": "a!b", "CommandId": "a.band"})));
        assert!(matches!(tiles(&cfg.dock.start, &[], &band(&[("one", "Claude", "5h")]))[..], [(Tile::Extension { .. }, Band { titles: true, subtitles: true, .. })]));
    }

    #[test]
    fn the_dock_shows_what_the_extensions_send() {
        let root = std::env::temp_dir().join(format!("toysrust-dock-{}", std::process::id()));
        let pin = serde_json::json!({"ProviderId": "a!b", "CommandId": "a.band", "ShowSubtitles": false});
        crate::settings::Store::write(&settings::path(&settings::folder(&root, true)), &serde_json::json!({"DockSettings": {"StartBands": [pin], "EndBands": []}})).unwrap();
        let mut view = DockView::new(root.clone(), true);
        let ((requests, asked), (replies, inbox)) = (mpsc::channel(), mpsc::channel());
        view.extensions = Some((requests, inbox));
        let mut ui = Ui::new(Theme::plain(true, crate::settings::Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion) = ((640., HIGH), false);
        ui.pass(&mut view);
        assert!(ui.nodes.is_empty());
        for title in ["Claude", "Claude 2"] {
            replies.send(ext::Reply::Bands(band(&[("one", title, "5h: 90%"), ("two", "Codex", "")]))).unwrap();
            view.notice(&mut ui, Notice::Signal);
            ui.pass(&mut view);
            assert_eq!(ui.nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>(), [format!("{title}\n5h: 90%"), "Codex".into()]);
        }
        // One that opens no page is run from here.
        let second = ui.nodes[1].id;
        ui.click(&mut view, second);
        assert!(matches!(asked.try_recv(), Ok(ext::Request::Run(1))));
        ui.after.clear();
        // The menu runs what the item has when it is chosen: it may have been read again while the menu was open.
        let menu = |handle: u32, name: &str| {
            let mut shown = band(&[("one", "Claude", ""), ("two", "Codex", "")]);
            let page = ext::More { handle: handle + 1, id: "edit".into(), name: "Edit".into(), page: true };
            shown[0].items[1].more = vec![ext::More { handle, name: name.into(), ..Default::default() }, page];
            ext::Reply::Bands(shown)
        };
        for (now, chosen, runs) in [("Refresh", 1, true), ("Refresh", 0, false), ("Delete", 1, false)] {
            replies.send(menu(10, "Refresh")).unwrap();
            view.notice(&mut ui, Notice::Signal);
            ui.pass(&mut view);
            let second = ui.nodes[1].rect;
            ui.right_click(&mut view, (second.x + 1., second.cy()));
            assert_eq!(std::mem::take(&mut ui.after).len(), 1);
            replies.send(menu(20, now)).unwrap();
            view.notice(&mut ui, Notice::Message(format!("{MENU}{chosen}")));
            assert_eq!(matches!(asked.try_recv(), Ok(ext::Request::Run(20))), runs, "{now} {chosen}");
        }
        // A question is asked once nobody holds the window.
        replies.send(ext::Reply::Done(ext::Outcome::Confirm { question: "Sure?".into(), handle: 3 })).unwrap();
        view.notice(&mut ui, Notice::Signal);
        assert_eq!(ui.after.len(), 1);
        // Closing lets go of the extensions.
        view.leave_extensions();
        assert!(matches!(asked.try_recv(), Ok(ext::Request::Bands(pins)) if pins.is_empty()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn what_a_tile_says_is_shown_beside_the_bar() {
        let root = std::env::temp_dir().join(format!("toysrust-dock-tip-{}", std::process::id()));
        let pin = serde_json::json!({"ProviderId": "a!b", "CommandId": "a.band", "ShowSubtitles": false});
        crate::settings::Store::write(&settings::path(&settings::folder(&root, true)), &serde_json::json!({"DockSettings": {"StartBands": [pin], "EndBands": []}})).unwrap();
        let mut view = DockView::new(root.clone(), true);
        let mut ui = Ui::new(Theme::plain(true, crate::settings::Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion) = ((640., HIGH), false);
        let show = |view: &mut DockView, ui: &mut Ui, sub: &str, later: f64| {
            view.shown = band(&[("one", "\u{2800}\u{2800}", sub)]);
            view.read();
            ui.now += later;
            ui.after.clear();
            ui.pass(view);
            (view.hint.clone().map(|h| h.1), ui.after.len())
        };
        show(&mut view, &mut ui, "", 0.);
        let tile = ui.nodes[0].rect;
        ui.mouse_move(&mut view, (tile.cx(), tile.cy()));
        assert_eq!(show(&mut view, &mut ui, "5h: 90%\nWeekly: 40%", 100.), (None, 0));
        // All its lines, without the title that only keeps room; once, until they change.
        assert_eq!(show(&mut view, &mut ui, "5h: 90%\nWeekly: 40%", 500.), (Some("5h: 90%\nWeekly: 40%".into()), 1));
        assert_eq!(show(&mut view, &mut ui, "5h: 90%\nWeekly: 40%", 500.), (Some("5h: 90%\nWeekly: 40%".into()), 0));
        assert_eq!(show(&mut view, &mut ui, "5h: 89%", 500.), (Some("5h: 89%".into()), 1));
        // It does not cover the menu, nor stays when the pointer leaves.
        view.menu = Some((0, Tile::Home, Band::default()));
        assert_eq!(show(&mut view, &mut ui, "5h: 89%", 0.), (None, 1));
        view.menu = None;
        assert_eq!(show(&mut view, &mut ui, "5h: 89%", 0.).1, 1);
        ui.mouse_leave();
        assert_eq!(show(&mut view, &mut ui, "5h: 89%", 0.), (None, 1));
        let _ = std::fs::remove_dir_all(root);

        let screen = RECT { left: 0, top: 0, right: 1000, bottom: 800 };
        let at = |left, top, side| beside(RECT { left, top, right: left + 40, bottom: top + 40 }, (200, 60), screen, side);
        assert_eq!([at(0, 400, 0), at(480, 0, 1), at(960, 400, 2), at(480, 760, 3)], [(40, 390), (400, 40), (760, 390), (400, 700)]);
        assert_eq!([at(0, 0, 1), at(960, 0, 1), at(0, 0, 0)], [(0, 40), (800, 40), (40, 0)]);
    }

    /// `cargo test capture_dock -- --ignored`, with an extension to pin in `TOYSRUST_DOCK_PIN`, as `provider/command`.
    #[test]
    #[ignore = "needs a desktop and starts a real extension"]
    fn capture_dock() {
        let Ok(pin) = std::env::var("TOYSRUST_DOCK_PIN") else { return };
        let (provider, command) = pin.split_once('/').unwrap();
        let root = std::env::temp_dir().join(format!("toysrust-dock-capture-{}", std::process::id()));
        let mut doc = serde_json::json!({});
        settings::pin_to_dock(&mut doc, Which::All, provider, command, true);
        crate::settings::Store::write(&settings::path(&settings::folder(&root, true)), &doc).unwrap();
        let at = root.clone();
        crate::settings_ui::tests::capture::shot("dock", (900., HIGH), true, move || {
            let mut view = DockView::new(at, true);
            view.placed = true;
            window::write_metadata();
            view.start_extensions(HANDLE::default());
            // The pictures have no signal to wait for.
            std::thread::sleep(std::time::Duration::from_secs(5));
            view.replies(&mut Ui::new(Theme::load(Mode::System)).unwrap());
            Box::new(view)
        });
        let _ = std::fs::remove_dir_all(root);
    }

    /// `cargo test hides_for_real -- --ignored --nocapture`, with nobody at the computer: a dock that hides on each screen, which
    /// moves no other window, touched with the pointer and called with its shortcut.
    #[test]
    #[ignore = "needs a desktop, moves the pointer and takes the keyboard"]
    fn hides_for_real() {
        use std::{thread::sleep, time::Duration};
        let found = screens::all();
        // At the top of the first screen and at the bottom of the rest, or the other way round.
        let swapped = std::env::var_os("TOYSRUST_DOCK_SWAP").is_some();
        let side = |n: usize| if (n == 0) != swapped { 1 } else { 3 };
        for (n, s) in found.iter().enumerate() {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, uEdge: EDGES[side(n)], rc: s.monitor.area, ..Default::default() };
            let taken = unsafe { SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut data) };
            assert!(taken == 0 && !taskbar_hides(EDGES[side(n)]) && !sys::full_screen(), "the edge is in use");
        }
        let root = std::env::temp_dir().join(format!("toysrust-dock-hides-{}", std::process::id()));
        let works: Vec<RECT> = found.iter().map(|s| s.monitor.work).collect();
        let mut before = POINT::default();
        let _ = unsafe { GetCursorPos(&mut before) };
        let go = |x: i32, y: i32| {
            let _ = unsafe { SetCursorPos(x, y) };
            sys::empty_input();
        };
        let rects = || docks(true).iter().map(|(w, _)| {
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(*w, &mut r) };
            r
        }).collect::<Vec<_>>();
        let high = |r: &RECT| r.bottom - r.top;
        std::thread::scope(|all| {
            for (n, s) in found.iter().enumerate() {
                let (root, handle) = (root.clone(), s.monitor.handle.0 as usize);
                let dock = settings::Dock { auto_hide: true, side: side(n) as i64, ..Config::read(&Value::Null).dock };
                all.spawn(move || {
                    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                    show(root, true, HICON::default(), sys::Monitor::new(HMONITOR(handle as *mut _)), dock, None).unwrap();
                });
            }
            let seen = std::panic::catch_unwind(|| {
                let middle = |n: usize| ((found[n].monitor.area.left + found[n].monitor.area.right) / 2, (found[n].monitor.area.top + found[n].monitor.area.bottom) / 2);
                go(middle(0).0, middle(0).1);
                let wait = |ms| sleep(Duration::from_millis(ms));
                wait(700);
                println!("starts {:?}", rects());
                wait(2000);
                println!("hidden {:?}", rects());
                assert!(rects().len() == found.len() && rects().iter().all(|r| high(r) < 6));
                for (n, s) in found.iter().enumerate() {
                    let a = s.monitor.area;
                    go(middle(n).0, if side(n) == 1 { a.top } else { a.bottom - 1 });
                    wait(900);
                    println!("touched {n} {:?}", rects());
                    assert!(high(&rects()[n]) > 30);
                    go(middle(n).0, middle(n).1);
                    wait(1100);
                    assert!(high(&rects()[n]) < 6, "{:?}", rects());
                }
                let front = || docks(true).iter().position(|d| d.0 == unsafe { GetForegroundWindow() });
                focus(true, true);
                wait(600);
                println!("shortcut {:?} {:?}", front(), rects());
                assert!(front().is_some_and(|n| high(&rects()[n]) > 30));
                let first = front();
                for _ in 0..4 {
                    focus(true, true);
                    wait(300);
                }
                println!("after the last item {:?}", front());
                assert_eq!(front() != first, found.len() > 1);
            });
            close(true);
            go(before.x, before.y);
            seen.unwrap();
        });
        assert_eq!(docks(true).len(), 0);
        // Nobody else was moved.
        assert!(screens::all().iter().map(|s| s.monitor.work).eq(works));
        let _ = std::fs::remove_dir_all(root);
    }

    /// `cargo test capture_bars -- --ignored`: the two sizes, without labels too.
    #[test]
    #[ignore = "needs a desktop"]
    fn capture_bars() {
        let image = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/site/share.jpg");
        for (name, size, labels, mode) in [("bar", "Default", true, "None"), ("bar-compact", "Compact", true, "None"), ("bar-bare", "Default", false, "None"), ("bar-light", "Compact", true, "None"), ("bar-tint", "Default", true, "CustomColor"), ("bar-tint-light", "Default", true, "CustomColor"), ("bar-image", "Default", true, "Image")] {
            let root = std::env::temp_dir().join(format!("toysrust-dock-{name}-{}", std::process::id()));
            let doc = serde_json::json!({"DockSettings": {"DockSize": size, "ShowLabels": labels, "ColorizationMode": mode, "CustomThemeColor": {"A": 255, "R": 200, "G": 60, "B": 20}, "BackgroundImagePath": image, "BackgroundImageOpacity": 60}});
            Store::write(&settings::path(&settings::folder(&root, true)), &doc).unwrap();
            let at = root.clone();
            crate::settings_ui::tests::capture::shot(name, (700., if size == "Compact" { COMPACT } else { HIGH }), true, move || {
                let mut view = DockView::new(at, true);
                view.placed = true;
                Box::new(view)
            });
            let _ = std::fs::remove_dir_all(root);
        }
    }
}
