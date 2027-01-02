//! Shortcuts that open a program or an address. Everything here runs on a thread of its own that ends when done.
use crate::{app::{log_err, tr}, sys::{self, wide}};
use serde_json::Value;
use std::{
    os::windows::ffi::OsStrExt, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicU8, Ordering::SeqCst}}, thread::sleep, time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Diagnostics::ToolHelp::*, Environment::ExpandEnvironmentStringsW, Threading::*, Variant::VARIANT},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Debug)]
pub enum Launch {
    Program(Program),
    Uri(String),
}

/// Numbers are the ones in the file; unknown ones are kept.
#[derive(Clone, Default, Debug)]
pub struct Program {
    pub path: String,
    pub args: String,
    pub dir: String,
    /// 0 normal, 1 administrator, 2 another user.
    pub elevation: i64,
    /// If it is running: 0 show it, 1 start another, 2 nothing, 3 close it, 4 end it, 5 close it and end it if it does not.
    pub running: i64,
    /// 0 normal, 1 hidden, 2 minimized, 3 maximized.
    pub window: i64,
    pub approval: Arc<Approval>,
}

// ---- permission to run as administrator ------------------------------------

const UNAPPROVED: u8 = 0;
const PENDING: u8 = 1;
const LAUNCHING: u8 = 2;
const APPROVED: u8 = 3;
const REMOVED: u8 = 4;

/// The user confirms each entry once, until the program exits or the entry changes.
#[derive(Default, Debug)]
pub struct Approval(AtomicU8);

impl Approval {
    /// The entry is no longer in the file: nothing that is waiting for the user may start it.
    pub fn remove(&self) {
        self.0.store(REMOVED, SeqCst);
    }
}

pub struct Attempt<'a> {
    approval: &'a Approval,
    pub first_use: bool,
}

impl<'a> Attempt<'a> {
    pub fn new(approval: &'a Approval) -> Self {
        Self { approval, first_use: approval.0.compare_exchange(UNAPPROVED, PENDING, SeqCst, SeqCst).is_ok() }
    }
    pub fn can_launch(&self) -> bool {
        self.approval.0.load(SeqCst) == if self.first_use { PENDING } else { APPROVED }
    }
    pub fn authorize(&self, confirm: impl FnOnce() -> bool) -> bool {
        if !self.can_launch() || self.first_use && !confirm() {
            return false;
        }
        let (from, to) = if self.first_use { (PENDING, LAUNCHING) } else { (APPROVED, APPROVED) };
        self.approval.0.compare_exchange(from, to, SeqCst, SeqCst).is_ok()
    }
    pub fn remember(&self) {
        if self.first_use {
            let _ = self.approval.0.compare_exchange(LAUNCHING, APPROVED, SeqCst, SeqCst);
        }
    }
    pub fn forget(&self) {
        let _ = self.approval.0.compare_exchange(APPROVED, UNAPPROVED, SeqCst, SeqCst);
    }
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        if self.first_use {
            for from in [PENDING, LAUNCHING] {
                let _ = self.approval.0.compare_exchange(from, UNAPPROVED, SeqCst, SeqCst);
            }
        }
    }
}

// ---- starting programs ------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Via {
    /// Asks Explorer to start it, so it does not inherit our privileges.
    Explorer,
    /// As a child of Explorer: the only way to keep every window hidden.
    Hidden,
    Administrator,
    OtherUser,
}

pub struct Command {
    pub file: String,
    pub args: String,
    pub dir: String,
    pub show: SHOW_WINDOW_CMD,
}

/// What the tests replace.
pub trait Shell {
    /// The process id, or 0 if unknown.
    fn start(&self, via: Via, c: &Command) -> Result<u32>;
    fn confirm(&self, c: &Command) -> bool;
    fn hide(&self, pid: u32);
}

pub fn show_command(window: i64) -> SHOW_WINDOW_CMD {
    match window {
        1 => SW_HIDE,
        2 => SW_SHOWMINNOACTIVE,
        3 => SW_SHOWMAXIMIZED,
        _ => SW_SHOWNORMAL,
    }
}

