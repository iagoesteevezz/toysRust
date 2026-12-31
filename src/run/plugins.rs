//! The plugins: what each one answers. The system is asked through `Host`, so tests can fake it.
use super::{Action, Extra, Icon, PluginId, Item, PluginCfg, Power, Query, Spec, Verb, calc, matcher, network, onenote, powertoys, search, terminal, timedate, timedate::Moment, units, values, vscode};
use crate::app::tr;
use std::rc::Rc;

#[derive(Clone, Default)]
pub struct App {
    pub name: String,
    /// Executable, or the package folder.
    pub path: String,
    /// What its shortcut passes to the executable.
    pub args: String,
    pub aumid: String,
    pub packaged: bool,
}

#[derive(Clone, Default)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    pub path: String,
    pub pid: u32,
    /// Belongs to the process of the desktop and the taskbar.
    pub shell: bool,
    /// Runs with more rights than us.
    pub elevated: bool,
    pub hung: bool,
    /// On a virtual desktop that is not showing.
    pub elsewhere: bool,
    /// Name of its virtual desktop, if there are several.
    pub desktop: Option<String>,
}

/// Options of the Window Walker.
#[derive(Clone, Copy)]
pub struct Walker {
    pub visible_only: bool,
    pub pid: bool,
    pub desktop: bool,
    pub confirm: bool,
    pub tree: bool,
    pub stay: bool,
    pub hide_kill: bool,
    pub hide_info: bool,
}

impl Default for Walker {
    fn default() -> Self {
        Self { visible_only: false, pid: false, desktop: true, confirm: true, tree: false, stay: false, hide_kill: false, hide_info: false }
    }
}

#[derive(Clone)]
pub struct Service {
    pub name: String,
    pub display: String,
    pub running: bool,
    /// Startup type: 2 automatic, 3 manual, 4 disabled.
    pub start: u32,
}

/// A registry key: its subkeys and its values.
pub type RegKey = (Vec<String>, Vec<(String, String)>);

pub trait Host {
    fn apps(&self) -> Rc<Vec<App>>;
    fn windows(&self) -> Vec<Win>;
    fn services(&self) -> Vec<Service>;
    /// Subkeys and (name, data) values of a key; `root` is HKLM, HKCU, HKCR, HKU or HKCC.
    fn registry(&self, root: &str, path: &str) -> Option<RegKey>;
    /// (name, is folder) of each entry, hidden ones left out.
    fn list(&self, dir: &str) -> Option<Vec<(String, bool)>>;
    /// Whether it exists, and if so whether it is a folder.
    fn kind(&self, path: &str) -> Option<bool>;
    fn env(&self) -> Vec<(String, String)>;
    /// The file that a command such as `regedit` starts. None also while it is being looked for.
    fn command(&self, _name: &str) -> Option<String> {
        None
    }
    /// Commands run by the Shell plugin and how often.
    fn shell_history(&self) -> Vec<(String, i64)>;
    /// The decimal separator of the user's format.
    fn decimal(&self) -> char;
    fn now(&self) -> Moment;
    fn offset_at(&self, unix_ms: i64) -> i32;
    fn time_text(&self, m: &Moment, seconds: bool) -> String;
    fn date_text(&self, m: &Moment, weekday: bool) -> String;
    /// Sunday is 0.
    fn day_name(&self, weekday: u32) -> String;
    fn month_name(&self, month: u32) -> String;
    fn first_day_of_week(&self) -> u32;
    /// 0 the week of January 1, 1 the first full one, 2 the first with four days.
    fn week_rule(&self) -> i64 {
        0
    }
    fn browser(&self) -> Browser;
    fn uefi(&self) -> bool;
    /// While set, the slow sources are not asked: see `Later::hold`.
    fn hold(&self, _on: bool) {}
    /// PowerToys' general `settings.json`.
    fn general(&self) -> serde_json::Value {
        Default::default()
    }
    fn terminals(&self) -> Vec<terminal::Terminal> {
        vec![]
    }
    /// Whether voidtools' Everything is running.
    fn everything(&self) -> bool {
        false
    }
    /// (path, name) from Everything or else Windows' index; empty while it is being searched.
    fn files(&self, _text: &str, _excluded: &[String], _everything: bool) -> Vec<(String, String)> {
        vec![]
    }
    fn adapters(&self) -> Vec<network::Adapter> {
        vec![]
    }
    fn vscode(&self) -> Vec<vscode::Source> {
        vec![]
    }
    /// Empty while OneNote is searching.
    fn onenote(&self, _text: &str) -> Vec<onenote::Page> {
        vec![]
    }
    /// What a plugin of the community answers by now.
    fn community(&self, _plugin: &super::community::Outside, _q: &Query) -> Vec<Item> {
        vec![]
    }
    /// Whether some of the computer is left out of the index.
    fn partly_indexed(&self) -> bool {
        false
    }
}

#[derive(Clone, Default)]
pub struct Browser {
    pub name: String,
    pub path: String,
}

