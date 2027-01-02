//! Reading files, off the window's thread: each file looked at gets a thread of its own, which
//! sends what it finds and gives up as soon as another file is chosen.
use super::{database, kind::{self, Kind}, markdown, page, web, raster::{pixels, wic}, shell::{self, Entry, Pixels}};
pub use super::raster::page;
use crate::{app::tr, file_windows::Mail, sys};
use std::{hash::{Hash, Hasher}, io::Read, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicU64, Ordering}}};
use windows::{
    Data::Pdf::PdfDocument,
    Storage::StorageFile,
    Win32::{
        Foundation::{GENERIC_READ, PROPERTYKEY},
        Graphics::Imaging::*,
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW},
        System::Com::*,
        UI::Shell::{IShellItem, IShellItem2, SHCreateItemFromParsingName, SHQUERYRBINFO, SHQueryRecycleBinW},
    },
    core::*,
};

const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };
const PKEY_ARTIST: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x56a3372e_ce9c_11d2_9f0e_006097c686f6), pid: 2 };
const PKEY_ALBUM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x56a3372e_ce9c_11d2_9f0e_006097c686f6), pid: 4 };
/// Larger pictures are shrunk: Direct2D cannot hold them and no screen can show them.
const LARGEST: u32 = 8192;
const MARKDOWN_LIMIT: u64 = 1 << 20;
const ENTRIES: usize = 3000;
/// Memory for the frames of an animation.
const ANIMATION: u64 = 256 << 20;

#[derive(Clone, Copy)]
pub struct Limits {
    pub text_bytes: u64,
    pub format_json: bool,
    /// Web files, Markdown and code go to the web view; only where it is installed.
    pub web: bool,
    pub wrap: bool,
    pub font: f32,
}

/// What is known about any file, for the tooltip and the card.
#[derive(Default, Clone)]
pub struct Details {
    pub kind: String,
    pub modified: String,
    pub created: String,
    /// None while unknown.
    pub size: Option<u64>,
}

pub enum Content {
    /// Icon and details; `note` says why there is nothing better.
    Card { icon: Option<Pixels>, note: String, used: Option<f32> },
    /// The same for a folder or drive, whose parts come later.
    Folder { icon: Option<Pixels>, note: String },
    /// Frames with how long each one stays, and the size of the original.
    Image { frames: Vec<(Pixels, u32)>, size: (u32, u32) },
    Svg { data: Vec<u8>, size: (f32, f32) },
    Text(Vec<String>),
    /// A page for the web view, which may load what is under `folder`.
    Web { url: String, folder: String },
    Markdown(Vec<markdown::Block>),
    /// Sizes of the pages in device-independent pixels.
    Pdf { document: PdfDocument, pages: Vec<(f32, f32)> },
    Audio { cover: Option<Pixels>, tags: Vec<String> },
    Video,
    Archive { entries: Vec<Entry>, all: bool },
    /// A preview handler installed in Windows, created by the window.
    Handler(GUID),
}

pub enum Found {
    Details(Details),
    Content(Content),
    /// Bytes, files and folders counted so far, and whether that is all.
    FolderSize(u64, u64, u64, bool),
    /// What the folder holds, the largest first, and whether some of it could not be opened.
    Parts(Vec<Part>, bool),
    Page(usize, Option<Pixels>),
}

#[derive(Clone)]
pub struct Job {
    pub mail: Mail<(u64, Found)>,
    pub latest: Arc<AtomicU64>,
    pub id: u64,
}

impl Job {
    fn stale(&self) -> bool {
        self.latest.load(Ordering::Relaxed) != self.id
    }
    pub fn send(&self, found: Found) {
        self.mail.send((self.id, found));
    }
}

fn query(reader: &IWICMetadataQueryReader, name: PCWSTR) -> Option<u32> {
    let mut value = Default::default();
    unsafe { reader.GetMetadataByName(name, &mut value) }.ok()?;
    u32::try_from(&value).ok()
}

