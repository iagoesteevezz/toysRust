//! The built-in extensions: the commands of the home page and what each page lists. The system is
//! asked through `Sys`, so tests can fake it. Where PowerToys Run already does the job, its plugin
//! answers.
use super::{options, settings::{self, Config}};
use crate::{
    app::tr,
    lang::res,
    run::{self, Action, Icon, PluginId, Text, matcher, plugins, timedate::moment},
    settings::Store,
    ui::gfx::Image,
};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What Run's plugins ask, plus what only Command Palette needs.
pub trait Sys: plugins::Host {
    /// Windows' clipboard history, newest first.
    fn clipboard(&self) -> Vec<Clip>;
    /// A copied picture, made to fit in a square of this many pixels.
    fn clip_picture(&self, id: &str, side: u32) -> Option<Image>;
    fn delete_clip(&self, id: &str);
    /// Saved Remote Desktop servers.
    fn rdp_servers(&self) -> Vec<String>;
}

/// Something copied. Without text it is a picture.
#[derive(Clone, Default)]
pub struct Clip {
    pub id: String,
    pub text: String,
    /// Milliseconds since 1970.
    pub time: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Apps,
    Calculator,
    Run,
    Windows,
    Web,
    WindowsSettings,
    Registry,
    TimeDate,
    Services,
    System,
    Files,
    Clipboard,
    Bookmarks,
    AddBookmark,
    Terminal,
    RemoteDesktop,
    PowerToys,
    /// A page of a third-party extension, by its number.
    Extension(u32),
}

/// What a command does.
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    Act(Action),
    Go(Page),
    /// Opens a page with something typed.
    Find(Page, String),
    /// Copies and pastes into the window that had the focus.
    Paste(String),
    /// Copies an entry of the clipboard history whole, and maybe pastes it.
    Clip(String, bool),
    DeleteClip(String),
    /// Copies the result of a sum, which goes to the history: (what was typed, result).
    Sum(String, String),
    /// Forgets a sum of the history, or all of them.
    ForgetSum(Option<String>),
    Settings,
    /// Sets one of PowerToys' named events.
    Signal(&'static str),
    /// Runs `toysrust` with these arguments.
    Own(Vec<String>),
    Pin(String, String, bool),
    PinDock(String, String, bool),
    RemoveBookmark(String),
    /// Asks before doing it.
    Ask(String, Box<Do>),
    SaveBookmark,
    /// Runs or opens a command of a third-party extension.
    Extension(u32),
}

#[derive(Clone, Debug)]
pub struct Cmd {
    pub name: String,
    pub glyph: char,
    /// (virtual key, ctrl, shift)
    pub key: (u16, bool, bool),
    pub does: Do,
}