fn expand(s: &str) -> Option<String> {
    let from = wide(s);
    let mut to = vec![0; 32768];
    let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(from.as_ptr()), Some(&mut to)) } as usize;
    (n > 0 && n <= to.len()).then(|| String::from_utf16_lossy(&to[..n - 1]))
}
/// Absolute path with the environment variables replaced.
pub fn resolve(s: &str) -> Option<PathBuf> {
    std::path::absolute(expand(s)?).ok()
}
fn is_program(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("com"))
}
/// Programs start in their own folder; for other files the shell decides.
pub fn working_dir(file: &Path, chosen: Option<PathBuf>) -> PathBuf {
    chosen.unwrap_or_else(|| if is_program(file) { file.parent().unwrap_or(file).into() } else { PathBuf::new() })
}
fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The program that a .lnk file opens.
fn link_target(link: &Path) -> Option<String> {
    let link: Vec<u16> = link.as_os_str().encode_wide().chain([0]).collect();
    let mut target = [0; MAX_PATH as usize];
    unsafe {
        let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        shell_link.cast::<IPersistFile>().ok()?.Load(PCWSTR(link.as_ptr()), STGM_READ).ok()?;
        shell_link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
    }
    let target = PathBuf::from(expand(&String::from_utf16_lossy(target.split(|&c| c == 0).next()?))?);
    (target.is_absolute() && is_program(&target)).then(|| file_name(&target))
}

/// The error is ready to be shown to the user.
pub fn run(p: &Program, shell: &dyn Shell) -> std::result::Result<(), (String, &'static str)> {
    let Some(path) = resolve(&p.path) else {
        return Err((tr("Error starting program", "Error al iniciar el programa").into(), tr("The program path was not valid. It could not be used.", "La ruta del programa no es válida y no se ha podido usar.")));
    };
    let name = file_name(&path);
    let error = |what| Err((format!("{} {name}", tr("Error starting", "Error al iniciar")), what));

    if p.running != 1 {
        let process = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            match link_target(&path) {
                Some(target) => target,
                None => return error(tr(
                    "The shortcut target could not be identified as a program. Its already-running action could not be applied.",
                    "El destino del acceso directo no parece un programa, así que no se sabe si ya se está ejecutando.",
                )),
            }
        } else {
            name.clone()
        };
        if p.running == 5 {
            if close_and_end(&process) {
                return Ok(());
            }
        } else if let pids = processes(&process) && !pids.is_empty() {
            match p.running {
                0 => pids.into_iter().for_each(show_program),
                3 => close(&process),
                4 => pids.into_iter().for_each(|pid| {
                    if let Some(p) = Process::open(pid, PROCESS_TERMINATE) {
                        let _ = unsafe { TerminateProcess(p.0, 0) };
                    }
                }),
                _ => {}
            }
            return Ok(());
        }
    }

    if !path.exists() {
        return error(tr("The program was not found.", "No se ha encontrado el programa."));
    }
    let Some(args) = expand(&p.args) else {
        return error(tr("The program arguments could not be expanded.", "No se han podido interpretar los argumentos del programa."));
    };
    let chosen = if p.dir.is_empty() { None } else { resolve(&p.dir).filter(|d| d.is_dir()) };
    if chosen.is_none() && !p.dir.is_empty() {
        return error(tr("The start in path was not valid. It could not be used.", "La carpeta de inicio no es válida y no se ha podido usar."));
    }
    let hidden = p.window == 1;
    let c = Command {
        file: path.to_string_lossy().into_owned(),
        args,
        dir: working_dir(&path, chosen).to_string_lossy().into_owned(),
        show: show_command(p.window),
    };
    let started = match p.elevation {
        0 => shell.start(if hidden { Via::Hidden } else { Via::Explorer }, &c),
        1 => {
            let attempt = Attempt::new(&p.approval);
            if !attempt.authorize(|| shell.confirm(&c)) {
                return Ok(());
            }
            let started = shell.start(Via::Administrator, &c);
            match &started {
                Ok(_) => attempt.remember(),
                Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => {
                    attempt.forget();
                    return Ok(());
                }
                Err(_) => {}
            }
            started
        }
        2 => shell.start(Via::OtherUser, &c),
        _ => Err(E_INVALIDARG.into()),
    };
    match started {
        Ok(pid) if hidden && pid != 0 => shell.hide(pid),
        Ok(_) => {}
        Err(e) => {
            log_err("start program", Err(e));
            return error(tr("The application might not have started.", "Puede que la aplicación no se haya iniciado."));
        }
    }
    Ok(())
}

