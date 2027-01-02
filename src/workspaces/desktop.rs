//! Windows' side of Workspaces: the monitors, the open windows and their applications, the list of
//! installed applications, moving a window and starting a program.
use super::{arrange::*, data::*};
use crate::{sys, win};
use std::{cell::RefCell, collections::HashMap, path::Path};
use windows::{
    Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Security::{
            WinTrust::*,
        },
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::{
            Com::{CLSIDFromString, CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc},
            Diagnostics::ToolHelp::*,
            Registry::*,
            Threading::*,
        },
        UI::{
            HiDpi::*,
            Shell::{PropertiesSystem::*, *},
            Input::KeyboardAndMouse::*, WindowsAndMessaging::*,
        },
    },
    core::*,
};

fn from_rect(r: RECT) -> Rect {
    Rect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top }
}

/// A monitor as it is now, with what the workspace file says about it.
#[derive(Clone)]
pub struct Display {
    pub saved: Monitor,
    pub screen: Screen,
}

/// `\\?\DISPLAY#GSM1388#4&125707d6&0&UID8388688#{…}` is the device GSM1388 and its instance.
pub fn split_device_id(id: &str) -> (String, String) {
    let parts: Vec<&str> = id.split('#').collect();
    if parts.len() >= 4 { (parts[1].into(), parts[2].into()) } else { (id.into(), String::new()) }
}

/// What the program sees of a monitor if it knows nothing about scaling.
fn unaware_area(m: HMONITOR) -> RECT {
    unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        SetThreadDpiAwarenessContext(before);
        mi.rcMonitor
    }
}

pub fn displays() -> Vec<Display> {
    let digits = |s: &[u16]| {
        let text = String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]);
        let text = text.strip_prefix(r"\\.\DISPLAY").unwrap_or(&text);
        text.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().unwrap_or(0)
    };
    sys::Monitor::all()
        .into_iter()
        .map(|m| {
            let name = String::from_utf16_lossy(&m.device);
            let (mut id, mut instance) = (name.trim_end_matches('\0').to_string(), String::new());
            for i in 0.. {
                let mut device = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
                // 1: EDD_GET_DEVICE_INTERFACE_NAME.
                if !unsafe { EnumDisplayDevicesW(PCWSTR(m.device.as_ptr()), i, &mut device, 1) }.as_bool() {
                    break;
                }
                if device.StateFlags.contains(DISPLAY_DEVICE_ACTIVE) && !device.StateFlags.contains(DISPLAY_DEVICE_MIRRORING_DRIVER) {
                    let full = String::from_utf16_lossy(&device.DeviceID);
                    (id, instance) = split_device_id(full.trim_end_matches('\0'));
                    break;
                }
            }
            let number = digits(&m.device);
            let dpi = (m.scale * 96.).round() as u32;
            Display {
                saved: Monitor { id, instance_id: instance, number, dpi, aware: from_rect(m.area), unaware: from_rect(unaware_area(m.handle)), ..Default::default() },
                screen: Screen { number, dpi, work: from_rect(m.work), primary: m.primary },
            }
        })
        .collect()
}

/// The monitor number and the rectangle of a window as a program unaware of scaling sees it.
fn unaware_window(w: HWND, displays: &[(HMONITOR, u32, u32)]) -> (u32, Rect) {
    let r = win::rect(w).unwrap_or_default();
    let on = unsafe { MonitorFromWindow(w, MONITOR_DEFAULTTOPRIMARY) };
    let (number, dpi) = displays.iter().find(|d| d.0 == on).map_or((0, 96), |d| (d.1, d.2));
    let k = 96. / dpi.max(1) as f32;
    let (x, y) = (r.left as f32 * k, r.top as f32 * k);
    let (right, bottom) = (x + (r.right - r.left) as f32 * k, y + (r.bottom - r.top) as f32 * k);
    let (x, y) = (x.round() as i32, y.round() as i32);
    (number, Rect { x, y, width: right.round() as i32 - x, height: bottom.round() as i32 - y })
}

