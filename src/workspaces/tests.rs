//! Temporary files and made-up desktops only: nothing here launches a program or moves a window.
use super::{arrange::*, data::*};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("toysrust-workspaces-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// As PowerToys writes it, with a field it might add one day.
fn sample() -> Value {
    json!({"workspaces": [{"id": "{11111111-2222-3333-4444-555555555555}", "name": "Work", "creation-time": 1700000000, "is-shortcut-needed": false, "move-existing-windows": true, "future": [1],
        "monitor-configuration": [{"id": "GSM1388", "instance-id": "4&1&0&UID1", "monitor-number": 1, "dpi": 144,
            "monitor-rect-dpi-aware": {"top": 0, "left": 0, "width": 2880, "height": 1800}, "monitor-rect-dpi-unaware": {"top": 0, "left": 0, "width": 1920, "height": 1200}}],
        "applications": [{"id": "{AAAAAAAA-2222-3333-4444-555555555555}", "application": "Notepad", "application-path": "C:\\Windows\\notepad.exe", "title": "a", "package-full-name": "", "app-user-model-id": "", "pwa-app-id": "",
            "command-line-arguments": "x.txt", "is-elevated": false, "can-launch-elevated": true, "minimized": false, "maximized": false, "position": {"X": 10, "Y": 20, "width": 800, "height": 600}, "monitor": 1, "version": "1", "other": true}]}]})
}

#[test]
fn powertoys_files_are_read_and_written_without_losing_anything() {
    let root = temp("data");
    let files = Files::new(&root);
    assert!(files.load().unwrap().is_empty());
    fs::create_dir_all(&files.dir).unwrap();
    fs::write(files.workspaces(), sample().to_string()).unwrap();
    let mut list = files.load().unwrap();
    let w = &mut list[0];
    assert_eq!((w.name.as_str(), w.move_existing, w.last_launched, w.apps[0].position), ("Work", true, None, Rect { x: 10, y: 20, width: 800, height: 600 }));
    assert_eq!(w.monitors[0].unaware.width, 1920);
    assert_eq!(w.to_value(), sample()["workspaces"][0]);
    // A launch while it was being edited is not forgotten.
    files.set_launched("11111111-2222-3333-4444-555555555555", 1800000000).unwrap();
    w.name = "Renamed".into();
    files.save(w).unwrap();
    let again = files.load().unwrap();
    assert_eq!((again.len(), again[0].name.as_str(), again[0].last_launched), (1, "Renamed", Some(1800000000)));
    assert_eq!(again[0].to_value()["future"], json!([1]));
    assert_eq!(again[0].to_value()["applications"][0]["other"], json!(true));
    let mut new = w.clone();
    new.id = "{99999999-2222-3333-4444-555555555555}".into();
    files.save(&new).unwrap();
    files.delete(&w.id).unwrap();
    assert_eq!(files.load().unwrap().iter().map(|w| w.id.clone()).collect::<Vec<_>>(), [new.id.clone()]);
    // What cannot be understood is never written over.
    for bad in ["{\"half", r#"{"workspaces":[{"id":"x"}]}"#] {
        fs::write(files.workspaces(), bad).unwrap();
        assert!(files.load().is_err() && files.save(&new).is_err() && files.delete(&new.id).is_err());
        assert_eq!(fs::read_to_string(files.workspaces()).unwrap(), bad);
    }
    // The draft PowerToys' editor leaves before saving.
    fs::remove_file(files.workspaces()).unwrap();
    files.write_draft(None, &new).unwrap();
    assert_eq!(files.find(&new.id, None).unwrap().unwrap().name, "Renamed");
    assert!(files.find(&new.id, Some("{t}")).unwrap().is_none());
    files.write_draft(Some("{t}"), &new).unwrap();
    assert!(files.find(&new.id, Some("{t}")).unwrap().is_some());
    fs::remove_dir_all(root).unwrap();
}

fn installed(name: &str, path: &str) -> Installed {
    Installed { name: name.into(), path: path.into(), ..Default::default() }
}

#[test]
fn windows_are_given_their_applications_as_powertoys_does() {
    let list = [installed("Code", r"C:\Programs\Code\Code.exe"), installed("Terminal", r"C:\Program Files\WindowsApps\Terminal_1"), installed("Kraken", r"C:\Kraken\kraken.exe"), installed("firefox", r"C:\other\ff.exe")];
    let get = |exe: &str, parent: &str| identify(exe, r"C:\Windows", &list, || parent.into()).map(|a| (a.name, a.path));
    assert_eq!(get(r"c:\programs\code\code.exe", ""), Some(("Code".into(), r"C:\Programs\Code\Code.exe".into())));
    // A folder keeps the executable.
    assert_eq!(get(r"C:\Program Files\WindowsApps\Terminal_1\wt.exe", ""), Some(("Terminal".into(), r"C:\Program Files\WindowsApps\Terminal_1\wt.exe".into())));
    assert_eq!(get(r"C:\Kraken\app-2\kraken.exe", ""), Some(("Kraken".into(), r"C:\Kraken\kraken.exe".into())));
    assert_eq!(get(r"D:\x\Firefox.exe", ""), Some(("firefox".into(), r"D:\x\Firefox.exe".into())));
    assert_eq!(get(r"C:\Windows\explorer.exe", ""), Some(("File Explorer".into(), r"C:\Windows\explorer.exe".into())));
    assert_eq!(get(r"C:\Kraken\bin\tool.exe", r"C:\Kraken\up.exe").unwrap().0, "Kraken");
    assert_eq!(get(r"E:\games\tool.exe", ""), Some(("tool".into(), r"E:\games\tool.exe".into())));
    assert_eq!(get(r"C:\Windows\System32\ApplicationFrameHost.exe", ""), None);
}

fn app(name: &str, position: (i32, i32, i32, i32), monitor: u32) -> App {
    let (x, y, width, height) = position;
    App { id: name.into(), name: name.into(), path: format!(r"C:\{name}.exe"), position: Rect { x, y, width, height }, monitor, ..Default::default() }
}
fn screen(number: u32, dpi: u32, x: i32, primary: bool) -> Screen {
    Screen { number, dpi, work: Rect { x, y: 0, width: 1920, height: 1040 }, primary }
}
fn saved(number: u32, dpi: u32) -> Monitor {
    Monitor { number, dpi, ..Default::default() }
}

#[test]
fn windows_are_placed_by_the_scaling_of_both_times() {
    let a = app("a", (10, 20, 800, 600), 1);
    // Saved and launched at 150 %: unaware coordinates become physical ones.
    let p = placement(&a, &[saved(1, 144)], &[screen(1, 144, 0, true)]).unwrap();
    assert_eq!((p.rect, p.minimized, p.screen), (Rect { x: 15, y: 30, width: 1200, height: 900 }, false, 0));
    // PowerToys takes the scaling of the saved monitor even if it changed.
    let p = placement(&a, &[saved(1, 96)], &[screen(1, 144, 0, true)]).unwrap();
    assert_eq!(p.rect, Rect { x: 11, y: 20, width: 800, height: 600 }.clone_scaled());
    // A missing monitor: minimized on the main one.
    let p = placement(&app("a", (0, 0, 5, 5), 2), &[saved(2, 96)], &[screen(3, 96, 1920, false), screen(1, 96, 0, true)]).unwrap();
    assert_eq!((p.minimized, p.maximized, p.screen, p.rect.width), (true, false, 1, 1920));
    // Maximized with no size takes the work area.
    let mut m = app("a", (0, 0, 0, 0), 1);
    m.maximized = true;
    let p = placement(&m, &[saved(1, 96)], &[screen(1, 192, 0, true)]).unwrap();
    assert_eq!((p.rect.width, p.maximized), (1920, true));
    assert!(placement(&a, &[saved(2, 96)], &[screen(1, 96, 0, true)]).is_none());
}

trait Scaled {
    fn clone_scaled(self) -> Rect;
}
impl Scaled for Rect {
    /// What the line above expects: the edges times 96 / 144, then times 144 / 96.
    fn clone_scaled(self) -> Rect {
        let e = |v: i32| ((v as f32 * (96. / 144.)).round() * 1.5).round() as i32;
        let (x, y) = (e(10), e(20));
        Rect { x, y, width: e(810) - x, height: e(620) - y }
    }
}

fn window(id: isize, name: &str, x: i32) -> Window {
    Window { id, app: installed(name, &format!(r"C:\{name}.exe")), title: name.into(), rect: Rect { x, y: 0, width: 800, height: 600 }, thick: true, monitor: 1, ..Default::default() }
}

/// A desktop where started programs show a window after a while.
#[derive(Default)]
struct Fake {
    windows: Vec<Window>,
    /// (when it shows, window)
    coming: Vec<(u64, Window)>,
    delay: u64,
    time: u64,
    cancel_at: Option<u64>,
    started: Vec<(u64, String)>,
    placed: Vec<(isize, String)>,
    states: Vec<State>,
    /// Where it goes, and with it what is started.
    here: u32,
    visited: Vec<u32>,
}

impl System for Fake {
    fn desktop(&mut self) -> u32 {
        self.here
    }
    fn go_to(&mut self, desktop: u32) -> bool {
        if desktop != self.here {
            self.here = desktop;
            self.visited.push(desktop);
        }
        true
    }
    fn windows(&mut self) -> Vec<Window> {
        let time = self.time;
        let (ready, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.coming).into_iter().partition(|c| c.0 <= time);
        self.coming = later;
        self.windows.extend(ready.into_iter().map(|c| c.1));
        self.windows.clone()
    }
    fn screens(&mut self) -> Vec<Screen> {
        vec![screen(1, 96, 0, true)]
    }
    fn place(&mut self, window: isize, app: &App, _: Placement) -> bool {
        self.placed.push((window, app.id.clone()));
        true
    }
    fn start(&mut self, app: &App) -> Launch {
        self.started.push((self.time, app.id.clone()));
        if app.name == "broken" {
            return Launch::Failed("no".into());
        }
        let id = 100 + self.started.len() as isize;
        self.coming.push((self.time + self.delay, window(id, &app.name, 0)));
        Launch::Started
    }
    fn now(&mut self) -> u64 {
        self.time
    }
    fn wait(&mut self, ms: u64) {
        self.time += ms;
    }
    fn canceled(&mut self) -> bool {
        self.cancel_at.is_some_and(|t| self.time >= t)
    }
    fn report(&mut self, states: &[State]) {
        self.states = states.to_vec();
    }
}

fn workspace(apps: Vec<App>, move_existing: bool) -> Workspace {
    Workspace { apps, monitors: vec![saved(1, 96)], move_existing, ..Default::default() }
}

#[test]
fn open_windows_are_moved_to_the_nearest_place_and_the_rest_started() {
    let mut fake = Fake { windows: vec![window(1, "a", 900), window(2, "a", 0), window(3, "c", 0)], delay: 500, ..Default::default() };
    let mut left = app("a", (0, 0, 800, 600), 1);
    left.id = "left".into();
    let mut right = app("a", (900, 0, 800, 600), 1);
    right.id = "right".into();
    let w = workspace(vec![left, right, app("b", (0, 0, 10, 10), 1), app("broken", (0, 0, 10, 10), 1)], true);
    let states = launch(&w, &mut fake);
    assert_eq!(states, [State::Moved, State::Moved, State::Moved, State::Failed]);
    // Two windows were there; each went to the place it was nearest to.
    assert_eq!(fake.placed[..2], [(2, "left".to_string()), (1, "right".to_string())]);
    assert_eq!(fake.started.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["b", "broken"]);
    assert_eq!(fake.placed[2], (101, "b".to_string()));
    assert_eq!(fake.states, states);
}

#[test]
fn each_virtual_desktop_is_shown_in_its_turn() {
    // Slow to open: the next desktop waits for it.
    let mut fake = Fake { delay: 5000, here: 2, ..Default::default() };
    let on = |name: &str, desktop| App { desktop, ..app(name, (0, 0, 8, 8), 1) };
    let w = workspace(vec![on("c", 3), on("a", 1), on("any", 0), on("b", 3)], true);
    let sent = App::parse(&w.apps[0].to_value()).unwrap();
    assert_eq!((sent.desktop, App::parse(&App { desktop: 0, ..sent }.to_value()).unwrap().desktop), (3, 0));
    let states = launch(&w, &mut fake);
    // "any" is given what the desktop in use always had: three seconds.
    assert_eq!(states, [State::Moved, State::Moved, State::Launched, State::Moved]);
    assert_eq!(fake.started.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["any", "a", "c", "b"]);
    assert_eq!(fake.visited, [1, 3, 2], "and back");
    let mut fake = Fake { delay: 100, here: 1, ..Default::default() };
    launch(&workspace(vec![on("a", 0)], true), &mut fake);
    assert!(fake.visited.is_empty());
}

#[test]
fn instances_of_one_program_start_one_after_another() {
    let mut fake = Fake { delay: 600, ..Default::default() };
    let mut second = app("a", (900, 0, 800, 600), 1);
    second.id = "second".into();
    let states = launch(&workspace(vec![app("a", (0, 0, 800, 600), 1), second], false), &mut fake);
    assert_eq!(states, [State::Moved, State::Moved]);
    // The second waits for the first one's window and then a second more.
    assert!(fake.started[1].0 >= 1600, "{:?}", fake.started);
    assert_eq!(fake.placed.len(), 2);
}

#[test]
fn a_launch_ends_without_windows_and_can_be_canceled() {
    // The window never comes.
    let mut fake = Fake { delay: 1_000_000, ..Default::default() };
    assert_eq!(launch(&workspace(vec![app("a", (0, 0, 8, 8), 1)], false), &mut fake), [State::Launched]);
    assert!((3000..4000).contains(&fake.time), "{}", fake.time);
    let mut fake = Fake { delay: 1_000_000, cancel_at: Some(500), ..Default::default() };
    let mut second = app("a", (0, 0, 8, 8), 1);
    second.id = "second".into();
    assert_eq!(launch(&workspace(vec![app("a", (0, 0, 8, 8), 1), second], false), &mut fake), [State::Launched, State::Canceled]);
    assert_eq!(fake.started.len(), 1);
    // Without moving existing windows, one that was open is taken only at the end.
    let mut fake = Fake { windows: vec![window(1, "a", 0)], delay: 1_000_000, ..Default::default() };
    assert_eq!(launch(&workspace(vec![app("a", (0, 0, 8, 8), 1)], false), &mut fake), [State::Moved]);
}

#[test]
fn each_kind_of_application_is_started_its_way() {
    let all = |_: &str| true;
    let mut a = app("a", (0, 0, 1, 1), 1);
    a.args = "-n".into();
    assert_eq!(attempts(&a, &[], all), [(a.path.clone(), "-n".to_string())]);
    assert!(attempts(&a, &[], |_| false).is_empty());
    a.package_full_name = "p_1".into();
    a.aumid = "p!App".into();
    let got = attempts(&a, &["ms-settings".into()], |_| false);
    assert_eq!(got, [("ms-settings:-n".to_string(), String::new()), ("shell:AppsFolder\\p!App".to_string(), "-n".to_string())]);
    let mut pwa = app("e", (0, 0, 1, 1), 1);
    (pwa.path, pwa.pwa_app_id, pwa.version) = (r"C:\Edge\msedge.exe".into(), "abc".into(), "1".into());
    assert_eq!(attempts(&pwa, &[], all), [(r"C:\Edge\msedge_proxy.exe".to_string(), "--profile-directory=Default --app-id=abc ".to_string())]);
    pwa.aumid = "site".into();
    assert_eq!(attempts(&pwa, &[], all)[0].0, "shell:AppsFolder\\site");
    let mut game = app("g", (0, 0, 1, 1), 1);
    game.aumid = "steam://rungameid/1".into();
    assert_eq!(attempts(&game, &[], |_| false), [("steam://rungameid/1".to_string(), String::new())]);
    let mut updated = workspace(vec![app("a", (0, 0, 1, 1), 1)], false);
    updated.apps[0].package_full_name = "p_1".into();
    let list = [Installed { name: "a".into(), path: r"C:\p_2".into(), package_full_name: "p_2".into(), ..Default::default() }];
    assert!(update_packages(&mut updated, &list));
    assert_eq!(updated.apps[0].path, r"C:\p_2\a.exe");
    assert!(!update_packages(&mut updated, &list));
}

#[test]
fn captures_keep_what_the_user_wrote() {
    let mut minimized = window(2, "b", -32000);
    minimized.minimized = true;
    let mut popup = window(3, "c", 0);
    popup.popup = true;
    let mut fixed = window(4, "d", 0);
    fixed.thick = false;
    let mut game = fixed.clone();
    game.app.protocol = "steam://rungameid/2".into();
    let monitors = [Monitor { number: 1, unaware: Rect { x: 0, y: 0, width: 1920, height: 1080 }, ..Default::default() }];
    let n = std::cell::Cell::new(0);
    let guid = || {
        n.set(n.get() + 1);
        format!("id{}", n.get())
    };
    let apps = capture(&[window(1, "a", 5), minimized, popup, fixed, game], &monitors, guid);
    assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["a", "b", "d"]);
    assert_eq!((apps[1].position.width, apps[0].version.as_str(), apps[0].id.as_str()), (1920, "1", "id1"));
    let mut draft = workspace(apps.clone(), true);
    (draft.id, draft.name) = ("w".into(), "Mine".into());
    draft.apps[0].args = "--x".into();
    draft.apps[0].elevated = true;
    draft.apps[1].position.x = 77;
    let mut again = workspace(capture(&[window(1, "a", 9), window(9, "e", 0), window(2, "b", 3)], &monitors, guid), false);
    recaptured(&mut again, &draft, &["id2".into()]);
    assert_eq!((again.name.as_str(), again.id.as_str(), again.move_existing, again.apps.len()), ("Mine", "w", true, 3));
    assert_eq!((again.apps[0].args.as_str(), again.apps[0].elevated, again.apps[0].position.x, again.apps[0].id.as_str()), ("--x", true, 9, "id1"));
    assert_eq!((again.apps[2].id.as_str(), again.apps[2].position.x), ("id2", 77));
}