fn open(uri: &str) -> std::result::Result<(), (String, &'static str)> {
    let from = wide(uri);
    let mut url = [0u16; 2048];
    let mut len = url.len() as u32;
    unsafe {
        let is_url = PathIsURLW(PCWSTR(from.as_ptr())).as_bool();
        let target = if is_url { PCWSTR(from.as_ptr()) } else { PCWSTR(url.as_ptr()) };
        if (is_url || UrlCreateFromPathW(PCWSTR(from.as_ptr()), PWSTR(url.as_mut_ptr()), &mut len, 0).is_ok())
            && ShellExecuteW(None, w!("open"), target, None, None, SW_SHOWNORMAL).0 as usize > 32
        {
            return Ok(());
        }
    }
    Err(("Error".into(), tr("Could not understand the Path or URI", "No se ha podido abrir la ruta o el URI")))
}

/// `host` owns the tray icon, which shows the errors.
pub fn start(what: Arc<Launch>, host: HWND) {
    let host = host.0 as usize;
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let result = match &*what {
            Launch::Program(p) => run(p, &Windows),
            Launch::Uri(uri) => open(uri),
        };
        if let Err((title, text)) = result {
            sys::notify(HWND(host as _), &title, text);
        }
        if com.is_ok() {
            unsafe { CoUninitialize() };
        }
    });
}

// ---- the real thing ---------------------------------------------------------

struct Windows;

impl Shell for Windows {
    fn start(&self, via: Via, c: &Command) -> Result<u32> {
        match via {
            Via::Explorer => explorer_execute(c, "").map(|_| 0),
            Via::Hidden => start_hidden(c),
            // We already have the privileges, so Windows would not ask: let Explorer, which has not, do it.
            Via::Administrator if unsafe { IsUserAnAdmin() }.as_bool() => explorer_execute(c, "runas").map(|_| 0),
            Via::Administrator => shell_execute(c, w!("runas")),
            Via::OtherUser => shell_execute(c, w!("runAsUser")),
        }
    }
    fn confirm(&self, c: &Command) -> bool {
        // Characters that could disguise the command are shown as codes.
        let literal = |s: &str| -> String {
            s.chars().map(|c| if c < ' ' || ('\u{2028}'..='\u{202E}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c) { format!("\\u{:04X}", c as u32) } else { c.into() }).collect()
        };
        let text = format!(
            "{}\n\n{}\n\n{}: {}\n{}: {}\n{}: {}",
            tr("Continue only if you trust the program and its arguments.", "Continúa solo si confías en el programa y sus argumentos."),
            tr(
                "Allow this shortcut to run the following command as administrator until Keyboard Manager restarts?",
                "¿Permitir que este atajo ejecute lo siguiente como administrador hasta que se reinicie Keyboard Manager?",
            ),
            tr("Program", "Programa"), literal(&c.file), tr("Arguments", "Argumentos"), literal(&c.args), tr("Start in", "Iniciar en"), literal(&c.dir),
        );
        let (text, title) = (wide(&text), wide(tr("Keyboard Manager: Run as administrator?", "Keyboard Manager: ¿ejecutar como administrador?")));
        unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), crate::sys::reading() | MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND) == IDYES }
    }
    fn hide(&self, pid: u32) {
        for _ in 0..20 {
            if main_window(pid, false).is_some() {
                break;
            }
            sleep(Duration::from_millis(50));
        }
        for w in windows_of(pid) {
            if unsafe { IsWindowVisible(w) }.as_bool() {
                let _ = unsafe { ShowWindow(w, SW_HIDE) };
            }
        }
    }
}

