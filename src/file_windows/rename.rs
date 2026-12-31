//! PowerRename's window: what to search and write at the left, what every file would be called at
//! the right. Reading the folders and planning the names happen in worker threads.
use super::*;
use crate::rename::{self, Filter, Item, Rules, Status, flags::*, history::{self, List, Options}, metadata};
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

const SIDE: f32 = 340.;
const LINE: f32 = 30.;
const CASES: [u32; 5] = [LOWERCASE, UPPERCASE, SENTENCE_CASE, TITLE_CASE, CAPITALIZED];
const TIMES: [u32; 3] = [CREATION_TIME, MODIFICATION_TIME, ACCESS_TIME];

enum Message {
    Loaded(Vec<Item>),
    Planned(u64, Vec<Item>),
}

struct Renamer {
    folder: PathBuf,
    options: Options,
    flags: u32,
    search: String,
    replace: String,
    items: Vec<Item>,
    loading: bool,
    /// Of the plan being made, to drop the older ones.
    generation: u64,
    planned: u64,
    cancel: Arc<AtomicBool>,
    mail: Mail<Message>,
    inbox: mpsc::Receiver<Message>,
    only_renamed: bool,
}

impl Renamer {
    fn new(folder: PathBuf, mail: Mail<Message>, inbox: mpsc::Receiver<Message>) -> Renamer {
        let options = history::options(&folder);
        let (flags, (search, replace)) = if options.persist { (history::flags(&folder), history::last_texts(&folder)) } else { (0, Default::default()) };
        Renamer { folder, options, flags, search, replace, items: vec![], loading: false, generation: 0, planned: 0, cancel: Default::default(), mail, inbox, only_renamed: false }
    }

