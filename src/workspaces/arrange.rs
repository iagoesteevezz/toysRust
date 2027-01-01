//! What Workspaces decides, apart from how Windows does it: which application a window belongs to,
//! which window goes where, and the order in which things are launched and moved (the launcher and
//! the window arranger of PowerToys).
use super::data::*;

/// An entry of Windows' list of applications, or what is known of an executable not in it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Installed {
    pub name: String,
    /// Executable or folder.
    pub path: String,
    /// What its shortcut passes to the executable.
    pub args: String,
    pub package_full_name: String,
    pub aumid: String,
    /// `steam://…` for Steam games.
    pub protocol: String,
    pub can_elevate: bool,
    pub pwa_app_id: String,
}

impl Installed {
    pub fn steam(&self) -> bool {
        self.protocol.starts_with("steam:")
    }
    pub fn browser(&self) -> Option<Browser> {
        let p = self.path.to_lowercase();
        if p.ends_with("msedge.exe") { Some(Browser::Edge) } else if p.ends_with("chrome.exe") { Some(Browser::Chrome) } else { None }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Browser { Edge, Chrome }

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}
pub fn stem(path: &str) -> &str {
    let name = file_name(path);
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}
fn parent(path: &str) -> &str {
    path.rsplit_once(['\\', '/']).map_or("", |(p, _)| p)
}

/// The application a process is, as PowerToys' `GetApp` finds it. `parent_exe` is the executable of
/// the process that started it, asked only when needed. None for the frame of Store apps.
pub fn identify(exe: &str, windows_dir: &str, list: &[Installed], parent_exe: impl FnOnce() -> String) -> Option<Installed> {
    let upper = exe.to_uppercase();
    if upper.is_empty() || upper.ends_with("APPLICATIONFRAMEHOST.EXE") {
        return None;
    }
    // The development kit of Windows lists the same program.
    if upper == format!("{}\\EXPLORER.EXE", windows_dir.to_uppercase()) {
        return Some(Installed { name: "File Explorer".into(), path: exe.into(), ..Default::default() });
    }
    let mut same_file = None;
    for app in list.iter().filter(|a| !a.path.is_empty()) {
        let install = app.path.to_uppercase();
        if upper.contains(&install) {
            let mut found = app.clone();
            if !install.ends_with(".EXE") {
                found.path = exe.into();
            }
            return Some(found);
        }
        // Some programs have several executables in subfolders, and only one is listed.
        if file_name(&upper) == file_name(&install) {
            same_file = Some(app);
        }
    }
    if let Some(app) = same_file {
        return Some(app.clone());
    }
    let name = stem(exe).to_uppercase();
    if let Some(app) = list.iter().find(|a| a.name.to_uppercase() == name) {
        return Some(Installed { path: exe.into(), ..app.clone() });
    }
    // Steam games run from a subfolder of what started them.
    let parent_dir = parent(&parent_exe()).to_uppercase();
    if !parent_dir.is_empty() && upper.starts_with(&parent_dir)
        && let Some(app) = list.iter().find(|a| !a.path.is_empty() && parent(&a.path).to_uppercase() == parent_dir) {
            return Some(app.clone());
        }
    Some(Installed { name: stem(exe).into(), path: exe.into(), ..Default::default() })
}

/// A window of the desktop that could belong to an application.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Window {
    pub id: isize,
    pub app: Installed,
    pub title: String,
    /// As a program that knows nothing about scaling sees it.
    pub rect: Rect,
    pub minimized: bool,
    pub maximized: bool,
    /// Can be resized.
    pub thick: bool,
    /// A menu or a notification.
    pub popup: bool,
    pub elevated: bool,
    /// The monitor's number.
    pub monitor: u32,
    /// The virtual desktop, from 1, if all of them were looked at.
    pub desktop: u32,
    /// The id Workspaces gave the window when it placed it.
    pub stamp: String,
}

/// A monitor as it is now.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Screen {
    pub number: u32,
    pub dpi: u32,
    /// Physical pixels, without the taskbar.
    pub work: Rect,
    pub primary: bool,
}

/// Where a window has to go: physical pixels of the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    pub rect: Rect,
    pub minimized: bool,
    pub maximized: bool,
    /// Position of the monitor in the list.
    pub screen: usize,
}

