//! The plugins of PowerToys Run that others make: .NET libraries in `PowerToys Run\Plugins`, the folder PowerToys
//! uses. They run in a process of their own (`plugins/Host`, in C#), started only if there are some, which is
//! asked in lines of JSON. The .NET they need is the computer's, or else it is fetched from Microsoft once.
use super::{Action, Config, Extra, Icon, Item, KEY, Query, values};
use crate::{app::{log_err, log_folder, tr}, settings::Store};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
};
use windows::{
    Win32::{Foundation::*, System::{LibraryLoader::*, Threading::{CREATE_NO_WINDOW, SetEvent}}, UI::WindowsAndMessaging::AllowSetForegroundWindow},
    core::{PCWSTR, s},
};

pub const FLAG: &str = "--run-plugins";
/// Beside the log.
pub const FOLDER: &str = "Plugins";
/// The host and its libraries, packed by `build.rs`.
#[cfg(embedded_plugins)]
static HOST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/plugins.z"));
#[cfg(not(embedded_plugins))]
static HOST: &[u8] = &[];
const HOST_DLL: &str = "ToysRust.Plugins.dll";
const DOTNET: &str = "11.0.1";
/// Plugins made for the PowerToys of today ask for this one or an older one.
const MAJOR: u32 = 11;
const FRAMEWORKS: [&str; 2] = ["Microsoft.NETCore.App", "Microsoft.WindowsDesktop.App"];

/// Something to fetch: address and SHA-256. They are Microsoft's own files of .NET, and never any other.
type Part = (&'static str, &'static str);
#[cfg(not(target_arch = "aarch64"))]
const RUNTIME: [Part; 2] = [
    ("https://builds.dotnet.microsoft.com/dotnet/Runtime/11.0.1/dotnet-runtime-11.0.1-win-x64.zip", "bfe4e37c36ec692183fa8e7a3d5fa623b644f46182a823fc6744c1f8bbe6f91b"),
    ("https://builds.dotnet.microsoft.com/dotnet/WindowsDesktop/11.0.1/windowsdesktop-runtime-11.0.1-win-x64.zip", "e84da64b70ea4d86eac06f8b85b778d0c21e7d38950f69318cd91d1692fca125"),
];
#[cfg(target_arch = "aarch64")]
const RUNTIME: [Part; 2] = [
    ("https://builds.dotnet.microsoft.com/dotnet/Runtime/11.0.1/dotnet-runtime-11.0.1-win-arm64.zip", "f8a2443620f0c03411790c0b00c4f7da7cf60dcd51d5b0fbca2b54708e74b57b"),
    ("https://builds.dotnet.microsoft.com/dotnet/WindowsDesktop/11.0.1/windowsdesktop-runtime-11.0.1-win-arm64.zip", "84ac20933100015e9ba16002427315ba84340a5c6c46044da65da6d95d8d14ce"),
];
/// .NET's view of Windows, 27 MB that PowerToys carries along.
const WINDOWS: Part = ("https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.net.ref/10.0.26100.87/microsoft.windows.sdk.net.ref.10.0.26100.87.nupkg", "2c1c57cae573ebca97f41cd257650161d5e610c009ddbd99cfc0774af01f0663");
const WINDOWS_DLL: &str = "Microsoft.Windows.SDK.NET.dll";

/// Whether this copy of the program can run them: the ones built by hand may lack the host.
pub fn supported() -> bool {
    !HOST.is_empty() || cfg!(test)
}

// ---- the plugins in the folder ----------------------------------------------

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Outside {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub website: String,
    pub keyword: String,
    pub global: bool,
    pub on: bool,
    pub dir: PathBuf,
    pub dark: String,
    pub light: String,
}

impl Outside {
    /// What `plugin.json` says, if it is one that PowerToys would load.
    fn read(dir: &Path) -> Option<Self> {
        let text = fs::read_to_string(dir.join("plugin.json")).ok()?;
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let word = |k: &str| v[k].as_str().unwrap_or_default().trim().to_string();
        let file = |k: &str| (!word(k).is_empty()).then(|| dir.join(word(k)).to_string_lossy().replace('/', "\\"));
        let (dark, light) = (file("IcoPathDark")?, file("IcoPathLight")?);
        let ours = word("ID").is_empty() || super::PLUGINS.iter().any(|p| p.guid.eq_ignore_ascii_case(&word("ID")));
        if ours || !word("Language").eq_ignore_ascii_case("csharp") || !Path::new(&file("ExecuteFileName")?).is_file() {
            return None;
        }
        let on = !v["Disabled"].as_bool().unwrap_or(false);
        Some(Self { id: word("ID"), name: word("Name"), author: word("Author"), version: word("Version"), website: word("Website"), keyword: word("ActionKeyword"), global: v["IsGlobal"].as_bool().unwrap_or(false), on, dir: dir.into(), dark, light })
    }