pub fn query(spec: &Spec, cfg: &PluginCfg, q: &Query, host: &dyn Host) -> Vec<Item> {
    let keyed = !q.keyword.is_empty();
    let search = q.search.as_str();
    let flag = |k: &str| cfg.flag(spec, k);
    match spec.id {
        PluginId::Program => program(search, host),
        PluginId::Calculator => calculator(search, flag("InputUseEnglishFormat"), flag("OutputUseEnglishFormat"), cfg.choice(spec, "TrigMode"), host.decimal()),
        PluginId::Folder => folder(search, host),
        PluginId::Shell => shell(search, cfg.choice(spec, "ShellCommandExecution"), flag("LeaveShellOpen"), host),
        PluginId::WindowWalker => {
            let o = Walker { visible_only: flag("ResultsFromVisibleDesktopOnly"), pid: flag("SubtitleShowPid"), desktop: flag("SubtitleShowDesktopName"), confirm: flag("ConfirmKillProcess"), tree: flag("KillProcessTree"), stay: flag("OpenAfterKillAndClose"), hide_kill: flag("HideKillProcessOnElevatedProcesses"), hide_info: flag("HideExplorerSettingInfo") };
            windows(search, keyed, &host.windows(), o)
        }
        PluginId::WebSearch => web(search, keyed, flag("NotGlobalIfUri"), &host.browser()),
        PluginId::Uri => uri(search, keyed, host),
        PluginId::System => {
            let commands = system_commands(flag("ConfirmSystemCommands"), flag("SeparateResultEmptyRB"), host.uefi(), flag("LocalizeSystemCommands"), flag("ShowSuccessOnEmptyRB"));
            let mut out = system(search, commands);
            if keyed || network::wanted(search) {
                out.extend(network::items(search, &host.adapters(), flag("ReduceNetworkResultScore")));
            }
            out
        }
        PluginId::WindowsSettings => win_settings(search),
        PluginId::TimeDate => {
            let o = timedate::Options { only_now_global: flag("OnlyDateTimeNowGlobal"), seconds: flag("TimeWithSeconds"), weekday: flag("DateWithWeekday"), hide_error: flag("HideNumberMessageOnGlobalQuery"), week_rule: cfg.choice(spec, "CalendarFirstWeekRule"), first_day: cfg.choice(spec, "FirstDayOfWeek"), custom: cfg.lines("CustomFormats") };
            timedate::query(keyed, search, host, &o)
        }
        PluginId::UnitConverter => converter(search, host.decimal()),
        PluginId::ValueGenerator => generator(search, q, host),
        PluginId::Registry => registry(search, host),
        PluginId::Service => services(search, &host.services()),
        // Needs the other plugins: see `history` in the parent.
        PluginId::History => vec![],
        PluginId::OneNote if search.is_empty() => vec![],
        PluginId::OneNote => onenote::items(host.onenote(search)),
        PluginId::VsCode => vscode::query(search, &host.vscode(), &|p| host.kind(p).is_some()),
        PluginId::Indexer => indexer(search, &cfg.lines("ExcludedPatterns"), !flag("DisableDriveDetectionWarning"), flag("UseEverything"), host),
        PluginId::PowerToys => powertoys::query(search, &host.general()),
        PluginId::Terminal => terminal::query(search, &host.terminals(), flag("OpenNewTab"), flag("OpenQuake"), flag("ShowHiddenProfiles")),
    }
}

fn copy_hint() -> &'static str {
    tr("Copy to clipboard", "Copiar al portapapeles")
}

pub fn file_name(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(path)
}

fn parent(path: &str) -> String {
    let p = path.trim_end_matches('\\');
    match p.rfind('\\') {
        // The root of a drive keeps its backslash.
        Some(i) if p[..i].ends_with(':') => p[..=i].to_string(),
        Some(i) => p[..i].to_string(),
        None => String::new(),
    }
}

pub(super) fn extra(glyph: char, title: &'static str, key: (u16, bool, bool), action: Action) -> Extra {
    Extra { glyph, title: title.into(), key, action }
}

pub(super) fn open_folder(path: &str) -> Extra {
    extra('\u{E838}', tr("Open containing folder (Ctrl+Shift+E)", "Abrir la carpeta que lo contiene (Ctrl+Mayús+E)"), (b'E' as u16, true, true), Action::run("explorer.exe", format!("/select,\"{path}\""), Verb::Open))
}

pub(super) fn console(dir: &str) -> Extra {
    let open = Action::Open { file: "cmd.exe".into(), args: String::new(), dir: dir.into(), verb: Verb::Open, hidden: false };
    extra('\u{E756}', tr("Open in console (Ctrl+Shift+C)", "Abrir en la consola (Ctrl+Mayús+C)"), (b'C' as u16, true, true), open)
}

pub(super) fn run_as(open: &dyn Fn(Verb) -> Action) -> [Extra; 2] {
    [
        extra('\u{E7EF}', tr("Run as administrator (Ctrl+Shift+Enter)", "Ejecutar como administrador (Ctrl+Mayús+Intro)"), (13, true, true), open(Verb::Admin)),
        extra('\u{E7EE}', tr("Run as different user (Ctrl+Shift+U)", "Ejecutar como otro usuario (Ctrl+Mayús+U)"), (b'U' as u16, true, true), open(Verb::OtherUser)),
    ]
}

