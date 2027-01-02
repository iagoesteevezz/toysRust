use super::{plugins::*, timedate::{Moment, moment}, *};
use serde_json::json;
use std::rc::Rc;

/// A computer made up for the tests: nothing is asked of the real one.
pub struct Fake;

impl Host for Fake {
    fn apps(&self) -> Rc<Vec<App>> {
        let app = |name: &str, path: &str, packaged| App { name: name.into(), path: path.into(), args: if name.contains("Code") { "--new-window".into() } else { String::new() }, aumid: format!("id.{name}"), packaged };
        Rc::new(vec![app("Notepad", r"C:\Windows\notepad.exe", false), app("Calculator", r"C:\Program Files\WindowsApps\calc", true), app("Visual Studio Code", r"C:\Apps\Code.exe", false)])
    }
    fn windows(&self) -> Vec<Win> {
        vec![Win { hwnd: 7, title: "notes.txt - Notepad".into(), path: r"C:\Windows\notepad.exe".into(), pid: 40, ..Default::default() }]
    }
    fn services(&self) -> Vec<Service> {
        vec![Service { name: "Spooler".into(), display: "Print Spooler".into(), running: true, start: 2 }]
    }
    fn registry(&self, root: &str, path: &str) -> Option<(Vec<String>, Vec<(String, String)>)> {
        match (root, path) {
            ("HKCU", "") => Some((vec!["Software".into(), "System".into()], vec![])),
            ("HKCU", "Software") => Some((vec!["Microsoft".into()], vec![("Name".into(), "data".into())])),
            _ => None,
        }
    }
    fn list(&self, dir: &str) -> Option<Vec<(String, bool)>> {
        (dir == "C:\\Users\\me\\").then(|| vec![("b.txt".into(), false), ("Docs".into(), true), ("a.txt".into(), false)])
    }
    fn kind(&self, path: &str) -> Option<bool> {
        match path.trim_end_matches('\\') {
            r"C:\Users\me" | r"C:\Windows" => Some(true),
            r"C:\Windows\notepad.exe" | r"C:\My Apps\an app.exe" => Some(false),
            _ => None,
        }
    }
    fn env(&self) -> Vec<(String, String)> {
        vec![("USERPROFILE".into(), r"C:\Users\me".into()), ("WINDIR".into(), r"C:\Windows".into())]
    }
    fn command(&self, name: &str) -> Option<String> {
        ["regedit", "notepad"].contains(&name).then(|| format!(r"C:\Windows\{name}.exe"))
    }
    fn shell_history(&self) -> Vec<(String, i64)> {
        vec![("ipconfig /all".into(), 2), ("ping localhost".into(), 9)]
    }
    fn decimal(&self) -> char {
        '.'
    }
    fn now(&self) -> Moment {
        moment(1_646_408_119_000, 60)
    }
    fn offset_at(&self, _: i64) -> i32 {
        60
    }
    fn time_text(&self, m: &Moment, _: bool) -> String {
        format!("{:02}:{:02}", m.hour, m.minute)
    }
    fn date_text(&self, m: &Moment, _: bool) -> String {
        format!("{:02}/{:02}/{}", m.day, m.month, m.year)
    }
    fn day_name(&self, d: u32) -> String {
        d.to_string()
    }
    fn month_name(&self, m: u32) -> String {
        m.to_string()
    }
    fn first_day_of_week(&self) -> u32 {
        1
    }
    fn browser(&self) -> Browser {
        Browser { name: "Browser".into(), path: r"C:\b.exe".into() }
    }
    fn uefi(&self) -> bool {
        false
    }
}

fn cfg() -> Config {
    Config::read(&serde_json::Value::Null)
}

fn ask(text: &str) -> Vec<Item> {
    run_query(text, &cfg(), &Fake, &json!({}))
}

fn titles(text: &str) -> Vec<String> {
    ask(text).into_iter().map(|i| i.title).collect()
}

fn index(id: PluginId) -> usize {
    PLUGINS.iter().position(|p| p.id == id).unwrap()
}