    fn load(&mut self, paths: Vec<PathBuf>) {
        self.loading = true;
        let mail = self.mail.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            if let Some(items) = rename::collect(rename::shell_items(&paths), &AtomicBool::new(false), |_| {}) {
                mail.send(Message::Loaded(items));
            }
        });
    }

    fn rules(&self) -> Rules {
        Rules::new(self.flags, &self.search, &self.replace, self.options.dialect)
    }

    /// Plans every name again, giving up on the previous plan.
    fn plan(&mut self) {
        self.cancel.store(true, Relaxed);
        self.cancel = Default::default();
        self.generation += 1;
        let (generation, cancel, mail, mut items) = (self.generation, self.cancel.clone(), self.mail.clone(), self.items.clone());
        let (flags, search, replace, dialect) = (self.flags, self.search.clone(), self.replace.clone(), self.options.dialect);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            if rename::preview(&mut items, &Rules::new(flags, &search, &replace, dialect), &cancel, |_| {}) {
                mail.send(Message::Planned(generation, items));
            }
        });
    }

    fn receive(&mut self) {
        while let Ok(message) = self.inbox.try_recv() {
            match message {
                Message::Loaded(items) => {
                    (self.items, self.loading) = (items, false);
                    self.plan();
                }
                Message::Planned(generation, mut items) if generation == self.generation => {
                    // What was ticked while it was being planned stays.
                    items.iter_mut().zip(&self.items).for_each(|(new, old)| new.selected = old.selected);
                    (self.items, self.planned) = (items, generation);
                }
                Message::Planned(..) => {}
            }
        }
    }

    fn save(&self) {
        let mru = self.options.mru;
        if mru {
            log_err("rename history", history::remember(&self.folder, List::Search, self.options.max_mru, &self.search));
            log_err("rename history", history::remember(&self.folder, List::Replace, self.options.max_mru, &self.replace));
        }
        if self.options.persist {
            log_err("rename flags", history::set_flags(&self.folder, self.flags));
            log_err("rename texts", history::set_last_texts(&self.folder, &self.search, &self.replace));
        }
    }

    /// A box with the recent texts behind a button. Returns whether the text changed.
    fn text(&mut self, ui: &mut Ui, list: List, x: f32, y: f32, w: f32) -> bool {
        let (name, placeholder) = match list { List::Search => ("search", tr("Search for", "Buscar")), List::Replace => ("replace", tr("Replace with", "Reemplazar por")) };
        let value = match list { List::Search => &self.search, List::Replace => &self.replace }.clone();
        let button = if self.options.mru { 36. } else { 0. };
        let typed = ui.text_box(id_of(10, name), rect(x, y, w - button, 32.), &value, BoxOpts { placeholder, mono: true, ..Default::default() });
        let mut new = match typed {
            Typed::Changed(s) | Typed::Done(s) => Some(s),
            Typed::No => None,
        };
        if self.options.mru {
            let owner = id_of(10, (name, "history"));
            let at = rect(x + w - 32., y, 32., 32.);
            let label = match list { List::Search => tr("Recent searches", "Búsquedas recientes"), List::Replace => tr("Recent replacements", "Reemplazos recientes") };
            ui.label = (label.into(), String::new());
            if ui.button(owner, at, "", Some('\u{E81C}'), Kind::Subtle, true) {
                ui.open(owner, true);
            }
            if ui.is_open(owner) {
                let recent = history::recent(&self.folder, list, self.options.max_mru);
                let h = (recent.len().max(1) as f32 * ROW + 8.).min(8.5 * ROW);
                let r = ui.place(rect(x, y, w, 32.), w, h);
                let picked = ui.popup(owner, |ui, _| {
                    ui.fill(r, 7., ui.th.flyout);
                    ui.stroke(r, 7., ui.th.flyout_line, 1.);
                    if recent.is_empty() {
                        ui.say(tr("Nothing yet", "Todavía nada"), CAPTION, r.x + 12., r.cy(), r.w - 24., ui.th.ink2);
                    }
                    let mut picked = None;
                    ui.scroll_area(id_of(owner, "list"), r.inset(0., 4.), |ui, top| {
                        for (i, text) in recent.iter().enumerate() {
                            if ui.list_item(id_of(owner, i), rect(r.x + 4., top + i as f32 * ROW, r.w - 8., ROW), None, text, false, owner) {
                                picked = Some(text.clone());
                            }
                        }
                        top + recent.len() as f32 * ROW
                    });
                    picked
                });
                if let Some(Some(text)) = picked {
                    ui.close_popup();
                    ui.reset_text(id_of(10, name));
                    new = Some(text);
                }
            }
        }
        let target = match list { List::Search => &mut self.search, List::Replace => &mut self.replace };
        match new {
            Some(s) if s != *target => { *target = s; true }
            _ => false,
        }
    }

    fn flag(&mut self, ui: &mut Ui, x: f32, y: f32, flag: u32, label: &str, inverted: bool) {
        let on = (self.flags & flag != 0) != inverted;
        if check(ui, id_of(11, flag), x, y + 12., label, on, true) {
            self.flags ^= flag;
        }
    }

    fn options_side(&mut self, ui: &mut Ui, area: Rect) {
        let before = self.flags;
        let mut changed = false;
        ui.scroll_area(id_of(12, "side"), area, |ui, top| {
            let (x, w) = (area.x + 16., area.w - 32.);
            let mut y = top + 4.;
            changed |= self.text(ui, List::Search, x, y, w);
            y += 36.;
            if !self.rules().is_valid() {
                y += ui.info(x, y, w, Tone::Bad, tr("Invalid regular expression.", "Expresión regular no válida.")) + 4.;
            }
            self.flag(ui, x, y, REGEX, tr("Use regular expressions", "Usar expresiones regulares"), false);
            self.flag(ui, x, y + 26., MATCH_ALL, tr("Match all occurrences", "Todas las coincidencias"), false);
            self.flag(ui, x, y + 52., CASE_SENSITIVE, tr("Case sensitive", "Distinguir mayúsculas"), false);
            y += 86.;
            changed |= self.text(ui, List::Replace, x, y, w);
            y += 44.;

            ui.say(tr("Apply to", "Aplicar a"), STRONG, x, y + 8., w, ui.th.ink);
            y += 22.;
            let scopes = [tr("Name and extension", "Nombre y extensión"), tr("Name only", "Solo el nombre"), tr("Extension only", "Solo la extensión")];
            let scope = if self.flags & NAME_ONLY != 0 { 1 } else if self.flags & EXTENSION_ONLY != 0 { 2 } else { 0 };
            ui.label = (tr("Apply to", "Aplicar a").into(), String::new());
            if let Some(i) = ui.dropdown(id_of(12, "scope"), rect(x, y, w, 32.), &scopes, Some(scope), true) {
                self.flags = self.flags & !(NAME_ONLY | EXTENSION_ONLY) | [0, NAME_ONLY, EXTENSION_ONLY][i];
            }
            y += 40.;
            self.flag(ui, x, y, EXCLUDE_FILES, tr("Include files", "Incluir archivos"), true);
            self.flag(ui, x, y + 26., EXCLUDE_FOLDERS, tr("Include folders", "Incluir carpetas"), true);
            self.flag(ui, x, y + 52., EXCLUDE_SUBFOLDERS, tr("Include what is in subfolders", "Incluir lo que hay en subcarpetas"), true);
            y += 86.;

            ui.say(tr("Text formatting", "Formato del texto"), STRONG, x, y + 8., w, ui.th.ink);
            y += 22.;
            let cases = [tr("As written", "Como está"), tr("lowercase", "minúsculas"), tr("UPPERCASE", "MAYÚSCULAS"), tr("Sentence case", "Tipo oración"), tr("Title Case", "Tipo Título"), tr("Capitalize Each Word", "Cada Palabra")];
            let case = CASES.iter().position(|f| self.flags & f != 0).map_or(0, |i| i + 1);
            ui.label = (tr("Text formatting", "Formato del texto").into(), String::new());
            if let Some(i) = ui.dropdown(id_of(12, "case"), rect(x, y, w, 32.), &cases, Some(case), true) {
                self.flags = CASES.iter().fold(self.flags, |f, c| f & !c) | i.checked_sub(1).map_or(0, |i| CASES[i]);
            }
            y += 40.;
            self.flag(ui, x, y, ENUMERATE, tr("Enumerate items", "Numerar los elementos"), false);
            self.flag(ui, x, y + 26., RANDOMIZE, tr("Randomize items", "Texto aleatorio"), false);
            y += 62.;

            ui.say(tr("File time for $YYYY, $MM, $DD…", "Fecha para $YYYY, $MM, $DD…"), STRONG, x, y + 8., w, ui.th.ink);
            y += 22.;
            let times = [tr("Creation", "Creación"), tr("Modification", "Modificación"), tr("Last access", "Último acceso")];
            let time = TIMES.iter().position(|f| self.flags & f != 0).unwrap_or(0);
            ui.label = (tr("File time", "Fecha del archivo").into(), String::new());
            if let Some(i) = ui.dropdown(id_of(12, "time"), rect(x, y, w, 32.), &times, Some(time), true) {
                self.flags = TIMES.iter().fold(self.flags, |f, t| f & !t) | TIMES[i];
            }
            y += 44.;

            ui.say(tr("Photo metadata", "Metadatos de fotos"), STRONG, x, y + 8., w, ui.th.ink);
            let xmp = self.flags & METADATA_XMP != 0;
            if let Some(i) = ui.segmented(id_of(12, "metadata"), x + w, y + 8., &["EXIF", "XMP"], Some(xmp as usize), true) {
                self.flags = self.flags & !(METADATA_EXIF | METADATA_XMP) | [METADATA_EXIF, METADATA_XMP][i];
            }
            y += 30.;
            let source = if xmp { metadata::Source::Xmp } else { metadata::Source::Exif };
            let tokens = metadata::tokens(source).iter().map(|t| format!("${t}")).collect::<Vec<_>>().join("  ");
            let counters = tr("Counter: ${start=1,increment=1,padding=3}. Random: ${rstringalnum=8}, ${rstringdigit=4}, ${ruuidv4}.", "Contador: ${start=1,increment=1,padding=3}. Aleatorio: ${rstringalnum=8}, ${rstringdigit=4}, ${ruuidv4}.");
            let folder = tr("Name of the folder: $PARENT_FOLDER_NAME.", "Nombre de la carpeta: $PARENT_FOLDER_NAME.");
            for text in [folder, counters, &tokens] {
                y += ui.paragraph(text, CAPTION, x, y, w, ui.th.ink2) + 6.;
            }
            y + 8.
        });
        if changed || self.flags != before {
            self.plan();
        }
    }

    fn list(&mut self, ui: &mut Ui, r: Rect) {
        ui.card(r);
        let rules = self.rules();
        let filter = if self.only_renamed { Filter::ShouldRename } else { Filter::None };
        let shown: Vec<usize> = rename::visible(&self.items, filter, &rules).into_iter().enumerate().filter_map(|(i, v)| v.then_some(i)).collect();
        let half = (r.w - 40.) / 2.;
        let head = r.y + 20.;
        let all = !self.items.is_empty() && self.items.iter().all(|i| i.selected);
        ui.label = (tr("Select all", "Seleccionar todo").into(), String::new());
        if check(ui, id_of(13, "all"), r.x + 10., head, "", all, !self.items.is_empty()) {
            self.items.iter_mut().for_each(|i| i.selected = !all);
        }
        ui.say(tr("Original", "Original"), STRONG, r.x + 40., head, half - 8., ui.th.ink);
        ui.say(tr("Renamed", "Nuevo nombre"), STRONG, r.x + 40. + half, head, 110., ui.th.ink);
        let filters = [tr("All", "Todos"), tr("Renamed only", "Solo los que cambian")];
        if let Some(i) = ui.segmented(id_of(13, "filter"), r.right() - 8., head, &filters, Some(self.only_renamed as usize), true) {
            self.only_renamed = i == 1;
        }
        ui.fill(rect(r.x + 1., r.y + 40., r.w - 2., 1.), 0., ui.th.line);
        let view = rect(r.x + 1., r.y + 42., r.w - 2., r.h - 44.);
        ui.scroll_area(id_of(13, "list"), view, |ui, top| {
            for (n, &i) in shown.iter().enumerate() {
                let y = top + n as f32 * LINE;
                if y + LINE < view.y || y > view.bottom() {
                    continue;
                }
                let item = &mut self.items[i];
                let cy = y + LINE / 2.;
                let name = String::from_utf16_lossy(&item.name);
                ui.label = (name.clone(), String::new());
                if check(ui, id_of(13, ("item", i)), r.x + 10., cy, "", item.selected, item.can_rename) {
                    item.selected = !item.selected;
                }
                let x = r.x + 40. + item.depth.min(8) as f32 * 16.;
                ui.icon(if item.is_folder { '\u{E8B7}' } else { '\u{E8A5}' }, 13., x + 7., cy, ui.th.ink2);
                ui.say(&name, BODY, x + 20., cy, r.x + 30. + half - x - 20., ui.th.ink);
                let bad = match item.status {
                    Status::InvalidChar => Some(tr("Invalid character", "Carácter no válido")),
                    Status::NameTooLong => Some(tr("Name too long", "Nombre demasiado largo")),
                    Status::Unavailable => Some(tr("Data not available", "Datos no disponibles")),
                    _ => None,
                };
                let new = item.new_name.as_ref().map(|n| String::from_utf16_lossy(n));
                let at = r.x + 40. + half;
                if let Some(bad) = bad {
                    ui.say(bad, BODY, at, cy, r.right() - at - 12., ui.tone(Tone::Bad));
                } else if let Some(new) = new.filter(|_| item.should_rename(self.flags)) {
                    ui.say(&new, STRONG, at, cy, r.right() - at - 12., ui.th.accent);
                }
            }
            top + shown.len() as f32 * LINE
        });
        if self.loading {
            ui.centered(tr("Reading the files…", "Leyendo los archivos…"), BODY, view, ui.th.ink2);
        }
    }
}