fn scaled(r: Rect, factor: f32) -> Rect {
    // PowerToys rounds the edges, not the sizes.
    let edge = |v: i32| (v as f32 * factor).round() as i32;
    let (x, y) = (edge(r.x), edge(r.y));
    Rect { x, y, width: edge(r.x + r.width) - x, height: edge(r.y + r.height) - y }
}

/// None if the workspace says nothing about the monitor the application was on. Without that
/// monitor now, it is opened minimized on the main one.
pub fn placement(app: &App, saved: &[Monitor], screens: &[Screen]) -> Option<Placement> {
    let mut saved_dpi = saved.iter().find(|m| m.number == app.monitor)?.dpi;
    let (mut rect, mut minimized, mut maximized) = (app.position, app.minimized, app.maximized);
    let screen = match screens.iter().position(|s| s.number == app.monitor) {
        Some(i) => {
            if maximized && !minimized && (rect.width <= 0 || rect.height <= 0) {
                (rect, saved_dpi) = (screens[i].work, 96);
            }
            i
        }
        None => {
            let i = screens.iter().position(|s| s.primary).unwrap_or(0);
            (rect, saved_dpi, minimized, maximized) = (screens.get(i)?.work, 96, true, false);
            i
        }
    };
    let dpi = screens.get(screen)?.dpi.max(1) as f32;
    let rect = scaled(scaled(rect, saved_dpi as f32 / dpi), dpi / 96.);
    Some(Placement { rect, minimized, maximized, screen })
}

/// How far a window is from where an application was; the lowest is moved first.
pub fn distance(app: &App, w: &Window) -> i64 {
    if app.minimized && w.minimized {
        return 0;
    }
    // A minimized window goes with a normal one only if there is nothing else.
    let penalty = if app.minimized || w.minimized { 10_000 } else { 1 };
    let (a, b) = (app.position, w.rect);
    let d = |x: i32, y: i32| (x as i64 - y as i64).abs();
    penalty + d(a.x, b.x) + d(a.y, b.y) + d(a.x + a.width, b.x + b.width) + d(a.y + a.height, b.y + b.height)
}

fn is_instance(app: &App, w: &Window) -> bool {
    (app.name == w.app.name || app.path == w.app.path) && app.pwa_app_id == w.app.pwa_app_id
}

/// The states of PowerToys' `LaunchingState`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Waiting,
    Launched,
    Moved,
    Failed,
    Canceled,
    Skipped,
}

impl State {
    pub fn finished(self) -> bool {
        !matches!(self, State::Waiting | State::Launched)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Launch {
    Started,
    Failed(String),
    /// The user said no to the elevation.
    Canceled,
    Skipped,
}

/// The desktop the launcher works on.
pub trait System {
    fn windows(&mut self) -> Vec<Window>;
    fn screens(&mut self) -> Vec<Screen>;
    fn place(&mut self, window: isize, app: &App, to: Placement) -> bool;
    fn start(&mut self, app: &App) -> Launch;
    /// The number of the virtual desktop in use, from 1.
    fn desktop(&mut self) -> u32;
    /// Shows that virtual desktop, making the ones missing. Nothing if it is the one in use.
    fn go_to(&mut self, desktop: u32) -> bool;
    /// Milliseconds.
    fn now(&mut self) -> u64;
    fn wait(&mut self, ms: u64);
    fn canceled(&mut self) -> bool;
    fn report(&mut self, states: &[State]);
}

const TICK: u64 = 100;
/// How often the windows are looked at.
const LOOK: u64 = 300;
/// Time given to an instance of an application to show its window before the next one starts.
const INSTANCE_WAIT: u64 = 3000;
const IDLE_LIMIT: u64 = 10_000;
const REPOSITION_LIMIT: u64 = 3000;

struct Run<'a> {
    apps: &'a [App],
    saved: &'a [Monitor],
    states: Vec<State>,
    windows: Vec<Option<isize>>,
    /// The virtual desktop at work: only its applications count.
    desktop: u32,
}

impl Run<'_> {
    fn mine(&self, i: usize) -> bool {
        self.apps[i].desktop == self.desktop
    }

    /// The first one still to start.
    fn next(&self) -> Option<usize> {
        (0..self.apps.len()).find(|&i| self.mine(i) && self.states[i] == State::Waiting)
    }

    fn finished(&self) -> bool {
        (0..self.apps.len()).all(|i| !self.mine(i) || self.states[i].finished())
    }