/// The program that was typed and the arguments for it: those after ` -- `, or else from the first
/// word that looks like an option (`-x`, `--long`, `/x`).
pub fn arguments(search: &str) -> (&str, &str) {
    let words = || search.match_indices(' ').map(|(i, _)| (&search[..i], &search[i + 1..]));
    let option = |rest: &str| {
        let word = rest.strip_prefix("--").or_else(|| rest.strip_prefix(['-', '/']));
        word.is_some_and(|w| w.starts_with(|c: char| c.is_ascii_alphabetic()))
    };
    let dashes = words().find(|(_, rest)| *rest == "--" || rest.starts_with("-- ")).map(|(name, rest)| (name, &rest[2..]));
    let (name, args) = dashes.or_else(|| words().find(|(_, rest)| option(rest))).unwrap_or((search, ""));
    (name.trim(), args.trim())
}

fn program(search: &str, host: &dyn Host) -> Vec<Item> {
    let (name, args) = arguments(search);
    let mut out = programs(name, args, &host.apps());
    // Only what matches nearly as well as the best.
    let most = out.iter().map(|i| i.score).max().unwrap_or(0);
    out.retain(|i| i.score * 4 > most * 3);
    let apps = host.apps();
    let listed = |path: &str| out.iter().any(|i| i.title.eq_ignore_ascii_case(name)) || apps.iter().any(|a| a.args.is_empty() && a.path.eq_ignore_ascii_case(path));
    if let Some(path) = host.command(name).filter(|p| !listed(p)) {
        // After the applications that match: it is what is left when there is none.
        let score = matcher::score(name, file_name(&path));
        let mut item = Item::new(file_name(&path), tr("Run command", "Ejecutar la orden"), "app", if most > 0 { score.min(most - 1) } else { score }, Action::run(path.clone(), args, Verb::Open));
        item.icon = Icon::Shell(path.clone());
        item.menu.extend(run_as(&|v| Action::run(path.clone(), args, v)));
        item.menu.push(open_folder(&path));
        item.menu.push(console(&parent(&path)));
        out.push(item);
    }
    out
}

/// `args` are added to the ones an application already has.
pub fn programs(search: &str, args: &str, apps: &[App]) -> Vec<Item> {
    apps.iter()
        .filter_map(|a| {
            let exe = file_name(&a.path);
            let is_exe = exe.to_ascii_lowercase().ends_with(".exe");
            let score = matcher::score(search, &a.name).max(if is_exe { matcher::score(search, &exe[..exe.len() - 4]) } else { 0 });
            if score == 0 {
                return None;
            }
            let shell = format!("shell:AppsFolder\\{}", a.aumid);
            let target = if a.aumid.is_empty() { a.path.clone() } else { shell.clone() };
            let sub = if a.packaged { tr("Packaged application", "Aplicación empaquetada") } else { tr("Win32 application", "Aplicación Win32") };
            let all_args = format!("{} {args}", a.args).trim().to_string();
            let open = match args {
                "" => Action::open(target.clone()),
                _ if a.packaged => Action::Activate { aumid: a.aumid.clone(), args: args.into() },
                _ if is_exe => Action::run(a.path.clone(), all_args.clone(), Verb::Open),
                _ => Action::run(target.clone(), args, Verb::Open),
            };
            let mut item = Item::new(a.name.clone(), sub, "app", score, open);
            item.icon = Icon::Shell(target.clone());
            if a.packaged {
                item.menu.push(run_as(&|v| Action::run(target.clone(), args, v))[0].clone());
            } else {
                // Elevation needs the file itself when there is one.
                let (file, args) = if is_exe { (&a.path, all_args.as_str()) } else { (&target, args) };
                item.menu.extend(run_as(&|v| Action::run(file, args, v)));
                if is_exe || a.aumid.is_empty() {
                    item.menu.push(open_folder(&a.path));
                    item.menu.push(console(&parent(&a.path)));
                }
            }
            Some(item)
        })
        .collect()
}

pub fn calculator(search: &str, english_in: bool, english_out: bool, trig: i64, decimal: char) -> Vec<Item> {
    let angle = match trig {
        1 => calc::Angle::Degrees,
        2 => calc::Angle::Gradians,
        _ => calc::Angle::Radians,
    };
    // With a decimal comma the dot only groups digits.
    let input = if english_in || decimal == '.' { search.to_string() } else { search.replace('.', "").replace(decimal, ".") };
    match calc::evaluate(&input, angle) {
        Some(v) => {
            let mut shown = calc::format(v);
            if !english_out && decimal != '.' {
                shown = shown.replace('.', &decimal.to_string());
            }
            let mut item = Item::new(shown.clone(), tr("Copy number to clipboard", "Copiar el número al portapapeles"), "calculator", 300, Action::Copy(shown));
            item.text = search.to_string();
            vec![item]
        }
        _ => vec![],
    }
}

