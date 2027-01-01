//! Advanced Paste: the clipboard is converted, replaced and Ctrl+V is pressed. `ai` is the part that asks a model.
pub(crate) mod ai;
pub(crate) mod clip;
mod convert;
pub(crate) mod keep;
mod markup;
mod window;

use super::*;
use crate::{app::{log_err, tr}, ocr, sys::{self, Event}};
use clip::{Clip, Out};
use serde_json::{Value, json};
use std::{path::PathBuf, thread::JoinHandle, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::*, System::DataExchange::{AddClipboardFormatListener, GetClipboardSequenceNumber, RemoveClipboardFormatListener}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}},
    core::*,
};

pub use window::show;

/// What can fail with a message for the user.
type Checked<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Plain,
    Markdown,
    Json,
    ImageToText,
    TxtFile,
    PngFile,
    JpgFile,
    HtmlFile,
}

const ACTIONS: [Action; 8] = [Action::Plain, Action::Markdown, Action::Json, Action::ImageToText, Action::TxtFile, Action::PngFile, Action::JpgFile, Action::HtmlFile];
const FIRST_PROMPT: u8 = 1 + ACTIONS.len() as u8;
const PASTE_AS_FILE: &str = "additional-actions/paste-as-file";

impl Action {
    fn title(self) -> &'static str {
        match self {
            Action::Plain => tr("Paste as plain text", "Pegar como texto sin formato"),
            Action::Markdown => tr("Paste as markdown", "Pegar como Markdown"),
            Action::Json => tr("Paste as JSON", "Pegar como JSON"),
            Action::ImageToText => tr("Image to text", "Imagen a texto"),
            Action::TxtFile => tr("Paste as .txt file", "Pegar como archivo .txt"),
            Action::PngFile => tr("Paste as .png file", "Pegar como archivo .png"),
            Action::JpgFile => tr("Paste as .jpg file", "Pegar como archivo .jpg"),
            Action::HtmlFile => tr("Paste as .html file", "Pegar como archivo .html"),
        }
    }
    fn glyph(self) -> char {
        match self {
            Action::Plain => '\u{E8E9}',
            Action::Markdown => '\u{E8A5}',
            Action::Json => '\u{E943}',
            Action::ImageToText => '\u{E91B}',
            Action::TxtFile => '\u{E8D2}',
            Action::PngFile | Action::JpgFile => '\u{E8B9}',
            Action::HtmlFile => '\u{F6FA}',
        }
    }
    fn supports(self, c: &Clip) -> bool {
        let (text, html, image) = (c.text.is_some(), c.html.is_some(), c.image.is_some());
        match self {
            Action::Plain | Action::Json => text,
            Action::Markdown | Action::TxtFile => text || html,
            Action::ImageToText | Action::PngFile | Action::JpgFile => image,
            Action::HtmlFile => html,
        }
    }
    /// Where the additional ones are in the settings.
    fn path(self) -> Option<&'static str> {
        Some(match self {
            Action::ImageToText => "additional-actions/image-to-text",
            Action::TxtFile => "additional-actions/paste-as-file/paste-as-txt-file",
            Action::PngFile => "additional-actions/paste-as-file/paste-as-png-file",
            Action::JpgFile => "additional-actions/paste-as-file/paste-as-jpg-file",
            Action::HtmlFile => "additional-actions/paste-as-file/paste-as-html-file",
            _ => return None,
        })
    }
}

/// What the AI is asked often, kept with a name. In the settings where PowerToys has its custom actions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Prompt {
    pub id: i64,
    pub name: String,
    pub prompt: String,
    pub keys: Hotkey,
}

pub(crate) const PROMPTS: &str = "custom-actions";

/// Every one saved, as it is in the file.
pub(crate) fn saved_prompts(p: &Props) -> Vec<Value> {
    let v = &p.0["properties"][PROMPTS];
    v.get("value").unwrap_or(v).as_array().cloned().unwrap_or_default()
}

