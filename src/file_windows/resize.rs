//! Image Resizer's window: pick a size, resize in worker threads, tell what failed.
use super::*;
use crate::resize::{self, Fit, Settings, Size, Unit};
use crate::{settings::Store, settings_ui::model::set};
use serde_json::json;
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use std::thread::JoinHandle;

enum Message {
    Progress(usize),
    Done(Vec<(PathBuf, String)>),
}

struct Resizer {
    root: PathBuf,
    private: bool,
    files: Vec<PathBuf>,
    settings: Settings,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    done: usize,
    failed: Option<Vec<(PathBuf, String)>>,
    mail: Mail<Message>,
    inbox: mpsc::Receiver<Message>,
}

fn describe(s: &Size) -> String {
    let unit = match s.unit { Unit::Centimeter => "cm", Unit::Inch => tr("in", "pulg."), Unit::Percent => "%", Unit::Pixel => "px" };
    let fit = match s.fit { Fit::Fill => tr("Fill", "Rellenar"), Fit::Fit => tr("Fit", "Ajustar"), Fit::Stretch => tr("Stretch", "Estirar") };
    let side = |v: f64| if v == 0. || v.is_nan() { tr("auto", "auto").to_string() } else { v.to_string() };
    match s.unit {
        Unit::Percent if s.fit != Fit::Stretch => format!("{fit} · {} %", side(s.width)),
        _ => format!("{fit} · {} × {} {unit}", side(s.width), side(s.height)),
    }
}

/// Writes what was chosen into PowerToys' file, leaving the rest of it as it was.
fn save(root: &Path, s: &Settings) -> std::io::Result<()> {
    Store::update(&root.join("Image Resizer").join("settings.json"), |v| {
        if v.as_object().is_some_and(|o| o.is_empty()) {
            *v = json!({"properties": {}, "name": "Image Resizer", "version": "1"});
        }
        let new = (*v)["properties"]["imageresizer_customSize"].is_null();
        for (key, value) in [("selectedSizeIndex", json!(s.selected)), ("shrinkOnly", json!(s.shrink_only)), ("ignoreOrientation", json!(s.ignore_orientation)), ("removeMetadata", json!(s.remove_metadata)), ("replace", json!(s.replace))] {
            set(v, &format!("imageresizer_{key}"), value, true);
        }
        if new {
            set(v, "imageresizer_customSize", json!({"Id": 4, "name": "custom"}), true);
        }
        let c = &s.custom;
        set(v, "imageresizer_customSize", json!({"fit": c.fit as u8, "width": c.width, "height": c.height, "unit": c.unit as u8}), true);
    })
}

impl Resizer {
    fn new(files: Vec<PathBuf>, root: PathBuf, private: bool, mail: Mail<Message>, inbox: mpsc::Receiver<Message>) -> Resizer {
        let settings = Settings::load(&root);
        Resizer { root, private, files, settings, cancel: Default::default(), worker: None, done: 0, failed: None, mail, inbox }
    }

    fn start(&mut self) {
        log_err("save resize options", save(&self.root, &self.settings));
        self.cancel = Default::default();
        (self.done, self.failed) = (0, None);
        let (files, settings, cancel, mail) = (self.files.clone(), self.settings.clone(), self.cancel.clone(), self.mail.clone());
        self.worker = Some(std::thread::spawn(move || {
            let failed = resize::resize_all(&files, None, &settings, &cancel, |n| mail.send(Message::Progress(n)));
            mail.send(Message::Done(failed));
        }));
    }

    fn stop(&mut self) {
        self.cancel.store(true, Relaxed);
    }

    fn choose(&mut self, ui: &mut Ui, x: f32, w: f32, mut y: f32) -> f32 {
        let custom = self.settings.sizes.len();
        for i in 0..=custom {
            let chosen = self.settings.selected == i;
            let size = self.settings.sizes.get(i).unwrap_or(&self.settings.custom);
            let (name, text) = (size.name.clone(), describe(size));
            let r = rect(x, y, w, 44.);
            let id = id_of(20, i);
            let st = ui.node(id, r, Role::ListItem(chosen), &name, true, 20);
            ui.card(r);
            if chosen || st.hover {
                ui.fill(r, 7., ui.th.hover);
            }
            if chosen {
                ui.stroke(r, 7., ui.th.accent, 2.);
            }
            ui.say(&name, STRONG, x + 14., y + 14., w - 28., ui.th.ink);
            ui.say(&text, CAPTION, x + 14., y + 31., w - 28., ui.th.ink2);
            ui.ring(st, r, 7.);
            if ui.clicked(id) {
                self.settings.selected = i;
            }
            y += 48.;
        }
        if self.settings.selected == custom {
            y = self.custom(ui, x, w, y);
        }
        y
    }

