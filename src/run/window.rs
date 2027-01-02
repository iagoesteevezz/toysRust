//! The search window, a process of its own. It hides rather than closes, so the next time it is
//! there at once; the resident process shows it again.
use super::{community::Wish, plugins::Host, *};
use crate::{
    app::{log_err, tr},
    settings::Store,
    settings_ui::assets::decode,
    ui::{gfx::*, theme::{Mode, Theme}, widgets::*, window, *},
    workspaces::desktop,
};
use std::{collections::HashMap, path::PathBuf, rc::Rc, sync::mpsc};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::*, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

pub const WIDTH: f32 = 640.;
/// The search box and its margins.
const TOP: f32 = 64.;
/// A result and the gap below it.
const ROW_H: f32 = 54.;
const HINT_H: f32 = 40.;
const SHOW: &str = "show";
const EXIT: &str = "exit";

pub fn class(private: bool) -> PCWSTR {
    if private { w!("ToysRust.Run-private") } else { w!("ToysRust.Run") }
}

macro_rules! pictures {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../assets/run/", $name, ".dark.png")) as &[u8], include_bytes!(concat!("../../assets/run/", $name, ".light.png")) as &[u8])),*]
    };
}
macro_rules! utilities {
    ($($name:literal),*) => {
        &[$(($name, include_bytes!(concat!("../../assets/icons/", $name, ".png")) as &[u8])),*]
    };
}
/// PowerToys' plugin icons (MIT).
const PICTURES: &[(&str, &[u8], &[u8])] = pictures!(
    "app", "calculator", "folder", "file", "shell", "uri", "info", "WebSearch", "timeDate", "time", "calendar", "unitconverter", "ValueGenerator",
    "WindowsSettings", "reg", "service", "history", "shutdown", "restart", "logoff", "lock", "sleep", "recyclebin", "firmwareSettings",
    "PowerToys", "WindowsTerminal", "indexer", "Warning", "code", "oneNote", "networkAdapter",
);
/// Icons of PowerToys' utilities, the same in both themes.
const UTILITIES: &[(&str, &[u8])] = utilities!("ColorPicker", "FancyZones", "Hosts", "ScreenRuler", "TextExtractor", "ShortcutGuide", "RegistryPreview", "CropAndLock", "EnvironmentVariables", "Workspaces");

/// One of the pictures above, decoded once.
pub(crate) fn picture(name: &str, dark: bool) -> Option<Image> {
    thread_local!(static DONE: std::cell::RefCell<HashMap<(String, bool), Option<Image>>> = Default::default());
    DONE.with_borrow_mut(|done| {
        done.entry((name.to_string(), dark))
            .or_insert_with(|| {
                let themed = PICTURES.iter().find(|p| p.0 == name).map(|p| if dark { p.1 } else { p.2 });
                themed.or_else(|| UTILITIES.iter().find(|p| p.0 == name).map(|p| p.1)).and_then(|bytes| decode(bytes, 0.).ok())
            })
            .clone()
    })
}

/// Files whose own icon says more than a picture of them would.
fn has_thumbnail(path: &str) -> bool {
    let path = std::path::Path::new(path);
    path.is_file() && !path.extension().is_some_and(|x| ["exe", "lnk", "url", "appref-ms"].iter().any(|e| x.eq_ignore_ascii_case(e)))
}

/// Explorer's thumbnail of a file, or its icon if it has none.
// shortcut: a file of this computer is read on the launcher's thread as its row is first drawn; move to a thread if a handler is slow.
fn thumbnail(path: &str, size: i32) -> Option<Image> {
    use windows::Win32::UI::Shell::*;
    if !has_thumbnail(path) {
        return None;
    }
    let name = crate::sys::wide(path);
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None).ok()?;
        let bitmap = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT).ok()?;
        let mut shape = BITMAP::default();
        let read = GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut shape as *mut _ as *mut _));
        let (w, h) = (shape.bmWidth, shape.bmHeight.abs());
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut pixels = vec![0u32; (w.max(0) * h) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = if read > 0 && !pixels.is_empty() { GetDIBits(dc, bitmap, 0, h as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS) } else { 0 };
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        // Photographs come without an alpha channel: all of it zero.
        if pixels.iter().all(|p| p >> 24 == 0) {
            pixels.iter_mut().for_each(|p| *p |= 0xFF00_0000);
        }
        (lines == h && h > 0).then(|| Image { size: (w as u32, h as u32), pixels: Rc::new(pixels) })
    }
}