/// Those in use.
pub(crate) fn prompts(p: &Props) -> Vec<Prompt> {
    let read = |v: &Value| {
        let text = |k: &str| v[k].as_str().unwrap_or_default().trim().to_string();
        let keys = Props(&json!({ "properties": { "keys": v["shortcut"] } })).hotkey("keys", Default::default());
        let usable = v["isShown"].as_bool().unwrap_or(true) && !text("name").is_empty() && !text("prompt").is_empty();
        usable.then(|| Some(Prompt { id: v["id"].as_i64()?, name: text("name"), prompt: text("prompt"), keys }))?
    };
    saved_prompts(p).iter().filter_map(read).collect()
}

#[derive(Default)]
struct Options {
    /// The actions that the window offers, with their shortcuts.
    actions: Vec<(Action, Hotkey)>,
    open: Hotkey,
    preview: bool,
    result_preview: bool,
    close_on_blur: bool,
    quality: i32,
    /// Our own clipboard history, which a restart does not empty.
    keep: bool,
    /// "Paste with AI", if it is on and may be used.
    ai: Option<ai::Settings>,
    /// Only with it.
    prompts: Vec<Prompt>,
}

fn options(p: &Props) -> Options {
    let none = Hotkey::default();
    let files = p.bool(&format!("{PASTE_AS_FILE}/isShown"), true);
    let actions = ACTIONS.into_iter().filter_map(|a| {
        let keys = match (a, a.path()) {
            (Action::Plain, _) => p.hotkey("paste-as-plain-hotkey", keys(true, true, false, true, b'V')),
            (Action::Markdown, _) => p.hotkey("paste-as-markdown-hotkey", none),
            (Action::Json, _) => p.hotkey("paste-as-json-hotkey", none),
            (_, Some(path)) => {
                if !p.bool(&format!("{path}/isShown"), false) || (path.starts_with(PASTE_AS_FILE) && !files) {
                    return None;
                }
                p.hotkey(&format!("{path}/shortcut"), none)
            }
            _ => return None,
        };
        Some((a, keys))
    });
    let ai = p.bool("ai_enabled", false).then(|| ai::Settings::read(p)).filter(|s| !ai::server(s).is_ok_and(|s| ai::forbidden(&s).is_some()));
    Options {
        prompts: if ai.is_some() { prompts(p) } else { vec![] },
        actions: actions.collect(),
        open: p.hotkey("advanced-paste-ui-hotkey", keys(true, false, true, false, b'V')),
        preview: p.bool("EnableClipboardPreview", true),
        result_preview: p.bool("ShowCustomPreview", true),
        close_on_blur: p.bool("CloseAfterLosingFocus", false),
        quality: p.int("paste-as-jpg-quality", 90, 1..=100),
        keep: p.bool(keep::KEY, false),
        ai,
    }
}

/// The window and control with the focus. If it changes, the paste is dropped.
fn focus() -> (isize, isize) {
    let w = unsafe { GetForegroundWindow() };
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(w, None), &mut info) };
    (w.0 as isize, info.hwndFocus.0 as isize)
}