impl View for Renamer {
    fn view(&mut self, ui: &mut Ui) {
        self.receive();
        let (w, h) = ui.size;
        caption(ui, '\u{E8AC}', "PowerRename");
        self.options_side(ui, rect(0., window::CAPTION, SIDE, h - window::CAPTION - 8.));
        self.list(ui, rect(SIDE, window::CAPTION, w - SIDE - 8., h - window::CAPTION - 56.));
        let count = self.items.iter().filter(|i| i.should_rename(self.flags)).count();
        let ready = count > 0 && self.planned == self.generation;
        let (apply_close, apply) = (tr("Apply and close", "Aplicar y cerrar"), tr("Apply", "Aplicar"));
        let close_w = ui.button_width(apply_close, None).max(160.);
        let stay_w = ui.button_width(apply, Some('\u{E73E}')).max(120.);
        let stay_x = w - 8. - close_w - 8. - stay_w;
        let (all, some) = (format!("{}: {}", tr("Items", "Elementos"), self.items.len()), format!("{}: {count}", tr("To rename", "Por renombrar")));
        let (x, room) = (SIDE + 4., stay_x - SIDE - 20.);
        let status = format!("{all}   ·   {some}");
        if ui.measure(&status, CAPTION) <= room {
            ui.say(&status, CAPTION, x, h - 28., room, ui.th.ink2);
        } else {
            ui.say(&all, CAPTION, x, h - 36., room, ui.th.ink2);
            ui.say(&some, CAPTION, x, h - 20., room, ui.th.ink2);
        }
        let close = ui.button(id_of(14, "apply-close"), rect(w - 8. - close_w, h - 44., close_w, 32.), apply_close, None, Kind::Standard, ready);
        let stay = ui.button(id_of(14, "apply"), rect(stay_x, h - 44., stay_w, 32.), apply, Some('\u{E73E}'), Kind::Accent, ready);
        if close || stay {
            self.save();
            let rules = self.rules();
            log_err("rename", rename::apply(&mut self.items, &rules, Some(sys::host()), false).map(drop));
            ui.close |= close;
            self.plan();
        }
    }

