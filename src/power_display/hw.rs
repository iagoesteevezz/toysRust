//! The real monitors: DisplayConfig for the list, dxva2 for DDC/CI, WMI for built-in panels.
use super::{engine::{self, Hardware, Mode, Screen, Target}, windows::{Left, settle}};
use crate::app::log_err;
use std::{collections::HashMap, mem::size_of, thread::sleep, time::Duration};
use windows::Win32::{
    Devices::Display::*,
    Foundation::{CloseHandle, HANDLE, LPARAM, POINTL, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION},
    System::{Com::*, Threading::*, Variant::VARIANT, Wmi::*},
};
use windows::core::{BOOL, BSTR, PCWSTR, w};

/// A named mutex held while the guard lives, as PowerToys guards the profiles file.
pub struct Mutex(HANDLE);

impl Mutex {
    /// Waits at most two seconds; a holder stuck for longer is written over rather than blocking.
    pub fn lock(name: PCWSTR) -> Option<Self> {
        let handle = unsafe { CreateMutexW(None, false, name) }.ok()?;
        unsafe { WaitForSingleObject(handle, 2000) };
        Some(Self(handle))
    }
}

impl Drop for Mutex {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

fn text(wide: &[u16]) -> String {
    let n = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..n])
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// `\\?\DISPLAY#MODEL#INSTANCE#{class}` without the class.
fn device_id(path: &str) -> String {
    path.split("#{").next().unwrap_or(path).to_string()
}

/// The id of the display a `WmiMonitorBrightness` instance (`DISPLAY\MODEL\INSTANCE_0`) is about.
fn wmi_id(instance: &str) -> String {
    let base = match instance.rsplit_once('_') {
        Some((base, n)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => base,
        _ => instance,
    };
    format!(r"\\?\{}", base.replace('\\', "#"))
}

type Paths = Vec<DISPLAYCONFIG_PATH_INFO>;
type Modes = Vec<DISPLAYCONFIG_MODE_INFO>;

/// `DISPLAYCONFIG_PATH_ACTIVE` and `DISPLAYCONFIG_PATH_MODE_IDX_INVALID`, which the crate lacks.
const ACTIVE: u32 = 1;
const NO_MODE: u32 = u32::MAX;

fn query(flags: QUERY_DISPLAY_CONFIG_FLAGS) -> Option<(Paths, Modes)> {
    // The topology can change between sizing and querying, so try again.
    for _ in 0..3 {
        let (mut np, mut nm) = (0, 0);
        if unsafe { GetDisplayConfigBufferSizes(flags, &mut np, &mut nm) }.0 != 0 {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if unsafe { QueryDisplayConfig(flags, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None) }.0 == 0 {
            paths.truncate(np as usize);
            modes.truncate(nm as usize);
            return Some((paths, modes));
        }
    }
    None
}

/// The id, the name and whether it is built in, of the display at the end of a path.
fn describe(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(String, String, bool)> {
    let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
        },
        ..Default::default()
    };
    if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0 {
        return None;
    }
    let id = device_id(&text(&target.monitorDevicePath));
    let internal = [
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
    ]
    .contains(&target.outputTechnology);
    (!id.is_empty()).then(|| (id, text(&target.monitorFriendlyDeviceName), internal))
}

/// Whether a display that is not built in is active. None if that cannot be told: the displays cannot be read,
/// none is active, or this is a remote desktop session, whose display is not the PC's.
pub fn external() -> Option<bool> {
    if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 {
        return None;
    }
    let found: Vec<_> = query(QDC_ONLY_ACTIVE_PATHS)?.0.iter().map(describe).collect();
    if found.iter().flatten().any(|(_, _, internal)| !internal) {
        return Some(true);
    }
    (!found.is_empty() && found.iter().all(Option::is_some)).then_some(false)
}

/// The active displays, numbered in the order Windows' settings number them.
pub fn targets() -> Vec<Target> {
    let paths = query(QDC_ONLY_ACTIVE_PATHS).unwrap_or_default().0;
    paths.iter().enumerate().filter_map(|(i, path)| {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
            return None;
        }
        let (id, name, internal) = describe(path)?;
        Some(Target { id, name, gdi: text(&source.viewGdiDeviceName), number: i as u32 + 1, internal })
    })
    .collect()
}

