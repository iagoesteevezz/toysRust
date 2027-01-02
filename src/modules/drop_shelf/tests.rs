//! The data offered and taken, and the shelf itself, all inside this process: no mouse, no clipboard.
use super::{items::Item, ole, window::{self, Asks, Shared, Shelf, Target, Wake}};
use crate::{ui::{Ui, View, gfx::Renderer, theme::Theme}};
use std::{fs, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Memory::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("toysrust-shelf-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ole_here() {
    let _ = unsafe { OleInitialize(None) };
}

fn shared(root: &Path) -> Arc<Shared> {
    Arc::new(Shared::new(root.join("Items")))
}

/// A data object of the shell with these formats, as any program could offer.
fn offer(formats: &[(u16, i32, Vec<u8>)]) -> IDataObject {
    let data: IDataObject = unsafe { SHCreateDataObject(None, None, None::<&IDataObject>) }.unwrap();
    for (cf, index, bytes) in formats {
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).unwrap();
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(mem) as *mut u8, bytes.len());
            let _ = GlobalUnlock(mem);
            let format = FORMATETC { cfFormat: *cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: *index, tymed: TYMED_HGLOBAL.0 as u32 };
            let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: mem }, pUnkForRelease: Default::default() };
            data.SetData(&format, &medium, true).unwrap();
        }
    }
    data
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Drags `data` over the shelf and lets go, as OLE would. Returns the effects shown and answered.
fn drop_on(shared: &Arc<Shared>, data: &IDataObject, allowed: DROPEFFECT) -> (DROPEFFECT, DROPEFFECT) {
    let target: IDropTarget = Target { shared: shared.clone(), over: Default::default() }.into();
    let (keys, at) = (MODIFIERKEYS_FLAGS(0), POINTL::default());
    let (mut shown, mut done) = (allowed, allowed);
    unsafe {
        target.DragEnter(data, keys, at, &mut shown).unwrap();
        let mut over = allowed;
        target.DragOver(keys, at, &mut over).unwrap();
        assert_eq!(over, shown);
        target.Drop(data, keys, at, &mut done).unwrap();
    }
    (shown, done)
}

const ALL_EFFECTS: DROPEFFECT = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);

/// Two files in different folders and a folder, as items.
fn originals(root: &Path) -> Vec<Item> {
    let paths = [root.join("one").join("a.txt"), root.join("two").join("b b.txt"), root.join("two").join("folder")];
    for p in &paths[..2] {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "original").unwrap();
    }
    fs::create_dir_all(&paths[2]).unwrap();
    paths.into_iter().enumerate().map(|(i, path)| Item { id: 100 + i as u64, path, ours: false, text: None }).collect()
}