    /// What the settings show under the name.
    pub fn about(&self) -> String {
        [self.author.as_str(), self.version.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    pub fn icon(&self, dark: bool) -> Icon {
        Icon::File(if dark { self.dark.clone() } else { self.light.clone() })
    }

    /// Its entry in the settings, as PowerToys writes it.
    fn entry(&self) -> Value {
        json!({"Id": self.id, "Name": self.name, "Description": "", "Version": self.version, "Author": self.author, "Website": self.website, "Disabled": !self.on, "EnabledPolicyUiState": -1, "IsGlobal": self.global, "ActionKeyword": self.keyword, "WeightBoost": 0, "IconPathDark": self.dark, "IconPathLight": self.light, "AdditionalOptions": []})
    }
}

pub fn folder(root: &Path) -> PathBuf {
    root.join(KEY).join("Plugins")
}

/// The numbers of a version, to compare it.
fn numbers(version: &str) -> Vec<u32> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

/// What is in the folder, by name; of two copies of one, the newest.
pub fn found(root: &Path) -> Vec<Outside> {
    if !supported() {
        return vec![];
    }
    let mut all: Vec<Outside> = fs::read_dir(folder(root)).into_iter().flatten().flatten().filter_map(|d| Outside::read(&d.path())).collect();
    all.sort_by_cached_key(|p| std::cmp::Reverse(numbers(&p.version)));
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| seen.insert(p.id.to_lowercase()));
    all.sort_by_cached_key(|p| p.name.to_lowercase());
    all
}

pub fn entry<'a>(doc: &'a Value, p: &Outside) -> Option<&'a Value> {
    doc["plugins"].as_array()?.iter().find(|e| e["Id"].as_str().is_some_and(|id| id.eq_ignore_ascii_case(&p.id)))
}

/// Changes the entry of a plugin in the settings, which it gets if it had none.
pub fn change(doc: &mut Value, p: &Outside, change: impl FnOnce(&mut Value)) {
    super::complete(doc);
    if entry(doc, p).is_none() {
        doc["plugins"].as_array_mut().unwrap().push(p.entry());
    }
    let all = doc["plugins"].as_array_mut().unwrap();
    change(all.iter_mut().find(|e| e["Id"].as_str().is_some_and(|id| id.eq_ignore_ascii_case(&p.id))).unwrap());
}

/// Puts the plugins of a .zip, as their authors publish them, in the folder. Returns their names.
pub fn add(root: &Path, zip: &Path) -> Result<Vec<String>, String> {
    let bad = || tr("There is no PowerToys Run plugin in that file.", "En ese archivo no hay ningún complemento de PowerToys Run.").to_string();
    let work = folder(root).with_file_name("Plugins.new");
    let _ = fs::remove_dir_all(&work);
    let done = (|| {
        unpack(zip, &work)?;
        let mut names = vec![];
        for from in plugins_in(&work, 3) {
            let Some(p) = Outside::read(&from) else { continue };
            // Where the last version is, if there is one.
            let to = found(root).into_iter().find(|o| o.id.eq_ignore_ascii_case(&p.id)).map(|o| o.dir);
            let to = to.unwrap_or_else(|| folder(root).join(if from == work { zip.file_stem() } else { from.file_name() }.unwrap_or_default()));
            let old = to.with_extension("old");
            let text = |e: std::io::Error| e.to_string();
            fs::create_dir_all(folder(root)).map_err(text)?;
            let _ = fs::remove_dir_all(&old);
            if to.exists() {
                // The process of the plugins may be still closing.
                let mut tries = 0;
                while let Err(e) = fs::rename(&to, &old) {
                    tries += 1;
                    if tries > 20 {
                        return Err(text(e));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
            if let Err(e) = fs::rename(&from, &to) {
                let _ = fs::rename(&old, &to);
                return Err(e.to_string());
            }
            let _ = fs::remove_dir_all(&old);
            names.push(p.name);
            if from == work {
                break;
            }
        }
        if names.is_empty() { Err(bad()) } else { Ok(names) }
    })();
    let _ = fs::remove_dir_all(&work);
    done
}

/// The folders with a `plugin.json`, up to `depth` levels down.
fn plugins_in(dir: &Path, depth: u32) -> Vec<PathBuf> {
    if dir.join("plugin.json").is_file() {
        return vec![dir.into()];
    }
    let inside = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| depth > 0 && p.is_dir());
    inside.flat_map(|p| plugins_in(&p, depth - 1)).collect()
}

// ---- what they need -----------------------------------------------------------

/// Unpacks a .zip with the `tar` of Windows, which refuses names that leave the folder.
fn unpack(zip: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\tar.exe");
    let done = Command::new(tar).arg("-xf").arg(zip).arg("-C").arg(to).creation_flags(CREATE_NO_WINDOW.0).output().map_err(|e| e.to_string())?;
    if done.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_string()) }
}

