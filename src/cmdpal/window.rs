//! The palette, a process of its own. It hides rather than closes, so it is there at once the next
//! time; the resident process shows it again.
use super::{ext, options, pages::{Art, Cmd, Ctx, Do, ENTER, Item, Page, Sys, cmd, matching, provider_of}, settings::{self, Config, Last}, *};
use crate::{
    app::{log_err, tr},
    material,
    peek::{kind, raster},
    run::{self, Action, Icon},
    settings::Store,
    sys,
    ui::{gfx::*, theme::{Mode, Theme}, widgets::*, window, *},
};
use serde_json::Value;
use std::{collections::HashMap, path::{Path, PathBuf}, rc::Rc, sync::mpsc};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::{Common::D2D_RECT_F, *}, DirectWrite::*, Gdi::*},
        System::{Com::*, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// The size it starts with, and the smallest it can be given.
pub const WIDTH: f32 = 800.;
pub const HEIGHT: f32 = 480.;
const MIN: (f32, f32) = (520., 300.);
const TOP: f32 = 56.;
const BAR: f32 = 40.;
const ROW_H: f32 = 44.;
/// Part of the width that the list keeps when the details pane is shown.
const LIST: f32 = 0.6;
pub(super) const SHOW: &str = "show";
const EXIT: &str = "exit";
/// Followed by the id of a command to run, for its own shortcut.
const COMMAND: &str = "command:";
/// Followed by where it is and the id of a page to open there, as `Beside` writes them.
const PAGE: &str = "page:";
/// What follows `COMMAND` or `PAGE`, for a palette that is only just starting.
const COMMAND_ENV: &str = "TOYSRUST_CMDPAL_COMMAND";

/// The size of the palette under a tile of the dock.
const DROP: (f32, f32) = (MIN.0, 420.);
/// On the palette's window: when it hid from beside the dock.
const HID: PCWSTR = w!("ToysRust.Hid");

/// A tile of the dock that opened the palette: the dock's side and the tile on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Beside(pub i64, pub RECT);

impl Beside {
    fn write(&self, id: &str) -> String {
        let r = self.1;
        format!("{},{},{},{},{};{id}", self.0, r.left, r.top, r.right, r.bottom)
    }
    /// The tile, and the id of what it opens.
    fn read(text: &str) -> Option<(Self, &str)> {
        let (at, id) = text.split_once(';')?;
        let n: Vec<i32> = at.split(',').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let [side, left, top, right, bottom] = n[..] else { return None };
        Some((Self(side as i64, RECT { left, top, right, bottom }), id))
    }
}

pub fn class(private: bool) -> PCWSTR {
    if private { w!("ToysRust.CmdPal-private") } else { w!("ToysRust.CmdPal") }
}

/// The list of the selected result's commands.
#[derive(Default)]
pub struct Menu {
    filter: String,
    selected: usize,
    /// Where it was asked for with the mouse; otherwise it opens over its button.
    at: Option<(f32, f32)>,
}

pub struct Palette {
    /// Where PowerToys keeps its settings.
    pub root: PathBuf,
    pub private: bool,
    /// Where Command Palette keeps its own.
    pub dir: PathBuf,
    pub sys: Rc<dyn Sys>,
    pub cfg: Config,
    state: Value,
    pub page: Page,
    /// Pages left behind: (page, query, selected).
    stack: Vec<(Page, String, usize)>,
    pub query: String,
    pub items: Vec<Item>,
    pub selected: usize,
    first: usize,
    pub menu: Option<Menu>,
    /// A question and what "yes" does.
    pub confirm: Option<(String, Do)>,
    /// Name and address of the bookmark being added.
    pub form: (String, String),
    put: Option<String>,
    /// The tile of the dock it is under, until it is shown in its place again.
    beside: Option<Beside>,
    /// It has been beside the dock: "where it was" is where it was before.
    astray: bool,
    icons: HashMap<(Icon, bool), Option<Image>>,
    /// What the last command asked; tests read it.
    pub done: Option<Do>,
    quit: bool,
    /// Gets the applications when they have been listed.
    loading: Option<(mpsc::Receiver<Vec<run::plugins::App>>, Rc<run::os::System>)>,
    reload: Option<Box<dyn Fn()>>,
    /// Forgets what is read once per showing.
    forget: Option<Box<dyn Fn()>>,
    pub extensions: Extensions,
    /// Its size when it is not collapsed.
    pub size: (f32, f32),
    /// Pictures of the clipboard history, by id and side.
    clips: HashMap<(String, u32), Option<Image>>,
}

/// What the palette knows of third-party extensions.
#[derive(Default)]
pub struct Extensions {
    pub requests: Option<mpsc::Sender<ext::Request>>,
    pub replies: Option<mpsc::Receiver<ext::Reply>>,
    /// Their top-level commands, as items.
    top: Vec<Item>,
    /// What they offer for the dock.
    bands: Vec<Item>,
    pages: HashMap<u32, ext::Page>,
    /// The command whose page is awaited.
    opening: Option<u32>,
    /// What an extension wants said.
    pub message: String,
    /// The disabled providers when they were loaded.
    loaded_without: Option<Vec<String>>,
}

impl Extensions {
    fn ask(&self, request: ext::Request) {
        if let Some(requests) = &self.requests {
            let _ = requests.send(request);
        }
    }

    /// At the start and each time it is shown, as one may have been installed meanwhile.
    pub(super) fn load(&mut self, disabled: &[String]) {
        if self.loaded_without.as_deref() == Some(disabled) {
            self.ask(ext::Request::Installed(disabled.to_vec()));
        } else if self.requests.is_some() {
            self.loaded_without = Some(disabled.to_vec());
            self.ask(ext::Request::Load(disabled.to_vec()));
        }
    }
}

/// Item providers are named by `&'static str`; each extension's name is kept once.
fn forever(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    names.iter().find(|n| **n == name).copied().unwrap_or_else(|| {
        let kept: &'static str = Box::leak(name.into());
        names.push(kept);
        kept
    })
}

/// The icon of a command of an extension: a glyph or a picture on disk.
pub(super) fn extension_art(e: &ext::Entry) -> Art {
    match e.icon.chars().next() {
        Some(_) if !e.font.is_empty() => Art::Font(e.icon.clone(), e.font.clone()),
        Some(glyph) if e.icon.chars().count() == 1 => Art::Glyph(glyph),
        _ if Path::new(&e.icon).is_absolute() && e.icon.to_lowercase().ends_with(".svg") => Art::Drawing(e.icon.clone()),
        _ if Path::new(&e.icon).is_absolute() && Path::new(&e.icon).is_file() => Art::Image(Icon::Shell(e.icon.clone())),
        _ => Art::Glyph('\u{ECAA}'),
    }
}

/// Draws the art that only extensions have, in a square of side `size`. The glyph of a font may stick out of it, but
/// not out of `within`.
pub(super) fn draw_extension_art(ui: &mut Ui, art: &Art, cx: f32, cy: f32, size: f32, within: Rect) {
    let at = rect(cx - size / 2., cy - size / 2., size, size);
    let square = D2D_RECT_F { left: at.x, top: at.y, right: at.right(), bottom: at.bottom() };
    let look = (format!("{art:?}"), [at.x, at.y, size].map(f32::to_bits));
    match art {
        Art::Font(glyph, font) => {
            let (factory, ink) = (ui.text.factory().clone(), ui.th.ink.d2d());
            let (glyph, font): (Vec<u16>, _) = (glyph.encode_utf16().collect(), HSTRING::from(font));
            let look = (look, ui.th.dark);
            ui.clipped(within, |ui| ui.custom_as(within, look, move |ctx| unsafe {
                let format = factory.CreateTextFormat(&font, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                let brush = ctx.CreateSolidColorBrush(&ink, None)?;
                ctx.DrawText(&glyph, &format, &square, &brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
                Ok(())
            }));
        }
        Art::Drawing(path) => {
            let path = path.clone();
            ui.custom_as(at, look, move |ctx| {
                let Ok(data) = std::fs::read(&path) else { return Ok(()) };
                let (w, h) = kind::decode_text(&data).and_then(|t| kind::svg_size(&t)).unwrap_or((size, size));
                let k = size / w.max(h);
                let (left, top) = (cx - w * k / 2., cy - h * k / 2.);
                unsafe { raster::draw_svg(ctx, &data, (w, h), D2D_RECT_F { left, top, right: left + w * k, bottom: top + h * k }) }.map(drop)
            });
        }
        _ => {}
    }
}

/// A command of an extension as a row.
fn extension_item(e: &ext::Entry, provider: &'static str, from: &str) -> Item {
    let sub = if e.sub.is_empty() { from } else { &e.sub };
    let name = if e.name.is_empty() { tr("Open", "Abrir") } else { &e.name };
    let mut item = Item::new(provider, e.title.clone(), sub, extension_art(e), cmd(name, '\u{E8A7}', ENTER, Do::Extension(e.handle)));
    item.id = e.id.clone();
    item.more = e.more.iter().map(|m| cmd(m.name.clone(), '\u{E768}', (0, false, false), Do::Extension(m.handle))).collect();
    item
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Palette {
    pub fn new(root: PathBuf, private: bool, sys: Rc<dyn Sys>) -> Self {
        let dir = settings::folder(&root, private);
        let mut me = Self {
            root, private, dir, sys, cfg: Config::default(), state: Value::Null, page: Page::Home, stack: vec![], query: String::new(), items: vec![], selected: 0, first: 0,
            menu: None, confirm: None, form: Default::default(), put: None, beside: None, astray: false, icons: HashMap::new(), done: None, quit: false, loading: None, reload: None, forget: None, extensions: Default::default(), size: (WIDTH, HEIGHT), clips: HashMap::new(),
        };
        me.read();
        me.refresh();
        me
    }

    /// For pictures: closing them ends the window instead of hiding it.
    #[cfg(test)]
    pub fn quit_on_close(&mut self) {
        self.quit = true;
    }

    /// Settings and history as they are now.
    fn read(&mut self) {
        match Store::read(&settings::path(&self.dir)) {
            Ok(doc) => {
                self.cfg = Config { options: options::load(&self.dir), ..Config::read(&doc) };
                self.size = self.cfg.last.map_or((WIDTH, HEIGHT), |l| l.size());
                self.size = (self.size.0.max(MIN.0), self.size.1.max(MIN.1));
            }
            // Being written right now: the last settings stay.
            Err(e) => log_err("read the settings", Err(e)),
        }
        self.state = Store::read(&settings::state_path(&self.dir)).unwrap_or_default();
    }

    fn mode(&self) -> Mode {
        [Mode::System, Mode::Light, Mode::Dark][self.cfg.theme.clamp(0, 2) as usize]
    }

    /// Rows that fit between the search box and the command bar.
    fn rows(&self) -> usize {
        ((self.size.1 - TOP - BAR - 10.) / ROW_H) as usize
    }

    fn ctx(&self) -> Ctx<'_> {
        Ctx { sys: &*self.sys, cfg: &self.cfg, state: &self.state, dir: &self.dir, root: self.root.clone(), extra: &self.extensions.top, bands: &self.extensions.bands }
    }

    pub fn refresh(&mut self) {
        self.items = match self.page {
            Page::Extension(handle) => self.extension_page(handle),
            page => self.ctx().items(page, &self.query, unix_now()),
        };
        (self.selected, self.first, self.menu) = (0, 0, None);
    }

    fn extension_page(&self, handle: u32) -> Vec<Item> {
        let Some(page) = self.extensions.pages.get(&handle) else { return vec![] };
        let provider = forever("extension");
        let mut items: Vec<Item> = page.items.iter().map(|e| extension_item(e, provider, "")).collect();
        for item in &mut items {
            // Their ids only mean something to the extension: nothing here can find them again.
            item.id.clear();
        }
        // A content page is one row, with its text beside it.
        if !page.text.is_empty() {
            let text: String = page.text.iter().map(|t| t.0.as_str()).collect();
            let mut item = Item::new(provider, page.title.clone(), "", Art::Glyph('\u{E8A5}'), cmd(tr("Copy", "Copiar"), '\u{E8C8}', ENTER, Do::Act(Action::Copy(text.clone()))));
            item.details = text;
            items.push(item);
        }
        if page.dynamic { items } else { matching(self.query.trim(), items) }
    }

    /// What the extensions' thread sends back.
    fn replies(&mut self, ui: &mut Ui) {
        let Some(replies) = &self.extensions.replies else { return };
        let replies: Vec<ext::Reply> = replies.try_iter().collect();
        for reply in replies {
            match reply {
                ext::Reply::Providers(providers) => {
                    let items = |of: fn(&ext::Provider) -> &Vec<ext::Entry>| providers.iter().flat_map(|p| {
                        let id = forever(&p.id);
                        of(p).iter().map(move |e| extension_item(e, id, &p.name))
                    }).collect();
                    (self.extensions.top, self.extensions.bands) = (items(|p| &p.commands), items(|p| &p.bands));
                    self.refresh_in_place();
                }
                ext::Reply::Page(page) => {
                    let handle = page.handle;
                    self.extensions.pages.insert(handle, page);
                    if self.page == Page::Extension(handle) {
                        self.refresh_in_place();
                    } else if self.extensions.opening == Some(handle) {
                        self.extensions.opening = None;
                        self.go(Page::Extension(handle));
                    }
                }
                ext::Reply::Done(outcome) => self.outcome(ui, outcome),
                ext::Reply::Status(message) => self.extensions.message = message,
                ext::Reply::Found(handle) => self.perform(ui, "", Do::Extension(handle)),
                // Only the dock asks for them.
                ext::Reply::Bands(_) => {}
            }
        }
    }

    pub fn outcome(&mut self, ui: &mut Ui, outcome: ext::Outcome) {
        use ext::Outcome;
        match outcome {
            Outcome::Dismiss => {
                self.home();
                self.hide(ui);
            }
            Outcome::GoHome => self.home(),
            Outcome::GoBack => self.back(),
            Outcome::Hide => self.hide(ui),
            Outcome::KeepOpen => {}
            Outcome::Toast(message, then) => {
                self.extensions.message = message;
                // Hiding would take the message with it.
                if !matches!(*then, Outcome::Dismiss | Outcome::Hide) {
                    self.outcome(ui, *then);
                }
            }
            Outcome::Confirm { question, handle } => self.confirm = Some((question, Do::Extension(handle))),
        }
    }

    /// Searches again without losing the selection.
    fn refresh_in_place(&mut self) {
        let chosen = self.items.get(self.selected).map(|i| (i.title.clone(), i.sub.clone()));
        self.refresh();
        if let Some(i) = self.items.iter().position(|i| Some((i.title.clone(), i.sub.clone())) == chosen) {
            self.selected = i;
            self.first = i.saturating_sub(self.rows() - 1);
        }
    }

    pub fn set_query(&mut self, text: &str) {
        self.query = text.into();
        self.put = Some(text.into());
        self.refresh();
    }

    pub fn go(&mut self, page: Page) {
        self.stack.push((self.page, std::mem::take(&mut self.query), self.selected));
        self.page = page;
        self.form = Default::default();
        self.set_query("");
    }

    fn back(&mut self) {
        self.extensions.opening = None;
        let (page, query, selected) = self.stack.pop().unwrap_or((Page::Home, String::new(), 0));
        self.page = page;
        self.set_query(&query);
        self.selected = selected.min(self.items.len().saturating_sub(1));
        self.first = self.selected.saturating_sub(self.rows() - 1);
    }

    fn home(&mut self) {
        self.extensions.opening = None;
        self.stack.clear();
        self.page = Page::Home;
        self.confirm = None;
        self.set_query("");
    }

    /// A command that can have a shortcut of its own.
    fn command_item(&self, id: &str) -> Option<Item> {
        self.ctx().top_level().into_iter().chain(self.ctx().items(Page::System, "", unix_now())).find(|i| i.id == id)
    }

    /// Where the next page opens: under a tile of the dock, or in its own place.
    fn put_beside(&mut self, tile: Option<Beside>) {
        self.beside = tile;
        if tile.is_some() {
            self.size = DROP;
            self.astray = true;
        }
    }

    /// Shown again after having been hidden.
    fn shown(&mut self) {
        self.beside = None;
        if let Some((_, system)) = &self.loading {
            system.far.forget();
            system.later.forget();
        }
        if let Some(forget) = &self.forget {
            forget();
        }
        self.clips.clear();
        self.read();
        if let Some(reload) = &self.reload {
            reload();
        }
        self.extensions.message.clear();
        self.extensions.load(&self.cfg.disabled);
        if self.cfg.keep_query {
            self.refresh_in_place();
            self.put = None;
        } else {
            self.home();
            self.put = None;
        }
    }

    fn hide(&mut self, ui: &mut Ui) {
        self.menu = None;
        self.confirm = None;
        let beside = self.beside.is_some();
        ui.after.push(Box::new(move || unsafe {
            if beside {
                let _ = SetPropW(sys::host(), HID, Some(HANDLE(windows::Win32::System::SystemInformation::GetTickCount() as usize as *mut _)));
            }
            let _ = ShowWindow(sys::host(), SW_HIDE);
        }));
    }

    fn save(&mut self, what: &str, path: PathBuf, change: impl FnOnce(&mut Value)) {
        log_err(what, Store::update(&path, change));
    }

    fn change_sums(&self, change: impl FnOnce(&mut Value)) {
        let path = options::sums_path(&self.dir);
        // One that cannot be read is left alone.
        log_err("save the calculator's history", Store::read(&path).and_then(|mut doc| {
            change(&mut doc);
            Store::write(&path, &doc)
        }));
    }

    fn remember(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        let now = unix_now();
        let path = settings::state_path(&self.dir);
        self.save("save the recent commands", path, |doc| settings::record(doc, id, now));
        self.state = Store::read(&settings::state_path(&self.dir)).unwrap_or_default();
    }

    /// Does what a command says. `id` is its command id, for the history.
    pub fn perform(&mut self, ui: &mut Ui, id: &str, does: Do) {
        self.menu = None;
        match does {
            Do::Act(Action::None) => {}
            Do::Act(Action::Query(text)) => self.set_query(&text),
            Do::Act(Action::Confirm(question, then)) => {
                self.remember(id);
                self.confirm = Some((question, Do::Act(*then)));
            }
            Do::Ask(question, then) => self.confirm = Some((question, *then)),
            Do::Extension(handle) => {
                self.remember(id);
                self.extensions.message.clear();
                self.extensions.opening = Some(handle);
                self.extensions.ask(ext::Request::Run(handle));
            }
            Do::Go(page) => {
                self.remember(id);
                self.go(page);
            }
            Do::Find(page, text) => {
                self.go(page);
                self.set_query(&text);
            }
            Do::Sum(query, result) => {
                let id = settings::new_id(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
                self.change_sums(|doc| options::add_sum(doc, &query, &result, unix_now(), id));
                self.perform(ui, "", Do::Act(Action::Copy(result)));
            }
            Do::ForgetSum(id) => {
                self.change_sums(|doc| options::forget_sum(doc, id.as_deref()));
                self.refresh();
            }
            Do::DeleteClip(id) => {
                self.sys.delete_clip(&id);
                self.refresh();
            }
            // Closing a window from the list, with the option to stay open.
            Do::Act(action @ Action::KeepOpen(_)) => {
                let (root, private) = (self.root.clone(), self.private);
                ui.after.push(Box::new(move || run::os::perform(&action, &root, private)));
            }
            Do::Pin(provider, command, on) => {
                let path = settings::path(&self.dir);
                self.save("save the pinned commands", path, |doc| settings::pin(doc, &provider, &command, on));
                self.read();
                self.refresh_in_place();
            }
            Do::PinDock(provider, command, on) => {
                let path = settings::path(&self.dir);
                self.save("save the dock", path, |doc| settings::pin_to_dock(doc, settings::Which::All, &provider, &command, on));
                super::settings_window::poke(&self.root);
                self.read();
                self.refresh_in_place();
            }
            Do::RemoveBookmark(bookmark) => {
                let path = settings::bookmarks_path(&self.dir);
                self.save("save the bookmarks", path, |doc| settings::remove_bookmark(doc, &bookmark));
                self.refresh();
            }
            Do::SaveBookmark => {
                let (name, target) = (self.form.0.trim().to_string(), self.form.1.trim().to_string());
                if target.is_empty() {
                    return;
                }
                let name = if name.is_empty() { target.clone() } else { name };
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
                let path = settings::bookmarks_path(&self.dir);
                self.save("save the bookmarks", path, |doc| settings::add_bookmark(doc, &name, &target, seed));
                self.back();
            }
            does => {
                self.remember(id);
                self.done = Some(does.clone());
                self.hide(ui);
                let (root, private) = (self.root.clone(), self.private);
                ui.after.push(Box::new(move || outside(&does, &root, private)));
            }
        }
    }

    fn run_selected(&mut self, ui: &mut Ui, which: usize) {
        let Some(item) = self.items.get(self.selected) else { return };
        let Some(command) = std::iter::once(&item.primary).chain(&item.more).nth(which) else { return };
        let (id, does) = (item.id.clone(), command.does.clone());
        self.perform(ui, &id, does);
    }

    /// Commands of the selected result that the menu's filter lets through: (position, command).
    fn menu_commands(&self) -> Vec<(usize, Cmd)> {
        let (Some(menu), Some(item)) = (&self.menu, self.items.get(self.selected)) else { return vec![] };
        let filter = menu.filter.to_lowercase();
        std::iter::once(&item.primary).chain(&item.more).cloned().enumerate().filter(|c| c.1.name.to_lowercase().contains(&filter)).collect()
    }

    fn keys(&mut self, ui: &mut Ui) {
        let Some(Ev::Key { vk, mods }) = ui.event.clone() else { return };
        let key = VIRTUAL_KEY(vk);
        if let Some((_, does)) = &self.confirm {
            let does = does.clone();
            match key {
                VK_ESCAPE => self.confirm = None,
                VK_RETURN => {
                    self.confirm = None;
                    self.perform(ui, "", does);
                }
                _ => {}
            }
            return ui.take_key();
        }
        if self.menu.is_some() {
            let commands = self.menu_commands();
            let at = self.menu.as_ref().map_or(0, |m| m.selected);
            match key {
                VK_ESCAPE => self.menu = None,
                VK_K if mods.ctrl => self.menu = None,
                VK_DOWN | VK_UP if !commands.is_empty() => {
                    let step = if key == VK_DOWN { 1 } else { commands.len() - 1 };
                    if let Some(m) = &mut self.menu {
                        m.selected = (at + step) % commands.len();
                    }
                }
                VK_RETURN => {
                    if let Some((i, _)) = commands.get(at) {
                        self.run_selected(ui, *i);
                    }
                }
                // The rest is typed into the menu's filter, unless it is a command's shortcut.
                _ => {
                    let Some((i, _)) = commands.iter().find(|c| c.1.key == (vk, mods.ctrl, mods.shift) && c.1.key != ENTER && !mods.alt) else { return };
                    self.run_selected(ui, *i);
                }
            }
            return ui.take_key();
        }
        let n = self.items.len();
        let rows = self.rows();
        let (_, selection) = ui.caret_state().unwrap_or((true, false));
        let form = self.page == Page::AddBookmark;
        match key {
            VK_ESCAPE => match self.cfg.escape {
                // Under the dock there is only the page that was opened.
                0 | 1 if self.beside.is_some() && self.stack.len() < 2 && (self.query.is_empty() || self.cfg.escape == 1) => self.hide(ui),
                0 if !self.query.is_empty() => self.set_query(""),
                0 | 1 if self.page != Page::Home => self.back(),
                2 => {
                    self.home();
                    self.hide(ui);
                }
                _ => self.hide(ui),
            },
            VK_LEFT if mods.alt && self.page != Page::Home => self.back(),
            VK_HOME if mods.alt => self.home(),
            VK_OEM_COMMA if mods.ctrl => self.perform(ui, "", Do::Settings),
            VK_BACK if self.query.is_empty() && !form && self.cfg.backspace_goes_back && self.page != Page::Home => self.back(),
            VK_RETURN if form => self.perform(ui, "", Do::SaveBookmark),
            _ if form => return,
            // One of the rows in view, by its number.
            VK_1 | VK_2 | VK_3 | VK_4 | VK_5 | VK_6 | VK_7 | VK_8 | VK_9 if mods.alt && !mods.ctrl && !mods.shift => {
                let at = (vk - VK_1.0) as usize;
                if at < rows && self.first + at < n {
                    self.selected = self.first + at;
                    if !self.cfg.number_selects {
                        self.run_selected(ui, 0);
                    }
                }
            }
            VK_K if mods.ctrl && n > 0 => self.menu = Some(Menu::default()),
            VK_DOWN if n > 0 => self.selected = (self.selected + 1) % n,
            VK_UP if n > 0 => self.selected = (self.selected + n - 1) % n,
            VK_NEXT if n > 0 => self.selected = (self.selected + rows).min(n - 1),
            VK_PRIOR if n > 0 => self.selected = self.selected.saturating_sub(rows),
            VK_RETURN if mods.ctrl && !mods.shift && self.items.get(self.selected).is_some_and(|i| !i.more.iter().any(|c| c.key == (13, true, false)) && secondary(i).is_some()) => self.run_selected(ui, 1),
            _ => {
                let copying = key == VK_C && mods.ctrl && !mods.shift && selection;
                let found = self.items.get(self.selected).and_then(|item| std::iter::once(&item.primary).chain(&item.more).position(|c| c.key == (vk, mods.ctrl, mods.shift) && !mods.alt));
                match found {
                    Some(i) if !copying => self.run_selected(ui, i),
                    // Enter must not reach the box.
                    _ if key == VK_RETURN => {}
                    _ => return,
                }
            }
        }
        if matches!(key, VK_DOWN | VK_UP | VK_NEXT | VK_PRIOR) {
            self.first = self.first.clamp((self.selected + 1).saturating_sub(rows), self.selected);
        }
        ui.take_key();
    }

    /// What was typed: an alias runs its command.
    fn typed(&mut self, ui: &mut Ui, text: String) {
        self.query = text;
        if self.page == Page::Home
            && let Some((_, command)) = self.cfg.aliases.iter().find(|a| a.0 == self.query)
            && let Some(item) = self.ctx().top_level().into_iter().find(|i| i.id == *command)
        {
            self.query.clear();
            self.put = Some(String::new());
            return self.perform(ui, &item.id, item.primary.does);
        }
        if let Page::Extension(handle) = self.page
            && self.extensions.pages.get(&handle).is_some_and(|p| p.dynamic)
        {
            return self.extensions.ask(ext::Request::Search(handle, self.query.clone()));
        }
        self.refresh();
    }

    fn draw_art(&mut self, ui: &mut Ui, art: &Art, cx: f32, cy: f32, size: f32) {
        match art {
            Art::Glyph(g) => ui.icon(*g, size * 0.8, cx, cy, ui.th.ink),
            Art::Clip(id) => {
                let side = (size * ui.scale).round() as u32;
                let sys = self.sys.clone();
                if let Some(image) = self.clips.entry((id.clone(), side)).or_insert_with(|| sys.clip_picture(id, side)) {
                    let (w, h) = (image.size.0 as f32 / ui.scale, image.size.1 as f32 / ui.scale);
                    ui.image(rect(cx - w / 2., cy - h / 2., w, h), image);
                }
            }
            Art::Image(icon) => {
                let px = (size * ui.scale).round() as i32;
                let dark = ui.th.dark;
                let image = run::window::image(&mut self.icons, self.loading.as_ref().map(|l| &*l.1), icon, dark, px, false);
                if let Some(image) = image {
                    ui.image(rect(cx - size / 2., cy - size / 2., size, size), &image);
                }
            }
            Art::Font(..) | Art::Drawing(_) => draw_extension_art(ui, art, cx, cy, size, rect(cx - size / 2., cy - size / 2., size, size)),
        }
    }

    pub fn height(&self) -> f32 {
        if self.beside.is_none() && self.cfg.compact && self.page == Page::Home && self.query.is_empty() && self.confirm.is_none() { TOP } else { self.size.1 }
    }

    fn list(&mut self, ui: &mut Ui, width: f32) {
        let rows = self.rows();
        let view = rect(0., TOP + 1., width, self.size.1 - TOP - BAR - 2.);
        if self.items.is_empty() {
            let what = tr("No results found", "No hay resultados");
            ui.centered(what, BODY, rect(view.x, view.y, view.w, 80.), ui.th.ink2);
            return;
        }
        let most = self.items.len().saturating_sub(rows);
        let spin = std::mem::take(&mut ui.spin);
        if spin != 0. {
            self.first = (self.first as isize - spin.signum() as isize).clamp(0, most as isize) as usize;
        }
        self.first = self.first.min(most);
        let mut y = view.y + 4.;
        ui.follow = true;
        for i in self.first..(self.first + rows).min(self.items.len()) {
            let item = self.items[i].clone();
            let r = rect(8., y, width - 16., ROW_H - 4.);
            let id = id_of(1, ("result", i));
            let st = ui.node(id, r, Role::ListItem(i == self.selected), &format!("{}, {}", item.title, item.sub), true, id_of(1, "results"));
            if i == self.selected {
                ui.fill(r, 4., ui.th.chosen);
                ui.fill(rect(r.x, r.cy() - 8., 3., 16.), 1.5, ui.th.accent);
            } else if st.hover {
                ui.fill(r, 4., ui.th.hover);
            }
            self.draw_art(ui, &item.art, r.x + 22., r.cy(), 20.);
            let mut right = r.right() - 8.;
            if ui.alt && i - self.first < 9 {
                let tag = rect(right - 20., r.cy() - 10., 20., 20.);
                ui.fill(tag, 4., ui.th.accent);
                ui.centered(&(i - self.first + 1).to_string(), CAPTION, tag, ui.th.on_accent);
                right = tag.x - 8.;
            }
            if let Some(alias) = self.cfg.alias_of(&item.id).map(str::trim_end).filter(|_| !item.id.is_empty()) {
                let w = ui.measure(alias, CAPTION) + 16.;
                let tag = rect(right - w, r.cy() - 10., w, 20.);
                ui.fill(tag, 4., ui.th.control);
                ui.centered(alias, CAPTION, tag, ui.th.ink2);
                right = tag.x - 8.;
            }
            let x = r.x + 44.;
            let title_w = ui.measure(&item.title, BODY).min(right - x);
            ui.say(&item.title, BODY, x, r.cy(), title_w + 1., ui.th.ink);
            let left = right - x - title_w - 12.;
            if left > 40. {
                ui.say(&item.sub, CAPTION, x + title_w + 12., r.cy(), left, ui.th.ink2);
            }
            // A second click opens it, unless one is enough.
            let double = matches!(ui.event, Some(Ev::Press { id: p, clicks, .. }) if p == id && clicks > 1);
            let clicked = ui.clicked(id);
            if ui.right_clicked(id) {
                self.selected = i;
                self.menu = Some(Menu { at: Some(ui.pointer()), ..Default::default() });
                ui.wake_at(ui.now);
                return;
            }
            if clicked {
                self.selected = i;
                if self.menu.take().is_some() {
                    return ui.wake_at(ui.now);
                }
            }
            if double || (clicked && self.cfg.single_click) {
                self.selected = i;
                return self.run_selected(ui, 0);
            }
            y += ROW_H;
        }
        if most > 0 {
            let track = rows as f32 * ROW_H;
            let len = (track * rows as f32 / self.items.len() as f32).max(24.);
            let y = view.y + 4. + (track - len) * self.first as f32 / most as f32;
            ui.fill(rect(width - 6., y, 3., len), 1.5, ui.th.strong_line.alpha(0.55));
        }
    }

    fn details(&mut self, ui: &mut Ui, item: &Item) {
        let list = self.size.0 * LIST;
        let pane = rect(list, TOP + 1., self.size.0 - list, self.size.1 - TOP - BAR - 2.);
        ui.fill(rect(pane.x, pane.y, 1., pane.h), 0., ui.th.line);
        let w = pane.w - 32.;
        if let Art::Clip(_) = item.art {
            let side = w.min(pane.h - 56.);
            self.draw_art(ui, &item.art, pane.x + pane.w / 2., pane.y + 16. + side / 2., side);
            ui.say(&item.details, CAPTION, pane.x + 16., pane.bottom() - 20., w, ui.th.ink2);
            return;
        }
        self.draw_art(ui, &item.art, pane.x + 40., pane.y + 40., 48.);
        ui.clipped(pane, |ui| {
            let mut y = pane.y + 80.;
            let title: String = item.title.chars().take(120).collect();
            y += ui.paragraph(&title, Style { size: 16., weight: 600, ..BODY }, pane.x + 16., y, w, ui.th.ink) + 8.;
            let page = if let Page::Extension(handle) = self.page { self.extensions.pages.get(&handle) } else { None };
            let Some(pieces) = page.map(|p| &p.text).filter(|t| !t.is_empty()) else {
                ui.paragraph(&item.details, CAPTION, pane.x + 16., y, w, ui.th.ink2);
                return;
            };
            for (text, as_it_comes) in pieces {
                y += if *as_it_comes {
                    // Made smaller rather than broken, as a drawing would be lost.
                    let needed = ui.measure(text, Style { size: 12., ..MONO });
                    let style = Style { size: (12. * w / needed.max(1.)).clamp(6., 12.), ..MONO };
                    ui.lines(text, style, pane.x + 16., y, ui.th.ink2)
                } else {
                    ui.paragraph(text, CAPTION, pane.x + 16., y, w, ui.th.ink2)
                };
            }
        });
    }

    /// A command of the bar: its name and its keys. Returns whether it was clicked.
    fn bar_button(&self, ui: &mut Ui, right: &mut f32, id: Id, name: &str, keys: &[&str]) -> bool {
        let y = self.size.1 - BAR / 2.;
        let name_w = ui.measure(name, CAPTION).min(160.);
        let widths: Vec<f32> = keys.iter().map(|k| ui.measure(k, CAPTION).max(12.) + 10.).collect();
        let total = name_w + widths.iter().map(|w| w + 4.).sum::<f32>() + 16.;
        let r = rect(*right - total, y - 15., total, 30.);
        let st = ui.node(id, r, Role::Button, name, true, 0);
        if st.hover {
            ui.fill(r, 4., ui.th.hover);
        }
        ui.say(name, CAPTION, r.x + 6., y, name_w + 1., ui.th.ink);
        let mut x = r.x + 6. + name_w + 8.;
        for (key, w) in keys.iter().zip(widths) {
            let cap = rect(x, y - 10., w, 20.);
            ui.fill(cap, 4., ui.th.control);
            ui.stroke(cap, 4., ui.th.card_line, 1.);
            ui.centered(key, CAPTION, cap, ui.th.ink2);
            x += w + 4.;
        }
        *right = r.x - 4.;
        ui.clicked(id)
    }

    fn command_bar(&mut self, ui: &mut Ui) {
        let (width, top) = (self.size.0, self.size.1 - BAR);
        ui.fill(rect(0., top, width, BAR), 0., ui.th.card);
        ui.fill(rect(0., top, width, 1.), 0., ui.th.line);
        let y = top + BAR / 2.;
        let title = match self.page {
            Page::Extension(handle) => self.extensions.pages.get(&handle).map(|p| p.title.clone()),
            _ => None,
        };
        if !self.extensions.message.is_empty() {
            let message = self.extensions.message.clone();
            ui.say(&message, CAPTION, 16., y, 380., ui.th.ink);
            ui.node(id_of(1, "message"), rect(16., y - 12., 380., 24.), Role::Alert, &message, false, 0);
        } else if let Some(title) = title {
            ui.say(&title, CAPTION, 16., y, 380., ui.th.ink2);
        } else if let Some(p) = provider_of(self.page) {
            ui.icon(p.glyph, 14., 20., y, ui.th.ink2);
            ui.say(run::text(p.title), CAPTION, 36., y, 300., ui.th.ink2);
        } else {
            let r = rect(8., y - 15., 36. + ui.measure(tr("Settings", "Ajustes"), CAPTION), 30.);
            let id = id_of(1, "settings");
            let st = ui.node(id, r, Role::Button, tr("Settings", "Ajustes"), true, 0);
            if st.hover {
                ui.fill(r, 4., ui.th.hover);
            }
            ui.icon('\u{E713}', 14., r.x + 14., y, ui.th.ink);
            ui.say(tr("Settings", "Ajustes"), CAPTION, r.x + 28., y, r.w, ui.th.ink);
            if ui.clicked(id) {
                return self.perform(ui, "", Do::Settings);
            }
        }
        let mut right = width - 8.;
        if self.page == Page::AddBookmark {
            if self.bar_button(ui, &mut right, id_of(1, "save"), tr("Save", "Guardar"), &["\u{21B5}"]) {
                self.perform(ui, "", Do::SaveBookmark);
            }
            return;
        }
        let Some(item) = self.items.get(self.selected) else { return };
        let (primary, secondary) = (item.primary.name.clone(), secondary(item).map(|c| c.name.clone()));
        let more = item.more.len() > secondary.is_some() as usize;
        if more && self.bar_button(ui, &mut right, id_of(1, "more"), tr("More", "Más"), &["Ctrl", "K"]) {
            self.menu = if self.menu.is_some() { None } else { Some(Menu::default()) };
        }
        if let Some(name) = secondary
            && self.bar_button(ui, &mut right, id_of(1, "secondary"), &name, &["Ctrl", "\u{21B5}"])
        {
            return self.run_selected(ui, 1);
        }
        if self.bar_button(ui, &mut right, id_of(1, "primary"), &primary, &["\u{21B5}"]) {
            self.run_selected(ui, 0);
        }
    }

    fn context_menu(&mut self, ui: &mut Ui) {
        let commands = self.menu_commands();
        let w = 320.;
        let h = commands.len() as f32 * 32. + 48.;
        let (width, height) = self.size;
        let (x, y) = self.menu.as_ref().and_then(|m| m.at).unwrap_or((width, height));
        let r = rect(x.min(width - w - 8.).max(4.), y.min(height - BAR - 4. - h).max(4.), w, h.min(height - BAR - 8.));
        ui.fill(r, 8., ui.th.flyout);
        ui.stroke(r, 8., ui.th.flyout_line, 1.);
        let selected = self.menu.as_ref().map_or(0, |m| m.selected);
        for (n, (i, command)) in commands.iter().enumerate() {
            let row = rect(r.x + 4., r.y + 4. + n as f32 * 32., r.w - 8., 30.);
            let id = id_of(1, ("command", n));
            let st = ui.node(id, row, Role::ListItem(n == selected), &command.name, true, id_of(1, "commands"));
            if n == selected || st.hover {
                ui.fill(row, 4., ui.th.hover);
            }
            ui.icon(command.glyph, 14., row.x + 16., row.cy(), ui.th.ink);
            let keys = keys_text(command.key);
            let kw = if keys.is_empty() { 0. } else { ui.measure(&keys, CAPTION) };
            ui.say(&command.name, BODY, row.x + 34., row.cy(), row.w - 50. - kw, ui.th.ink);
            ui.say(&keys, CAPTION, row.right() - 8. - kw, row.cy(), kw + 1., ui.th.ink2);
            if ui.clicked(id) {
                return self.run_selected(ui, *i);
            }
        }
        let filter = id_of(1, "filter");
        if ui.focus != filter {
            ui.set_focus(filter, false);
        }
        let at = rect(r.x + 6., r.bottom() - 40., r.w - 12., 34.);
        let value = self.menu.as_ref().map_or(String::new(), |m| m.filter.clone());
        ui.label = (tr("Filter commands", "Filtrar comandos").into(), String::new());
        let typed = ui.text_box(filter, at, &value, BoxOpts { placeholder: tr("Search commands…", "Buscar comandos…"), ..Default::default() });
        ui.label = Default::default();
        if let (Typed::Changed(text), Some(menu)) = (typed, &mut self.menu) {
            (menu.filter, menu.selected) = (text, 0);
            ui.wake_at(ui.now);
        }
    }

    fn question(&mut self, ui: &mut Ui) {
        let Some((question, does)) = self.confirm.clone() else { return };
        let (width, height) = self.size;
        ui.fill(rect(0., 0., width, height), 0., ui.th.scrim);
        ui.node(id_of(1, "behind"), rect(0., 0., width, height), Role::Barrier, "", true, 0);
        let card = rect(width / 2. - 180., height / 2. - 70., 360., 140.);
        ui.fill(card, 8., ui.th.flyout);
        ui.stroke(card, 8., ui.th.flyout_line, 1.);
        ui.paragraph(&question, Style { size: 16., weight: 600, ..BODY }, card.x + 20., card.y + 20., card.w - 40., ui.th.ink);
        let half = (card.w - 48.) / 2.;
        if ui.button(id_of(1, "yes"), rect(card.x + 20., card.bottom() - 52., half, 32.), tr("Yes", "Sí"), None, Kind::Accent, true) {
            self.confirm = None;
            return self.perform(ui, "", does);
        }
        if ui.button(id_of(1, "no"), rect(card.x + 28. + half, card.bottom() - 52., half, 32.), tr("Cancel", "Cancelar"), None, Kind::Standard, true) {
            self.confirm = None;
        }
    }

    fn form(&mut self, ui: &mut Ui) {
        let w = self.size.0 - 48.;
        let fields = [("name", tr("Name", "Nombre")), ("target", tr("Address or command", "Dirección o comando"))];
        for (n, (key, label)) in fields.iter().enumerate() {
            let y = TOP + 16. + n as f32 * 64.;
            ui.say(label, CAPTION, 24., y + 8., w, ui.th.ink2);
            let id = id_of(1, *key);
            let value = if n == 0 { self.form.0.clone() } else { self.form.1.clone() };
            if n == 0 && !matches!(ui.focus, f if f == id_of(1, "name") || f == id_of(1, "target")) {
                ui.set_focus(id, false);
            }
            ui.label = (label.to_string(), String::new());
            let typed = ui.text_box(id, rect(24., y + 20., w, 32.), &value, BoxOpts::default());
            ui.label = Default::default();
            if let Typed::Changed(text) | Typed::Done(text) = typed {
                if n == 0 { self.form.0 = text } else { self.form.1 = text }
            }
        }
    }

    fn resize(&self, ui: &mut Ui) {
        let want = (self.size.0, self.height());
        // Half a pixel is lost when it is rounded.
        if (want.0 - ui.size.0).abs() < 1. && (want.1 - ui.size.1).abs() < 1. {
            return;
        }
        let (w, h) = ((want.0 * ui.scale).round() as i32, (want.1 * ui.scale).round() as i32);
        ui.after.push(Box::new(move || unsafe {
            let _ = SetWindowPos(sys::host(), None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }));
    }
}

/// The command of Ctrl+Enter: the first one, but pinning is only offered in the menu.
fn secondary(item: &Item) -> Option<&Cmd> {
    item.more.first().filter(|c| !matches!(c.does, Do::Pin(..) | Do::PinDock(..)))
}

fn keys_text(key: (u16, bool, bool)) -> String {
    let (vk, ctrl, shift) = key;
    let name = match vk {
        0 => return String::new(),
        13 => "\u{21B5}".to_string(),
        0x20 => tr("Space", "Espacio").to_string(),
        0x2E => tr("Del", "Supr").to_string(),
        0x73 => "F4".into(),
        v => char::from(v as u8).to_string(),
    };
    format!("{}{}{name}", if ctrl { "Ctrl+" } else { "" }, if shift { tr("Shift+", "Mayús+") } else { "" })
}

/// Commands that leave the palette: it is hidden by now.
pub(super) fn outside(does: &Do, root: &Path, private: bool) {
    match does {
        Do::Act(action) => run::os::perform(action, root, private),
        Do::Paste(text) => {
            sys::set_clipboard(text);
            paste();
        }
        Do::Clip(id, pasted) => {
            // Not what was there before, if the entry is gone.
            if super::os::use_clip(root, id) && *pasted {
                paste();
            }
        }
        Do::Settings => spawn(&[SETTINGS_FLAG], root, private),
        Do::Own(args) => spawn(&args.iter().map(String::as_str).collect::<Vec<_>>(), root, private),
        Do::Signal(name) => {
            let name = sys::wide(&format!("Local\\{name}{}", if private { "-private" } else { "" }));
            unsafe {
                if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) {
                    log_err("signal the utility", SetEvent(event));
                    let _ = CloseHandle(event);
                }
            }
        }
        _ => {}
    }
}

/// Ctrl+V into the window that had the focus.
fn paste() {
    let _ = std::thread::spawn(crate::modules::advanced_paste::paste_back).join();
}

pub(super) fn spawn(args: &[&str], root: &Path, private: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut command = std::process::Command::new(exe);
    // First: everything after `--peek` belongs to it.
    if private {
        command.arg("--settings-dir").arg(root);
    }
    command.args(args);
    match command.spawn() {
        Ok(child) => {
            let _ = unsafe { AllowSetForegroundWindow(child.id()) };
        }
        Err(e) => log_err("start ToysRust", Err(e)),
    }
}

impl View for Palette {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_mode(self.mode());
        ui.material = own_material(self.cfg.backdrop);
        ui.strips = Some((TOP, BAR));
        if ui.sizing {
            self.size.0 = ui.size.0.max(MIN.0);
            if self.height() > TOP {
                self.size.1 = ui.size.1.max(MIN.1);
            }
        }
        let width = self.size.0;
        let input = id_of(1, "search");
        self.keys(ui);
        if let Some(text) = self.put.take() {
            ui.set_text(input, &text);
        }
        let form = self.page == Page::AddBookmark;
        if ui.focus != input && !form && self.menu.is_none() && self.confirm.is_none() {
            ui.set_focus(input, false);
        }
        let mut x = 16.;
        if self.page != Page::Home {
            if ui.button(id_of(1, "back"), rect(8., TOP / 2. - 16., 36., 32.), "", Some('\u{E72B}'), Kind::Subtle, true) {
                self.back();
            }
            x = 50.;
        }
        let own = match self.page {
            Page::Extension(handle) => self.extensions.pages.get(&handle).map(|p| p.placeholder.clone()),
            _ => None,
        };
        let hint = provider_of(self.page).map_or(tr("Search for apps, files and commands…", "Buscar aplicaciones, archivos y comandos…"), |p| run::text(p.placeholder));
        let hint = own.as_deref().filter(|p| !p.is_empty()).unwrap_or(hint);
        if form {
            ui.say(tr("Add bookmark", "Añadir marcador"), STRONG, x + 8., TOP / 2., width - x, ui.th.ink);
            self.form(ui);
        } else {
            let at = rect(x, TOP / 2. - 18., width - x - 16., 36.);
            let o = BoxOpts { placeholder: hint, bare: true, size: Some(18.), ..Default::default() };
            ui.label = (tr("Search", "Buscar").into(), String::new());
            let typed = ui.text_box(input, at, &self.query, o);
            ui.label = Default::default();
            if let Typed::Changed(text) = typed
                && self.menu.is_none()
                && self.confirm.is_none()
            {
                self.typed(ui, text);
            }
        }
        if self.height() > TOP {
            ui.fill(rect(0., TOP, width, 1.), 0., ui.th.line);
            if !form {
                let detailed = self.items.get(self.selected).filter(|i| !i.details.is_empty()).cloned();
                self.list(ui, if detailed.is_some() { width * LIST } else { width });
                if let Some(item) = detailed {
                    self.details(ui, &item);
                }
            }
            self.command_bar(ui);
            if self.menu.is_some() {
                self.context_menu(ui);
            }
            self.question(ui);
        }
        if self.put.is_some() {
            ui.wake_at(ui.now);
        }
        if !ui.sizing {
            self.resize(ui);
        }
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Message(m) if m == SHOW => {
                self.shown();
                // The box starts over, with its whole text selected.
                if self.cfg.highlight_search {
                    ui.reset_text(id_of(1, "search"));
                } else {
                    self.put = Some(self.query.clone());
                }
                self.move_to_place(ui);
            }
            Notice::Message(m) if m == EXIT => {
                self.quit = true;
                ui.close = true;
            }
            Notice::Message(m) if m.starts_with(COMMAND) || m.starts_with(PAGE) => {
                let (tile, id) = match m.strip_prefix(PAGE).map(Beside::read) {
                    Some(Some((tile, id))) => (Some(tile), id),
                    Some(None) => return,
                    None => (None, &m[COMMAND.len()..]),
                };
                self.read();
                self.put_beside(tile);
                self.home();
                if let Some(item) = self.command_item(id) {
                    self.move_to_place(ui);
                    self.perform(ui, &item.id, item.primary.does);
                } else {
                    self.move_to_place(ui);
                    self.extensions.ask(ext::Request::Find(id.into()));
                }
            }
            // Under the dock it has no place of its own to remember.
            Notice::Placed if self.beside.is_none() => {
                let last = self.left_at();
                let path = settings::path(&self.dir);
                self.save("save the position", path, |doc| last.0.write(doc, last.1));
                self.cfg.last = Some(last.0);
            }
            // It only hides.
            Notice::Active(false) => {
                ui.keep = true;
                self.hide(ui);
            }
            Notice::Closing if !self.quit => {
                ui.keep = true;
                self.hide(ui);
            }
            Notice::Signal => {
                self.replies(ui);
                let Some((receive, system)) = &self.loading else { return };
                let apps = receive.try_iter().last();
                // A network folder has answered, or the applications are listed.
                let answered = system.far.poll() | system.later.poll();
                let listed = apps.is_some();
                if let Some(apps) = apps {
                    *system.apps.borrow_mut() = Rc::new(apps);
                }
                if answered || listed {
                    self.refresh_in_place();
                }
            }
            _ => {}
        }
    }
}

/// The material of a place in `BACKDROP_NAMES`; none is the one chosen for all of ToysRust.
pub(super) fn own_material(backdrop: i64) -> Option<material::Kind> {
    [None, Some(material::Kind::Mica), Some(material::Kind::MicaAlt)][backdrop.clamp(0, 2) as usize]
}

fn work_area(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info.rcWork
}

/// Position of something of size `w` from `at`, kept inside a screen's edges.
fn inside(at: i32, w: i32, from: i32, to: i32) -> i32 {
    at.min(to - w).max(from)
}

impl Palette {
    /// Where it goes: (left, top, width, height) in pixels. In the last position, or centered on the
    /// screen chosen in the settings.
    fn place(&self) -> (i32, i32, i32, i32) {
        if let Some(Beside(side, tile)) = self.beside {
            let monitor = unsafe { MonitorFromRect(&tile, MONITOR_DEFAULTTONEAREST) };
            let (mut dx, mut dy) = (96, 96);
            let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            let (w, h) = ((self.size.0 * dx as f32 / 96.) as i32, (self.size.1 * dx as f32 / 96.) as i32);
            let (x, y) = super::dock::beside(tile, (w, h), work_area(monitor), side);
            return (x, y, w, h);
        }
        let last = self.cfg.last.filter(|_| matches!(self.cfg.summon_on, 3 | 4));
        unsafe {
            let monitor = match (last, self.cfg.summon_on) {
                (Some(l), _) => MonitorFromRect(&RECT { left: l.x, top: l.y, right: l.x + l.w, bottom: l.y + l.h }, MONITOR_DEFAULTTONEAREST),
                (_, 1) => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
                (_, 2) => MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY),
                _ => MonitorFromPoint(sys::cursor(), MONITOR_DEFAULTTONEAREST),
            };
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let scale = dx as f32 / 96.;
            let work = work_area(monitor);
            let (w, whole) = ((self.size.0 * scale) as i32, (self.size.1 * scale) as i32);
            // A collapsed palette sits where the box of the whole one would.
            let (x, y) = last.map_or(((work.left + work.right - w) / 2, (work.top + work.bottom - whole) / 2), |l| (l.x, l.y));
            (inside(x, w, work.left, work.right), inside(y, whole, work.top, work.bottom), w, (self.height() * scale) as i32)
        }
    }

    fn move_to_place(&mut self, ui: &mut Ui) {
        // In place, it stays where it was left.
        if self.cfg.summon_on == 3 && !self.astray {
            return;
        }
        self.astray = self.beside.is_some();
        let (x, y, w, h) = self.place();
        // Later, because a monitor with another scale makes Windows send messages that change `ui`.
        ui.after.push(Box::new(move || unsafe {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            // Crossing to that monitor rescales the window, so the size, already in its pixels, goes after.
            let _ = SetWindowPos(sys::host(), None, x, y, 0, 0, flags | SWP_NOSIZE);
            let _ = SetWindowPos(sys::host(), None, x, y, w, h, flags);
        }));
    }

    /// Where the user has just left it, and the size of the screen it is on.
    fn left_at(&self) -> (Last, (i32, i32)) {
        let mut r = RECT::default();
        let (dpi, work) = unsafe {
            let _ = GetWindowRect(sys::host(), &mut r);
            (GetDpiForWindow(sys::host()).max(96) as i32, work_area(MonitorFromWindow(sys::host(), MONITOR_DEFAULTTONEAREST)))
        };
        let scale = dpi as f32 / 96.;
        let last = Last { x: r.left, y: r.top, w: (self.size.0 * scale).round() as i32, h: (self.size.1 * scale).round() as i32, dpi };
        (last, (work.right - work.left, work.bottom - work.top))
    }
}

pub(super) fn send(w: HWND, text: &str) {
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    let data = COPYDATASTRUCT { dwData: 0, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
    let _ = unsafe { SendMessageTimeoutW(w, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 500, None) };
}

fn running(private: bool) -> Option<HWND> {
    unsafe { FindWindowW(class(private), None) }.ok()
}

/// Whether the palette is being seen.
pub(super) fn visible(private: bool) -> bool {
    running(private).is_some_and(|w| unsafe { IsWindowVisible(w) }.as_bool())
}

/// Shows the palette, or hides it if it is in front. Starts its process the first time.
pub fn toggle(root: &Path, private: bool) {
    let Some(w) = running(private) else {
        sys::empty_input();
        return spawn(&[FLAG], root, private);
    };
    unsafe {
        if IsWindowVisible(w).as_bool() && GetForegroundWindow() == w {
            let _ = ShowWindowAsync(w, SW_HIDE);
            return;
        }
        send(w, SHOW);
        reveal(w);
    }
}

fn reveal(w: HWND) {
    unsafe {
        // Input of our own lets us hand over the foreground.
        sys::empty_input();
        let _ = ShowWindowAsync(w, SW_SHOW);
        let _ = SetForegroundWindow(w);
    }
}

/// Opens the page of a command under a tile of the dock, or closes it if that is what the click has just done.
pub(super) fn page(root: &Path, private: bool, id: &str, tile: Beside) {
    let text = format!("{PAGE}{}", tile.write(id));
    let Some(w) = running(private) else { return start_with(root, private, &text) };
    // The click took the focus from it, so it is already hidden.
    let hid = unsafe { RemovePropW(w, HID) }.map_or(0, |h| h.0 as usize as u32);
    if hid != 0 && unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(hid) < 400 {
        return;
    }
    // First it goes there, so that it is not seen moving.
    send(w, &text);
    reveal(w);
}

/// Inherited by the process about to be started.
fn start_with(root: &Path, private: bool, text: &str) {
    unsafe { std::env::set_var(COMMAND_ENV, text) };
    toggle(root, private);
    unsafe { std::env::remove_var(COMMAND_ENV) };
}

/// Runs a top-level command, for a command's own shortcut.
pub fn command(root: &Path, private: bool, id: &str) {
    match running(private) {
        Some(w) => {
            reveal(w);
            send(w, &format!("{COMMAND}{id}"));
        }
        None => start_with(root, private, id),
    }
}

/// Ends the palette's process.
pub fn close(private: bool) {
    if let Some(w) = running(private) {
        send(w, EXIT);
    }
}

/// Windows reads the description of the extensions' interfaces from beside the program, to pass
/// their calls between processes.
pub(super) fn write_metadata() {
    let bytes = include_bytes!("../../assets/cmdpal/Microsoft.CommandPalette.Extensions.winmd");
    let Some(file) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("Microsoft.CommandPalette.Extensions.winmd"))) else { return };
    if std::fs::metadata(&file).is_ok_and(|m| m.len() == bytes.len() as u64) {
        return;
    }
    log_err("write the extensions' metadata", std::fs::write(file, bytes));
}