fn shell_execute(c: &Command, verb: PCWSTR) -> Result<u32> {
    let (file, args, dir) = (wide(&c.file), wide(&c.args), wide(&c.dir));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        lpDirectory: if c.dir.is_empty() { PCWSTR::null() } else { PCWSTR(dir.as_ptr()) },
        nShow: c.show.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info)?;
        let pid = GetProcessId(info.hProcess);
        let _ = CloseHandle(info.hProcess);
        Ok(pid)
    }
}

/// The desktop is a folder window of Explorer: ask it for its application object.
pub fn explorer_execute(c: &Command, verb: &str) -> Result<()> {
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut hwnd = 0;
        let desktop = windows.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = desktop.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let view: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        let shell: IShellDispatch2 = view.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
        shell.ShellExecute(
            &BSTR::from(&c.file), &VARIANT::from(BSTR::from(&c.args)), &VARIANT::from(BSTR::from(&c.dir)), &VARIANT::from(BSTR::from(verb)), &VARIANT::from(c.show.0),
        )
    }
}

fn start_hidden(c: &Command) -> Result<u32> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let explorer = Process::open(pid, PROCESS_CREATE_PROCESS).ok_or_else(Error::from_thread)?;
        let mut size = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
        let mut buf = vec![0u8; size];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(buf.as_mut_ptr() as _);
        InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)?;
        let (file, dir) = (wide(&c.file), wide(&c.dir));
        let mut line = wide(format!("\"{}\" {}", c.file, c.args).trim_end());
        let mut info = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
        info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        info.StartupInfo.dwFlags = STARTF_USESHOWWINDOW;
        info.StartupInfo.wShowWindow = SW_HIDE.0 as u16;
        let mut process = PROCESS_INFORMATION::default();
        let result = UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize, Some(&explorer.0 as *const _ as _), size_of::<HANDLE>(), None, None).and_then(|_| {
            let dir = if c.dir.is_empty() { PCWSTR::null() } else { PCWSTR(dir.as_ptr()) };
            CreateProcessW(PCWSTR(file.as_ptr()), Some(PWSTR(line.as_mut_ptr())), None, None, false, EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW, None, dir, &info.StartupInfo, &mut process)
        });
        DeleteProcThreadAttributeList(list);
        result?;
        let _ = CloseHandle(process.hThread);
        let _ = CloseHandle(process.hProcess);
        Ok(process.dwProcessId)
    }
}

// ---- running programs -------------------------------------------------------

struct Process(HANDLE);
impl Process {
    fn open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Option<Self> {
        unsafe { OpenProcess(access, false, pid) }.ok().map(Self)
    }
    fn is_running(&self, wait: Duration) -> bool {
        unsafe { WaitForSingleObject(self.0, wait.as_millis() as u32) == WAIT_TIMEOUT }
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Every process, or only the ones of that file.
fn list_processes(name: Option<&str>) -> Vec<u32> {
    let mut pids = vec![];
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return pids };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            if name.is_none_or(|n| String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase() == n.to_lowercase()) {
                pids.push(entry.th32ProcessID);
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    pids
}
pub fn processes(name: &str) -> Vec<u32> {
    list_processes(Some(name))
}

/// Top-level windows, from front to back.
fn windows_of(pid: u32) -> Vec<HWND> {
    unsafe extern "system" fn add(hwnd: HWND, lp: LPARAM) -> BOOL {
        let (pid, found) = unsafe { &mut *(lp.0 as *mut (u32, Vec<HWND>)) };
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)) };
        if owner == *pid {
            found.push(hwnd);
        }
        true.into()
    }
    let mut found = (pid, vec![]);
    let _ = unsafe { EnumWindows(Some(add), LPARAM(&mut found as *mut _ as isize)) };
    found.1
}
pub fn main_window(pid: u32, any: bool) -> Option<HWND> {
    windows_of(pid).into_iter().find(|&w| any || unsafe { IsWindowVisible(w).as_bool() && GetWindow(w, GW_OWNER).is_err() })
}