fn take_string(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn key(name: PCWSTR) -> PROPERTYKEY {
    let mut k = PROPERTYKEY::default();
    let _ = unsafe { PSGetPropertyKeyFromName(name, &mut k) };
    k
}

/// Windows' list of applications (`shell:AppsFolder`).
pub fn installed() -> Vec<Installed> {
    let mut list = vec![];
    let found: Result<()> = (|| unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let [id, package, package_path, target, args, host] = [
            w!("System.AppUserModel.ID"),
            w!("System.AppUserModel.PackageFullName"),
            w!("System.AppUserModel.PackageInstallPath"),
            w!("System.Link.TargetParsingPath"),
            w!("System.Link.Arguments"),
            w!("System.AppUserModel.HostEnvironment"),
        ]
        .map(key);
        loop {
            let mut next = [None];
            if items.Next(&mut next, None).is_err() {
                break;
            }
            let Some(item) = next[0].take() else { break };
            let Ok(item) = item.cast::<IShellItem2>() else { continue };
            let Ok(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(take_string) else { continue };
            let text = |k: &PROPERTYKEY| item.GetString(k).map(take_string).unwrap_or_default();
            let mut app = Installed {
                name,
                aumid: text(&id),
                package_full_name: text(&package),
                args: text(&args),
                // PowerToys: not offered to run as administrator unless the list says so.
                can_elevate: item.GetInt32(&host).is_ok_and(|v| v != 1),
                ..Default::default()
            };
            app.path = text(&package_path);
            if app.path.is_empty() {
                app.path = text(&target);
            }
            if app.path.starts_with("steam:") {
                app.protocol = app.path.clone();
                if let Some(folder) = steam_folder(&app.protocol) {
                    app.path = folder;
                }
            }
            if !app.name.is_empty() {
                list.push(app);
            }
        }
        Ok(())
    })();
    crate::app::log_err("list the applications", found);
    list
}

fn registry_string(hive: HKEY, path: &str, name: PCWSTR) -> Option<String> {
    let path = sys::wide(path);
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(hive, PCWSTR(path.as_ptr()), name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.is_ok().then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
}

/// The values of the quoted key in Valve's text format.
fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |l| {
        let mut parts = l.split('"').skip(1).step_by(2);
        (parts.next()? == key).then(|| parts.next().map(|v| v.replace("\\\\", "\\")))?
    })
}

/// Where the game of a `steam://rungameid/N` link is installed.
fn steam_folder(protocol: &str) -> Option<String> {
    let id = protocol.rsplit('/').next().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))?;
    let steam = registry_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", w!("InstallPath"))?;
    let libraries = std::fs::read_to_string(Path::new(&steam).join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(steam).chain(vdf_values(&libraries, "path")).find_map(|library| {
        let apps = Path::new(&library).join("steamapps");
        let manifest = std::fs::read_to_string(apps.join(format!("appmanifest_{id}.acf"))).ok()?;
        let dir = vdf_values(&manifest, "installdir").next()?;
        Some(apps.join("common").join(dir).to_string_lossy().into_owned())
    })
}

fn elevated_process(pid: u32) -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut token = HANDLE::default();
        let (mut e, mut size) = (TOKEN_ELEVATION::default(), 0);
        let ok = OpenProcessToken(process, TOKEN_QUERY, &mut token).is_ok() && GetTokenInformation(token, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_ELEVATION>() as u32, &mut size).is_ok();
        let _ = CloseHandle(token);
        let _ = CloseHandle(process);
        ok && e.TokenIsElevated != 0
    }
}

fn parent_exe(pid: u32) -> String {
    let parent = processes().into_iter().find(|p| p.0 == pid).map_or(0, |p| p.1);
    if parent == 0 { String::new() } else { sys::path_of_pid(parent) }
}

/// (id, parent, executable name)
fn processes() -> Vec<(u32, u32, String)> {
    let mut list = vec![];
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return list };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut e).is_ok();
        while more {
            let name = String::from_utf16_lossy(&e.szExeFile);
            list.push((e.th32ProcessID, e.th32ParentProcessID, name.trim_end_matches('\0').into()));
            more = Process32NextW(snapshot, &mut e).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    list
}

pub fn command_line(process: HANDLE) -> String {
    // ProcessCommandLineInformation: a UNICODE_STRING followed by its text.
    let mut buf = vec![0u64; 8192];
    let mut size = 0;
    let status = unsafe { NtQueryInformationProcess(process, PROCESSINFOCLASS(60), buf.as_mut_ptr() as *mut _, (buf.len() * 8) as u32, &mut size) };
    if status.is_err() {
        return String::new();
    }
    unsafe {
        let s = &*(buf.as_ptr() as *const UNICODE_STRING);
        String::from_utf16_lossy(std::slice::from_raw_parts(s.Buffer.0, s.Length as usize / 2))
    }
}