/// The picture of a result, kept in `icons` once it is there.
pub(crate) fn image(icons: &mut HashMap<(Icon, bool), Option<Image>>, system: Option<&os::System>, icon: &Icon, dark: bool, size: i32, thumbnails: bool) -> Option<Image> {
    let key = (icon.clone(), dark);
    if let Some(known) = icons.get(&key) {
        return known.clone();
    }
    let made = match icon {
        Icon::Picture(name) => picture(name, dark),
        Icon::File(path) => std::fs::read(path).ok().and_then(|bytes| decode(&bytes, 0.).ok()).or_else(|| picture("app", dark)),
        Icon::Png(bytes) => decode(bytes, 0.).ok(),
        Icon::Shell(path) => {
            let make = move |path: &str| thumbnails.then(|| thumbnail(path, size)).flatten().or_else(|| desktop::icon(path, "", size));
            // Until another computer answers there is a plain one.
            let Some(found) = system.map_or_else(|| Some(make(path)), |s| s.picture(path, make)) else { return picture("file", dark) };
            found.or_else(|| picture("app", dark))
        }
    };
    icons.insert(key, made.clone());
    made
}

pub struct Launcher {
    pub root: PathBuf,
    /// Uses private event names.
    pub private: bool,
    pub host: Rc<dyn Host>,
    pub cfg: Config,
    pub query: String,
    pub items: Vec<Item>,
    pub selected: usize,
    /// The highlighted button of the selected result.
    pub button: Option<usize>,
    /// First result or hint shown.
    first: usize,
    used: serde_json::Value,
    icons: HashMap<(Icon, bool), Option<Image>>,
    /// Asked of the real window after painting; tests read it.
    pub done: Option<Action>,
    /// Typed and not searched for yet: when to do it, and whether the slow sources are due too.
    waiting: Option<(f64, bool)>,
    /// What the box must hold from the next pass on.
    put: Option<String>,
    /// The process is leaving.
    quit: bool,
    /// Gets the applications when they have been listed.
    pub loading: Option<(mpsc::Receiver<Vec<plugins::App>>, Rc<os::System>)>,
    /// Lists them again on a thread of its own.
    pub reload: Option<Box<dyn Fn()>>,
}

impl Launcher {
    pub fn new(root: PathBuf, host: Rc<dyn Host>) -> Self {
        let mut me = Self { root, private: false, host, cfg: Config::read(&serde_json::Value::Null), query: String::new(), items: vec![], selected: 0, button: None, first: 0, waiting: None, used: Default::default(), icons: HashMap::new(), done: None, put: None, quit: false, loading: None, reload: None };
        me.read();
        me
    }

    fn mode(&self) -> Mode {
        match self.cfg.theme {
            1 => Mode::Light,
            2 => Mode::Dark,
            _ => Mode::System,
        }
    }

    /// Settings and history as they are now.
    fn read(&mut self) {
        let thumbnails = self.cfg.thumbnails;
        match Store::read(&Store { root: self.root.clone() }.module_path(KEY)) {
            Ok(doc) => {
                self.cfg = Config::with(&doc, community::found(&self.root));
                if let Some((_, system)) = &self.loading {
                    system.community.sync(&self.root, &doc, &self.cfg, Theme::load(self.mode()).dark);
                }
            }
            // Being written right now: the last settings stay.
            Err(e) => log_err("read the settings", Err(e)),
        }
        self.used = Store::read(&os::used_path(&self.root)).unwrap_or_default();
        if self.cfg.thumbnails != thumbnails {
            self.icons.clear();
        }
    }

    pub fn refresh(&mut self) {
        self.items = run_query(&self.query, &self.cfg, &*self.host, &self.used);
        (self.selected, self.button, self.first, self.waiting) = (0, None, 0, None);
    }

    /// Searches again without disturbing what the user chose.
    fn refresh_keeping(&mut self) {
        let chosen = self.items.get(self.selected).map(Item::record_key);
        self.refresh();
        if let Some(i) = self.items.iter().position(|i| Some(i.record_key()) == chosen) {
            self.selected = i;
            self.first = i.saturating_sub(self.cfg.max_results - 1);
        }
    }

    /// The Calculator's "=" takes effect once its result is there.
    fn replace(&mut self) {
        if let Some(text) = self.replacement() {
            self.set_query(text);
        }
    }

    /// What the plugins of the community asked for.
    fn community(&mut self, ui: &mut Ui) {
        let Some((_, system)) = &self.loading else { return };
        let system = system.clone();
        for wish in system.community.poll(&self.root) {
            match wish {
                Wish::Search => match self.waiting {
                    None => self.refresh_keeping(),
                    // The slow ones still wait for their time.
                    Some((_, true)) => {
                        let waiting = self.waiting;
                        system.hold(true);
                        self.refresh_keeping();
                        system.hold(false);
                        self.waiting = waiting;
                    }
                    Some(_) => {}
                },
                Wish::Query(text) => self.set_query(text),
                Wish::Hide => {
                    if self.cfg.clear_on_launch {
                        self.set_query(String::new());
                    }
                    self.hide(ui);
                }
                Wish::Notify(title, more) => {
                    if let Ok(host) = unsafe { FindWindowW(crate::sys::CLASS_HOST, None) } {
                        crate::sys::notify(host, &title, &more);
                    }
                }
            }
        }
    }