/// Lists the installed applications on a thread of its own, and then signals `done`.
pub(super) fn list_apps(dir: PathBuf, sender: mpsc::Sender<Vec<run::plugins::App>>, done: HANDLE) {
    let done = done.0 as usize;
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        run::os::installed(run::Config::read(&options::load(&dir)).on_path(), |apps| {
            if sender.send(apps).is_ok() {
                let _ = SetEvent(HANDLE(done as *mut _));
            }
        });
        CoUninitialize();
    });
}

/// The palette process.
pub fn run(root: PathBuf, private: bool, icon: HICON) -> Result<()> {
    if running(private).is_some() {
        toggle(&root, private);
        return Ok(());
    }
    let system = Rc::new(run::os::System::new(root.clone()));
    let host = Rc::new(super::os::Windows::new(system.clone()));
    let mut view = Palette::new(root, private, host.clone());
    view.forget = Some(Box::new(move || host.forget()));
    let loaded = unsafe { CreateEventW(None, false, false, None) }?;
    // Not with private settings: the extensions are the user's own programs.
    if !private {
        let (replies, inbox) = mpsc::channel();
        write_metadata();
        view.extensions.requests = Some(ext::start(ext::Outbox { replies, wake: loaded.0 as usize }));
        view.extensions.replies = Some(inbox);
        view.extensions.load(&view.cfg.disabled);
    }
    let (sender, receiver) = mpsc::channel();
    let wake = loaded.0 as isize;
    let dir = view.dir.clone();
    let reload = move || list_apps(dir.clone(), sender.clone(), loaded);
    reload();
    view.reload = Some(Box::new(reload));
    for slow in [&system.far, &system.later] {
        slow.wake_with(|event| {
            let _ = unsafe { SetEvent(HANDLE(event as *mut _)) };
        }, wake);
    }
    view.loading = Some((receiver, system));
    if let Ok(mut id) = std::env::var(COMMAND_ENV) {
        if let Some((tile, page)) = id.strip_prefix(PAGE).and_then(Beside::read) {
            view.put_beside(Some(tile));
            id = page.into();
        }
        // Only its page is opened: nothing runs before the window is there to ask.
        match view.command_item(&id) {
            Some(Item { primary: Cmd { does: Do::Go(page), .. }, .. }) => view.go(page),
            Some(item) => view.set_query(&item.title),
            // The extensions are still starting: theirs is opened once they have.
            None => view.extensions.ask(ext::Request::Find(id)),
        }
    }
    let theme = Theme::load(view.mode());
    let (width, height) = (view.size.0, view.height());
    let (x, y, w, _) = view.place();
    // The toolkit puts a panel below its anchor, with a gap of 12.
    let y = y - (12. * w as f32 / width) as i32;
    let anchor = RECT { left: x + w / 2, top: y, right: x + w / 2, bottom: y };
    let options = window::Options { class: class(private), title: "Command Palette".into(), size: (width, height), min: (0., 0.), icon, flyout: Some(anchor), hidden: false, signal: Some(loaded), on_signal: |_| {} };
    window::run(options, theme, Box::new(view))
}