/// Which display of which card a path ends in.
fn end(p: &DISPLAYCONFIG_PATH_INFO) -> (i32, u32, u32) {
    (p.targetInfo.adapterId.HighPart, p.targetInfo.adapterId.LowPart, p.targetInfo.id)
}

/// The picture of the card a path starts from.
fn start(p: &DISPLAYCONFIG_PATH_INFO) -> (i32, u32, u32) {
    (p.sourceInfo.adapterId.HighPart, p.sourceInfo.adapterId.LowPart, p.sourceInfo.id)
}

/// Every display plugged in, once, with the path to use for it: the active one if it has it.
fn plugged(all: &Paths) -> Paths {
    let mut out: Paths = all.iter().filter(|p| p.flags & ACTIVE != 0).copied().collect();
    for p in all.iter().filter(|p| p.targetInfo.targetAvailable.as_bool()) {
        if !out.iter().any(|o| end(o) == end(p)) {
            out.push(*p);
        }
    }
    out
}

/// The desktop without a display. Another takes its place at the origin if it was the main one.
fn without(paths: &Paths, modes: &Modes, gone: &DISPLAYCONFIG_PATH_INFO) -> Option<(Paths, Modes)> {
    let left: Paths = paths.iter().filter(|p| end(p) != end(gone)).copied().collect();
    if left.is_empty() || left.len() == paths.len() {
        return None;
    }
    let mut modes = modes.clone();
    let mut sources: Vec<usize> = left.iter().map(|p| unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize).filter(|i| *i < modes.len()).collect();
    sources.sort_unstable();
    sources.dedup();
    let place = |m: &DISPLAYCONFIG_MODE_INFO| unsafe { m.Anonymous.sourceMode.position };
    let main = sources.iter().map(|i| place(&modes[*i])).min_by_key(|p| p.x.unsigned_abs() + p.y.unsigned_abs())?;
    for i in sources {
        let at = place(&modes[i]);
        modes[i].Anonymous.sourceMode.position = POINTL { x: at.x - main.x, y: at.y - main.y };
    }
    Some((left, modes))
}

/// The active paths and one more, from a picture of the card that nothing uses.
fn with(active: &Paths, all: &Paths, new: &DISPLAYCONFIG_PATH_INFO) -> Option<Paths> {
    if active.iter().any(|p| end(p) == end(new)) {
        return None;
    }
    let mut path = *all.iter().find(|p| end(p) == end(new) && !active.iter().any(|a| start(a) == start(p)))?;
    path.flags |= ACTIVE;
    path.sourceInfo.Anonymous.modeInfoIdx = NO_MODE;
    path.targetInfo.Anonymous.modeInfoIdx = NO_MODE;
    Some(active.iter().copied().chain([path]).collect())
}