pub fn cmd(name: impl Into<String>, glyph: char, key: (u16, bool, bool), does: Do) -> Cmd {
    Cmd { name: name.into(), glyph, key, does }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Art {
    /// One of PowerToys' pictures or a Windows icon.
    Image(Icon),
    Glyph(char),
    /// A picture of the clipboard history.
    Clip(String),
    /// A glyph of a font that an extension brings: (glyph, font).
    Font(String, String),
    /// An SVG drawing on disk.
    Drawing(String),
}

#[derive(Clone, Debug)]
pub struct Item {
    /// Command id, for aliases, pins, hotkeys and history. Empty for passing results.
    pub id: String,
    pub provider: &'static str,
    pub title: String,
    pub sub: String,
    pub art: Art,
    pub primary: Cmd,
    /// The first one is the secondary command.
    pub more: Vec<Cmd>,
    /// Markdown-free text of the details pane.
    pub details: String,
    pub score: i32,
}

impl Item {
    pub fn new(provider: &'static str, title: impl Into<String>, sub: impl Into<String>, art: Art, primary: Cmd) -> Self {
        Self { id: String::new(), provider, title: title.into(), sub: sub.into(), art, primary, more: vec![], details: String::new(), score: 0 }
    }
}

pub struct Provider {
    pub id: &'static str,
    pub name: Text,
    pub glyph: char,
    /// Its page and that page's command id.
    pub page: Page,
    pub command: &'static str,
    /// The top-level command.
    pub title: Text,
    pub placeholder: Text,
}

macro_rules! provider {
    ($id:literal, $name:expr, $glyph:literal, $page:ident, $command:literal, $title:expr, $hint:expr) => {
        Provider { id: $id, name: $name, glyph: $glyph, page: Page::$page, command: $command, title: $title, placeholder: $hint }
    };
}

/// In the order of the home page, with Command Palette's ids.
pub const PROVIDERS: &[Provider] = &[
    provider!("AllApps", ("Installed apps", "Aplicaciones instaladas"), '\u{ECAA}', Apps, "com.microsoft.cmdpal.apps", ("Search installed apps", "Buscar aplicaciones instaladas"), ("Search apps…", "Buscar aplicaciones…")),
    provider!("com.microsoft.cmdpal.builtin.run", ("Run commands", "Ejecutar comandos"), '\u{E756}', Run, "com.microsoft.cmdpal.run", ("Run commands", "Ejecutar comandos"), ("Type a command…", "Escriba una orden…")),
    provider!("com.microsoft.cmdpal.builtin.calculator", ("Calculator", "Calculadora"), '\u{E8EF}', Calculator, "com.microsoft.cmdpal.calculator", ("Calculator", "Calculadora"), ("Type an equation…", "Escriba una operación…")),
    provider!("Files", ("Files", "Archivos"), '\u{E8B7}', Files, "com.microsoft.indexer.fileSearch", ("Search files", "Buscar archivos"), ("Type a name, or a path such as C:\\…", "Escriba un nombre o una ruta, como C:\\…")),
    provider!("Bookmarks", ("Bookmarks", "Marcadores"), '\u{E728}', Bookmarks, "com.microsoft.cmdpal.bookmarks", ("Bookmarks", "Marcadores"), ("Search bookmarks…", "Buscar marcadores…")),
    provider!("WindowWalker", ("Window Walker", "Ventanas abiertas"), '\u{E7C4}', Windows, "com.microsoft.cmdpal.windowwalker", ("Switch between open windows", "Cambiar entre ventanas abiertas"), ("Search windows…", "Buscar ventanas…")),
    provider!("com.microsoft.cmdpal.builtin.websearch", ("Web search", "Búsqueda web"), '\u{E774}', Web, "com.microsoft.cmdpal.websearch", ("Search the web", "Buscar en la web"), ("Search the web…", "Buscar en la web…")),
    provider!("Windows.ClipboardHistory", ("Clipboard history", "Historial del portapapeles"), '\u{F0E3}', Clipboard, "com.microsoft.cmdpal.clipboardHistory", ("Search clipboard history", "Buscar en el historial del portapapeles"), ("Search clipboard history…", "Buscar en el historial…")),
    provider!("WindowsTerminalProfiles", ("Windows Terminal", "Terminal de Windows"), '\u{E756}', Terminal, "com.microsoft.cmdpal.windowsTerminal", ("Open Windows Terminal profiles", "Abrir perfiles de Terminal de Windows"), ("Search profiles…", "Buscar perfiles…")),
    provider!("com.microsoft.cmdpal.builtin.windowssettings", ("Windows Settings", "Configuración de Windows"), '\u{E713}', WindowsSettings, "com.microsoft.cmdpal.windowsSettings", ("Search Windows settings", "Buscar en la configuración de Windows"), ("Search settings…", "Buscar configuración…")),
    provider!("Windows.Registry", ("Registry", "Registro"), '\u{F259}', Registry, "com.microsoft.cmdpal.registry", ("Search the Windows registry", "Buscar en el registro de Windows"), ("HKLM\\…", "HKLM\\…")),
    provider!("Windows.Services", ("Windows services", "Servicios de Windows"), '\u{E9F5}', Services, "com.microsoft.cmdpal.windowsServices", ("Search Windows services", "Buscar servicios de Windows"), ("Search services…", "Buscar servicios…")),
    provider!("com.microsoft.cmdpal.builtin.datetime", ("Time and date", "Fecha y hora"), '\u{EC92}', TimeDate, "com.microsoft.cmdpal.timedate", ("Time and date", "Fecha y hora"), ("Time, date, time stamps…", "Hora, fecha, marcas de tiempo…")),
    provider!("com.microsoft.cmdpal.builtin.system", ("System commands", "Comandos del sistema"), '\u{E7E8}', System, "com.microsoft.cmdpal.system", ("Windows system commands", "Comandos del sistema de Windows"), ("Search commands…", "Buscar comandos…")),
    provider!("com.microsoft.cmdpal.builtin.remotedesktop", ("Remote Desktop", "Escritorio remoto"), '\u{E8AF}', RemoteDesktop, "com.microsoft.cmdpal.remotedesktop", ("Remote Desktop", "Escritorio remoto"), ("Server name…", "Nombre del servidor…")),
    provider!("com.microsoft.cmdpal.powertoys", ("PowerToys", "PowerToys"), '\u{E74C}', PowerToys, "com.microsoft.cmdpal.powertoys", ("PowerToys", "PowerToys"), ("Search PowerToys…", "Buscar en PowerToys…")),
];

pub fn provider_of(page: Page) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.page == if page == Page::AddBookmark { Page::Bookmarks } else { page })
}