fn indexer(text: &str, excluded: &[String], warn: bool, everything: bool, host: &dyn Host) -> Vec<Item> {
    if search::reserved(text) {
        return vec![];
    }
    let everything = everything && host.everything();
    let mut out: Vec<Item> = (warn && !everything && host.partly_indexed()).then(search::warning).into_iter().collect();
    out.extend(search::items(&host.files(text, excluded, everything), |p| host.kind(p) == Some(true)));
    out
}

fn converter(search: &str, decimal: char) -> Vec<Item> {
    units::convert(search, decimal)
        .into_iter()
        .map(|(v, unit)| {
            let mut value = units::format(v);
            if decimal != '.' {
                value = value.replace('.', &decimal.to_string());
            }
            let mut item = Item::new(format!("{value} {unit}"), copy_hint(), "unitconverter", 0, Action::Copy(value));
            item.text = search.to_string();
            item
        })
        .collect()
}

fn generator(search: &str, q: &Query, host: &dyn Host) -> Vec<Item> {
    let suggestion = |(word, what): (&str, &str)| {
        let query = format!("{} {word} ", q.keyword);
        let mut item = Item::new(word, what, "ValueGenerator", 0, Action::Query(query));
        item.text = format!("{word} ");
        item
    };
    if search.is_empty() {
        return values::commands().into_iter().map(suggestion).collect();
    }
    match values::compute(search, host.now().unix_ms.max(0) as u64) {
        Some(Ok((value, what))) => {
            let mut item = Item::new(value.clone(), what, "ValueGenerator", 300, Action::Copy(value));
            item.text = search.to_string();
            vec![item]
        }
        Some(Err(why)) => vec![Item::new(why, "Value Generator", "ValueGenerator", 0, Action::None)],
        None if !q.keyword.is_empty() => values::commands().into_iter().filter(|c| c.0.starts_with(&search.to_lowercase())).map(suggestion).collect(),
        None => vec![],
    }
}

/// `%VAR%` replaced by its value, and `~\` by the user's folder.
pub fn expand(text: &str, env: &[(String, String)]) -> String {
    let value = |name: &str| env.iter().find(|v| v.0.eq_ignore_ascii_case(name)).map(|v| v.1.as_str());
    let text = match text.strip_prefix('~').filter(|r| r.is_empty() || r.starts_with('\\')) {
        Some(rest) => format!("{}{rest}", value("USERPROFILE").unwrap_or("~")),
        None => text.to_string(),
    };
    let mut parts = text.split('%');
    let mut out = parts.next().unwrap_or("").to_string();
    while let Some(name) = parts.next() {
        match (value(name), parts.next()) {
            (Some(v), Some(after)) => {
                out += v;
                out += after;
            }
            (_, after) => {
                out = out + "%" + name;
                if let Some(a) = after {
                    out = out + "%" + a;
                }
            }
        }
    }
    out
}

/// Entries shown of a folder.
const SHOWN: usize = 100;

pub fn folder(search: &str, host: &dyn Host) -> Vec<Item> {
    let env = host.env();
    // `%app` lists the variables that start like that.
    if let Some(start) = search.strip_prefix('%').filter(|s| !s.contains(['%', '\\'])) {
        let start = start.to_uppercase();
        return env
            .iter()
            .filter(|v| v.0.to_uppercase().starts_with(&start) && host.kind(&v.1) == Some(true))
            .map(|(name, path)| {
                let mut item = Item::new(format!("%{name}%"), format!("{}: {path}", tr("Folder", "Carpeta")), "folder", 0, Action::Query(format!("%{name}%\\")));
                item.text = format!("%{name}%\\");
                item
            })
            .collect();
    }
    let path = expand(&search.replace('/', "\\"), &env);
    let drive = path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic();
    if !drive && !path.starts_with("\\\\") {
        return vec![];
    }
    let (dir, filter) = if host.kind(&path) == Some(true) {
        (format!("{}\\", path.trim_end_matches('\\')), String::new())
    } else {
        match path.rfind('\\') {
            Some(i) => (path[..=i].to_string(), path[i + 1..].to_lowercase()),
            None => return vec![],
        }
    };
    let Some(mut entries) = host.list(&dir) else { return vec![] };
    entries.retain(|e| e.0.to_lowercase().starts_with(&filter));
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    let copy = |p: &str| extra('\u{E8C8}', tr("Copy path (Ctrl+C)", "Copiar la ruta (Ctrl+C)"), (b'C' as u16, true, false), Action::Copy(p.into()));
    let head = file_name(&dir);
    let mut first = Item::new(format!("{} {head}", tr("Open", "Abrir")), tr("Use > to search within the directory. Press enter to open it.", "Siga escribiendo para buscar dentro. Intro la abre."), "folder", 500, Action::open(dir.clone()));
    first.menu = vec![copy(&dir), console(&dir)];
    first.text = dir.clone();
    let (total, mut out) = (entries.len(), vec![first]);
    for (name, is_dir) in entries.into_iter().take(SHOWN) {
        let full = format!("{dir}{name}");
        let (kind, icon) = if is_dir { (tr("Folder", "Carpeta"), "folder") } else { (tr("File", "Archivo"), "file") };
        let mut item = Item::new(name, format!("{kind}: {full}"), icon, 0, Action::open(full.clone()));
        item.icon = Icon::Shell(full.clone());
        item.text = if is_dir { format!("{full}\\") } else { full.clone() };
        item.menu = vec![copy(&full), open_folder(&full)];
        if is_dir {
            item.menu.push(console(&full));
        }
        out.push(item);
    }
    if total > SHOWN {
        let note = format!("{} {SHOWN}/{total}", tr("Type to narrow down.", "Escriba para afinar."));
        out.push(Item::new(tr("Too many files to show", "Demasiados archivos para mostrarlos"), note, "folder", -1, Action::open(dir)));
    }
    out
}

