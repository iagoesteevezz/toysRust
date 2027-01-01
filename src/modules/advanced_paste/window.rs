//! The window: what the clipboard holds and the actions, numbered for Ctrl+1 to Ctrl+9.
use super::{*, clip::Pixels};
use crate::{cmdpal::{os, pages::Clip as Copied}, settings::Store, ui::{Id, Notice, Ui, View, gfx::*, hotkey::describe, id_of, theme::{Mode, Theme}, widgets::{BoxOpts, Kind, ROW, Typed}, window}};
use std::{cell::{Cell, RefCell}, collections::HashMap, path::{Path, PathBuf}, rc::Rc, sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{Receiver, channel}}};
use windows::Win32::{System::Threading::{CreateEventW, SetEvent}, UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook}};

const WIDTH: f32 = 360.;
const HEAD: f32 = 48.;
const PREVIEW: f32 = 80.;
const ITEM: f32 = 36.;
/// The box for the AI, over the actions.
const BOX: f32 = ROW + 8.;
const THUMB: u32 = 128;
/// An entry of the history.
const COPIED: f32 = 52.;

enum Stage {
    Choose,
    /// Reading the text of the image.
    Reading(Receiver<Checked<String>>),
    Result(Checked<String>),
    /// Waiting for it; the flag tells it to give up.
    Thinking(Receiver<Checked<String>>, Arc<AtomicBool>),
    /// What was copied before, newest first.
    History(Vec<Copied>),
}

/// The image shrunk into a square, keeping its shape.
fn thumbnail((pixels, (w, h)): &Pixels) -> Image {
    let (w, h) = (*w as usize, *h as usize);
    let side = THUMB as usize;
    let longest = w.max(h).max(1);
    let (tw, th) = ((w * side / longest).max(1), (h * side / longest).max(1));
    let mut out = vec![0; side * side];
    for y in 0..th.min(h * side) {
        for x in 0..tw {
            out[(y + (side - th) / 2) * side + x + (side - tw) / 2] = pixels[y * h / th * w + x * w / tw];
        }
    }
    Image { size: (THUMB, THUMB), pixels: Rc::new(out) }
}

thread_local!(static LAST: Cell<(isize, isize)> = const { Cell::new((0, 0)) });

/// The window and control to paste into: where the user is, or was before coming to this window.
fn user() -> (isize, isize) {
    let at = focus();
    if at.0 == 0 || crate::win::thread_and_process(HWND(at.0 as _)).1 == std::process::id() { LAST.get() } else { at }
}

/// Keeps `LAST` up to date. The taskbar and the like are only on the way here.
unsafe extern "system" fn went(_: HWINEVENTHOOK, _: u32, w: HWND, _: i32, _: i32, _: u32, _: u32) {
    const PASSING: [&str; 8] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "XamlExplorerHostIslandWindow", "TopLevelWindowForOverflowXamlIsland", "Windows.UI.Core.CoreWindow", "#32768", "Progman", "WorkerW"];
    if !w.is_invalid() && !PASSING.contains(&crate::win::class(w).as_str()) {
        LAST.set((w.0 as isize, 0));
    }
}

type Picked = Rc<RefCell<Option<(What, (isize, isize))>>>;

struct Paste {
    o: Options,
    clip: Clip,
    /// The picture and its size.
    image: Option<(Image, (u32, u32))>,
    stage: Stage,
    /// Signaled when the image has been read.
    done: isize,
    /// What the user picked, to be pasted once the window is gone, and what had the focus.
    choice: Picked,
    /// What the AI was last asked. Never saved.
    instruction: String,
    /// Where the user was when the AI was asked.
    asked_from: (isize, isize),
    /// Its answer is pasted without being shown.
    direct: bool,
    /// The window has the keyboard, as its box needs.
    typing: bool,
    /// The box has yet to be given the focus, which it can only take once it is drawn.
    focus_box: bool,
    /// Pictures of the history, by id. None if it cannot be read.
    pictures: HashMap<String, Option<Image>>,
    /// The settings folder, where our own history is.
    root: PathBuf,
}

