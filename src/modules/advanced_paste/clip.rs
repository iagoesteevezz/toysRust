//! The clipboard, the images in it and the files that "paste as file" makes.
use crate::{app::log_err, sys};
use std::{fs, io, path::{Path, PathBuf}, time::{Duration, SystemTime}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Imaging::*,
        System::{Com::{StructuredStorage::PROPBAG2, *}, DataExchange::*, Memory::*, SystemInformation::GetLocalTime, Variant::VARIANT},
        UI::Shell::{DROPFILES, DragQueryFileW, HDROP},
    },
    core::*,
};

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
const CF_DIBV5: u32 = 17;
const IMAGE_FILES: [&str; 10] = ["bmp", "gif", "ico", "jpg", "jpeg", "png", "tif", "tiff", "webp", "heic"];

/// What there is to paste.
#[derive(Default, Clone)]
pub struct Clip {
    pub text: Option<String>,
    /// The `CF_HTML` block as it is in the clipboard.
    pub html: Option<Vec<u8>>,
    /// An image file, whatever its format.
    pub image: Option<Vec<u8>>,
}

pub enum Out {
    Text(String),
    File(PathBuf),
}

fn html_format() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("HTML Format")) }
}

pub(crate) fn bytes(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let data = HGLOBAL(GetClipboardData(format).ok()?.0);
        let from = GlobalLock(data) as *const u8;
        if from.is_null() {
            return None;
        }
        let all = std::slice::from_raw_parts(from, GlobalSize(data)).to_vec();
        let _ = GlobalUnlock(data);
        Some(all)
    }
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |v| u32::from_le_bytes(v.try_into().unwrap()))
}

/// A bitmap file from the `CF_DIB` block: it only lacks the header of the file.
pub fn bmp_file(dib: &[u8]) -> Vec<u8> {
    let (size, bits, compression, used) = (u32_at(dib, 0), u32_at(dib, 14) & 0xFFFF, u32_at(dib, 16), u32_at(dib, 32));
    let masks = if compression == 3 && size == 40 { 12 } else { 0 };
    let colors = if used == 0 && bits <= 8 { 1 << bits } else { used };
    let offset = 14u32.saturating_add(size).saturating_add(masks).saturating_add(colors.saturating_mul(4));
    let mut file = b"BM".to_vec();
    for v in [14 + dib.len() as u32, 0, offset] {
        file.extend(v.to_le_bytes());
    }
    file.extend(dib);
    file
}

/// The only file of a copy, if it is a picture.
fn image_file() -> Option<PathBuf> {
    unsafe {
        let drop = HDROP(GetClipboardData(CF_HDROP).ok()?.0);
        if DragQueryFileW(drop, u32::MAX, None) != 1 {
            return None;
        }
        let mut name = [0u16; 1024];
        let n = DragQueryFileW(drop, 0, Some(&mut name)) as usize;
        let path = PathBuf::from(String::from_utf16_lossy(&name[..n]));
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        IMAGE_FILES.contains(&extension.as_str()).then_some(path)
    }
}

/// The text of the clipboard, once it is open.
pub(crate) fn text() -> Option<String> {
    bytes(CF_UNICODETEXT).map(|b| {
        let wide: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect();
        String::from_utf16_lossy(&wide)
    })
}

/// Only reads.
pub fn read(owner: HWND) -> Option<Clip> {
    if !sys::open_clipboard(owner) {
        return None;
    }
    let text = text();
    let file = image_file();
    let png = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    let image = bytes(png).or_else(|| bytes(CF_DIBV5).or_else(|| bytes(CF_DIB)).map(|d| bmp_file(&d)));
    let html = bytes(html_format());
    let _ = unsafe { CloseClipboard() };
    let image = file.and_then(|f| fs::read(f).ok()).or(image);
    // Photo viewers offer a useless HTML next to the picture.
    let html = html.filter(|_| text.is_some() || image.is_none());
    Some(Clip { text, html, image })
}

