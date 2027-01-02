use super::{pages::*, settings::{self, Config}, window::{HEIGHT, Palette, SHOW, WIDTH}};
use crate::{
    run::{Action, plugins::{App, Browser, Host, RegKey, Service, Win}, terminal::Terminal, tests::Fake as Computer, timedate::Moment},
    settings::{Argb, Store},
    ui::{gfx::Image, theme::Theme, *},
};
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, rc::Rc};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Run's made-up computer, with what Command Palette adds.
pub struct Fake;

impl Sys for Fake {
    fn clipboard(&self) -> Vec<Clip> {
        let clip = |id: &str, text: &str, minutes: i64| Clip { id: id.into(), text: text.into(), time: 1_646_408_119_000 - minutes * 60_000 };
        vec![clip("a", "first copied text\nwith two lines", 1), clip("b", "https://example.com", 5), clip("c", "", 5000)]
    }
    /// Stripes.
    fn clip_picture(&self, _: &str, side: u32) -> Option<Image> {
        let (w, h) = (side, side * 5 / 8);
        Some(Image { size: (w, h), pixels: Rc::new((0..w * h).map(|i| [0xFF2D_7FF9, 0xFF2F_A866, 0xFFF2_B134][((i % w + i / w) / side.div_ceil(9)) as usize % 3]).collect()) })
    }
    fn delete_clip(&self, _: &str) {}
    fn rdp_servers(&self) -> Vec<String> {
        vec!["server01".into()]
    }
}

macro_rules! forward {
    ($($name:ident($($arg:ident: $type:ty),*) -> $out:ty;)*) => {
        impl Host for Fake {
            $(fn $name(&self $(, $arg: $type)*) -> $out { Computer.$name($($arg),*) })*
            fn files(&self, text: &str, _: &[String], _: bool) -> Vec<(String, String)> {
                [(r"C:\Users\me\report.txt", "report.txt"), (r"C:\Windows", "Windows")].iter().filter(|f| f.1.to_lowercase().contains(text)).map(|f| (f.0.into(), f.1.into())).collect()
            }
            fn terminals(&self) -> Vec<Terminal> {
                let settings = r#"{"profiles": {"list": [{"name": "PowerShell"}, {"name": "Ubuntu"}, {"name": "Old", "hidden": true}]}}"#;
                vec![Terminal { name: "Windows Terminal".into(), aumid: "WT!App".into(), settings: settings.into() }]
            }
        }
    };
}
forward! {
    apps() -> Rc<Vec<App>>; windows() -> Vec<Win>; services() -> Vec<Service>; registry(a: &str, b: &str) -> Option<RegKey>;
    list(a: &str) -> Option<Vec<(String, bool)>>; kind(a: &str) -> Option<bool>; env() -> Vec<(String, String)>;
    shell_history() -> Vec<(String, i64)>; decimal() -> char; now() -> Moment; offset_at(a: i64) -> i32;
    time_text(a: &Moment, b: bool) -> String; date_text(a: &Moment, b: bool) -> String; day_name(a: u32) -> String;
    month_name(a: u32) -> String; first_day_of_week() -> u32; browser() -> Browser; uefi() -> bool;
}

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("toysrust-cmdpal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn items(dir: &Path, cfg: &Config, page: Page, query: &str) -> Vec<Item> {
    Ctx { sys: &Fake, cfg, state: &Value::Null, dir, root: dir.into(), extra: &[], bands: &[] }.items(page, query, 0)
}