/// `how` is `SDC_APPLY`, or `SDC_VALIDATE` to only ask.
fn connect(id: &str, on: bool, how: SET_DISPLAY_CONFIG_FLAGS) -> Option<()> {
    let (active, modes) = query(QDC_ONLY_ACTIVE_PATHS)?;
    let all = query(QDC_ALL_PATHS)?.0;
    let path = *plugged(&all).iter().find(|p| describe(p).is_some_and(|d| super::data::same_id(&d.0, id)))?;
    let save = if how == SDC_APPLY { SDC_APPLY | SDC_SAVE_TO_DATABASE } else { how };
    let supplied = SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES | save;
    let error = if on {
        let paths = with(&active, &all, &path)?;
        // Where Windows remembers it was, with the size and rate it had.
        let bare: Paths = paths.iter().map(|p| {
            let mut p = *p;
            p.sourceInfo.Anonymous.modeInfoIdx = NO_MODE;
            p.targetInfo.Anonymous.modeInfoIdx = NO_MODE;
            p
        }).collect();
        match unsafe { SetDisplayConfig(Some(&bare), None, SDC_TOPOLOGY_SUPPLIED | SDC_ALLOW_PATH_ORDER_CHANGES | how) } {
            0 => 0,
            _ => unsafe { SetDisplayConfig(Some(&paths), Some(&modes), supplied) },
        }
    } else {
        let (paths, modes) = without(&active, &modes, &path)?;
        unsafe { SetDisplayConfig(Some(&paths), Some(&modes), supplied) }
    };
    if error != 0 {
        log_err("Power Display: connect a monitor", Err::<(), _>(std::io::Error::from_raw_os_error(error)));
    }
    (error == 0).then_some(())
}

/// The DDC/CI handle of each external display.
fn physical(targets: &[Target]) -> HashMap<String, HANDLE> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<HMONITOR>)).push(monitor) };
        true.into()
    }
    let mut screens: Vec<HMONITOR> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut screens as *mut _ as isize)) };
    let mut out = HashMap::new();
    for screen in screens {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(screen, &mut info.monitorInfo) }.as_bool() {
            continue;
        }
        let gdi = text(&info.szDevice);
        let mut count = 0;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(screen, &mut count) }.is_err() || count == 0 {
            continue;
        }
        let mut handles = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(screen, &mut handles) }.is_err() {
            continue;
        }
        // Mirrored displays share a screen: their handles come in the order of the targets.
        let mut same = targets.iter().filter(|t| t.gdi == gdi);
        for monitor in handles {
            let handle = monitor.hPhysicalMonitor;
            match same.next() {
                Some(t) if !t.internal => _ = out.insert(t.id.clone(), handle),
                _ => _ = unsafe { DestroyPhysicalMonitor(handle) },
            }
        }
    }
    out
}

struct Wmi(IWbemServices);

impl Wmi {
    fn connect() -> windows::core::Result<Self> {
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let none = BSTR::new();
            let services = locator.ConnectServer(&BSTR::from(r"root\WMI"), &none, &none, &none, 0, &none, None)?;
            // RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE
            CoSetProxyBlanket(&services, 10, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            Ok(Self(services))
        }
    }
    fn all(&self, class: &str) -> Vec<IWbemClassObject> {
        let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let query = BSTR::from(format!("SELECT * FROM {class}"));
        let Ok(rows) = (unsafe { self.0.ExecQuery(&BSTR::from("WQL"), &query, flags, None) }) else { return Vec::new() };
        let mut out = Vec::new();
        loop {
            let mut row = [None];
            let mut got = 0;
            let _ = unsafe { rows.Next(5000, &mut row, &mut got) };
            match (got, row[0].take()) {
                (1, Some(row)) => out.push(row),
                _ => return out,
            }
        }
    }
    /// The row of `class` about the display `id`.
    fn of(&self, class: &str, id: &str) -> Option<IWbemClassObject> {
        self.all(class).into_iter().find(|row| get(row, w!("InstanceName")).and_then(|v| BSTR::try_from(&v).ok()).is_some_and(|n| super::data::same_id(&wmi_id(&String::from_utf16_lossy(&n)), id)))
    }
    fn brightness(&self, id: &str) -> Option<u32> {
        let row = self.of("WmiMonitorBrightness", id)?;
        u32::try_from(&get(&row, w!("CurrentBrightness"))?).ok()
    }
    fn set_brightness(&self, id: &str, percent: u32) -> windows::core::Result<bool> {
        let Some(row) = self.of("WmiMonitorBrightnessMethods", id) else { return Ok(false) };
        let Some(path) = get(&row, w!("__PATH")).and_then(|v| BSTR::try_from(&v).ok()) else { return Ok(false) };
        unsafe {
            let mut class = None;
            self.0.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_FLAG_RETURN_WBEM_COMPLETE, None, Some(&mut class), None)?;
            let (mut input, mut output) = (None, None);
            let Some(class) = class else { return Ok(false) };
            class.GetMethod(w!("WmiSetBrightness"), 0, &mut input, &mut output)?;
            let Some(input) = input else { return Ok(false) };
            let args = input.SpawnInstance(0)?;
            args.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
            args.Put(w!("Brightness"), 0, &VARIANT::from(percent.min(100) as u8), 0)?;
            self.0.ExecMethod(&path, &BSTR::from("WmiSetBrightness"), WBEM_FLAG_RETURN_WBEM_COMPLETE, None, &args, None, None)?;
        }
        Ok(true)
    }
}