    /// "Input smoothing": the quick plugins first, the slow ones after a longer rest.
    fn due(&mut self, ui: &mut Ui) {
        let Some((at, slow)) = self.waiting else { return };
        if ui.now < at {
            ui.wake_at(at);
        } else if slow {
            self.refresh_keeping();
        } else {
            let host = self.host.clone();
            host.hold(true);
            self.refresh();
            host.hold(false);
            let next = ui.now + self.cfg.delay.map_or(0, |d| d.1) as f64;
            self.waiting = Some((next, true));
            ui.wake_at(next);
            self.replace();
        }
    }

    /// Shown again after having been hidden.
    fn shown(&mut self) {
        self.read();
        if self.cfg.clear_on_launch {
            self.query.clear();
        }
        self.put = None;
        if let Some((_, system)) = &self.loading {
            system.later.forget();
            system.far.forget();
            system.community.forget();
        }
        self.refresh();
        if let Some(reload) = &self.reload {
            reload();
        }
    }

    fn set_query(&mut self, text: String) {
        self.query = text.clone();
        self.put = Some(text);
        self.refresh();
    }

    /// (plugin, keyword) listed while nothing is typed.
    fn hints(&self) -> Vec<(usize, String)> {
        if !self.query.is_empty() || self.cfg.overview == 2 {
            return vec![];
        }
        let listed = |p: &PluginCfg| p.on && !p.keyword.trim().is_empty() && (self.cfg.overview == 0 || !p.global);
        self.cfg.plugins.iter().enumerate().filter(|p| listed(p.1)).map(|(i, p)| (i, p.keyword.clone())).collect()
    }

    fn visible_hints(&self) -> usize {
        ((self.cfg.max_results as f32 * ROW_H / HINT_H) as usize).max(3)
    }

    pub fn height(&self) -> f32 {
        let hints = self.hints().len();
        if hints > 0 {
            TOP + 1. + 30. + hints.min(self.visible_hints()) as f32 * HINT_H + 8.
        } else if self.items.is_empty() {
            TOP
        } else {
            TOP + 1. + 12. + self.items.len().min(self.cfg.max_results) as f32 * ROW_H + 8.
        }
    }

    fn hide(&mut self, ui: &mut Ui) {
        ui.after.push(Box::new(|| unsafe {
            let _ = ShowWindow(crate::sys::host(), SW_HIDE);
        }));
    }

    /// Runs a result's action, or one of its buttons.
    fn choose(&mut self, ui: &mut Ui, at: usize, action: Action) {
        let Some(item) = self.items.get(at).cloned() else { return };
        if let Action::Query(text) = &action {
            return self.set_query(text.clone());
        }
        if action == Action::None {
            return;
        }
        let now = crate::logic::format_iso(self.host.now().unix_ms / 1000);
        let keyword = &self.cfg.plugins[item.plugin].keyword;
        let search = self.query.trim().strip_prefix(keyword.as_str()).unwrap_or(&self.query).trim().to_string();
        let saved = Store::update(&os::used_path(&self.root), |doc| {
            record(doc, &item, &self.cfg, &search, &now);
            self.used = doc.clone();
        });
        log_err("save the history", saved);
        if let Action::Community { id, answer, at, button } = &action {
            // It says when it is done whether the window hides.
            if let Some((_, system)) = &self.loading {
                system.community.act(id, *answer, *at, *button);
            }
            self.done = Some(action);
            return;
        }
        let stays = matches!(action, Action::KeepOpen(_));
        if self.cfg.clear_on_launch && !stays {
            self.set_query(String::new());
        }
        self.done = Some(action.clone());
        if !stays {
            self.hide(ui);
        }
        let (root, private) = (self.root.clone(), self.private);
        ui.after.push(Box::new(move || os::perform(&action, &root, private)));
    }

    /// Moves the selection and shows its text in the box, without searching again.
    fn select(&mut self, to: usize) {
        self.selected = to;
        self.button = None;
        self.first = self.first.clamp((to + 1).saturating_sub(self.cfg.max_results), to);
        self.put = self.items.get(to).map(|i| i.text.clone());
    }