/// The program and arguments of a command as PowerToys runs it in each shell.
pub fn shell_command(command: &str, shell: i64, leave: bool, verb: Verb, env: &[(String, String)], exists: &dyn Fn(&str) -> bool) -> Action {
    let cmd = || format!("{} \"{command}\"", if leave { "/k" } else { "/c" });
    let powershell = || format!("{}-Command \"{}\"", if leave { "-NoExit " } else { "" }, command.replace('"', "\\\""));
    let (file, args) = match shell {
        0 => ("cmd.exe".into(), cmd()),
        1 => ("powershell.exe".into(), powershell()),
        6 => ("pwsh.exe".into(), powershell()),
        3 => ("wt.exe".into(), format!("powershell {}", powershell())),
        4 => ("wt.exe".into(), format!("pwsh {}", powershell())),
        5 => ("wt.exe".into(), format!("cmd {}", cmd())),
        _ => {
            // Find the executable and run it: quoted or first word, the rest are arguments.
            let full = expand(command, env);
            let (file, args) = match full.strip_prefix('"').and_then(|r| r.split_once('"')) {
                Some((f, a)) => (f.to_string(), a.trim().to_string()),
                None if exists(&full) => (full.clone(), String::new()),
                None => full.split_once(' ').map_or((full.clone(), String::new()), |(f, a)| (f.to_string(), a.trim().to_string())),
            };
            if leave { ("cmd.exe".into(), format!("/k \"{command}\"")) } else { (file, args) }
        }
    };
    let home = env.iter().find(|v| v.0.eq_ignore_ascii_case("USERPROFILE")).map_or_else(String::new, |v| v.1.clone());
    Action::Command(command.into(), Box::new(Action::Open { file, args, dir: home, verb, hidden: false }))
}

pub fn shell(search: &str, shell: i64, leave: bool, host: &dyn Host) -> Vec<Item> {
    let env = host.env();
    let exists = |p: &str| host.kind(p) == Some(false);
    let plugin = tr("Shell", "Comandos");
    let entry = |command: &str, sub: String, score: i32| {
        let action = |verb| shell_command(command, shell, leave, verb, &env, &exists);
        let mut item = Item::new(command, sub, "shell", score, action(Verb::Open));
        item.menu.extend(run_as(&action));
        item
    };
    let times = |n: i64| format!("{plugin}: {} {n} {}", tr("this command has been executed", "esta orden se ha ejecutado"), tr("times", "veces"));
    let mut history = host.shell_history();
    history.sort_by_key(|h| std::cmp::Reverse(h.1));
    if search.is_empty() {
        return history.iter().take(5).map(|(c, n)| entry(c, times(*n), 0)).collect();
    }
    let ran = history.iter().find(|h| h.0 == search).map(|h| times(h.1));
    let mut out = vec![entry(search, ran.unwrap_or_else(|| format!("{plugin}: {}", tr("execute command through command shell", "ejecutar la orden en la consola"))), 5000)];
    let lower = search.to_lowercase();
    out.extend(history.iter().filter(|h| h.0 != search && h.0.to_lowercase().contains(&lower)).take(4).map(|(c, n)| entry(c, times(*n), 0)));
    out.extend(folder(search, host));
    out
}

