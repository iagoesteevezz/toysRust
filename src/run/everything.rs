//! Files found by voidtools' Everything while it is running, through the window messages of its SDK
//! (`everything_ipc.h`, the second version of its query).
use super::search::MOST;
use crate::sys;
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, GetFileAttributesW, INVALID_FILE_ATTRIBUTES},
        System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::INFINITE},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

/// Its window: the usual one and that of the 1.5 alpha.
const WINDOWS: [PCWSTR; 2] = [w!("EVERYTHING_TASKBAR_NOTIFICATION"), w!("EVERYTHING_TASKBAR_NOTIFICATION_(1.5a)")];
const IS_DB_LOADED: usize = 401;
const QUERY2W: usize = 18;
const FULL_PATH: u32 = 4;
const NEWEST_FIRST: u32 = 14;
const DRIVE: u32 = 2;
/// Asked for, as some are left out afterwards.
const ASKED: u32 = MOST as u32 * 10;
/// The number our answer comes with.
const ANSWER: usize = 0x5452;
const WAIT: Duration = Duration::from_millis(1500);

thread_local!(static GOT: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) });

fn send(to: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<usize> {
    let mut out = 0;
    (unsafe { SendMessageTimeoutW(to, message, w, l, SMTO_ABORTIFHUNG, 500, Some(&mut out)) }.0 != 0).then_some(out)
}

/// Everything's window, once it has its index ready.
pub fn find() -> Option<HWND> {
    WINDOWS.into_iter().filter_map(|class| unsafe { FindWindowW(class, None) }.ok()).find(|&w| send(w, WM_USER, WPARAM(IS_DB_LOADED), LPARAM(0)).is_some_and(|r| r != 0))
}

/// `EVERYTHING_IPC_QUERY2` and the text after it.
fn question(reply: HWND, text: &str) -> Vec<u8> {
    let head = [reply.0 as usize as u32, ANSWER as u32, 0, 0, ASKED, FULL_PATH, NEWEST_FIRST];
    head.iter().flat_map(|n| n.to_le_bytes()).chain(sys::wide(text).iter().flat_map(|c| c.to_le_bytes())).collect()
}

/// The paths of an `EVERYTHING_IPC_LIST2`. Whatever does not fit in it is left out.
fn paths(list: &[u8]) -> Vec<String> {
    let number = |at: usize| Some(u32::from_le_bytes(list.get(at..at.checked_add(4)?)?.try_into().ok()?));
    if number(12).is_none_or(|flags| flags != FULL_PATH) {
        return vec![];
    }
    let item = |i: usize| {
        let (flags, at) = (number(20 + i * 8)?, number(24 + i * 8)? as usize);
        let start = at.checked_add(4)?;
        let text = list.get(start..start.checked_add((number(at)? as usize).checked_mul(2)?)?)?;
        let text: Vec<u16> = text.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        (flags & DRIVE == 0).then(|| String::from_utf16_lossy(&text))
    };
    (0..number(4).unwrap_or(0).min(ASKED) as usize).filter_map(item).collect()
}

/// `*` and `?` as in Windows, for the whole path; both in lower case.
fn matches(path: &[char], pattern: &[char]) -> bool {
    let (mut p, mut q, mut star) = (0, 0, None);
    while p < path.len() {
        if pattern.get(q) == Some(&'*') {
            star = Some((q, p));
            q += 1;
        } else if pattern.get(q).is_some_and(|c| *c == '?' || *c == path[p]) {
            (p, q) = (p + 1, q + 1);
        } else if let Some((at, from)) = star {
            // The last star takes one more.
            star = Some((at, from + 1));
            (p, q) = (from + 1, at + 1);
        } else {
            return false;
        }
    }
    pattern[q..].iter().all(|c| *c == '*')
}

fn excluded(path: &str, patterns: &[Vec<char>]) -> bool {
    let path: Vec<char> = path.to_lowercase().chars().collect();
    patterns.iter().any(|p| matches(&path, p))
}

unsafe extern "system" fn proc(w: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_COPYDATA {
        let data = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
        if data.dwData == ANSWER && !data.lpData.is_null() {
            let list = unsafe { std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize) };
            GOT.with(|g| *g.borrow_mut() = Some(list.to_vec()));
        }
        return LRESULT(1);
    }
    unsafe { DefWindowProcW(w, message, wp, lp) }
}