#[test]
fn names_order_and_times() {
    assert_eq!(default_name("Workspace", ["Workspace 2", "Workspace 10", "Workspace x", "Other 30"].into_iter()), "Workspace 11");
    let w = |name: &str, created, last_launched, app: &str| Workspace { name: name.into(), created, last_launched, apps: vec![self::app(app, (0, 0, 0, 0), 1)], ..Default::default() };
    let list = [w("b", 1, Some(9), "Code"), w("A", 3, None, "Word"), w("c", 2, Some(20), "Paint")];
    assert_eq!(sorted(&list, 0, ""), [2, 0, 1]);
    assert_eq!(sorted(&list, 1, ""), [1, 2, 0]);
    assert_eq!(sorted(&list, 2, ""), [1, 0, 2]);
    assert_eq!(sorted(&list, 2, "cod"), [0]);
    let now = 100_000_000;
    let at = |ago_by: i64| ago(Some(now - ago_by), now);
    assert_eq!([at(5), at(70), at(600), at(3000), at(7200), at(90_000), at(200_000)], [Ago::Recently, Ago::Minute, Ago::Minutes(10), Ago::Hour, Ago::Hours(2), Ago::Yesterday, Ago::Days(2)]);
    assert_eq!([at(40 * 86400), at(100 * 86400), at(400 * 86400), ago(None, now), ago(Some(0), now)], [Ago::Month, Ago::Months(3), Ago::Year, Ago::Never, Ago::Never]);
}