impl Paste {
    fn new(o: Options, clip: Clip, done: isize, choice: Picked, root: PathBuf) -> Self {
        let mut p = Self { o, clip: Clip::default(), image: None, stage: Stage::Choose, done, choice, instruction: String::new(), asked_from: (0, 0), direct: false, typing: false, focus_box: false, pictures: HashMap::new(), root };
        p.hold(clip);
        p
    }
    fn hold(&mut self, clip: Clip) {
        ocr::start();
        self.image = clip.image.as_deref().and_then(|f| clip::decode(f).ok()).map(|p| (thumbnail(&p), p.1));
        self.clip = clip;
    }
    fn pick(&mut self, ui: &mut Ui, what: What) {
        match what {
            What::Run(Action::ImageToText) if self.o.result_preview => {
                let (send, receive) = channel();
                let (file, done) = (self.clip.image.clone().unwrap_or_default(), self.done);
                std::thread::spawn(move || {
                    let _ = send.send(read_image(&file));
                    let _ = unsafe { SetEvent(HANDLE(done as _)) };
                });
                self.stage = Stage::Reading(receive);
            }
            what => {
                *self.choice.borrow_mut() = Some((what, user()));
                ui.close = true;
            }
        }
    }

    /// The list, with the keyboard in the box for the instruction.
    fn ask(&mut self, ui: &mut Ui) {
        self.stage = Stage::Choose;
        self.direct = false;
        self.focus_box = true;
        if !std::mem::replace(&mut self.typing, true) {
            ui.after.push(Box::new(window::take_focus));
        }
        ui.wake_at(ui.now);
    }

    /// Back to the list, with the keyboard in its box if there is one.
    fn choose(&mut self, ui: &mut Ui) {
        self.stage = Stage::Choose;
        if self.can_ask() {
            self.ask(ui);
        }
        ui.wake_at(ui.now);
    }

    /// Puts an entry of the history back on the clipboard.
    fn bring_back(&mut self, ui: &mut Ui, id: &str) {
        let before = unsafe { GetClipboardSequenceNumber() };
        if !os::use_clip(&self.root, id) {
            // It has left the history meanwhile.
            return self.drop_copied(ui, id);
        }
        // Another process puts it there. It may be what there was already.
        let end = Instant::now() + Duration::from_millis(300);
        while unsafe { GetClipboardSequenceNumber() } == before && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        if let Some(c) = clip::read(sys::host()) {
            self.hold(c);
        }
        self.choose(ui);
    }

    fn drop_copied(&mut self, ui: &mut Ui, id: &str) {
        if let Stage::History(all) = &mut self.stage {
            all.retain(|c| c.id != id);
        }
        ui.wake_at(ui.now);
    }

    fn history(&mut self, ui: &mut Ui, top: f32) {
        let Stage::History(all) = &self.stage else { return };
        let (w, h, group) = (ui.size.0, ui.size.1, id_of(5, "history"));
        let (mut used, mut deleted) = (None, None);
        let (pictures, now) = (&mut self.pictures, crate::workspaces::editor::now());
        if all.is_empty() {
            ui.paragraph(tr("There is nothing in the clipboard history. Win + V turns it on.", "No hay nada en el historial del portapapeles. Se activa con Win + V."), BODY, 16., top + 8., w - 32., ui.th.ink2);
        }
        let view = rect(0., top, w, h - top - ROW - 16.);
        ui.scroll_area(id_of(5, "copied"), view, |ui, mut y| {
            for c in all {
                let r = rect(8., y, w - 16., COPIED);
                y += COPIED;
                let (id, x) = (id_of(group, &c.id), r.x + 10.);
                let when = crate::workspaces::editor::when(Some(c.time / 1000), now);
                let line: String = c.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
                let name = if c.text.is_empty() { tr("Image", "Imagen").to_string() } else { line };
                ui.label = (name.clone(), when.clone());
                if ui.list_item(id, rect(r.x, r.y, r.w - ROW - 4., r.h), None, "", false, group) {
                    used = Some(c.id.clone());
                }
                let mut left = 0.;
                // Each one is asked to Windows the first time it is seen.
                if c.text.is_empty() && r.bottom() > view.y && r.y < view.bottom() {
                    left = 58.;
                    if let Some(image) = pictures.entry(c.id.clone()).or_insert_with(|| os::picture(&c.id, THUMB).map_err(|e| log_err("read a copied picture", Err::<(), _>(e))).ok()) {
                        let (iw, ih) = (image.size.0 as f32, image.size.1 as f32);
                        let scale = (48. / iw).min((COPIED - 10.) / ih).min(1.);
                        ui.image(rect(x + (48. - iw * scale) / 2., r.cy() - ih * scale / 2., iw * scale, ih * scale), image);
                    }
                }
                let room = r.w - ROW - 24. - left;
                ui.say(&name, BODY, x + left, r.cy() - 9., room, ui.th.ink);
                ui.say(&when, CAPTION, x + left, r.cy() + 11., room, ui.th.ink2);
                let bin = id_of(id, "delete");
                ui.label = (tr("Delete", "Eliminar").to_string(), name);
                if ui.button(bin, rect(r.right() - ROW, r.cy() - ROW / 2., ROW, ROW), "", Some('\u{E74D}'), Kind::Subtle, true) {
                    deleted = Some(c.id.clone());
                }
                ui.tip(bin, tr("Delete", "Eliminar"));
                ui.label = Default::default();
            }
            y
        });
        let back = ui.button(id_of(5, "back"), rect(w - 128., h - ROW - 10., 120., ROW), tr("Back", "Atrás"), None, Kind::Standard, true);
        if let Some(id) = used {
            self.bring_back(ui, &id);
        } else if let Some(id) = deleted {
            os::delete_clip(&self.root, &id);
            self.drop_copied(ui, &id);
        } else if back || ui.shortcut(VK_ESCAPE, false) {
            self.choose(ui);
        }
    }

