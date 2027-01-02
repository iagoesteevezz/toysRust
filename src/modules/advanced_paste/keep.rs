//! The clipboard history of our own, which a restart does not empty: only texts, in a file that only this
//! Windows user can read (DPAPI). Off until the user turns it on.
use super::clip;
use crate::{app::log_err, cmdpal::pages::Clip as Copied, sys};
use serde_json::{Value, json};
use std::{collections::HashSet, path::{Path, PathBuf}, sync::mpsc::{RecvTimeoutError, Sender, channel}, thread::JoinHandle, time::Duration};
use windows::{
    Win32::{Foundation::*, Security::Cryptography::*, System::DataExchange::*},
    core::*,
};

pub const KEY: &str = "keep-history";
const MOST: usize = 200;
const DAY_MS: i64 = 86_400_000;
const DAYS: i64 = 30;
/// A whole book copied by mistake is not written again at each copy.
const LONGEST: usize = 1 << 20;
/// The ids of our entries in the joined list, followed by the time of the copy.
const PREFIX: &str = "kept:";

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub text: String,
    /// Milliseconds since 1970.
    pub time: i64,
}

pub fn path(root: &Path) -> PathBuf {
    root.join("AdvancedPaste").join("clipboard-history.bin")
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn prune(all: &mut Vec<Entry>, now: i64) {
    all.retain(|e| now - e.time < DAYS * DAY_MS);
    all.truncate(MOST);
}

/// Newest first: copying again what is there already takes it to the top.
pub fn add(all: &mut Vec<Entry>, text: String, time: i64, now: i64) {
    if text.trim().is_empty() || text.len() > LONGEST {
        return;
    }
    all.retain(|e| e.text != text);
    let at = all.iter().position(|e| e.time <= time).unwrap_or(all.len());
    all.insert(at, Entry { text, time });
    prune(all, now);
}

/// Whether the program that copied asks for it to stay out of histories, as password managers do.
pub fn private(hidden: bool, allowed: Option<&[u8]>) -> bool {
    hidden || allowed.is_some_and(|b| b.get(..4) == Some(&[0; 4]))
}

/// The text just copied, unless it is private.
pub fn copied() -> Option<String> {
    let format = |name: PCWSTR| unsafe { RegisterClipboardFormatW(name) };
    let there = |name| unsafe { IsClipboardFormatAvailable(format(name)) }.is_ok();
    // The plain copy of Advanced Paste carries the first: what it replaces was kept already.
    let hidden = there(w!("ExcludeClipboardContentFromMonitorProcessing")) || there(w!("Clipboard Viewer Ignore"));
    if !sys::open_clipboard(HWND::default()) {
        return None;
    }
    let allowed = clip::bytes(format(w!("CanIncludeInClipboardHistory")));
    let text = (!private(hidden, allowed.as_deref())).then(clip::text).flatten();
    let _ = unsafe { CloseClipboard() };
    text
}

fn crypt(data: &[u8], seal: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if seal {
            CryptProtectData(&input, w!("ToysRust"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        Ok(bytes)
    }
}

fn parse(v: &Value) -> Option<Vec<Entry>> {
    v.as_array()?.iter().map(|e| Some(Entry { text: e["text"].as_str()?.to_string(), time: e["time"].as_i64()? })).collect()
}

/// Empty if there is no file, or if it cannot be read: a damaged file is left to be written over.
pub fn load(path: &Path, now: i64) -> Vec<Entry> {
    let Ok(sealed) = std::fs::read(path) else { return vec![] };
    let read = crypt(&sealed, false).ok().and_then(|b| serde_json::from_slice(&b).ok()).and_then(|v| parse(&v));
    if read.is_none() {
        log_err("read the kept clipboard history", Err::<(), _>("it cannot be read"));
    }
    let mut all = read.unwrap_or_default();
    prune(&mut all, now);
    all
}

/// No entries, no file.
pub fn save(path: &Path, all: &[Entry]) -> std::io::Result<()> {
    if all.is_empty() {
        return forget(path);
    }
    let v: Vec<Value> = all.iter().map(|e| json!({"text": e.text, "time": e.time})).collect();
    let sealed = crypt(&serde_json::to_vec(&v)?, true).map_err(std::io::Error::other)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toysrust-tmp");
    std::fs::write(&tmp, sealed)?;
    std::fs::rename(tmp, path)
}

pub fn forget(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Changes the file as it is now: the resident process and the windows each write it.
pub fn change(path: &Path, f: impl FnOnce(&mut Vec<Entry>)) {
    // A file held by another program is not an empty one: writing now would lose what it has.
    if let Err(e) = std::fs::File::open(path) && e.kind() != std::io::ErrorKind::NotFound {
        return log_err("read the kept clipboard history", Err::<(), _>(e));
    }
    let now = now();
    let mut all = load(path, now);
    let before = all.clone();
    f(&mut all);
    if all != before {
        log_err("save the kept clipboard history", save(path, &all));
    }
}

enum Job {
    Copied(i64),
    Write,
    Discard,
}

/// Reads what is copied and writes the file. In its own thread, as the program that copied may take long to hand
/// over its data, and that would hold up the keyboard hook on the main thread.
pub struct Keeper {
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl Keeper {
    pub fn start(path: PathBuf, read: impl Fn() -> Option<String> + Send + 'static) -> Self {
        let (jobs, next) = channel();
        let thread = std::thread::spawn(move || {
            let mut copies: Vec<(String, i64)> = vec![];
            loop {
                // Written a little after the last copy.
                let job = if copies.is_empty() { next.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { next.recv_timeout(Duration::from_secs(3)) };
                match job {
                    Ok(Job::Copied(time)) => {
                        copies.extend(read().map(|text| (text, time)));
                        continue;
                    }
                    Ok(Job::Discard) => return,
                    Ok(Job::Write) | Err(_) if !copies.is_empty() => {
                        let (copies, now) = (std::mem::take(&mut copies), now());
                        change(&path, |all| copies.into_iter().for_each(|(text, time)| add(all, text, time, now)));
                    }
                    _ => {}
                }
                if matches!(job, Err(RecvTimeoutError::Disconnected)) {
                    return;
                }
            }
        });
        Self { jobs: Some(jobs), thread: Some(thread) }
    }
    fn send(&self, job: Job) {
        let _ = self.jobs.as_ref().map(|j| j.send(job));
    }
    pub fn copied(&self) {
        self.send(Job::Copied(now()));
    }
    /// Without waiting for more copies.
    pub fn write(&self) {
        self.send(Job::Write);
    }
    /// Ends without writing what is pending.
    pub fn discard(mut self) {
        self.send(Job::Discard);
        self.thread = None;
    }
}

impl Drop for Keeper {
    /// What is pending gets written.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Windows' history and ours, newest first. A text in both is shown once, as Windows' entry.
pub fn join(mut windows: Vec<Copied>, kept: &[Entry]) -> Vec<Copied> {
    let known: HashSet<String> = windows.iter().map(|c| c.text.clone()).collect();
    windows.extend(kept.iter().filter(|e| !known.contains(&e.text)).map(|e| Copied { id: format!("{PREFIX}{}", e.time), text: e.text.clone(), time: e.time }));
    windows.sort_by_key(|c| std::cmp::Reverse(c.time));
    windows
}

/// The time of one of our entries, from its id in the joined list.
// shortcut: two copies in the same millisecond share an id, and the first is the one used; fine for hand copies.
pub fn time_of(id: &str) -> Option<i64> {
    id.strip_prefix(PREFIX)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 100 * DAY_MS;

    #[test]
    fn newest_first_without_repeats_within_the_limits() {
        let mut all = vec![];
        for n in 0..250 {
            add(&mut all, format!("text {n}"), NOW - 250 + n, NOW);
        }
        assert_eq!((all.len(), all[0].text.as_str(), all[199].text.as_str()), (200, "text 249", "text 50"));
        add(&mut all, "text 100".into(), NOW, NOW);
        assert_eq!((all.len(), all[0].text.as_str()), (200, "text 100"), "copied again, it goes to the top once");
        add(&mut all, "old".into(), NOW - 31 * DAY_MS, NOW);
        add(&mut all, " \n".into(), NOW, NOW);
        add(&mut all, "x".repeat(LONGEST + 1), NOW, NOW);
        assert!(all.iter().all(|e| e.text != "old" && !e.text.trim().is_empty() && e.text.len() <= LONGEST));
    }

    #[test]
    fn private_copies_are_not_kept() {
        assert!(!private(false, None));
        assert!(private(true, None), "ExcludeClipboardContentFromMonitorProcessing");
        assert!(private(false, Some(&[0, 0, 0, 0])), "CanIncludeInClipboardHistory = 0");
        assert!(!private(false, Some(&[1, 0, 0, 0])));
    }

    #[test]
    fn the_file_is_encrypted_and_a_damaged_one_starts_empty() {
        let dir = std::env::temp_dir().join(format!("toysrust-keep-{}", std::process::id()));
        let file = path(&dir);
        let all = vec![Entry { text: "secret ñ".into(), time: now() }];
        save(&file, &all).unwrap();
        let raw = std::fs::read(&file).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"secret"), "not readable as it is");
        assert_eq!(load(&file, now()), all);
        change(&file, |all| all.clear());
        assert!(!file.exists(), "nothing kept, no file");
        std::fs::write(&file, b"not encrypted").unwrap();
        assert_eq!(load(&file, now()), []);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pending_copies_are_written_on_closing_but_not_when_turned_off() {
        let dir = std::env::temp_dir().join(format!("toysrust-keeper-{}", std::process::id()));
        let file = path(&dir);
        let start = |text: &'static str| Keeper::start(file.clone(), move || Some(text.into()));
        let texts = || load(&file, now()).into_iter().map(|e| e.text).collect::<Vec<_>>();
        let k = start("one");
        k.copied();
        drop(k);
        assert_eq!(texts(), ["one"]);
        let mut k = start("two");
        k.copied();
        let thread = k.thread.take().unwrap();
        k.discard();
        thread.join().unwrap();
        assert_eq!(texts(), ["one"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn joined_with_windows_without_repeating() {
        let win = |id: &str, text: &str, time| Copied { id: id.into(), text: text.into(), time };
        let kept = [Entry { text: "both".into(), time: 5 }, Entry { text: "ours".into(), time: 3 }];
        let all = join(vec![win("a", "both", 4), win("b", "", 6)], &kept);
        assert_eq!(all.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["b", "a", "kept:3"]);
        assert_eq!((time_of("kept:3"), time_of("a")), (Some(3), None));
    }
}