fn get(row: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { row.Get(name, 0, &mut value, None, None) }.ok().map(|_| value)
}

/// The machine's monitors. Holds COM objects: make it on the thread that uses it.
pub struct Real {
    handles: HashMap<String, HANDLE>,
    wmi: Option<Wmi>,
    /// The windows of the monitors disconnected here, by monitor.
    left: HashMap<String, Left>,
}

impl Real {
    pub fn new() -> Self {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self { handles: HashMap::new(), left: HashMap::new(), wmi: Wmi::connect().map_err(|e| log_err("Power Display: WMI", Err::<(), _>(e))).ok() }
    }
    fn release(&mut self) {
        for (_, handle) in self.handles.drain() {
            let _ = unsafe { DestroyPhysicalMonitor(handle) };
        }
    }
}

impl Default for Real {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Real {
    fn drop(&mut self) {
        self.release();
    }
}

/// The current mode of a display.
fn current(gdi: &[u16]) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(PCWSTR(gdi.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool().then_some(mode)
}

fn orientation_of(mode: &DEVMODEW) -> u32 {
    unsafe { mode.Anonymous1.Anonymous2.dmDisplayOrientation.0 }
}

/// Tries a mode before applying it for good, as PowerToys does.
fn apply(gdi: &[u16], mode: &DEVMODEW) -> bool {
    let name = PCWSTR(gdi.as_ptr());
    unsafe {
        ChangeDisplaySettingsExW(name, Some(mode), None, CDS_TEST, None) == DISP_CHANGE_SUCCESSFUL
            && ChangeDisplaySettingsExW(name, Some(mode), None, CDS_UPDATEREGISTRY, None) == DISP_CHANGE_SUCCESSFUL
    }
}

impl Hardware for Real {
    fn targets(&mut self) -> Vec<Target> {
        self.release();
        let found = targets();
        self.handles = physical(&found);
        found
    }

    fn screens(&mut self) -> Vec<Screen> {
        let paths = plugged(&query(QDC_ALL_PATHS).unwrap_or_default().0);
        paths.iter().filter_map(|p| describe(p).map(|(id, name, internal)| Screen { id, name: engine::named(&name, internal), internal, on: p.flags & ACTIVE != 0 })).collect()
    }

    fn connect(&mut self, id: &str, on: bool) -> bool {
        let device = |id: &str| targets().into_iter().find(|t| super::data::same_id(&t.id, id)).map(|t| t.gdi);
        if !on {
            let left = device(id).and_then(|d| Left::take(&d));
            let done = connect(id, on, SDC_APPLY).is_some();
            if let Some(mut left) = left.filter(|_| done) {
                settle();
                left.land();
                self.left.insert(id.into(), left);
            }
            return done;
        }
        let left = self.left.remove(id).map(|mut l| {
            l.keep_untouched();
            l
        });
        let done = connect(id, on, SDC_APPLY).is_some();
        if let Some(left) = left {
            if done {
                settle();
                if let Some(d) = device(id) {
                    left.restore(&d);
                }
            } else {
                self.left.insert(id.into(), left);
            }
        }
        done
    }

    fn capabilities(&mut self, id: &str) -> Option<String> {
        let handle = *self.handles.get(id)?;
        // Monitors answer this badly often enough for PowerToys to ask three times.
        for attempt in 0..3 {
            if attempt > 0 {
                sleep(Duration::from_secs(1));
            }
            let mut length = 0;
            if unsafe { GetCapabilitiesStringLength(handle, &mut length) } == 0 || length == 0 {
                continue;
            }
            let mut buffer = vec![0u8; length as usize];
            if unsafe { CapabilitiesRequestAndCapabilitiesReply(handle, &mut buffer) } != 0 {
                let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
                return Some(String::from_utf8_lossy(&buffer[..end]).into_owned());
            }
        }
        None
    }

    fn read(&mut self, id: &str, code: u8) -> Option<(u32, u32)> {
        let handle = *self.handles.get(id)?;
        let (mut current, mut maximum) = (0, 0);
        for attempt in 0..3 {
            if attempt > 0 {
                sleep(Duration::from_millis(100));
            }
            if unsafe { GetVCPFeatureAndVCPFeatureReply(handle, code, None, &mut current, Some(&mut maximum)) } != 0 {
                return Some((current, maximum));
            }
        }
        None
    }

    fn write(&mut self, id: &str, code: u8, value: u32) -> bool {
        self.handles.get(id).is_some_and(|h| unsafe { SetVCPFeature(*h, code, value) } != 0)
    }

    fn panel(&mut self, id: &str) -> Option<u32> {
        self.wmi.as_ref()?.brightness(id)
    }

    fn set_panel(&mut self, id: &str, percent: u32) -> bool {
        self.wmi.as_ref().is_some_and(|w| w.set_brightness(id, percent).map_err(|e| log_err("Power Display: brightness", Err::<(), _>(e))).unwrap_or(false))
    }

    fn mode(&mut self, gdi: &str) -> Option<Mode> {
        let name = wide(gdi);
        let now = current(&name)?;
        let mut rates = Vec::new();
        for i in 0.. {
            let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            if !unsafe { EnumDisplaySettingsW(PCWSTR(name.as_ptr()), ENUM_DISPLAY_SETTINGS_MODE(i), &mut mode) }.as_bool() {
                break;
            }
            // 0 and 1 mean the hardware's default rate.
            if mode.dmPelsWidth == now.dmPelsWidth && mode.dmPelsHeight == now.dmPelsHeight && mode.dmDisplayFrequency > 1 {
                rates.push(mode.dmDisplayFrequency);
            }
        }
        rates.sort_unstable();
        rates.dedup();
        Some(Mode { orientation: orientation_of(&now), rate: now.dmDisplayFrequency, rates })
    }

    fn set_orientation(&mut self, gdi: &str, orientation: u32) -> bool {
        let name = wide(gdi);
        let Some(mut mode) = current(&name) else { return false };
        if (orientation_of(&mode) + orientation) % 2 == 1 {
            std::mem::swap(&mut mode.dmPelsWidth, &mut mode.dmPelsHeight);
        }
        mode.Anonymous1.Anonymous2.dmDisplayOrientation = DEVMODE_DISPLAY_ORIENTATION(orientation);
        mode.dmFields = DM_DISPLAYORIENTATION | DM_PELSWIDTH | DM_PELSHEIGHT;
        apply(&name, &mode)
    }

    fn set_rate(&mut self, gdi: &str, rate: u32) -> bool {
        let name = wide(gdi);
        let Some(mut mode) = current(&name) else { return false };
        mode.dmDisplayFrequency = rate;
        mode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | (mode.dmFields & DM_DISPLAYFIXEDOUTPUT);
        apply(&name, &mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmi_instances_name_the_display() {
        assert_eq!(wmi_id(r"DISPLAY\BOE0900\4&1a2b&0&UID8388688_0"), r"\\?\DISPLAY#BOE0900#4&1a2b&0&UID8388688");
        assert_eq!(device_id(r"\\?\DISPLAY#DELD0B3#5&1&0&UID4353#{e6f07b5f}"), r"\\?\DISPLAY#DELD0B3#5&1&0&UID4353");
    }

    /// A path from picture `from` to display `to`, with its place at `at` of the modes.
    fn path(from: u32, to: u32, at: u32) -> DISPLAYCONFIG_PATH_INFO {
        let mut p = DISPLAYCONFIG_PATH_INFO { flags: if at == NO_MODE { 0 } else { ACTIVE }, ..Default::default() };
        (p.sourceInfo.id, p.targetInfo.id, p.targetInfo.targetAvailable) = (from, to, true.into());
        p.sourceInfo.Anonymous.modeInfoIdx = at;
        p
    }

    #[test]
    fn a_monitor_leaves_the_desktop_and_comes_back() {
        let at = |x, y| {
            let mut m = DISPLAYCONFIG_MODE_INFO::default();
            m.Anonymous.sourceMode.position = POINTL { x, y };
            m
        };
        let places = |m: &Modes| m.iter().map(|m| unsafe { (m.Anonymous.sourceMode.position.x, m.Anonymous.sourceMode.position.y) }).collect::<Vec<_>>();
        let active = vec![path(0, 10, 0), path(1, 11, 1), path(2, 12, 2)];
        let modes = vec![at(0, 0), at(1920, 40), at(3840, 0)];
        // The main one leaves: the nearest is the main one now.
        let (left, moved) = without(&active, &modes, &active[0]).unwrap();
        assert_eq!(left.iter().map(end).collect::<Vec<_>>(), [(0, 0, 11), (0, 0, 12)]);
        assert_eq!(places(&moved)[1..], [(0, 0), (1920, -40)]);
        // Another one leaves: the rest stay where they are.
        assert_eq!(places(&without(&active, &modes, &active[1]).unwrap().1), places(&modes));
        assert!(without(&active[..1].to_vec(), &modes, &active[0]).is_none(), "never the last one");
        // It comes back from a picture nobody uses, not as a copy of another.
        let mut all = active[..2].to_vec();
        all.extend([path(0, 12, NO_MODE), path(1, 12, NO_MODE), path(2, 12, NO_MODE), path(3, 12, NO_MODE)]);
        assert_eq!(plugged(&all).iter().map(|p| (p.targetInfo.id, p.flags)).collect::<Vec<_>>(), [(10, 1), (11, 1), (12, 0)]);
        let now = with(&active[..2].to_vec(), &all, &all[2]).unwrap();
        assert_eq!((now.len(), start(&now[2]).2, now[2].flags), (3, 2, ACTIVE));
        assert!(with(&active, &all, &active[0]).is_none(), "it is on already");
    }

    /// Asks Windows whether each monitor could leave, without doing it.
    #[test]
    #[ignore = "asks about this machine's monitors"]
    fn windows_would_let_each_monitor_go() {
        let screens = Real::new().screens();
        println!("{:?}", screens.iter().map(|s| (&s.name, s.on)).collect::<Vec<_>>());
        let on = screens.iter().filter(|s| s.on).count();
        for s in &screens {
            assert_eq!(connect(&s.id, !s.on, SDC_VALIDATE).is_some(), !s.on || on > 1, "{}", s.name);
        }
    }

    /// Only reads: never add a write here, the monitors are the user's.
    #[test]
    #[ignore = "asks this machine's monitors what they are"]
    fn reads_this_machine() {
        let mut real = Real::new();
        for t in real.targets() {
            println!("{t:?}");
            if t.internal {
                println!("  panel brightness {:?}", real.panel(&t.id));
            } else if let Some(caps) = real.capabilities(&t.id) {
                println!("  {caps}\n  brightness {:?}", real.read(&t.id, 0x10));
            }
            println!("  {:?}", real.mode(&t.gdi));
        }
    }
}