/// Edge runs its installed sites through `PwaHelper.exe`: its identity and the site's id.
fn edge_sites() -> HashMap<String, String> {
    let mut sites = HashMap::new();
    for (pid, _, _) in processes().into_iter().filter(|p| p.2.eq_ignore_ascii_case("PwaHelper.exe")) {
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
            let mut aumid = [0u16; 256];
            let mut length = aumid.len() as u32;
            let found = GetApplicationUserModelId(process, &mut length, Some(PWSTR(aumid.as_mut_ptr()))).is_ok();
            let line = command_line(process);
            let _ = CloseHandle(process);
            let id = line.split("--app-id=").nth(1).and_then(|r| r.split([' ', '"']).next());
            if let (true, Some(id)) = (found, id) {
                sites.insert(String::from_utf16_lossy(&aumid[..(length as usize).saturating_sub(1)]), id.to_string());
            }
        }
    }
    sites
}

/// `AppUserModelID` of a window that has one of its own.
pub fn window_aumid(w: HWND) -> String {
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(w) else { return String::new() };
        let Ok(value) = store.GetValue(&key(w!("System.AppUserModel.ID"))) else { return String::new() };
        PropVariantToStringAlloc(&value).map(take_string).unwrap_or_default()
    }
}

/// What the entry of the Start menu with this identity opens.
pub fn menu_target(aumid: &str) -> Option<String> {
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(format!(r"shell:AppsFolder\{aumid}")), None).ok()?;
        item.GetString(&key(w!("System.Link.TargetParsingPath"))).ok().map(take_string)
    }
}

/// Chrome fits the parts of an identity in 64 characters, keeping the ends of the long ones.
pub fn chrome_part_matches(original: &str, captured: &str, parts: usize) -> bool {
    if original == captured {
        return true;
    }
    let limit = (64 - (parts - 1)) / parts;
    let (first, last) = (limit / 2, limit - limit / 2);
    let (o, c) = (original.as_bytes(), captured.as_bytes());
    o.len() > limit && c.len() == limit && o.starts_with(&c[..first]) && o.ends_with(&c[first..first + last])
}

fn icon_name(dir: &Path) -> Option<String> {
    let file = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ico")))?;
    Some(file.file_stem()?.to_string_lossy().into_owned())
}

/// (id, name) of the site a `Chrome._crx_…` window belongs to.
pub fn chrome_site(local: &Path, aumid: &str) -> Option<(String, Option<String>)> {
    let mut parts = aumid.strip_prefix("Chrome.")?.split('.');
    let app = parts.next().filter(|a| a.starts_with("_crx_"))?;
    let profile = parts.next();
    let root = local.join(r"Google\Chrome\User Data");
    let profiles: Vec<_> = match profile {
        None => vec![root.join("Default")],
        Some(wanted) => std::fs::read_dir(&root)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let clean: String = p.file_name().unwrap_or_default().to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
                chrome_part_matches(&format!("UserData.{clean}"), &format!("UserData.{}", wanted.trim_start_matches("UserData.")), 3) || chrome_part_matches(&clean, wanted, 3)
            })
            .collect(),
    };
    let count = if profile.is_some() { 3 } else { 2 };
    for dir in profiles {
        for (folder, prefix) in [(dir.join("Web Applications"), "_crx_"), (dir.join(r"Web Applications\Manifest Resources"), "")] {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let leaf = entry.file_name().to_string_lossy().into_owned();
                let Some(id) = leaf.strip_prefix(prefix) else { continue };
                if id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)) && chrome_part_matches(&format!("_crx_{id}"), app, count) {
                    return Some((id.into(), (!prefix.is_empty()).then(|| icon_name(&entry.path())).flatten()));
                }
            }
        }
    }
    None
}

/// Reads the windows of the desktop. Keeps the list of applications, which is slow to make.
pub struct Desktop {
    pub list: Vec<Installed>,
    windows_dir: String,
    edge: RefCell<Option<HashMap<String, String>>>,
}

const STAMP: PCWSTR = w!("PowerToys_LaunchedByWorkspaces");
const STAMP_ID: [PCWSTR; 2] = [w!("PowerToys_WorkspacesAppId0"), w!("PowerToys_WorkspacesAppId1")];