    fn think(&mut self) {
        let Some(settings) = self.o.ai.clone() else { return };
        let (send, receive) = channel();
        let (instruction, text, done) = (self.instruction.trim().to_string(), self.clip.text.clone().unwrap_or_default(), self.done);
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        std::thread::spawn(move || {
            let _ = send.send(ai::transform(&settings, &instruction, &text, &stop));
            let _ = unsafe { SetEvent(HANDLE(done as _)) };
        });
        self.stage = Stage::Thinking(receive, cancel);
    }

    /// What a saved prompt says, on the text there is.
    fn run_prompt(&mut self, id: i64, direct: bool) {
        let Some(p) = self.o.prompts.iter().find(|p| p.id == id).filter(|_| self.has_text()) else { return };
        self.instruction = p.prompt.clone();
        (self.asked_from, self.direct) = (user(), direct);
        self.think();
    }

    fn still_there(&self) -> bool {
        let (now, then) = (user(), self.asked_from);
        // Which control it was is not known of a window left for this one.
        now.0 == then.0 && (now.1 == then.1 || now.1 == 0 || then.1 == 0)
    }

    fn has_text(&self) -> bool {
        self.clip.text.as_deref().is_some_and(|t| !t.trim().is_empty())
    }

    /// Whether the box for the instruction is in the list.
    fn can_ask(&self) -> bool {
        self.o.ai.is_some() && self.has_text()
    }

    fn instruction(&mut self, ui: &mut Ui, top: f32) {
        let r = rect(8., top, ui.size.0 - 16., ROW);
        let id = id_of(5, "instruction");
        ui.label = (tr("What should be done with the copied text?", "¿Qué hay que hacer con el texto copiado?").to_string(), String::new());
        let placeholder = tr("Translate to English, summarize…", "Traducir al inglés, resumir…");
        let typed = ui.text_box(id, r, &self.instruction, BoxOpts { placeholder, icon: Some('\u{E945}'), right: ROW + 4., ..Default::default() });
        ui.label = Default::default();
        if std::mem::take(&mut self.focus_box) {
            ui.set_focus(id, false);
            ui.wake_at(ui.now);
        }
        // Enter leaves the focus in the box; clicking elsewhere does not.
        let mut go = matches!(typed, Typed::Done(_)) && ui.focus == id;
        if let Typed::Changed(s) | Typed::Done(s) = typed {
            self.instruction = s;
        }
        let ready = !self.instruction.trim().is_empty();
        let send = id_of(5, "send");
        ui.label = (tr("Send", "Enviar").to_string(), String::new());
        go |= ui.button(send, rect(r.right() - ROW - 2., r.y + 2., ROW, ROW - 4.), "", Some('\u{E724}'), Kind::Subtle, ready);
        ui.tip(send, tr("Send", "Enviar"));
        ui.label = Default::default();
        if go && ready {
            self.direct = false;
            self.think();
            ui.wake_at(ui.now);
        }
    }