    fn keys(&mut self, ui: &mut Ui) {
        let Some(Ev::Key { vk, mods }) = ui.event.clone() else { return };
        let key = VIRTUAL_KEY(vk);
        // Enter must not run a result of what was typed before.
        if key == VK_RETURN && self.waiting.is_some() {
            self.refresh();
        }
        let (at_end, selection) = ui.caret_state().unwrap_or((true, false));
        let hints = self.hints();
        let n = if hints.is_empty() { self.items.len() } else { hints.len() };
        let menu = self.items.get(self.selected).filter(|_| hints.is_empty()).map_or(0, |i| i.menu.len());
        let next = |i: usize| if n == 0 { 0 } else { (i + 1) % n };
        let prev = |i: usize| if n == 0 { 0 } else { (i + n - 1) % n };
        match key {
            VK_ESCAPE => {
                if self.cfg.clear_on_launch {
                    self.set_query(String::new());
                }
                self.hide(ui);
            }
            VK_DOWN | VK_UP | VK_TAB | VK_NEXT | VK_PRIOR if !hints.is_empty() => {
                let back = key == VK_UP || key == VK_PRIOR || (key == VK_TAB && mods.shift);
                self.selected = if back { prev(self.selected) } else { next(self.selected) };
                let room = self.visible_hints();
                self.first = self.first.clamp((self.selected + 1).saturating_sub(room), self.selected);
            }
            VK_RETURN if !hints.is_empty() => {
                if let Some((_, keyword)) = hints.get(self.selected) {
                    self.set_query(keyword.clone());
                }
            }
            VK_DOWN if n > 0 => self.select(next(self.selected)),
            VK_UP if n > 0 => self.select(prev(self.selected)),
            VK_NEXT if n > 0 => self.select((self.selected + self.cfg.max_results).min(n - 1)),
            VK_PRIOR if n > 0 => self.select(self.selected.saturating_sub(self.cfg.max_results)),
            VK_TAB if n > 0 && !mods.shift => match self.button {
                None if self.cfg.tab_buttons && menu > 0 => self.button = Some(0),
                Some(b) if self.cfg.tab_buttons && b + 1 < menu => self.button = Some(b + 1),
                _ => self.select(next(self.selected)),
            },
            VK_TAB if n > 0 => match self.button {
                Some(0) => self.button = None,
                Some(b) => self.button = Some(b - 1),
                None => {
                    self.select(prev(self.selected));
                    self.button = self.items[self.selected].menu.len().checked_sub(1).filter(|_| self.cfg.tab_buttons);
                }
            },
            VK_RIGHT if at_end && !mods.ctrl && !mods.shift && menu > 0 => self.button = Some(self.button.map_or(0, |b| (b + 1).min(menu - 1))),
            VK_LEFT if self.button.is_some() => self.button = self.button.and_then(|b| b.checked_sub(1)),
            _ => {
                let Some(item) = self.items.get(self.selected).filter(|_| hints.is_empty()) else {
                    // Enter must not reach the box.
                    if key == VK_RETURN {
                        ui.take_key();
                    }
                    return;
                };
                let copying = key == VK_C && mods.ctrl && !mods.shift;
                let action = if copying && selection {
                    return;
                } else if let Some(m) = item.menu.iter().find(|m| m.key == (vk, mods.ctrl, mods.shift) && !mods.alt) {
                    m.action.clone()
                } else if key == VK_RETURN {
                    self.button.and_then(|b| item.menu.get(b)).map_or(&item.action, |m| &m.action).clone()
                } else if copying && matches!(item.action, Action::Copy(_)) {
                    item.action.clone()
                } else {
                    return;
                };
                self.choose(ui, self.selected, action);
            }
        }
        ui.take_key();
    }

    fn image(&mut self, icon: &Icon, dark: bool, size: i32) -> Option<Image> {
        image(&mut self.icons, self.loading.as_ref().map(|l| &*l.1), icon, dark, size, self.cfg.thumbnails)
    }

    fn draw_icon(&mut self, ui: &mut Ui, icon: &Icon, cx: f32, cy: f32) {
        if let Some(image) = self.image(icon, ui.th.dark, (24. * ui.scale).round() as i32) {
            // A thumbnail keeps the shape of its file.
            let (w, h) = (image.size.0 as f32, image.size.1 as f32);
            let k = 24. / w.max(h).max(1.);
            ui.image(rect(cx - w * k / 2., cy - h * k / 2., w * k, h * k), &image);
        }
    }

    /// The wheel moves the list of `len` rows of which `room` are seen.
    fn wheel(&mut self, ui: &mut Ui, len: usize, room: usize) {
        let most = len.saturating_sub(room);
        let spin = std::mem::take(&mut ui.spin);
        if spin != 0. {
            self.first = (self.first as isize - spin.signum() as isize).clamp(0, most as isize) as usize;
        }
        self.first = self.first.min(most);
    }