/// The id of the application a window was placed for, as PowerToys leaves it on the window.
pub fn stamp(w: HWND) -> String {
    let parts = STAMP_ID.map(|n| unsafe { GetPropW(w, n) }.0 as u64);
    if parts == [0, 0] {
        return String::new();
    }
    let guid = GUID::from_values(parts[0] as u32, (parts[0] >> 32) as u16, (parts[0] >> 48) as u16, parts[1].to_le_bytes());
    format!("{{{guid:?}}}").to_uppercase()
}

pub fn set_stamp(w: HWND, id: &str) {
    unsafe {
        let _ = SetPropW(w, STAMP, Some(HANDLE(1 as _)));
        let text = sys::wide(&format!("{{{}}}", id.trim_matches(['{', '}'])));
        let Ok(g) = CLSIDFromString(PCWSTR(text.as_ptr())) else { return };
        let low = g.data1 as u64 | (g.data2 as u64) << 32 | (g.data3 as u64) << 48;
        for (name, part) in STAMP_ID.into_iter().zip([low, u64::from_le_bytes(g.data4)]) {
            let _ = SetPropW(w, name, Some(HANDLE(part as usize as *mut _)));
        }
    }
}

impl Desktop {
    pub fn new() -> Desktop {
        Desktop { list: installed(), windows_dir: std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()), edge: RefCell::new(None) }
    }

    /// The application of a window, unless it is one of those that never count.
    fn app_of(&self, w: HWND, title: &str, all: &[HWND]) -> Option<Installed> {
        let class = win::class(w);
        if ["SysListView32", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "MsoSplash", "Windows.UI.Core.CoreWindow"].contains(&class.as_str()) || class.starts_with("ToysRust.Workspaces") {
            return None;
        }
        let pid = win::thread_and_process(w).1;
        if pid == std::process::id() {
            return None;
        }
        let mut exe = sys::process_path(w);
        // A minimized Store app has its window outside its frame: found by its title.
        if exe.to_ascii_uppercase().ends_with("\\APPLICATIONFRAMEHOST.EXE")
            && let Some(other) = all.iter().find(|&&o| win::thread_and_process(o).1 != pid && sys::window_text(o) == title) {
                exe = sys::path_of_pid(win::thread_and_process(*other).1);
            }
        let upper = exe.to_uppercase();
        if upper.is_empty() || upper.contains("\\SYSTEMAPPS") || ["\\SEARCHUI.EXE", "\\WINDOWS\\HH.EXE", "\\POWERTOYS.WORKSPACESEDITOR.EXE", "\\POWERTOYS.WORKSPACESLAUNCHERUI.EXE"].iter().any(|x| upper.ends_with(x)) {
            return None;
        }
        let mut app = identify(&exe, &self.windows_dir, &self.list, || parent_exe(pid))?;
        if let Some(browser) = app.browser() {
            self.site(w, browser, &mut app);
        }
        Some(app)
    }

    /// Sites installed as applications have their own identity and name.
    fn site(&self, w: HWND, browser: Browser, app: &mut Installed) {
        let aumid = window_aumid(w);
        if aumid.is_empty() {
            return;
        }
        let local = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
        let (id, name) = match browser {
            Browser::Chrome => match chrome_site(&local, &aumid) {
                Some(found) => found,
                None => return,
            },
            Browser::Edge => {
                let Some(id) = self.edge.borrow_mut().get_or_insert_with(edge_sites).get(&aumid).cloned() else { return };
                let name = icon_name(&local.join(r"Microsoft\Edge\User Data\Default\Web Applications").join(format!("_crx__{id}")));
                (id, name)
            }
        };
        let name = name.unwrap_or_else(|| aumid.split('-').next().unwrap_or(&aumid).into());
        app.pwa_app_id = id;
        app.name = format!("{name} ({})", app.name);
        app.aumid = aumid;
    }

    /// The top-level windows of this virtual desktop that belong to an application.
    pub fn windows(&self, every: bool) -> Vec<Window> {
        let all = win::visible_windows();
        let ids = if every { desktops().1 } else { vec![] };
        let monitors: Vec<(HMONITOR, u32, u32)> = {
            let handles = sys::Monitor::all();
            displays().iter().zip(handles).map(|(d, m)| (m.handle, d.screen.number, d.screen.dpi)).collect()
        };
        *self.edge.borrow_mut() = None;
        all.iter()
            .filter(|&&w| !win::ex_style(w).contains(WS_EX_TOOLWINDOW) && unsafe { GetAncestor(w, GA_ROOT) } == w)
            .filter_map(|&w| {
                // One shown on all of them is on none of the list, and counts as on the one in use.
                let desktop = win::desktop_id(w).and_then(|id| ids.iter().position(|d| *d == id)).map_or(0, |i| i as u32 + 1);
                if desktop == 0 && !win::on_current_desktop(w) {
                    return None;
                }
                let title = sys::window_text(w);
                let app = self.app_of(w, &title, &all)?;
                let style = win::style(w);
                let (minimized, mut placed) = (unsafe { IsIconic(w) }.as_bool(), WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() });
                let _ = unsafe { GetWindowPlacement(w, &mut placed) };
                let (monitor, rect) = unaware_window(w, &monitors);
                Some(Window {
                    id: w.0 as isize,
                    app,
                    title,
                    rect,
                    minimized,
                    maximized: placed.showCmd == SW_SHOWMAXIMIZED.0 as u32,
                    thick: style.contains(WS_THICKFRAME),
                    popup: style.contains(WS_POPUP) && !style.contains(WS_CAPTION) && style.0 & (WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0 == 0,
                    elevated: elevated_process(win::thread_and_process(w).1),
                    monitor,
                    desktop,
                    stamp: stamp(w),
                })
            })
            .collect()
    }
}