/// The newest version from `MAJOR` on of the framework in this .NET.
fn has(dotnet: &Path) -> bool {
    FRAMEWORKS.iter().all(|f| fs::read_dir(dotnet.join("shared").join(f)).into_iter().flatten().flatten().any(|d| numbers(&d.file_name().to_string_lossy()).first() >= Some(&MAJOR)))
        && dotnet.join(r"host\fxr").is_dir()
}

/// (folder of the host, folder of .NET), if both are ready.
fn ready(base: &Path) -> Option<(PathBuf, PathBuf)> {
    let host = base.join(format!("host-{}", env!("CARGO_PKG_VERSION")));
    let installed = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join("dotnet");
    let dotnet = [installed, base.join(format!("dotnet-{DOTNET}"))].into_iter().find(|d| has(d))?;
    (host.join(WINDOWS_DLL).is_file() && fresh(&host)).then_some((host, dotnet))
}

/// The host in the program: name, length and content of each file.
fn packed() -> Vec<(String, Vec<u8>)> {
    let all = miniz_oxide::inflate::decompress_to_vec(HOST).unwrap_or_default();
    let (mut at, mut out) = (&all[..], vec![]);
    while let Some((n, rest)) = at.split_first_chunk::<4>() {
        let Some((name, rest)) = rest.split_at_checked(u32::from_le_bytes(*n) as usize) else { break };
        let Some((n, rest)) = rest.split_first_chunk::<4>() else { break };
        let Some((data, rest)) = rest.split_at_checked(u32::from_le_bytes(*n) as usize) else { break };
        out.push((String::from_utf8_lossy(name).into_owned(), data.to_vec()));
        at = rest;
    }
    out
}

/// Whether the files there are the ones in this program: a trial has the same version as the one before.
fn fresh(host: &Path) -> bool {
    fs::read(host.join("of")).is_ok_and(|b| b == HOST.len().to_le_bytes().iter().chain(&HOST[HOST.len().saturating_sub(16)..]).copied().collect::<Vec<u8>>())
}

/// Leaves everything ready, fetching what is missing. Slow: for a thread.
fn prepare(base: &Path) -> Result<(PathBuf, PathBuf), String> {
    let text = |e: std::io::Error| e.to_string();
    fs::create_dir_all(base).map_err(text)?;
    let fetch = |(url, sha256): Part, to: &Path| {
        let file = base.join("part.zip");
        let bytes = crate::update::fetch(url, sha256)?;
        fs::write(&file, bytes).map_err(text)?;
        let done = unpack(&file, to);
        let _ = fs::remove_file(&file);
        done
    };
    if let Some(found) = ready(base) {
        return Ok(found);
    }
    let host = base.join(format!("host-{}", env!("CARGO_PKG_VERSION")));
    let windows = host.join(WINDOWS_DLL);
    fs::create_dir_all(&host).map_err(text)?;
    if !windows.is_file() {
        let new = base.join("windows.new");
        let _ = fs::remove_dir_all(&new);
        fetch(WINDOWS, &new)?;
        let lib = new.join("lib");
        let newest = fs::read_dir(&lib).map_err(text)?.flatten().map(|d| d.path().join(WINDOWS_DLL)).filter(|p| p.is_file()).max();
        fs::rename(newest.ok_or("no Windows library in the package")?, &windows).map_err(text)?;
        let _ = fs::remove_dir_all(&new);
    }
    for (name, data) in packed() {
        fs::write(host.join(name), data).map_err(text)?;
    }
    fs::write(host.join("of"), HOST.len().to_le_bytes().iter().chain(&HOST[HOST.len().saturating_sub(16)..]).copied().collect::<Vec<u8>>()).map_err(text)?;
    if ready(base).is_none() {
        // Under another name until it is whole.
        let (new, whole) = (base.join("dotnet.new"), base.join(format!("dotnet-{DOTNET}")));
        let _ = fs::remove_dir_all(&new);
        let _ = fs::remove_dir_all(&whole);
        for part in RUNTIME {
            fetch(part, &new)?;
        }
        fs::rename(&new, &whole).map_err(text)?;
    }
    // What older versions of the program left.
    for old in fs::read_dir(base).map_err(text)?.flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        if name.starts_with("host-") && old.path() != host || name.starts_with("dotnet-") && name != format!("dotnet-{DOTNET}") {
            let _ = fs::remove_dir_all(old.path());
        }
    }
    ready(base).ok_or_else(|| "the plugins' files are incomplete".into())
}