#[test]
fn what_is_dragged_out_is_what_explorer_would_give_and_never_a_move() {
    ole_here();
    let root = temp("out");
    let items = originals(&root);
    let data = ole::data_object(&items).unwrap().unwrap();
    assert!(ole::has(&data, 15));
    assert!(!ole::has(&data, 13));
    assert_eq!(ole::offered(&items), DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0));

    // Dropped back on another shelf it gives the same files, and a move is never taken.
    let other = shared(&root);
    let (shown, done) = drop_on(&other, &data, ALL_EFFECTS);
    assert_eq!((shown, done), (DROPEFFECT_COPY, DROPEFFECT_COPY));
    let same = |a: &Item, b: &Item| a.path.to_string_lossy().eq_ignore_ascii_case(&b.path.to_string_lossy());
    let got = other.items().clone();
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(got.iter().zip(&items).all(|(a, b)| same(a, b) && !a.ours), "{got:?}");
    // Twice the same is once.
    drop_on(&other, &data, ALL_EFFECTS);
    assert_eq!(other.items().len(), 3);

    // One that is gone is left out; none left, nothing to drag.
    fs::remove_file(&items[0].path).unwrap();
    assert!(ole::data_object(&items).unwrap().is_some());
    assert!(ole::data_object(&items[..1]).unwrap().is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn text_links_and_pictures_become_files_of_ours_and_offer_what_they_say() {
    ole_here();
    let root = temp("in");
    let shelf = shared(&root);
    let text = "Buy milk: 2 litres\r\nand bread";
    assert_eq!(drop_on(&shelf, &offer(&[(13, -1, wide(text))]), ALL_EFFECTS).1, DROPEFFECT_COPY);
    let link = [(ole::format(w!("UniformResourceLocatorW")), -1, wide("https://www.example.com/page")), (13, -1, wide("the title"))];
    drop_on(&shelf, &offer(&link), DROPEFFECT_LINK);
    // A picture as a browser gives it: a file that is only in the data, with a name from the web.
    let mut group = vec![0u8; 4 + size_of::<FILEDESCRIPTORW>()];
    group[0] = 1;
    let mut d = FILEDESCRIPTORW { dwFlags: 0x40, nFileSizeLow: 5, ..Default::default() };
    let name: Vec<u16> = r"..\..\photo.jpg".encode_utf16().collect();
    let mut all = [0u16; 260];
    all[..name.len()].copy_from_slice(&name);
    d.cFileName = all;
    unsafe { std::ptr::write_unaligned(group[4..].as_mut_ptr() as *mut FILEDESCRIPTORW, d) };
    let virtual_file = [(ole::format(w!("FileGroupDescriptorW")), -1, group), (ole::format(w!("FileContents")), 0, b"JPEGs and junk".to_vec())];
    drop_on(&shelf, &offer(&virtual_file), ALL_EFFECTS);
    // Pictures of programs: PNG as it is, and a bare bitmap turned into one.
    drop_on(&shelf, &offer(&[(ole::format(w!("PNG")), -1, b"\x89PNG bytes".to_vec())]), ALL_EFFECTS);
    let mut dib: Vec<u8> = [40u32, 2, 2].iter().flat_map(|v| v.to_le_bytes()).collect();
    dib.extend([1u16, 32].iter().flat_map(|v| v.to_le_bytes()));
    dib.resize(40, 0);
    dib.extend([255u8; 16]);
    drop_on(&shelf, &offer(&[(8, -1, dib)]), ALL_EFFECTS);

    let items = shelf.items().clone();
    let names: Vec<String> = items.iter().map(Item::name).collect();
    assert_eq!(names.len(), 5, "{names:?}");
    assert_eq!(&names[..3], ["Buy milk 2 litres.txt", "example.com.url", "photo.jpg"]);
    assert!(items.iter().all(|i| i.ours && i.path.parent() == Some(&shelf.dir)));
    assert_eq!(fs::read_to_string(&items[0].path).unwrap(), text);
    assert_eq!(fs::read_to_string(&items[1].path).unwrap(), "[InternetShortcut]\r\nURL=https://www.example.com/page\r\n");
    assert_eq!(fs::read(&items[2].path).unwrap(), b"JPEGs");
    let mut mark = items[2].path.clone().into_os_string();
    mark.push(":Zone.Identifier");
    assert!(fs::read_to_string(PathBuf::from(mark)).unwrap().contains("ZoneId=3"));
    assert!(fs::read(&items[4].path).unwrap().starts_with(b"\x89PNG"));

    // A link as a browser drags it, with its shortcut file: one item, with the title as its name.
    let mut group = vec![0u8; 4 + size_of::<FILEDESCRIPTORW>()];
    group[0] = 1;
    let mut d = FILEDESCRIPTORW::default();
    let mut all = [0u16; 260];
    "Title.url".encode_utf16().enumerate().for_each(|(i, c)| all[i] = c);
    d.cFileName = all;
    unsafe { std::ptr::write_unaligned(group[4..].as_mut_ptr() as *mut FILEDESCRIPTORW, d) };
    let browser = [(ole::format(w!("FileGroupDescriptorW")), -1, group), (ole::format(w!("UniformResourceLocatorW")), -1, wide("https://example.org/x"))];
    let other = self::shared(&root);
    drop_on(&other, &offer(&browser), ALL_EFFECTS);
    let got = other.items().clone();
    assert_eq!((got.len(), got[0].name().as_str(), got[0].text.as_deref()), (1, "Title.url", Some("https://example.org/x")));

    // Dragged out, a text also says itself, and our files are only copied.
    let data = ole::data_object(&items[..1]).unwrap().unwrap();
    assert!(ole::has(&data, 13) && ole::has(&data, 15));
    let data = ole::data_object(&items[1..2]).unwrap().unwrap();
    assert!(ole::has(&data, ole::format(w!("UniformResourceLocatorW"))));
    assert_eq!(ole::offered(&items[..1]), DROPEFFECT_COPY);

    // Nothing of use, and what is being dragged out of the shelf itself, are refused.
    assert_eq!(drop_on(&shelf, &offer(&[(ole::format(w!("Nothing of ours")), -1, vec![1])]), ALL_EFFECTS), (DROPEFFECT_NONE, DROPEFFECT_NONE));
    shelf.dragging.store(true, SeqCst);
    assert_eq!(drop_on(&shelf, &offer(&[(13, -1, wide("again"))]), ALL_EFFECTS), (DROPEFFECT_NONE, DROPEFFECT_NONE));
    assert_eq!(shelf.items().len(), 5);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn it_goes_beside_the_pointer_and_stays_on_the_screen() {
    let work = RECT { left: -1920, top: 0, right: 0, bottom: 1040 };
    let at = |x, y, left| {
        let r = window::beside(POINT { x, y }, (300, 400), work, 20, left);
        (r.left, r.top)
    };
    assert_eq!(at(-1000, 500, false), (-980, 400));
    // No room to the right, and from right to left.
    assert_eq!(at(-100, 1030, false), (-420, 640));
    assert_eq!(at(-1000, 10, true), (-1320, 0));
    assert_eq!(at(-1900, 500, true), (-1880, 400));
}

fn pump_until(done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    done()
}

/// The real window, off every screen: it is a drop target, it takes no focus and it goes when asked.
#[test]
#[ignore = "shows a window of its own off screen"]
fn the_shelf_opens_and_closes() {
    let root = temp("window");
    let shelf = shared(&root);
    shelf.items().extend(originals(&root));
    let asks = Arc::new(Asks { close: AtomicBool::new(false), close_if_empty: AtomicBool::new(false), go: Default::default(), wake: Wake::new().unwrap() });
    let front = unsafe { GetForegroundWindow() };
    let (theirs, their_asks) = (shelf.clone(), asks.clone());
    let thread = std::thread::spawn(move || window::run(theirs, their_asks, RECT { left: -20_000, top: 0, right: -19_728, bottom: 340 }, None).unwrap());
    let find = || unsafe { FindWindowW(w!("ToysRustDropShelf"), None) }.unwrap_or_default();
    let ours = |w: HWND| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) };
        pid == std::process::id()
    };
    assert!(pump_until(|| ours(find()) && !unsafe { GetPropW(find(), w!("OleDropTargetInterface")) }.is_invalid()), "not a drop target");
    let hwnd = find();
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    assert!(ex & WS_EX_NOACTIVATE.0 != 0 && ex & WS_EX_TOPMOST.0 != 0);
    assert_eq!(unsafe { GetForegroundWindow() }, front);
    // It is not empty, so this does not close it.
    asks.close_if_empty.store(true, SeqCst);
    asks.wake.set();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!thread.is_finished());
    asks.close.store(true, SeqCst);
    asks.wake.set();
    assert!(pump_until(|| thread.is_finished()), "did not close");
    thread.join().unwrap();
    fs::remove_dir_all(root).unwrap();
}