/// The place of the virtual desktop in use, from 0, and the ids of all.
pub fn desktops() -> (usize, Vec<u128>) {
    let (now, all) = crate::modules::fancy_zones::desktops();
    let all: Vec<u128> = all.unwrap_or_default().iter().map(|g| g.0).collect();
    // Windows writes the list once there has been more than one.
    if all.is_empty() { (0, vec![now.0]) } else { (all.iter().position(|d| *d == now.0).unwrap_or(0), all) }
}

/// The key that, with Win and Ctrl, goes one step from desktop `now` towards `to`, both from 1; None if there. D makes
/// one after the last, and shows it.
pub fn step(now: u32, count: u32, to: u32) -> Option<VIRTUAL_KEY> {
    match to.cmp(&now) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Less => Some(VK_LEFT),
        std::cmp::Ordering::Greater if to > count => Some(VK_D),
        std::cmp::Ordering::Greater => Some(VK_RIGHT),
    }
}

/// Shows the virtual desktop `to`, from 1, with Windows' own shortcuts, and takes our window along.
pub fn go_to(to: u32) -> bool {
    let mut moved = false;
    loop {
        let (now, all) = desktops();
        let Some(key) = step(now as u32 + 1, all.len() as u32, to) else {
            if moved {
                win::visible_windows().into_iter().filter(|&w| win::thread_and_process(w).1 == std::process::id()).for_each(|w| win::move_to_desktop(w, all.get(now).copied()));
                // A window opened during the animation can stay on the one before.
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            return true;
        };
        let up = |k, flags| sys::Input::Key(k, 0, flags | KEYEVENTF_KEYUP);
        let arrow = if key == VK_D { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_EXTENDEDKEY };
        let sent = sys::send_all(&[
            sys::Input::Key(VK_LWIN, 0, KEYEVENTF_EXTENDEDKEY),
            sys::Input::Key(VK_LCONTROL, 0, Default::default()),
            sys::Input::Key(key, 0, arrow),
            up(key, arrow),
            up(VK_LCONTROL, Default::default()),
            up(VK_LWIN, KEYEVENTF_EXTENDEDKEY),
        ]);
        let changed = |_| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            desktops() != (now, all.clone())
        };
        // A program that runs as administrator in front keeps the keys from Windows.
        if !sent || !(0..75).any(changed) {
            crate::app::log_err("change the virtual desktop", Err::<(), _>(format!("{} of {} to {to}", now + 1, all.len())));
            return false;
        }
        moved = true;
    }
}

impl Default for Desktop {
    fn default() -> Self {
        Self::new()
    }
}