#[test]
fn keywords_choose_plugins_and_the_longest_wins() {
    let ids = |t: &str| route(t, &cfg()).into_iter().map(|r| PLUGINS[r.0].id).collect::<Vec<_>>();
    assert_eq!(ids("?? cats"), [PluginId::WebSearch]);
    assert_eq!(ids("!! x"), [PluginId::History]);
    assert_eq!(ids("! x"), [PluginId::Service]);
    assert_eq!(route("> dir", &cfg())[0].1.search, "dir");
    let global = ids("note");
    assert!(global.contains(&PluginId::Program) && !global.contains(&PluginId::Shell) && !global.contains(&PluginId::History));
    assert!(route("  ", &cfg()).is_empty());
    let mut doc = json!({"plugins": [{"Id": PLUGINS[index(PluginId::Program)].guid, "Disabled": true}, {"Name": "Shell", "IsGlobal": true, "ActionKeyword": "run"}]});
    let c = Config::read(&doc);
    assert!(!route("note", &c).iter().any(|r| r.0 == index(PluginId::Program)));
    assert!(route("note", &c).iter().any(|r| r.0 == index(PluginId::Shell)));
    assert_eq!(route("run dir", &c).len(), 1);
    // Completing keeps what was there and adds the rest once.
    complete(&mut doc);
    complete(&mut doc);
    assert_eq!(doc["plugins"].as_array().unwrap().len(), PLUGINS.len());
    assert_eq!(doc["plugins"][1]["ActionKeyword"], "run");
}

#[test]
fn results_are_ranked_by_score_boost_and_use() {
    assert_eq!(titles("note")[..2], ["Notepad", "notes.txt - Notepad"]);
    let chosen = ask("note").remove(1);
    let mut used = json!({});
    for _ in 0..40 {
        record(&mut used, &chosen, &cfg(), "note", "2026-12-27T10:00:00Z");
    }
    assert_eq!(used["Records"][chosen.record_key()]["SelectedCount"], 40);
    assert_eq!(run_query("note", &cfg(), &Fake, &used)[0].title, chosen.title);
    // The history finds it again through its own plugin.
    let history = run_query("!! note", &cfg(), &Fake, &used);
    assert_eq!((history.len(), &history[0].title, &history[0].action), (1, &chosen.title, &chosen.action));
    let boosted = Config::read(&json!({"plugins": [{"Id": PLUGINS[index(PluginId::WindowWalker)].guid, "WeightBoost": 500}]}));
    assert_eq!(run_query("note", &boosted, &Fake, &json!({}))[0].title, "notes.txt - Notepad");
}

#[test]
fn programs_offer_their_actions() {
    let code = &ask(". code")[0];
    assert_eq!(code.title, "Visual Studio Code");
    assert_eq!(code.action, Action::open("shell:AppsFolder\\id.Visual Studio Code"));
    assert_eq!(code.menu.len(), 4);
    assert_eq!(code.menu[0].action, Action::run(r"C:\Apps\Code.exe", "--new-window", Verb::Admin));
    assert_eq!(code.text, ". Visual Studio Code");
    assert_eq!(ask(". calculator")[0].menu.len(), 1);
    // Arguments, after two dashes or written as an option.
    assert_eq!(arguments("visual code -- a -b"), ("visual code", "a -b"));
    assert_eq!(arguments("code --goto x /y"), ("code", "--goto x /y"));
    assert_eq!((arguments("a - b"), arguments("-x"), arguments("ñ -- ")), (("a - b", ""), ("-x", ""), ("ñ", "")));
    let code = &ask(". code -- my file")[0];
    assert_eq!((&code.action, &code.menu[0].action), (&Action::run(r"C:\Apps\Code.exe", "--new-window my file", Verb::Open), &Action::run(r"C:\Apps\Code.exe", "--new-window my file", Verb::Admin)));
    assert_eq!(code.marks, [(14, 4)]);
    assert_eq!(ask(". calculator -- 1")[0].action, Action::Activate { aumid: "id.Calculator".into(), args: "1".into() });
    assert_eq!(ask(". calculator -- 1")[0].menu[0].action, Action::run(r"shell:AppsFolder\id.Calculator", "1", Verb::Admin));
    // A command of the path, only by its name.
    assert_eq!((titles(". regedit"), titles(". regedi").len()), (vec!["regedit.exe".to_string()], 0));
    // Not again when an application is that program.
    assert_eq!(titles(". notepad"), ["Notepad"]);
    assert_eq!(ask(". regedit /s x")[0].action, Action::run(r"C:\Windows\regedit.exe", "/s x", Verb::Open));
}