/// The process of the plugins: starts .NET in it, with `args` the folder of the host and that of .NET.
pub fn host(args: &[PathBuf]) -> Result<i32, String> {
    let [host, dotnet] = args else { return Err("wrong arguments".into()) };
    let newest = fs::read_dir(dotnet.join(r"host\fxr")).map_err(|e| e.to_string())?.flatten().map(|d| d.path()).max_by_key(|p| numbers(&p.file_name().unwrap_or_default().to_string_lossy()));
    let wide = |p: &Path| crate::sys::wide(&p.to_string_lossy());
    let library = wide(&newest.ok_or("no .NET")?.join("hostfxr.dll"));
    let (exe, dotnet, dll) = (wide(&std::env::current_exe().map_err(|e| e.to_string())?), wide(dotnet), wide(&host.join(HOST_DLL)));
    #[repr(C)]
    struct Parameters(usize, *const u16, *const u16);
    type Initialize = unsafe extern "C" fn(i32, *const *const u16, *const Parameters, *mut *mut std::ffi::c_void) -> i32;
    type Run = unsafe extern "C" fn(*mut std::ffi::c_void) -> i32;
    unsafe {
        let module = LoadLibraryExW(PCWSTR(library.as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH).map_err(|e| e.to_string())?;
        let (Some(initialize), Some(run)) = (GetProcAddress(module, s!("hostfxr_initialize_for_dotnet_command_line")), GetProcAddress(module, s!("hostfxr_run_app"))) else { return Err("another hostfxr".into()) };
        type Found = unsafe extern "system" fn() -> isize;
        let (initialize, run) = (std::mem::transmute::<Found, Initialize>(initialize), std::mem::transmute::<Found, Run>(run));
        let (mut handle, argv) = (std::ptr::null_mut(), [dll.as_ptr()]);
        let r = initialize(1, argv.as_ptr(), &Parameters(size_of::<Parameters>(), exe.as_ptr(), dotnet.as_ptr()), &mut handle);
        if r < 0 || handle.is_null() {
            return Err(format!(".NET did not start: {r:#x}"));
        }
        Ok(run(handle))
    }
}

// ---- questions and answers -------------------------------------------------------

enum Heard {
    /// Everything is there to start, or why not.
    Prepared(Result<(PathBuf, PathBuf), String>),
    Line(u32, Value),
    Gone(u32),
}

/// What the launcher has to do about what a plugin asked.
#[derive(Debug, PartialEq)]
pub enum Wish {
    /// There are new results.
    Search,
    Query(String),
    Hide,
    Notify(String, String),
}

#[derive(Default)]
struct Answer {
    n: u32,
    text: String,
    /// Asked for the quick results and for the slow ones.
    asked: [bool; 2],
    items: [Option<Vec<Item>>; 2],
    /// Those of what was typed before, seen until there are new ones.
    before: Vec<Item>,
}

impl Answer {
    /// The slow results take the place of the quick ones.
    fn shown(&self) -> &Vec<Item> {
        self.items[1].as_ref().or(self.items[0].as_ref()).unwrap_or(&self.before)
    }
}

struct Link {
    child: Child,
    input: ChildStdin,
}

#[derive(Default, PartialEq)]
enum State {
    #[default]
    Off,
    Preparing,
    On,
    Failed(String),
}

#[derive(Default)]
pub struct Community {
    plugins: RefCell<Vec<Outside>>,
    /// The entries of the settings the plugins have been given, by id.
    entries: RefCell<HashMap<String, Value>>,
    state: RefCell<State>,
    link: RefCell<Option<Link>>,
    /// Which process the lines are of: those of the last one do not count.
    turn: Cell<u32>,
    /// Those that have started, and whether they have slow results; or have not.
    opened: RefCell<HashMap<String, Option<bool>>>,
    answers: RefCell<HashMap<String, Answer>>,
    count: Cell<u32>,
    failures: Cell<u32>,
    dark: Cell<bool>,
    channel: RefCell<Option<(mpsc::Sender<Heard>, mpsc::Receiver<Heard>)>>,
    wake: Cell<isize>,
}

impl Community {
    /// From now on `event` is set when there is something to hear.
    pub fn wake_with(&self, event: isize) {
        self.wake.set(event);
        *self.channel.borrow_mut() = Some(mpsc::channel());
    }

    /// Starts, tells or stops the plugins, by the settings and what is in the folder now.
    pub fn sync(&self, root: &Path, doc: &Value, cfg: &Config, dark: bool) {
        if self.channel.borrow().is_none() {
            return;
        }
        let wanted: Vec<Outside> = cfg.others.iter().zip(&cfg.plugins[super::PLUGINS.len()..]).filter(|p| p.1.on).map(|p| p.0.clone()).collect();
        let entries: HashMap<String, Value> = wanted.iter().map(|p| (p.id.clone(), entry(doc, p).cloned().unwrap_or_else(|| p.entry()))).collect();
        let same = *self.plugins.borrow() == wanted;
        if same && *self.state.borrow() == State::On {
            if self.dark.replace(dark) != dark {
                self.say(&json!({"do": "theme", "dark": dark}));
            }
            for (id, e) in &entries {
                if self.entries.borrow().get(id) != Some(e) {
                    self.say(&json!({"do": "settings", "id": id, "entry": e}));
                }
            }
            *self.entries.borrow_mut() = entries;
            return;
        }
        if !same {
            self.stop();
            self.failures.set(0);
        }
        self.dark.set(dark);
        (*self.plugins.borrow_mut(), *self.entries.borrow_mut()) = (wanted, entries);
        if self.plugins.borrow().is_empty() || *self.state.borrow() == State::Preparing {
            return;
        }
        let Some(base) = log_folder().map(|f| f.join(FOLDER)) else { return };
        if let Some((host, dotnet)) = ready(&base) {
            return self.start(root, &host, &dotnet);
        }
        *self.state.borrow_mut() = State::Preparing;
        let Some(send) = self.channel.borrow().as_ref().map(|c| c.0.clone()) else { return };
        let wake = self.wake.get();
        std::thread::spawn(move || {
            let _ = send.send(Heard::Prepared(prepare(&base)));
            set(wake);
        });
    }

    fn start(&self, root: &Path, host: &Path, dotnet: &Path) {
        self.stop();
        let (Ok(exe), Some(send)) = (std::env::current_exe(), self.channel.borrow().as_ref().map(|c| c.0.clone())) else { return };
        let child = Command::new(exe).arg(FLAG).arg(host).arg(dotnet).env("TOYSRUST_RUN_DATA", root.join(KEY)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                *self.state.borrow_mut() = State::Failed(e.to_string());
                return log_err("start the plugins", Err(e));
            }
        };
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return };
        let (turn, wake) = (self.turn.get(), self.wake.get());
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str(&line) {
                    let _ = send.send(Heard::Line(turn, v));
                    set(wake);
                }
            }
            let _ = send.send(Heard::Gone(turn));
            set(wake);
        });
        *self.link.borrow_mut() = Some(Link { child, input });
        *self.state.borrow_mut() = State::On;
        let entries = self.entries.borrow();
        let plugins: Vec<Value> = self.plugins.borrow().iter().map(|p| json!({"id": p.id, "dir": p.dir.to_string_lossy(), "entry": entries.get(&p.id)})).collect();
        self.say(&json!({"do": "open", "dark": self.dark.get(), "plugins": plugins}));
    }

    /// The process saves what it has to and leaves when its input ends.
    fn stop(&self) {
        self.turn.set(self.turn.get() + 1);
        *self.link.borrow_mut() = None;
        *self.state.borrow_mut() = State::Off;
        self.opened.borrow_mut().clear();
        self.answers.borrow_mut().clear();
    }

    fn say(&self, v: &Value) {
        if let Some(link) = &mut *self.link.borrow_mut() {
            // If it is gone, its output ends too, and that is seen to.
            let _ = writeln!(link.input, "{v}");
        }
    }

    /// The results known by now. What is not is asked, the slow ones only if `slow`.
    pub fn ask(&self, p: &Outside, q: &Query, slow: bool) -> Vec<Item> {
        let note = |title: String, sub: String| {
            // Said only to whom calls the plugin.
            if q.keyword.is_empty() { vec![] } else { vec![Item { icon: p.icon(self.dark.get()), fixed: true, text: format!("{} ", q.search), ..Item::new(title, sub, "", 0, Action::None) }] }
        };
        match &*self.state.borrow() {
            State::Preparing => return note(tr("Preparing the plugins…", "Preparando los complementos…").into(), tr("ToysRust is downloading .NET from Microsoft, only this time", "ToysRust está descargando .NET de Microsoft, solo esta vez").into()),
            State::Failed(e) => return note(tr("The plugins could not be started", "No se pudieron iniciar los complementos").into(), e.clone()),
            _ => {}
        }
        let slowly = match self.opened.borrow().get(&p.id) {
            None => return vec![],
            Some(None) => return note(format!("{} {}", p.name, p.version), tr("This plugin could not be started. There may be a newer version of it.", "No se pudo iniciar este complemento. Puede que haya una versión más nueva.").into()),
            Some(Some(slowly)) => *slowly,
        };
        let mut answers = self.answers.borrow_mut();
        let a = answers.entry(p.id.clone()).or_default();
        let text = format!("{}\0{}", q.keyword, q.raw);
        if a.text != text {
            self.count.set(self.count.get() + 1);
            let same = !q.keyword.is_empty() && a.text.split('\0').next() == Some(&q.keyword);
            let before = if same { a.shown().clone() } else { vec![] };
            *a = Answer { n: self.count.get(), text, before, ..Default::default() };
        }
        for (i, due) in [true, slow && slowly].into_iter().enumerate() {
            if due && !std::mem::replace(&mut a.asked[i], true) {
                self.say(&json!({"do": "ask", "n": a.n, "id": p.id, "text": q.raw, "keyword": q.keyword, "slow": i == 1}));
            }
        }
        a.shown().clone()
    }

    /// The next time everything is asked again.
    pub fn forget(&self) {
        self.answers.borrow_mut().clear();
    }

    /// Runs what was chosen. Whether the launcher hides is told later.
    pub fn act(&self, id: &str, (n, slow): (u32, bool), at: usize, button: i32) {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        // One of what was typed before is only there to be seen.
        if self.answers.borrow().get(id).is_none_or(|a| a.n != n) {
            return;
        }
        if let Some(link) = &*self.link.borrow() {
            // What it opens may come to the front.
            let _ = unsafe { AllowSetForegroundWindow(link.child.id()) };
        }
        let down = crate::sys::is_down;
        self.say(&json!({"do": "act", "id": id, "n": n, "slow": slow, "at": at, "button": button, "ctrl": down(VK_CONTROL), "shift": down(VK_SHIFT), "alt": down(VK_MENU)}));
    }

    /// Takes in what has been heard.
    pub fn poll(&self, root: &Path) -> Vec<Wish> {
        let heard: Vec<Heard> = self.channel.borrow().iter().flat_map(|c| c.1.try_iter()).collect();
        let mut wishes = vec![];
        for h in heard {
            match h {
                Heard::Prepared(Ok((host, dotnet))) => {
                    if !self.plugins.borrow().is_empty() {
                        self.start(root, &host, &dotnet);
                    }
                    wishes.push(Wish::Search);
                }
                Heard::Prepared(Err(e)) => {
                    log_err("prepare the plugins", Err(&e));
                    *self.state.borrow_mut() = State::Failed(e);
                    wishes.push(Wish::Search);
                }
                Heard::Line(turn, v) if turn == self.turn.get() => wishes.extend(self.hear(root, &v)),
                Heard::Gone(turn) if turn == self.turn.get() => {
                    // A plugin took the process down: once more, and then it stays off until something changes.
                    self.stop();
                    self.failures.set(self.failures.get() + 1);
                    log_err("run the plugins", Err("their process ended"));
                    if self.failures.get() > 2 {
                        *self.state.borrow_mut() = State::Failed(tr("One of them closed unexpectedly", "Uno de ellos se cerró de forma inesperada").into());
                    } else if let Some((host, dotnet)) = log_folder().and_then(|f| ready(&f.join(FOLDER))) {
                        self.start(root, &host, &dotnet);
                    }
                }
                _ => {}
            }
        }
        wishes
    }

    fn hear(&self, root: &Path, v: &Value) -> Option<Wish> {
        let word = |k: &str| v[k].as_str().map(str::to_string);
        if let Some(id) = word("opened") {
            let plugin = self.plugins.borrow().iter().find(|p| p.id.eq_ignore_ascii_case(&id)).cloned()?;
            self.opened.borrow_mut().insert(plugin.id.clone(), v["ok"].as_bool().filter(|ok| *ok).map(|_| v["slow"] == true));
            if let Some(options) = v["options"].as_array() {
                self.keep(root, &plugin, options);
            }
            return Some(Wish::Search);
        }
        if let Some(text) = word("query") {
            return Some(Wish::Query(text));
        }
        if let Some(title) = word("notify") {
            return Some(Wish::Notify(title, word("more").unwrap_or_default()));
        }
        if v["acted"] == true {
            return (v["hide"] == true).then_some(Wish::Hide);
        }
        let mut answers = self.answers.borrow_mut();
        let a = answers.get_mut(v["id"].as_str()?).filter(|a| v["n"] == a.n)?;
        let slow = v["slow"] == true;
        let plugins = self.plugins.borrow();
        let plugin = plugins.iter().find(|p| v["id"] == p.id)?;
        a.items[slow as usize] = Some(v["items"].as_array()?.iter().enumerate().map(|(i, r)| item(plugin, self.dark.get(), (a.n, slow), i, r)).collect());
        Some(Wish::Search)
    }

    /// The options a plugin has are only known once it runs: they are written for the settings to show them.
    fn keep(&self, root: &Path, p: &Outside, options: &[Value]) {
        let path = Store { root: root.into() }.module_path(KEY);
        let doc = Store::read(&path).unwrap_or_default();
        let as_it_is = entry(&doc, p).is_some_and(|e| e["AdditionalOptions"].as_array().is_some_and(|a| a == options) && e["Version"] == p.version);
        if as_it_is {
            return;
        }
        let saved = Store::update(&path, |doc| {
            change(doc, p, |e| {
                for (k, v) in p.entry().as_object().unwrap() {
                    if matches!(k.as_str(), "Name" | "Version" | "Author" | "Website" | "IconPathDark" | "IconPathLight") {
                        e[k] = v.clone();
                    }
                }
                e["AdditionalOptions"] = json!(options);
                self.entries.borrow_mut().insert(p.id.clone(), e.clone());
            });
        });
        log_err("write the settings", saved);
    }
}

