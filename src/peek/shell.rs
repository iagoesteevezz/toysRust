//! What the Windows shell knows: what is selected in Explorer, and the names, pictures and details of files.
use crate::app::{log_err, tr};
use crate::sys;
use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
        System::{Com::*, Ole::IOleWindow, SystemServices::SFGAO_FOLDER, Time::*, Variant::VARIANT},
        UI::{Shell::*, Shell::Common::ITEMIDLIST, WindowsAndMessaging::*},
    },
    core::*,
};

const PKEY_SIZE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac), pid: 12 };

/// The view of a folder window, or of the desktop, that a file is being looked at from.
pub struct Folder {
    view: IFolderView2,
}

/// Desktop windows have the icons in a child.
pub fn is_desktop(w: HWND) -> bool {
    matches!(crate::win::class(w).as_str(), "Progman" | "WorkerW") && unsafe { FindWindowExW(Some(w), None, w!("SHELLDLL_DefView"), None) }.is_ok()
}

fn view_of(app: &impl Interface) -> Result<(IShellBrowser, IFolderView2)> {
    let provider: IServiceProvider = app.cast()?;
    let browser: IShellBrowser = unsafe { provider.QueryService(&SID_STopLevelBrowser) }?;
    let view = unsafe { browser.QueryActiveShellView() }?.cast()?;
    Ok((browser, view))
}

impl Folder {
    /// The folder shown by this Explorer window (its active tab) or desktop.
    pub fn of(window: HWND) -> Option<Folder> {
        unsafe {
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
            if is_desktop(window) {
                let mut hwnd = 0;
                let desktop = windows.FindWindowSW(&VARIANT::default(), &VARIANT::default(), SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH).ok()?;
                return view_of(&desktop).ok().map(|(_, view)| Folder { view });
            }
            // With tabs, each one is a shell window with the same frame.
            let tab = FindWindowExW(Some(window), None, w!("ShellTabWindowClass"), None).ok();
            for i in 0..windows.Count().ok()? {
                let Ok(item) = windows.Item(&VARIANT::from(i)) else { continue };
                let Ok(app) = item.cast::<IWebBrowserApp>() else { continue };
                if app.HWND().is_ok_and(|h| h.0 == window.0 as isize)
                    && let Ok((browser, view)) = view_of(&app)
                    && tab.is_none_or(|tab| browser.cast::<IOleWindow>().and_then(|w| w.GetWindow()).is_ok_and(|w| w == tab))
                {
                    return Some(Folder { view });
                }
            }
            None
        }
    }

    /// A path, or for "This PC" and the like the name the shell knows it by.
    pub fn name(&self) -> Option<String> {
        unsafe {
            let pidl = self.view.GetFolder::<IPersistFolder2>().ok()?.GetCurFolder().ok()?;
            let name = SHGetNameFromIDList(pidl, SIGDN_DESKTOPABSOLUTEPARSING);
            CoTaskMemFree(Some(pidl as _));
            let name = name.ok()?;
            let text = name.to_string().ok();
            CoTaskMemFree(Some(name.0 as _));
            text
        }
    }

    fn items(&self, flags: _SVGIO) -> Option<IShellItemArray> {
        unsafe { self.view.Items::<IShellItemArray>(flags) }.ok().filter(|a| unsafe { a.GetCount() }.is_ok_and(|n| n > 0))
    }

    /// What is selected, and what can be walked through: the selection, or if it is one file the
    /// whole folder; with the position of the first one to show.
    pub fn selection(&self) -> Option<(IShellItemArray, usize)> {
        let selected = self.items(SVGIO_SELECTION)?;
        if unsafe { selected.GetCount() }.unwrap_or(0) > 1 {
            return Some((selected, 0));
        }
        let first = unsafe { selected.GetItemAt(0) }.ok()?;
        let Some(all) = self.items(SVGIO_ALLVIEW) else { return Some((selected, 0)) };
        let at = (0..unsafe { all.GetCount() }.unwrap_or(0)).find(|&i| unsafe { all.GetItemAt(i).and_then(|item| item.Compare(&first, SICHINT_CANONICAL.0 as u32)) }.is_ok_and(|c| c == 0));
        Some(match at {
            Some(at) => (all, at as usize),
            None => (selected, 0),
        })
    }