pub fn windows(search: &str, keyed: bool, all: &[Win], o: Walker) -> Vec<Item> {
    let mut explorer = false;
    let mut out: Vec<Item> = all
        .iter()
        .filter(|w| !(o.visible_only && w.elsewhere))
        .filter_map(|w| {
            let process = file_name(&w.path);
            let score = matcher::score(search, &w.title).max(matcher::score(search, process));
            if score == 0 && !(keyed && search.is_empty()) {
                return None;
            }
            explorer |= w.shell && process.eq_ignore_ascii_case("explorer.exe");
            let mut sub = format!("{}: {process}", tr("Running", "En ejecución"));
            if o.pid {
                sub += &format!(" ({})", w.pid);
            }
            if w.hung {
                sub += &format!(" [{}]", tr("Not responding", "No responde"));
            }
            if let Some(desktop) = w.desktop.as_ref().filter(|_| o.desktop) {
                sub += &format!(" - {}: {desktop}", tr("Desktop", "Escritorio"));
            }
            let mut item = Item::new(w.title.clone(), sub, "info", score, Action::Switch(w.hwnd));
            if !w.path.is_empty() {
                item.icon = Icon::Shell(w.path.clone());
            }
            let stay = |a: Action| if o.stay { Action::KeepOpen(Box::new(a)) } else { a };
            item.menu = vec![extra('\u{E8BB}', tr("Close window (Ctrl+F4)", "Cerrar la ventana (Ctrl+F4)"), (0x73, true, false), stay(Action::CloseWindow(w.hwnd)))];
            // The shell cannot be ended, and the frame of Store applications holds all of them.
            if !(w.shell || process.eq_ignore_ascii_case("ApplicationFrameHost.exe") || (w.elevated && o.hide_kill)) {
                let kill = if o.tree { Action::KillTree(w.pid) } else { Action::Kill(w.pid) };
                let kill = if o.confirm { Action::Confirm(format!("{} {process} ({})?", tr("Kill", "¿Finalizar"), w.pid), Box::new(kill)) } else { kill };
                item.menu.push(extra('\u{E74D}', tr("Kill process (Ctrl+Delete)", "Finalizar el proceso (Ctrl+Supr)"), (0x2E, true, false), stay(kill)));
            }
            Some(item)
        })
        .collect();
    if explorer && keyed && !o.hide_info {
        let title = tr("Info: Killing the Explorer process isn't possible.", "Información: no se puede finalizar el proceso del Explorador.");
        let sub = tr("Folder windows do not run in separate processes. (Click to open Explorer properties.)", "Las ventanas de carpetas no se ejecutan en procesos separados. (Haga clic para abrir las propiedades del Explorador.)");
        out.push(Item::new(title, sub, "info", 100_000, Action::run("rundll32.exe", "shell32.dll,Options_RunDLL 7", Verb::Open)));
    }
    out
}

/// The address the text stands for, as PowerToys' `ExtendedUriParser`: (address, is a web page).
pub fn parse_uri(text: &str) -> Option<(String, bool)> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) || text.ends_with(':') || text.ends_with('.') || text.ends_with("//") {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let scheme = lower.split_once(':').map(|s| s.0).filter(|s| s.len() > 1 && s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)));
    // `host:8080` is not a scheme.
    let port = |s: &str| s.split_once(':').is_some_and(|(h, p)| p.starts_with(|c: char| c.is_ascii_digit()) && h.chars().all(|c| c.is_alphanumeric() || "._".contains(c)));
    if scheme.filter(|_| !port(&lower) && !lower.starts_with("http")).is_some() {
        return Some((text.to_string(), false));
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return (lower.split_once("//").is_some_and(|s| !s.1.is_empty())).then(|| (text.to_string(), true));
    }
    let host = lower.split(['/', '?', '#']).next().unwrap_or("");
    let named = host.contains('.') && host.split(['.', ':']).all(|l| !l.is_empty()) || port(host) || host == "localhost";
    // A number such as 2.5 is not an address.
    let number = lower.chars().all(|c| c.is_ascii_digit() || c == '.');
    let valid = host.chars().all(|c| c.is_alphanumeric() || "-._:[]".contains(c));
    (named && valid && (!number || host.matches('.').count() == 3)).then(|| (format!("https://{text}"), true))
}

fn uri(search: &str, keyed: bool, host: &dyn Host) -> Vec<Item> {
    let browser = host.browser();
    if keyed && search.is_empty() {
        if browser.path.is_empty() {
            return vec![];
        }
        return vec![Item::new(format!("{} {}", tr("Open", "Abrir"), browser.name), browser.path.clone(), "uri", 0, Action::open(browser.path))];
    }
    // A path of this computer belongs to the Folder plugin.
    if search.as_bytes().get(1) == Some(&b':') || search.starts_with('\\') {
        return vec![];
    }
    let Some((address, page)) = parse_uri(search) else { return vec![] };
    let sub = if page { tr("Open website", "Abrir el sitio web") } else { tr("Open URI", "Abrir el URI") };
    let mut item = Item::new(address.clone(), sub, "uri", 0, Action::open(address));
    item.text = search.to_string();
    vec![item]
}

fn web(search: &str, keyed: bool, not_global_if_uri: bool, browser: &Browser) -> Vec<Item> {
    let name = if browser.name.is_empty() { "Microsoft Edge" } else { &browser.name };
    // The browser searches with its own engine when given `? terms`.
    let action = |terms: &str| {
        if browser.path.is_empty() {
            Action::open(format!("https://www.bing.com/search?q={}", terms.bytes().map(|b| format!("%{b:02X}")).collect::<String>()))
        } else {
            Action::run(browser.path.clone(), format!("\"? {}\"", terms.replace('"', "\\\"")), Verb::Open)
        }
    };
    if search.is_empty() {
        let open = if browser.path.is_empty() { Action::open("https://www.bing.com") } else { Action::open(browser.path.clone()) };
        return keyed.then(|| Item::new(format!("{} {name}", tr("Open", "Abrir")), tr("Web search", "Búsqueda web"), "WebSearch", 0, open)).into_iter().collect();
    }
    if !keyed && not_global_if_uri && parse_uri(search).is_some() {
        return vec![];
    }
    let sub = format!("{} {name}", tr("Search the web in", "Buscar en la web con"));
    let mut item = Item::new(search, sub, "WebSearch", 0, action(search));
    item.text = search.to_string();
    vec![item]
}