    fn results(&mut self, ui: &mut Ui) {
        if self.items.is_empty() {
            return;
        }
        let room = self.cfg.max_results;
        self.wheel(ui, self.items.len(), room);
        let title = Style { size: self.cfg.font, ..BODY };
        let w = ui.size.0;
        ui.fill(rect(0., TOP, w, 1.), 0., ui.th.line);
        let mut y = TOP + 13.;
        ui.follow = true;
        for i in self.first..(self.first + room).min(self.items.len()) {
            let item = self.items[i].clone();
            let r = rect(12., y, w - 24., ROW_H - 2.);
            let id = id_of(1, ("result", i));
            let st = ui.node(id, r, Role::ListItem(i == self.selected), &format!("{}, {}", item.title, item.sub), true, id_of(1, "results"));
            let over = r.has(ui.pointer());
            if i == self.selected {
                ui.fill(r, 4., ui.th.chosen);
                ui.fill(rect(r.x, r.cy() - 12., 3., 24.), 1.5, ui.th.accent);
            } else if over || st.hover {
                ui.fill(r, 4., ui.th.hover);
            }
            self.draw_icon(ui, &item.icon, r.x + 22., r.cy());
            let buttons = if i == self.selected || over { item.menu.len() } else { 0 };
            let text_w = r.w - 62. - buttons as f32 * 44.;
            let up = if item.sub.is_empty() { 0. } else { 9. };
            ui.say_bold(&item.title, &item.marks, title, r.x + 52., r.cy() - up, text_w, ui.th.ink);
            ui.say(&item.sub, CAPTION, r.x + 52., r.cy() + 11., text_w, ui.th.ink2);
            for (k, extra) in item.menu.iter().take(buttons).enumerate() {
                let b = rect(r.right() - 4. - (buttons - k) as f32 * 44., r.cy() - 21., 42., 42.);
                let bid = id_of(1, ("button", i, k));
                let st = ui.node(bid, b, Role::Button, &extra.title, true, 0);
                let marked = i == self.selected && self.button == Some(k);
                if st.hover || marked {
                    ui.fill(b, 4., ui.th.control_hover);
                }
                if marked {
                    ui.stroke(b, 4., ui.th.accent, 1.);
                }
                ui.icon(extra.glyph, 14., b.cx(), b.cy(), ui.th.ink);
                if st.hover {
                    ui.overlay(|ui| {
                        let tw = ui.measure(&extra.title, CAPTION) + 16.;
                        let tip = rect((b.cx() - tw / 2.).clamp(4., (w - tw - 4.).max(4.)), b.y - 22., tw, 22.);
                        ui.fill(tip, 4., ui.th.flyout);
                        ui.stroke(tip, 4., ui.th.flyout_line, 1.);
                        ui.say(&extra.title, CAPTION, tip.x + 8., tip.cy(), tw, ui.th.ink);
                    });
                }
                if ui.clicked(bid) {
                    let action = extra.action.clone();
                    return self.choose(ui, i, action);
                }
            }
            if ui.clicked(id) {
                self.selected = i;
                return self.choose(ui, i, item.action);
            }
            y += ROW_H;
        }
        let most = self.items.len().saturating_sub(room);
        if most > 0 {
            let track = room as f32 * ROW_H;
            let len = (track * room as f32 / self.items.len() as f32).max(24.);
            let y = TOP + 13. + (track - len) * self.first as f32 / most as f32;
            ui.fill(rect(w - 7., y, 3., len), 1.5, ui.th.strong_line.alpha(0.55));
        }
    }

    fn overview(&mut self, ui: &mut Ui, hints: &[(usize, String)]) {
        let w = ui.size.0;
        ui.fill(rect(0., TOP, w, 1.), 0., ui.th.line);
        ui.say(tr("Plugin keywords", "Palabras clave de los complementos"), Style { size: 12., weight: 600, ..BODY }, 22., TOP + 19., w - 44., ui.th.ink2);
        let room = self.visible_hints();
        self.wheel(ui, hints.len(), room);
        let mut y = TOP + 31.;
        for (i, (plugin, keyword)) in hints.iter().enumerate().skip(self.first).take(room) {
            let (name, about) = match self.cfg.other(*plugin) {
                Some(p) => (p.name.as_str(), p.name.as_str()),
                None => (text(PLUGINS[*plugin].name), text(PLUGINS[*plugin].about)),
            };
            let r = rect(12., y, w - 24., HINT_H - 2.);
            let id = id_of(1, ("hint", i));
            let st = ui.node(id, r, Role::ListItem(i == self.selected), &format!("{keyword}: {name}"), true, id_of(1, "hints"));
            if i == self.selected {
                ui.fill(r, 4., ui.th.chosen);
            } else if st.hover {
                ui.fill(r, 4., ui.th.hover);
            }
            let key = rect(r.x + 4., r.cy() - 16., 32., 32.);
            ui.fill(key, 4., ui.th.control);
            ui.stroke(key, 4., ui.th.card_line, 1.);
            ui.centered(keyword, STRONG, key, ui.th.ink);
            ui.say(about, BODY, r.x + 48., r.cy(), r.w - 56., ui.th.ink);
            if ui.clicked(id) {
                self.set_query(keyword.clone());
            }
            y += HINT_H;
        }
    }