    /// The folder it shows, if it is one on disk.
    pub fn itself(&self) -> Option<IShellItem> {
        let folder: IShellItem = unsafe { self.view.GetFolder() }.ok()?;
        path_of(&folder).is_some_and(|p| p.is_dir()).then_some(folder)
    }

    /// Selects it in the window, without taking the focus from ours.
    pub fn select(&self, item: &IShellItem) {
        unsafe {
            let Ok(id) = SHGetIDListFromObject(item) else { return };
            let child = ILFindLastID(id) as *const ITEMIDLIST;
            let flags = SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_ENSUREVISIBLE.0 | SVSI_FOCUSED.0 | SVSI_NOTAKEFOCUS.0;
            log_err("select in Explorer", self.view.SelectAndPositionItems(1, &child, None, flags as u32));
            ILFree(Some(id));
        }
    }

    /// How many items a row of the view holds, in the views that lay them out in a grid.
    pub fn columns(&self) -> usize {
        unsafe {
            let grid = [FVM_ICON, FVM_SMALLICON, FVM_THUMBNAIL, FVM_TILE].iter().any(|m| self.view.GetCurrentViewMode().is_ok_and(|v| v == m.0 as u32));
            if !grid {
                return 1;
            }
            let position = |i: i32| -> Option<POINT> {
                let id = self.view.Item(i).ok()?;
                let at = self.view.GetItemPosition(id);
                ILFree(Some(id));
                at.ok()
            };
            let Some(first) = position(0) else { return 1 };
            (1..1000).find(|&i| position(i).is_none_or(|p| p.y != first.y)).unwrap_or(1) as usize
        }
    }
}

pub fn item(path: &std::path::Path) -> Result<IShellItem> {
    let wide = sys::wide(&path.to_string_lossy());
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }
}

pub fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    unsafe {
        let p = item.GetDisplayName(kind).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// The path of a file or folder on disk; None for things like the Recycle Bin.
/// How the shell names what has no path, such as `::{645FF040-…}`.
pub fn parsing_name(item: &IShellItem) -> Option<String> {
    name(item, windows::Win32::UI::Shell::SIGDN_DESKTOPABSOLUTEPARSING)
}

pub fn path_of(item: &IShellItem) -> Option<PathBuf> {
    name(item, SIGDN_FILESYSPATH).map(PathBuf::from)
}

/// Name with the extension even when Explorer hides it.
pub fn file_name(item: &IShellItem) -> String {
    match path_of(item).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) {
        Some(n) => n,
        None => name(item, SIGDN_NORMALDISPLAY).unwrap_or_default(),
    }
}

/// What Explorer calls this kind of file.
pub fn type_name(path: &std::path::Path) -> String {
    let wide = sys::wide(&path.to_string_lossy());
    let mut info = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME) };
    String::from_utf16_lossy(&info.szTypeName).trim_end_matches('\0').to_string()
}

/// A date and time as the user writes them.
pub fn date_text(t: std::time::SystemTime) -> String {
    use windows::Win32::Globalization::*;
    // FILETIME counts 100 ns since 1601.
    let since = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() / 100 + 116_444_736_000_000_000;
    let file = FILETIME { dwLowDateTime: since as u32, dwHighDateTime: (since >> 32) as u32 };
    unsafe {
        let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        if FileTimeToSystemTime(&file, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
        let (mut date, mut time) = ([0u16; 80], [0u16; 40]);
        let d = GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&local), PCWSTR::null(), Some(&mut date), PCWSTR::null());
        let h = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&local), PCWSTR::null(), Some(&mut time));
        format!("{} {}", String::from_utf16_lossy(&date[..(d - 1).max(0) as usize]), String::from_utf16_lossy(&time[..(h - 1).max(0) as usize]))
    }
}

pub use super::raster::Pixels;

/// The picture Explorer shows for it: its thumbnail, or the icon of its type.
pub fn thumbnail(item: &IShellItem, size: i32) -> Option<Pixels> {
    unsafe {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let bitmap = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT).ok()?;
        let mut info = BITMAP::default();
        let read = GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _));
        let (width, height) = (info.bmWidth, info.bmHeight.abs());
        let mut data = vec![0u8; (width.max(0) * height * 4) as usize];
        let mut header = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = CreateCompatibleDC(None);
        let lines = if read > 0 && !data.is_empty() { GetDIBits(dc, bitmap, 0, height as u32, Some(data.as_mut_ptr() as *mut _), &mut header, DIB_RGB_COLORS) } else { 0 };
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        if lines == 0 {
            return None;
        }
        // Without any alpha at all, it is opaque.
        if data.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
            data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        }
        data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| {
            let a = p[3];
            p[..3].iter_mut().for_each(|c| *c = (*c).min(a));
        });
        Some(Pixels { width: width as u32, height: height as u32, data })
    }
}

