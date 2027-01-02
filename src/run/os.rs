//! The real computer: what the plugins ask about it, and what a chosen result does to it.
use super::{Action, Item, KEY, Query, community::{Community, Outside}, Power, Verb, adapters, com, everything, later::Later, network::Adapter, onenote, plugins::*, sqlite, vscode, terminal::Terminal, timedate::{Moment, moment}};
use crate::{app::{log_err, tr}, settings::Store, sys, ui::gfx::Image, win, workspaces::desktop};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashSet, path::{Path, PathBuf}, rc::Rc};
use windows::{
    Win32::{
        Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
        Foundation::*,
        Globalization::*,
        Graphics::Dwm::DWMWA_CLOAKED,
        System::{Com::*, Diagnostics::ToolHelp::*, Power::SetSuspendState, Registry::*, Services::*, Shutdown::LockWorkStation, SystemInformation::*, Threading::*, Time::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

pub struct System {
    /// The settings folder.
    pub root: PathBuf,
    pub apps: RefCell<Rc<Vec<App>>>,
    pub later: Later,
    /// What is asked of network folders: a slow or missing server must not freeze the window.
    pub far: Later,
    pub community: Community,
}

/// `DRIVE_REMOTE`, which the bindings lack.
const REMOTE: u32 = 4;

/// Whether a path is on another computer.
fn is_far(path: &str) -> bool {
    let b = path.as_bytes();
    if path.starts_with("\\\\") {
        return !path.starts_with(r"\\?\") && !path.starts_with(r"\\.\");
    }
    b.get(1) == Some(&b':') && b[0].is_ascii_alphabetic() && unsafe { GetDriveTypeW(PCWSTR(sys::wide(&format!("{}\\", &path[..2])).as_ptr())) } == REMOTE
}

fn entries(dir: &str) -> Option<Vec<(String, bool)>> {
    use std::os::windows::fs::MetadataExt;
    let entries = std::fs::read_dir(dir).ok()?;
    Some(entries.flatten().take(5000).filter_map(|e| {
        let meta = e.metadata().ok()?;
        // Hidden and system files.
        (meta.file_attributes() & 0x6 == 0).then(|| (e.file_name().to_string_lossy().into_owned(), meta.is_dir()))
    }).collect())
}

fn is_dir(path: &str) -> Option<bool> {
    std::fs::metadata(path).ok().map(|m| m.is_dir())
}

/// A picture as threads can hand it over.
type Pixels = ((u32, u32), Vec<u32>);

impl System {
    pub fn new(root: PathBuf) -> Self {
        Self { root, apps: Default::default(), later: Default::default(), far: Default::default(), community: Default::default() }
    }

    /// The picture `make` gives for a file. None while it is being fetched from another computer.
    pub fn picture(&self, path: &str, make: impl FnOnce(&str) -> Option<Image> + Send + 'static) -> Option<Option<Image>> {
        if !self.far.threaded() || !is_far(path) {
            return Some(make(path));
        }
        let asked = path.to_string();
        let answer: Option<Option<Pixels>> = self.far.ask("picture", path, move || {
            Some(com::with_com(|| make(&asked).map(|i| (i.size, i.pixels.to_vec()))))
        });
        answer.map(|p| p.map(|(size, pixels)| Image { size, pixels: Rc::new(pixels) }))
    }
}

/// PowerToys' history of chosen results.
pub fn used_path(root: &Path) -> PathBuf {
    root.join(KEY).join("Settings").join("UserSelectedRecord.json")
}

pub fn shell_path(root: &Path) -> PathBuf {
    root.join(KEY).join(r"Settings\Plugins\Microsoft.Plugin.Shell\ShellPluginSettings.json")
}

/// Tells the installed applications, and again with those of the desktop, which may be a slow
/// folder of the network, and if asked those of the path. It is run on a thread of its own.
pub fn installed(path: bool, mut tell: impl FnMut(Vec<App>)) {
    let mut all: Vec<App> = desktop::installed().into_iter().map(|a| App { packaged: !a.package_full_name.is_empty(), name: a.name, path: a.path, args: a.args, aumid: a.aumid }).collect();
    tell(all.clone());
    for folder in [&FOLDERID_Desktop, &FOLDERID_PublicDesktop] {
        let Ok(found) = (unsafe { SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None) }) else { continue };
        let path = unsafe { found.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(found.0 as *const _)) };
        on_desktop(Path::new(&path), 0, &mut 2000, &mut all);
    }
    if path {
        tell(all.clone());
        on_path(&path_folders(), &mut all);
    }
    tell(all);
}

/// The path as it is now: ours may be older than the last program added to it.
fn path_folders() -> String {
    [std::env::var("PATH").unwrap_or_default(), read_string(HKEY_CURRENT_USER, r"Environment", "Path").unwrap_or_default()].join(";")
}

/// Adds the programs right in the folders of the path that `all` lacks. The first of a name wins, as in a console.
fn on_path(folders: &str, all: &mut Vec<App>) {
    let mut names: HashSet<String> = all.iter().map(|a| a.name.to_lowercase()).collect();
    let mut files: HashSet<String> = all.iter().map(|a| a.path.to_lowercase()).collect();
    for folder in std::env::split_paths(folders).filter(|d| d.is_absolute()) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let ends = path.extension().is_some_and(|e| RUN_ENDS.iter().any(|r| e.eq_ignore_ascii_case(r)));
            if !ends || entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let path = path.to_string_lossy().into_owned();
            if files.insert(path.to_lowercase()) && names.insert(name.to_lowercase()) {
                all.push(App { name, path, ..Default::default() });
            }
        }
    }
}