/// Puts a window where it goes, as PowerToys' arranger does, and marks it.
pub fn place(w: HWND, app: &App, to: Placement) -> bool {
    let monitors = sys::Monitor::all();
    let Some(monitor) = monitors.get(to.screen) else { return false };
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if unsafe { GetWindowPlacement(w, &mut p) }.is_err() {
        return false;
    }
    if to.minimized {
        p.showCmd = SW_MINIMIZE.0 as u32;
    } else {
        p.showCmd = SW_RESTORE.0 as u32;
        let r = to.rect;
        let mut rect = RECT { left: r.x, top: r.y, right: r.x + r.width, bottom: r.y + r.height };
        // The placement is relative to the work area of the monitor the window ends up on.
        let offset = |m: &sys::Monitor| (m.work.left - m.area.left, m.work.top - m.area.top);
        let (x, y) = offset(monitor);
        let moved = RECT { left: rect.left - x, top: rect.top - y, right: rect.right - x, bottom: rect.bottom - y };
        let on = sys::Monitor::new(unsafe { MonitorFromRect(&moved, MONITOR_DEFAULTTOPRIMARY) });
        let (x, y) = offset(&on);
        rect = RECT { left: rect.left - x, top: rect.top - y, right: rect.right - x, bottom: rect.bottom - y };
        p.rcNormalPosition = rect;
    }
    p.flags |= WPF_ASYNCWINDOWPLACEMENT;
    if unsafe { SetWindowPlacement(w, &p) }.is_err() {
        return false;
    }
    if to.maximized {
        p.showCmd = SW_SHOWMAXIMIZED.0 as u32;
    }
    // Twice, so that Windows applies the scaling of the new monitor (PowerToys' issue 365).
    if unsafe { SetWindowPlacement(w, &p) }.is_err() {
        return false;
    }
    set_stamp(w, &app.id);
    true
}

/// The URI schemes a package registers.
pub fn protocols(package: &str) -> Vec<String> {
    let mut names = vec![];
    if package.is_empty() {
        return names;
    }
    let base = format!(r"Extensions\ContractId\Windows.Protocol\PackageId\{package}\ActivatableClassId");
    let wide = sys::wide(&base);
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CLASSES_ROOT, PCWSTR(wide.as_ptr()), None, KEY_READ, &mut key) }.is_err() {
        return names;
    }
    for index in 0.. {
        let mut name = [0u16; 256];
        let mut length = name.len() as u32;
        if unsafe { RegEnumKeyExW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None) }.is_err() {
            break;
        }
        let sub = format!(r"{base}\{}\CustomProperties", String::from_utf16_lossy(&name[..length as usize]));
        names.extend(registry_string(HKEY_CLASSES_ROOT, &sub, w!("Name")));
    }
    let _ = unsafe { RegCloseKey(key) };
    names
}

/// Whether Windows trusts the signature of a file.
pub fn signed(path: &str) -> bool {
    let wide = sys::wide(path);
    let mut file = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(wide.as_ptr()), ..Default::default() };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe { WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _) };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe { WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _) };
    status == 0
}

/// Starts an application the way PowerToys does: by the first of `attempts` that works.
pub fn start(app: &App, approve: &dyn Fn(&str) -> bool) -> Launch {
    let tries = attempts(app, &protocols(&app.package_full_name), |p| Path::new(p).is_file());
    let mut error = "File not found".to_string();
    let directory = sys::wide(&Path::new(&app.path).parent().unwrap_or(Path::new("")).to_string_lossy());
    for (target, args) in tries {
        // An unsigned program run as administrator needs the user's word.
        if app.elevated && Path::new(&target).is_file() && !signed(&target) && !approve(&target) {
            return Launch::Skipped;
        }
        let (file, parameters) = (sys::wide(&target), sys::wide(&args));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
            lpVerb: if app.elevated { w!("runas") } else { w!("open") },
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(parameters.as_ptr()),
            lpDirectory: PCWSTR(directory.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        match unsafe { ShellExecuteExW(&mut info) } {
            Ok(()) => {
                if !info.hProcess.is_invalid() {
                    let _ = unsafe { CloseHandle(info.hProcess) };
                }
                return Launch::Started;
            }
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Launch::Canceled,
            Err(e) => error = e.message(),
        }
    }
    Launch::Failed(error)
}

/// The picture Explorer shows for a program, or for a Store app by its identity.
pub fn icon(path: &str, aumid: &str, size: i32) -> Option<crate::ui::gfx::Image> {
    use windows::Win32::Foundation::SIZE;
    let name = if !aumid.is_empty() && (path.is_empty() || path.to_lowercase().contains("\\windowsapps\\") || path.starts_with("steam:")) {
        format!("shell:AppsFolder\\{aumid}")
    } else {
        path.to_string()
    };
    let name = sys::wide(&name);
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None).ok()?;
        let bitmap = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY).ok()?;
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut pixels = vec![0u32; (size * size) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(dc, bitmap, 0, size as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        (lines == size).then(|| crate::ui::gfx::Image { size: (size as u32, size as u32), pixels: std::rc::Rc::new(pixels) })
    }
}