/// With the keys of the shortcut still down, Ctrl+V would be another shortcut.
fn released(target: (isize, isize)) -> bool {
    let end = Instant::now() + Duration::from_secs(1);
    while focus() == target && Instant::now() < end {
        if !sys::win_down() && ![VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(sys::is_down) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

/// What has the focus once it stops changing, after a window of ours is hidden. None if it does not settle, or on us.
fn settled(mut read: impl FnMut() -> (isize, isize), ours: impl Fn(isize) -> bool) -> Option<(isize, isize)> {
    let (mut last, mut same) = ((0, 0), 0);
    for _ in 0..100 {
        let now = read();
        same = if now == last { same + 1 } else { 0 };
        last = now;
        if same == 5 && now.0 != 0 && !ours(now.0) {
            return Some(now);
        }
        same = same.min(4);
    }
    None
}

/// Pastes where the user was before a window of ours that has just been hidden. Nothing is pasted if they go
/// elsewhere or the clipboard changes meanwhile. Waits: not for a thread with windows.
pub(crate) fn paste_back() {
    let sequence = unsafe { GetClipboardSequenceNumber() };
    let read = || {
        std::thread::sleep(Duration::from_millis(10));
        focus()
    };
    let ours = |w| crate::win::thread_and_process(HWND(w as _)).1 == std::process::id();
    if settled(read, ours).is_some_and(released) && unsafe { GetClipboardSequenceNumber() } == sequence {
        press_ctrl_v();
    }
}

fn press_ctrl_v() {
    let v = VIRTUAL_KEY(b'V' as u16);
    let up = KEYEVENTF_KEYUP;
    // The last one keeps a Win released in between from opening Start.
    let keys = [(VK_CONTROL, Default::default()), (v, Default::default()), (v, up), (VK_CONTROL, up), (VIRTUAL_KEY(0xFF), up)];
    let inputs = keys.map(|(key, flags)| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, dwExtraInfo: sys::INJECTED_TAG, ..Default::default() } },
    });
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    log_err("paste", if sent as usize == inputs.len() { Ok(()) } else { Err(Error::from_thread()) });
}

/// The text of the picture, in the language of the keyboard.
fn read_image(file: &[u8]) -> Checked<String> {
    ocr::start();
    let run = || -> windows::core::Result<String> {
        let (pixels, (w, h)) = clip::decode(file)?;
        let languages = ocr::languages()?;
        let chosen = ocr::choose(&languages, "", ocr::input_language().ok().as_ref());
        let Some(language) = languages.get(chosen) else { return Ok(String::new()) };
        ocr::read(&ocr::Image { pixels, size: (w as i32, h as i32) }, &language.tag, ocr::Mode::Document)
    };
    match run() {
        Ok(t) if t.trim().is_empty() => Err(tr("No text found in the image", "No se encontró texto en la imagen").into()),
        r => r.map_err(|e| e.to_string()),
    }
}

fn save(extension: &str, data: impl AsRef<[u8]>) -> Checked<Out> {
    let path = clip::new_file(&std::env::temp_dir(), extension).map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    Ok(Out::File(path))
}

/// None if there turns out to be nothing to paste.
fn transform(action: Action, c: &Clip, quality: i32) -> Checked<Option<Out>> {
    let fragment = c.html.as_deref().map(convert::fragment);
    let text = c.text.clone().unwrap_or_default();
    let filled = |s: String| (!s.is_empty()).then_some(s);
    Ok(match action {
        Action::Plain => filled(text).map(Out::Text),
        Action::Markdown => filled(convert::markdown(&fragment.unwrap_or(text))).map(Out::Text),
        Action::Json => filled(text).map(|t| Out::Text(convert::to_json(&t))),
        Action::ImageToText => Some(Out::Text(read_image(c.image.as_deref().unwrap_or_default())?)),
        Action::TxtFile => match filled(c.text.clone().unwrap_or_else(|| convert::html_to_text(&fragment.unwrap_or_default()))) {
            Some(t) => Some(save("txt", t)?),
            None => None,
        },
        Action::HtmlFile => match fragment.and_then(filled) {
            Some(h) => Some(save("html", h)?),
            None => None,
        },
        Action::PngFile | Action::JpgFile => {
            ocr::start();
            let pixels = clip::decode(c.image.as_deref().unwrap_or_default()).map_err(|e| e.to_string())?;
            let (extension, quality) = if action == Action::PngFile { ("png", None) } else { ("jpg", Some(quality)) };
            let path = clip::new_file(&std::env::temp_dir(), extension).map_err(|e| e.to_string())?;
            clip::encode(&pixels, &path, quality).map_err(|e| e.to_string())?;
            Some(Out::File(path))
        }
    })
}

/// What to paste: an action on the clipboard, or the text already shown to the user.
enum What {
    Run(Action),
    Text(String),
}