pub(crate) fn put(format: u32, data: &[u8]) -> Option<()> {
    unsafe {
        let copy = GlobalAlloc(GMEM_MOVEABLE, data.len()).ok()?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), GlobalLock(copy) as *mut u8, data.len());
        let _ = GlobalUnlock(copy);
        SetClipboardData(format, Some(HANDLE(copy.0))).ok()?;
        Some(())
    }
}

fn wide_bytes(wide: impl Iterator<Item = u16>) -> Vec<u8> {
    wide.flat_map(u16::to_le_bytes).collect()
}

/// The `CF_HDROP` block of one file.
pub fn drop_list(path: &Path) -> Vec<u8> {
    let head = size_of::<DROPFILES>() as u32;
    let mut data = head.to_le_bytes().to_vec();
    data.resize(head as usize - 4, 0);
    data.extend(1u32.to_le_bytes());
    data.extend(wide_bytes(path.to_string_lossy().encode_utf16().chain([0, 0])));
    data
}

/// Replaces the clipboard. `hidden` keeps the copy out of the history and of other devices.
/// Returns its sequence number afterwards.
pub fn write(owner: HWND, out: &Out, hidden: bool) -> Option<u32> {
    if !sys::open_clipboard(owner) {
        return None;
    }
    let done = (|| {
        unsafe { EmptyClipboard() }.ok()?;
        match out {
            Out::Text(t) => put(CF_UNICODETEXT, &wide_bytes(t.encode_utf16().chain([0])))?,
            Out::File(p) => put(CF_HDROP, &drop_list(p))?,
        }
        if hidden {
            unsafe {
                let _ = SetClipboardData(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")), None);
            }
        }
        Some(())
    })();
    let _ = unsafe { CloseClipboard() };
    // Only now: closing adds the formats Windows derives from the text.
    done.map(|_| unsafe { GetClipboardSequenceNumber() })
}

fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// Premultiplied ARGB rows from the top, and the size.
pub type Pixels = (Vec<u32>, (u32, u32));

pub fn decode(file: &[u8]) -> Result<Pixels> {
    unsafe {
        let factory = factory()?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(file)?;
        let frame = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        converter.GetSize(&mut w, &mut h)?;
        let mut pixels = vec![0u32; w as usize * h as usize];
        converter.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(pixels.as_mut_ptr() as *mut u8, pixels.len() * 4))?;
        Ok((pixels, (w, h)))
    }
}

