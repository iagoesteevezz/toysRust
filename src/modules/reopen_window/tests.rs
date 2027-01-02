//! With windows of the test's own, made off screen and never activated.
use super::*;
use std::{rc::Rc, sync::mpsc::channel};

fn module() -> ReopenWindow {
    let root = std::env::temp_dir().join("toysrust-reopen-none");
    let mut m = ReopenWindow::empty(Cx { index: 1, store: Rc::new(crate::settings::Store { root }), private: true });
    // The window is the test's own program.
    m.own.clear();
    m
}

fn window(title: &str, ex: WINDOW_EX_STYLE, owner: Option<HWND>) -> HWND {
    let title = sys::wide(title);
    unsafe {
        let w = CreateWindowExW(ex, w!("STATIC"), PCWSTR(title.as_ptr()), WS_OVERLAPPEDWINDOW, -30_000, 50, 600, 400, owner, None, None, None).unwrap();
        let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
        w
    }
}

fn event(m: &mut ReopenWindow, event: u32, w: HWND) {
    m.event(&Event::Win { event, hwnd: w, object: OBJID_WINDOW.0, child: 0 });
}

fn destroy(m: &mut ReopenWindow, w: HWND) {
    unsafe { DestroyWindow(w) }.unwrap();
    event(m, EVENT_OBJECT_DESTROY, w);
}