/// One picture, turned as the camera says and no larger than `largest`.
fn still(factory: &IWICImagingFactory, frame: &IWICBitmapFrameDecode, largest: u32) -> Result<(Pixels, (u32, u32))> {
    unsafe {
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height)?;
        let mut source: IWICBitmapSource = frame.cast()?;
        let orientation = frame.GetMetadataQueryReader().ok().and_then(|r| query(&r, w!("System.Photo.Orientation"))).unwrap_or(1);
        if width.max(height) > largest {
            let k = largest as f64 / width.max(height) as f64;
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&source, (width as f64 * k).max(1.) as u32, (height as f64 * k).max(1.) as u32, WICBitmapInterpolationModeFant)?;
            source = scaler.cast()?;
        }
        let turn = match orientation {
            2 => WICBitmapTransformFlipHorizontal,
            3 => WICBitmapTransformRotate180,
            4 => WICBitmapTransformFlipVertical,
            5 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
            6 => WICBitmapTransformRotate90,
            7 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
            8 => WICBitmapTransformRotate270,
            _ => WICBitmapTransformRotate0,
        };
        if turn != WICBitmapTransformRotate0 {
            let rotator = factory.CreateBitmapFlipRotator()?;
            // Turning a scaled or decoding source directly is very slow: hold it in memory first.
            let held = factory.CreateBitmapFromSource(&source, WICBitmapCacheOnLoad)?;
            rotator.Initialize(&held, turn)?;
            source = rotator.cast()?;
        }
        if orientation >= 5 {
            (width, height) = (height, width);
        }
        Ok((pixels(factory, &source)?, (width, height)))
    }
}

/// Puts the frames of a GIF together: each one only holds what changed.
fn animation(factory: &IWICImagingFactory, decoder: &IWICBitmapDecoder, count: u32) -> Result<Content> {
    unsafe {
        let screen = decoder.GetMetadataQueryReader()?;
        let (width, height) = (query(&screen, w!("/logscrdesc/Width")).unwrap_or(0), query(&screen, w!("/logscrdesc/Height")).unwrap_or(0));
        if width == 0 || height == 0 || width.max(height) > LARGEST {
            return Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL));
        }
        let mut canvas = vec![0u8; (width * height * 4) as usize];
        let mut frames = vec![];
        for i in 0..count {
            if canvas.len() as u64 * (i as u64 + 1) > ANIMATION {
                break;
            }
            let frame = decoder.GetFrame(i)?;
            let info = frame.GetMetadataQueryReader()?;
            let (left, top) = (query(&info, w!("/imgdesc/Left")).unwrap_or(0), query(&info, w!("/imgdesc/Top")).unwrap_or(0));
            // Hundredths of a second; browsers slow down the absurdly fast ones.
            let delay = query(&info, w!("/grctlext/Delay")).unwrap_or(10);
            let disposal = query(&info, w!("/grctlext/Disposal")).unwrap_or(1);
            let part = pixels(factory, &frame.cast()?)?;
            let before = (disposal == 3).then(|| canvas.clone());
            let rows = part.height.min(height.saturating_sub(top));
            let columns = part.width.min(width.saturating_sub(left));
            for y in 0..rows {
                for x in 0..columns {
                    let from = ((y * part.width + x) * 4) as usize;
                    let to = (((y + top) * width + x + left) * 4) as usize;
                    if part.data[from + 3] != 0 {
                        canvas[to..to + 4].copy_from_slice(&part.data[from..from + 4]);
                    }
                }
            }
            frames.push((Pixels { width, height, data: canvas.clone() }, if delay < 2 { 100 } else { delay * 10 }));
            match (disposal, before) {
                (2, _) => {
                    for y in top..top + rows {
                        let at = ((y * width + left) * 4) as usize;
                        canvas[at..at + columns as usize * 4].fill(0);
                    }
                }
                (_, Some(before)) => canvas = before,
                _ => {}
            }
        }
        Ok(Content::Image { frames, size: (width, height) })
    }
}

