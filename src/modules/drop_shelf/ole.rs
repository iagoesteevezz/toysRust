//! What is dropped on the shelf becomes items, and items become what can be dragged out of it.
use super::items::{self, Item};
use crate::{app::{log_err, tr}, modules::advanced_paste::clip};
use std::{io::Write, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering::Relaxed}};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, DataExchange::RegisterClipboardFormatW, Memory::*, Ole::*},
        UI::Shell::{Common::ITEMIDLIST, *},
    },
    core::*,
};

const CF_DIB: u16 = 8;
const CF_UNICODETEXT: u16 = 13;
const CF_HDROP: u16 = 15;
/// A page cannot drag thousands of files in at once.
const MAX_VIRTUAL: usize = 256;

pub fn format(name: PCWSTR) -> u16 {
    unsafe { RegisterClipboardFormatW(name) as u16 }
}

fn formatetc(cf: u16, index: i32) -> FORMATETC {
    FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: index, tymed: (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32 }
}

pub fn has(data: &IDataObject, cf: u16) -> bool {
    unsafe { data.QueryGetData(&formatetc(cf, -1)) }.0 == 0
}

/// Whether the shelf can take something of this.
pub fn usable(data: &IDataObject) -> bool {
    [CF_HDROP, format(w!("FileGroupDescriptorW")), format(w!("UniformResourceLocatorW")), CF_UNICODETEXT, format(w!("PNG")), CF_DIB].iter().any(|cf| has(data, *cf))
}

/// Copies what the data has in this format to `out`, up to `limit` bytes.
fn read_into(data: &IDataObject, cf: u16, index: i32, limit: u64, out: &mut dyn Write) -> Option<()> {
    unsafe {
        let mut medium = data.GetData(&formatetc(cf, index)).ok()?;
        let done = if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            let mem = medium.u.hGlobal;
            let p = GlobalLock(mem) as *const u8;
            let done = (!p.is_null()).then(|| std::slice::from_raw_parts(p, (GlobalSize(mem) as u64).min(limit) as usize)).and_then(|b| out.write_all(b).ok());
            let _ = GlobalUnlock(mem);
            done
        } else if medium.tymed == TYMED_ISTREAM.0 as u32 {
            medium.u.pstm.as_ref().and_then(|stream| {
                let _ = stream.Seek(0, STREAM_SEEK_SET, None);
                let (mut chunk, mut left) = (vec![0u8; 64 * 1024], limit);
                loop {
                    let mut got = 0u32;
                    let want = left.min(chunk.len() as u64) as u32;
                    if want == 0 {
                        return Some(());
                    }
                    if stream.Read(chunk.as_mut_ptr() as *mut _, want, Some(&mut got)).is_err() {
                        return None;
                    }
                    if got == 0 {
                        return Some(());
                    }
                    out.write_all(&chunk[..got as usize]).ok()?;
                    left -= got as u64;
                }
            })
        } else {
            None
        };
        ReleaseStgMedium(&mut medium);
        done
    }
}

fn read(data: &IDataObject, cf: u16) -> Option<Vec<u8>> {
    let mut out = vec![];
    read_into(data, cf, -1, 64 << 20, &mut out)?;
    Some(out)
}

fn wide_text(bytes: &[u8]) -> String {
    let wide: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&wide)
}

/// The files and folders of a `CF_HDROP`.
fn dropped_files(data: &IDataObject) -> Vec<PathBuf> {
    unsafe {
        let Ok(mut medium) = data.GetData(&formatetc(CF_HDROP, -1)) else { return vec![] };
        let drop = HDROP(medium.u.hGlobal.0);
        let all = (0..DragQueryFileW(drop, u32::MAX, None)).filter_map(|i| {
            let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            let n = DragQueryFileW(drop, i, Some(&mut name)) as usize;
            (n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&name[..n])))
        });
        let all = all.collect();
        ReleaseStgMedium(&mut medium);
        all
    }
}

/// The web address the data carries.
fn address_of(data: &IDataObject) -> Option<String> {
    items::address(&wide_text(&read(data, format(w!("UniformResourceLocatorW")))?)).map(String::from)
}

struct Maker<'a> {
    dir: &'a Path,
    next: &'a AtomicU64,
    made: Vec<Item>,
}