#[cfg(windows)]
mod windows_side {
    use super::*;
    use crate::workspaces::arrange::State;
    use crate::{app::tr, ui::{theme::Theme, *}, workspaces::{desktop, editor::*, launcher, shortcut}};
    use std::sync::{Arc, atomic::AtomicBool, mpsc};

    #[test]
    fn the_way_to_a_virtual_desktop() {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        assert_eq!([desktop::step(2, 3, 2), desktop::step(2, 3, 1), desktop::step(2, 3, 3), desktop::step(2, 3, 4)], [None, Some(VK_LEFT), Some(VK_RIGHT), Some(VK_D)]);
    }

    #[test]
    fn device_and_browser_identities() {
        assert_eq!(desktop::split_device_id(r"\\?\DISPLAY#GSM1388#4&125707d6&0&UID8388688#{e6f07b5f}"), ("GSM1388".into(), "4&125707d6&0&UID8388688".into()));
        assert_eq!(desktop::split_device_id(r"\\.\DISPLAY1"), (r"\\.\DISPLAY1".into(), String::new()));
        let id = "abcdefghijklmnopabcdefghijklmnop";
        // Chrome keeps the ends of the parts that do not fit in 64 characters.
        let full = format!("_crx_{id}");
        let short = format!("{}{}", &full[..15], &full[full.len() - 16..]);
        assert!(desktop::chrome_part_matches(&full, &short, 2) && desktop::chrome_part_matches(&full, &full, 2) && !desktop::chrome_part_matches(&full, "_crx_x", 2));
        let local = temp("chrome");
        let app = local.join(format!(r"Google\Chrome\User Data\Default\Web Applications\_crx_{id}"));
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("Mail.ico"), "").unwrap();
        assert_eq!(desktop::chrome_site(&local, &format!("Chrome.{short}")), Some((id.into(), Some("Mail".into()))));
        assert_eq!(desktop::chrome_site(&local, "Chrome.Default"), None);
        fs::remove_dir_all(local).unwrap();
    }

    #[test]
    fn the_launcher_takes_what_powertoys_passes() {
        let args = |a: &[&str]| launcher::parse_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let id = "{11111111-2222-3333-4444-555555555555}";
        assert_eq!(args(&[id, "1"]), Some((id.into(), None)));
        assert_eq!(args(&["0", &id[1..37]]), Some((id[1..37].into(), None)));
        assert_eq!(args(&[id, "2", &format!("--editor-draft={id}")]), Some((id.into(), Some(id.into()))));
        assert_eq!(args(&[id, "2", r"--editor-draft=..\x"]), Some((id.into(), None)));
        assert_eq!(args(&["1"]), None);
    }

    #[test]
    fn a_window_keeps_the_id_it_was_given() {
        use windows::{Win32::UI::WindowsAndMessaging::*, core::w};
        let w = unsafe { CreateWindowExW(Default::default(), w!("STATIC"), None, WS_OVERLAPPED, 0, 0, 1, 1, None, None, None, None) }.unwrap();
        assert_eq!(desktop::stamp(w), "");
        desktop::set_stamp(w, "{AAAAAAAA-2222-3333-4444-555555555555}");
        assert_eq!(desktop::stamp(w), "{AAAAAAAA-2222-3333-4444-555555555555}");
        let _ = unsafe { DestroyWindow(w) };
    }

    #[test]
    fn shortcuts_are_made_and_removed_only_if_they_are_the_workspace_s() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let dir = temp("shortcut");
        let mut w = Workspace { id: "{11111111-2222-3333-4444-555555555555}".into(), name: "My: work".into(), ..Default::default() };
        let exe = std::env::current_exe().unwrap();
        shortcut::create(&dir, &w, &exe, Some(&dir)).unwrap();
        assert!(dir.join("My_ work.lnk").is_file() && shortcut::exists(&dir, &w));
        shortcut::create(&dir, &w, &exe, None).unwrap();
        let other = Workspace { id: "{22222222-2222-3333-4444-555555555555}".into(), ..w.clone() };
        assert!(shortcut::create(&dir, &other, &exe, None).is_err());
        shortcut::remove(&dir, &w.name, &other.id).unwrap();
        assert!(shortcut::exists(&dir, &w));
        shortcut::remove(&dir, &w.name, &w.id).unwrap();
        assert!(!shortcut::exists(&dir, &w));
        w.name = "x".into();
        fs::write(dir.join("x.lnk"), "not a link").unwrap();
        assert!(shortcut::create(&dir, &w, &exe, None).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    fn start(view: &mut impl View, size: (f32, f32)) -> Ui {
        let mut ui = Ui::new(Theme::plain(true, crate::settings::Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion, ui.now, ui.clipboard) = (size, false, 1000., Clipboard::Local(String::new()));
        ui.pass(view);
        ui
    }
    fn node(ui: &Ui, name: &str) -> Id {
        let found = ui.nodes.iter().rev().find(|n| n.name == name);
        found.unwrap_or_else(|| panic!("{name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id
    }
    fn click(ui: &mut Ui, view: &mut impl View, name: &str) {
        let id = node(ui, name);
        ui.click(view, id);
        ui.pass(view);
    }
    fn write(ui: &mut Ui, view: &mut impl View, name: &str, text: &str) {
        let id = ui.nodes.iter().find(|n| n.name == name && matches!(n.role, Role::Edit(_))).expect(name).id;
        ui.focus_to(view, id, false);
        ui.set_value(view, Ev::SetText(id, text.into()));
        ui.pass(view);
    }
    fn fits(ui: &Ui, what: &str) {
        let cut: Vec<_> = ui.cut.iter().filter(|t| !t.contains('\\')).collect();
        assert!(cut.is_empty(), "{what}: {cut:?}");
    }

    fn fake_capture(every: bool) -> (Vec<Window>, Vec<Monitor>) {
        let monitor = Monitor { number: 1, dpi: 96, unaware: Rect { x: 0, y: 0, width: 1920, height: 1080 }, aware: Rect { x: 0, y: 0, width: 1920, height: 1080 }, ..Default::default() };
        let mut small = window(2, "Paint", 100);
        small.minimized = true;
        (vec![Window { desktop: if every { 2 } else { 0 }, ..window(1, "Editor", 0) }, small], vec![monitor])
    }

    #[test]
    fn the_editor_captures_edits_and_deletes() {
        // Shortcuts are made through COM, which the application has started by then.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let root = temp("editor");
        let host = Host { capture: fake_capture, desktops: || 3, spawn: |_| None };
        let mut view = Editor::new(&root, true, host, 0);
        let mut ui = start(&mut view, (860., 700.));
        fits(&ui, "empty list");
        click(&mut ui, &mut view, tr("Create Workspace", "Crear espacio de trabajo"));
        fits(&ui, "capture");
        ui.size = (420., 200.);
        ui.pass(&mut view);
        fits(&ui, "small capture");
        click(&mut ui, &mut view, tr("Windows of every virtual desktop", "Ventanas de todos los escritorios virtuales"));
        ui.size = (860., 700.);
        ui.pass(&mut view);
        click(&mut ui, &mut view, tr("Capture", "Capturar"));
        for _ in 0..500 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            ui.pass(&mut view);
            if matches!(view.page, Page::Edit(_)) {
                break;
            }
        }
        ui.pass(&mut view);
        fits(&ui, "new workspace");
        write(&mut ui, &mut view, tr("Workspace name", "Nombre del espacio de trabajo"), "Morning");
        click(&mut ui, &mut view, &format!("{} Editor", tr("Options", "Opciones")));
        fits(&ui, "options");
        write(&mut ui, &mut view, tr("CLI arguments", "Argumentos"), r"C:\a.txt");
        write(&mut ui, &mut view, tr("Left", "Izquierda"), "50");
        // Leaving the box applies the number.
        write(&mut ui, &mut view, tr("Workspace name", "Nombre del espacio de trabajo"), "Morning");
        click(&mut ui, &mut view, &format!("Paint: {}", tr("Remove", "Quitar")));
        click(&mut ui, &mut view, tr("Create desktop shortcut", "Crear acceso directo en el escritorio"));
        click(&mut ui, &mut view, tr("Save", "Guardar"));
        assert!(matches!(view.page, Page::List), "{}", ui.nodes.len());
        let saved = Files::new(&root).load().unwrap();
        assert_eq!((saved[0].name.as_str(), saved[0].apps.len(), saved[0].apps[0].args.as_str(), saved[0].apps[0].position.x, saved[0].shortcut), ("Morning", 1, r"C:\a.txt", 50, true));
        assert_eq!(saved[0].apps[0].desktop, 2);
        // The private instance keeps its shortcuts in its own folder.
        assert!(root.join("Desktop").join("Morning.lnk").is_file());
        fits(&ui, "list");
        ui.size = (420., 500.);
        ui.pass(&mut view);
        fits(&ui, "narrow list");
        click(&mut ui, &mut view, "Morning");
        fits(&ui, "narrow edit");
        click(&mut ui, &mut view, tr("Back", "Atrás"));
        ui.size = (860., 700.);
        ui.pass(&mut view);
        click(&mut ui, &mut view, "Morning");
        click(&mut ui, &mut view, tr("Delete workspace", "Eliminar el espacio de trabajo"));
        fits(&ui, "confirm");
        click(&mut ui, &mut view, tr("Delete", "Eliminar"));
        assert!(Files::new(&root).load().unwrap().is_empty());
        assert!(!root.join("Desktop").join("Morning.lnk").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_progress_window_shows_states_and_asks() {
        let w = workspace(vec![app("a", (0, 0, 1, 1), 1), app("b", (0, 0, 1, 1), 1)], false);
        let (send, receive) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut view = launcher::Progress::new(&w, receive, cancel.clone());
        let mut ui = start(&mut view, (360., 440.));
        fits(&ui, "progress");
        send.send(launcher::Message::States(vec![State::Moved, State::Failed])).unwrap();
        let (yes, answer) = mpsc::channel();
        send.send(launcher::Message::Approve(r"C:\x.exe".into(), yes)).unwrap();
        ui.pass(&mut view);
        ui.pass(&mut view);
        fits(&ui, "question");
        click(&mut ui, &mut view, tr("Run", "Ejecutar"));
        assert_eq!(answer.try_recv(), Ok(true));
        click(&mut ui, &mut view, tr("Cancel launch", "Cancelar el inicio"));
        assert!(cancel.load(std::sync::atomic::Ordering::Relaxed));
    }

    /// Reads the real desktop, touching nothing: `cargo test real_desktop -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn reads_the_real_desktop() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let _ = unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        for d in desktop::displays() {
            println!("{:?} {:?}", d.saved, d.screen);
        }
        let d = desktop::Desktop::new();
        println!("{} installed", d.list.len());
        for w in d.windows(true) {
            println!("{} | {} | {} | {:?} min={} thick={} popup={}", w.app.name, w.app.path, w.app.aumid, w.rect, w.minimized, w.thick, w.popup);
            println!("  desktop {} of {:?}", w.desktop, desktop::desktops());
            assert!(desktop::icon(&w.app.path, &w.app.aumid, 32).is_some(), "no icon");
        }
    }
}

#[cfg(windows)]
#[test]
#[ignore = "needs a desktop: opens windows off screen"]
fn capture_pictures() {
    use super::editor::*;
    use crate::settings_ui::tests::capture::shot;
    let root = temp("pictures");
    let files = Files::new(&root);
    let exe = |name: &str, path: &str, x| App { path: path.into(), id: name.into(), ..app(name, (x, 40, 900, 700), 1) };
    let mut w = Workspace { id: "{11111111-2222-3333-4444-555555555555}".into(), name: "Morning".into(), created: 1, apps: vec![exe("Notepad", r"C:\Windows\notepad.exe", 0), exe("File Explorer", r"C:\Windows\explorer.exe", 960)], ..Default::default() };
    w.monitors = vec![Monitor { number: 1, dpi: 96, aware: Rect { x: 0, y: 0, width: 1920, height: 1080 }, unaware: Rect { x: 0, y: 0, width: 1920, height: 1080 }, ..Default::default() }];
    files.save(&w).unwrap();
    let host = || Host { capture: |_| Default::default(), desktops: || 2, spawn: |_| None };
    let r = root.clone();
    shot("workspaces", (1100., 760.), false, move || Box::new(Editor::new(&r, true, host(), 0)));
    let r = root.clone();
    shot("workspaces-edit", (1100., 760.), false, move || {
        let mut view = Editor::new(&r, true, host(), 0);
        view.edit("{11111111-2222-3333-4444-555555555555}");
        Box::new(view)
    });
    let r = root.clone();
    shot("workspaces-options", (1100., 760.), false, move || {
        let mut view = Editor::new(&r, true, host(), 0);
        view.edit("{11111111-2222-3333-4444-555555555555}");
        if let Page::Edit(d) = &mut view.page {
            (d.w.apps[0].desktop, d.open) = (2, Some(0));
        }
        Box::new(view)
    });
    let r = root.clone();
    shot("workspaces-capture", (420., 200.), false, move || {
        let mut view = Editor::new(&r, true, host(), 0);
        view.page = Page::Capture(None);
        Box::new(view)
    });
    let w2 = w.clone();
    shot("workspaces-launch", (360., 440.), false, move || Box::new(super::launcher::Progress::new(&w2, std::sync::mpsc::channel().1, Default::default())));
    std::fs::remove_dir_all(root).unwrap();
}
