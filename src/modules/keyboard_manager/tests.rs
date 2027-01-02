//! `tests/data/keyboard_manager.txt` has PowerToys' own engine tests, converted by `oracle/keyboard/tests.pl`, and
//! `keyboard_random.txt` what PowerToys' engine does with random keys, recorded by `oracle/keyboard/build.sh`.
use super::{config, engine::*, keys::*, launch::{self, Launch}};
use serde_json::json;
use std::{cell::{Cell, RefCell}, rc::{Rc, Weak}, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
enum Count {
    All,
    Suppressed,
    Keys(u32, u32),
    /// Pressed as if Alt were not held.
    ModifierDown,
    /// A dummy key while this one is pressed.
    DummyWith(u32),
}
#[derive(Clone, Copy, PartialEq)]
enum Fail {
    None,
    Down,
    All,
    Key(u32),
}

/// A keyboard that calls the engine as Windows calls the hook, like PowerToys' MockedInput.
struct Mock {
    engine: Weak<Engine<Mock>>,
    /// The part of the engine under test, or "" for all of it.
    handler: RefCell<String>,
    /// Behaves like Windows where PowerToys' mock does not: either side counts for the common code, which
    /// arrives as the left key, and characters have a code of their own.
    exact: bool,
    state: RefCell<[bool; 512]>,
    count: Cell<Count>,
    counted: Cell<usize>,
    fail: Cell<Fail>,
    foreground: RefCell<String>,
    launched: Cell<usize>,
    now: Cell<u64>,
    /// What programs receive, with the characters.
    seen: RefCell<Vec<Key>>,
}

impl Input for Mock {
    fn down(&self, vk: u32) -> bool {
        self.state.borrow()[vk as usize]
    }
    fn send(&self, keys: &[Key]) -> bool {
        let fails = |k: &Key| match self.fail.get() {
            Fail::None => false,
            Fail::Down => !k.up,
            Fail::All => true,
            Fail::Key(vk) => k.vk as u32 == vk,
        };
        if keys.iter().any(|k| k.tag != 0 && fails(k)) {
            return false;
        }
        keys.iter().for_each(|k| self.deliver(*k));
        true
    }
    fn foreground(&self) -> String {
        self.foreground.borrow().clone()
    }
    fn launch(&self, _: &Arc<Launch>) {
        self.launched.update(|n| n + 1);
    }
    fn now(&self) -> u64 {
        self.now.get()
    }
}

impl Mock {
    fn deliver(&self, k: Key) {
        let mut vk = k.vk as u32;
        if self.exact {
            vk = if k.unicode != 0 { 0xE7 } else { modifier(vk).map_or(vk, |(i, side)| if side == Side::Both { MODS[i][1] } else { vk }) };
        }
        let counts = match self.count.get() {
            Count::All => true,
            Count::Suppressed => k.tag == SUPPRESS_TAG,
            Count::Keys(a, b) => vk == a || vk == b,
            Count::ModifierDown => !k.up && !self.down(0x12) && modifier(vk).is_some_and(|(_, side)| side != Side::Both),
            Count::DummyWith(other) => vk == 0xFF && self.down(other),
        };
        self.counted.update(|n| n + counts as usize);
        let e = self.engine.upgrade().unwrap();
        let mut p = Press { code: vk, down: !k.up, tag: k.tag };
        if self.exact {
            p.code = with_origin(vk, k.extended);
        }
        let swallowed = match self.handler.borrow().as_str() {
            "alone" => e.alone(p),
            "single" => e.single(&mut p),
            "text" => e.text(p),
            "app" => e.app(p),
            "all" => k.tag == SUPPRESS_TAG || e.alone(p) || e.single(&mut p) || e.app(p) || e.text(p) || e.global(p),
            "global" => k.tag == SUPPRESS_TAG || e.global(p),
            _ => e.key(p),
        };
        if swallowed {
            return;
        }
        self.seen.borrow_mut().push(k);
        let s = &mut self.state.borrow_mut();
        s[vk as usize] = !k.up;
        if let Some((i, side)) = modifier(vk) {
            let [both, left, right] = MODS[i].map(|k| k as usize);
            if side != Side::Both {
                s[both] = !k.up || self.exact && (s[left] || s[right]);
            } else if k.up {
                (s[left], s[right]) = (false, false);
            }
        }
    }
    fn held(&self) -> Vec<u32> {
        (0..512).filter(|&k| self.down(k)).collect()
    }
}

fn engine(exact: bool, handler: &str) -> Rc<Engine<Mock>> {
    Rc::new_cyclic(|engine| {
        Engine::new(Mock {
            engine: engine.clone(),
            handler: RefCell::new(handler.into()),
            exact,
            state: RefCell::new([false; 512]),
            count: Cell::new(Count::All),
            counted: Cell::new(0),
            fail: Cell::new(Fail::None),
            foreground: Default::default(),
            launched: Cell::new(0),
            now: Cell::new(0),
            seen: Default::default(),
        })
    })
}
/// "11 41 41^": presses Ctrl, presses A and releases it.
fn press(e: &Engine<Mock>, keys: &str) {
    for k in keys.split(' ') {
        let code = u32::from_str_radix(k.trim_end_matches('^'), 16).unwrap();
        e.input.deliver(Key { extended: Key::new(code, false, 0).extended, ..Key::new(code, k.ends_with('^'), 0) });
    }
}
fn codes(s: &str) -> Shortcut {
    Shortcut::new(&s.split('+').map(|k| u32::from_str_radix(k, 16).unwrap()).collect::<Vec<_>>())
}
fn target(s: &str) -> Target {
    if let Some(text) = s.strip_prefix('\'') {
        return Target::Text(text.into());
    }
    if s.contains('+') { Target::Shortcut(codes(s)) } else { Target::Key(u32::from_str_radix(s, 16).unwrap()) }
}

/// `handler` replaces the one of each test. Returns the lines that fail.
fn run(data: &str, handler: Option<&str>) -> Vec<String> {
    let mut failed = vec![];
    let mut e = engine(false, "");
    let mut name = "";
    for line in data.lines() {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        let args: Vec<&str> = rest.split(' ').collect();
        let hex = |s: &str| u32::from_str_radix(s, 16).unwrap();
        let mut check = |ok: bool| {
            if !ok {
                failed.push(format!("{name}: {line}"));
            }
        };
        if let Some(expected) = rest.strip_prefix('>') {
            e.input.seen.borrow_mut().clear();
            press(&e, what);
            let seen: String = e.input.seen.borrow().iter().map(|k| format!(" {:X}{}", k.vk, if k.up { "^" } else { "" })).collect();
            check(seen == expected);
            continue;
        }
        let remap = |from: &str, to: &str, flag: Option<&&str>| Remap::new(codes(from), target(to), flag.is_some());
        let config = |f: &dyn Fn(&mut Config)| {
            let mut s = e.state.borrow_mut();
            f(&mut s.config);
            s.config.sort();
        };
        match what {
            "test" => {
                name = args[1];
                e = engine(false, handler.unwrap_or(args[0]));
            }
            "single" => config(&|c| drop(c.keys.insert(hex(args[0]), target(args[1])))),
            "alone" => config(&|c| drop(c.alone.insert(hex(args[0]), target(args[1])))),
            "text" => config(&|c| drop(c.texts.insert(hex(args[0]), args[1].into()))),
            "global" => config(&|c| c.global.push(remap(args[0], args[1], args.get(2)))),
            "app" => config(&|c| c.apps.entry(args[0].into()).or_default().push(remap(args[1], args[2], args.get(3)))),
            "foreground" => *e.input.foreground.borrow_mut() = args[0].into(),
            "hold" => e.input.state.borrow_mut()[hex(args[0]) as usize] = true,
            "keys" => press(&e, rest),
            "click" => e.click(),
            "fail" => e.input.fail.set(match args[0] { "all" => Fail::All, "down" => Fail::Down, "key" => Fail::Key(hex(args[1])), _ => Fail::None }),
            "count" => {
                e.input.counted.set(0);
                e.input.count.set(match args[0] {
                    "suppress" => Count::Suppressed,
                    "key" => Count::Keys(hex(args[1]), args.get(2).map_or(0, |k| hex(k))),
                    "modifierdown" => Count::ModifierDown,
                    "dummywith" => Count::DummyWith(hex(args[1])),
                    "all" => Count::All,
                    _ => panic!("{line}"),
                })
            }
            "down" => check(args.iter().all(|k| e.input.down(hex(k)))),
            "up" => check(args.iter().all(|k| !e.input.down(hex(k)))),
            "counted" => check(e.input.counted.get().to_string() == args[0]),
            "invoked" => check(e.state.borrow().config.global.iter().any(|r| r.from == codes(args[0]) && r.invoked.to_string() == args[1])),
            "action" => check(e.state.borrow().config.global.iter().any(|r| r.from == codes(args[0]) && r.action_down.to_string() == args[1])),
            "active" => check(e.state.borrow().app.as_deref().unwrap_or("none") == args[0]),
            _ => panic!("{line}"),
        }
    }
    failed
}

#[test]
fn ported_engine_tests() {
    let data = include_str!("../../../tests/data/keyboard_manager.txt");
    assert_eq!(data.lines().filter(|l| l.starts_with("test ")).count(), 111);
    assert_eq!(run(data, None), [""; 0]);
    // Also with everything else working at the same time.
    assert_eq!(run(data, Some("")), [""; 0]);
}
#[test]
fn does_the_same_as_powertoys_with_random_keys() {
    assert_eq!(run(include_str!("../../../tests/data/keyboard_random.txt"), None), [""; 0]);
}

#[test]
fn reads_the_editor_file() {
    let entry = |from: &str, to: &str| json!({"originalKeys": from, "newRemapKeys": to});
    let file = json!({
        "remapKeys": {"inProcess": [entry("65", "66"), entry("65", "67"), entry("20", "17;67"), entry("x", "66"), {"originalKeys": "164", "newRemapKeys": "91", "condition": "alone"}]},
        "remapKeysToText": {"inProcess": [{"originalKeys": "112", "unicodeText": "hi"}]},
        "remapShortcuts": {
            "global": [entry("17;65", "18;66"), entry("17;160;65", "66")],
            "appSpecific": [{"originalKeys": "17;65", "newRemapKeys": "66", "targetApp": "Notepad.exe", "exactMatch": true}, entry("17;66", "66")],
        },
        "remapShortcutsToText": {"global": [{"originalKeys": "91;66", "unicodeText": "bye"}]},
    });
    let c = config::parse(&file, &mut Default::default());
    // The first entry for a key counts; broken ones and app shortcuts without an app are skipped.
    assert!(matches!(c.keys[&65], Target::Key(66)) && matches!(c.keys[&20], Target::Shortcut(_)) && c.keys.len() == 2);
    assert!(matches!(c.alone[&164], Target::Key(91)));
    assert_eq!(&*c.texts[&112], "hi");
    assert_eq!(c.global.iter().map(|r| r.from.size()).collect::<Vec<_>>(), [3, 2, 2]);
    assert!(c.global.iter().any(|r| matches!(&r.to, Target::Text(t) if &**t == "bye")));
    assert!(c.apps["notepad.exe"][0].exact && c.apps.len() == 1);
    assert!(config::parse(&serde_json::Value::Null, &mut Default::default()).is_empty());
}

#[test]
fn a_shortcut_starts_its_program_once_and_again_after_a_lost_release() {
    let e = engine(true, "");
    let file = json!({"remapShortcuts": {"global": [{"originalKeys": "162;65", "operationType": 1, "runProgramFilePath": "a.exe"}]}});
    e.set_config(config::parse(&file, &mut Default::default()));
    press(&e, "A2 41 41 41");
    assert_eq!(e.input.launched.get(), 1);
    // The PC was locked with it: nobody saw the keys go up.
    e.input.state.replace([false; 512]);
    e.input.now.set(10_000);
    press(&e, "A2 41 41 41^ A2^");
    assert_eq!(e.input.launched.get(), 2);
}

#[test]
fn leaves_nothing_pressed() {
    let e = engine(true, "");
    let mut c = config::parse(&json!({"remapShortcuts": {"global": [{"originalKeys": "162;65", "newRemapKeys": "164;66"}]}}), &mut Default::default());
    c.keys.insert(0x43, Target::Key(0xA0));
    e.set_config(c);
    press(&e, "A2 41 43");
    assert!(!e.input.held().is_empty());
    e.release();
    // Only what the user still holds, and was never hidden.
    assert!(e.input.held().iter().all(|&k| k == 0x11 || k == 0xA2), "{:X?}", e.input.held());
}

struct FakeShell {
    yes: bool,
    asked: Cell<usize>,
    started: RefCell<Vec<launch::Via>>,
}
impl launch::Shell for FakeShell {
    fn start(&self, via: launch::Via, _: &launch::Command) -> windows::core::Result<u32> {
        self.started.borrow_mut().push(via);
        Ok(0)
    }
    fn confirm(&self, _: &launch::Command) -> bool {
        self.asked.update(|n| n + 1);
        self.yes
    }
    fn hide(&self, _: u32) {}
}

#[test]
fn asks_once_before_running_as_administrator() {
    let exe = std::env::current_exe().unwrap().to_string_lossy().into_owned();
    let file = json!({"remapShortcuts": {"global": [{"originalKeys": "17;65", "operationType": 1, "runProgramFilePath": exe, "runProgramElevationLevel": 1, "runProgramAlreadyRunningAction": 1}]}});
    let mut approvals = Default::default();
    let program = |approvals: &mut config::Approvals, file| match &config::parse(file, approvals).global[0].to {
        Target::Launch(l) => match &**l {
            Launch::Program(p) => p.clone(),
            _ => unreachable!(),
        },
        _ => unreachable!(),
    };
    let p = program(&mut approvals, &file);
    let shell = |yes| FakeShell { yes, asked: Cell::new(0), started: Default::default() };
    let no = shell(false);
    launch::run(&p, &no).unwrap();
    assert!(no.asked.get() == 1 && no.started.borrow().is_empty());
    let yes = shell(true);
    launch::run(&p, &yes).unwrap();
    // Reading the same entry again keeps the permission.
    launch::run(&program(&mut approvals, &file), &yes).unwrap();
    assert!(yes.asked.get() == 1 && *yes.started.borrow() == [launch::Via::Administrator; 2]);
    // Removing it takes it away.
    config::parse(&serde_json::Value::Null, &mut approvals);
    launch::run(&p, &yes).unwrap();
    assert_eq!(yes.started.borrow().len(), 2);
}

#[test]
fn reports_programs_that_cannot_start() {
    let p = launch::Program { path: "no-such-program.exe".into(), running: 1, ..Default::default() };
    let shell = FakeShell { yes: true, asked: Cell::new(0), started: Default::default() };
    assert!(launch::run(&p, &shell).is_err() && shell.started.borrow().is_empty());
    assert_eq!(launch::resolve("%SystemRoot%\\a.exe").unwrap(), std::path::Path::new(&std::env::var("SystemRoot").unwrap()).join("a.exe"));
}

#[test]
fn the_keys_a_shortcut_will_see() {
    let root = std::env::temp_dir().join(format!("toysrust-remapped-{}", std::process::id()));
    let write = |path: &str, v| crate::settings::Store::write(&root.join(path), &v).unwrap();
    write("settings.json", json!({"enabled": {"Keyboard Manager": true}}));
    write("Keyboard Manager/settings.json", json!({"properties": {"activeConfiguration": {"value": "mine"}}}));
    let key = |from: &str, to: &str| json!({"originalKeys": from, "newRemapKeys": to});
    write("Keyboard Manager/mine.json", json!({"remapKeys": {"inProcess": [key("164", "162"), key("20", "162;160;65"), key("65", "256")]}}));
    let mut all: Vec<_> = super::remapped_keys(&root).into_iter().collect();
    all.sort();
    assert_eq!(all, [(20, vec![162, 160, 65]), (164, vec![162])]);
    write("settings.json", json!({"enabled": {"Keyboard Manager": false}}));
    assert!(super::remapped_keys(&root).is_empty());
    std::fs::remove_dir_all(root).unwrap();
}