fn image(path: &Path) -> Result<Content> {
    let factory = wic()?;
    let wide = sys::wide(&path.to_string_lossy());
    unsafe {
        let decoder = factory.CreateDecoderFromFilename(PCWSTR(wide.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let count = decoder.GetFrameCount()?;
        if count > 1 && decoder.GetContainerFormat()? == GUID_ContainerFormatGif {
            return animation(&factory, &decoder, count);
        }
        let (picture, size) = still(&factory, &decoder.GetFrame(0)?, LARGEST)?;
        Ok(Content::Image { frames: vec![(picture, 0)], size })
    }
}

fn pdf(path: &Path) -> Result<Content> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?;
    let document = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let pages = (0..document.PageCount()?).map(|i| {
        let size = document.GetPage(i)?.Size()?;
        Ok((size.Width, size.Height))
    }).collect::<Result<Vec<_>>>()?;
    // Releasing the last reference to one can crash the process as it exits. It is a short-lived
    // one, so they are simply never released.
    std::mem::forget(document.clone());
    Ok(Content::Pdf { document, pages })
}

/// The start of the file, up to `most` bytes.
fn head(path: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = vec![];
    std::fs::File::open(path)?.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn lines(path: &Path, name: &str, size: u64, limits: Limits) -> Option<Vec<String>> {
    if size > limits.text_bytes {
        return None;
    }
    let mut text = kind::decode_text(&head(path, limits.text_bytes).ok()?)?;
    let ext = kind::extension(name);
    if ext == "json" && limits.format_json && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
        text = format!("{v:#}");
    }
    Some(text.lines().map(str::to_string).collect())
}

/// The web view's address of the folder of `path`.
fn folder_url(path: &Path) -> Option<String> {
    web::file_url(path.parent()?).map(|u| u.trim_end_matches('/').to_string() + "/")
}

/// Writes a page made here and tells the web view to open it.
fn made(path: &Path, html: impl FnOnce(&str) -> String) -> Option<Content> {
    let folder = folder_url(path)?;
    let temp = web::temp();
    std::fs::create_dir_all(&temp).ok()?;
    let mut hasher = std::hash::DefaultHasher::new();
    path.hash(&mut hasher);
    let file = temp.join(format!("{:x}.html", hasher.finish()));
    std::fs::write(&file, html(&folder)).ok()?;
    Some(Content::Web { url: web::file_url(&file)?, folder })
}

fn text(path: &Path, name: String, size: u64, limits: Limits) -> Option<Content> {
    let lines = lines(path, &name, size, limits)?;
    let web = limits.web.then(|| made(path, |base| page::code(&lines, &name, base, limits.font, limits.wrap))).flatten();
    Some(web.unwrap_or(Content::Text(lines)))
}

/// The preview handler registered for this extension, such as those of Office.
pub fn handler(ext: &str) -> Option<GUID> {
    use windows::Win32::UI::Shell::*;
    let ext = sys::wide(&format!(".{ext}"));
    let mut out = [0u16; 64];
    let mut len = out.len() as u32;
    unsafe { AssocQueryStringW(ASSOCF_INIT_DEFAULTTOSTAR, ASSOCSTR_SHELLEXTENSION, PCWSTR(ext.as_ptr()), w!("{8895b1c6-b41f-4c1c-a562-0d564250836f}"), Some(PWSTR(out.as_mut_ptr())), &mut len) }.ok().ok()?;
    unsafe { windows::Win32::System::Com::CLSIDFromString(PCWSTR(out.as_ptr())) }.ok()
}

/// What a folder holds, each with all that is inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub bytes: u64,
    pub folder: bool,
    /// Whether that is all.
    pub done: bool,
}

/// The largest first, and those of the same size by name.
fn largest(parts: &[Part]) -> Vec<Part> {
    let mut sorted: Vec<&Part> = parts.iter().collect();
    sorted.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    sorted.into_iter().take(ENTRIES).cloned().collect()
}

fn folder_size(job: &Job, path: &Path) {
    let (mut bytes, mut files, mut folders, mut closed) = (0, 0, 0, false);
    let mut parts: Vec<Part> = vec![];
    // With the part each one is in; the folder itself is in none.
    let mut waiting = vec![(path.to_path_buf(), None)];
    let mut told = std::time::Instant::now();
    while let Some((dir, part)) = waiting.pop() {
        if job.stale() {
            return;
        }
        let read = std::fs::read_dir(dir);
        closed |= read.is_err();
        for entry in read.into_iter().flatten().flatten() {
            let Ok(data) = entry.metadata() else { continue };
            let at = part.unwrap_or_else(|| {
                parts.push(Part { name: entry.file_name().to_string_lossy().into_owned(), bytes: 0, folder: data.is_dir(), done: !data.is_dir() });
                parts.len() - 1
            });
            // Links are not followed: they could go round for ever. To the standard library they are no folders.
            if data.is_dir() {
                folders += 1;
                waiting.push((entry.path(), Some(at)));
            } else {
                files += 1;
                bytes += data.len();
                parts[at].bytes += data.len();
            }
        }
        if let Some(at) = part {
            // What is left of a part is always on top.
            parts[at].done = waiting.last().is_none_or(|w| w.1 != part);
        }
        if told.elapsed().as_millis() > 200 || part.is_none() {
            job.send(Found::FolderSize(bytes, files, folders, false));
            job.send(Found::Parts(largest(&parts), closed));
            told = std::time::Instant::now();
        }
    }
    job.send(Found::FolderSize(bytes, files, folders, true));
    job.send(Found::Parts(largest(&parts), closed));
}