/// Adds the programs and shortcuts of the desktop that `all` lacks.
// shortcut: two folders deep and 2000 files, PowerToys reads it whole; raise them if someone keeps programs deeper.
fn on_desktop(dir: &Path, depth: u32, left: &mut u32, all: &mut Vec<App>) {
    let mut folders = vec![];
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let path = entry.path();
        let word = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            folders.push(path);
        } else if ["lnk", "url", "exe", "bat", "appref-ms"].contains(&word(path.extension()).to_lowercase().as_str()) {
            let name = word(path.file_stem());
            if !all.iter().any(|a| a.name.to_lowercase() == name.to_lowercase()) {
                all.push(App { name, path: path.to_string_lossy().into_owned(), ..Default::default() });
            }
        }
    }
    // Last: a big one must not leave out what is beside it.
    if depth < 2 {
        folders.iter().for_each(|f| on_desktop(f, depth + 1, left, all));
    }
}

/// What is run from the folders of the path.
const RUN_ENDS: [&str; 7] = ["exe", "bat", "appref-ms", "lnk", "url", "cpl", "msc"];

/// The file of a command: in the folders of the path, or registered by its application.
fn find_command(name: &str) -> Option<String> {
    let whole = name.rsplit_once('.').is_some_and(|n| RUN_ENDS.iter().any(|e| n.1.eq_ignore_ascii_case(e)));
    let names: Vec<String> = if whole { vec![name.into()] } else { RUN_ENDS.iter().map(|e| format!("{name}.{e}")).collect() };
    // Not `is_file`: the aliases of packaged applications cannot be opened.
    let is_file = |p: &Path| p.symlink_metadata().is_ok_and(|m| !m.is_dir());
    let path = std::env::var_os("PATH").unwrap_or_default();
    let found = std::env::split_paths(&path).filter(|d| d.is_absolute()).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| is_file(p));
    let registered = || {
        let key = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{}", names[0]);
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().filter_map(|hive| read_string(*hive, &key, "")).map(|p| PathBuf::from(p.trim_matches('"'))).find(|p| is_file(p))
    };
    found.or_else(registered).map(|p| p.to_string_lossy().into_owned())
}