    fn notice(&mut self, _ui: &mut Ui, n: Notice) {
        match n {
            Notice::Closing if self.options.persist => {
                log_err("rename flags", history::set_flags(&self.folder, self.flags));
                log_err("rename texts", history::set_last_texts(&self.folder, &self.search, &self.replace));
            }
            _ => {}
        }
    }
}

pub(super) fn run(paths: Vec<PathBuf>, folder: PathBuf, icon: HICON) -> Result<()> {
    let (mail, inbox, signal) = mailbox();
    let mut view = Renamer::new(folder, mail, inbox);
    view.load(paths);
    show(w!("ToysRust.Rename"), "PowerRename", (1100., 720.), (820., 480.), icon, signal, Box::new(view))
}

/// A view with these names already read, and what it would call them.
#[cfg(test)]
pub(super) fn sample(folder: PathBuf, paths: &[PathBuf]) -> Box<dyn View> {
    let (mail, inbox, _) = mailbox();
    let mut view = Renamer::new(folder, mail, inbox);
    (view.search, view.replace, view.flags) = ("photo".into(), "picture".into(), MATCH_ALL);
    view.items = paths.iter().map(|p| Item::new(p.clone(), p.is_dir(), 0)).collect();
    let rules = view.rules();
    rename::preview(&mut view.items, &rules, &AtomicBool::new(false), |_| {});
    Box::new(view)
}