fn show_program(pid: u32) {
    if let Some(w) = main_window(pid, false) {
        unsafe {
            if w == GetForegroundWindow() {
                return;
            }
            if IsIconic(w).as_bool() {
                let _ = ShowWindow(w, SW_RESTORE);
            }
            // Counts as input, which allows us to change the active window.
            SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(w);
        }
        return;
    }
    // Hidden in the tray, for example.
    windows_of(pid).into_iter().filter(|&w| unsafe { GetWindowTextLengthW(w) } > 0).any(|w| unsafe {
        let _ = ShowWindow(w, SW_RESTORE);
        SetForegroundWindow(w).as_bool()
    });
}

fn close(name: &str) {
    for _ in 0..10 {
        let pids = processes(name);
        if pids.is_empty() {
            return;
        }
        for pid in pids {
            if let Some(w) = main_window(pid, false) {
                // Waits for its answer: it may be asking whether to save.
                unsafe { SendMessageW(w, WM_CLOSE, None, None) };
            }
            sleep(Duration::from_millis(10));
        }
        sleep(Duration::from_millis(100));
    }
}

/// What tells a process from another one that gets the same id later.
#[derive(Clone, PartialEq, Debug)]
pub struct Identity {
    pub pid: u32,
    pub path: PathBuf,
    pub created: u64,
}
pub fn identity(process: HANDLE) -> Option<Identity> {
    let mut path = vec![0; 32768];
    let mut len = path.len() as u32;
    let mut t = [FILETIME::default(); 4];
    let [created, exit, kernel, user] = &mut t;
    unsafe {
        GetProcessTimes(process, created, exit, kernel, user).ok()?;
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len).ok()?;
        Some(Identity { pid: GetProcessId(process), path: String::from_utf16_lossy(&path[..len as usize]).into(), created: (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64 })
    }
}

/// Whether the program was running.
pub fn close_and_end(name: &str) -> bool {
    // Open handles keep the ids from being reused while we look.
    let pinned: Vec<_> = list_processes(None).into_iter().filter_map(|pid| Some((pid, Process::open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?))).collect();
    let pids = processes(name);
    let found: Vec<_> = pinned.iter().filter(|(pid, _)| pids.contains(pid)).filter_map(|(_, p)| identity(p.0)).filter(|i| file_name(&i.path).to_lowercase() == name.to_lowercase()).collect();
    close_and_end_these(&found);
    !pids.is_empty()
}

/// All of them get one second to close by themselves.
pub fn close_and_end_these(targets: &[Identity]) {
    let access = PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
    let open: Vec<_> = targets.iter().filter_map(|t| Some((t.pid, Process::open(t.pid, access).filter(|p| identity(p.0).as_ref() == Some(t))?))).collect();
    let deadline = Instant::now() + Duration::from_secs(1);
    for (pid, p) in &open {
        if let Some(w) = main_window(*pid, false).or_else(|| main_window(*pid, true)) && p.is_running(Duration::ZERO) {
            let _ = unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }
    for (_, p) in &open {
        if p.is_running(deadline.saturating_duration_since(Instant::now())) {
            let _ = unsafe { TerminateProcess(p.0, 0) };
        }
    }
}

/// `None` if the entry does not launch anything.
pub fn parse(entry: &Value) -> Option<Launch> {
    let text = |k: &str| entry[k].as_str().unwrap_or("").to_string();
    let number = |k: &str| entry[k].as_f64().unwrap_or(0.) as i64;
    match number("operationType") {
        1 => Some(Launch::Program(Program {
            path: text("runProgramFilePath"),
            args: text("runProgramArgs"),
            dir: text("runProgramStartInDir"),
            elevation: number("runProgramElevationLevel"),
            running: number("runProgramAlreadyRunningAction"),
            window: number("runProgramStartWindowType"),
            approval: Default::default(),
        })),
        2 => Some(Launch::Uri(text("openUri"))),
        _ => None,
    }
}