/// The VS Code of each `bin` folder of the path, and what it remembers.
fn installed_vscode() -> Vec<vscode::Source> {
    let var = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
    let path = path_folders();
    let mut seen = HashSet::new();
    let mut out = vec![];
    for bin in path.split(';').filter(|p| p.to_ascii_lowercase().contains("code") || p.to_ascii_lowercase().contains("codium")) {
        let bin = PathBuf::from(bin.trim_end_matches('\\'));
        let Some(root) = bin.parent() else { continue };
        let Some((edition, exe)) = std::fs::read_dir(&bin).into_iter().flatten().flatten().find_map(|f| vscode::edition(&f.file_name().to_string_lossy())) else { continue };
        let exe = root.join(format!("{exe}.exe"));
        if !exe.is_file() || !seen.insert(exe.to_string_lossy().to_lowercase()) {
            continue;
        }
        let portable = root.join("data");
        let (data, shared) = if portable.is_dir() {
            (portable.join("user-data"), root.join(r"data-shared\sharedStorage\state.vscdb"))
        } else {
            (var("APPDATA").join(edition), var("USERPROFILE").join(vscode::shared_folder(edition)).join(r"sharedStorage\state.vscdb"))
        };
        let mut lists: Vec<String> = std::fs::read_to_string(data.join("storage.json")).into_iter().collect();
        for db in [data.join(r"User\globalStorage\state.vscdb"), shared] {
            lists.extend(db.is_file().then(|| sqlite::first_text(&db, c"SELECT value FROM ItemTable WHERE key = 'history.recentlyOpenedPathsList'")).flatten());
        }
        let settings = std::fs::read_to_string(data.join(r"User\settings.json")).unwrap_or_default();
        let ssh = vscode::ssh_config_path(&settings).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        out.push(vscode::Source { exe: exe.to_string_lossy().into_owned(), lists, ssh });
    }
    out
}

fn read_string(hive: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (sys::wide(key), sys::wide(name));
    let mut buf = [0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(hive, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.is_ok().then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
}

fn hive(root: &str) -> HKEY {
    match root {
        "HKLM" => HKEY_LOCAL_MACHINE,
        "HKCR" => HKEY_CLASSES_ROOT,
        "HKU" => HKEY_USERS,
        "HKCC" => HKEY_CURRENT_CONFIG,
        _ => HKEY_CURRENT_USER,
    }
}

/// A value as Registry Editor shows it.
fn value_text(kind: u32, data: &[u8]) -> String {
    let wide = || String::from_utf16_lossy(&data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
    match REG_VALUE_TYPE(kind) {
        REG_SZ | REG_EXPAND_SZ => wide().trim_end_matches('\0').to_string(),
        REG_MULTI_SZ => wide().trim_end_matches('\0').replace('\0', " "),
        REG_DWORD if data.len() >= 4 => u32::from_le_bytes(data[..4].try_into().unwrap()).to_string(),
        REG_QWORD if data.len() >= 8 => u64::from_le_bytes(data[..8].try_into().unwrap()).to_string(),
        _ => data.iter().take(64).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
    }
}

fn locale(kind: u32) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), kind, Some(&mut buf)) };
    String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
}

fn system_time(m: &Moment) -> SYSTEMTIME {
    SYSTEMTIME { wYear: m.year as u16, wMonth: m.month as u16, wDay: m.day as u16, wHour: m.hour as u16, wMinute: m.minute as u16, wSecond: m.second as u16, wMilliseconds: m.ms as u16, wDayOfWeek: 0 }
}