#[test]
fn the_settings_are_read_and_changed_as_command_palette_writes_them() {
    let cfg = Config::read(&Value::Null);
    assert_eq!(cfg.hotkey, Some(settings::DEFAULT_HOTKEY));
    assert_eq!(cfg.alias_of("com.microsoft.cmdpal.calculator"), Some("="));
    let mut doc = json!({"Theme": "Dark", "SummonOn": "ToPrimary", "EscapeKeyBehaviorSetting": "AlwaysHide", "Hotkey": {"win": false, "ctrl": true, "code": 32}});
    let cfg = Config::read(&doc);
    assert_eq!((cfg.summon_on, cfg.escape, cfg.hotkey.map(|h| (h.win, h.ctrl))), (1, 3, Some((false, true))));
    // An alias belongs to one command, and the defaults are kept beside it.
    settings::set_alias(&mut doc, "com.microsoft.cmdpal.run", "=");
    let cfg = Config::read(&doc);
    assert_eq!(cfg.alias_of("com.microsoft.cmdpal.run"), Some("="));
    assert_eq!(cfg.alias_of("com.microsoft.cmdpal.calculator"), None);
    assert_eq!(cfg.alias_of("com.microsoft.cmdpal.registry"), Some(":"));
    settings::set_provider(&mut doc, "AllApps", false);
    settings::pin(&mut doc, "Bookmarks", "b1", true);
    let cfg = Config::read(&doc);
    assert!(!cfg.enabled("AllApps"));
    assert_eq!(cfg.pinned, [("Bookmarks".to_string(), "b1".to_string())]);
    assert_eq!(doc["Theme"], "Dark");
}

#[test]
fn what_was_used_lately_weighs_more_and_fades() {
    let mut state = json!({"Other": 1});
    let now = 1_800_000_000;
    settings::record(&mut state, "a", now);
    settings::record(&mut state, "b", now);
    settings::record(&mut state, "a", now);
    assert_eq!(state["RecentCommands"]["History"][0]["CommandId"], "a");
    assert_eq!(settings::weight(&state, "b", now), 20);
    assert_eq!(settings::weight(&state, "b", now + 3 * 86400), 10);
    assert!(settings::weight(&state, "a", now) > 20);
    assert_eq!(settings::weight(&state, "c", now), 0);
    assert_eq!(state["Other"], 1);
}