#[test]
fn weak_matches_leave_with_a_good_one() {
    // "co" is also in Calculator, scattered.
    assert_eq!(programs("co", "", &Fake.apps()).len(), 2);
    assert_eq!(titles(". co"), ["Visual Studio Code"]);
}

#[test]
fn calculator_units_values_and_time() {
    assert_eq!(titles("2+2*3")[0], "8");
    assert_eq!(titles("42")[0], "42");
    assert_eq!(titles("= 42"), ["42"]);
    assert_eq!(titles("%% 1 km in m"), ["1000 Meter"]);
    assert_eq!(titles("# base64 hi"), ["aGk="]);
    assert_eq!(ask("#").len(), values::commands().len());
    assert_eq!(titles(") time")[0], "16:35");
    assert_eq!(titles("date").iter().filter(|t| *t == "04/03/2022").count(), 1);
    assert_eq!(titles(") week of the year::2022-03-04"), ["10"]);
    assert!(titles(") u0").contains(&"0".to_string()));
}

#[test]
fn folders_shell_and_addresses() {
    let found = titles(r"C:\Users\me\");
    // Web Search answers everything, as in PowerToys.
    assert_eq!(found, ["Open me", "Docs", "a.txt", "b.txt", r"C:\Users\me\"]);
    assert_eq!(titles(r"~\a"), ["Open me", "a.txt", r"~\a"]);
    assert_eq!(titles("%win")[0], "%WINDIR%");
    assert_eq!(expand(r"%windir%\x %no%", &Fake.env()), r"C:\Windows\x %no%");

    let shell = ask("> ping");
    assert_eq!(shell.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["ping", "ping localhost"]);
    let Action::Command(c, run) = &shell[1].action else { panic!() };
    assert_eq!((c.as_str(), &**run), ("ping localhost", &Action::Open { file: "ping".into(), args: "localhost".into(), dir: r"C:\Users\me".into(), verb: Verb::Open, hidden: false }));
    let cmd = shell_command("dir", 0, true, Verb::Admin, &[], &|_| false);
    assert_eq!(cmd, Action::Command("dir".into(), Box::new(Action::run("cmd.exe", "/k \"dir\"", Verb::Admin))));

    for (text, address) in [("github.com", Some("https://github.com")), ("localhost:80", Some("https://localhost:80")), ("http://a", Some("http://a")), ("mailto:a@b.c", Some("mailto:a@b.c")), ("ms-settings:", None), ("2.5", None), ("hello", None), ("a b.com", None), ("notes.", None), ("10.0.0.1", Some("https://10.0.0.1"))] {
        assert_eq!(parse_uri(text).map(|u| u.0).as_deref(), address, "{text}");
    }
    assert!(ask("github.com").iter().any(|i| i.action == Action::open("https://github.com")));
    assert_eq!(ask("?? cats")[0].action, Action::run(r"C:\b.exe", "\"? cats\"", Verb::Open));
}

#[test]
fn system_things_are_only_described() {
    let lock = &ask("lock")[0];
    assert_eq!(lock.action, Action::Power(Power::Lock));
    let asks = Config::read(&json!({"plugins": [{"Id": PLUGINS[index(PluginId::System)].guid, "AdditionalOptions": [{"Key": "ConfirmSystemCommands", "Value": true}]}]}));
    assert!(matches!(&run_query("shut down", &asks, &Fake, &json!({}))[0].action, Action::Confirm(_, a) if **a == Action::Power(Power::Shutdown)));
    let walker = &ask("< notes")[0];
    assert_eq!((walker.sub.as_str(), walker.menu.len()), ("Running: notepad.exe", 2));
    assert_eq!((&walker.action, walker.menu[0].action.clone()), (&Action::Switch(7), Action::CloseWindow(7)));
    let spooler = &ask("! spool")[0];
    assert_eq!(spooler.menu.len(), 3);
    assert!(matches!(&spooler.menu[0].action, Action::Open { verb: Verb::Admin, args, .. } if args == "/c net stop \"Spooler\""));
    assert!(titles("$ workplace").contains(&"Access work or school".to_string()));
    assert_eq!(ask("$").len(), include_str!("../../assets/run/windows_settings.tsv").lines().count());
    assert_eq!(titles(": hkcu\\so"), ["Software"]);
    assert_eq!(titles(": hkcu\\Software\\"), ["HKEY_CURRENT_USER\\Software", "Microsoft"]);
    assert_eq!(titles(": hkcu\\Software\\\\na"), ["Name"]);
    assert_eq!(ask(": hk").len(), 5);
}

/// `cargo test reads_this_computer -- --ignored`: the real system is only read.
#[test]
#[ignore]
fn reads_this_computer() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut apps = vec![];
    os::installed(true, |a| apps = a);
    let system = os::System::new(std::env::temp_dir());
    *system.apps.borrow_mut() = Rc::new(apps);
    use plugins::Host;
    assert!(system.apps().iter().any(|a| !a.aumid.is_empty()));
    assert!(!system.windows().is_empty() && system.services().len() > 20);
    assert!(system.registry("HKEY_CURRENT_USER", "Software").is_some_and(|k| !k.0.is_empty()));
    assert!(system.list("C:\\").is_some_and(|l| !l.is_empty()) && system.kind("C:\\Windows") == Some(true));
    let adapters = system.adapters();
    println!("adapters: {} {} up", adapters.len(), adapters.iter().filter(|a| a.up && !a.ipv4.is_empty()).count());
    println!("vscode: {:?}", system.vscode().iter().map(|s| super::vscode::query("", std::slice::from_ref(s), &|p| system.kind(p).is_some()).len()).collect::<Vec<_>>());
    println!("index: {} files, partly {}", system.files("notepad", &[], false).len(), system.partly_indexed());
    println!("terminals: {:?}", system.terminals().iter().map(|t| super::terminal::profiles(&t.settings).len()).collect::<Vec<_>>());
    println!("commands: {:?}", ["regedit", "winver.exe", "control", "nothing-like-it"].map(|n| system.command(n)));
    println!("{} apps without id: {:?}", system.apps().iter().filter(|a| a.aumid.is_empty()).count(), system.apps().iter().filter(|a| a.aumid.is_empty()).map(|a| a.path.rsplit('.').next().unwrap_or("").to_string()).collect::<std::collections::HashSet<_>>());
    println!("{} apps, {} windows, {} services, browser {:?}", system.apps().len(), system.windows().len(), system.services().len(), system.browser().name);
}

#[test]
fn network_folders_are_asked_on_a_thread() {
    use std::path::Path;
    let system = os::System::new(std::env::temp_dir());
    system.far.wake_with(|_| {}, 0);
    // This computer is answered at once.
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(system.kind(here.to_str().unwrap()), Some(true));
    assert!(system.list(here.to_str().unwrap()).is_some_and(|l| l.contains(&("Cargo.toml".into(), false))));
    assert_eq!(system.picture(r"C:\none", |_| None).map(|p| p.is_none()), Some(true));
    // Another one is waited for.
    let far = r"\\127.0.0.1\ToysRust-none\file";
    assert_eq!(system.picture(far, |_| Some(crate::ui::gfx::Image { size: (1, 1), pixels: Rc::new(vec![7]) })).map(|_| ()), None);
    while !system.far.poll() {
        std::thread::yield_now();
    }
    assert_eq!(system.picture(far, |_| None).flatten().map(|i| i.pixels.to_vec()), Some(vec![7]));
}

#[test]
fn the_console_is_the_one_chosen() {
    assert!(matches!(&plugins::console(r"C:\x").action, Action::Console(d) if d == r"C:\x"));
    let chosen = |v: serde_json::Value| CONSOLES[console_of(&v)].2;
    assert_eq!(chosen(serde_json::Value::Null), "cmd.exe");
    assert_eq!(chosen(serde_json::json!({ CONSOLE: "pwsh" })), "pwsh.exe");
    assert_eq!(chosen(serde_json::json!({ CONSOLE: "other" })), "cmd.exe");
}