/// (id, name) of the virtual desktops, in order.
fn desktop_names() -> Vec<(u128, String)> {
    let base = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
    let mut ids = [0u8; 16 * 64];
    let mut size = ids.len() as u32;
    let key = sys::wide(base);
    if unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), w!("VirtualDesktopIDs"), RRF_RT_REG_BINARY, None, Some(ids.as_mut_ptr() as *mut _), Some(&mut size)) }.is_err() {
        return vec![];
    }
    ids[..size as usize]
        .as_chunks::<16>()
        .0
        .iter()
        .enumerate()
        .map(|(i, raw)| {
            let id = GUID::from_values(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]), u16::from_le_bytes([raw[4], raw[5]]), u16::from_le_bytes([raw[6], raw[7]]), raw[8..].try_into().unwrap());
            let name = read_string(HKEY_CURRENT_USER, &format!(r"{base}\Desktops\{{{id:?}}}"), "Name").filter(|n| !n.is_empty());
            (id.to_u128(), name.unwrap_or_else(|| format!("{} {}", tr("Desktop", "Escritorio"), i + 1)))
        })
        .collect()
}

fn kill(pid: u32) {
    log_err("kill the process", unsafe {
        OpenProcess(PROCESS_TERMINATE, false, pid).and_then(|p| {
            let done = TerminateProcess(p, 1);
            let _ = CloseHandle(p);
            done
        })
    });
}

/// The process and all that descend from it.
fn family(pid: u32) -> Vec<u32> {
    let mut parents = vec![];
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![pid] };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut e).is_ok();
        while more {
            parents.push((e.th32ProcessID, e.th32ParentProcessID));
            more = Process32NextW(snapshot, &mut e).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    let mut all = vec![pid];
    let mut i = 0;
    while i < all.len() {
        let children: Vec<u32> = parents.iter().filter(|p| p.1 == all[i] && !all.contains(&p.0)).map(|p| p.0).collect();
        all.extend(children);
        i += 1;
    }
    all
}