fn drive_kind(path: &Path) -> u32 {
    let wide = sys::wide(&path.to_string_lossy());
    unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) }
}

/// What Peek says of a drive, and how full it is.
fn drive(path: &Path, label: &str) -> Option<(String, f32)> {
    let wide = sys::wide(&path.to_string_lossy());
    let root = PCWSTR(wide.as_ptr());
    let (mut total, mut free) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(root, None, Some(&mut total), Some(&mut free)) }.ok()?;
    let mut system = [0u16; 32];
    let _ = unsafe { GetVolumeInformationW(root, None, None, None, None, Some(&mut system)) };
    let system = String::from_utf16_lossy(&system);
    let kind = match drive_kind(path) {
        2 => tr("Removable drive", "Unidad extraíble"),
        3 => tr("Local disk", "Disco local"),
        4 => tr("Network drive", "Unidad de red"),
        5 => tr("Optical drive", "Unidad óptica"),
        6 => tr("RAM disk", "Disco RAM"),
        _ => tr("Unknown", "Desconocido"),
    };
    let used = total.saturating_sub(free);
    let note = format!(
        "{label}\n{}: {kind}\n{}: {}\n{}: {}\n{}: {}\n{}: {}",
        tr("Type", "Tipo"),
        tr("File system", "Sistema de archivos"),
        system.trim_end_matches('\0'),
        tr("Capacity", "Capacidad"),
        kind::size_text(total),
        tr("Used", "Usado"),
        kind::size_text(used),
        tr("Free", "Libre"),
        kind::size_text(free),
    );
    Some((note, if total > 0 { used as f32 / total as f32 } else { 0. }))
}

/// The card of what has no path: This PC, the Recycle Bin and the like.
fn special(parsing: Option<&str>, label: String) -> Content {
    let item = parsing.and_then(|p| {
        let wide = sys::wide(p);
        unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None::<&IBindCtx>) }.ok()
    });
    let mut note = label;
    if parsing.is_some_and(|p| p.eq_ignore_ascii_case("::{645FF040-5081-101B-9F08-00AA002F954E}")) {
        let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        if unsafe { SHQueryRecycleBinW(None, &mut info) }.is_ok() {
            note += &format!("\n{}: {}\n{}: {} {}", tr("Size", "Tamaño"), kind::size_text(info.i64Size as u64), tr("Contains", "Contiene"), { info.i64NumItems }, tr("files", "archivos"));
        }
    }
    Content::Card { icon: item.and_then(|i| shell::thumbnail(&i, 256)), note, used: None }
}

fn details(path: &Path) -> Details {
    let data = std::fs::metadata(path).ok();
    let date = |t: Option<std::io::Result<std::time::SystemTime>>| t.and_then(|t| t.ok()).map(shell::date_text).unwrap_or_default();
    Details {
        kind: shell::type_name(path),
        modified: date(data.as_ref().map(|d| d.modified())),
        created: date(data.as_ref().map(|d| d.created())),
        size: data.filter(|d| d.is_file()).map(|d| d.len()),
    }
}