fn set(event: isize) {
    let _ = unsafe { SetEvent(HANDLE(event as *mut _)) };
}

/// A result as the host tells it.
fn item(p: &Outside, dark: bool, answer: (u32, bool), at: usize, r: &Value) -> Item {
    let word = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let act = |button: i32| Action::Community { id: p.id.clone(), answer, at, button };
    let icon = match (r["icon"].as_str(), r["png"].as_str().and_then(values::unbase64)) {
        (_, Some(png)) => Icon::Png(png.into()),
        (Some(path), _) => {
            let picture = Path::new(path).extension().is_some_and(|x| ["png", "ico", "jpg", "jpeg", "bmp", "gif"].iter().any(|e| x.eq_ignore_ascii_case(e)));
            if picture { Icon::File(path.replace('/', "\\")) } else { Icon::Shell(path.into()) }
        }
        _ => p.icon(dark),
    };
    let menu = r["menu"].as_array().into_iter().flatten().enumerate().map(|(k, m)| Extra {
        glyph: m["glyph"].as_str().and_then(|g| g.chars().next()).unwrap_or('\u{E712}'),
        title: word(&m["title"]).into(),
        // The launcher's own keys have no Alt nor Win.
        key: if m["other"] == true { (0, false, false) } else { (m["key"].as_u64().unwrap_or(0) as u16, m["ctrl"] == true, m["shift"] == true) },
        action: act(k as i32),
    });
    let score = r["score"].as_i64().unwrap_or(0).clamp(-1_000_000, 1_000_000) as i32;
    let title = word(&r["title"]);
    let at_letters: Vec<usize> = r["marks"].as_array().into_iter().flatten().filter_map(|m| m.as_u64().map(|m| m as usize)).filter(|m| *m < title.chars().count()).collect();
    let marks = super::matcher::runs(&title, &at_letters);
    Item { icon, menu: menu.collect(), text: word(&r["text"]), fixed: r["fixed"] == true, marks, ..Item::new(title, word(&r["sub"]), "", score, act(-1)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin's folder with nothing that runs.
    fn put(root: &Path, dir: &str, id: &str, version: &str) -> PathBuf {
        let dir = folder(root).join(dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.dll"), "").unwrap();
        fs::write(dir.join("plugin.json"), format!("\u{feff}{{\"ID\": \"{id}\", \"ActionKeyword\": \"zz\", \"IsGlobal\": false, \"Name\": \"Zed\", \"Author\": \"Ada\", \"Version\": \"{version}\", \"Language\": \"csharp\", \"ExecuteFileName\": \"a.dll\", \"IcoPathDark\": \"Images\\\\d.png\", \"IcoPathLight\": \"Images/l.png\"}}")).unwrap();
        dir
    }

    fn temp(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("toysrust-community-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn the_plugins_of_the_folder_are_routed_and_ranked() {
        let root = temp("found");
        put(&root, "New", "AB", "1.10.0");
        put(&root, "Old", "ab", "1.9.0");
        // One of ours, by its id, is not loaded twice.
        put(&root, "Calculator", super::super::PLUGINS[0].guid, "9");
        let all = found(&root);
        assert_eq!(all.iter().map(|p| (p.id.as_str(), p.version.as_str())).collect::<Vec<_>>(), [("AB", "1.10.0")]);
        assert!(all[0].light.ends_with(r"New\Images\l.png") && all[0].about() == "Ada · 1.10.0");
        let mut doc = json!({});
        change(&mut doc, &all[0], |e| e["ActionKeyword"] = json!("yy"));
        let cfg = Config::with(&doc, all);
        let n = super::super::PLUGINS.len();
        assert_eq!(super::super::route("yy hi", &cfg).iter().map(|r| (r.0, r.1.search.as_str())).collect::<Vec<_>>(), [(n, "hi")]);
        assert!(cfg.name(n) == "Zed" && !super::super::route("hi", &cfg).iter().any(|r| r.0 == n));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn answers_become_results_only_if_they_are_of_what_is_typed() {
        let c = Community::default();
        let p = Outside { id: "AB".into(), name: "Zed".into(), dark: r"C:\d.png".into(), ..Default::default() };
        c.plugins.borrow_mut().push(p.clone());
        let q = |t: &str| Query { raw: format!("zz {t}"), keyword: "zz".into(), search: t.into() };
        assert!(c.ask(&p, &q("a"), true).is_empty(), "it has not started");
        c.opened.borrow_mut().insert("AB".into(), Some(true));
        assert!(c.ask(&p, &q("a"), false).is_empty());
        let answer = |n: u32, slow: bool| json!({"n": n, "id": "AB", "slow": slow, "items": [{"title": "One", "sub": "s", "icon": r"C:\x.exe", "score": 5, "text": "zz One", "marks": [0, 1], "menu": [{"title": "Copy", "glyph": "\u{E8C8}", "key": 67, "ctrl": true, "shift": false, "other": false}]}]});
        assert_eq!(c.hear(Path::new(""), &answer(7, false)), None, "of another question");
        assert_eq!(c.hear(Path::new(""), &answer(1, false)), Some(Wish::Search));
        assert_eq!(c.hear(Path::new(""), &answer(1, true)), Some(Wish::Search));
        let items = c.ask(&p, &q("a"), true);
        assert_eq!((items.len(), &items[0].icon, items[0].marks.as_slice()), (1, &Icon::Shell(r"C:\x.exe".into()), &[(0, 2)][..]));
        assert_eq!(items[0].menu[0].action, Action::Community { id: "AB".into(), answer: (1, true), at: 0, button: 0 });
        assert_eq!(c.ask(&p, &q("b"), true).len(), 1, "those of before stay");
        c.hear(Path::new(""), &json!({"n": 2, "id": "AB", "slow": false, "items": []}));
        assert!(c.ask(&p, &q("b"), true).is_empty());
        assert_eq!(c.hear(Path::new(""), &json!({"acted": true, "hide": true})), Some(Wish::Hide));
        c.opened.borrow_mut().insert("AB".into(), None);
        assert!(c.ask(&p, &q("b"), true)[0].sub.contains("could not be started"));
    }

    #[test]
    fn a_zip_becomes_a_plugin_and_replaces_the_last_version() {
        let (root, made) = (temp("zip"), temp("zip-made"));
        let last = put(&root, "Mine", "AB", "1.0");
        let new = put(&made, "Zed", "AB", "2.0");
        let zip = made.join("Zed-2.0.zip");
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\tar.exe");
        assert!(Command::new(tar).args(["-a", "-cf"]).arg(&zip).arg("-C").arg(new.parent().unwrap()).arg("Zed").status().unwrap().success());
        assert_eq!(add(&root, &zip), Ok(vec!["Zed".to_string()]));
        assert_eq!(found(&root).iter().map(|p| (p.dir.clone(), p.version.clone())).collect::<Vec<_>>(), [(last, "2.0".to_string())]);
        fs::write(&zip, "nothing").unwrap();
        assert!(add(&root, &zip).is_err());
        assert_eq!(fs::read_dir(root.join(KEY)).unwrap().count(), 1, "nothing is left behind");
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(made).unwrap();
    }
}