/// Converts, replaces the clipboard and pastes into `target`. Slow: not for the main thread.
/// Returns the file to delete once it has been read.
fn execute(owner: isize, target: (isize, isize), what: What, quality: i32) -> Option<PathBuf> {
    if !released(target) {
        return None;
    }
    let owner = HWND(owner as _);
    let (out, hidden) = match what {
        What::Text(t) => (Out::Text(t), false),
        What::Run(action) => {
            let c = clip::read(owner).filter(|c| action.supports(c))?;
            // The plain copy of what is already there stays out of the history.
            (transform(action, &c, quality).map_err(|e| log_err("advanced paste", Err::<(), _>(e))).ok()??, action == Action::Plain)
        }
    };
    let sequence = clip::write(owner, &out, hidden)?;
    if released(target) && unsafe { GetClipboardSequenceNumber() } == sequence {
        press_ctrl_v();
    }
    match out {
        Out::File(path) => Some(path),
        Out::Text(_) => None,
    }
}

pub struct AdvancedPaste {
    cx: Cx,
    o: Options,
    /// Waiting and the clipboard would hold up the keyboard hook on the main thread.
    job: Option<JoinHandle<()>>,
    /// Copied texts not yet written in our history, with their time.
    copies: Vec<(String, i64)>,
}

/// Our history is written this long after the last copy.
const T_KEEP: usize = 0;

impl AdvancedPaste {
    pub fn new(cx: Cx) -> Self {
        Self { cx, o: Options::default(), job: None, copies: vec![] }
    }
    fn listen(&self, on: bool) {
        let host = sys::host();
        log_err("follow the clipboard", unsafe { if on { AddClipboardFormatListener(host) } else { RemoveClipboardFormatListener(host) } });
    }
    fn keep_copies(&mut self) {
        sys::kill_timer(self.cx.timer(T_KEEP));
        if self.copies.is_empty() {
            return;
        }
        let (copies, now) = (std::mem::take(&mut self.copies), keep::now());
        keep::change(&keep::path(&self.cx.store.root), |all| copies.into_iter().for_each(|(text, time)| keep::add(all, text, time, now)));
    }
}

impl Drop for AdvancedPaste {
    fn drop(&mut self) {
        if self.o.keep {
            self.listen(false);
            self.keep_copies();
        }
    }
}

