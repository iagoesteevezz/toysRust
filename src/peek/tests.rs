//! The loaders on files made here; `cargo test peek -- --ignored` also draws the window off screen
//! with each of them and saves the pictures under the target folder. Nothing is played.
use super::*;
use crate::{settings::Argb, settings_ui::tests::capture::shot, ui::theme::Theme};
use load::{Content, Found};
use std::fs;

/// A 24-bit BMP with a gradient.
fn bmp(w: u32, h: u32) -> Vec<u8> {
    let row = (w * 3).next_multiple_of(4);
    let mut out = b"BM".to_vec();
    for v in [54 + row * h, 0, 54, 40, w, h, 1 | 24 << 16, 0, row * h, 2835, 2835, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for y in 0..h {
        let start = out.len();
        (0..w).for_each(|x| out.extend([(x * 255 / w) as u8, (y * 255 / h) as u8, 120]));
        out.resize(start + row as usize, 0);
    }
    out
}

/// Two frames of one pixel, black then white.
const GIF: &[u8] = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff!\xf9\x04\x04\x05\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0!\xf9\x04\x04\x07\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02L\x01\0;";

fn pdf() -> Vec<u8> {
    let stream = "BT /F1 24 Tf 40 120 Td (Peek PDF page) Tj ET";
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        "<</Type/Pages/Kids[3 0 R 3 0 R]/Count 2>>".into(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>".into(),
        format!("<</Length {}>>stream\n{stream}\nendstream", stream.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".into(),
    ];
    let mut out = "%PDF-1.4\n".to_string();
    let mut at = vec![];
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out += &format!("{} 0 obj{o}endobj\n", i + 1);
    }
    let table = out.len();
    out += &format!("xref\n0 6\n0000000000 65535 f \n{}", at.iter().map(|o| format!("{o:010} 00000 n \n")).collect::<String>());
    out += &format!("trailer<</Size 6/Root 1 0 R>>\nstartxref\n{table}\n%%EOF");
    out.into_bytes()
}

fn files(name: &str) -> (PathBuf, Vec<PathBuf>) {
    let root = std::env::temp_dir().join(format!("toysrust-peek-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("folder");
    fs::create_dir_all(folder.join("inner")).unwrap();
    fs::write(folder.join("inner").join("a.txt"), "hello").unwrap();
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 80"><rect x="10" y="10" width="80" height="60" rx="8" fill="#3a7"/><circle cx="50" cy="40" r="20" fill="#fc3"/></svg>"##;
    let markdown = "# Peek\n\nA paragraph with **bold**, *italic*, `code` and a [link](https://example.com) that is long enough to wrap onto a second line of the window, so that wrapping shows.\n\n## List\n\n- one\n- [x] done\n  1. nested\n\n> Quoted text.\n\n```rust\nfn main() {\n    println!(\"hi\"); // comment\n}\n```\n\n| Key | What it does |\n|---|---|\n| Esc | Closes |\n\n---\nEnd.\n";
    let source = "//! A sample.\nuse std::fs;\n\nfn main() {\n\tlet n: u32 = 42; /* a comment\n\tover two lines */\n    println!(\"the answer is {n} 中文\");\n}\n// ".to_string() + &"a very long line ".repeat(20) + "\n";
    let made: [(&str, Vec<u8>); 9] = [
        ("picture.bmp", bmp(320, 200)),
        ("animation.gif", GIF.to_vec()),
        ("drawing.svg", svg.into()),
        ("readme.md", markdown.into()),
        ("main.rs", source.into()),
        ("pages.pdf", pdf()),
        ("unknown.bin", vec![0, 1, 2, 3]),
        ("notes", b"text without an extension\n".to_vec()),
        ("data.json", br#"{"b":1,"a":[true,null]}"#.to_vec()),
    ];
    let mut paths: Vec<PathBuf> = made.into_iter().map(|(n, data)| {
        let p = root.join(n);
        fs::write(&p, data).unwrap();
        p
    }).collect();
    let zip = root.join("archive.zip");
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("tar.exe");
    assert!(std::process::Command::new(tar).args(["-a", "-c", "-f"]).arg(&zip).arg("-C").arg(&root).args(["folder", "main.rs"]).status().unwrap().success());
    paths.extend([zip, folder]);
    (root, paths)
}

/// Bytes, files and folders.
type Size = (u64, u64, u64);

/// What the loader sends for one file.
fn load_one(path: &Path) -> (load::Details, Content, Option<Size>) {
    let (details, content, size, _) = load_all(path);
    (details, content, size)
}

fn load_all(path: &Path) -> (load::Details, Content, Option<Size>, Vec<load::Part>) {
    let (mail, inbox, _) = mailbox();
    let job = load::Job { mail, latest: Default::default(), id: 0 };
    let limits = load::Limits { text_bytes: 1 << 20, format_json: true, web: false, wrap: false, font: 14. };
    let path = path.to_path_buf();
    std::thread::spawn(move || load::load(job, Some(path), None, "name".into(), limits)).join().unwrap();
    let (mut details, mut content, mut size, mut parts) = (Default::default(), None, None, vec![]);
    for (_, found) in inbox.try_iter() {
        match found {
            Found::Details(d) => details = d,
            Found::Content(c) => content = Some(c),
            Found::FolderSize(bytes, files, folders, true) => size = Some((bytes, files, folders)),
            Found::Parts(p, _) => parts = p,
            _ => {}
        }
    }
    (details, content.unwrap(), size, parts)
}

#[test]
fn each_kind_of_file_gets_its_preview() {
    let (root, paths) = files("load");
    let loaded: Vec<_> = paths.iter().map(|p| load_one(p)).collect();
    let [picture, animation, drawing, readme, source, pages, unknown, notes, data, archive, folder] = &loaded[..] else { unreachable!() };
    let Content::Image { frames, size } = &picture.1 else { panic!("picture") };
    assert_eq!((frames.len(), *size, picture.0.size), (1, (320, 200), Some(192_054)));
    // Top row of the file is its bottom: blue is 120 everywhere and alpha is solid.
    assert_eq!(&frames[0].0.data[2..4], &[120, 255]);
    let Content::Image { frames, .. } = &animation.1 else { panic!("animation") };
    assert_eq!(frames.iter().map(|f| (f.0.data.clone(), f.1)).collect::<Vec<_>>(), [(vec![0, 0, 0, 255], 50), (vec![255, 255, 255, 255], 70)]);
    assert!(matches!(drawing.1, Content::Svg { size: (100., 80.), .. }));
    assert!(matches!(&readme.1, Content::Markdown(b) if b.len() > 8));
    assert!(matches!(&source.1, Content::Text(l) if l.len() == 9));
    let Content::Pdf { document, pages: sizes } = &pages.1 else { panic!("pdf") };
    assert_eq!(sizes.len(), 2);
    let page = std::thread::spawn({
        let document = document.clone();
        move || load::page(&document, 1, 150)
    }).join().unwrap().unwrap();
    // Windows draws it at the scale of the display, so it may be sharper than asked.
    assert!(page.width >= 150 && (page.width as f32 / page.height as f32 - 1.5).abs() < 0.02, "{}x{}", page.width, page.height);
    assert!(matches!(unknown.1, Content::Card { icon: Some(_), .. }));
    assert!(matches!(notes.1, Content::Text(_)));
    assert!(matches!(&data.1, Content::Text(l) if l.len() == 7));
    let Content::Archive { entries, all: true } = &archive.1 else { panic!("zip") };
    let listed: Vec<_> = entries.iter().map(|e| (e.name.as_str(), e.depth, e.folder)).collect();
    assert_eq!(listed, [("folder", 0, true), ("inner", 1, true), ("a.txt", 2, false), ("main.rs", 0, false)]);
    assert_eq!(entries[2].size, 5);
    assert!(matches!(folder.1, Content::Folder { .. }));
    assert_eq!(folder.2, Some((5, 1, 1)));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_folder_lists_what_fills_it_and_opens_what_is_chosen() {
    let root = std::env::temp_dir().join(format!("toysrust-peek-sizes-{}", std::process::id()));
    for (name, size) in [("small.txt", 10), ("big/one/a.bin", 3000), ("big/two/b.bin", 2000), ("big/c.bin", 1), ("middle/d.bin", 400), ("empty/", 0)] {
        let path = root.join(name);
        fs::create_dir_all(if size == 0 { &path } else { path.parent().unwrap() }).unwrap();
        if size > 0 {
            fs::write(path, vec![0; size]).unwrap();
        }
    }
    let (_, _, size, parts) = load_all(&root);
    assert_eq!(size, Some((5411, 5, 5)));
    let listed: Vec<_> = parts.iter().map(|p| (p.name.as_str(), p.bytes, p.folder, p.done)).collect();
    assert_eq!(listed, [("big", 5001, true, true), ("middle", 400, true, true), ("small.txt", 10, false, true), ("empty", 0, true, true)]);

    let mut view = sample_peek(root.clone(), std::slice::from_ref(&root));
    let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x005FB8))).unwrap();
    (ui.size, ui.active_window) = ((600., 640.), true);
    let wait = |ui: &mut Ui, view: &mut Peek, name: &str| {
        for _ in 0..200 {
            ui.pass(view);
            if let Some(n) = ui.nodes.iter().find(|n| n.name.starts_with(name)) {
                return n.id;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("{name} is not in the list");
    };
    let big = wait(&mut ui, &mut view, "big, ");
    ui.click(&mut view, big);
    wait(&mut ui, &mut view, "one, ");
    assert!(view.back(&mut ui));
    wait(&mut ui, &mut view, "middle, ");
    assert!(!view.back(&mut ui), "nowhere else to go back to");
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "reads the desktop's folder from Explorer"]
fn a_view_knows_its_folder() {
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
    let desktop = unsafe { GetShellWindow() };
    let folder = shell::Folder::of(desktop).unwrap().itself().unwrap();
    assert!(shell::path_of(&folder).unwrap().is_dir());
}

#[test]
fn web_files_and_databases() {
    let root = std::env::temp_dir().join(format!("toysrust-peek-web-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let db = root.join("a.db");
    make_database(&db);
    let load = |path: &Path, web: bool| {
        let (mail, inbox, _) = mailbox();
        let job = load::Job { mail, latest: Default::default(), id: 0 };
        let limits = load::Limits { text_bytes: 1 << 20, format_json: false, web, wrap: false, font: 14. };
        let path = path.to_path_buf();
        std::thread::spawn(move || load::load(job, Some(path), None, "name".into(), limits)).join().unwrap();
        inbox.try_iter().filter_map(|(_, f)| if let Found::Content(c) = f { Some(c) } else { None }).next().unwrap()
    };
    for (name, text) in [("a.html", "<p>x"), ("a.svg", "<svg/>"), ("a.md", "# t"), ("a.rs", "fn main() {}"), ("a.pdf", "%PDF-1.4")] {
        fs::write(root.join(name), text).unwrap();
        let Content::Web { url, folder } = load(&root.join(name), true) else { panic!("{name}") };
        assert!(url.starts_with("file:///") && folder.ends_with('/'), "{url} {folder}");
    }
    let Content::Markdown(blocks) = load(&db, false) else { panic!("database") };
    let shown = format!("{blocks:?}");
    for part in ["Heading(3, Rich { text: \"t\"", "id INTEGER", "name TEXT", "hello", "NULL", "BLOB"] {
        assert!(shown.contains(part), "{part} in {shown}");
    }
    let _ = fs::remove_dir_all(root);
}

fn make_database(path: &Path) {
    use std::ffi::c_void;
    use windows::core::{s, w};
    type Open = unsafe extern "system" fn(*const u8, *mut *mut c_void) -> i32;
    type Exec = unsafe extern "system" fn(*mut c_void, *const u8, usize, usize, usize) -> i32;
    type Close = unsafe extern "system" fn(*mut c_void) -> i32;
    let dll = w!("winsqlite3.dll");
    unsafe {
        let open: Open = crate::ui::gfx::import(dll, s!("sqlite3_open")).unwrap();
        let exec: Exec = crate::ui::gfx::import(dll, s!("sqlite3_exec")).unwrap();
        let close: Close = crate::ui::gfx::import(dll, s!("sqlite3_close")).unwrap();
        let mut db = std::ptr::null_mut();
        assert_eq!(open(format!("{}\0", path.display()).as_ptr(), &mut db), 0);
        assert_eq!(exec(db, c"CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT); INSERT INTO t VALUES(1,'hello'),(2,NULL),(3,x'0102');".as_ptr().cast(), 0, 0, 0), 0);
        close(db);
    }
}

#[test]
fn settings_follow_powertoys_files() {
    let root = std::env::temp_dir().join(format!("toysrust-peek-settings-{}", std::process::id()));
    fs::create_dir_all(root.join("Peek")).unwrap();
    let s = Settings::load(&root);
    assert!(!s.always_on_top && s.taskbar_icon && !s.close_on_focus_loss && s.confirm_delete && s.tooltip && !s.wrap);
    assert_eq!((s.font, s.limits.text_bytes), (14., 10240 * 1024));
    fs::write(root.join("Peek").join("preview-settings.json"), r#"{"SourceCodeWrapText":{"value":true},"SourceCodeFontSize":{"value":18}}"#).unwrap();
    fs::write(root.join("Peek").join("settings.json"), r#"{"properties":{"ConfirmFileDelete":{"value":false}}}"#).unwrap();
    let s = Settings::load(&root);
    assert!(s.wrap && !s.confirm_delete);
    assert_eq!(s.font, 18.);
    fs::remove_dir_all(root).unwrap();
}

/// Pictures are taken of windows that are not woken by the loaders, so this one looks by itself,
/// and can be given another theme.
struct Watched(Box<dyn View>, Option<Theme>);

impl View for Watched {
    fn view(&mut self, ui: &mut Ui) {
        if let Some(th) = self.1.take() {
            ui.th = th;
        }
        self.0.view(ui);
        ui.wake_at(ui.now + 100.);
    }
}

#[test]
#[ignore = "needs a desktop: opens windows off screen"]
fn capture() {
    let (root, paths) = files("capture");
    for (i, path) in paths.iter().enumerate() {
        let name = format!("peek-{}", path.file_name().unwrap().to_string_lossy());
        let mut list = paths.clone();
        list.rotate_left(i);
        let root = root.clone();
        shot(&name, (800., 600.), false, move || Box::new(Watched(sample(root, &list), None)));
    }
    let sizes = root.join("Projects");
    for (i, name) in ["Videos/holiday.mp4", "Photos/2026/beach.jpg", "backup.zip", "Music/song.flac", "Documents/thesis.docx", "notes.txt"].iter().enumerate() {
        fs::create_dir_all(sizes.join(name).parent().unwrap()).unwrap();
        fs::write(sizes.join(name), vec![0; 6_000_000 >> (i * 2)]).unwrap();
    }
    for name in ["peek-sizes", "peek-sizes-light"] {
        let (root, sizes) = (root.clone(), sizes.clone());
        shot(name, (600., 640.), false, move || Box::new(Watched(sample(root, &[sizes]), name.ends_with("light").then(|| Theme::plain(false, Argb::rgb(0x005FB8))))));
    }
    // With the light theme the colours of code change.
    let r = root.clone();
    shot("peek-light", (800., 600.), false, move || {
        Box::new(Watched(sample(r, &paths[4..5]), Some(Theme::plain(false, Argb::rgb(0x005FB8)))))
    });
    fs::remove_dir_all(root).unwrap();
}