    fn clipboard(&mut self, ui: &mut Ui, r: Rect) {
        ui.card(r);
        let mut w = r.w - 24.;
        let x = r.x + 12.;
        if matches!(self.stage, Stage::Choose) {
            w -= ROW;
            let (id, name) = (id_of(5, "clock"), tr("Clipboard history", "Historial del portapapeles"));
            ui.label = (name.to_string(), String::new());
            if ui.button(id, rect(r.right() - ROW - 6., r.cy() - ROW / 2., ROW, ROW), "", Some('\u{E81C}'), Kind::Subtle, true) {
                self.stage = Stage::History(os::history(&self.root));
                ui.wake_at(ui.now);
            }
            ui.tip(id, name);
            ui.label = Default::default();
        }
        if let Some((image, (iw, ih))) = &self.image {
            ui.image(rect(x, r.y + 4., r.h - 8., r.h - 8.), image);
            ui.say(&format!("{} {iw} × {ih}", tr("Image", "Imagen")), BODY, x + r.h + 4., r.cy(), w - r.h - 4., ui.th.ink);
            return;
        }
        let text = self.clip.text.clone().or_else(|| self.clip.html.as_deref().map(|h| convert::html_to_text(&convert::fragment(h))));
        let lines: Vec<String> = text.iter().flat_map(|t| t.lines()).map(str::trim).filter(|l| !l.is_empty()).take(3).map(|l| l.chars().take(200).collect()).collect();
        if lines.is_empty() {
            ui.say(tr("Nothing to paste in the clipboard", "No hay nada que pegar en el portapapeles"), BODY, x, r.cy(), w, ui.th.ink2);
        }
        let top = r.cy() - (lines.len().saturating_sub(1)) as f32 * 9.;
        for (n, line) in lines.iter().enumerate() {
            ui.say(line, CAPTION, x, top + n as f32 * 18., w, ui.th.ink);
        }
    }

    /// After asking the AI: back to the instruction, to change it.
    fn again(&mut self, ui: &mut Ui, x: f32) -> bool {
        if self.instruction.is_empty() {
            return false;
        }
        let back = ui.button(id_of(5, "back"), rect(x, ui.size.1 - ROW - 10., 120., ROW), tr("Back", "Atrás"), None, Kind::Standard, true);
        if back {
            self.ask(ui);
        }
        back
    }

    fn actions(&mut self, ui: &mut Ui, mut top: f32) {
        let can_ask = self.can_ask();
        if can_ask {
            self.instruction(ui, top);
            if !matches!(self.stage, Stage::Choose) {
                return;
            }
            top += BOX;
        }
        let w = ui.size.0;
        let group: Id = id_of(5, "actions");
        let mut number = 0;
        let (mut picked, mut prompt) = (None, None);
        let taken = self.o.taken();
        // One that can be used, with its own shortcut, which works anywhere, and its number, which works here.
        let mut item = |ui: &mut Ui, id: Id, r: Rect, glyph: char, title: &str, own: Hotkey| {
            number += 1;
            let own = if own.key == 0 { String::new() } else { describe(own).replace(" + ", "+") };
            let numbered = number <= 9 && !taken.contains(&(b'0' + number as u8));
            let keys = if numbered { format!("Ctrl+{number}") } else { String::new() };
            ui.label = (title.to_string(), own.clone());
            let mut hit = ui.list_item(id, r, Some(glyph), "", false, group);
            ui.label = Default::default();
            let apart = if own.is_empty() || keys.is_empty() { 0. } else { 7.5 };
            let mut wide = 0f32;
            for (text, y, ink) in [(&own, r.cy() - apart, ui.th.ink2), (&keys, r.cy() + apart, ui.th.ink3)] {
                let kw = ui.measure(text, CAPTION);
                ui.say(text, CAPTION, r.right() - kw - 10., y, kw + 1., ink);
                wide = wide.max(kw);
            }
            ui.say(title, BODY, r.x + 35., r.cy(), r.w - 35. - wide - 18., ui.th.ink);
            if numbered {
                hit |= ui.shortcut(VIRTUAL_KEY(b'0' as u16 + number), true);
            }
            hit
        };
        ui.scroll_area(id_of(5, "list"), rect(0., top, w, ui.size.1 - top - 4.), |ui, mut y| {
            for &(action, own) in &self.o.actions {
                let r = rect(8., y, w - 16., ITEM);
                y += ITEM;
                if !action.supports(&self.clip) {
                    ui.icon(action.glyph(), 16., r.x + 18., r.cy(), ui.th.ink3);
                    ui.say(action.title(), BODY, r.x + 35., r.cy(), r.w - 100., ui.th.ink3);
                    continue;
                }
                if item(ui, id_of(group, action.title()), r, action.glyph(), action.title(), own) {
                    picked = Some(action);
                }
            }
            if can_ask {
                for p in &self.o.prompts {
                    if item(ui, id_of(group, ("prompt", p.id)), rect(8., y, w - 16., ITEM), '\u{E945}', &p.name, p.keys) {
                        prompt = Some(p.id);
                    }
                    y += ITEM;
                }
            }
            y
        });
        if let Some(id) = prompt {
            self.run_prompt(id, !self.o.result_preview);
            ui.wake_at(ui.now);
        }
        if let Some(a) = picked {
            self.pick(ui, What::Run(a));
        }
    }
}