    fn resize(&self, ui: &mut Ui) {
        let want = self.height();
        if (want - ui.size.1).abs() < 0.5 {
            return;
        }
        let (w, h) = ((ui.size.0 * ui.scale).round() as i32, (want * ui.scale).round() as i32);
        ui.after.push(Box::new(move || unsafe {
            let _ = SetWindowPos(crate::sys::host(), None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }));
    }

    /// The Calculator's "replace the query with the result on =".
    fn replacement(&self) -> Option<String> {
        let item = self.items.first().filter(|i| PLUGINS.get(i.plugin).is_some_and(|p| p.id == PluginId::Calculator))?;
        let p = &self.cfg.plugins[item.plugin];
        let asked = self.query.strip_prefix(&p.keyword).is_some_and(|s| s.trim().len() > 1 && s.ends_with('='));
        (asked && !p.keyword.is_empty() && p.flag(&PLUGINS[item.plugin], "ReplaceInput")).then(|| format!("{} {}", p.keyword, item.title))
    }
}

impl View for Launcher {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_mode(self.mode());
        let input = id_of(1, "search");
        self.keys(ui);
        if let Some(text) = self.put.take() {
            ui.set_text(input, &text);
        }
        if ui.focus != input {
            ui.set_focus(input, false);
        }
        let w = ui.size.0;
        let size = self.cfg.font;
        ui.icon('\u{E094}', 20., 36., TOP / 2., ui.th.ink2);
        let at = rect(50., TOP / 2. - 18., w - 66., 36.);
        // What the selected result would complete to, in grey behind what is typed.
        let typed = self.query.to_lowercase();
        // In a box that starts at the right, letters of the left end at its edge: there is no place after them.
        let room = !ui.rtl || has_rtl(&typed.encode_utf16().collect::<Vec<_>>());
        if let Some(item) = self.items.get(self.selected).filter(|_| room)
            && !typed.is_empty()
            && item.text.to_lowercase().starts_with(&typed)
        {
            let rest: String = item.text.chars().skip(self.query.chars().count()).collect();
            let style = Style { size, wrap: Wrap::No, ..BODY };
            let done = ui.text.layout(&self.query, style, 1e5).w;
            let room = at.w - 11. - done;
            if room > 0. {
                ui.clipped(at, |ui| {
                    let l = ui.text.layout(&rest, style, 1e5);
                    ui.put(&l, at.x + 11. + done, at.cy() - l.h / 2., ui.th.ink3);
                });
            }
        }
        let o = BoxOpts { placeholder: tr("Start typing…", "Empiece a escribir…"), bare: true, size: Some(size), ..Default::default() };
        ui.label = (tr("Search", "Buscar").into(), String::new());
        let typed = ui.text_box(input, at, &self.query, o);
        ui.label = Default::default();
        if let Typed::Changed(text) = typed {
            self.query = text;
            match self.cfg.delay {
                Some((quick, _)) => self.waiting = Some((ui.now + quick as f64, false)),
                None => {
                    self.refresh();
                    self.replace();
                }
            }
        }
        self.due(ui);
        let hints = self.hints();
        if hints.is_empty() {
            self.results(ui);
        } else {
            self.overview(ui, &hints);
        }
        if self.put.is_some() {
            ui.wake_at(ui.now);
        }
        self.resize(ui);
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Message(m) if m == SHOW => {
                self.shown();
                // The box starts over, with its whole text selected.
                ui.reset_text(id_of(1, "search"));
                let (position, width, height) = (self.cfg.position, ui.size.0, self.height());
                // Later, because a monitor with another scale makes Windows send messages that change `ui`.
                ui.after.push(Box::new(move || move_to_place(position, width, height)));
            }
            Notice::Message(m) if m == EXIT => {
                self.quit = true;
                ui.close = true;
            }
            // It only hides.
            Notice::Active(false) => ui.keep = true,
            Notice::Closing if !self.quit => {
                ui.keep = true;
                self.hide(ui);
            }
            Notice::Signal => {
                self.community(ui);
                let Some((receive, system)) = &self.loading else { return };
                let apps = receive.try_iter().last();
                // A slow plugin has answered, or the applications are listed.
                let answered = system.later.poll() | system.far.poll();
                if let Some(apps) = apps {
                    *system.apps.borrow_mut() = Rc::new(apps);
                } else if !answered {
                    return;
                }
                // What is still being typed is searched when it is due.
                if self.waiting.is_none_or(|w| w.1) {
                    self.refresh_keeping();
                }
            }
            _ => {}
        }
    }
}

/// Where the window goes: centered, with the box a quarter of the way down the screen chosen in the
/// settings. Returns (middle, top) in pixels and the screen's scaling.
fn place(position: i64) -> (i32, i32, f32) {
    unsafe {
        let at = crate::sys::cursor();
        let monitor = match position {
            1 => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
            2 => MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY),
            _ => MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST),
        };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = dx as f32 / 96.;
        let work = info.rcWork;
        ((work.left + work.right) / 2, work.top + (((work.bottom - work.top) as f32 - TOP * scale) / 4.) as i32, scale)
    }
}