/// An application window, as Alt+Tab would list it.
fn listed(w: HWND) -> bool {
    let ex = win::ex_style(w);
    let owned = unsafe { GetWindow(w, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
    !ex.contains(WS_EX_TOOLWINDOW) && (!owned || ex.contains(WS_EX_APPWINDOW)) && win::class(w) != "Windows.UI.Core.CoreWindow"
}

impl Host for System {
    fn hold(&self, on: bool) {
        self.later.hold.set(on);
        self.far.hold.set(on);
    }
    fn apps(&self) -> Rc<Vec<App>> {
        self.apps.borrow().clone()
    }
    fn windows(&self) -> Vec<Win> {
        let own = std::process::id();
        let shell = win::thread_and_process(unsafe { GetShellWindow() }).1;
        let desktops = desktop_names();
        win::visible_windows()
            .into_iter()
            .filter_map(|w| {
                let cloaked = win::dwm::<u32>(w, DWMWA_CLOAKED).unwrap_or(0) != 0;
                // Cloaked windows of another desktop are listed, the other hidden ones are not.
                let elsewhere = cloaked && !win::on_current_desktop(w);
                if !listed(w) || (cloaked && !elsewhere) {
                    return None;
                }
                let title = sys::window_text(w);
                let (_, pid) = win::thread_and_process(w);
                if title.is_empty() || pid == own {
                    return None;
                }
                let desktop = (desktops.len() > 1).then(|| win::desktop_id(w).and_then(|id| desktops.iter().find(|d| d.0 == id)).map(|d| d.1.clone())).flatten();
                Some(Win { hwnd: w.0 as isize, title, path: sys::process_path(w), pid, shell: pid == shell, elevated: win::out_of_reach(w), hung: unsafe { IsHungAppWindow(w) }.as_bool(), elsewhere, desktop })
            })
            .collect()
    }
    fn services(&self) -> Vec<Service> {
        let mut out = vec![];
        unsafe {
            let Ok(manager) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return out };
            // u64 so that the entries are aligned.
            let mut buf = vec![0u64; 32 * 1024];
            let mut resume = 0;
            loop {
                let (mut needed, mut count) = (0, 0);
                let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 8);
                let done = EnumServicesStatusExW(manager, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(bytes), &mut needed, &mut count, Some(&mut resume), None);
                let all = std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, count as usize);
                for s in all {
                    let name = s.lpServiceName.to_string().unwrap_or_default();
                    let mut start = 3u32;
                    let mut size = 4;
                    let key = sys::wide(&format!(r"SYSTEM\CurrentControlSet\Services\{name}"));
                    let _ = RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), w!("Start"), RRF_RT_REG_DWORD, None, Some(&mut start as *mut _ as *mut _), Some(&mut size));
                    out.push(Service { display: s.lpDisplayName.to_string().unwrap_or_default(), running: s.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING, start, name });
                }
                // Done, or a failure other than "there is more".
                if done.is_ok() || count == 0 {
                    break;
                }
            }
            let _ = CloseServiceHandle(manager);
        }
        out
    }
    fn registry(&self, root: &str, path: &str) -> Option<(Vec<String>, Vec<(String, String)>)> {
        let path = sys::wide(path);
        let mut key = HKEY::default();
        unsafe { RegOpenKeyExW(hive(root), PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) }.ok().ok()?;
        let (mut keys, mut values) = (vec![], vec![]);
        let mut name = vec![0u16; 16_384];
        for i in 0..4000 {
            let mut len = name.len() as u32;
            if unsafe { RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) }.is_err() {
                break;
            }
            keys.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        let mut data = vec![0u8; 4096];
        for i in 0..500 {
            let (mut len, mut kind, mut size) = (name.len() as u32, 0, data.len() as u32);
            let r = unsafe { RegEnumValueW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, Some(&mut kind), Some(data.as_mut_ptr()), Some(&mut size)) };
            if r == ERROR_NO_MORE_ITEMS {
                break;
            }
            // Too big to show: the name alone.
            let text = if r.is_ok() { value_text(kind, &data[..size as usize]) } else { "…".into() };
            values.push((String::from_utf16_lossy(&name[..len as usize]), text));
        }
        let _ = unsafe { RegCloseKey(key) };
        keys.sort_by_key(|k| k.to_lowercase());
        Some((keys, values))
    }
    fn list(&self, dir: &str) -> Option<Vec<(String, bool)>> {
        if !self.far.threaded() || !is_far(dir) {
            return entries(dir);
        }
        let asked = dir.to_string();
        self.far.ask("list", dir, move || entries(&asked))
    }
    fn kind(&self, path: &str) -> Option<bool> {
        if !self.far.threaded() || !is_far(path) {
            return is_dir(path);
        }
        let asked = path.to_string();
        self.far.ask("kind", path, move || is_dir(&asked))
    }
    fn env(&self) -> Vec<(String, String)> {
        std::env::vars_os().map(|(k, v)| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned())).filter(|v| !v.0.is_empty()).collect()
    }
    fn command(&self, name: &str) -> Option<String> {
        if name.is_empty() || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
            return None;
        }
        let asked = name.to_string();
        self.later.ask("command", name, move || find_command(&asked))
    }
    fn shell_history(&self) -> Vec<(String, i64)> {
        let doc = Store::read(&shell_path(&self.root)).unwrap_or_default();
        doc["Count"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0))).collect()).unwrap_or_default()
    }
    fn decimal(&self) -> char {
        locale(LOCALE_SDECIMAL).chars().next().unwrap_or('.')
    }
    fn now(&self) -> Moment {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        moment(ms, self.offset_at(ms))
    }
    fn offset_at(&self, unix_ms: i64) -> i32 {
        let utc = system_time(&moment(unix_ms, 0));
        let mut local = SYSTEMTIME::default();
        if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) }.is_err() {
            return 0;
        }
        let minutes = |t: &SYSTEMTIME| super::timedate::days(t.wYear as i64, t.wMonth as u32, t.wDay as u32) * 1440 + (t.wHour as i64) * 60 + t.wMinute as i64;
        (minutes(&local) - minutes(&utc)) as i32
    }
    fn time_text(&self, m: &Moment, seconds: bool) -> String {
        let mut buf = [0u16; 128];
        let flags = if seconds { TIME_FORMAT_FLAGS(0) } else { TIME_NOSECONDS };
        let n = unsafe { GetTimeFormatEx(PCWSTR::null(), flags, Some(&system_time(m)), PCWSTR::null(), Some(&mut buf)) };
        String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
    }
    fn date_text(&self, m: &Moment, weekday: bool) -> String {
        let mut buf = [0u16; 128];
        let flags = if weekday { DATE_LONGDATE } else { DATE_SHORTDATE };
        let n = unsafe { GetDateFormatEx(PCWSTR::null(), flags, Some(&system_time(m)), PCWSTR::null(), Some(&mut buf), PCWSTR::null()) };
        String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
    }
    fn day_name(&self, weekday: u32) -> String {
        // The first of Windows' names is Monday.
        locale(LOCALE_SDAYNAME1 + (weekday + 6) % 7)
    }
    fn month_name(&self, month: u32) -> String {
        locale(LOCALE_SMONTHNAME1 + month - 1)
    }
    fn week_rule(&self) -> i64 {
        locale(LOCALE_IFIRSTWEEKOFYEAR).parse().unwrap_or(0)
    }
    fn first_day_of_week(&self) -> u32 {
        (locale(LOCALE_IFIRSTDAYOFWEEK).parse::<u32>().unwrap_or(6) + 1) % 7
    }
    fn browser(&self) -> Browser {
        let choice = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice";
        let command = read_string(HKEY_CURRENT_USER, choice, "ProgId").and_then(|id| read_string(HKEY_CLASSES_ROOT, &format!(r"{id}\shell\open\command"), "")).unwrap_or_default();
        let path = command.strip_prefix('"').and_then(|c| c.split_once('"')).map_or_else(|| command.split(' ').next().unwrap_or(""), |c| c.0).to_string();
        let stem = file_name(&path).to_ascii_lowercase();
        let name = match stem.trim_end_matches(".exe") {
            "msedge" => "Microsoft Edge".to_string(),
            "chrome" => "Google Chrome".into(),
            "firefox" => "Firefox".into(),
            "brave" => "Brave".into(),
            "opera" | "launcher" => "Opera".into(),
            "vivaldi" => "Vivaldi".into(),
            other => other.to_string(),
        };
        Browser { name, path }
    }
    fn general(&self) -> Value {
        Store::read(&Store { root: self.root.clone() }.general_path()).unwrap_or_default()
    }
    fn everything(&self) -> bool {
        everything::find().is_some()
    }
    fn files(&self, text: &str, excluded: &[String], everything: bool) -> Vec<(String, String)> {
        let question = format!("{text}\0{}\0{everything}", excluded.join("\r"));
        let (text, excluded) = (text.to_string(), excluded.to_vec());
        self.later.ask("files", &question, move || everything.then(|| everything::files(&text, &excluded)).flatten().unwrap_or_else(|| com::files(&text, &excluded)))
    }
    fn onenote(&self, text: &str) -> Vec<onenote::Page> {
        let asked = text.to_string();
        self.later.ask("onenote", text, move || com::pages(&asked))
    }
    fn adapters(&self) -> Vec<Adapter> {
        self.later.ask("adapters", "", adapters::list)
    }
    fn vscode(&self) -> Vec<vscode::Source> {
        self.later.ask("vscode", "", installed_vscode)
    }
    fn community(&self, plugin: &Outside, q: &Query) -> Vec<Item> {
        self.community.ask(plugin, q, !self.later.hold.get())
    }
    fn partly_indexed(&self) -> bool {
        let mut all = 0u32;
        let mut size = 4;
        let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"Software\Microsoft\Windows Search\Gather\Windows\SystemIndex"), w!("EnableFindMyFiles"), RRF_RT_REG_DWORD, None, Some(&mut all as *mut _ as *mut _), Some(&mut size)) };
        // With a single drive there is nothing to warn about.
        all == 0 && unsafe { GetLogicalDrives() }.count_ones() > 1
    }
    fn terminals(&self) -> Vec<Terminal> {
        let packages = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Packages");
        [("Microsoft.WindowsTerminal", "Windows Terminal"), ("Microsoft.WindowsTerminalPreview", "Windows Terminal Preview"), ("Microsoft.WindowsTerminalCanary", "Windows Terminal Canary")]
            .iter()
            .filter_map(|(package, name)| {
                // The publisher of Microsoft's packages.
                let family = format!("{package}_8wekyb3d8bbwe");
                let settings = std::fs::read_to_string(packages.join(&family).join(r"LocalState\settings.json")).ok()?;
                Some(Terminal { name: (*name).into(), aumid: format!("{family}!App"), settings })
            })
            .collect()
    }
    fn uefi(&self) -> bool {
        let mut kind = FIRMWARE_TYPE::default();
        unsafe { GetFirmwareType(&mut kind) }.is_ok() && kind == FirmwareTypeUefi
    }
}