    fn assign(&mut self, sys: &mut dyn System, i: usize, window: isize) -> bool {
        let screens = sys.screens();
        let ok = placement(&self.apps[i], self.saved, &screens).is_some_and(|p| sys.place(window, &self.apps[i], p));
        self.states[i] = if ok { State::Moved } else { State::Failed };
        self.windows[i] = Some(window);
        sys.report(&self.states);
        ok
    }

    /// Moves the windows that are already open, nearest pairs first.
    fn move_existing(&mut self, sys: &mut dyn System, before: &[Window]) {
        let mut done: Vec<bool> = (0..self.apps.len()).map(|i| !self.mine(i)).collect();
        let mut used: Vec<isize> = vec![];
        loop {
            let mut best: Option<(i64, usize, isize)> = None;
            for (i, app) in self.apps.iter().enumerate() {
                if done[i] {
                    continue;
                }
                let candidates = before.iter().filter(|w| !w.popup && !used.contains(&w.id) && (w.app.steam() || w.thick) && is_instance(app, w));
                match candidates.map(|w| (distance(app, w), w.id)).min_by_key(|c| c.0) {
                    Some((d, id)) if best.is_none_or(|b| d < b.0) => best = Some((d, i, id)),
                    Some(_) => {}
                    // It has to be started.
                    None => done[i] = true,
                }
            }
            let Some((_, i, window)) = best else { break };
            done[i] = true;
            if self.assign(sys, i, window) {
                used.push(window);
            }
        }
    }

    /// Gives a window to an application that was launched and has none. Returns whether one took it.
    fn process(&mut self, sys: &mut dyn System, w: &Window) -> bool {
        if self.windows.contains(&Some(w.id)) || w.rect.width <= 0 || w.rect.height <= 0 {
            return false;
        }
        let waiting = (0..self.apps.len()).find(|&i| {
            let a = &self.apps[i];
            self.mine(i) && self.states[i] == State::Launched && self.windows[i].is_none() && (a.name == w.app.name || a.path == w.app.path)
        });
        let Some(i) = waiting else { return false };
        self.assign(sys, i, w.id);
        true
    }

    fn cancel(&mut self, sys: &mut dyn System) {
        self.states.iter_mut().filter(|s| **s == State::Waiting).for_each(|s| *s = State::Canceled);
        sys.report(&self.states);
    }
}

/// Launches a workspace: moves what is open if asked to, starts the rest one by one and places their
/// windows as they appear. Returns the state of each application. Windows lets nobody move the windows of other
/// programs between virtual desktops, but they open on the one in use: each desktop is shown in its turn.
pub fn launch(w: &Workspace, sys: &mut dyn System) -> Vec<State> {
    let mut run = Run { apps: &w.apps, saved: &w.monitors, states: vec![State::Waiting; w.apps.len()], windows: vec![None; w.apps.len()], desktop: 0 };
    sys.report(&run.states);
    let mut desktops: Vec<u32> = w.apps.iter().map(|a| a.desktop).collect();
    desktops.sort();
    desktops.dedup();
    let home = sys.desktop();
    for desktop in desktops {
        if sys.canceled() {
            run.cancel(sys);
            break;
        }
        run.desktop = desktop;
        launch_here(w, sys, &mut run);
    }
    if w.apps.iter().any(|a| a.desktop > 0) {
        sys.go_to(home);
    }
    run.states
}