/// Asks that window, waiting for its answer on this thread.
fn ask(everything: HWND, text: &str) -> Option<Vec<String>> {
    unsafe {
        let class = w!("ToysRust.Everything");
        let instance: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        // Once is enough: the next times it fails because it is there.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
        let reply = CreateWindowExW(Default::default(), class, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(instance), None).ok()?;
        // As administrator, an answer from a normal program would not get through.
        let _ = ChangeWindowMessageFilterEx(reply, WM_COPYDATA, MSGFLT_ALLOW, None);
        GOT.with(|g| *g.borrow_mut() = None);
        let mut question = question(reply, text);
        let data = COPYDATASTRUCT { dwData: QUERY2W, cbData: question.len() as u32, lpData: question.as_mut_ptr() as *mut _ };
        let taken = send(everything, WM_COPYDATA, WPARAM(reply.0 as usize), LPARAM(&data as *const _ as isize)).is_some_and(|r| r != 0);
        let until = Instant::now() + WAIT;
        let mut got = None;
        while taken && got.is_none() {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(reply), 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            got = GOT.with(|g| g.borrow_mut().take());
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            if got.is_none() && (left == 0 || left == INFINITE) {
                break;
            }
            if got.is_none() {
                MsgWaitForMultipleObjectsEx(None, left, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
        let _ = DestroyWindow(reply);
        got.map(|list| paths(&list))
    }
}

fn hidden(path: &str) -> bool {
    let attributes = unsafe { GetFileAttributesW(PCWSTR(sys::wide(path).as_ptr())) };
    attributes != INVALID_FILE_ATTRIBUTES && attributes & FILE_ATTRIBUTE_HIDDEN.0 != 0
}

/// (path, name) of what is worth showing, as Windows' index gives it.
fn chosen(found: Vec<String>, patterns: &[String], hidden: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let patterns: Vec<Vec<char>> = patterns.iter().map(|p| p.replace('/', "\\").to_lowercase()).chain([r":\$recycle.bin\".to_string()]).map(|p| format!("*{p}*").chars().collect()).collect();
    found.into_iter().filter(|p| !excluded(p, &patterns) && !hidden(p)).take(MOST as usize).map(|p| (p.clone(), super::plugins::file_name(&p).to_string())).collect()
}

/// None if it is not there or does not answer in time.
pub fn files(text: &str, patterns: &[String]) -> Option<Vec<(String, String)>> {
    let text = text.to_string();
    // On a thread of its own: waiting must not let the messages of the asking one's windows in.
    let found = std::thread::spawn(move || find().and_then(|w| ask(w, &text))).join().ok()??;
    Some(chosen(found, patterns, hidden))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[(u32, &str)]) -> Vec<u8> {
        let n = items.len() as u32;
        let mut head: Vec<u32> = vec![n, n, 0, FULL_PATH, NEWEST_FIRST];
        let mut data: Vec<u8> = vec![];
        for (flags, path) in items {
            head.extend([*flags, 20 + n * 8 + data.len() as u32]);
            data.extend((path.encode_utf16().count() as u32).to_le_bytes());
            data.extend(sys::wide(path).iter().flat_map(|c| c.to_le_bytes()));
        }
        head.iter().flat_map(|v| v.to_le_bytes()).chain(data).collect()
    }

    #[test]
    fn reads_the_list_and_nothing_outside_it() {
        let whole = list(&[(0, r"C:\a\ñandú.txt"), (DRIVE | 1, "D:"), (1, r"D:\b")]);
        assert_eq!(paths(&whole), [r"C:\a\ñandú.txt", r"D:\b"]);
        for n in 0..whole.len() {
            assert!(paths(&whole[..n]).len() <= 2);
        }
        let mut bad = whole.clone();
        bad[4..8].fill(0xFF);
        bad[24..28].fill(0xFF);
        assert_eq!(paths(&bad), [r"D:\b"]);
    }

    #[test]
    fn leaves_out_what_is_excluded_hidden_or_deleted() {
        let found = [r"C:\x\Node_Modules\a.js", r"C:\logs\b.log", r"C:\$Recycle.Bin\S-1\c", r"C:\secret", r"C:\keep\b.txt"].map(String::from).to_vec();
        let got = chosen(found, &["node_modules".into(), "C:/logs/*.log".into()], |p| p.ends_with("secret"));
        assert_eq!(got, [(r"C:\keep\b.txt".to_string(), "b.txt".to_string())]);
    }

    /// A window that answers as Everything does, from another thread.
    #[test]
    fn a_question_gets_its_answer() {
        unsafe extern "system" fn fake(w: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if message != WM_COPYDATA {
                return unsafe { DefWindowProcW(w, message, wp, lp) };
            }
            let data = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
            let asked = unsafe { std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize) };
            assert_eq!((data.dwData, &asked[28..]), (QUERY2W, &[b'h', 0, b'i', 0, 0, 0][..]));
            let mut list = list(&[(0, r"C:\hi.txt")]);
            let answer = COPYDATASTRUCT { dwData: ANSWER, cbData: list.len() as u32, lpData: list.as_mut_ptr() as *mut _ };
            unsafe { SendMessageW(HWND(wp.0 as *mut _), WM_COPYDATA, Some(WPARAM(w.0 as usize)), Some(LPARAM(&answer as *const _ as isize))) };
            LRESULT(1)
        }
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let class = w!("ToysRust.FakeEverything");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(fake), lpszClassName: class, ..Default::default() });
            let w = CreateWindowExW(Default::default(), class, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
            send.send(w.0 as usize).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        });
        let w = HWND(receive.recv().unwrap() as *mut _);
        assert_eq!(ask(w, "hi"), Some(vec![r"C:\hi.txt".to_string()]));
    }

    /// With Everything running: `TOYSRUST_EVERYTHING=(its instance's class) cargo test the_real_one -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_real_one_answers() {
        let class = sys::wide(&std::env::var("TOYSRUST_EVERYTHING").unwrap_or("EVERYTHING_TASKBAR_NOTIFICATION".into()));
        let w = unsafe { FindWindowW(PCWSTR(class.as_ptr()), None) }.unwrap();
        println!("loaded {:?}", send(w, WM_USER, WPARAM(IS_DB_LOADED), LPARAM(0)));
        let began = Instant::now();
        let found = ask(w, "toml").unwrap();
        println!("{} in {:?}: {:?}", found.len(), began.elapsed(), chosen(found.clone(), &[], hidden).iter().take(5).collect::<Vec<_>>());
        assert!(!found.is_empty());
    }
}