/// Saves as PNG, or as JPEG with that quality.
pub fn encode((pixels, (w, h)): &Pixels, path: &Path, jpg_quality: Option<i32>) -> Result<()> {
    unsafe {
        let factory = factory()?;
        let raw = std::slice::from_raw_parts(pixels.as_ptr() as *const u8, pixels.len() * 4);
        let bitmap = factory.CreateBitmapFromMemory(*w, *h, &GUID_WICPixelFormat32bppPBGRA, w * 4, raw)?;
        let stream = factory.CreateStream()?;
        let name = sys::wide(&path.to_string_lossy());
        stream.InitializeFromFilename(PCWSTR(name.as_ptr()), GENERIC_WRITE.0)?;
        let container = if jpg_quality.is_some() { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng };
        let encoder = factory.CreateEncoder(container, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let frame = frame.ok_or(Error::from(E_FAIL))?;
        if let (Some(quality), Some(options)) = (jpg_quality, &options) {
            let mut option_name = sys::wide("ImageQuality");
            let option = PROPBAG2 { pstrName: PWSTR(option_name.as_mut_ptr()), ..Default::default() };
            options.Write(1, &option, &VARIANT::from(quality.clamp(1, 100) as f32 / 100.))?;
        }
        frame.Initialize(options.as_ref())?;
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

const DIRECTORY: &str = "PowerToys_AdvancedPaste_";
const MARKER: &str = ".powertoys-advanced-paste-owned";
const OWNED: &str = "PowerToys Advanced Paste temporary directory";

/// A link or junction is never followed.
fn real(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & REPARSE_POINT == 0)
}

fn owned(dir: &Path) -> bool {
    let marker = dir.join(MARKER);
    real(dir) && real(&marker) && fs::read_to_string(marker).is_ok_and(|t| t == OWNED)
}

/// Deletes our directories in `base` older than `age`.
fn clean(base: &Path, age: Duration) {
    for entry in fs::read_dir(base).into_iter().flatten().flatten() {
        let dir = entry.path();
        let old = entry.metadata().and_then(|m| m.created()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d >= age));
        if !entry.file_name().to_string_lossy().starts_with(DIRECTORY) || !old || !owned(&dir) {
            continue;
        }
        for file in fs::read_dir(&dir).into_iter().flatten().flatten().filter(|f| f.file_name() != MARKER) {
            let _ = fs::remove_file(file.path());
        }
        remove_if_empty(&dir);
    }
}

fn remove_if_empty(dir: &Path) {
    if owned(dir) && fs::read_dir(dir).is_ok_and(|mut d| d.all(|f| f.is_ok_and(|f| f.file_name() == MARKER))) {
        let _ = fs::remove_file(dir.join(MARKER));
        let _ = fs::remove_dir(dir);
    }
}

/// The path for a new file, alone in a directory of its own inside `base`.
pub fn new_file(base: &Path, extension: &str) -> io::Result<PathBuf> {
    clean(base, Duration::from_secs(24 * 3600));
    let unique = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("{DIRECTORY}{:x}{unique:x}", std::process::id()));
    fs::create_dir(&dir)?;
    fs::write(dir.join(MARKER), OWNED)?;
    let t = unsafe { GetLocalTime() };
    Ok(dir.join(format!("PowerToys_Paste_{:04}{:02}{:02}{:02}{:02}{:02}.{extension}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)))
}

/// Blocks while whoever received the file reads it, then deletes it.
pub fn remove_later(path: &Path) {
    std::thread::sleep(Duration::from_secs(30));
    log_err("delete a pasted file", fs::remove_file(path));
    if let Some(dir) = path.parent() {
        remove_if_empty(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dib_becomes_a_bitmap_file_that_can_be_read() {
        crate::ocr::start();
        // 2x1, 24 bits, stored bottom up: blue then red.
        let mut dib = vec![];
        for v in [40u32, 2, 1, 1 | 24 << 16, 0, 8, 0, 0, 0, 0] {
            dib.extend(v.to_le_bytes());
        }
        dib.extend([255, 0, 0, 0, 0, 255, 0, 0]);
        let image = decode(&bmp_file(&dib)).unwrap();
        assert_eq!(image, (vec![0xFF0000FF, 0xFFFF0000], (2, 1)));
    }

    /// Like `TransformHelpersTests`: the quality changes the size of the JPEG.
    #[test]
    fn saves_png_and_jpeg() {
        crate::ocr::start();
        let base = std::env::temp_dir().join(format!("toysrust-paste-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let image: Pixels = ((0..64 * 64u32).map(|i| 0xFF00_0000 | i.wrapping_mul(0x9E37_79B9) >> 8).collect(), (64, 64));
        let size = |extension, quality| {
            let path = new_file(&base, extension).unwrap();
            encode(&image, &path, quality).unwrap();
            let data = fs::read(&path).unwrap();
            assert_eq!(decode(&data).unwrap().1, (64, 64));
            (data, path)
        };
        let (png, path) = size("png", None);
        assert_eq!(decode(&png).unwrap(), image);
        assert!(size("jpg", Some(10)).0.len() < size("jpg", Some(100)).0.len());

        // Only our own old directories are cleaned.
        let dir = path.parent().unwrap().to_path_buf();
        let other = base.join(format!("{DIRECTORY}someone"));
        fs::create_dir(&other).unwrap();
        fs::write(other.join("keep"), "x").unwrap();
        clean(&base, Duration::from_secs(3600));
        assert!(path.exists());
        clean(&base, Duration::ZERO);
        assert!(!dir.exists() && other.join("keep").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_list_of_dropped_files() {
        let data = drop_list(Path::new("C:\\a"));
        assert_eq!((u32_at(&data, 0), u32_at(&data, 16), data.len()), (20, 1, 20 + 6 * 2));
    }
}