fn system(search: &str, commands: Vec<Item>) -> Vec<Item> {
    commands
        .into_iter()
        .filter_map(|mut i| {
            i.score = matcher::score(search, &i.title);
            (i.score > 0).then_some(i)
        })
        .collect()
}

/// Every system command, whatever is typed.
pub fn system_commands(confirm: bool, separate_bin: bool, uefi: bool, localize: bool, tell: bool) -> Vec<Item> {
    let t = |en: &'static str, es: &'static str| if localize { tr(en, es) } else { en };
    let power = |title: &'static str, sub: &'static str, icon: &'static str, p: Power| {
        let act = Action::Power(p);
        let act = if confirm { Action::Confirm(format!("{title}?"), Box::new(act)) } else { act };
        Item::new(title, sub, icon, 0, act)
    };
    let mut all = vec![
        power(t("Shut down", "Apagar"), t("Shuts down the computer", "Apaga el equipo"), "shutdown", Power::Shutdown),
        power(t("Restart", "Reiniciar"), t("Restarts the computer", "Reinicia el equipo"), "restart", Power::Restart),
        power(t("Sign out", "Cerrar sesión"), t("Signs out of the current account", "Cierra la sesión actual"), "logoff", Power::SignOut),
        power(t("Lock", "Bloquear"), t("Locks the computer", "Bloquea el equipo"), "lock", Power::Lock),
        power(t("Sleep", "Suspender"), t("Puts the computer to sleep", "Suspende el equipo"), "sleep", Power::Sleep),
        power(t("Hibernate", "Hibernar"), t("Hibernates the computer", "Hiberna el equipo"), "sleep", Power::Hibernate),
    ];
    let empty = Action::Confirm(t("Empty the Recycle Bin?", "¿Vaciar la papelera de reciclaje?").into(), Box::new(Action::Power(Power::EmptyBin(tell))));
    let mut bin = Item::new(t("Recycle Bin", "Papelera de reciclaje"), t("Opens the Recycle Bin", "Abre la papelera de reciclaje"), "recyclebin", 0, Action::run("explorer.exe", "shell:RecycleBinFolder", Verb::Open));
    if separate_bin {
        all.push(Item::new(t("Empty Recycle Bin", "Vaciar la papelera"), t("Deletes everything in the Recycle Bin", "Borra todo lo de la papelera"), "recyclebin", 0, empty));
    } else {
        bin.menu = vec![extra('\u{E74D}', t("Empty Recycle Bin (Ctrl+Delete)", "Vaciar la papelera (Ctrl+Supr)"), (0x2E, true, false), empty)];
    }
    all.push(bin);
    if uefi {
        all.push(power(t("UEFI firmware settings", "Configuración del firmware UEFI"), t("Restarts into the firmware settings (needs administrator)", "Reinicia en la configuración del firmware (requiere administrador)"), "firmwareSettings", Power::Firmware));
    }
    all
}

/// Title, areas, type, command, other names, shown first.
const SETTINGS: &str = include_str!("../../assets/run/windows_settings.tsv");

/// The Windows settings pages, from PowerToys' list (in English).
pub fn win_settings(search: &str) -> Vec<Item> {
    let lower = search.to_lowercase();
    let mut out: Vec<Item> = SETTINGS
        .lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let [title, areas, kind, command, names, first] = std::array::from_fn(|_| f.next().unwrap_or(""));
            let has = |s: &str| s.to_lowercase().contains(&lower);
            let score = match () {
                _ if lower.is_empty() => 1 + 1000 * (first == "1") as i32,
                _ if has(title) => 1000 + matcher::score(search, title),
                _ if names.split(';').any(has) => 500,
                _ if has(command) => 300,
                _ if areas.split(';').any(has) => 100,
                _ => return None,
            };
            let action = match command.split_once(' ') {
                Some((file, args)) => Action::run(file, args, Verb::Open),
                None => Action::open(command),
            };
            let sub = if areas.is_empty() { kind.to_string() } else { format!("{kind} > {}", areas.replace(';', " > ")) };
            let mut item = Item::new(title, sub, "WindowsSettings", score, action);
            item.menu = vec![extra('\u{E8C8}', tr("Copy command (Ctrl+C)", "Copiar la orden (Ctrl+C)"), (b'C' as u16, true, false), Action::Copy(command.into()))];
            Some(item)
        })
        .collect();
    if lower.is_empty() {
        out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    }
    out
}

/// (short, long) names of the hives.
const HIVES: [(&str, &str); 5] = [("HKLM", "HKEY_LOCAL_MACHINE"), ("HKCU", "HKEY_CURRENT_USER"), ("HKCR", "HKEY_CLASSES_ROOT"), ("HKU", "HKEY_USERS"), ("HKCC", "HKEY_CURRENT_CONFIG")];

