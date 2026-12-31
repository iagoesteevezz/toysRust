use super::*;
use crate::{lang::res, ui::hotkey::describe};
use std::fs;

pub(super) fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("toysrust-ui-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub(super) fn start(view: &mut impl View, size: (f32, f32)) -> Ui {
    let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
    (ui.size, ui.motion, ui.now, ui.clipboard) = (size, false, 1000., Clipboard::Local(String::new()));
    ui.pass(view);
    ui
}

pub(super) fn click(ui: &mut Ui, view: &mut impl View, name: &str) {
    let found = ui.nodes.iter().find(|n| n.name == name);
    let id = found.unwrap_or_else(|| panic!("{name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id;
    ui.click(view, id);
    ui.pass(view);
}

/// Flips the switch called `name`; the navigation may have other things with that name.
pub(super) fn flip(ui: &mut Ui, view: &mut impl View, name: &str) {
    let found = ui.nodes.iter().find(|n| n.name == name && matches!(n.role, Role::Toggle(_)));
    let id = found.unwrap_or_else(|| panic!("{name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id;
    ui.click(view, id);
    ui.pass(view);
}

fn of_module(key: &str) -> Page {
    Page::Module(ALL.iter().position(|m| m.key == key).unwrap())
}

#[test]
fn switches_write_powertoys_files_and_keep_what_they_do_not_know() {
    let root = temp("write");
    fs::write(root.join("settings.json"), r#"{"theme":"dark","enabled":{"Peek":true}}"#).unwrap();
    fs::create_dir_all(root.join("AlwaysOnTop")).unwrap();
    let module = root.join("AlwaysOnTop").join("settings.json");
    fs::write(&module, r#"{"name":"AlwaysOnTop","version":"9","properties":{"frame-enabled":{"value":true},"other":1}}"#).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("AlwaysOnTop");
    // Tall enough for every row to be on screen.
    let mut ui = start(&mut view, (1000., 4000.));
    flip(&mut ui, &mut view, res("AlwaysOnTop_FrameEnabled.Header"));
    flip(&mut ui, &mut view, res("AlwaysOnTop_Sound.Header"));
    flip(&mut ui, &mut view, "Always On Top");
    // What is off cannot be changed.
    assert!(ui.nodes.iter().any(|n| n.name == res("AlwaysOnTop_Sound.Header") && !n.enabled));
    let general = Store::read(&root.join("settings.json")).unwrap();
    assert_eq!(general, json!({"theme": "dark", "enabled": {"Peek": true, "AlwaysOnTop": false}}));
    let doc = Store::read(&module).unwrap();
    assert_eq!(doc, json!({"name": "AlwaysOnTop", "version": "9", "properties": {"frame-enabled": {"value": false}, "other": 1, "sound-enabled": {"value": false}}}));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn zoomit_settings_go_to_the_registry_of_a_test_key() {
    use crate::modules::zoomit::config;
    let root = temp("zoomit");
    let key = config::key_path(true, &root);
    Store::write(&root.join("settings.json"), &json!({"enabled": {"ZoomIt": true}})).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("ZoomIt");
    let mut ui = start(&mut view, (1000., 4000.));
    flip(&mut ui, &mut view, res("ZoomIt_Toggle_AnimateZoom.Content"));
    // The background is one choice on the page and two switches in the registry; the font is bytes.
    let pick = res("ZoomIt_Break_ShowImageFile.Content");
    click(&mut ui, &mut view, res("ZoomIt_Break_ShowBackgroundBitmap.Header"));
    click(&mut ui, &mut view, pick);
    let mut font = config::Config::load(&key).font_bytes();
    font[20] = 1;
    view.data.save(pages::of("ZoomIt").unwrap(), "Font", json!(font));
    let saved = config::Config::load(&key);
    config::delete(&key);
    assert!(!saved.bool("AnimnateZoom"));
    assert!(saved.bool("BreakShowBackgroundFile") && !saved.bool("BreakShowDesktop"));
    assert!(saved.font().2, "italic");
    assert!(!root.join("ZoomIt").exists(), "no settings file of its own");
    fs::remove_dir_all(root).unwrap();
}

/// What Shortcut Guide lists of ToysRust: what is on, with the keys the user chose.
#[test]
fn the_shortcuts_of_the_utilities_that_are_on() {
    let root = temp("own-shortcuts");
    Store::write(&root.join("settings.json"), &json!({"enabled": {"AudioSwitch": true, "ColorPicker": false}})).unwrap();
    fs::create_dir_all(root.join("AudioSwitch")).unwrap();
    fs::write(root.join("AudioSwitch").join("settings.json"), r#"{"properties":{"recording_shortcut":{"value":{"win":true,"code":77}}}}"#).unwrap();
    let all: Vec<_> = Data::new(root.clone(), true).shortcuts().into_iter().flat_map(|g| g.1).collect();
    let audio: Vec<_> = all.iter().filter(|s| s.0 == "Audio Switch").map(|s| (s.1.as_deref(), describe(s.2))).collect();
    assert_eq!(audio, [(Some("Next playback device"), "Ctrl + Alt + F11".into()), (Some("Next microphone"), "Win + M".into())]);
    assert!(!all.iter().any(|s| s.0 == "Color Picker"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn flat_files_are_written_flat() {
    let root = temp("flat");
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("File Locksmith");
    let mut ui = start(&mut view, (1000., 4000.));
    let pick = |ui: &mut Ui, view: &mut Settings, then: &str| {
        click(ui, view, res("FileLocksmith_Toggle_ContextMenu.Header"));
        click(ui, view, res(then));
    };
    pick(&mut ui, &mut view, "FileLocksmith_Toggle_ExtendedContextMenu.Content");
    let doc = Store::read(&root.join("File Locksmith").join("file-locksmith-settings.json")).unwrap();
    assert_eq!(doc, json!({"showInExtendedContextMenu": true}));
    // And read back.
    pick(&mut ui, &mut view, "FileLocksmith_Toggle_StandardContextMenu.Content");
    let doc = Store::read(&root.join("File Locksmith").join("file-locksmith-settings.json")).unwrap();
    assert_eq!(doc, json!({"showInExtendedContextMenu": false}));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn every_page_lays_out_without_cut_texts() {
    let root = temp("layout");
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.search.query = "mouse".into();
    let pages = [Page::Home, Page::Mouse, Page::Search];
    for page in pages.into_iter().chain(Part::ALL.map(Page::General)).chain((0..ALL.len()).map(Page::Module)) {
        view.page = page;
        for size in [(1200., 4000.), (1000., 4000.), (600., 4000.)] {
            let ui = start(&mut view, size);
            assert!(ui.cut.is_empty(), "{page:?} at {size:?}: {:?}", ui.cut);
        }
    }
    assert!(!root.join("settings.json").exists(), "looking writes nothing");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_panel_switches_modules() {
    let root = temp("panel");
    let mut view = panel::Panel::new(Data::new(root.clone(), true), HWND::default());
    let size = panel::size(&view.data, false);
    let mut ui = start(&mut view, size);
    // Each icon says what its utility is for, to the pointer and to a screen reader.
    let tiles: Vec<_> = ui.nodes.iter().filter(|n| n.role == Role::Button && panel::quick(&view.data).iter().any(|q| q.name == n.name)).collect();
    assert!(!tiles.is_empty() && tiles.iter().all(|n| n.help.len() > 10), "{tiles:?}");
    // They all fit without scrolling.
    assert!(tiles.iter().all(|n| n.rect.h == panel::TILE.1), "{tiles:?}");
    click(&mut ui, &mut view, res("MoreLabel.Text"));
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    click(&mut ui, &mut view, ALL[0].title);
    let general = Store::read(&root.join("settings.json")).unwrap();
    assert_eq!(general["enabled"][ALL[0].key], json!(!ALL[0].default_on));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn quick_access_shows_what_was_chosen_in_that_order() {
    let root = temp("quick");
    Store::write(&root.join("settings.json"), &json!({"enabled": {"ColorPicker": true, "CmdPal": false, "FancyZones": true, "Shortcut Guide": true}})).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = Page::General(Part::Quick);
    let mut ui = start(&mut view, (1000., 6000.));
    let names = |view: &Settings| panel::quick(&view.data).iter().map(|q| q.name).collect::<Vec<_>>();
    let before = names(&view);
    assert_eq!(before[..2], ["Color Picker", "FancyZones"], "PowerToys' order");
    click(&mut ui, &mut view, tr("Quick access icons", "Iconos del acceso rápido"));
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    // Past the one that is off, which is between them.
    click(&mut ui, &mut view, &format!("FancyZones: {}", tr("Move up", "Subir")));
    assert_eq!(names(&view)[..2], ["FancyZones", "Color Picker"]);
    assert!(!ui.nodes.iter().any(|n| n.enabled && n.name == format!("FancyZones: {}", tr("Move up", "Subir"))), "it is the first");
    let switch = ui.nodes.iter().rfind(|n| n.name == "Color Picker" && matches!(n.role, Role::Toggle(true))).unwrap().id;
    ui.click(&mut view, switch);
    assert_eq!((names(&view).len(), names(&view)[0]), (before.len() - 1, "FancyZones"));
    // It is kept, and only in our own file.
    assert_eq!(panel::quick(&Data::new(root.clone(), true)).len(), before.len() - 1);
    assert!(Store::read(&root.join("settings.json")).unwrap()["quick_access"].is_null());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_welcome_window_leads_through_the_utilities() {
    let root = temp("welcome");
    Store::write(&root.join("settings.json"), &json!({"enabled": {"ColorPicker": true}})).unwrap();
    let mut view = oobe::Welcome::new(Data::new(root.clone(), true), HWND::default());
    let mut ui = start(&mut view, (1100., 700.));
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    click(&mut ui, &mut view, "Color Picker");
    assert_eq!(view.page, Some("ColorPicker"));
    for name in [res("Launch_ColorPicker.Content"), res("OOBE_Settings.Content")] {
        assert!(ui.nodes.iter().any(|n| n.name == name && n.enabled), "{name}");
    }
    // Every page lays out, narrow too.
    for size in [(1100., 2000.), (480., 480.)] {
        ui.size = size;
        for m in ALL {
            view.page = Some(m.key);
            ui.pass(&mut view);
        }
    }
    let mut news = oobe::News::new(Data::new(root.clone(), true), HWND::default());
    let ui = start(&mut news, (1100., 700.));
    assert!(ui.nodes.iter().any(|n| n.name.ends_with("ToysRust 0.1.0")));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn starting_with_windows_is_flipped_from_the_general_page() {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static ASKED: AtomicBool = AtomicBool::new(false);
    let root = temp("startup");
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.startup = Some((false, |on| {
        ASKED.store(on, Relaxed);
        Ok(())
    }));
    view.page = Page::General(Part::Start);
    let mut ui = start(&mut view, (1000., 4000.));
    flip(&mut ui, &mut view, res("GeneralPage_RunAtStartUp.Header"));
    assert!(ASKED.load(Relaxed) && view.startup.is_some_and(|s| s.0));
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn pages_belong_to_modules_and_their_fields_are_unique() {
    for p in pages::PAGES {
        assert!(ALL.iter().any(|m| m.key == p.key), "{}", p.key);
        let mut keys: Vec<_> = p.fields.iter().map(|f| f.key).filter(|k| !k.is_empty()).collect();
        let n = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), n, "{}", p.key);
    }
}

#[test]
fn default_shortcuts_do_not_clash() {
    let root = temp("clash");
    let data = Data::new(root.clone(), true);
    for (i, info) in ALL.iter().enumerate() {
        for f in pages::of(info.key).map_or(&[][..], |p| p.fields) {
            if let Some(h) = data.keys_of(i, f) {
                assert_eq!(data.clash(h, i, f.key), None, "{} {}", info.key, describe(h));
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}

/// `cargo test capture -- --ignored` draws each page in a window off screen and saves what it looks
/// like under the target folder.
pub(crate) mod capture {
    use super::*;
    use windows::Win32::{Graphics::Gdi::*, Storage::Xps::*, System::Com::*, UI::HiDpi::*};

    /// What happens in a film.
    pub enum Do {
        /// The pointer clicks there, in pixels of the picture.
        Click(i32, i32),
        Type(&'static str),
        Key(u16),
    }

    /// Films the window off screen, for the README: each frame that differs goes to `film-NAME/MILLISECONDS.bmp` in the
    /// target folder, and the clicks to `clicks.txt` beside them. `docs/readme/make.py` puts them together.
    pub fn film(name: &str, size: (f32, f32), flyout: bool, length: u64, script: &[(u64, Do)], view: impl FnOnce() -> Box<dyn View> + Send + 'static) {
        use std::time::{Duration, Instant};
        let dir = target().join(format!("film-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut todo = std::collections::VecDeque::new();
        let mut clicks = String::new();
        for (at, what) in script {
            match what {
                Do::Click(x, y) => {
                    let to = (*y as isize) << 16 | *x as isize;
                    todo.extend([(*at, WM_MOUSEMOVE, 0, to), (*at, WM_LBUTTONDOWN, 1, to), (*at + 80, WM_LBUTTONUP, 0, to)]);
                    clicks += &format!("{at} {x} {y}\n");
                }
                Do::Type(text) => todo.extend(text.encode_utf16().enumerate().map(|(i, c)| (at + i as u64 * 130, WM_CHAR, c as usize, 0))),
                Do::Key(key) => todo.push_back((*at, WM_KEYDOWN, *key as usize, 0)),
            }
        }
        fs::write(dir.join("clicks.txt"), clicks).unwrap();
        with_window(name, size, flyout, view, |w| {
            let (start, mut last) = (Instant::now(), vec![]);
            while start.elapsed() < Duration::from_millis(length) {
                let now = start.elapsed();
                while todo.front().is_some_and(|e| e.0 <= now.as_millis() as u64) {
                    let (_, message, wp, lp) = todo.pop_front().unwrap();
                    unsafe { SendMessageW(w, message, Some(WPARAM(wp)), Some(LPARAM(lp))) };
                }
                let new = unsafe { picture(w) };
                if new != last {
                    fs::write(dir.join(format!("{:06}.bmp", now.as_millis())), &new).unwrap();
                    last = new;
                }
                std::thread::sleep(Duration::from_millis(40).saturating_sub(start.elapsed() - now));
            }
        });
    }

    pub fn target() -> PathBuf {
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target")), PathBuf::from)
    }

    /// Takes the picture of the window as a BMP.
    pub fn shot(name: &str, size: (f32, f32), flyout: bool, view: impl FnOnce() -> Box<dyn View> + Send + 'static) {
        with_window(name, size, flyout, view, |w| {
            std::thread::sleep(std::time::Duration::from_millis(if name == "performance" { 9000 } else { 1500 }));
            fs::write(target().join(format!("capture-{name}.bmp")), unsafe { picture(w) }).unwrap();
        });
    }

    /// Runs the window on its own thread, hands it to `take` and closes it.
    fn with_window(name: &str, size: (f32, f32), flyout: bool, view: impl FnOnce() -> Box<dyn View> + Send + 'static, take: impl FnOnce(HWND)) {
        // `TOYSRUST_LANG=de-DE` takes the pictures in that language.
        if let Ok(tag) = std::env::var("TOYSRUST_LANG") {
            crate::lang::set(crate::lang::of_tag(&tag));
        }
        let class: &'static [u16] = sys::wide(&format!("ToysRust.Capture.{name}")).leak();
        let light = name.ends_with("-light");
        let thread = std::thread::spawn(move || unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let options = window::Options {
                class: PCWSTR(class.as_ptr()),
                title: "capture".into(),
                size,
                min: (100., 100.),
                icon: HICON::default(),
                flyout: flyout.then_some(RECT::default()),
                hidden: true,
                signal: None,
                on_signal: |_| {},
            };
            let theme = if light { Theme::plain(false, Argb::rgb(0x005FB8)) } else { Theme::plain(true, Argb::rgb(0x4CC2FF)) };
            window::run(options, theme, view()).unwrap();
        });
        unsafe {
            let w = loop {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if let Ok(w) = FindWindowW(PCWSTR(class.as_ptr()), None) {
                    break w;
                }
                assert!(!thread.is_finished(), "no window");
            };
            take(w);
            PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        }
        thread.join().unwrap();
    }

    /// What the window shows, as a BMP file.
    pub unsafe fn picture(w: HWND) -> Vec<u8> {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(w, &mut r).unwrap();
            let (width, height) = (r.right, r.bottom);
            let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            SelectObject(dc, bmp.into());
            assert!(PrintWindow(w, dc, PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | 2)).as_bool());
            let _ = GdiFlush();
            let mut px = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
            // What is transparent shows Windows' backdrop: a plain dark gray here.
            for p in px.chunks_mut(4) {
                let under = 255 - p[3] as u32;
                p[..3].iter_mut().for_each(|c| *c = (*c as u32 + under * 0x20 / 255).min(255) as u8);
                p[3] = 255;
            }
            let mut file = b"BM".to_vec();
            for v in [54 + px.len() as u32, 0, 54] {
                file.extend(v.to_le_bytes());
            }
            file.extend(std::slice::from_raw_parts(&header as *const _ as *const u8, 40));
            file.extend(px);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
            file
        }
    }

    /// The General page (with `TOYSRUST_FLYOUT`, the Quick Access panel) with each material of
    /// `TOYSRUST_MATERIALS`, shown over stripes and taken from
    /// the screen, as Windows' backdrops are not in `PrintWindow`. The window is on top for a moment.
    #[test]
    #[ignore = "needs a desktop: shows windows"]
    fn materials() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let root = temp("materials");
        let light = std::env::var_os("TOYSRUST_LIGHT").is_some();
        for kind in std::env::var("TOYSRUST_MATERIALS").unwrap_or_else(|_| "default,none,mica,mica_alt,acrylic,glass".into()).split(',') {
            let own = json!({"material": kind, "glass_opacity": std::env::var("TOYSRUST_OPACITY").ok().and_then(|n| n.parse::<u8>().ok()).unwrap_or(0)});
            Store::write(&crate::prefs::path(&root), &own).unwrap();
            crate::prefs::load(&root);
            let path = root.clone();
            let class: &'static [u16] = sys::wide(&format!("ToysRust.Material.{kind}")).leak();
            let flyout = std::env::var_os("TOYSRUST_FLYOUT").is_some();
            let thread = std::thread::spawn(move || unsafe {
                let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
                let data = Data::new(path, true);
                let (size, view): (_, Box<dyn View>) = if flyout {
                    (panel::size(&data, false), Box::new(panel::Panel::new(data, HWND::default())))
                } else {
                    let mut view = Settings::new(data, HWND::default());
                    view.page = Page::General(Part::Glass);
                    ((1000., 800.), Box::new(view))
                };
                let options = window::Options { class: PCWSTR(class.as_ptr()), title: "material".into(), size, min: (100., 100.), icon: HICON::default(), flyout: flyout.then_some(RECT::default()), hidden: false, signal: None, on_signal: |_| {} };
                let theme = if light { Theme::plain(false, Argb::rgb(0x005FB8)) } else { Theme::plain(true, Argb::rgb(0x4CC2FF)) };
                window::run(options, theme, view).unwrap();
            });
            unsafe {
                let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let w = loop {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if let Ok(w) = FindWindowW(PCWSTR(class.as_ptr()), None) {
                        break w;
                    }
                    assert!(!thread.is_finished(), "no window");
                };
                std::thread::sleep(std::time::Duration::from_millis(500));
                let mut r = RECT::default();
                GetWindowRect(w, &mut r).unwrap();
                let stripes = stripes(r);
                SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE).unwrap();
                let _ = SetForegroundWindow(w);
                // Its backdrop only shows while it is the active one.
                SendMessageW(w, WM_NCACTIVATE, Some(WPARAM(1)), None);
                // `TOYSRUST_WHEEL` notches down the page.
                if let Some(n) = std::env::var("TOYSRUST_WHEEL").ok().and_then(|n| n.parse::<i32>().ok()) {
                    let at = ((r.left + r.right) / 2) as u16 as u32 | (((r.top + r.bottom) / 2) as u32) << 16;
                    SendMessageW(w, WM_MOUSEWHEEL, Some(WPARAM(((-120 * n) as u16 as usize) << 16)), Some(LPARAM(at as isize)));
                }
                std::thread::sleep(std::time::Duration::from_millis(1200));
                screen(&format!("material-{kind}{}", if light { "-light" } else { "" }), r);
                DestroyWindow(stripes).unwrap();
                PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
            }
            thread.join().unwrap();
        }
        crate::prefs::apply(&Value::Null);
        fs::remove_dir_all(root).unwrap();
    }

    /// A topmost window of color bands around `r`, so that nothing of the desktop is in a picture.
    pub unsafe fn stripes(r: RECT) -> HWND {
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            let (width, height) = (r.right - r.left + 80, r.bottom - r.top + 80);
            let w = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP | WS_VISIBLE, r.left - 40, r.top - 40, width, height, None, None, None, None).unwrap();
            let dc = GetDC(Some(w));
            for (i, color) in [0x3C45E8u32, 0x34B1F2, 0x66A82F, 0xF97F2D, 0xC64E8E, 0xFFFFFF, 0x000000].iter().cycle().take((width / 90 + 1) as usize).enumerate() {
                let brush = CreateSolidBrush(COLORREF(*color));
                FillRect(dc, &RECT { left: i as i32 * 90, top: 0, right: i as i32 * 90 + 90, bottom: height }, brush);
                let _ = DeleteObject(brush.into());
            }
            ReleaseDC(Some(w), dc);
            // Nothing left to paint: it would wipe the bands.
            let _ = ValidateRect(Some(w), None);
            w
        }
    }

    /// Saves what the screen shows in `r`.
    pub unsafe fn screen(name: &str, r: RECT) {
        unsafe {
            let (width, height) = (r.right - r.left, r.bottom - r.top);
            let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            SelectObject(dc, bmp.into());
            let from = GetDC(None);
            BitBlt(dc, 0, 0, width, height, Some(from), r.left, r.top, SRCCOPY | CAPTUREBLT).unwrap();
            ReleaseDC(None, from);
            let _ = GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize);
            let mut file = b"BM".to_vec();
            for v in [54 + px.len() as u32, 0, 54] {
                file.extend(v.to_le_bytes());
            }
            file.extend(std::slice::from_raw_parts(&header as *const _ as *const u8, 40));
            file.extend(px);
            let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target")), PathBuf::from);
            fs::write(target.join(format!("capture-{name}.bmp")), file).unwrap();
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
        }
    }

    /// The pages of `TOYSRUST_PAGES` (module keys and `Mouse`), tall and with everything on.
    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn module_pages() {
        let root = temp("pages");
        let on: serde_json::Map<_, _> = ALL.iter().map(|m| (m.key.to_string(), json!(true))).collect();
        Store::write(&root.join("settings.json"), &json!({"enabled": on})).unwrap();
        for key in std::env::var("TOYSRUST_PAGES").unwrap_or_default().split(',').filter(|k| !k.is_empty()) {
            let page = Page::named(key).unwrap_or_else(|| panic!("{key}"));
            let height = std::env::var("TOYSRUST_HEIGHT").ok().and_then(|h| h.parse().ok()).unwrap_or(1500.);
            let root = root.clone();
            let name: &'static str = format!("page-{}", key.replace(' ', "")).leak();
            shot(name, (1000., height), false, move || {
                let mut view = Settings::new(Data::new(root, true), HWND::default());
                view.page = page;
                // `TOYSRUST_OPEN` opens every expander; `TOYSRUST_AT=module:setting` scrolls to it.
                for (i, m) in ALL.iter().enumerate() {
                    for f in pages::of(m.key).map_or(&[][..], |p| p.fields) {
                        if std::env::var_os("TOYSRUST_OPEN").is_some() {
                            view.opened.insert((i, f.key), true);
                        }
                        if std::env::var("TOYSRUST_AT").is_ok_and(|at| at == format!("{}:{}", m.key, f.key)) {
                            view.target = Some((i, f.key));
                        }
                    }
                }
                Box::new(view)
            });
        }
        fs::remove_dir_all(root).unwrap();
    }

    /// `cargo test --release film_ -- --ignored`: the films of the README. The clicks are for a screen at 125%.
    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn film_settings() {
        let root = temp("film");
        let data = root.clone();
        let script = [
            (1200, Do::Click(1387, 694)), // Crop And Lock on
            (2400, Do::Click(145, 247)),  // Windowing & Layouts
            (3400, Do::Click(140, 447)),  // FancyZones
            (5200, Do::Click(700, 30)),
            (5600, Do::Type("mouse")),
        ];
        film("settings", (1200., 800.), false, 8500, &script, move || {
            let mut view = Settings::new(Data::new(data, true), HWND::default());
            view.startup = Some((false, |_| Ok(())));
            Box::new(view)
        });
        for name in ["readme-home-dark", "readme-home-light"] {
            let data = root.clone();
            shot(name, (1200., 800.), false, move || {
                let mut view = Settings::new(Data::new(data, true), HWND::default());
                view.startup = Some((false, |_| Ok(())));
                Box::new(view)
            });
        }
        let data = root.clone();
        let script = [(2600, Do::Click(120, 536)), (4200, Do::Click(120, 586)), (5800, Do::Click(120, 786))];
        film("welcome", (1100., 700.), false, 7800, &script, move || Box::new(oobe::Welcome::new(Data::new(data, true), HWND::default())));
        fs::remove_dir_all(root).unwrap();
    }

    /// A view with the pointer resting on a place of it.
    struct Pointed(Box<dyn View>, (f32, f32));
    impl View for Pointed {
        fn view(&mut self, ui: &mut Ui) {
            self.0.view(ui);
            ui.mouse_move(&mut Still, self.1);
        }
    }
    struct Still;
    impl View for Still {
        fn view(&mut self, _: &mut Ui) {}
    }

    /// `cargo test capture_quick_access -- --ignored`
    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture_quick_access() {
        let root = temp("shot-panel");
        let few = json!({"enabled": {"ColorPicker": true, "CmdPal": true, "FancyZones": true, "PowerToys Run": true, "Measure Tool": true, "Shortcut Guide": true}});
        let all = json!({"enabled": ALL.iter().map(|m| (m.key.to_string(), json!(true))).collect::<serde_json::Map<_, _>>()});
        for (name, on, more, at) in [("panel", few, false, (200., 110.)), ("panel-full", all.clone(), false, (90., 400.)), ("panel-all", all, true, (120., 130.))] {
            Store::write(&root.join("settings.json"), &on).unwrap();
            let data = root.clone();
            shot(name, panel::size(&Data::new(root.clone(), true), more), true, move || {
                let mut view = panel::Panel::new(Data::new(data, true), HWND::default());
                view.all = more;
                Box::new(Pointed(Box::new(view), at))
            });
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn windows() {
        let root = temp("capture");
        let pages = [
            ("home", Page::Home, (1200., 800.)),
            ("general", Page::General(Part::Start), (1200., 800.)),
            ("appearance", Page::General(Part::Look), (1200., 800.)),
            ("transparency", Page::General(Part::Glass), (1200., 800.)),
            ("quick-access", Page::General(Part::Quick), (1200., 800.)),
            ("shortcuts", Page::General(Part::Keys), (1200., 800.)),
            ("notifications", Page::General(Part::Notices), (1200., 800.)),
            ("updates", Page::General(Part::Updates), (1200., 800.)),
            ("backup", Page::General(Part::Backup), (1200., 800.)),
            ("changed", Page::General(Part::Changed), (1200., 800.)),
            ("privacy", Page::General(Part::Privacy), (1200., 800.)),
            ("diagnostics", Page::General(Part::Diagnostics), (1200., 800.)),
            ("about", Page::General(Part::About), (1200., 800.)),
            ("module", of_module("FancyZones"), (1200., 800.)),
            ("mouse", Page::Mouse, (1200., 800.)),
            ("search", Page::Search, (1200., 800.)),
            ("narrow", of_module("ColorPicker"), (620., 560.)),
            ("zoomit", of_module("ZoomIt"), (1200., 2000.)),
        ];
        for (name, page, size) in pages {
            let root = root.clone();
            shot(name, size, false, move || {
                let mut view = Settings::new(Data::new(root, true), HWND::default());
                view.page = page;
                view.search.query = "mouse".into();
                view.startup = Some((false, |_| Ok(())));
                Box::new(view)
            });
        }
        // Performance, measuring this very process through a window of its own.
        let data = root.clone();
        shot("performance", (1000., 760.), false, move || unsafe {
            let own = CreateWindowExW(Default::default(), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            let mut view = Settings::new(Data::new(data, true), own);
            view.page = Page::General(Part::Performance);
            Box::new(view)
        });
        let welcome = [("oobe", None, (1100., 700.)), ("oobe-colorpicker", Some("ColorPicker"), (1100., 700.)), ("oobe-zones", Some("FancyZones"), (1100., 700.)), ("oobe-narrow", Some("AdvancedPaste"), (640., 620.)), ("oobe-audio", Some("AudioSwitch"), (1100., 700.))];
        for (name, page, size) in welcome {
            let data = root.clone();
            shot(name, size, false, move || {
                let mut view = oobe::Welcome::new(Data::new(data, true), HWND::default());
                view.page = page;
                Box::new(view)
            });
        }
        let data = root.clone();
        shot("whats-new", (1100., 700.), false, move || Box::new(oobe::News::new(Data::new(data, true), HWND::default())));
        let data = root.clone();
        shot("accent-guide", (640., 760.), false, move || Box::new(accent_guide::Guide::new(data)));
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn character_sets_and_appearance_have_their_own_controls() {
    let root = temp("sets");
    Store::write(&root.join("settings.json"), &json!({"enabled": {"QuickAccent": true, "MouseJump": true}})).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("QuickAccent");
    let mut ui = start(&mut view, (1000., 4000.));
    let manage = res("QuickAccent_EditCharacterSets_Button.Content");
    let all = res("QuickAccent_CharacterSetsDialog_SelectAll.Content");
    let save = res("QuickAccent_CharacterSetsDialog.PrimaryButtonText");
    click(&mut ui, &mut view, &format!("{}: {manage}", res("QuickAccent_SelectedLanguage.Header")));
    click(&mut ui, &mut view, all);
    click(&mut ui, &mut view, res("QuickAccent_SelectedLanguage_Spanish"));
    click(&mut ui, &mut view, res("QuickAccent_SelectedLanguage_French"));
    let file = root.join("QuickAccent").join("settings.json");
    assert_eq!(Store::read(&file).unwrap(), Value::Null, "nothing is written before saving");
    ui.pass(&mut view);
    click(&mut ui, &mut view, save);
    assert_eq!(Store::read(&file).unwrap()["properties"]["selected_lang"], json!({"value": "FR,SP"}));
    click(&mut ui, &mut view, &format!("{}: {manage}", res("QuickAccent_SelectedLanguage.Header")));
    click(&mut ui, &mut view, all);
    ui.pass(&mut view);
    click(&mut ui, &mut view, save);
    assert_eq!(Store::read(&file).unwrap()["properties"]["selected_lang"], json!({"value": "ALL"}));
    // The colors of a style of one's own only show when it is the style.
    view.page = of_module("MouseJump");
    ui.pass(&mut view);
    click(&mut ui, &mut view, res("MouseUtils_MouseJump_Appearance.Header"));
    let has = |ui: &Ui| ui.nodes.iter().any(|n| n.name.starts_with(res("MouseUtils_MouseJump_BezelColor.Header")));
    assert!(!has(&ui));
    Store::write(&root.join("MouseJump").join("settings.json"), &json!({"properties": {"preview_type": {"value": "Custom"}}})).unwrap();
    view.data.reload();
    ui.pass(&mut view);
    assert!(has(&ui), "{:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>());
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn general_page_backs_up_restores_and_locks_what_policies_force() {
    let root = temp("host");
    let folder = temp("host-backups");
    let general = root.join("settings.json");
    Store::write(&general, &json!({"enabled": {"Awake": true}})).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.host_page.backup.folder = Some(folder.clone());
    let awake = ALL.iter().position(|m| m.key == "Awake").unwrap();
    view.data.policies[awake] = Some(false);
    assert!(!view.data.enabled(awake));
    let mut ui = start(&mut view, (1200., 6000.));
    let locked = ui.nodes.iter().find(|n| n.name.starts_with("Awake") && matches!(n.role, Role::Toggle(_))).unwrap();
    assert!(!locked.enabled);
    view.page = Page::General(Part::Start);
    ui.pass(&mut view);
    flip(&mut ui, &mut view, res("GeneralSettings_AlwaysRunAsAdminText.Header"));
    assert_eq!(Store::read(&general).unwrap()["run_elevated"], json!(true));
    view.page = Page::General(Part::Backup);
    ui.pass(&mut view);
    click(&mut ui, &mut view, &format!("{}: {}", res("General_SettingsBackupAndRestore.Header"), res("General_SettingsBackupAndRestore_ButtonBackup.Content")));
    Store::write(&general, &json!({"enabled": {"Awake": false}, "run_elevated": false})).unwrap();
    click(&mut ui, &mut view, &format!("{}: {}", res("General_SettingsBackupAndRestore.Header"), res("General_SettingsBackupAndRestore_ButtonRestore.Content")));
    assert_eq!(Store::read(&general).unwrap(), json!({"enabled": {"Awake": true}, "run_elevated": true}));
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_navigation_search_and_dashboard_lead_to_the_pages() {
    let root = temp("shell");
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    let mut ui = start(&mut view, (1200., 4000.));
    assert_eq!(view.page, Page::Home);
    // A group opens to show its utilities, and the mouse ones are a single page.
    let has = |ui: &Ui, name: &str| ui.nodes.iter().any(|n| n.name == name && matches!(n.role, Role::Nav(_)));
    assert!(!has(&ui, res("Shell_MouseUtilities.Content")));
    click(&mut ui, &mut view, res("Shell_TopLevelInputOutput.Content"));
    click(&mut ui, &mut view, res("Shell_MouseUtilities.Content"));
    assert_eq!(view.page, Page::Mouse);
    assert!(has(&ui, res("Shell_MouseUtilities.Content")) && ui.nodes.iter().any(|n| n.name == res("MouseUtils_Enable_MouseJump.Header")));
    // The box finds utilities and settings by their texts.
    let (modules, settings) = search::find(res("AlwaysOnTop_Sound.Header"));
    assert!(modules.is_empty() && settings.iter().any(|h| h.page == of_module("AlwaysOnTop")));
    for query in ["material", "update", "quick access", "tour", "backup"] {
        assert!(search::find(query).1.iter().any(|h| matches!(h.page, Page::General(_))), "{query}");
    }
    let (modules, _) = search::find("fancyzones");
    assert_eq!(modules[0].page, of_module("FancyZones"));
    view.search.query = "fancyzones".into();
    view.page = Page::Search;
    ui.pass(&mut view);
    click(&mut ui, &mut view, "FancyZones");
    assert_eq!(view.page, of_module("FancyZones"));
    // The dashboard: a switch, and the order saved.
    view.page = Page::Home;
    view.groups = Default::default();
    ui.pass(&mut view);
    flip(&mut ui, &mut view, "Awake");
    assert_eq!(Store::read(&root.join("settings.json")).unwrap()["enabled"]["Awake"], json!(false));
    click(&mut ui, &mut view, res("Dashboard_SortBy_ToolTip.Text"));
    click(&mut ui, &mut view, res("Dashboard_SortByStatus.Text"));
    assert_eq!(Store::read(&root.join("settings.json")).unwrap()["dashboard_sort_order"], json!(1));
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    // Narrow, the navigation is behind a button.
    let mut ui = start(&mut view, (600., 800.));
    assert!(!has(&ui, res("SettingsTooltip.Text")));
    click(&mut ui, &mut view, tr("Menu", "Menú"));
    click(&mut ui, &mut view, res("SettingsTooltip.Text"));
    assert_eq!(view.page, Page::General(Part::Start));
    assert!(!ui.any_popup());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_plugins_of_powertoys_run_are_written_as_powertoys_writes_them() {
    let root = temp("run-plugins");
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("PowerToys Run");
    let mut ui = start(&mut view, (1000., 4000.));
    let spec = &crate::run::PLUGINS[0];
    click(&mut ui, &mut view, crate::run::text(spec.name));
    flip(&mut ui, &mut view, res("PowerLauncher_IncludeInGlobalResultTitle.Text"));
    flip(&mut ui, &mut view, crate::run::text(spec.options[0].label));
    let doc = Store::read(&root.join("PowerToys Run").join("settings.json")).unwrap();
    let all = doc["plugins"].as_array().unwrap();
    assert_eq!(all.len(), crate::run::PLUGINS.len());
    let first = all.iter().find(|p| p["Id"] == spec.guid).unwrap();
    assert_eq!((&first["IsGlobal"], &first["AdditionalOptions"][0]["Value"]), (&json!(!spec.global), &json!(true)));
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    // Every plugin unfolded, with all its options, fits.
    for spec in crate::run::PLUGINS {
        view.opened.insert((usize::MAX, spec.guid), true);
    }
    for width in [1000., 600.] {
        let ui = start(&mut view, (width, 20000.));
        assert!(ui.cut.is_empty(), "{width}: {:?}", ui.cut);
        for o in crate::run::PLUGINS.iter().flat_map(|p| p.options) {
            assert!(ui.nodes.iter().any(|n| n.name == crate::run::text(o.label)), "{}", o.key);
        }
    }
    fs::remove_dir_all(root).unwrap();
}

/// A plugin that others make, with an option of each kind.
fn community_plugin(root: &std::path::Path) -> Value {
    let dir = crate::run::community::folder(root).join("Zed");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.dll"), "").unwrap();
    let plugin = json!({"ID": "AB", "ActionKeyword": "zz", "IsGlobal": false, "Name": "Zed", "Author": "Ada", "Version": "1.2.0", "Language": "csharp", "Website": "https://example.com", "ExecuteFileName": "a.dll", "IcoPathDark": "d.png", "IcoPathLight": "l.png"});
    fs::write(dir.join("plugin.json"), plugin.to_string()).unwrap();
    let items = json!([{"Key": "Red", "Value": "3"}, {"Key": "Blue", "Value": "7"}]);
    let options = json!([
        {"Key": "a", "DisplayLabel": "Tick", "PluginOptionType": 0, "Value": false, "ComboBoxValue": 0, "NumberValue": 0},
        {"Key": "b", "DisplayLabel": "Choice", "DisplayDescription": "Which one", "PluginOptionType": 1, "Value": false, "ComboBoxValue": 7, "ComboBoxItems": items, "NumberValue": 0},
        {"Key": "c", "DisplayLabel": "Words", "PluginOptionType": 2, "Value": false, "ComboBoxValue": 0, "TextValue": "hi", "NumberValue": 0},
        {"Key": "d", "DisplayLabel": "Number", "PluginOptionType": 3, "Value": false, "ComboBoxValue": 0, "NumberValue": 4.5, "NumberBoxMin": 0},
        {"Key": "e", "DisplayLabel": "Both", "SecondDisplayLabel": "Several lines", "PluginOptionType": 14, "Value": true, "ComboBoxValue": 0, "TextValue": "one\rtwo", "NumberValue": 0},
    ]);
    json!({"Id": "AB", "Name": "Zed", "Disabled": false, "IsGlobal": false, "ActionKeyword": "zz", "WeightBoost": 0, "AdditionalOptions": options})
}

#[test]
fn the_plugins_of_others_have_their_options_in_the_page() {
    let root = temp("run-others");
    let entry = community_plugin(&root);
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("PowerToys Run");
    let mut ui = start(&mut view, (1000., 6000.));
    let read = || {
        let doc = Store::read(&root.join("PowerToys Run").join("settings.json")).unwrap();
        doc["plugins"].as_array().unwrap().iter().find(|p| p["Id"] == "AB").unwrap().clone()
    };
    // Without an entry yet, it gets one.
    click(&mut ui, &mut view, "Zed");
    flip(&mut ui, &mut view, res("PowerLauncher_IncludeInGlobalResultTitle.Text"));
    assert_eq!((&read()["IsGlobal"], &read()["ActionKeyword"], &read()["Version"]), (&json!(true), &json!("zz"), &json!("1.2.0")));
    Store::update(&root.join("PowerToys Run").join("settings.json"), |doc| {
        let all = doc["plugins"].as_array_mut().unwrap();
        *all.iter_mut().find(|p| p["Id"] == "AB").unwrap() = entry;
    })
    .unwrap();
    view.data.reload();
    for width in [600., 1000.] {
        ui = start(&mut view, (width, 6000.));
        assert!(ui.cut.is_empty(), "{width}: {:?}", ui.cut);
    }
    flip(&mut ui, &mut view, "Tick");
    flip(&mut ui, &mut view, "Both");
    let options = read()["AdditionalOptions"].clone();
    assert_eq!((&options[0]["Value"], &options[4]["Value"], &options[4]["TextValue"]), (&json!(true), &json!(false), &json!("one\rtwo")));
    for name in ["Choice", "Words", "Number", "Several lines"] {
        assert!(ui.nodes.iter().any(|n| n.name == name), "{name}");
    }
    fs::remove_dir_all(root).unwrap();
}

/// `cargo test capture_run_page -- --ignored`
#[test]
#[ignore = "needs a desktop: opens a window off screen"]
fn capture_run_page() {
    struct Scrolled(Settings);
    impl View for Scrolled {
        fn view(&mut self, ui: &mut Ui) {
            // `TOYSRUST_SCROLL=900` looks further down.
            let down = std::env::var("TOYSRUST_SCROLL").ok().and_then(|s| s.parse().ok()).unwrap_or(0.);
            ui.scroll_to(id_of(1, "page"), down);
            self.0.view(ui);
        }
        fn notice(&mut self, _: &mut Ui, _: Notice) {}
    }
    let root = temp("run-page");
    let entry = community_plugin(&root);
    Store::write(&root.join("PowerToys Run").join("settings.json"), &json!({"plugins": [entry]})).unwrap();
    let data = root.clone();
    capture::shot("run-page", (1200., 1500.), true, move || {
        let mut view = Settings::new(Data::new(data, true), HWND::default());
        view.page = of_module("PowerToys Run");
        // `TOYSRUST_PLUGIN=Indexer` unfolds that one.
        let wanted = std::env::var("TOYSRUST_PLUGIN").unwrap_or_default();
        let spec = crate::run::PLUGINS.iter().find(|p| format!("{:?}", p.id) == wanted).unwrap_or(&crate::run::PLUGINS[0]);
        if wanted == "Zed" {
            view.data.reload();
            view.run.open.insert("AB".into());
        } else {
            view.opened.insert((usize::MAX, spec.guid), true);
        }
        Box::new(Scrolled(view))
    });
    fs::remove_dir_all(root).unwrap();
}

fn saved(root: &std::path::Path, module: &str) -> Value {
    Store::read(&root.join(module).join("settings.json")).unwrap()["properties"].clone()
}

#[test]
fn expanders_lists_and_dialogs_write_what_powertoys_writes() {
    let root = temp("lists");
    Store::write(&root.join("settings.json"), &json!({"enabled": {"ColorPicker": true, "AdvancedPaste": true, "LightSwitch": true}})).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("ColorPicker");
    let mut ui = start(&mut view, (1000., 4000.));
    assert!(!ui.nodes.iter().any(|n| n.name == res("ColorPicker_PrimaryClick.Header")), "closed at first");
    click(&mut ui, &mut view, res("ColorPicker_MouseActions.Header"));
    assert!(ui.nodes.iter().any(|n| n.name == res("ColorPicker_PrimaryClick.Header")));
    flip(&mut ui, &mut view, "HEX");
    let formats = saved(&root, "ColorPicker")["visiblecolorformats"].clone();
    assert_eq!(formats["HEX"]["Key"], json!(false));
    assert_eq!(formats.as_object().unwrap().keys().next().unwrap(), "HEX", "the order is the list's");

    view.page = of_module("AdvancedPaste");
    ui.pass(&mut view);
    assert!(!ui.nodes.iter().any(|n| n.name == res("PasteAsPngFile.Header")));
    click(&mut ui, &mut view, res("PasteAsFile.Header"));
    flip(&mut ui, &mut view, res("PasteAsPngFile.Header"));
    assert_eq!(saved(&root, "AdvancedPaste")["additional-actions"]["paste-as-file"]["paste-as-png-file"]["isShown"], json!(true));

    view.page = of_module("LightSwitch");
    ui.pass(&mut view);
    let box_of = |ui: &Ui, name: &str| ui.nodes.iter().find(|n| n.name == name && matches!(n.role, Role::Edit(_))).map(|n| n.id);
    assert!(box_of(&ui, res("LightSwitch_TurnOnDarkMode.Header")).is_none());
    Store::write(&root.join("LightSwitch").join("settings.json"), &json!({"properties": {"scheduleMode": {"value": "FixedHours"}}})).unwrap();
    view.data.reload();
    ui.pass(&mut view);
    let id = box_of(&ui, res("LightSwitch_TurnOnDarkMode.Header")).unwrap();
    ui.set_focus(id, false);
    ui.pass(&mut view);
    ui.set_value(&mut view, Ev::SetText(id, "21:30".into()));
    assert_eq!(saved(&root, "LightSwitch")["darkTime"], json!({"value": 1290}));
    // Each way of deleting backups has its own card for the one count.
    view.page = of_module("Hosts");
    ui.pass(&mut view);
    let id = box_of(&ui, res("Hosts_Backup_CountInput_Header")).unwrap();
    ui.set_value(&mut view, Ev::SetNumber(id, 7.));
    assert_eq!(saved(&root, "Hosts")["DeleteBackupsCount"], json!(7));
    assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn light_switch_asks_for_a_location_and_draws_the_day() {
    let root = temp("location");
    Store::write(&root.join("settings.json"), &json!({"enabled": {"LightSwitch": true}})).unwrap();
    Store::write(&root.join("LightSwitch").join("settings.json"), &json!({"properties": {"scheduleMode": {"value": "SunsetToSunrise"}, "sunrise_offset": {"value": -1439}}})).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("LightSwitch");
    let mut ui = start(&mut view, (1000., 4000.));
    let warning = res("LightSwitch_LocationWarningBar.Title");
    assert!(ui.nodes.iter().any(|n| n.name.starts_with(warning)));
    assert!(!ui.nodes.iter().any(|n| n.name.starts_with("Timeline")));

    click(&mut ui, &mut view, &format!("{}: {}", res("LightSwitch_LocationSettingsCard.Header"), res("LightSwitch_SetLocationButton.Content")));
    let save = res("LightSwitch_LocationDialog.PrimaryButtonText");
    assert!(!ui.nodes.iter().find(|n| n.name == save).unwrap().enabled, "nothing to save yet");
    for (name, value) in [("LightSwitch_LatitudeBox.Header", "40"), ("LightSwitch_LongitudeBox.Header", "-3,5")] {
        let id = ui.nodes.iter().find(|n| n.name == res(name)).unwrap().id;
        ui.set_focus(id, false);
        ui.pass(&mut view);
        ui.set_value(&mut view, Ev::SetText(id, value.into()));
    }
    ui.pass(&mut view);
    click(&mut ui, &mut view, save);
    let saved = saved(&root, "LightSwitch");
    assert_eq!((&saved["latitude"], &saved["longitude"]), (&json!({"value": "40"}), &json!({"value": "-3.5"})));
    let light = saved["lightTime"]["value"].as_i64().unwrap();
    // In the local time of this computer, whatever it is.
    assert_eq!(light, crate::modules::light_switch::today_sun((40., -3.5)).0 as i64);
    // The offset that would have left the day is brought back.
    assert_eq!(saved["sunrise_offset"]["value"].as_i64().unwrap(), -light);
    ui.pass(&mut view);
    assert!(ui.nodes.iter().any(|n| n.name.starts_with("Timeline")));
    assert!(!ui.nodes.iter().any(|n| n.name.starts_with(warning)));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn restoring_the_defaults_of_a_page_can_be_undone() {
    let root = temp("reset");
    fs::write(root.join("settings.json"), r#"{"enabled":{"AlwaysOnTop":true}}"#).unwrap();
    fs::create_dir_all(root.join("AlwaysOnTop")).unwrap();
    let module = root.join("AlwaysOnTop").join("settings.json");
    let before = json!({"name": "AlwaysOnTop", "version": "9", "properties": {"frame-enabled": {"value": false}, "sound-enabled": {"value": false}, "other": 1}});
    Store::write(&module, &before).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("AlwaysOnTop");
    let mut ui = start(&mut view, (1000., 4000.));
    click(&mut ui, &mut view, "Default settings – Always On Top: Restore defaults");
    // Only what the page shows goes; the rest of the file and the module's switch stay.
    assert_eq!(Store::read(&module).unwrap(), json!({"name": "AlwaysOnTop", "version": "9", "properties": {"other": 1}}));
    assert_eq!(Store::read(&root.join("settings.json")).unwrap(), json!({"enabled": {"AlwaysOnTop": true}}));
    ui.pass(&mut view);
    click(&mut ui, &mut view, "Default settings – Always On Top: Undo");
    assert_eq!(Store::read(&module).unwrap(), before);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn zoomit_goes_back_to_its_defaults_in_the_registry_of_a_test_key() {
    use crate::modules::zoomit::config;
    let root = temp("zoomit-reset");
    let key = config::key_path(true, &root);
    let mut changed = config::Config::default();
    changed.set_dword("AnimnateZoom", 0);
    changed.set_dword("OptionsShown", 1);
    changed.save(&key).unwrap();
    let mut data = Data::new(root.clone(), true);
    let undo = data.reset(ALL.iter().position(|m| m.key == "ZoomIt").unwrap()).unwrap();
    let now = config::Config::load(&key);
    data.undo(undo);
    let back = config::Config::load(&key);
    config::delete(&key);
    // What the page does not show is left as it was.
    assert!(now.bool("AnimnateZoom") && now.bool("OptionsShown"));
    assert!(!back.bool("AnimnateZoom"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn toysrust_options_go_to_their_own_file_and_recent_pages_are_offered() {
    let root = temp("own");
    let general = r#"{"theme":"dark"}"#;
    fs::write(root.join("settings.json"), general).unwrap();
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = Page::General(Part::Start);
    let mut ui = start(&mut view, (1000., 4000.));
    click(&mut ui, &mut view, "When this window opens");
    click(&mut ui, &mut view, "The last page I visited");
    let own = || Store::read(&crate::prefs::path(&root)).unwrap();
    assert_eq!(own(), json!({"reopen_last_page": true, "open_page": "Home"}));
    assert_eq!(fs::read_to_string(root.join("settings.json")).unwrap(), general);
    view.go(&mut ui, of_module("AlwaysOnTop"));
    view.go(&mut ui, Page::General(Part::Start));
    assert_eq!(own()["last_page"], "General");
    assert_eq!(own()["recent_pages"], json!(["General", "AlwaysOnTop"]));
    assert_eq!(view.recent(), [of_module("AlwaysOnTop")]);
    // The empty search box offers it, and Enter goes there.
    ui.set_focus(id_of(1, "search"), true);
    ui.pass(&mut view);
    ui.pass(&mut view);
    assert!(ui.nodes.iter().any(|n| n.name == "Always On Top" && matches!(n.role, Role::ListItem(true))));
    click(&mut ui, &mut view, "Always On Top");
    assert_eq!(view.page, of_module("AlwaysOnTop"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_material_is_chosen_and_glass_offers_its_sliders() {
    let root = temp("material");
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = Page::General(Part::Glass);
    let mut ui = start(&mut view, (1000., 4000.));
    let slider = |ui: &Ui| ui.nodes.iter().any(|n| n.name.starts_with("Frost"));
    assert!(!slider(&ui));
    click(&mut ui, &mut view, "Window material");
    click(&mut ui, &mut view, "Glass");
    ui.pass(&mut view);
    assert_eq!(Store::read(&crate::prefs::path(&root)).unwrap(), json!({"material": "glass"}));
    assert!(slider(&ui));
    for width in [1000., 600.] {
        ui.size.0 = width;
        ui.pass(&mut view);
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
    }
    // The other tests expect the defaults.
    crate::prefs::apply(&Value::Null);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_tour_goes_through_the_window_and_can_be_left() {
    let root = temp("tour");
    for size in [(1200., 800.), (1000., 700.), (480., 480.)] {
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.start_tour();
        let mut ui = start(&mut view, size);
        ui.pass(&mut view);
        for (step, page) in [Page::Home, Page::Home, of_module("ColorPicker"), of_module("ColorPicker"), Page::Home, Page::Home].into_iter().enumerate() {
            assert_eq!(view.page, page);
            assert!(ui.cut.is_empty(), "{step} at {size:?}: {:?}", ui.cut);
            // Its buttons are inside the window, and the first has the keyboard.
            let top: Vec<_> = ui.nodes.iter().filter(|n| n.layer == 1 && n.role == Role::Button).collect();
            assert!(top.len() >= 2 && top.iter().all(|n| n.rect.w > 30. && n.rect.bottom() <= size.1), "{step} at {size:?}: {top:?}");
            assert_eq!(ui.focus, top[0].id);
            if step == 2 && size.0 > 500. {
                let on = view.data.enabled(ALL.iter().position(|m| m.key == "ColorPicker").unwrap());
                let switch = ui.nodes.iter().find(|n| n.layer == 1 && matches!(n.role, Role::Toggle(_))).unwrap().id;
                ui.click(&mut view, switch);
                assert_eq!(Store::read(&root.join("settings.json")).unwrap()["enabled"]["ColorPicker"], json!(!on));
            }
            ui.key(&mut view, 0x0D, Mods::default());
            ui.pass(&mut view);
            ui.pass(&mut view);
        }
        assert!(view.tour.is_none() && !ui.any_popup());
        // Again, and out with Esc.
        view.start_tour();
        ui.pass(&mut view);
        assert!(ui.any_popup());
        ui.key(&mut view, 0x1B, Mods::default());
        ui.pass(&mut view);
        assert!(view.tour.is_none() && !ui.any_popup());
        // And from its button.
        view.page = Page::General(Part::About);
        ui.pass(&mut view);
        click(&mut ui, &mut view, "Tour: Take the tour");
        ui.pass(&mut view);
        assert!(view.tour.is_some() && ui.any_popup() && view.page == Page::Home);
    }
    fs::remove_dir_all(root).unwrap();
}

/// Both on top of one another, in the same layer.
fn overlap(ui: &Ui) -> Option<(String, String)> {
    let of = |n: &&Node| matches!(n.role, Role::Button | Role::Link | Role::Toggle(_) | Role::Edit(_) | Role::Combo { .. });
    let all: Vec<_> = ui.nodes.iter().filter(of).collect();
    let hit = |a: Rect, b: Rect| a.x + 1. < b.right() && b.x + 1. < a.right() && a.y + 1. < b.bottom() && b.y + 1. < a.bottom();
    all.iter().enumerate().find_map(|(i, a)| all[i + 1..].iter().find(|b| a.layer == b.layer && hit(a.rect, b.rect)).map(|b| (a.name.clone(), b.name.clone())))
}

/// `cargo test in_every_language -- --ignored`
#[test]
#[ignore = "changes the language and the size of the text of the other tests: run it alone"]
fn narrow_windows_in_every_language() {
    let root = temp("languages");
    let mut bad = vec![];
    // `TOYSRUST_TAGS=en-US,es-ES` for only some, to run them at the same time in several processes.
    let only = std::env::var("TOYSRUST_TAGS").unwrap_or_default();
    for tag in crate::lang::LANGS.map(|l| l.1).into_iter().filter(|t| only.is_empty() || only.contains(t)) {
        crate::lang::set(crate::lang::of_tag(tag));
        for text in [0, 150] {
            crate::prefs::apply(&json!({ "text_size": text }));
            let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
            for part in Part::ALL {
                view.page = Page::General(part);
                for w in [480., 800., 1200.] {
                    let ui = start(&mut view, (w, 6000.));
                    bad.extend(overlap(&ui).map(|o| format!("{tag} {text} {part:?} {w}: {o:?}")));
                }
            }
            view.start_tour();
            let mut ui = start(&mut view, (480., 480.));
            for step in 0..6 {
                ui.pass(&mut view);
                ui.pass(&mut view);
                bad.extend(overlap(&ui).map(|o| format!("{tag} {text} tour {step}: {o:?}")));
                ui.key(&mut view, 0x0D, Mods::default());
            }
            let mut view = panel::Panel::new(Data::new(root.clone(), true), HWND::default());
            let size = panel::size(&view.data, false);
            let mut ui = start(&mut view, size);
            click(&mut ui, &mut view, res("MoreLabel.Text"));
            if text == 0 {
                bad.extend(ui.cut.iter().map(|c| format!("{tag} panel: {c}")));
            }
        }
    }
    crate::lang::set(crate::lang::Lang::En);
    crate::prefs::apply(&Value::Null);
    fs::remove_dir_all(root).unwrap();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_damaged_file_of_options_is_set_aside() {
    let root = temp("damaged");
    let path = crate::prefs::path(&root);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for text in ["{\"half", "[]"] {
        fs::write(&path, text).unwrap();
        crate::prefs::update(&root, |d| d["last_page"] = json!("Home")).unwrap();
        assert_eq!(Store::read(&path).unwrap(), json!({"last_page": "Home"}));
        assert_eq!(fs::read_to_string(path.with_extension("json.bad")).unwrap(), text);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_card_that_asks_for_a_star_fits_and_goes_for_good() {
    let root = temp("star");
    let ask = "Star ToysRust on GitHub";
    let shown = |ui: &Ui| ui.nodes.iter().any(|n| n.name.starts_with(ask));
    for (size, text) in [((1200., 800.), 0), ((480., 480.), 0), ((480., 480.), 150)] {
        Store::write(&crate::prefs::path(&root), &json!({"ask_star": 5, "text_size": text})).unwrap();
        let open = || Settings::new(Data::new(root.clone(), true), HWND::default());
        let mut view = open();
        crate::prefs::apply(&view.data.own);
        view.remind_star(10);
        let mut ui = start(&mut view, size);
        assert!(shown(&ui) && ui.cut.is_empty(), "{size:?}: {:?}", ui.cut);
        let card = ui.nodes.iter().find(|n| n.name.starts_with(ask)).unwrap().rect;
        assert!(card.y >= window::CAPTION && card.x >= 0. && card.bottom() <= size.1, "{size:?}: {card:?}");
        // What is under it cannot be clicked.
        assert_eq!(ui.node_at((card.x + 2., card.y + 2.)).unwrap().role, Role::Alert);
        // Closed, it comes back in a month.
        click(&mut ui, &mut view, "Close");
        assert!(!shown(&ui));
        let mut view = open();
        view.remind_star(20);
        assert!(!view.star);
        view.remind_star(10 + 30 * 24 * 60 * 60);
        assert!(view.star);
        let mut ui = start(&mut view, size);
        click(&mut ui, &mut view, "Don't show again");
        assert!(!shown(&ui));
        let mut view = open();
        view.remind_star(i64::MAX);
        assert!(!view.star);
    }
    // The other tests expect the defaults.
    crate::prefs::apply(&Value::Null);
    fs::remove_dir_all(root).unwrap();
}

/// `cargo test capture_star -- --ignored`
#[test]
#[ignore = "needs a desktop: opens windows off screen"]
fn capture_star() {
    let root = temp("capture-star");
    for (name, size) in [("star", (1200., 800.)), ("star-light", (1200., 800.)), ("star-narrow", (480., 600.))] {
        let root = root.clone();
        capture::shot(name, size, false, move || {
            let mut view = Settings::new(Data::new(root, true), HWND::default());
            view.star = true;
            Box::new(view)
        });
    }
    fs::remove_dir_all(root).unwrap();
}

/// Films the tour off screen (see `capture::film`), `TOYSRUST_SIZE=600x700` in another size.
#[test]
#[ignore = "needs a desktop"]
fn film_tour() {
    use capture::Do;
    let root = temp("film-tour");
    let size = std::env::var("TOYSRUST_SIZE").ok().and_then(|s| s.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap()))).unwrap_or((1200., 800.));
    let light = std::env::var_os("TOYSRUST_LIGHT").is_some();
    let name = if light { "tour-light" } else { "tour" };
    let script = [(4500, Do::Key(0x0D)), (8000, Do::Key(0x0D)), (11000, Do::Key(0x09)), (11100, Do::Key(0x09)), (11200, Do::Key(0x09)), (11300, Do::Key(0x20)), (13500, Do::Key(0x09)), (14000, Do::Key(0x0D)), (17000, Do::Key(0x0D)), (20000, Do::Key(0x0D))];
    let path = root.clone();
    capture::film(name, size, false, 23000, &script, move || {
        let mut view = Settings::new(Data::new(path, true), HWND::default());
        view.start_tour();
        Box::new(view)
    });
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn painting_only_what_changed_looks_the_same() {
    use crate::ui::gfx::Renderer;
    let root = temp("repaint");
    let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
    view.page = of_module("ColorPicker");
    let mut ui = start(&mut view, (1100., 800.));
    let (size, back) = ((1375, 1000), Argb::rgb(0x202020));
    let mut kept = Renderer::offscreen(size).unwrap();
    let mut parts = 0;
    ui.motion = true;
    for frame in 0..150 {
        ui.now += 33.;
        // The pointer goes around, a page changes, it scrolls and the tour begins and goes on.
        ui.mouse_move(&mut view, ((frame * 37 % 1100) as f32, (frame * 23 % 800) as f32));
        match frame {
            20 => view.page = Page::Home,
            30 => ui.wheel((700., 500.), -3., -1.),
            40 => view.start_tour(),
            90 | 120 => drop(ui.key(&mut view, 0x0D, Mods::default())),
            _ => {}
        }
        ui.pass(&mut view);
        kept.draw(ui.layers(), back, 1.25).unwrap();
        parts += kept.partial() as usize;
        if frame % 12 == 0 || (40..46).contains(&frame) {
            let mut fresh = Renderer::offscreen(size).unwrap();
            fresh.draw(ui.layers(), back, 1.25).unwrap();
            let (a, b) = (kept.pixels().unwrap(), fresh.pixels().unwrap());
            let off = a.iter().zip(&b).filter(|(a, b)| a.abs_diff(**b) > 2).count();
            assert!(off == 0, "frame {frame}: {off} bytes differ");
        }
    }
    assert!(parts > 80, "{parts}");
    fs::remove_dir_all(root).unwrap();
}