/// An entry of an archive: path inside it, size, and whether it is a folder.
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub folder: bool,
    pub depth: usize,
}

/// The contents of anything the shell opens as a folder, such as a zip, up to `limit` entries,
/// folders before files at each level. Returns whether all fitted.
pub fn entries(folder: &IShellItem, depth: usize, limit: usize, out: &mut Vec<Entry>, stop: &dyn Fn() -> bool) -> bool {
    let Ok(children) = (unsafe { folder.BindToHandler::<_, IEnumShellItems>(None::<&IBindCtx>, &BHID_EnumItems) }) else { return true };
    let mut here = vec![];
    loop {
        let mut one = [None];
        if unsafe { children.Next(&mut one, None) }.is_err() || stop() {
            break;
        }
        let Some(child) = one[0].take() else { break };
        // A zip inside is also a folder to the shell, but here it is a file.
        let folder = unsafe { child.GetAttributes(SFGAO_FOLDER | windows::Win32::System::SystemServices::SFGAO_STREAM) }.is_ok_and(|a| a.0 & SFGAO_FOLDER.0 != 0 && a.0 & windows::Win32::System::SystemServices::SFGAO_STREAM.0 == 0);
        let size = child.cast::<IShellItem2>().and_then(|i| unsafe { i.GetUInt64(&PKEY_SIZE) }).unwrap_or(0);
        let name = name(&child, SIGDN_PARENTRELATIVEPARSING).unwrap_or_default();
        here.push((!folder, name.to_lowercase(), Entry { name, size, folder, depth }, child));
        if here.len() + out.len() > limit {
            break;
        }
    }
    here.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    for (_, _, entry, child) in here {
        if out.len() >= limit {
            return false;
        }
        let folder = entry.folder;
        out.push(entry);
        if folder && depth < 32 && !entries(&child, depth + 1, limit, out, stop) {
            return false;
        }
    }
    true
}

/// The name of the program that opens this kind of file.
pub fn default_app(ext: &str) -> Option<String> {
    if ext.is_empty() {
        return None;
    }
    let ext = sys::wide(&format!(".{ext}"));
    let ask = |what| {
        let mut out = [0u16; 1024];
        let mut len = out.len() as u32;
        unsafe { AssocQueryStringW(ASSOCF_NONE, what, PCWSTR(ext.as_ptr()), None, Some(PWSTR(out.as_mut_ptr())), &mut len) }.ok().ok()?;
        Some(String::from_utf16_lossy(&out[..(len as usize).saturating_sub(1)]))
    };
    // Without a program, Windows answers with the one that asks which.
    if ask(ASSOCSTR_EXECUTABLE).is_some_and(|exe| exe.to_ascii_lowercase().ends_with("openwith.exe")) {
        return None;
    }
    ask(ASSOCSTR_FRIENDLYAPPNAME).filter(|name| !name.is_empty())
}

/// Opens it with its program; without one, Windows asks which.
pub fn open(path: &std::path::Path, ask: bool) {
    let wide = sys::wide(&path.to_string_lossy());
    unsafe {
        let started = ShellExecuteW(None, if ask { w!("openas") } else { w!("open") }, PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL);
        if started.0 as usize <= 32 && !ask {
            ShellExecuteW(None, w!("openas"), PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL);
        }
    }
}

/// Sends it to the Recycle Bin. Err holds the message to show.
pub fn delete(path: &std::path::Path, owner: HWND) -> std::result::Result<(), String> {
    let mut from: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW { hwnd: owner, wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_WANTNUKEWARNING).0 as u16, ..Default::default() };
    let code = unsafe { SHFileOperationW(&mut op) };
    // A cancelled question leaves the file, without an error to show.
    match code {
        0 if !path.exists() => Ok(()),
        0 | 1223 => Err(String::new()),
        _ => Err(format!("{} {code}", tr("Could not delete the file. Error", "No se pudo eliminar el archivo. Error"))),
    }
}
