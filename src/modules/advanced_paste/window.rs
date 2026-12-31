//! The window: what the clipboard holds and the actions, numbered for Ctrl+1 to Ctrl+9.
use super::{*, clip::Pixels};
use crate::{settings::Store, ui::{Id, Notice, Ui, View, gfx::*, id_of, theme::{Mode, Theme}, widgets::{Kind, ROW}, window}};
use std::{cell::RefCell, path::Path, rc::Rc, sync::mpsc::{Receiver, channel}};
use windows::Win32::System::Threading::{CreateEventW, SetEvent};

const WIDTH: f32 = 360.;
const HEAD: f32 = 48.;
const PREVIEW: f32 = 80.;
const ITEM: f32 = 36.;
const THUMB: u32 = 128;

enum Stage {
    Choose,
    /// Reading the text of the image.
    Reading(Receiver<Checked<String>>),
    Result(Checked<String>),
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
}

impl Paste {
    fn new(o: Options, clip: Clip, done: isize, choice: Picked) -> Self {
        let mut p = Self { o, clip: Clip::default(), image: None, stage: Stage::Choose, done, choice };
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
                *self.choice.borrow_mut() = Some((what, focus()));
                ui.close = true;
            }
        }
    }

    fn clipboard(&self, ui: &mut Ui, r: Rect) {
        ui.card(r);
        let (x, w) = (r.x + 12., r.w - 24.);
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

    fn actions(&mut self, ui: &mut Ui, top: f32) {
        let w = ui.size.0;
        let group: Id = id_of(5, "actions");
        let mut number = 0;
        let mut picked = None;
        ui.scroll_area(id_of(5, "list"), rect(0., top, w, ui.size.1 - top - 4.), |ui, mut y| {
            for &(action, _) in &self.o.actions {
                let r = rect(8., y, w - 16., ITEM);
                y += ITEM;
                if !action.supports(&self.clip) {
                    ui.icon(action.glyph(), 16., r.x + 18., r.cy(), ui.th.ink3);
                    ui.say(action.title(), BODY, r.x + 35., r.cy(), r.w - 100., ui.th.ink3);
                    continue;
                }
                number += 1;
                let mut hit = ui.list_item(id_of(group, action.title()), r, Some(action.glyph()), action.title(), false, group);
                if number <= 9 {
                    let keys = format!("Ctrl+{number}");
                    let kw = ui.measure(&keys, CAPTION);
                    ui.say(&keys, CAPTION, r.right() - kw - 10., r.cy(), kw + 1., ui.th.ink3);
                    hit |= ui.shortcut(VIRTUAL_KEY(b'0' as u16 + number), true);
                }
                if hit {
                    picked = Some(action);
                }
            }
            y
        });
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
            Stage::Reading(_) => {
                ui.say(tr("Reading the image…", "Leyendo la imagen…"), BODY, 16., top + 20., w - 32., ui.th.ink2);
            }
            Stage::Result(Err(e)) => {
                let e = e.clone();
                ui.info(8., top, w - 16., crate::ui::widgets::Tone::Bad, &e);
            }
            Stage::Result(Ok(text)) => {
                let text = text.clone();
                let area = rect(8., top, w - 16., (h - top - ROW - 20.).max(20.));
                ui.card(area);
                ui.scroll_area(id_of(5, "text"), area.inset(1., 1.), |ui, y| y + ui.paragraph(&text, BODY, area.x + 10., y + 8., area.w - 24., ui.th.ink) + 16.);
                let paste = ui.button(id_of(5, "paste"), rect(w - 128., h - ROW - 10., 120., ROW), tr("Paste", "Pegar"), None, Kind::Accent, true);
                if paste || ui.shortcut(VK_RETURN, false) {
                    self.pick(ui, What::Text(text));
                }
            }
        }
        if !self.o.close_on_blur {
            ui.caption_buttons();
        }
        ui.close |= ui.shortcut(VK_ESCAPE, false);
    }

    fn notice(&mut self, _ui: &mut Ui, n: Notice) {
        match n {
            Notice::Signal => {
                if let Stage::Reading(r) = &self.stage
                    && let Ok(result) = r.try_recv()
                {
                    self.stage = Stage::Result(result);
                }
            }
            // Something else may have been copied meanwhile.
            Notice::Active(true) if matches!(self.stage, Stage::Choose) => {
                if let Some(c) = clip::read(sys::host()) {
                    self.hold(c);
                }
            }
            _ => {}
        }
    }
}

fn size(o: &Options) -> (f32, f32) {
    let preview = if o.preview { PREVIEW } else { 0. };
    (WIDTH, (HEAD + preview + o.actions.len() as f32 * ITEM + 20.).clamp(260., 640.))
}

/// The window process: shows it and then pastes what was picked where the user was.
pub fn show(root: &Path, icon: HICON, class: PCWSTR) -> Result<()> {
    let target = focus();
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
    let view = Paste::new(o, clip::read(HWND::default()).unwrap_or_default(), done.0 as isize, choice.clone());
    window::run_quiet(options, Theme::load(Mode::System), Box::new(view), opened)?;
    let Some((what, at)) = choice.borrow_mut().take() else { return Ok(()) };
    // Where the user is now, if the window did not have to take the focus.
    let ours = crate::win::thread_and_process(HWND(at.0 as _)).1 == std::process::id();
    let target = if ours || at.0 == 0 { target } else { at };
    if focus().0 != target.0 {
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
        shot("paste", size(&all()), false, move || Box::new(Paste::new(all(), text, 0, Default::default())));
        shot("paste-result", size(&all()), false, move || {
            let mut p = Paste::new(all(), Clip { image: Some(clip::bmp_file(&dib())), ..Default::default() }, 0, Default::default());
            p.stage = Stage::Result(Ok("A line of text read from an image,\nand another one.".into()));
            Box::new(p)
        });
    }

    /// A blue 2x1 bitmap.
    fn dib() -> Vec<u8> {
        let mut dib: Vec<u8> = [40u32, 2, 1, 1 | 24 << 16, 0, 8, 0, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
        dib.extend([255, 0, 0, 255, 0, 0, 0, 0]);
        dib
    }
}
