//! What Command Palette asks Windows besides what PowerToys Run's plugins already do.
use super::pages::{Clip, Sys};
use crate::{run::{network::Adapter, onenote, os::System, plugins::{App, Browser, Host, RegKey, Service, Win}, terminal::Terminal, timedate::Moment, vscode}, ui::gfx::Image};
use crate::modules::advanced_paste::keep;
use std::{cell::RefCell, path::Path, rc::Rc};
use windows::{
    ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItem, ClipboardHistoryItemsResultStatus, SetHistoryItemAsContentStatus, StandardDataFormats},
    Storage::Streams::DataReader,
    Win32::{Foundation::E_BOUNDS, Graphics::Imaging::*, System::{Com::*, Registry::*}},
    core::*,
};

pub struct Windows {
    pub base: Rc<System>,
    /// Read once per showing: each answer goes through the system.
    clipboard: RefCell<Option<Vec<Clip>>>,
}

impl Windows {
    pub fn new(base: Rc<System>) -> Self {
        Self { base, clipboard: Default::default() }
    }
    pub fn forget(&self) {
        self.clipboard.take();
    }
}

fn items() -> Result<Vec<ClipboardHistoryItem>> {
    let result = Clipboard::GetHistoryItemsAsync()?.join()?;
    if result.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(vec![]);
    }
    Ok(result.Items()?.into_iter().collect())
}

/// Windows' history with what Advanced Paste keeps, if it is on.
pub fn history(root: &Path) -> Vec<Clip> {
    let windows = windows_history().map_err(|e| crate::app::log_err("read the clipboard history", Err::<(), _>(e))).unwrap_or_default();
    keep::join(windows, &keep::load(&keep::path(root), keep::now()))
}

/// The text of one of the entries that Advanced Paste keeps.
fn kept(root: &Path, id: &str) -> Option<String> {
    let time = keep::time_of(id)?;
    keep::load(&keep::path(root), keep::now()).into_iter().find(|e| e.time == time).map(|e| e.text)
}

fn find(id: &str) -> Result<ClipboardHistoryItem> {
    // E_BOUNDS: it has left the history.
    items()?.into_iter().find(|item| item.Id().is_ok_and(|i| i.to_string_lossy() == id)).ok_or_else(|| E_BOUNDS.into())
}

/// A `DateTime` (100 ns since 1601) as milliseconds since 1970.
fn unix_ms(universal: i64) -> i64 {
    universal / 10_000 - 11_644_473_600_000
}

/// The texts and pictures of Windows' history; the pictures themselves are read by `picture`.
fn windows_history() -> Result<Vec<Clip>> {
    let (text, bitmap) = (StandardDataFormats::Text()?, StandardDataFormats::Bitmap()?);
    Ok(items()?
        .into_iter()
        .filter_map(|item| {
            let view = item.Content().ok()?;
            let text = if view.Contains(&text).ok()? {
                Some(view.GetTextAsync().ok()?.join().ok()?.to_string_lossy()).filter(|t| !t.trim().is_empty())?
            } else {
                view.Contains(&bitmap).ok().filter(|&yes| yes)?;
                String::new()
            };
            Some(Clip { id: item.Id().ok()?.to_string_lossy(), text, time: unix_ms(item.Timestamp().ok()?.universal_time) })
        })
        .collect())
}

/// The size made to fit in a square of `side`, never larger.
fn fit((w, h): (u32, u32), side: u32) -> (u32, u32) {
    let (long, side) = (w.max(h), side.max(1));
    if long <= side {
        return (w, h);
    }
    let scale = |v: u32| ((v as u64 * side as u64 / long as u64) as u32).max(1);
    (scale(w), scale(h))
}

pub fn picture(id: &str, side: u32) -> Result<Image> {
    let stream = find(id)?.Content()?.GetBitmapAsync()?.join()?.OpenReadAsync()?.join()?;
    let size = u32::try_from(stream.Size()?)?;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let mut bytes = vec![0u8; reader.LoadAsync(size)?.join()? as usize];
    reader.ReadBytes(&mut bytes)?;
    unsafe {
        // Fails harmlessly if the thread has it already.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let source = factory.CreateStream()?;
        source.InitializeFromMemory(&bytes)?;
        let decoder = factory.CreateDecoderFromStream(&source, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(&decoder.GetFrame(0)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        converter.GetSize(&mut w, &mut h)?;
        let (w, h) = fit((w, h), side);
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&converter, w, h, WICBitmapInterpolationModeFant)?;
        let mut raw = vec![0u8; w as usize * h as usize * 4];
        scaler.CopyPixels(std::ptr::null(), w * 4, &mut raw)?;
        let pixels = raw.as_chunks::<4>().0.iter().map(|p| u32::from_le_bytes(*p)).collect();
        Ok(Image { size: (w, h), pixels: Rc::new(pixels) })
    }
}

/// From both histories: the text of an entry of Windows' goes from ours too.
pub fn delete_clip(root: &Path, id: &str) {
    let text = match keep::time_of(id) {
        Some(_) => kept(root, id),
        None => {
            let item = find(id);
            let text = item.as_ref().ok().and_then(|i| Some(i.Content().ok()?.GetTextAsync().ok()?.join().ok()?.to_string_lossy()));
            crate::app::log_err("delete a copied entry", item.and_then(|item| Clipboard::DeleteItemFromHistory(&item)).map(drop));
            text
        }
    };
    if let Some(text) = text {
        keep::change(&keep::path(root), |all| all.retain(|e| e.text != text));
    }
}

/// Puts an entry of the history back on the clipboard.
pub fn use_clip(root: &Path, id: &str) -> bool {
    if keep::time_of(id).is_some() {
        return kept(root, id).is_some_and(|text| crate::sys::set_clipboard(&text));
    }
    match find(id).and_then(|item| Clipboard::SetHistoryItemAsContent(&item)) {
        Ok(status) => status == SetHistoryItemAsContentStatus::Success,
        Err(e) => {
            crate::app::log_err("use a copied entry", Err::<(), _>(e));
            false
        }
    }
}

fn subkeys(path: PCWSTR) -> Vec<String> {
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_READ, &mut key) }.is_err() {
        return vec![];
    }
    let mut out = vec![];
    let mut name = [0u16; 512];
    for i in 0..200 {
        let mut len = name.len() as u32;
        if unsafe { RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) }.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&name[..len as usize]));
    }
    let _ = unsafe { RegCloseKey(key) };
    out
}