fn text(t: Text) -> &'static str {
    tr(t.0, t.1)
}

pub const ENTER: (u16, bool, bool) = (13, false, false);
const CTRL_ENTER: (u16, bool, bool) = (13, true, false);
const NO_KEY: (u16, bool, bool) = (0, false, false);
const CTRL_DELETE: (u16, bool, bool) = (0x2E, true, false);
const CALCULATOR: &str = "com.microsoft.cmdpal.builtin.calculator";

/// The name of the primary command, from what it does.
fn verb(a: &Action) -> (&'static str, char) {
    match a {
        Action::Copy(_) => (tr("Copy", "Copiar"), '\u{E8C8}'),
        Action::Switch(_) => (tr("Switch to", "Cambiar a"), '\u{E8A7}'),
        Action::Query(_) => (tr("Select", "Seleccionar"), '\u{E72A}'),
        Action::Command(..) | Action::Power(_) | Action::Confirm(..) => (tr("Run", "Ejecutar"), '\u{E768}'),
        _ => (tr("Open", "Abrir"), '\u{E8A7}'),
    }
}

/// A result of one of Run's plugins.
fn from_run(provider: &'static str, r: run::Item) -> Item {
    let (name, glyph) = verb(&r.action);
    let mut item = Item::new(provider, r.title, r.sub, Art::Image(r.icon), cmd(name, glyph, ENTER, Do::Act(r.action)));
    // Run's titles end with the shortcut; here the menu shows it on its own.
    item.more = r.menu.into_iter().map(|e| cmd(e.title.split(" (").next().unwrap_or(&e.title), e.glyph, e.key, Do::Act(e.action))).collect();
    item.score = r.score;
    item
}

/// The question before deleting something, named by its first letters.
fn sure(name: &str, then: Do) -> Do {
    Do::Ask(format!("{}\n{}", tr("Are you sure you want to delete this entry?", "¿Seguro que quieres eliminar esta entrada?"), name.chars().take(40).collect::<String>()), Box::new(then))
}

/// Whether what is typed is a place rather than the name of a file.
fn is_path(q: &str) -> bool {
    q.contains('\\') || q.starts_with(['~', '%']) || q.as_bytes().get(1) == Some(&b':')
}

/// Keeps what matches `search` in title or subtitle, best first.
pub fn matching(search: &str, mut items: Vec<Item>) -> Vec<Item> {
    if search.is_empty() {
        return items;
    }
    for i in &mut items {
        i.score = matcher::score(search, &i.title).max(matcher::score(search, &i.sub) / 2);
    }
    items.retain(|i| i.score > 0);
    items.sort_by_key(|i| std::cmp::Reverse(i.score));
    items
}

/// The things a page needs to know besides the query.
pub struct Ctx<'a> {
    pub sys: &'a dyn Sys,
    pub cfg: &'a Config,
    pub state: &'a Value,
    pub dir: &'a Path,
    /// Where PowerToys keeps its settings.
    pub root: PathBuf,
    /// The top-level commands of third-party extensions.
    pub extra: &'a [Item],
    /// What those extensions offer for the dock.
    pub bands: &'a [Item],
}