#[test]
fn only_the_windows_the_user_sees_and_that_are_destroyed_are_remembered() {
    let mut m = module();
    let main = window("Reopen test", Default::default(), None);
    let tool = window("Reopen test tool", WS_EX_TOOLWINDOW, None);
    let owned = window("Reopen test dialog", Default::default(), Some(main));
    for w in [main, tool, owned] {
        m.meet(w, 0);
    }
    assert_eq!(m.open.keys().copied().collect::<Vec<_>>(), [main.0 as isize]);
    // Renamed and moved while open.
    unsafe {
        SetWindowTextW(main, w!("Reopen test renamed")).unwrap();
        SetWindowPos(main, None, -20_000, 80, 700, 500, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
    }
    event(&mut m, EVENT_OBJECT_NAMECHANGE, main);
    // Hidden is not closed, and a report of a window that is still there changes nothing.
    unsafe { let _ = ShowWindow(main, SW_HIDE); }
    event(&mut m, EVENT_OBJECT_HIDE, main);
    event(&mut m, EVENT_OBJECT_DESTROY, main);
    assert!(m.closed.is_empty() && m.open.len() == 1);
    destroy(&mut m, main);
    let c = &m.closed[0];
    assert_eq!((c.title.as_str(), c.place.shown.left, c.place.shown.width(), c.admin), ("Reopen test renamed", -20_000, 700, sys::elevated()));
    assert!(c.exe.eq_ignore_ascii_case(&std::env::current_exe().unwrap().to_string_lossy()));
    assert_eq!(split(&c.line).len(), std::env::args().count(), "its command line");
    for w in [tool, owned] {
        let _ = unsafe { DestroyWindow(w) };
    }
}

#[test]
fn a_splash_is_not_closed_and_a_window_put_away_is() {
    let mut m = module();
    let splash = window("Reopen test splash", Default::default(), None);
    m.meet(splash, sys::now());
    destroy(&mut m, splash);
    let hidden = window("Reopen test hidden", Default::default(), None);
    m.meet(hidden, 0);
    // As programs that stay next to the clock do, and then back from there.
    for (show, left) in [(SW_HIDE, 1), (SW_SHOWNOACTIVATE, 0), (SW_HIDE, 0), (SW_SHOWNOACTIVATE, 0)] {
        let _ = unsafe { ShowWindow(hidden, show) };
        m.sweep();
        m.sweep();
        assert_eq!(m.closed.len(), left, "once, and not one that had just come");
    }
    m.open.get_mut(&(hidden.0 as isize)).unwrap().since = 0;
    let _ = unsafe { ShowWindow(hidden, SW_HIDE) };
    m.sweep();
    destroy(&mut m, hidden);
    assert!(m.closed.len() == 1 && m.open.is_empty(), "not twice when it ends");
    // Closed without a word from Windows.
    let silent = window("Reopen test silent", Default::default(), None);
    m.meet(silent, 0);
    unsafe { DestroyWindow(silent) }.unwrap();
    m.sweep();
    assert_eq!(m.closed[0].title, "Reopen test silent");
}

#[test]
fn a_window_changed_for_another_is_not_closed() {
    let mut m = module();
    let (sign_in, main) = (window("Reopen test sign in", Default::default(), None), window("Reopen test main", Default::default(), None));
    m.meet(sign_in, 0);
    m.meet(main, 0);
    let _ = unsafe { ShowWindow(sign_in, SW_HIDE) };
    m.sweep();
    assert!(m.closed.is_empty());
    let _ = unsafe { ShowWindow(main, SW_HIDE) };
    m.sweep();
    assert_eq!(m.closed.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Reopen test main"]);
    for w in [sign_in, main] {
        let _ = unsafe { DestroyWindow(w) };
    }
}

#[test]
fn of_our_windows_only_some() {
    let w = window("Reopen test ours", Default::default(), None);
    // The tests' program was not started with the flag of a window.
    assert!(look(w, &std::env::current_exe().unwrap().to_string_lossy()).is_none() && look(w, "").is_some());
    let _ = unsafe { DestroyWindow(w) };
    for e in crate::editors::Editor::ALL {
        assert!(history::OURS.contains(&e.flag()));
    }
}

#[test]
fn the_new_window_is_put_back_and_no_other() {
    let mut m = module();
    let other = window("Reopen test other", Default::default(), None);
    m.meet(other, 0);
    let first = window("Reopen test", Default::default(), None);
    m.meet(first, 0);
    destroy(&mut m, first);
    let what = m.closed.remove(0);
    let place = what.place.shown;
    // As after starting it again, but without starting anything.
    m.waiting.push(Waiting { what, known: m.open.keys().copied().collect() });
    event(&mut m, EVENT_OBJECT_SHOW, other);
    assert_eq!(m.waiting.len(), 1, "one that was there is not it");
    let new = window("Reopen test", Default::default(), None);
    unsafe { SetWindowPos(new, None, -25_000, 300, 300, 200, SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    // Off every screen it would be brought to one, which a test must not do: this one stays where it is.
    m.waiting[0].what.place = Place { shown: place, normal: place, maximized: false };
    assert!(is_it(&m.waiting[0].what, &look(new, "").unwrap()));
    assert!(!is_it(&Closed { exe: r"C:\other.exe".into(), ..m.waiting[0].what.clone() }, &look(new, "").unwrap()));
    for w in [other, new] {
        let _ = unsafe { DestroyWindow(w) };
    }
}

#[test]
fn the_list_and_the_options_apply() {
    let mut m = module();
    for n in 0..4 {
        let w = window(&format!("Reopen test {n}"), Default::default(), None);
        m.meet(w, 0);
        destroy(&mut m, w);
    }
    assert_eq!(m.closed.iter().map(|c| c.id).collect::<Vec<_>>(), [4, 3, 2, 1]);
    let exe = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    let settings = |v: serde_json::Value| serde_json::json!({ "properties": v });
    m.configure(&Props(&settings(serde_json::json!({"remember": {"value": 2}, "reopen_action": {"value": 1}}))));
    assert!(m.ask);
    assert_eq!(m.closed.len(), 2);
    m.configure(&Props(&settings(serde_json::json!({"excluded_apps": {"value": exe}}))));
    assert!(m.closed.is_empty(), "those of an excluded program are forgotten");
    assert_eq!(m.hotkeys().iter().map(|h| h.1.key).collect::<Vec<_>>(), [b'Z', b'H']);
}

/// Real hooks can be set and taken away; nothing is pumped, so nothing arrives.
#[test]
fn it_can_be_turned_on_and_off() {
    let cx = Cx { index: 1, store: Rc::new(crate::settings::Store { root: std::env::temp_dir().join("toysrust-reopen-none") }), private: true };
    let m = ReopenWindow::new(cx);
    assert_eq!(m.hooks.len(), 2);
    drop(m);
    assert!(sys::watched().is_empty());
}

const OTHERS: PCWSTR = w!("Reopen test of another process");

fn pump(until: &mut dyn FnMut() -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !until() {
        assert!(std::time::Instant::now() < end, "nothing came");
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&msg) };
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// The other process of the next test: a window off screen that it destroys when it is told to.
#[test]
#[ignore = "run by another test"]
fn a_window_for_another_process() {
    if std::env::var_os("TOYSRUST_REOPEN_OTHER").is_none() {
        return;
    }
    let w = window("Reopen test of another process", Default::default(), None);
    let (told, hear) = channel();
    std::thread::spawn(move || told.send(std::io::stdin().read_line(&mut String::new())));
    pump(&mut || hear.try_recv().is_ok());
    unsafe { DestroyWindow(w) }.unwrap();
}

/// The real hooks, with a window of a process the test starts. The other windows are only looked at.
#[test]
#[ignore = "needs a desktop: sets hooks for a moment"]
fn a_window_of_another_process_is_heard_of() {
    let mut other = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["modules::reopen_window::tests::a_window_for_another_process", "--exact", "--ignored"])
        .env("TOYSRUST_REOPEN_OTHER", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut w = HWND::default();
    pump(&mut || {
        w = unsafe { FindWindowW(w!("STATIC"), OTHERS) }.unwrap_or_default();
        !w.is_invalid() && unsafe { IsWindowVisible(w) }.as_bool()
    });
    let mut m = module();
    m.start();
    assert!(m.open.contains_key(&(w.0 as isize)));
    drop(other.stdin.take());
    pump(&mut || {
        while let Some(ev) = sys::pop() {
            m.event(&ev);
        }
        !m.closed.is_empty() && m.closed.iter().any(|c| c.title == "Reopen test of another process")
    });
    let c = m.closed.iter().find(|c| c.title == "Reopen test of another process").unwrap();
    assert!(split(&c.line).contains(&"--exact".to_string()) && c.place.shown.left == -30_000);
    assert!(other.wait().unwrap().success());
}