impl Module for AdvancedPaste {
    fn configure(&mut self, p: &Props) {
        let was = self.o.keep;
        self.o = options(p);
        if was != self.o.keep {
            self.listen(self.o.keep);
            // Turned off, what was not written yet is not wanted either.
            self.copies.clear();
            sys::kill_timer(self.cx.timer(T_KEEP));
        }
    }
    /// 0 opens the window; then each action, in the order of `ACTIONS`, and each saved prompt.
    fn hotkeys(&self) -> Vec<(u8, Hotkey, bool)> {
        let actions = self.o.actions.iter().map(|&(a, k)| (1 + a as u8, k, false));
        let prompts = self.o.prompts.iter().zip(FIRST_PROMPT..=u8::MAX).map(|(p, n)| (n, p.keys, false));
        [(0, self.o.open, false)].into_iter().chain(actions).chain(prompts).collect()
    }
    fn event(&mut self, ev: &Event) {
        match *ev {
            Event::ClipboardChange if self.o.keep => {
                if let Some(text) = keep::copied(sys::host()) {
                    self.copies.push((text, keep::now()));
                    sys::set_timer(self.cx.timer(T_KEEP), 3000);
                }
            }
            Event::Timer(id) if id == self.cx.timer(T_KEEP) => self.keep_copies(),
            _ => {}
        }
        let Event::Hotkey { id, .. } = *ev else { return };
        if id == 0 {
            crate::settings_ui::open_window(crate::settings_ui::Window::Paste, &self.cx.store.root, self.cx.private, sys::host());
        } else if id >= FIRST_PROMPT {
            let Some(p) = self.o.prompts.get((id - FIRST_PROMPT) as usize) else { return };
            crate::settings_ui::open_prompt(&self.cx.store.root, self.cx.private, sys::host(), p.id);
        } else if self.job.as_ref().is_none_or(JoinHandle::is_finished) {
            let Some(&action) = ACTIONS.get(id as usize - 1) else { return };
            let (owner, target, quality) = (sys::host().0 as isize, focus(), self.o.quality);
            self.job = Some(std::thread::spawn(move || {
                if let Some(path) = execute(owner, target, What::Run(action), quality) {
                    std::thread::spawn(move || clip::remove_later(&path));
                }
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasting_back_waits_for_the_window_to_get_the_focus() {
        // Ours is number 1. Still in front, then nobody, then the user's before its control has the focus.
        let run = |steps: &[(isize, isize)]| {
            let mut n = 0;
            settled(|| { n += 1; steps[(n - 1).min(steps.len() - 1)] }, |w| w == 1)
        };
        assert_eq!(run(&[(1, 1), (1, 1), (1, 1), (1, 1), (1, 1), (1, 1), (1, 1), (0, 0), (7, 0), (7, 0), (7, 9)]), Some((7, 9)));
        assert_eq!((run(&[(1, 1)]), run(&[(0, 0)])), (None, None));
        let mut n = 0;
        assert_eq!(settled(|| { n += 1; (7 + n % 2, 0) }, |_| false), None, "never still");
    }

    #[test]
    fn settings_choose_the_actions_and_their_keys() {
        let o = options(&Props(&json!({})));
        assert_eq!(o.actions.iter().map(|a| a.0).collect::<Vec<_>>(), [Action::Plain, Action::Markdown, Action::Json]);
        assert_eq!((o.open, o.actions[0].1), (keys(true, false, true, false, b'V'), keys(true, true, false, true, b'V')));
        let v = json!({"properties": {"additional-actions": {
            "image-to-text": {"isShown": true, "shortcut": {"win": true, "ctrl": false, "alt": false, "shift": false, "code": 65}},
            "paste-as-file": {"isShown": true, "paste-as-png-file": {"isShown": true}, "paste-as-txt-file": {"isShown": false}}}}});
        let o = options(&Props(&v));
        assert_eq!(o.actions[3..].iter().map(|a| a.0).collect::<Vec<_>>(), [Action::ImageToText, Action::PngFile]);
        assert_eq!(o.actions[3].1.key, 65);
    }

    #[test]
    fn saved_prompts_are_read_as_powertoys_writes_them() {
        let one = |id: i64, name: &str, shown: bool| json!({"id": id, "name": name, "description": "", "prompt": " Do it ", "provider-id": "x", "isShown": shown, "shortcut": {"win": true, "ctrl": false, "alt": true, "shift": false, "code": 80}});
        let mut v = json!({"properties": {"ai_enabled": {"value": true}, "custom-actions": {"value": [one(4, "English", true), one(5, "Hidden", false), one(6, " ", true), {"name": "no id", "prompt": "x"}]}}});
        let o = options(&Props(&v));
        assert_eq!(o.prompts, [Prompt { id: 4, name: "English".into(), prompt: "Do it".into(), keys: keys(true, false, false, true, b'P') }]);
        v["properties"]["ai_enabled"]["value"] = json!(false);
        assert!(options(&Props(&v)).prompts.is_empty(), "nothing is sent while the AI is off");
    }

    #[test]
    fn actions_follow_what_the_clipboard_holds() {
        let image = Clip { image: Some(vec![1]), ..Default::default() };
        let html = Clip { html: Some(b"<b>x</b>".to_vec()), ..Default::default() };
        let supported = |c: &Clip| ACTIONS.into_iter().filter(|a| a.supports(c)).collect::<Vec<_>>();
        assert_eq!(supported(&image), [Action::ImageToText, Action::PngFile, Action::JpgFile]);
        assert_eq!(supported(&html), [Action::Markdown, Action::TxtFile, Action::HtmlFile]);
        assert!(matches!(transform(Action::Markdown, &html, 90), Ok(Some(Out::Text(t))) if t == "**x**"));
        assert!(matches!(transform(Action::Plain, &html, 90), Ok(None)));
    }
}