    fn custom(&mut self, ui: &mut Ui, x: f32, w: f32, y: f32) -> f32 {
        let c = &mut self.settings.custom;
        let half = (w - 8.) / 2.;
        let fits = [tr("Fill", "Rellenar"), tr("Fit", "Ajustar"), tr("Stretch", "Estirar")];
        let units = [tr("Centimeters", "Centímetros"), tr("Inches", "Pulgadas"), tr("Percent", "Porcentaje"), tr("Pixels", "Píxeles")];
        ui.label = (tr("Fit mode", "Ajuste").into(), String::new());
        if let Some(i) = ui.dropdown(id_of(21, "fit"), rect(x, y, half, 32.), &fits, Some(c.fit as usize), true) {
            c.fit = [Fit::Fill, Fit::Fit, Fit::Stretch][i];
        }
        ui.label = (tr("Unit", "Unidad").into(), String::new());
        if let Some(i) = ui.dropdown(id_of(21, "unit"), rect(x + half + 8., y, half, 32.), &units, Some(c.unit as usize), true) {
            c.unit = [Unit::Centimeter, Unit::Inch, Unit::Percent, Unit::Pixel][i];
        }
        let span = Span { min: 0., max: 100_000., step: 1. };
        ui.say(tr("Width (0 = automatic)", "Ancho (0 = automático)"), CAPTION, x, y + 48., half, ui.th.ink2);
        ui.say(tr("Height (0 = automatic)", "Alto (0 = automático)"), CAPTION, x + half + 8., y + 48., half, ui.th.ink2);
        let finite = |v: f64| if v.is_finite() { v } else { 0. };
        ui.label = (tr("Width", "Ancho").into(), String::new());
        if let Some(v) = ui.number(id_of(21, "width"), rect(x, y + 58., half, 32.), finite(c.width), span, true) {
            c.width = v;
        }
        ui.label = (tr("Height", "Alto").into(), String::new());
        if let Some(v) = ui.number(id_of(21, "height"), rect(x + half + 8., y + 58., half, 32.), finite(c.height), span, true) {
            c.height = v;
        }
        y + 100.
    }

    fn form(&mut self, ui: &mut Ui, area: Rect) {
        ui.scroll_area(id_of(22, "form"), area, |ui, top| {
            let (x, w) = (area.x + 16., area.w - 32.);
            let title = format!("{}: {}", tr("Pictures to resize", "Imágenes que cambiar de tamaño"), self.files.len());
            ui.say(&title, CAPTION, x, top + 10., w, ui.th.ink2);
            let mut y = self.choose(ui, x, w, top + 24.) + 6.;
            let s = &mut self.settings;
            for (n, value, label) in [
                (0, &mut s.shrink_only, tr("Make pictures smaller but not larger", "Reducir las imágenes, pero no ampliarlas")),
                (1, &mut s.ignore_orientation, tr("Ignore the orientation of pictures", "Ignorar la orientación de las imágenes")),
                (2, &mut s.remove_metadata, tr("Remove metadata", "Quitar los metadatos")),
                (3, &mut s.replace, tr("Resize the originals, without copies", "Cambiar los originales, sin copias")),
            ] {
                if check(ui, id_of(23, n), x, y + 12., label, *value, true) {
                    *value = !*value;
                }
                y += 28.;
            }
            if self.files.iter().any(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif"))) {
                y += ui.info(x, y + 4., w, Tone::Warn, tr("Animated GIF files may not be resized correctly.", "Los GIF animados pueden no quedar bien.")) + 4.;
            }
            y + 8.
        });
    }
}