/// The applications of one virtual desktop.
fn launch_here(w: &Workspace, sys: &mut dyn System, run: &mut Run) {
    let desktop = run.desktop;
    if desktop > 0 {
        sys.go_to(desktop);
    }
    let before = sys.windows();
    if w.move_existing {
        run.move_existing(sys, &before);
    }
    let old: Vec<isize> = before.iter().map(|w| w.id).collect();
    let (mut idle_since, mut looked, mut waited) = (sys.now(), 0, 0);
    loop {
        if sys.canceled() {
            run.cancel(sys);
            return;
        }
        if let Some(i) = run.next() {
            let app = &w.apps[i];
            let blocked = (0..w.apps.len()).any(|j| run.states[j] == State::Launched && (w.apps[j].name == app.name || w.apps[j].path == app.path));
            if blocked && waited < INSTANCE_WAIT {
                waited += TICK;
            } else {
                if waited > 0 {
                    // Some programs, as Outlook, fail if two instances start at once.
                    sys.wait(1000);
                    waited = 0;
                    if sys.canceled() {
                        continue;
                    }
                }
                if desktop > 0 {
                    // A program that brought up a window it had may have changed it.
                    sys.go_to(desktop);
                }
                run.states[i] = match sys.start(app) {
                    Launch::Started => State::Launched,
                    Launch::Failed(_) => State::Failed,
                    Launch::Canceled => State::Canceled,
                    Launch::Skipped => State::Skipped,
                };
                sys.report(&run.states);
                idle_since = sys.now();
            }
        }
        if sys.now() - looked >= LOOK {
            looked = sys.now();
            for window in sys.windows().iter().filter(|w| !old.contains(&w.id)) {
                if run.process(sys, window) {
                    idle_since = sys.now();
                }
            }
        }
        if run.next().is_none() || sys.now() - idle_since >= IDLE_LIMIT {
            break;
        }
        sys.wait(TICK);
    }
    // A last chance, also for programs that reused a window they had.
    let start = sys.now();
    // Leaving a desktop before a window opens would open it on the next one.
    let limit = if desktop > 0 { IDLE_LIMIT } else { REPOSITION_LIMIT };
    while !run.finished() && sys.now() - start < limit {
        if sys.canceled() {
            break;
        }
        let mut windows = sys.windows();
        windows.sort_by_key(|w| old.contains(&w.id));
        for window in &windows {
            run.process(sys, window);
        }
        sys.wait(LOOK);
    }
}

/// The things to try, in order, to start an application: (what to open, its arguments).
/// `protocols` are the URI schemes of its package; `exists` says whether a file is there.
pub fn attempts(app: &App, protocols: &[String], exists: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut list = vec![];
    let folder = |id: &str| format!("shell:AppsFolder\\{id}");
    if !app.package_full_name.is_empty() {
        // Packaged programs take arguments through their protocol.
        if let Some(scheme) = protocols.first() {
            let sep = if app.args.starts_with(':') { "" } else { ":" };
            list.push((format!("{scheme}{sep}{}", app.args), String::new()));
        }
        if !app.aumid.is_empty() {
            list.push((folder(&app.aumid), app.args.clone()));
        }
    }
    if app.aumid.contains("steam:") {
        list.push((app.aumid.clone(), app.args.clone()));
    }
    let (mut path, mut args) = (app.path.clone(), app.args.clone());
    if !app.pwa_app_id.is_empty() {
        if app.version.parse::<i32>().is_ok_and(|v| v >= 1) && !app.aumid.is_empty() {
            list.push((folder(&app.aumid), app.args.clone()));
        }
        let name = file_name(&app.path);
        let proxy = [("msedge.exe", "msedge_proxy.exe"), ("chrome.exe", "chrome_proxy.exe")].into_iter().find(|p| name.eq_ignore_ascii_case(p.0));
        if let Some((_, proxy)) = proxy {
            path = format!("{}\\{proxy}", parent(&app.path));
            args = format!("--profile-directory=Default --app-id={} {}", app.pwa_app_id, app.args);
        }
    }
    if exists(&path) {
        list.push((path, args));
    }
    list
}

/// Packaged apps have their version in the path, which changes when they are updated.
pub fn update_packages(w: &mut Workspace, list: &[Installed]) -> bool {
    let mut changed = false;
    for app in &mut w.apps {
        let Some(installed) = list.iter().find(|a| a.name == app.name) else { continue };
        if !app.package_full_name.is_empty() && !installed.package_full_name.is_empty() && app.package_full_name != installed.package_full_name {
            app.path = format!("{}\\{}", installed.path, file_name(&app.path));
            app.package_full_name = installed.package_full_name.clone();
            changed = true;
        }
    }
    changed
}

/// The applications of a snapshot. `guid` gives the windows without one a new id.
pub fn capture(windows: &[Window], monitors: &[Monitor], guid: impl Fn() -> String) -> Vec<App> {
    windows
        .iter()
        .filter(|w| !w.popup && w.rect.width > 0 && w.rect.height > 0 && !w.title.is_empty())
        // Only Steam games count without a resizable frame.
        .filter(|w| !w.app.name.is_empty() && (w.app.steam() || w.thick))
        .map(|w| {
            // Minimized windows are kept somewhere off the screen.
            let area = monitors.iter().find(|m| m.number == w.monitor).or(monitors.first()).map(|m| m.unaware);
            App {
                id: if w.stamp.is_empty() { guid() } else { w.stamp.clone() },
                name: w.app.name.clone(),
                title: w.title.clone(),
                path: w.app.path.clone(),
                package_full_name: w.app.package_full_name.clone(),
                aumid: w.app.aumid.clone(),
                pwa_app_id: w.app.pwa_app_id.clone(),
                version: "1".into(),
                elevated: w.elevated,
                can_elevate: w.app.can_elevate,
                minimized: w.minimized,
                maximized: w.maximized,
                position: if w.minimized { area.unwrap_or(w.rect) } else { w.rect },
                monitor: w.monitor,
                desktop: w.desktop,
                ..Default::default()
            }
        })
        .collect()
}