fn execute(file: &str, args: &str, dir: &str, verb: Verb, hidden: bool) -> bool {
    let [f, a, d] = [file, args, dir].map(sys::wide);
    let verb = match verb {
        Verb::Open => PCWSTR::null(),
        Verb::Admin => w!("runas"),
        Verb::OtherUser => w!("runasuser"),
    };
    let opt = |s: &str, w: &[u16]| if s.is_empty() { PCWSTR::null() } else { PCWSTR(w.as_ptr()) };
    let started = unsafe { ShellExecuteW(None, verb, PCWSTR(f.as_ptr()), opt(args, &a), opt(dir, &d), if hidden { SW_HIDE } else { SW_SHOWNORMAL }) };
    // Up to 32 it is an error; a refused elevation is one the user knows about.
    let ok = started.0 as usize > 32;
    if !ok {
        log_err("open", Err::<(), _>(format!("{file} {args}: {}", started.0 as usize)));
    }
    ok
}

fn activate(aumid: &str, args: &str) -> Result<()> {
    let (aumid, args) = (sys::wide(aumid), sys::wide(args));
    unsafe {
        let manager: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
        manager.ActivateApplication(PCWSTR(aumid.as_ptr()), PCWSTR(args.as_ptr()), AO_NONE)?;
    }
    Ok(())
}