impl View for Paste {
    fn view(&mut self, ui: &mut Ui) {
        let (w, h) = ui.size;
        ui.heading("Advanced Paste", HEADING, 16., HEAD / 2., w - 160.);
        let mut top = HEAD;
        if self.o.preview {
            self.clipboard(ui, rect(8., top, w - 16., PREVIEW - 8.));
            top += PREVIEW;
        }
        match &self.stage {
            Stage::Choose => self.actions(ui, top),
            Stage::History(_) => self.history(ui, top),
            Stage::Thinking(_, cancel) => {
                let cancel = cancel.clone();
                ui.say(tr("Thinking…", "Pensando…"), BODY, 16., top + 20., w - 32., ui.th.ink2);
                let stop = ui.button(id_of(5, "cancel"), rect(w - 128., h - ROW - 10., 120., ROW), tr("Cancel", "Cancelar"), None, Kind::Standard, true);
                if stop || ui.shortcut(VK_ESCAPE, false) {
                    cancel.store(true, Ordering::Relaxed);
                    self.ask(ui);
                }
            }
            Stage::Reading(_) => {
                ui.say(tr("Reading the image…", "Leyendo la imagen…"), BODY, 16., top + 20., w - 32., ui.th.ink2);
            }
            Stage::Result(Err(e)) => {
                let e = e.clone();
                ui.info(8., top, w - 16., crate::ui::widgets::Tone::Bad, &e);
                self.again(ui, w - 128.);
            }
            Stage::Result(Ok(text)) => {
                let text = text.clone();
                let area = rect(8., top, w - 16., (h - top - ROW - 20.).max(20.));
                ui.card(area);
                ui.scroll_area(id_of(5, "text"), area.inset(1., 1.), |ui, y| y + ui.paragraph(&text, BODY, area.x + 10., y + 8., area.w - 24., ui.th.ink) + 16.);
                let paste = ui.button(id_of(5, "paste"), rect(w - 128., h - ROW - 10., 120., ROW), tr("Paste", "Pegar"), None, Kind::Accent, true);
                // Enter on "Back" is for that button.
                let back = self.again(ui, w - 256.);
                if paste || !back && ui.focus != id_of(5, "back") && ui.shortcut(VK_RETURN, false) {
                    self.pick(ui, What::Text(text));
                }
            }
        }
        if !self.o.close_on_blur {
            ui.caption_buttons();
        }
        ui.close |= ui.shortcut(VK_ESCAPE, false);
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Signal => {
                if let Stage::Reading(r) | Stage::Thinking(r, _) = &self.stage
                    && let Ok(result) = r.try_recv()
                {
                    match result {
                        // Only if the user is still there; else they are shown it.
                        Ok(text) if std::mem::take(&mut self.direct) && self.still_there() => self.pick(ui, What::Text(text)),
                        result => self.stage = Stage::Result(result),
                    }
                }
            }
            // The shortcut of a saved prompt, with the window already open.
            Notice::Message(id) if !matches!(self.stage, Stage::Thinking(..)) => {
                if let (Some(c), Ok(id)) = (clip::read(sys::host()), id.parse()) {
                    self.hold(c);
                    self.run_prompt(id, true);
                }
            }
            // Something else may have been copied meanwhile.
            Notice::Active(true) if matches!(self.stage, Stage::Choose) => {
                if let Some(c) = clip::read(sys::host()) {
                    self.hold(c);
                }
                if self.can_ask() {
                    self.ask(ui);
                }
            }
            _ => {}
        }
    }
}

fn size(o: &Options) -> (f32, f32) {
    let preview = if o.preview { PREVIEW } else { 0. };
    // The answer of the AI needs room to be read.
    let (asking, least) = if o.ai.is_some() { (BOX, 420.) } else { (0., 260.) };
    (WIDTH, (HEAD + preview + asking + (o.actions.len() + o.prompts.len()) as f32 * ITEM + 20.).clamp(least, 640.))
}