/// The preview of a file, or None for the card.
fn content(path: &Path, size: u64, limits: Limits) -> std::result::Result<Content, String> {
    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let ext = kind::extension(&name);
    let nothing = || String::new();
    let told = |e: Error| e.message();
    let shell_item = || shell::item(path).map_err(told);
    // What the web view shows as it is.
    if limits.web && (matches!(kind::of(&name), Kind::Svg | Kind::Pdf) || matches!(ext.as_str(), "html" | "htm"))
        && let (Some(url), Some(folder)) = (web::file_url(path), folder_url(path))
    {
        return Ok(Content::Web { url, folder });
    }
    if matches!(ext.as_str(), "db" | "sqlite" | "sqlite3") && head(path, 16).is_ok_and(|h| h == database::HEADER) {
        let blocks = database::read(path)?;
        let web = limits.web.then(|| made(path, |base| page::markdown(&blocks, base, limits.font))).flatten();
        return Ok(web.unwrap_or(Content::Markdown(blocks)));
    }
    let found = match kind::of(&name) {
        Kind::Image => image(path).or_else(|e| {
            // Some formats have no decoder here but a thumbnail.
            let picture = shell::item(path).ok().and_then(|i| shell::thumbnail(&i, 1024)).ok_or(e)?;
            let size = (picture.width, picture.height);
            Ok::<_, Error>(Content::Image { frames: vec![(picture, 0)], size })
        }).ok(),
        Kind::Svg => head(path, limits.text_bytes).ok().filter(|d| d.len() as u64 == size).map(|data| {
            let size = kind::decode_text(&data).and_then(|t| kind::svg_size(&t)).unwrap_or((512., 512.));
            Content::Svg { data, size }
        }),
        Kind::Markdown if size <= MARKDOWN_LIMIT => head(path, size).ok().and_then(|b| kind::decode_text(&b)).map(|t| {
            let blocks = markdown::parse(&t);
            let web = limits.web.then(|| made(path, |base| page::markdown(&blocks, base, limits.font))).flatten();
            web.unwrap_or(Content::Markdown(blocks))
        }),
        Kind::Markdown | Kind::Text => text(path, name, size, limits),
        Kind::Pdf => return pdf(path).map_err(told),
        Kind::Video => Some(Content::Video),
        Kind::Audio => {
            let item = shell_item()?;
            let tags = item.cast::<IShellItem2>().map(|item| [PKEY_TITLE, PKEY_ARTIST, PKEY_ALBUM].iter().filter_map(|key| unsafe {
                let p = item.GetString(key).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s.filter(|s| !s.is_empty())
            }).collect()).unwrap_or_default();
            Some(Content::Audio { cover: shell::thumbnail(&item, 512), tags })
        }
        Kind::Archive => {
            let mut entries = vec![];
            let all = shell::entries(&shell_item()?, 0, ENTRIES, &mut entries, &|| false);
            (!entries.is_empty()).then_some(Content::Archive { entries, all })
        }
        Kind::Other => handler(&ext).map(Content::Handler).or_else(|| {
            let start = head(path, 8192).ok().filter(|b| !b.is_empty())?;
            // A cut in the middle of a character must not make it look like another encoding.
            let start = match std::str::from_utf8(&start) { Err(e) if e.error_len().is_none() => &start[..e.valid_up_to()], _ => &start[..] };
            kind::decode_text(start).filter(|t| t.chars().all(|c| !c.is_control() || "\r\n\t\x0C".contains(c)))?;
            text(path, name, size, limits)
        }),
    };
    found.ok_or_else(nothing)
}

/// Reads `item` and sends what it finds. Runs on a thread of its own.
pub fn load(job: Job, path: Option<PathBuf>, parsing: Option<String>, label: String, limits: Limits) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let card = |path: Option<&Path>, note: String| {
        let item = path.and_then(|p| shell::item(p).ok());
        Content::Card { icon: item.and_then(|i| shell::thumbnail(&i, 256)), note, used: None }
    };
    let Some(path) = path else { return job.send(Found::Content(special(parsing.as_deref(), label))) };
    let details = details(&path);
    let size = details.size;
    job.send(Found::Details(details));
    match size {
        _ if path.is_dir() => {
            let icon = shell::item(&path).ok().and_then(|i| shell::thumbnail(&i, 256));
            if path.parent().is_none()
                && let Some((note, used)) = drive(&path, &label)
            {
                // Only the disks of this computer: reading a whole network drive would take for ever.
                if !matches!(drive_kind(&path), 2 | 3) {
                    return job.send(Found::Content(Content::Card { icon, note, used: Some(used) }));
                }
                job.send(Found::Content(Content::Folder { icon, note }));
            } else {
                job.send(Found::Content(Content::Folder { icon, note: String::new() }));
            }
            folder_size(&job, &path);
        }
        None => job.send(Found::Content(card(None, tr("The file cannot be opened.", "No se puede abrir el archivo.").into()))),
        Some(size) => {
            let found = content(&path, size, limits).unwrap_or_else(|note| card(Some(&path), note));
            if !job.stale() {
                job.send(Found::Content(found));
            }
        }
    }
}