impl Sys for Windows {
    fn clipboard(&self) -> Vec<Clip> {
        self.clipboard.borrow_mut().get_or_insert_with(|| history(&self.base.root)).clone()
    }
    fn clip_picture(&self, id: &str, side: u32) -> Option<Image> {
        picture(id, side).map_err(|e| crate::app::log_err("read a copied picture", Err::<(), _>(e))).ok()
    }
    fn delete_clip(&self, id: &str) {
        delete_clip(&self.base.root, id);
        self.forget();
    }
    fn rdp_servers(&self) -> Vec<String> {
        subkeys(w!(r"Software\Microsoft\Terminal Server Client\Servers"))
    }
}

/// Run's plugins keep asking Run's host.
impl Host for Windows {
    fn apps(&self) -> Rc<Vec<App>> {
        self.base.apps()
    }
    fn windows(&self) -> Vec<Win> {
        self.base.windows()
    }
    fn services(&self) -> Vec<Service> {
        self.base.services()
    }
    fn registry(&self, root: &str, path: &str) -> Option<RegKey> {
        self.base.registry(root, path)
    }
    fn list(&self, dir: &str) -> Option<Vec<(String, bool)>> {
        self.base.list(dir)
    }
    fn kind(&self, path: &str) -> Option<bool> {
        self.base.kind(path)
    }
    fn env(&self) -> Vec<(String, String)> {
        self.base.env()
    }
    fn command(&self, name: &str) -> Option<String> {
        self.base.command(name)
    }
    fn shell_history(&self) -> Vec<(String, i64)> {
        self.base.shell_history()
    }
    fn decimal(&self) -> char {
        self.base.decimal()
    }
    fn now(&self) -> Moment {
        self.base.now()
    }
    fn offset_at(&self, unix_ms: i64) -> i32 {
        self.base.offset_at(unix_ms)
    }
    fn time_text(&self, m: &Moment, seconds: bool) -> String {
        self.base.time_text(m, seconds)
    }
    fn date_text(&self, m: &Moment, weekday: bool) -> String {
        self.base.date_text(m, weekday)
    }
    fn day_name(&self, weekday: u32) -> String {
        self.base.day_name(weekday)
    }
    fn month_name(&self, month: u32) -> String {
        self.base.month_name(month)
    }
    fn first_day_of_week(&self) -> u32 {
        self.base.first_day_of_week()
    }
    fn week_rule(&self) -> i64 {
        self.base.week_rule()
    }
    fn browser(&self) -> Browser {
        self.base.browser()
    }
    fn uefi(&self) -> bool {
        self.base.uefi()
    }
    fn hold(&self, on: bool) {
        self.base.hold(on)
    }
    fn general(&self) -> serde_json::Value {
        self.base.general()
    }
    fn terminals(&self) -> Vec<Terminal> {
        self.base.terminals()
    }
    fn everything(&self) -> bool {
        self.base.everything()
    }
    fn files(&self, text: &str, excluded: &[String], everything: bool) -> Vec<(String, String)> {
        self.base.files(text, excluded, everything)
    }
    fn adapters(&self) -> Vec<Adapter> {
        self.base.adapters()
    }
    fn vscode(&self) -> Vec<vscode::Source> {
        self.base.vscode()
    }
    fn onenote(&self, text: &str) -> Vec<onenote::Page> {
        self.base.onenote(text)
    }
}

#[cfg(test)]
#[test]
fn clip_time_and_picture_size() {
    assert_eq!(unix_ms(116_444_736_000_000_000 + 10_000), 1);
    assert_eq!((fit((400, 200), 100), fit((50, 80), 100), fit((1000, 1), 10)), ((100, 50), (50, 80), (10, 1)));
}