/// The window process: shows it and then pastes what was picked where the user was. With a saved prompt, it starts with it.
pub fn show(root: &Path, icon: HICON, class: PCWSTR, prompt: Option<i64>) -> Result<()> {
    let target = focus();
    LAST.set(target);
    // Until the process ends. Only heard while the window is up, as it needs its messages.
    unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(went), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
    let cfg = Store::read(&root.join("AdvancedPaste").join("settings.json")).unwrap_or_default();
    let o = options(&Props(&cfg));
    let done = unsafe { CreateEventW(None, false, false, None) }?;
    let choice = Rc::new(RefCell::new(None));
    let (quality, opened) = (o.quality, o.open.key);
    let size = size(&o);
    let at = o.close_on_blur.then(|| {
        let p = sys::cursor();
        RECT { left: p.x, top: p.y, right: p.x, bottom: p.y }
    });
    let options = window::Options { class, title: "Advanced Paste".into(), size, min: size, icon, flyout: at, hidden: false, signal: Some(done), on_signal: |_| {} };
    let mut view = Paste::new(o, clip::read(HWND::default()).unwrap_or_default(), done.0 as isize, choice.clone(), root.to_path_buf());
    let opened = match prompt.and_then(|id| Some((id, view.o.prompts.iter().find(|p| p.id == id)?.keys.key))) {
        Some((id, key)) => {
            view.run_prompt(id, true);
            key
        }
        None => opened,
    };
    window::run_quiet(options, Theme::load(Mode::System), Box::new(view), opened)?;
    let Some((what, at)) = choice.borrow_mut().take() else { return Ok(()) };
    let target = if at.0 == 0 { target } else { at };
    if focus().0 != target.0 {
        // Input of our own lets us hand the foreground back, also after our window had it.
        sys::empty_input();
        let _ = unsafe { SetForegroundWindow(HWND(target.0 as _)) };
    }
    let end = Instant::now() + Duration::from_secs(1);
    while focus().0 != target.0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    // Writing the clipboard needs a window to own it.
    let owner = unsafe { CreateWindowExW(Default::default(), w!("STATIC"), w!(""), Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }?;
    if let Some(path) = execute(owner.0 as isize, focus(), what, quality) {
        clip::remove_later(&path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::tests::capture::shot;
    use serde_json::json;

    #[test]
    fn the_thumbnail_keeps_the_shape() {
        let t = thumbnail(&(vec![0xFFFF0000; 4 * 2], (4, 2)));
        let at = |x: usize, y: usize| t.pixels[y * 128 + x];
        assert_eq!((at(0, 31), at(0, 32), at(127, 95), at(64, 96)), (0, 0xFFFF0000, 0xFFFF0000, 0));
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn windows() {
        let all = || {
            let on = json!({"isShown": true});
            options(&Props(&json!({"properties": {"additional-actions": {"image-to-text": on, "paste-as-file": {"isShown": true, "paste-as-txt-file": on, "paste-as-png-file": on, "paste-as-jpg-file": on, "paste-as-html-file": on}}}})))
        };
        let text = Clip { text: Some("name,age\nAda,37\nGrace,45".into()), ..Default::default() };
        shot("paste", size(&all()), false, move || Box::new(Paste::new(all(), text, 0, Default::default(), PathBuf::new())));
        shot("paste-result", size(&all()), false, move || {
            let mut p = Paste::new(all(), Clip { image: Some(clip::bmp_file(&dib())), ..Default::default() }, 0, Default::default(), PathBuf::new());
            p.stage = Stage::Result(Ok("A line of text read from an image,\nand another one.".into()));
            Box::new(p)
        });
    }

    #[test]
    fn a_number_taken_by_a_shortcut_is_not_offered() {
        let keys = |win: bool, code: u8| json!({"win": win, "ctrl": true, "alt": false, "shift": false, "code": code});
        let on = json!({"properties": {"ai_enabled": {"value": true}, "paste-as-json-hotkey": keys(true, b'2'), "custom-actions": {"value": [{"id": 7, "name": "To English", "prompt": "Translate", "shortcut": keys(false, b'1')}]}}});
        let o = options(&Props(&on));
        assert_eq!(o.taken(), [b'1']);
        let choice = Picked::default();
        let mut p = Paste::new(o, Clip { text: Some("x".into()), ..Default::default() }, 0, choice.clone(), PathBuf::new());
        let mut ui = Ui::new(Theme::load(Mode::Light)).unwrap();
        (ui.size, ui.active_window) = (size(&p.o), true);
        ui.pass(&mut p);
        let ctrl = crate::ui::Mods { ctrl: true, ..Default::default() };
        ui.key(&mut p, b'1' as u16, ctrl);
        assert!(choice.borrow().is_none() && !ui.close);
        ui.key(&mut p, b'2' as u16, ctrl);
        assert!(choice.borrow().is_some(), "the others keep theirs");
    }

    fn copied() -> Vec<Copied> {
        let hour = (crate::workspaces::editor::now() - 3700) * 1000;
        [("Hola, ¿quedamos el jueves a las cinco?", hour + 3_600_000), ("https://toysrust.iagoestevez.com", hour), ("", hour)].into_iter().enumerate().map(|(n, (text, time))| Copied { id: format!("none {n}"), text: text.into(), time }).collect()
    }

    /// The entries do not exist, so nothing of the user's history is touched.
    #[test]
    fn the_history_is_shown_and_loses_what_is_gone_or_deleted() {
        let mut ui = Ui::new(Theme::load(Mode::Light)).unwrap();
        let mut p = Paste::new(options(&Props(&json!({}))), Clip { text: Some("x".into()), ..Default::default() }, 0, Default::default(), PathBuf::new());
        (ui.size, ui.active_window) = (size(&p.o), true);
        ui.pass(&mut p);
        assert!(ui.nodes.iter().any(|n| n.id == id_of(5, "clock")));
        p.stage = Stage::History(copied());
        p.pictures.insert("none 2".into(), None);
        let item = |n: usize| id_of(id_of(5, "history"), format!("none {n}"));
        let left = |p: &Paste| if let Stage::History(all) = &p.stage { all.len() } else { 0 };
        ui.pass(&mut p);
        ui.click(&mut p, item(0));
        assert_eq!((left(&p), p.clip.text.as_deref()), (2, Some("x")), "one that is gone leaves the list, not the clipboard");
        ui.pass(&mut p);
        ui.click(&mut p, id_of(item(1), "delete"));
        assert_eq!(left(&p), 1);
        ui.pass(&mut p);
        ui.key(&mut p, VK_ESCAPE.0, Default::default());
        assert!(matches!(p.stage, Stage::Choose) && !ui.close, "Esc goes back");
    }

    fn with_ai(stage: impl FnOnce() -> Stage + Send + 'static) -> Box<dyn View> {
        let on = json!({"properties": {"ai_enabled": {"value": true}, "ai_model": {"value": "llama3.2"}, "custom-actions": {"value": [{"id": 0, "name": "To English", "prompt": "Translate to English"}, {"id": 1, "name": "Kind reply", "prompt": "Write a kind reply"}]}}});
        let text = Clip { text: Some("Hola, ¿quedamos el jueves a las cinco?".into()), ..Default::default() };
        let mut p = Paste::new(options(&Props(&on)), text, 0, Default::default(), PathBuf::new());
        p.instruction = "Translate to English".into();
        p.stage = stage();
        Box::new(p)
    }

    #[test]
    fn the_ai_is_offered_only_when_on_and_answers_are_previewed() {
        assert!(options(&Props(&json!({}))).ai.is_none());
        let on = options(&Props(&json!({"properties": {"ai_enabled": {"value": true}}})));
        assert_eq!(on.ai.as_ref().map(|s| s.provider.as_str()), Some("ollama"));
        let choice = Picked::default();
        let mut p = Paste::new(on, Clip { text: Some("x".into()), ..Default::default() }, 0, choice.clone(), PathBuf::new());
        let (send, receive) = channel();
        p.stage = Stage::Thinking(receive, Default::default());
        send.send(Ok("answer".to_string())).unwrap();
        p.notice(&mut Ui::new(Theme::load(Mode::Light)).unwrap(), Notice::Signal);
        assert!(matches!(&p.stage, Stage::Result(Ok(t)) if t == "answer"));
        assert!(choice.borrow().is_none(), "nothing is pasted before the user says so");
    }

    #[test]
    fn a_saved_prompt_is_sent_and_pasted_if_the_user_is_still_there() {
        // A closed port: no real service may be reached.
        let on = json!({"properties": {"ai_enabled": {"value": true}, "ai_provider": {"value": "other"}, "ai_address": {"value": "http://127.0.0.1:1/v1"}, "custom-actions": {"value": [{"id": 7, "name": "To English", "prompt": "Translate"}]}}});
        let mut ui = Ui::new(Theme::load(Mode::Light)).unwrap();
        let mut run = |text: &str, moved: bool| {
            let choice = Picked::default();
            let mut p = Paste::new(options(&Props(&on)), Clip { text: Some(text.into()), ..Default::default() }, 0, choice.clone(), PathBuf::new());
            (ui.size, ui.active_window, ui.close) = (size(&p.o), true, false);
            ui.pass(&mut p);
            let Some(id) = ui.nodes.iter().find(|n| n.name.starts_with("To English")).map(|n| n.id) else { return (p, choice) };
            ui.click(&mut p, id);
            assert!(matches!(p.stage, Stage::Thinking(..)) && p.instruction == "Translate" && !p.direct);
            p.run_prompt(7, true);
            if moved {
                p.asked_from = (-1, -1);
            }
            let (send, receive) = channel();
            p.stage = Stage::Thinking(receive, Default::default());
            send.send(Ok("answer".to_string())).unwrap();
            p.notice(&mut ui, Notice::Signal);
            (p, choice)
        };
        assert!(matches!(run("x", false).1.take(), Some((What::Text(t), _)) if t == "answer"));
        let (p, choice) = run("x", true);
        assert!(choice.take().is_none() && matches!(p.stage, Stage::Result(Ok(_))), "elsewhere: shown instead");
        assert!(matches!(run(" ", false).0.stage, Stage::Choose), "without text it is not offered");
    }

    #[test]
    fn the_ai_is_asked_with_the_keyboard_and_cancelled_with_esc() {
        // A closed port: no real service may be reached.
        let on = json!({"properties": {"ai_enabled": {"value": true}, "ai_provider": {"value": "other"}, "ai_address": {"value": "http://127.0.0.1:1/v1"}, "ai_model": {"value": "m"}}});
        let mut p = Paste::new(options(&Props(&on)), Clip { text: Some("x".into()), ..Default::default() }, 0, Default::default(), PathBuf::new());
        let mut ui = Ui::new(Theme::load(Mode::Light)).unwrap();
        (ui.size, ui.active_window) = (size(&p.o), true);
        ui.pass(&mut p);
        p.ask(&mut ui);
        ui.pass(&mut p);
        assert!(p.typing && ui.focus == id_of(5, "instruction"), "ready to type from the start");
        ui.key(&mut p, VK_RETURN.0, Default::default());
        assert!(matches!(p.stage, Stage::Choose), "nothing is sent without an instruction");
        for c in "Sum up".encode_utf16() {
            ui.char(&mut p, c);
        }
        ui.key(&mut p, VK_RETURN.0, Default::default());
        assert!(matches!(p.stage, Stage::Thinking(..)) && p.instruction == "Sum up");
        ui.pass(&mut p);
        ui.key(&mut p, VK_ESCAPE.0, Default::default());
        assert!(matches!(p.stage, Stage::Choose) && !ui.close && p.instruction == "Sum up", "to change it");
        ui.pass(&mut p);
        ui.key(&mut p, b'1' as u16, crate::ui::Mods { ctrl: true, ..Default::default() });
        assert!(matches!(p.choice.take(), Some((What::Run(Action::Plain), _))) && ui.close, "the numbers still work from the box");
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn ai_windows() {
        let size = || size(&options(&Props(&json!({"properties": {"ai_enabled": {"value": true}}}))));
        for (language, suffix) in [("en-US", ""), ("en-US", "-light"), ("ar-SA", "-ar"), ("ar-SA", "-ar-light")] {
            crate::lang::set(crate::lang::of_tag(language));
            shot(&format!("ai-choose{suffix}"), size(), false, || with_ai(|| Stage::Choose));
            shot(&format!("ai-history{suffix}"), size(), false, || {
                let mut p = Paste::new(options(&Props(&json!({}))), Clip { text: Some("x".into()), ..Default::default() }, 0, Default::default(), PathBuf::new());
                p.stage = Stage::History(copied());
                p.pictures.insert("none 2".into(), Some(Image { size: (128, 72), pixels: Rc::new(vec![0xFF3A7BD5; 128 * 72]) }));
                Box::new(p)
            });
            shot(&format!("ai-thinking{suffix}"), size(), false, || with_ai(|| Stage::Thinking(channel().1, Default::default())));
            shot(&format!("ai-result{suffix}"), size(), false, || with_ai(|| Stage::Result(Ok("Hi, shall we meet on Thursday at five?".into()))));
            shot(&format!("ai-error{suffix}"), size(), false, || with_ai(|| Stage::Result(Err(format!("{} localhost", tr("Nothing answers at this address:", "No responde nada en esta dirección:"))))));
        }
    }

    /// A blue 2x1 bitmap.
    fn dib() -> Vec<u8> {
        let mut dib: Vec<u8> = [40u32, 2, 1, 1 | 24 << 16, 0, 8, 0, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
        dib.extend([255, 0, 0, 255, 0, 0, 0, 0]);
        dib
    }
}