impl Maker<'_> {
    fn item(&mut self, path: PathBuf, ours: bool, text: Option<String>) {
        self.made.push(Item { id: self.next.fetch_add(1, Relaxed) + 1, path, ours, text });
    }
    /// A file of our own with what `fill` writes. Nothing is left if it fails.
    fn make(&mut self, name: &str, text: Option<String>, fill: impl FnOnce(&mut std::fs::File) -> Option<()>) -> Option<PathBuf> {
        let (path, mut file) = items::create(self.dir, name).map_err(|e| log_err("keep a dropped item", Err::<(), _>(e))).ok()?;
        let done = fill(&mut file);
        drop(file);
        if done.is_none() {
            items::delete_ours(self.dir, &path);
            return None;
        }
        self.item(path.clone(), true, text);
        Some(path)
    }
    /// Programs that run what came from elsewhere ask first; Windows keeps that mark in a stream of the file.
    fn mark(path: &Path) {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = std::fs::write(PathBuf::from(stream), "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    /// Files that are only in the data: what a browser or a mail program drags.
    fn virtual_files(&mut self, data: &IDataObject) {
        let Some(group) = read(data, format(w!("FileGroupDescriptorW"))) else { return };
        let count = group.get(..4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        for i in 0..count.min(MAX_VIRTUAL) {
            let at = 4 + i * size_of::<FILEDESCRIPTORW>();
            if group.len() < at + size_of::<FILEDESCRIPTORW>() {
                break;
            }
            let d = unsafe { std::ptr::read_unaligned(group[at..].as_ptr() as *const FILEDESCRIPTORW) };
            let (flags, attributes, name) = (d.dwFlags, d.dwFileAttributes, d.cFileName);
            // FD_ATTRIBUTES and a folder: its files come on their own.
            if flags & 4 != 0 && attributes & 0x10 != 0 {
                continue;
            }
            let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
            let name = items::sanitize(&String::from_utf16_lossy(&name[..len]), tr("File", "Archivo"));
            // A link dragged from a browser comes also as a shortcut file: the address says it better.
            if count == 1 && name.to_lowercase().ends_with(".url") && address_of(data).is_some() {
                let url = address_of(data).unwrap_or_default();
                return self.link(&url, Some(&name));
            }
            // FD_FILESIZE: the memory that carries it may be larger.
            let size = if flags & 0x40 != 0 { (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64 } else { u64::MAX };
            if let Some(path) = self.make(&name, None, |f| read_into(data, format(w!("FileContents")), i as i32, size, f)) {
                Self::mark(&path);
            }
        }
    }
    fn link(&mut self, url: &str, name: Option<&str>) {
        let name = name.map_or_else(|| items::link_name(url, tr("Link", "Enlace")), String::from);
        self.make(&name, Some(url.into()), |f| f.write_all(format!("[InternetShortcut]\r\nURL={url}\r\n").as_bytes()).ok());
    }
    fn text(&mut self, data: &IDataObject) {
        if let Some(url) = address_of(data) {
            return self.link(&url, None);
        }
        let Some(text) = read(data, CF_UNICODETEXT).map(|b| wide_text(&b)).filter(|t| !t.trim().is_empty()) else { return };
        match items::address(&text) {
            Some(url) => self.link(url, None),
            None => {
                let name = items::text_name(&text, tr("Text", "Texto"));
                self.make(&name, Some(text.clone()), |f| f.write_all(text.as_bytes()).ok());
            }
        }
    }
    fn picture(&mut self, data: &IDataObject) {
        let name = format!("{}.png", tr("Picture", "Imagen"));
        if let Some(png) = read(data, format(w!("PNG"))) {
            self.make(&name, None, |f| f.write_all(&png).ok());
        } else if let Some(dib) = read(data, CF_DIB).filter(|d| d.len() >= 40) {
            let Ok((path, file)) = items::create(self.dir, &name) else { return };
            drop(file);
            match clip::decode(&clip::bmp_file(&dib)).and_then(|p| clip::encode(&p, &path, None)) {
                Ok(()) => self.item(path, true, None),
                Err(e) => {
                    items::delete_ours(self.dir, &path);
                    log_err("keep a dropped picture", Err(e))
                }
            }
        }
    }
}

/// The items of what was dropped: its files if it has them, or a file of ours for its contents, link, text or picture.
pub fn import(data: &IDataObject, dir: &Path, next: &AtomicU64) -> Vec<Item> {
    let mut m = Maker { dir, next, made: vec![] };
    for path in dropped_files(data) {
        m.item(path, false, None);
    }
    if m.made.is_empty() {
        m.virtual_files(data);
    }
    if m.made.is_empty() {
        m.text(data);
    }
    if m.made.is_empty() {
        m.picture(data);
    }
    m.made
}

struct Pidl(*mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0)) };
    }
}

fn put(data: &IDataObject, cf: u16, bytes: &[u8]) -> Result<()> {
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(mem) as *mut u8, bytes.len());
        let _ = GlobalUnlock(mem);
        let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: mem }, pUnkForRelease: Default::default() };
        let mut as_global = formatetc(cf, -1);
        as_global.tymed = TYMED_HGLOBAL.0 as u32;
        let done = data.SetData(&as_global, &medium, true);
        if done.is_err() {
            let _ = GlobalFree(Some(mem));
        }
        done
    }
}

/// What Explorer itself would offer for these files, which may be in different folders, and for a lone text or link
/// what they say too. None if not one of them is still there.
pub fn data_object(items: &[Item]) -> Result<Option<IDataObject>> {
    let pidls: Vec<Pidl> = items.iter().map(|i| Pidl(unsafe { ILCreateFromPathW(&HSTRING::from(i.path.as_os_str())) })).filter(|p| !p.0.is_null()).collect();
    if pidls.is_empty() {
        return Ok(None);
    }
    let list: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| p.0 as *const _).collect();
    let data: IDataObject = unsafe { SHCreateShellItemArrayFromIDLists(&list)?.BindToHandler(None::<&IBindCtx>, &BHID_DataObject)? };
    // Explorer would move within a drive, which is not offered: this has it copy.
    put(&data, format(w!("Preferred DropEffect")), &DROPEFFECT_COPY.0.to_le_bytes())?;
    if let [Item { text: Some(text), .. }] = items {
        let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        put(&data, CF_UNICODETEXT, &wide)?;
        if items[0].link() {
            put(&data, format(w!("UniformResourceLocatorW")), &wide)?;
        }
    }
    Ok(Some(data))
}

/// Never a move: the shelf does not take files from where they are. Nor a link to a file of ours, which goes away.
pub fn offered(items: &[Item]) -> DROPEFFECT {
    if items.iter().any(|i| i.ours) { DROPEFFECT_COPY } else { DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0) }
}