/// After "Launch and edit", what the user had written stays: arguments, elevation and, for
/// applications whose position was edited by hand (`edited`), the edited one.
pub fn recaptured(captured: &mut Workspace, draft: &Workspace, edited: &[String]) {
    let mut left: Vec<&App> = draft.apps.iter().collect();
    for app in &mut captured.apps {
        let found = left.iter().position(|a| same_id(&a.id, &app.id)).or_else(|| left.iter().position(|a| a.name == app.name && a.path == app.path && a.pwa_app_id == app.pwa_app_id));
        let Some(old) = found.map(|i| left.remove(i)) else { continue };
        app.id = old.id.clone();
        app.args = old.args.clone();
        app.elevated = old.elevated;
        app.can_elevate |= old.can_elevate;
        app.raw = old.raw.clone();
        if app.desktop == 0 {
            app.desktop = old.desktop;
        }
        if edited.iter().any(|id| same_id(id, &old.id)) {
            (app.position, app.minimized, app.maximized, app.monitor) = (old.position, old.minimized, old.maximized, old.monitor);
        }
    }
    captured.id = draft.id.clone();
    captured.name = draft.name.clone();
    captured.created = draft.created;
    captured.last_launched = draft.last_launched;
    captured.shortcut = draft.shortcut;
    captured.move_existing = draft.move_existing;
    captured.raw = draft.raw.clone();
}

/// "Workspace 3" after "Workspace 2".
pub fn default_name<'a>(prefix: &str, names: impl Iterator<Item = &'a str>) -> String {
    let last = names.filter_map(|n| n.strip_prefix(prefix)?.strip_prefix(' ')?.trim().parse::<u64>().ok()).max().unwrap_or(0);
    format!("{prefix} {}", last.saturating_add(1))
}

/// The order of the list, as PowerToys' `sortby`: last launched, created, name.
pub fn sorted(list: &[Workspace], by: usize, search: &str) -> Vec<usize> {
    let q = search.trim().to_lowercase();
    let mut out: Vec<usize> = (0..list.len())
        .filter(|&i| q.is_empty() || list[i].name.to_lowercase().contains(&q) || list[i].apps.iter().any(|a| a.name.to_lowercase().contains(&q)))
        .collect();
    out.sort_by(|&a, &b| {
        let (a, b) = (&list[a], &list[b]);
        match by {
            0 => b.last_launched.cmp(&a.last_launched),
            1 => b.created.cmp(&a.created),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });
    out
}

/// How long ago something happened, in the unit PowerToys says it in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ago { Never, Recently, Minute, Minutes(i64), Hour, Hours(i64), Yesterday, Days(i64), Month, Months(i64), Year, Years(i64) }

pub fn ago(last: Option<i64>, now: i64) -> Ago {
    let Some(last) = last.filter(|&t| t > 0) else { return Ago::Never };
    let d = (now - last).abs();
    const HOUR: i64 = 3600;
    const DAY: i64 = 24 * HOUR;
    const MONTH: i64 = 30 * DAY;
    match d {
        _ if d < 60 => Ago::Recently,
        _ if d < 120 => Ago::Minute,
        _ if d < 45 * 60 => Ago::Minutes(d / 60),
        _ if d < 90 * 60 => Ago::Hour,
        _ if d < DAY => Ago::Hours((d / HOUR).max(1)),
        _ if d < 2 * DAY => Ago::Yesterday,
        _ if d < 30 * DAY => Ago::Days(d / DAY),
        _ if d < 12 * MONTH => {
            let m = d / MONTH;
            if m <= 1 { Ago::Month } else { Ago::Months(m) }
        }
        _ => {
            let y = d / (365 * DAY);
            if y <= 1 { Ago::Year } else { Ago::Years(y) }
        }
    }
}