/// The shelf drawn with nothing, one item and many, light and dark: `target/capture-shelf-*.bmp`.
#[test]
#[ignore = "writes pictures to look at"]
fn capture_shelf() {
    if let Ok(tag) = std::env::var("TOYSRUST_LANG") {
        crate::lang::set(crate::lang::of_tag(&tag));
    }
    ole_here();
    let root = temp("capture");
    let mut some = originals(&root);
    let picture = root.join("picture.png");
    let pixels = (0..64 * 40).map(|i| 0xFF00_0000 | (i % 64 * 4) << 16 | (i / 64 * 6) << 8 | 0x80).collect();
    crate::modules::advanced_paste::clip::encode(&(pixels, (64, 40)), &picture, None).unwrap();
    some.insert(0, Item { id: 1, path: picture, ours: false, text: None });
    for i in 0..10 {
        let path = root.join(format!("A report with a very long name, number {i}.docx"));
        fs::write(&path, "x").unwrap();
        some.push(Item { id: 200 + i, path, ours: false, text: None });
    }
    for (name, count) in [("empty", 0), ("one", 1), ("many", some.len())] {
        for dark in [false, true] {
            let shelf = shared(&root);
            shelf.items().extend(some[..count].to_vec());
            let asks = Arc::new(Asks { close: AtomicBool::new(false), close_if_empty: AtomicBool::new(false), go: Default::default(), wake: Wake::new().unwrap() });
            let mut view = Shelf::new(shelf, asks);
            let mut ui = Ui::new(Theme::plain(dark, crate::settings::Argb::rgb(if dark { 0x60CDFF } else { 0x005FB8 }))).unwrap();
            (ui.size, ui.scale, ui.now) = (window::SIZE, 1.5, 1000.);
            ui.pass(&mut view);
            // The pictures arrive from another thread.
            std::thread::sleep(Duration::from_millis(1500));
            ui.now = 3000.;
            ui.pass(&mut view as &mut dyn View);
            assert!(ui.cut.is_empty() || count > 1, "{:?}", ui.cut);
            let size = ((window::SIZE.0 * 1.5) as u32, (window::SIZE.1 * 1.5) as u32);
            let mut r = Renderer::offscreen(size).unwrap();
            let back = ui.th.back;
            r.draw(ui.layers(), back, 1.5).unwrap();
            let file = bmp(size, &r.pixels().unwrap());
            let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
            fs::write(target.join(format!("capture-shelf-{name}-{}.bmp", if dark { "dark" } else { "light" })), file).unwrap();
        }
    }
    fs::remove_dir_all(root).unwrap();
}

/// RGBA rows from the top as a 32 bit BMP.
fn bmp((w, h): (u32, u32), rgba: &[u8]) -> Vec<u8> {
    let bgra: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let mut dib: Vec<u8> = [40, w as i32, -(h as i32)].iter().flat_map(|v| v.to_le_bytes()).collect();
    dib.extend([1u16, 32].iter().flat_map(|v| v.to_le_bytes()));
    dib.resize(40, 0);
    dib.extend(bgra);
    crate::modules::advanced_paste::clip::bmp_file(&dib)
}