#[test]
fn the_home_page_offers_commands_apps_and_fallbacks() {
    let dir = folder("home");
    let mut cfg = Config::read(&Value::Null);
    let all = items(&dir, &cfg, Page::Home, "");
    assert!(all.iter().any(|i| i.primary.does == Do::Go(Page::Calculator)));
    assert!(all.iter().all(|i| i.provider != "AllApps" || i.primary.does == Do::Go(Page::Apps)));
    let found = items(&dir, &cfg, Page::Home, "notepad");
    assert_eq!(found[0].title, "Notepad");
    // Nothing typed reaches a shell by itself: running it is one more result.
    assert!(found.iter().any(|i| i.provider == "com.microsoft.cmdpal.builtin.run"));
    assert!(found.iter().any(|i| i.provider == "com.microsoft.cmdpal.builtin.websearch"));
    let sum = items(&dir, &cfg, Page::Home, "6*7");
    assert!(sum.iter().any(|i| i.primary.does == Do::Sum("6*7".into(), "42".into())));
    // Files are searched on their page; a path is answered at once.
    let find = Do::Find(Page::Files, "notepad".into());
    assert!(found.iter().any(|i| i.primary.does == find) && !items(&dir, &cfg, Page::Home, r"C:\Users\me\").iter().any(|i| matches!(i.primary.does, Do::Find(..))));
    // Settings pages, the time and known servers, by what they are called.
    let from = |q: &str, provider: &str| items(&dir, &cfg, Page::Home, q).iter().any(|i| i.provider == provider && !matches!(i.primary.does, Do::Go(_)));
    assert!(from("bluetooth", "com.microsoft.cmdpal.builtin.windowssettings") && from("time", "com.microsoft.cmdpal.builtin.datetime") && from("server", "com.microsoft.cmdpal.builtin.remotedesktop"));
    assert!(!from("notepad", "com.microsoft.cmdpal.builtin.windowssettings") && !from("notepad", "com.microsoft.cmdpal.builtin.remotedesktop"));
    // Pinned commands come first.
    cfg.pinned = vec![("".into(), "com.microsoft.cmdpal.timedate".into())];
    assert_eq!(items(&dir, &cfg, Page::Home, "")[0].id, "com.microsoft.cmdpal.timedate");
    // Also those of inside a page: once each, and not when typing finds them already.
    let app = "shell:AppsFolder\\id.Notepad";
    cfg.pinned = vec![("AllApps".into(), app.into()), ("com.microsoft.cmdpal.builtin.system".into(), format!("com.microsoft.cmdpal.system.{}", crate::app::tr("Lock", "Bloquear")))];
    let home = items(&dir, &cfg, Page::Home, "");
    assert_eq!((home[0].id.as_str(), home[1].provider), (app, "com.microsoft.cmdpal.builtin.system"));
    assert_eq!(home.iter().filter(|i| i.id == app).count(), 1);
    assert_eq!(home[0].more.iter().filter(|c| matches!(c.does, Do::Pin(..))).count(), 1);
    cfg.disabled = vec!["AllApps".into()];
    assert!(items(&dir, &cfg, Page::Home, "notepad").iter().all(|i| i.provider != "AllApps"));
}

#[test]
fn each_page_lists_its_own() {
    let dir = folder("pages");
    let cfg = Config::read(&Value::Null);
    let first = |page, q: &str| items(&dir, &cfg, page, q).first().map(|i| i.title.clone()).unwrap_or_default();
    assert_eq!(first(Page::Apps, "code"), "Visual Studio Code");
    assert_eq!(items(&dir, &cfg, Page::Apps, "").len(), 3);
    assert_eq!(first(Page::Calculator, "2^10"), "1024");
    assert_eq!(first(Page::Terminal, "ubu"), "Ubuntu");
    assert_eq!(first(Page::RemoteDesktop, "server"), "server01");
    // Nothing that would add arguments to mstsc.
    assert!(items(&dir, &cfg, Page::RemoteDesktop, "x /admin").is_empty());
    let clips = items(&dir, &cfg, Page::Clipboard, "");
    assert_eq!((&clips[0].primary.does, clips[0].sub.as_str(), &clips[2].art), (&Do::Clip("a".into(), true), "32 characters · 16:34", &Art::Clip("c".into())));
    assert_eq!(items(&dir, &cfg, Page::Clipboard, "two")[0].more[1].does, Do::Paste("first copied text\nwith two lines".into()));
    assert!(clips[1].more.iter().any(|c| c.does == Do::Act(Action::open("https://example.com"))));
    assert_eq!((first(Page::Files, "report"), items(&dir, &cfg, Page::Files, "report")[0].sub.clone()), ("report.txt".into(), r"C:\Users\me\report.txt".to_string()));
    assert_eq!(first(Page::Files, r"C:\Users\me\"), "Open me");
    let power = items(&dir, &cfg, Page::System, "");
    let off = power.iter().find(|i| i.id == "com.microsoft.cmdpal.system.Shut down").unwrap();
    assert!(matches!(&off.primary.does, Do::Act(Action::Confirm(..))));
    for page in [Page::Run, Page::Windows, Page::Web, Page::WindowsSettings, Page::Registry, Page::TimeDate, Page::Services, Page::Files, Page::PowerToys] {
        assert!(!items(&dir, &cfg, page, "").is_empty(), "{page:?}");
    }
}

#[test]
fn the_bands_of_an_extension_are_pinned_from_its_commands() {
    let dir = folder("bands");
    let item = |provider, id: &str, title: &str| {
        let mut item = Item::new(provider, title, "", Art::Glyph('x'), cmd("Open", 'x', ENTER, Do::Extension(1)));
        item.id = id.into();
        item
    };
    let (extra, bands) = ([item("a!b", "a.home", "Alpha")], [item("a!b", "a.band", "Alpha band"), item("c!d", "c.band", "Other")]);
    let mut doc = json!({"EnableDock": true});
    let pins = |doc: &Value| {
        let cfg = Config::read(doc);
        let all = Ctx { sys: &Fake, cfg: &cfg, state: &Value::Null, dir: &dir, root: dir.clone(), extra: &extra, bands: &bands }.items(Page::Home, "", 0);
        assert!(all.iter().all(|i| i.id != "a.band"));
        let home = all.into_iter().find(|i| i.id == "a.home").unwrap();
        home.more.into_iter().filter_map(|c| if let Do::PinDock(_, id, on) = c.does { Some((c.name, id, on)) } else { None }).collect::<Vec<_>>()
    };
    let found = pins(&doc);
    assert_eq!(found.iter().map(|p| (p.1.as_str(), p.2)).collect::<Vec<_>>(), [("a.home", true), ("a.band", true)]);
    assert!(found[1].0.ends_with(": Alpha band"));
    settings::pin_to_dock(&mut doc, settings::Which::All, "a!b", "a.band", true);
    assert_eq!(pins(&doc).iter().map(|p| p.2).collect::<Vec<_>>(), [true, false]);
}

fn open(root: &Path, query: &str) -> Palette {
    let mut view = Palette::new(root.into(), true, Rc::new(Fake));
    view.set_query(query);
    view
}

fn screen() -> Ui {
    let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
    ui.size = (WIDTH, HEIGHT);
    ui.motion = false;
    ui
}

#[test]
fn the_keyboard_walks_pages_and_commands() {
    let root = folder("window");
    let mut view = open(&root, "");
    let mut ui = screen();
    ui.pass(&mut view);
    let key = |ui: &mut Ui, view: &mut Palette, vk: VIRTUAL_KEY, ctrl| {
        ui.key(view, vk.0, Mods { ctrl, ..Default::default() });
    };
    // An alias goes straight into its page.
    for c in "=6*7".encode_utf16() {
        ui.char(&mut view, c);
        ui.pass(&mut view);
    }
    assert_eq!((view.page, view.query.as_str()), (Page::Calculator, "6*7"));
    key(&mut ui, &mut view, VK_RETURN, false);
    assert_eq!(view.done, Some(Do::Act(Action::Copy("42".into()))));
    ui.after.clear();
    // Escape clears first and then goes back.
    key(&mut ui, &mut view, VK_ESCAPE, false);
    assert_eq!((view.page, view.query.as_str()), (Page::Calculator, ""));
    // The sum stays in the history, to be copied, used again or forgotten.
    ui.pass(&mut view);
    assert_eq!((view.items.len(), view.items[0].title.as_str(), view.items[0].sub.as_str()), (1, "42", "6*7"));
    key(&mut ui, &mut view, VK_DELETE, true);
    assert!(view.items.is_empty());
    key(&mut ui, &mut view, VK_ESCAPE, false);
    assert_eq!(view.page, Page::Home);

    // Alt and a number open one of the rows.
    ui.pass(&mut view);
    let second = view.items[1].primary.does.clone();
    assert!(matches!(second, Do::Go(_)));
    ui.key(&mut view, VK_2.0, Mods { alt: true, ..Default::default() });
    assert_eq!(Do::Go(view.page), second);
    view.go(Page::Home);

    // The "more" menu pins a command; the pin is saved and shows first.
    view.set_query("Time and date");
    ui.pass(&mut view);
    key(&mut ui, &mut view, VK_K, true);
    assert!(view.menu.is_some());
    ui.pass(&mut view);
    key(&mut ui, &mut view, VK_DOWN, false);
    key(&mut ui, &mut view, VK_RETURN, false);
    assert!(view.menu.is_none());
    let doc = Store::read(&settings::path(&view.dir)).unwrap();
    assert_eq!(doc["PinnedCommands"][0]["CommandId"], "com.microsoft.cmdpal.timedate");

    // Turning the computer off asks first.
    view.go(Page::System);
    view.set_query("shut");
    ui.pass(&mut view);
    key(&mut ui, &mut view, VK_RETURN, false);
    assert!(view.confirm.is_some());
    view.done = None;
    key(&mut ui, &mut view, VK_ESCAPE, false);
    assert!(view.confirm.is_none() && view.done.is_none());

    // A bookmark is added from its form and listed.
    view.go(Page::AddBookmark);
    ui.pass(&mut view);
    view.form = ("Docs".into(), "https://example.com".into());
    key(&mut ui, &mut view, VK_RETURN, false);
    ui.pass(&mut view);
    let saved = settings::bookmarks(&Store::read(&settings::bookmarks_path(&view.dir)).unwrap());
    assert_eq!((saved[0].name.as_str(), saved[0].target.as_str()), ("Docs", "https://example.com"));
    let history = Store::read(&settings::state_path(&view.dir)).unwrap();
    assert!(history["RecentCommands"]["History"].as_array().is_some_and(|a| !a.is_empty()));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_settings_window_can_be_closed() {
    let root = folder("settings-window");
    let mut view = super::settings_window::SettingsView::new(root.clone(), true);
    let mut ui = Ui::new(Theme::plain(true, crate::settings::Argb::rgb(0x4CC2FF))).unwrap();
    (ui.size, ui.motion) = ((680., 640.), false);
    ui.pass(&mut view);
    assert!(ui.nodes.iter().any(|n| n.id == crate::ui::window::CAP_CLOSE));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_bookmark_can_be_a_program_with_spaces_and_arguments() {
    let dir = folder("bookmarks");
    for (saved, file, args) in [
        (r#""C:\My Apps\an app.exe" --x "a b""#, r"C:\My Apps\an app.exe", r#"--x "a b""#),
        (r"C:\My Apps\an app.exe --x y", r"C:\My Apps\an app.exe", "--x y"),
        (r"C:\My Apps\an app.exe", r"C:\My Apps\an app.exe", ""),
        ("ping -t example.com", "ping", "-t example.com"),
        ("https://example.com/?q=a b", "https://example.com/?q=a b", ""),
    ] {
        Store::write(&settings::bookmarks_path(&dir), &json!({"Data": [{"Id": "1", "Name": "x", "Bookmark": saved}]})).unwrap();
        let item = items(&dir, &Config::default(), Page::Bookmarks, "x").remove(0);
        let Do::Act(Action::Open { file: f, args: a, .. }) = &item.primary.does else { panic!("{saved}") };
        assert_eq!((f.as_str(), a.as_str()), (file, args));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_settings_window_saves_what_is_flipped() {
    let root = folder("settings");
    let mut view = super::settings_window::SettingsView::new(root.clone(), true);
    let mut ui = screen();
    ui.size = (680., 2000.);
    ui.pass(&mut view);
    let toggle = ui.nodes.iter().find(|n| matches!(n.role, Role::Toggle(_))).map(|n| n.id).unwrap();
    ui.click(&mut view, toggle);
    let doc = Store::read(&settings::path(&settings::folder(&root, true))).unwrap();
    assert_eq!(doc["HighlightSearchOnActivate"], false);
    view.tab = 2;
    ui.pass(&mut view);
    let toggle = ui.nodes.iter().find(|n| matches!(n.role, Role::Toggle(_))).map(|n| n.id).unwrap();
    ui.click(&mut view, toggle);
    let doc = Store::read(&settings::path(&settings::folder(&root, true))).unwrap();
    assert_eq!(doc["ProviderSettings"]["AllApps"]["IsEnabled"], false);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_settings_window_saves_what_the_dock_is_like() {
    let root = folder("dock-settings");
    let path = settings::path(&settings::folder(&root, true));
    Store::write(&path, &json!({"EnableDock": true, "DockSettings": {"ColorizationMode": "Image"}})).unwrap();
    let mut view = super::settings_window::SettingsView::new(root.clone(), true);
    view.tab = 1;
    let mut ui = screen();
    ui.size = (680., 5000.);
    ui.pass(&mut view);
    let click = |ui: &mut Ui, view: &mut super::settings_window::SettingsView, name: &str| {
        let id = ui.nodes.iter().find(|n| n.name == name && matches!(n.role, Role::Toggle(_))).unwrap_or_else(|| panic!("{name}")).id;
        ui.click(view, id);
        ui.pass(view);
    };
    click(&mut ui, &mut view, crate::app::tr("Hide the dock automatically", "Ocultar el dock automáticamente"));
    click(&mut ui, &mut view, crate::app::tr("Go back to the last item", "Volver al último elemento"));
    let doc = Store::read(&path).unwrap();
    assert_eq!((&doc["DockSettings"]["AutoHide"], &doc["DockRememberLastFocusedItem"]), (&json!(true), &json!(false)));
    // A number is saved as it is dragged, and the dock is told once it is let go.
    let slider = ui.nodes.iter().find(|n| matches!(n.role, Role::Slider { .. })).unwrap().rect;
    let told = || Store::read(&Store { root: root.clone() }.module_path(super::KEY)).map_or(0, |d| d["toysrust_hotkeys"].as_u64().unwrap_or(0));
    let before = told();
    ui.mouse_down(&mut view, (slider.right() - 12., slider.cy()), false);
    ui.pass(&mut view);
    assert_eq!((Store::read(&path).unwrap()["DockSettings"]["BackgroundImageOpacity"].as_i64().unwrap() > 90, told()), (true, before));
    ui.mouse_up(&mut view, (slider.right() - 12., slider.cy()));
    ui.pass(&mut view);
    assert_eq!(told(), before + 1);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_settings_window_saves_an_extension_option() {
    let root = folder("calc-option");
    let mut view = super::settings_window::SettingsView::new(root.clone(), true);
    view.tab = 2;
    let mut ui = screen();
    ui.size = (680., 4000.);
    ui.pass(&mut view);
    let calc = &super::options::EXTENSIONS[0];
    let name = crate::run::text(PROVIDERS.iter().find(|p| p.id == calc.provider).unwrap().name);
    let id = ui.nodes.iter().find(|n| n.name == name && !matches!(n.role, Role::Toggle(_))).unwrap().id;
    ui.click(&mut view, id);
    ui.pass(&mut view);
    let label = crate::run::text(calc.spec().options.iter().find(|o| o.key == "InputUseEnglishFormat").unwrap().label);
    let id = ui.nodes.iter().find(|n| n.name == label).unwrap().id;
    ui.click(&mut view, id);
    let doc = Store::read(&calc.path(&settings::folder(&root, true))).unwrap();
    assert_eq!(doc["calculator.InputUseEnglishFormat"], "true");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn it_keeps_the_size_and_theme_it_was_given() {
    let root = folder("size");
    let path = settings::path(&settings::folder(&root, true));
    let last = settings::Last { x: 10, y: 20, w: 1500, h: 900, dpi: 144 };
    Store::update(&path, |doc| {
        last.write(doc, (1920, 1040));
        (doc["Theme"], doc["BackdropStyle"], doc["SummonOn"]) = (json!("Light"), json!("MicaAlt"), json!("ToLast"));
    })
    .unwrap();
    let mut view = open(&root, "");
    assert_eq!((view.size, view.cfg.last, view.cfg.theme, view.cfg.backdrop, view.cfg.summon_on), ((1000., 600.), Some(last), 1, 2, 4));
    // While an edge is dragged the contents follow, down to the smallest size.
    let mut ui = screen();
    (ui.sizing, ui.size) = (true, (100., 700.));
    ui.pass(&mut view);
    assert_eq!(view.size, (520., 700.));
    assert!(!ui.th.dark && ui.strips.is_some());
    let _ = std::fs::remove_dir_all(root);
}

/// Moved while the view is held, it would miss the scale of the monitor it goes to.
#[test]
fn it_moves_to_its_monitor_once_the_view_is_free() {
    let root = folder("monitor");
    let mut view = open(&root, "");
    for (summon_on, moves) in [("ToMouse", 1), ("InPlace", 0)] {
        Store::update(&settings::path(&settings::folder(&root, true)), |doc| doc["SummonOn"] = json!(summon_on)).unwrap();
        let mut ui = screen();
        view.notice(&mut ui, Notice::Message(SHOW.into()));
        assert_eq!(ui.after.len(), moves, "{summon_on}");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// `cargo test capture_cmdpal -- --ignored`
#[test]
#[ignore]
fn capture_cmdpal() {
    let root = folder("capture");
    let dir = settings::folder(&root, true);
    Store::write(&settings::bookmarks_path(&dir), &json!({"Data": [{"Id": "1", "Name": "PowerToys docs", "Bookmark": "https://aka.ms/powertoys"}]})).unwrap();
    let shots: [(&str, Page, &str, bool); 8] = [("cmdpal-home", Page::Home, "", false), ("cmdpal-search", Page::Home, "note", false), ("cmdpal-menu", Page::Home, "note", true), ("cmdpal-clipboard", Page::Clipboard, "", false), ("cmdpal-add", Page::AddBookmark, "", false), ("cmdpal-system", Page::System, "", false), ("cmdpal-picture", Page::Clipboard, "ima", false), ("cmdpal-files", Page::Files, "report", false)];
    for (name, page, query, menu) in shots {
        let root = root.clone();
        crate::settings_ui::tests::capture::shot(name, (WIDTH, HEIGHT), true, move || {
            let mut view = open(&root, "");
            if page != Page::Home {
                view.go(page);
            }
            view.set_query(query);
            if menu {
                view.menu = Some(Default::default());
            }
            view.quit_on_close();
            Box::new(view)
        });
    }
    for (name, tab) in [("cmdpal-settings", 0), ("cmdpal-extensions", 2), ("cmdpal-dock", 1)] {
        let root = root.clone();
        let dock = tab == 1;
        if dock {
            Store::update(&settings::path(&settings::folder(&root, true)), |d| (d["EnableDock"], d["DockSettings"]["ColorizationMode"]) = (json!(true), json!("Image"))).unwrap();
        }
        crate::settings_ui::tests::capture::shot(name, (680., if dock { 2400. } else { 640. }), true, move || {
            let mut view = super::settings_window::SettingsView::new(root.clone(), true);
            view.tab = tab;
            if dock {
                view.open_screen();
            }
            Box::new(view)
        });
    }
}

#[test]
fn an_extension_installed_later_is_looked_for() {
    let (requests, asked) = std::sync::mpsc::channel();
    let mut extensions = super::window::Extensions::default();
    extensions.requests = Some(requests);
    extensions.load(&[]);
    extensions.load(&[]);
    extensions.load(&["one".into()]);
    let asked: Vec<_> = asked.try_iter().map(|r| matches!(r, super::ext::Request::Load(_))).collect();
    assert_eq!(asked, [true, false, true], "all again only if what is installed has changed, or which are off");
}

/// The page of an extension that draws with letters.
#[test]
#[ignore = "needs a desktop: opens a window off screen"]
fn capture_extension_page() {
    use super::ext::{Page as Drawn, Reply};
    let root = folder("extension-page");
    for name in ["cmdpal-drawing", "cmdpal-drawing-light"] {
        let root = root.clone();
        crate::settings_ui::tests::capture::shot(name, (WIDTH, HEIGHT), true, move || {
            let mut view = open(&root, "");
            let bars: String = (0..12).map(|n| format!("{}\n", (0..60).map(|x| if (x * 7) % 12 >= n { "█" } else { " " }).collect::<String>())).collect();
            let (send, replies) = std::sync::mpsc::channel();
            send.send(Reply::Page(Drawn { handle: 1, title: "Visualizer".into(), text: vec![("What is playing now.\n".into(), false), (bars, true)], ..Default::default() })).unwrap();
            view.extensions.replies = Some(replies);
            view.notice(&mut screen(), crate::ui::Notice::Signal);
            view.go(Page::Extension(1));
            view.quit_on_close();
            Box::new(view)
        });
    }
}

/// `cargo test --release film_ -- --ignored`: a film for the README.
#[test]
#[ignore = "needs a desktop: opens a window off screen"]
fn film_cmdpal() {
    use crate::settings_ui::tests::capture::{Do, film};
    let root = folder("film");
    let at = root.clone();
    let script = [(1200, Do::Type("note")), (2600, Do::Key(VK_DOWN.0)), (3000, Do::Key(VK_DOWN.0)), (3800, Do::Key(VK_HOME.0))];
    film("cmdpal", (WIDTH, HEIGHT), true, 5200, &script, move || {
        let mut view = open(&at, "");
        view.quit_on_close();
        Box::new(view)
    });
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn files_open_in_peek_and_the_menu_with_the_right_button() {
    let root = folder("peek");
    let find = || items(&root, &Config::read(&Value::Null), Page::Files, "report").remove(0);
    let on = find();
    let peek = on.more.iter().position(|c| c.key == (0x20, true, false)).unwrap();
    assert_eq!((peek, on.more[peek].does.clone()), (1, Do::Own(vec!["--peek".into(), r"C:\Users\me\report.txt".into()])));
    assert!(find().more.len() > 2);

    let mut view = open(&root, "");
    view.go(Page::Files);
    view.set_query("r");
    let mut ui = screen();
    ui.pass(&mut view);
    let last = view.items.len() - 1;
    let row = ui.nodes.iter().filter(|n| matches!(n.role, crate::ui::Role::ListItem(_))).nth(last).unwrap().rect;
    ui.right_click(&mut view, (row.x + 60., row.cy()));
    assert!(view.menu.is_some() && view.selected == last);

    Store::write(&root.join("settings.json"), &json!({"enabled": {"Peek": false}})).unwrap();
    assert_eq!(find().more.len(), on.more.len() - 1);
    std::fs::remove_dir_all(&root).unwrap();
}