fn move_to_place(position: i64, width: f32, height: f32) {
    let (middle, top, scale) = place(position);
    let (w, h) = ((width * scale) as i32, (height * scale) as i32);
    let (x, flags) = (middle - w / 2, SWP_NOZORDER | SWP_NOACTIVATE);
    unsafe {
        // Crossing to that monitor rescales the window, so the size, already in its pixels, goes after.
        let _ = SetWindowPos(crate::sys::host(), None, x, top, 0, 0, flags | SWP_NOSIZE);
        let _ = SetWindowPos(crate::sys::host(), None, x, top, w, h, flags);
    }
}

fn send(w: HWND, text: &str) {
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    let data = COPYDATASTRUCT { dwData: 0, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
    let _ = unsafe { SendMessageTimeoutW(w, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 500, None) };
}

fn running(private: bool) -> Option<HWND> {
    unsafe { FindWindowW(class(private), None) }.ok()
}

/// Shows the launcher, or hides it if it is in front. Starts its process the first time.
pub fn toggle(root: &std::path::Path, private: bool) {
    let found = running(private);
    unsafe {
        if let Some(w) = found {
            if IsWindowVisible(w).as_bool() && GetForegroundWindow() == w {
                let _ = ShowWindowAsync(w, SW_HIDE);
                return;
            }
            send(w, SHOW);
            // Input of our own lets us hand over the foreground.
            crate::sys::empty_input();
            let _ = ShowWindowAsync(w, SW_SHOW);
            let _ = SetForegroundWindow(w);
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        let mut command = std::process::Command::new(exe);
        command.arg(FLAG);
        if private {
            command.arg("--settings-dir").arg(root);
        }
        crate::sys::empty_input();
        match command.spawn() {
            Ok(child) => {
                let _ = AllowSetForegroundWindow(child.id());
            }
            Err(e) => log_err("start PowerToys Run", Err(e)),
        }
    }
}

/// Ends the launcher's process.
pub fn close(private: bool) {
    if let Some(w) = running(private) {
        send(w, EXIT);
    }
}

/// The launcher process.
pub fn run(root: PathBuf, private: bool, icon: HICON) -> Result<()> {
    if running(private).is_some() {
        toggle(&root, private);
        return Ok(());
    }
    let path = Store { root: root.clone() }.module_path(KEY);
    // A file that cannot be read is left alone.
    if let Ok(mut doc) = Store::read(&path)
        && (doc.is_null() || doc.is_object())
    {
        let before = doc.clone();
        if doc.is_null() {
            doc = serde_json::json!({});
        }
        complete(&mut doc);
        if doc != before {
            log_err("write the settings", Store::write(&path, &doc));
        }
    }
    let system = Rc::new(os::System::new(root.clone()));
    let mut view = Launcher::new(root, system.clone());
    view.private = private;
    let loaded = unsafe { CreateEventW(None, false, false, None) }?;
    let (sender, receiver) = mpsc::channel();
    let wake = loaded.0 as isize;
    let reload = move || {
        let (sender, path) = (sender.clone(), path.clone());
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let on_path = Store::read(&path).is_ok_and(|d| Config::read(&d).on_path());
            os::installed(on_path, |apps| {
                if sender.send(apps).is_ok() {
                    let _ = SetEvent(HANDLE(wake as *mut _));
                }
            });
            CoUninitialize();
        });
    };
    reload();
    view.reload = Some(Box::new(reload));
    for slow in [&system.later, &system.far] {
        slow.wake_with(|event| {
            let _ = unsafe { SetEvent(HANDLE(event as *mut _)) };
        }, wake);
    }
    system.community.wake_with(wake);
    view.loading = Some((receiver, system));
    // Now that there is who to wake, the plugins of the community start.
    view.read();
    let theme = Theme::load(view.mode());
    let height = view.height();
    let (middle, top, scale) = place(view.cfg.position);
    // The toolkit puts a panel below its anchor, with a gap of 12.
    let y = top - (12. * scale) as i32;
    let anchor = RECT { left: middle, top: y, right: middle, bottom: y };
    let options = window::Options { class: class(private), title: "PowerToys Run".into(), size: (WIDTH, height), min: (0., 0.), icon, flyout: Some(anchor), hidden: false, signal: Some(loaded), on_signal: |_| {} };
    window::run(options, theme, Box::new(view))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{run::tests::Fake, settings::Argb};

    const INPUT: (&str, usize) = ("search", 0);

    fn open(root: &std::path::Path, query: &str) -> Launcher {
        let mut me = Launcher::new(root.to_path_buf(), Rc::new(Fake));
        me.query = query.into();
        me.put = Some(query.into());
        me.refresh();
        me
    }

    /// Moved while the view is held, it would miss the scale of the monitor it goes to.
    #[test]
    fn it_moves_to_its_monitor_once_the_view_is_free() {
        let root = std::env::temp_dir().join(format!("toysrust-run-monitor-{}", std::process::id()));
        let (mut view, mut ui) = (open(&root, ""), Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap());
        view.notice(&mut ui, Notice::Message(SHOW.into()));
        assert_eq!(ui.after.len(), 1);
    }

    #[test]
    fn typing_is_searched_after_a_rest() {
        let root = std::env::temp_dir().join(format!("toysrust-run-delay-{}", std::process::id()));
        let mut view = open(&root, "");
        let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion, ui.now) = ((WIDTH, 400.), false, 1000.);
        view.cfg.delay = Some((50, 150));
        view.query = "= 6*7".into();
        view.waiting = Some((ui.now + 50., false));
        ui.pass(&mut view);
        assert!(view.items.is_empty());
        ui.now += 60.;
        ui.pass(&mut view);
        assert_eq!(view.items[0].title, "42");
        assert_eq!(view.waiting, Some((ui.now + 150., true)));
        ui.now += 160.;
        ui.pass(&mut view);
        assert_eq!(view.waiting, None);
        // Enter does not wait.
        view.query = "= 6*8".into();
        view.put = Some(view.query.clone());
        view.waiting = Some((ui.now + 50., false));
        ui.pass(&mut view);
        ui.key(&mut view, VK_RETURN.0, Mods::default());
        assert_eq!(view.done, Some(Action::Copy("48".into())));
        ui.after.clear();
        assert!(!has_thumbnail(r"C:\Windows") && !has_thumbnail(r"C:\Windows\notepad.exe") && has_thumbnail(r"C:\Windows\win.ini"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_keyboard_walks_results_and_buttons() {
        let root = std::env::temp_dir().join(format!("toysrust-run-window-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut view = open(&root, "");
        let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
        ui.size = (WIDTH, 400.);
        ui.motion = false;
        ui.pass(&mut view);
        assert_eq!(ui.focus, id_of(1, INPUT.0));
        assert!(!view.hints().is_empty() && view.items.is_empty());

        // Enter on a hint types its keyword.
        let first = view.hints()[0].1.clone();
        ui.key(&mut view, VK_RETURN.0, Mods::default());
        assert_eq!(view.query, first);

        view.set_query(". ".into());
        view.set_query(". code".into());
        ui.pass(&mut view);
        assert_eq!(view.items[0].title, "Visual Studio Code");
        ui.key(&mut view, VK_TAB.0, Mods::default());
        assert_eq!(view.button, Some(0));
        ui.key(&mut view, VK_LEFT.0, Mods::default());
        assert_eq!(view.button, None);

        view.set_query("note".into());
        ui.pass(&mut view);
        assert!(view.items.len() > 1);
        ui.key(&mut view, VK_DOWN.0, Mods::default());
        assert_eq!(view.selected, 1);
        ui.key(&mut view, VK_UP.0, Mods::default());
        assert_eq!(view.selected, 0);

        // Ctrl+C on the calculator copies; the pass only asks for it.
        view.set_query("= 6*7".into());
        ui.pass(&mut view);
        ui.key(&mut view, VK_RETURN.0, Mods::default());
        assert_eq!(view.done, Some(Action::Copy("42".into())));
        ui.after.clear();
        let used = Store::read(&os::used_path(&root)).unwrap();
        assert_eq!(used["Records"].as_object().map(|r| r.len()), Some(1));
        let _ = std::fs::remove_dir_all(root);
    }

    /// `cargo test capture_run -- --ignored`
    #[test]
    #[ignore]
    fn capture_run() {
        for (name, query) in [("run-empty", ""), ("run-note", "note"), ("run-code", ". code"), ("run-calc", "= 6*7"), ("run-folder", r"C:\Users\me\")] {
            let height = open(&std::env::temp_dir(), query).height();
            crate::settings_ui::tests::capture::shot(name, (WIDTH, height), true, move || {
                let mut view = open(&std::env::temp_dir(), query);
                // So that closing the picture ends the window instead of hiding it.
                view.quit = true;
                Box::new(view)
            });
        }
    }

    /// `cargo test --release film_ -- --ignored`: films for the README.
    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn film_run() {
        use crate::settings_ui::tests::capture::{Do, film};
        for (name, text) in [("run-calc", "= 6*7"), ("run-note", "note")] {
            film(name, (WIDTH, 360.), true, 3600, &[(900, Do::Type(text))], move || {
                let mut view = open(&std::env::temp_dir(), "");
                view.quit = true;
                Box::new(view)
            });
        }
    }
}