fn registry(search: &str, host: &dyn Host) -> Vec<Item> {
    let search = search.replace('/', "\\");
    // What follows `\\` filters the values of the key.
    let (key, value) = search.split_once("\\\\").map_or((search.as_str(), None), |(k, v)| (k, Some(v.to_lowercase())));
    let (root, path) = key.split_once('\\').unwrap_or((key, ""));
    let hive = HIVES.iter().find(|h| h.0.eq_ignore_ascii_case(root) || h.1.eq_ignore_ascii_case(root));
    let entry = |title: String, sub: String, full: &str, text: String| {
        let mut item = Item::new(title, sub, "reg", 0, Action::Regedit(full.into()));
        item.text = text;
        item.menu = vec![
            extra('\u{E8C8}', tr("Copy key name (Ctrl+C)", "Copiar el nombre de la clave (Ctrl+C)"), (b'C' as u16, true, false), Action::Copy(full.into())),
            extra('\u{E8A7}', tr("Open key in Registry Editor (Ctrl+Enter)", "Abrir la clave en el Editor del Registro (Ctrl+Intro)"), (13, true, false), Action::Regedit(full.into())),
        ];
        item
    };
    let Some(&(short, long)) = hive else {
        let lower = root.to_lowercase();
        return HIVES
            .iter()
            .filter(|h| h.0.to_lowercase().starts_with(&lower) || h.1.to_lowercase().starts_with(&lower))
            .map(|h| entry(h.1.into(), h.0.into(), h.1, format!("{}\\", h.0)))
            .collect();
    };
    let (mut parent, mut filter) = (path.trim_end_matches('\\'), "");
    // The last part is being typed unless the key it names exists.
    let mut found = host.registry(short, parent);
    if value.is_none() && !path.ends_with('\\') && !path.is_empty() {
        (parent, filter) = path.rsplit_once('\\').unwrap_or(("", path));
        found = host.registry(short, parent);
    }
    let Some((keys, values)) = found else { return vec![] };
    let at = |name: &str| if parent.is_empty() { name.to_string() } else { format!("{parent}\\{name}") };
    let full = |p: &str| if p.is_empty() { long.to_string() } else { format!("{long}\\{p}") };
    let mut out = vec![];
    if let Some(value) = value {
        for (name, data) in values.iter().filter(|v| v.0.to_lowercase().contains(&value)) {
            let shown = if name.is_empty() { tr("(Default)", "(Predeterminado)") } else { name };
            let mut item = entry(shown.to_string(), data.clone(), &full(parent), format!("{short}\\{}\\\\{name}", parent));
            item.menu.insert(0, extra('\u{F413}', tr("Copy value data (Ctrl+Shift+C)", "Copiar los datos del valor (Ctrl+Mayús+C)"), (b'C' as u16, true, true), Action::Copy(data.clone())));
            out.push(item);
        }
    } else {
        let filter = filter.to_lowercase();
        for name in keys.iter().filter(|k| k.to_lowercase().contains(&filter)).take(200) {
            let child = at(name);
            out.push(entry(name.clone(), full(&child), &full(&child), format!("{short}\\{child}\\")));
        }
        if filter.is_empty() && !values.is_empty() {
            let note = format!("{}: {}", tr("Values", "Valores"), values.len());
            out.insert(0, entry(full(parent), note, &full(parent), format!("{short}\\{parent}\\\\")));
        }
    }
    out
}

pub fn services(search: &str, all: &[Service]) -> Vec<Item> {
    all.iter()
        .filter_map(|s| {
            let score = matcher::score(search, &s.display).max(matcher::score(search, &s.name));
            if score == 0 && !search.is_empty() {
                return None;
            }
            let state = if s.running { tr("Running", "En ejecución") } else { tr("Stopped", "Detenido") };
            let start = match s.start {
                2 => tr("Automatic", "Automático"),
                4 => tr("Disabled", "Deshabilitado"),
                _ => tr("Manual", "Manual"),
            };
            let sub = format!("{}: {state} - {}: {start} - {}: {}", tr("Status", "Estado"), tr("Startup", "Inicio"), tr("Name", "Nombre"), s.name);
            // `net` waits for the service; only it runs elevated.
            let net = |what: String| Action::Open { file: "cmd.exe".into(), args: format!("/c {what}"), dir: String::new(), verb: Verb::Admin, hidden: true };
            let manage = Action::run("mmc.exe", "services.msc", Verb::Open);
            let mut item = Item::new(s.display.clone(), sub, "service", score, manage.clone());
            item.menu = if s.running {
                vec![
                    extra('\u{E71A}', tr("Stop (Ctrl+Enter)", "Detener (Ctrl+Intro)"), (13, true, false), net(format!("net stop \"{}\"", s.name))),
                    extra('\u{E72C}', tr("Restart (Ctrl+R)", "Reiniciar (Ctrl+R)"), (b'R' as u16, true, false), net(format!("net stop \"{0}\" && net start \"{0}\"", s.name))),
                ]
            } else {
                vec![extra('\u{EDB5}', tr("Start (Ctrl+Enter)", "Iniciar (Ctrl+Intro)"), (13, true, false), net(format!("net start \"{}\"", s.name)))]
            };
            item.menu.push(extra('\u{E8A7}', tr("Open services (Ctrl+O)", "Abrir los servicios (Ctrl+O)"), (b'O' as u16, true, false), manage));
            Some(item)
        })
        .collect()
}