impl View for Resizer {
    fn view(&mut self, ui: &mut Ui) {
        while let Ok(message) = self.inbox.try_recv() {
            match message {
                Message::Progress(n) => self.done = self.done.max(n),
                Message::Done(failed) => {
                    self.worker = None;
                    ui.close |= failed.is_empty();
                    self.failed = Some(failed);
                }
            }
        }
        let (w, h) = ui.size;
        caption(ui, '\u{EB9F}', "Image Resizer");
        let body = rect(0., window::CAPTION, w, h - window::CAPTION - 56.);
        let right = |i: f32, width: f32| rect(w - 16. - width - i * (width + 8.), h - 44., width, 32.);
        if self.worker.is_some() {
            let (x, bw) = (32., w - 64.);
            ui.say(&format!("{} {} / {}", tr("Resizing", "Cambiando el tamaño"), self.done, self.files.len()), BODY, x, body.cy() - 20., bw, ui.th.ink);
            ui.fill(rect(x, body.cy(), bw, 4.), 2., ui.th.control);
            ui.fill(rect(x, body.cy(), bw * self.done as f32 / self.files.len().max(1) as f32, 4.), 2., ui.th.accent);
            let stopping = self.cancel.load(Relaxed);
            if ui.button(id_of(24, "stop"), right(0., 120.), tr("Stop", "Detener"), None, Kind::Standard, !stopping) {
                self.stop();
            }
        } else if let Some(failed) = &self.failed {
            ui.scroll_area(id_of(24, "errors"), body, |ui, top| {
                let mut y = top + 8.;
                for (file, error) in failed {
                    y += ui.info(16., y, w - 32., Tone::Bad, &format!("{}: {error}", name_of(file))) + 4.;
                }
                y
            });
            if ui.button(id_of(24, "close"), right(0., 120.), tr("Close", "Cerrar"), None, Kind::Accent, true) {
                ui.close = true;
            }
        } else {
            self.form(ui, body);
            if ui.button(id_of(24, "resize"), right(0., 160.), tr("Resize", "Cambiar tamaño"), None, Kind::Accent, !self.files.is_empty()) {
                self.start();
            }
            if ui.button(id_of(24, "settings"), rect(16., h - 44., 120., 32.), tr("Settings", "Ajustes"), Some('\u{E713}'), Kind::Subtle, true) {
                crate::settings_ui::open_page(&self.root, self.private, HWND::default(), "Image Resizer");
            }
        }
    }

    fn notice(&mut self, _ui: &mut Ui, n: Notice) {
        // No half-written pictures: what has started finishes.
        if let Notice::Closing = n {
            self.stop();
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }
}

pub(super) fn run(files: Vec<PathBuf>, root: PathBuf, private: bool, icon: HICON) -> Result<()> {
    let (mail, inbox, signal) = mailbox();
    let view = Resizer::new(files, root, private, mail, inbox);
    show(w!("ToysRust.Resize"), "Image Resizer", (460., 640.), (380., 420.), icon, signal, Box::new(view))
}

#[cfg(test)]
pub(super) fn sample(root: PathBuf, files: Vec<PathBuf>, custom: bool) -> Box<dyn View> {
    let (mail, inbox, _) = mailbox();
    let mut view = Resizer::new(files, root, true, mail, inbox);
    if custom {
        view.settings.selected = view.settings.sizes.len();
    }
    Box::new(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_choice_as_powertoys_reads_it() {
        let root = std::env::temp_dir().join(format!("toysrust-resize-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut s = Settings::load(&root);
        (s.selected, s.replace, s.custom.width, s.custom.unit) = (4, true, 77., Unit::Percent);
        save(&root, &s).unwrap();
        s.custom.id = 4;
        assert_eq!(Settings::load(&root), s);
        // Values that are not wrapped are read, and written, just as well.
        let path = root.join("Image Resizer").join("settings.json");
        Store::write(&path, &json!({"properties": {"imageresizer_replace": false, "imageresizer_customSize": 1}})).unwrap();
        save(&root, &s).unwrap();
        assert_eq!(Store::read(&path).unwrap()["properties"]["imageresizer_replace"], true);
        assert_eq!(Settings::load(&root).custom.width, 77.);
        std::fs::remove_dir_all(root).unwrap();
    }
}