fn empty_bin(tell: bool) {
    let done = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION) };
    let text = match &done {
        Ok(()) if !tell => return,
        Ok(()) => tr("Recycle Bin emptied successfully.", "La papelera se ha vaciado.").to_string(),
        // What it answers when there is nothing in it.
        Err(e) if e.code() == E_UNEXPECTED => tr("Recycle Bin is empty.", "La papelera está vacía.").to_string(),
        Err(e) => format!("{} {}", tr("Failed to empty the Recycle Bin:", "No se pudo vaciar la papelera:"), e.message()),
    };
    let (text, title) = (sys::wide(&text), sys::wide("PowerToys Run"));
    unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), crate::sys::reading() | MB_OK | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND) };
}

fn confirmed(question: &str) -> bool {
    let text = sys::wide(question);
    let title = sys::wide(tr("PowerToys Run", "PowerToys Run"));
    unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), crate::sys::reading() | MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND) == IDYES }
}

/// Does what a result says. `Query` and `Community` are the window's business.
pub fn perform(action: &Action, root: &Path, private: bool) {
    match action {
        Action::None | Action::Query(_) | Action::Community { .. } => {}
        Action::Signal(name, delay) => {
            let name = sys::wide(&format!("Local\\{name}{}", if private { "-private" } else { "" }));
            let delay = *delay;
            let signal = move || unsafe {
                if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) {
                    log_err("signal the utility", SetEvent(event));
                    let _ = CloseHandle(event);
                }
            };
            if delay == 0 {
                signal();
            } else {
                // The launcher is a process of its own and stays.
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    signal();
                });
            }
        }
        Action::OneNote(id) => log_err("open the page", com::open_page(id)),
        Action::Settings(page) => crate::settings_ui::open_page(root, private, HWND::default(), page),
        Action::Activate { aumid, args } => log_err("start the application", activate(aumid, args)),
        Action::Open { file, args, dir, verb, hidden } => _ = execute(file, args, dir, *verb, *hidden),
        Action::Console(dir) => {
            let open = |n: usize| execute(super::CONSOLES[n].2, super::CONSOLES[n].3, dir, Verb::Open, false);
            let chosen = super::console_of(&Store::read(&crate::prefs::path(root)).unwrap_or_default());
            // One that is not installed.
            if !open(chosen) && chosen != 0 {
                open(0);
            }
        }
        Action::Copy(text) => {
            sys::set_clipboard(text);
        }
        Action::Switch(w) => win::activate(HWND(*w as *mut _)),
        Action::CloseWindow(w) => log_err("close the window", unsafe { PostMessageW(Some(HWND(*w as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }),
        Action::Kill(pid) => kill(*pid),
        Action::KillTree(pid) => family(*pid).into_iter().for_each(kill),
        Action::KeepOpen(then) => perform(then, root, private),
        Action::Power(p) => match p {
            Power::Shutdown => _ = execute("shutdown.exe", "/s /hybrid /t 0", "", Verb::Open, true),
            Power::Restart => _ = execute("shutdown.exe", "/g /t 0", "", Verb::Open, true),
            Power::SignOut => _ = execute("shutdown.exe", "/l", "", Verb::Open, true),
            Power::Firmware => _ = execute("shutdown.exe", "/r /fw /t 0", "", Verb::Admin, true),
            Power::Lock => log_err("lock", unsafe { LockWorkStation() }),
            Power::Sleep => {
                let _ = unsafe { SetSuspendState(0, 0, 0) };
            }
            Power::Hibernate => {
                let _ = unsafe { SetSuspendState(1, 0, 0) };
            }
            Power::EmptyBin(tell) => empty_bin(*tell),
        },
        Action::Confirm(question, then) => {
            if confirmed(question) {
                perform(then, root, private);
            }
        }
        Action::Regedit(key) => {
            let last = sys::wide(&format!("Computer\\{key}"));
            let done = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Applets\Regedit"), w!("LastKey"), REG_SZ.0, Some(last.as_ptr() as *const _), (last.len() * 2) as u32) };
            log_err("point Registry Editor at the key", done.ok());
            execute("regedit.exe", "/m", "", Verb::Open, false);
        }
        Action::Command(command, then) => {
            let count = Store::update(&shell_path(root), |doc| {
                if !doc["Count"].is_object() {
                    doc["Count"] = json!({});
                }
                let n: &mut Value = &mut doc["Count"][command];
                *n = json!(n.as_i64().unwrap_or(0) + 1);
            });
            log_err("count the command", count);
            perform(then, root, private);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_of_the_path_are_added_once() {
        let root = std::env::temp_dir().join(format!("toysrust-path-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        for file in [a.join("Tool.exe"), a.join("notes.txt"), a.join(r"deep\hidden.exe"), b.join("tool.bat"), b.join("other.lnk"), b.join("Known.exe")] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        let mut all = vec![App { name: "Known".into(), ..Default::default() }];
        on_path(&format!(r"{};relative;;{};{}\gone", a.display(), b.display(), root.display()), &mut all);
        assert_eq!(all.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Known", "Tool", "other"]);
        let _ = std::fs::remove_dir_all(root);
    }
}