impl Ctx<'_> {
    /// What one of Run's plugins gives for `search`; `keyed` as if its keyword had been typed.
    fn plugin(&self, id: PluginId, provider: &'static str, search: &str, keyed: bool) -> Vec<Item> {
        let cfg = run::Config::read(&self.cfg.options);
        let Some(i) = run::PLUGINS.iter().position(|p| p.id == id) else { return vec![] };
        let keyword = if keyed { cfg.plugins[i].keyword.clone() } else { String::new() };
        let q = run::Query { raw: format!("{keyword}{search}"), keyword, search: search.into() };
        plugins::query(&run::PLUGINS[i], &cfg.plugins[i], &q, self.sys).into_iter().map(|r| from_run(provider, r)).collect()
    }

    /// A program and its arguments: what is in quotes, else the longest start that exists, else up to the first space.
    fn split_command<'t>(&self, text: &'t str) -> Option<(&'t str, &'t str)> {
        if let Some((file, args)) = text.strip_prefix('"').and_then(|t| t.split_once('"')) {
            return Some((file, args.trim_start()));
        }
        let ends = text.rmatch_indices(' ').map(|(i, _)| (&text[..i], text[i..].trim_start()));
        ends.filter(|_| !text.contains("://")).find(|(file, _)| self.sys.kind(file).is_some()).or_else(|| text.split_once(' '))
    }

    fn bookmarks(&self) -> Vec<Item> {
        let doc = Store::read(&settings::bookmarks_path(self.dir)).unwrap_or_default();
        settings::bookmarks(&doc)
            .into_iter()
            .map(|b| {
                let open = match self.split_command(&b.target) {
                    // A command with arguments, unless the whole text is a path or an address.
                    Some((file, args)) if self.sys.kind(&b.target).is_none() && !file.contains("://") && !file.ends_with('\\') => Action::run(file, args, run::Verb::Open),
                    _ => Action::open(b.target.clone()),
                };
                let glyph = if b.target.contains("://") { '\u{E774}' } else { '\u{E728}' };
                let mut item = Item::new("Bookmarks", b.name, b.target.clone(), Art::Glyph(glyph), cmd(tr("Open", "Abrir"), '\u{E8A7}', ENTER, Do::Act(open)));
                item.id = b.id.clone();
                let delete = sure(&item.title, Do::RemoveBookmark(b.id));
                item.more = vec![
                    cmd(tr("Copy address", "Copiar la dirección"), '\u{E8C8}', CTRL_ENTER, Do::Act(Action::Copy(b.target))),
                    cmd(tr("Delete bookmark", "Eliminar el marcador"), '\u{E74D}', CTRL_DELETE, delete),
                ];
                item
            })
            .collect()
    }

    fn apps(&self, search: &str) -> Vec<Item> {
        let apps = self.sys.apps();
        let found = if search.is_empty() {
            let mut all: Vec<run::Item> = plugins::programs("", "", &apps);
            // An empty search matches nothing there: all of them, by name.
            if all.is_empty() {
                all = apps.iter().flat_map(|a| plugins::programs(&a.name, "", std::slice::from_ref(a))).collect();
            }
            all.sort_by_key(|i| i.title.to_lowercase());
            all
        } else {
            let mut found = plugins::programs(search, "", &apps);
            found.sort_by_key(|i| std::cmp::Reverse(i.score));
            found
        };
        found
            .into_iter()
            .map(|r| {
                let id = match &r.icon {
                    Icon::Shell(p) => p.clone(),
                    _ => r.title.clone(),
                };
                let mut item = from_run("AllApps", r);
                if self.cfg.show_app_details {
                    item.details = id.trim_start_matches("shell:AppsFolder\\").to_string();
                }
                item.id = id;
                item
            })
            .collect()
    }

    fn files(&self, search: &str) -> Vec<Item> {
        let typed = is_path(search);
        let mut found = self.plugin(if typed { PluginId::Folder } else { PluginId::Indexer }, "Files", search, true);
        let peek = self.is_on("Peek");
        for item in &mut found {
            if let (false, Art::Image(Icon::Shell(path))) = (typed, &item.art) {
                item.sub = path.clone();
            }
            if let (true, Do::Act(Action::Open { file, .. })) = (peek, &item.primary.does)
                && is_path(file)
            {
                // Second, for Ctrl+Enter to go on being what it was.
                let preview = cmd(res("Shell_Peek.Content"), '\u{E8FF}', (0x20, true, false), Do::Own(vec!["--peek".into(), file.clone()]));
                item.more.insert(item.more.len().min(1), preview);
            }
        }
        found
    }

    /// Whether a utility of ToysRust is on.
    fn is_on(&self, key: &str) -> bool {
        let default = crate::modules::ALL.iter().any(|m| m.key == key && m.default_on);
        crate::settings::is_enabled(&Store::read(&self.root.join("settings.json")).unwrap_or_default(), key, default)
    }

    /// The answer, and below it the sums done before.
    fn calculator(&self, search: &str) -> Vec<Item> {
        let mut out = self.answer(search);
        for (id, query, result) in options::sums(&Store::read(&options::sums_path(self.dir)).unwrap_or_default()) {
            if !query.contains(search) && !result.contains(search) {
                continue;
            }
            let mut item = Item::new(CALCULATOR, result.clone(), query.clone(), Art::Glyph('\u{E81C}'), cmd(tr("Copy", "Copiar"), '\u{E8C8}', ENTER, Do::Sum(query.clone(), result)));
            item.more = vec![
                cmd(tr("Edit", "Editar"), '\u{E70F}', CTRL_ENTER, Do::Act(Action::Query(query))),
                cmd(tr("Delete", "Eliminar"), '\u{E74D}', CTRL_DELETE, Do::ForgetSum(Some(id))),
                cmd(tr("Clear history", "Borrar el historial"), '\u{E894}', NO_KEY, Do::Ask(format!("{}?", tr("Clear history", "Borrar el historial")), Box::new(Do::ForgetSum(None)))),
            ];
            out.push(item);
        }
        out
    }

    fn answer(&self, search: &str) -> Vec<Item> {
        let mut out = self.plugin(PluginId::Calculator, CALCULATOR, search, true);
        for item in &mut out {
            if let Do::Act(Action::Copy(result)) = &item.primary.does {
                item.primary.does = Do::Sum(search.into(), result.clone());
            }
        }
        out
    }

    fn system(&self, search: &str) -> Vec<Item> {
        let all = plugins::system_commands(false, false, self.sys.uefi(), true, false)
            .into_iter()
            .map(|r| {
                let mut item = from_run("com.microsoft.cmdpal.builtin.system", r);
                item.id = format!("com.microsoft.cmdpal.system.{}", item.title);
                // Command Palette asks before it turns the computer off.
                if let Do::Act(a @ Action::Power(run::Power::Shutdown | run::Power::Restart)) = &item.primary.does {
                    item.primary.does = Do::Act(Action::Confirm(format!("{}?", item.title), Box::new(a.clone())));
                }
                item
            })
            .collect();
        matching(search, all)
    }

    fn clipboard(&self, search: &str) -> Vec<Item> {
        let lower = search.to_lowercase();
        let picture = tr("Image", "Imagen");
        self.sys
            .clipboard()
            .into_iter()
            .filter(|c| if c.text.is_empty() { picture } else { &c.text }.to_lowercase().contains(&lower))
            .take(100)
            .map(|c| {
                let when = self.when(c.time);
                let paste = cmd(tr("Paste", "Pegar"), '\u{E77F}', ENTER, Do::Clip(c.id.clone(), true));
                let copy = cmd(tr("Copy", "Copiar"), '\u{E8C8}', CTRL_ENTER, Do::Clip(c.id.clone(), false));
                let mut item = if c.text.is_empty() {
                    let mut item = Item::new("Windows.ClipboardHistory", picture, when.clone(), Art::Clip(c.id.clone()), paste);
                    (item.more, item.details) = (vec![copy], when);
                    item
                } else {
                    let line: String = c.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(100).collect();
                    let count = format!("{} {} · {when}", c.text.chars().count(), tr("characters", "caracteres"));
                    let mut item = Item::new("Windows.ClipboardHistory", line, count, Art::Glyph('\u{E8D2}'), paste);
                    item.more = vec![copy, cmd(tr("Paste as plain text", "Pegar como texto sin formato"), '\u{E8E9}', NO_KEY, Do::Paste(c.text.clone()))];
                    if let Some((address, true)) = plugins::parse_uri(&c.text) {
                        item.more.push(cmd(tr("Open", "Abrir"), '\u{E8A7}', NO_KEY, Do::Act(Action::open(address))));
                    }
                    item.details = c.text.chars().take(2000).collect();
                    item
                };
                item.more.push(cmd(tr("Delete", "Eliminar"), '\u{E74D}', CTRL_DELETE, sure(&item.title, Do::DeleteClip(c.id))));
                item
            })
            .collect()
    }

    /// The time, with the date if it was not today.
    fn when(&self, ms: i64) -> String {
        let (then, now) = (moment(ms, self.sys.offset_at(ms)), self.sys.now());
        let time = self.sys.time_text(&then, false);
        if (then.year, then.month, then.day) == (now.year, now.month, now.day) { time } else { format!("{} {time}", self.sys.date_text(&then, false)) }
    }

    fn terminal(&self, search: &str) -> Vec<Item> {
        let mut all = self.plugin(PluginId::Terminal, "WindowsTerminalProfiles", search, true);
        for item in &mut all {
            item.id = format!("com.microsoft.cmdpal.windowsTerminal.{}", item.title);
        }
        matching(search, all)
    }

    fn remote_desktop(&self, search: &str) -> Vec<Item> {
        let connect = |server: &str| {
            let args = if server.is_empty() { String::new() } else { format!("/v:{server}") };
            Do::Act(Action::run("mstsc.exe", args, run::Verb::Open))
        };
        let item = |title: String, server: &str| Item::new("com.microsoft.cmdpal.builtin.remotedesktop", title, tr("Connect with Remote Desktop", "Conectar con Escritorio remoto"), Art::Glyph('\u{E8AF}'), cmd(tr("Connect", "Conectar"), '\u{E8AF}', ENTER, connect(server)));
        let lower = search.to_lowercase();
        let mut out: Vec<Item> = self.sys.rdp_servers().iter().filter(|s| s.to_lowercase().contains(&lower)).map(|s| item(s.clone(), s)).collect();
        // What is typed, if it can be a server name: nothing that could add arguments.
        let typed = !search.is_empty() && search.chars().all(|c| c.is_alphanumeric() || "-._:[]".contains(c));
        if typed && !out.iter().any(|i| i.title.eq_ignore_ascii_case(search)) {
            out.push(item(search.into(), search));
        }
        if search.is_empty() {
            out.push(item(tr("Open Remote Desktop", "Abrir Escritorio remoto").into(), ""));
        }
        out
    }

    fn powertoys(&self, search: &str) -> Vec<Item> {
        const ACTIONS: &[(&str, Text, &str)] = &[
            ("ColorPicker", ("Pick a color", "Elegir un color"), "ShowColorPickerEvent-8c46be2a-3e05-4186-b56b-4ae986ef2525"),
            ("FancyZones", ("Open the FancyZones editor", "Abrir el editor de FancyZones"), "FancyZones-ToggleEditorEvent-1e174338-06a3-472b-874d-073b21c62f14"),
            ("Measure Tool", ("Measure the screen", "Medir la pantalla"), "MeasureToolEvent-3d46745f-09b3-4671-a577-236be7abd199"),
            ("TextExtractor", ("Extract text from the screen", "Extraer texto de la pantalla"), "PowerOCREvent-dc864e06-e1af-4ecc-9078-f98bee745e3a"),
            ("Shortcut Guide", ("Show the Shortcut Guide", "Mostrar la guía de métodos abreviados"), "ShortcutGuide-TriggerEvent-d4275ad3-2531-4d19-9252-c0becbd9b496"),
            ("AdvancedPaste", ("Open Advanced Paste", "Abrir Pegado avanzado"), "PowerToys_AdvancedPaste_ShowUI"),
            ("AlwaysOnTop", ("Pin the active window on top", "Fijar la ventana activa encima"), "AlwaysOnTopPinEvent-892e0aa2-cfa8-4cc4-b196-ddeb32314ce8"),
            ("CropAndLock", ("Crop and lock a thumbnail", "Recortar y bloquear una miniatura"), "PowerToysCropAndLockThumbnailEvent-1637be50-da72-46b2-9220-b32b206b2434"),
            ("Hosts", ("Open the Hosts File Editor", "Abrir el editor del archivo hosts"), "Hosts-ShowHostsEvent-5a0c0aae-5ff5-40f5-95c2-20e37ed671f0"),
            ("EnvironmentVariables", ("Edit environment variables", "Editar variables de entorno"), "PowerToysEnvironmentVariables-ShowEnvironmentVariablesEvent-1021f616-e951-4d64-b231-a8f972159978"),
            ("RegistryPreview", ("Open Registry Preview", "Abrir Vista previa del Registro"), "RegistryPreviewEvent-4C559468-F75A-4E7F-BC4F-9C9688316687"),
            ("Workspaces", ("Open the Workspaces editor", "Abrir el editor de Workspaces"), crate::workspaces::EDITOR_EVENT),
        ];
        let enabled = Store::read(&self.root.join("settings.json")).unwrap_or_default();
        let provider = "com.microsoft.cmdpal.powertoys";
        let mut all: Vec<Item> = ACTIONS
            .iter()
            .filter(|a| enabled["enabled"][a.0].as_bool().unwrap_or_else(|| crate::modules::ALL.iter().any(|m| m.key == a.0 && m.default_on)))
            .map(|&(key, name, event)| {
                let module = crate::modules::ALL.iter().find(|m| m.key == key).map_or(key, |m| m.title);
                let mut item = Item::new(provider, text(name), module, Art::Glyph('\u{E74C}'), cmd(tr("Run", "Ejecutar"), '\u{E768}', ENTER, Do::Signal(event)));
                item.id = format!("com.microsoft.cmdpal.powertoys.{key}");
                item
            })
            .collect();
        let mut settings = Item::new(provider, tr("Open PowerToys Settings", "Abrir la configuración de PowerToys"), "PowerToys", Art::Glyph('\u{E713}'), cmd(tr("Open", "Abrir"), '\u{E8A7}', ENTER, Do::Own(vec!["--settings".into()])));
        settings.id = "com.microsoft.cmdpal.powertoys.settings".into();
        all.push(settings);
        matching(search, all)
    }

    /// The command of the home page that opens a provider's page.
    fn command(&self, p: &'static Provider) -> Item {
        let mut item = Item::new(p.id, text(p.title), text(p.name), Art::Glyph(p.glyph), cmd(tr("Open", "Abrir"), '\u{E8A7}', ENTER, Do::Go(p.page)));
        item.id = p.command.into();
        item
    }

    /// Everything that can be pinned, given an alias or a hotkey: the providers' pages, system
    /// commands and bookmarks.
    pub fn top_level(&self) -> Vec<Item> {
        let mut all: Vec<Item> = PROVIDERS.iter().filter(|p| self.cfg.enabled(p.id)).map(|p| self.command(p)).collect();
        if self.cfg.enabled("Bookmarks") {
            all.extend(self.bookmarks());
        }
        let mut new = Item::new("Bookmarks", tr("Add bookmark", "Añadir marcador"), tr("Bookmarks", "Marcadores"), Art::Glyph('\u{E710}'), cmd(tr("Add", "Añadir"), '\u{E710}', ENTER, Do::Go(Page::AddBookmark)));
        new.id = "com.microsoft.cmdpal.bookmarks.add".into();
        if self.cfg.enabled("Bookmarks") {
            all.push(new);
        }
        let mut settings = Item::new("", tr("Command Palette settings", "Configuración de Command Palette"), "Command Palette", Art::Glyph('\u{E713}'), cmd(tr("Open", "Abrir"), '\u{E8A7}', ENTER, Do::Settings));
        settings.id = "com.microsoft.cmdpal.settings".into();
        all.push(settings);
        all.extend(self.extra.iter().filter(|i| self.cfg.enabled(i.provider)).cloned());
        all
    }

    /// The pinned commands (provider and id) that are inside a provider's page. Only the pages named are read.
    pub fn inside(&self, pins: &[(String, String)]) -> Vec<Item> {
        let mut out = vec![];
        for p in PROVIDERS.iter().filter(|p| self.cfg.enabled(p.id) && pins.iter().any(|w| w.0 == p.id)) {
            let page = match p.page {
                Page::Apps => self.apps(""),
                Page::System => self.system(""),
                Page::Terminal => self.terminal(""),
                Page::PowerToys => self.powertoys(""),
                _ => continue,
            };
            out.extend(page.into_iter().filter(|i| pins.iter().any(|w| w.0 == p.id && w.1 == i.id)));
        }
        out
    }

    fn home(&self, search: &str, now: i64) -> Vec<Item> {
        if search.is_empty() {
            let mut all = self.top_level();
            all.extend(self.inside(&self.cfg.pinned));
            // Pinned first, in their order, and then what was used lately.
            let pinned = |i: &Item| self.cfg.pinned.iter().position(|p| p.1 == i.id).unwrap_or(usize::MAX);
            all.sort_by_key(|i| (pinned(i), -settings::weight(self.state, &i.id, now)));
            return all;
        }
        let mut all = self.top_level();
        if self.cfg.enabled("com.microsoft.cmdpal.builtin.system") {
            all.extend(self.system(search));
        }
        for i in &mut all {
            let alias = self.cfg.alias_of(&i.id).is_some_and(|a| a.trim_end() == search);
            i.score = matcher::score(search, &i.title).max(if alias { 1000 } else { 0 });
        }
        all.retain(|i| i.score > 0);
        if self.cfg.enabled("AllApps") {
            all.extend(self.apps(search));
        }
        for i in &mut all {
            if !i.id.is_empty() {
                i.score += settings::weight(self.state, &i.id, now);
            }
        }
        all.sort_by_key(|i| std::cmp::Reverse(i.score));
        all.truncate(40);
        all.extend(self.fallbacks(search));
        all
    }

    /// Commands offered for whatever is typed, below the matches; an exact answer goes first.
    fn fallbacks(&self, search: &str) -> Vec<Item> {
        let on = |id: &str| self.cfg.enabled(id);
        let mut out = vec![];
        if on(CALCULATOR) && search.bytes().any(|b| b.is_ascii_digit()) && search.parse::<f64>().is_err() {
            out.extend(self.answer(search));
        }
        if on("Files") && is_path(search) {
            out.extend(self.files(search).into_iter().take(1));
        }
        // From here on, only what is named: nobody looks for a settings page with two letters.
        let named = search.chars().count() > 3;
        if named && on("com.microsoft.cmdpal.builtin.windowssettings") {
            // Those with it in their title.
            out.extend(self.plugin(PluginId::WindowsSettings, "com.microsoft.cmdpal.builtin.windowssettings", search, true).into_iter().filter(|i| i.score >= 1000).take(3));
        }
        if named && on("com.microsoft.cmdpal.builtin.datetime") {
            out.extend(self.plugin(PluginId::TimeDate, "com.microsoft.cmdpal.builtin.datetime", search, false).into_iter().take(3));
        }
        if named && on("com.microsoft.cmdpal.builtin.remotedesktop") {
            let lower = search.to_lowercase();
            if self.sys.rdp_servers().iter().any(|s| s.to_lowercase().contains(&lower)) {
                out.extend(self.remote_desktop(search).into_iter().take(1));
            }
        }
        if on("com.microsoft.cmdpal.builtin.run") {
            out.extend(self.plugin(PluginId::Shell, "com.microsoft.cmdpal.builtin.run", search, true).into_iter().take(1));
        }
        if on("Files") && !is_path(search) {
            out.push(Item::new("Files", tr("Search files", "Buscar archivos"), search, Art::Glyph('\u{E8B7}'), cmd(tr("Search", "Buscar"), '\u{E721}', ENTER, Do::Find(Page::Files, search.into()))));
        }
        if on("com.microsoft.cmdpal.builtin.websearch") {
            out.extend(self.plugin(PluginId::Uri, "com.microsoft.cmdpal.builtin.websearch", search, false));
            out.extend(self.plugin(PluginId::WebSearch, "com.microsoft.cmdpal.builtin.websearch", search, false));
        }
        out
    }

    /// What `page` lists for `query`. `now` in seconds since 1970.
    pub fn items(&self, page: Page, query: &str, now: i64) -> Vec<Item> {
        let q = query.trim();
        let run = |id, keyed| self.plugin(id, provider_of(page).map_or("", |p| p.id), q, keyed);
        let mut items = match page {
            Page::Home => self.home(q, now),
            Page::Apps => self.apps(q),
            Page::Calculator => self.calculator(q),
            Page::Run => run(PluginId::Shell, true),
            Page::Windows => run(PluginId::WindowWalker, true),
            Page::Web => {
                let mut out = if q.is_empty() { vec![] } else { run(PluginId::Uri, false) };
                out.extend(run(PluginId::WebSearch, true));
                out
            }
            Page::WindowsSettings => run(PluginId::WindowsSettings, true),
            Page::Registry => run(PluginId::Registry, true),
            Page::TimeDate => run(PluginId::TimeDate, true),
            Page::Services => run(PluginId::Service, true),
            Page::System => self.system(q),
            Page::Files => self.files(if q.is_empty() { "~\\" } else { q }),
            Page::Clipboard => self.clipboard(q),
            Page::Bookmarks => matching(q, self.bookmarks()),
            Page::Terminal => self.terminal(q),
            Page::RemoteDesktop => self.remote_desktop(q),
            Page::PowerToys => self.powertoys(q),
            Page::AddBookmark | Page::Extension(_) => vec![],
        };
        // Every command can be pinned to the home page.
        for i in &mut items {
            if !i.id.is_empty() && i.id != "com.microsoft.cmdpal.settings" {
                let on = !self.cfg.pinned.iter().any(|p| p.1 == i.id);
                let name = if on { tr("Pin to home", "Anclar al inicio") } else { tr("Unpin from home", "Desanclar del inicio") };
                let glyph = if on { '\u{E718}' } else { '\u{E77A}' };
                i.more.push(cmd(name, glyph, NO_KEY, Do::Pin(i.provider.into(), i.id.clone(), on)));
                if self.cfg.enable_dock {
                    let pin = |id: &str, title: &str| {
                        let on = !self.cfg.dock.has(id);
                        let name = if on { tr("Pin to dock", "Anclar al dock") } else { tr("Unpin from dock", "Desanclar del dock") };
                        cmd(format!("{name}{title}"), if on { '\u{E718}' } else { '\u{E77A}' }, NO_KEY, Do::PinDock(i.provider.into(), id.into(), on))
                    };
                    let own = pin(&i.id, "");
                    // The bands of an extension are listed nowhere else.
                    let bands: Vec<Cmd> = self.bands.iter().filter(|b| b.provider == i.provider && b.id != i.id).map(|b| pin(&b.id, &format!(": {}", b.title))).collect();
                    i.more.push(own);
                    i.more.extend(bands);
                }
            }
        }
        items
    }
}
