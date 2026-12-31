//! The window that lists, adds, edits and deletes the mappings. It runs in a process of its own.
use super::{KEY, editor_event, keys::{self, DISABLED}, names, store::{self, Entry, Mapping, Problem, To}};
use crate::{app::{log_err, tr}, editors::ask, settings::Store, sys, ui::{gfx::*, widgets::*, window, *}};
use serde_json::Value;
use std::{cell::RefCell, path::PathBuf};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::InvalidateRect, System::{Com::CoCreateGuid, Threading::*}, UI::WindowsAndMessaging::*},
    core::PCWSTR,
};

/// Keys being recorded: the ones held now and the ones of the current combination.
#[derive(Default)]
pub(super) struct Recorder {
    held: Vec<u32>,
    pub got: Vec<u32>,
    pub done: bool,
}

impl Recorder {
    /// Returns whether no program must see the key.
    pub fn key(&mut self, code: u32, down: bool) -> bool {
        if down {
            if self.held.is_empty() {
                self.got.clear();
                self.done = false;
            }
            if !self.held.contains(&code) {
                self.held.push(code);
                if !self.got.contains(&code) {
                    self.got.push(code);
                }
            }
            return true;
        }
        // A key that was already down when recording began is released normally.
        let Some(i) = self.held.iter().position(|&k| k == code) else { return false };
        self.held.remove(i);
        self.done = self.held.is_empty();
        true
    }
    /// A key alone keeps its side; in a shortcut either side counts.
    pub fn codes(&self) -> Vec<u32> {
        match self.got[..] {
            [_] => self.got.clone(),
            _ => store::canon(&self.got.iter().map(|&k| keys::modifier(k).map_or(k, |(i, _)| keys::MODS[i][0])).collect::<Vec<_>>()),
        }
    }
}

thread_local!(static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) });

unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let code = keys::with_origin(k.vkCode, k.flags.0 & LLKHF_EXTENDED.0 != 0);
        if k.vkCode != 0xFF && RECORDER.with_borrow_mut(|r| r.as_mut().is_some_and(|r| r.key(code, down))) {
            let _ = unsafe { InvalidateRect(Some(sys::host()), None, false) };
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Target {
    From,
    To,
}

const KINDS: usize = 5;
const DISABLE: usize = 4;

/// A mapping being written.
#[derive(Clone)]
pub(super) struct Draft {
    /// The entry it replaces.
    at: Option<usize>,
    pub from: Vec<u32>,
    /// What it does: keys, text, program, address or nothing.
    pub kind: usize,
    pub keys: Vec<u32>,
    pub text: String,
    pub uri: String,
    pub path: String,
    args: String,
    dir: String,
    elevation: i64,
    running: i64,
    window: i64,
    app: String,
    exact: bool,
    alone: bool,
    /// The user has been told which keys will stop existing.
    warned: bool,
}

impl Draft {
    fn new(at: Option<usize>, m: Option<&Mapping>) -> Self {
        let mut d = Self { at, from: vec![], kind: 0, keys: vec![], text: String::new(), uri: String::new(), path: String::new(), args: String::new(), dir: String::new(), elevation: 0, running: 0, window: 0, app: String::new(), exact: false, alone: false, warned: false };
        let Some(m) = m else { return d };
        (d.from, d.app, d.exact, d.alone) = (m.from.clone(), m.app.clone(), m.exact, m.alone);
        match m.to.clone() {
            To::Keys(k) if k == [DISABLED] => d.kind = DISABLE,
            To::Keys(k) => d.keys = k,
            To::Text(t) => (d.kind, d.text) = (1, t.replace("\r\n", "\n")),
            To::Program { path, args, dir, elevation, running, window } => {
                (d.kind, d.path, d.args, d.dir, d.elevation, d.running, d.window) = (2, path, args, dir, elevation, running, window)
            }
            To::Uri(u) => (d.kind, d.uri) = (3, u),
        }
        d
    }
    pub fn mapping(&self) -> Mapping {
        let single = self.from.len() == 1;
        let to = match self.kind {
            0 => To::Keys(store::canon(&self.keys)),
            // The file keeps lines as Windows writes them.
            1 => To::Text(self.text.replace('\n', "\r\n")),
            2 => To::Program { path: self.path.trim().into(), args: self.args.clone(), dir: self.dir.trim().into(), elevation: self.elevation, running: self.running, window: self.window },
            3 => To::Uri(self.uri.trim().into()),
            _ => To::Keys(vec![DISABLED]),
        };
        Mapping {
            from: store::canon(&self.from),
            to,
            app: if single { String::new() } else { self.app.trim().to_lowercase() },
            exact: !single && self.exact,
            // Only keys and shortcuts can wait for the key to be released alone.
            alone: single && self.alone && matches!(self.kind, 0 | DISABLE),
        }
    }
}

fn message(p: Problem) -> &'static str {
    use Problem::*;
    match p {
        NoKeys => tr("Choose the key or shortcut to remap.", "Elige la tecla o el atajo que quieres reasignar."),
        NoTarget => tr("Choose the key or shortcut it will send.", "Elige la tecla o el atajo que enviará."),
        ModifiersOnly => tr("A shortcut needs a key besides Ctrl, Alt, Shift and Win.", "Un atajo necesita una tecla además de Ctrl, Alt, Mayús y Win."),
        NoModifier => tr("A shortcut must use Ctrl, Alt, Shift or Win.", "Un atajo debe usar Ctrl, Alt, Mayús o Win."),
        RepeatedModifier => tr("The shortcut has the same modifier twice.", "El atajo tiene dos veces el mismo modificador."),
        TooLong => tr("A shortcut can have two keys at most after its modifiers.", "Un atajo admite como mucho dos teclas además de los modificadores."),
        DisableInShortcut => tr("«Disable» cannot be part of a shortcut.", "«Disable» no puede formar parte de un atajo."),
        WinL => tr("Win + L is reserved by Windows.", "Win + L está reservado por Windows."),
        CtrlAltDel => tr("Ctrl + Alt + Del is reserved by Windows.", "Ctrl + Alt + Supr está reservado por Windows."),
        Duplicate => tr("This key or shortcut is already remapped.", "Esta tecla o atajo ya está reasignado."),
        ConflictingModifier => tr("It collides with a mapping that uses another side of the same modifier.", "Choca con otra asignación que usa otro lado del mismo modificador."),
        Itself => tr("A key or shortcut cannot be remapped to itself.", "No se puede reasignar una tecla o atajo a sí mismo."),
        NoText => tr("Write the text to insert.", "Escribe el texto que se insertará."),
        NoUri => tr("Write the address to open.", "Escribe la dirección que se abrirá."),
        NoProgram => tr("Write the path of the program.", "Escribe la ruta del programa."),
        NeedsShortcut => tr("Programs and addresses need a shortcut, not a single key.", "Los programas y direcciones necesitan un atajo, no una sola tecla."),
    }
}

pub(super) fn show(codes: &[u32]) -> String {
    codes.iter().map(|&k| names::name(k)).collect::<Vec<_>>().join(" + ")
}
fn describe(to: &To) -> String {
    match to {
        To::Keys(k) if k[..] == [DISABLED] => tr("Nothing (disabled)", "Nada (desactivada)").into(),
        To::Keys(k) => show(k),
        To::Text(t) => format!("{} «{}»", tr("Text", "Texto"), t.replace(['\r', '\n'], " ")),
        To::Program { path, args, .. } => format!("{} {path} {args}", tr("Open", "Abrir")),
        To::Uri(u) => format!("{} {u}", tr("Open", "Abrir")),
    }
}

/// Icon buttons are told apart by assistive programs, and by the tests, by their name.
fn name_last(ui: &mut Ui, what: &str, of: &str) {
    if let Some(n) = ui.nodes.last_mut() {
        n.name = format!("{what} {of}");
    }
}

fn new_id() -> String {
    unsafe { CoCreateGuid() }.map(|g| format!("{g:?}").to_lowercase()).unwrap_or_default()
}

pub struct Editor {
    root: PathBuf,
    profile: String,
    pub(super) entries: Vec<Entry>,
    pub(super) draft: Option<Draft>,
    pub(super) error: Option<String>,
    keys: Vec<(u32, String)>,
    recording: Option<Target>,
    hook: Option<HHOOK>,
    /// While it is set, the engine leaves the keys alone.
    aside: HANDLE,
    /// The entry whose deletion is being asked about.
    deleting: Option<usize>,
    /// `SortOrder`: 0 as they were added, 1 from A to Z, 2 from Z to A.
    pub(super) sort: i64,
}

impl Editor {
    pub fn new(root: PathBuf, private: bool) -> Self {
        let name = sys::wide(&editor_event(private));
        let aside = unsafe { CreateEventW(None, true, false, PCWSTR(name.as_ptr())) }.unwrap_or_default();
        let mut e = Self { root, profile: String::new(), entries: vec![], draft: None, error: None, keys: names::list(), recording: None, hook: None, aside, deleting: None, sort: 0 };
        e.reload();
        e
    }
    #[cfg(test)]
    pub(super) fn edit_first(&mut self) {
        self.draft = Some(Draft::new(Some(0), Some(&self.entries[0].m)));
    }
    fn paths(&self) -> (PathBuf, PathBuf) {
        let dir = self.root.join(KEY);
        (dir.join(format!("{}.json", self.profile)), dir.join("editorSettings.json"))
    }
    fn reload(&mut self) {
        let settings = Store::read(&self.root.join(KEY).join("settings.json")).unwrap_or(Value::Null);
        self.profile = settings["properties"]["activeConfiguration"]["value"].as_str().unwrap_or("default").into();
        let (file, editor) = self.paths();
        match (Store::read(&file), Store::read(&editor)) {
            (Ok(f), Ok(e)) => {
                self.entries = store::load(&f, &e, &self.profile, new_id);
                self.sort = e["SortOrder"].as_i64().unwrap_or(0);
            }
            // Being written or broken: keep what is shown.
            (Err(e), _) | (_, Err(e)) => self.error = Some(e.to_string()),
        }
    }
    /// The mappings of single keys or the shortcuts, in the order chosen: by their keys, then by their program.
    pub(super) fn sorted(&self, single: bool) -> Vec<usize> {
        let mut group: Vec<usize> = (0..self.entries.len()).filter(|&i| self.entries[i].m.single() == single).collect();
        if matches!(self.sort, 1 | 2) {
            group.sort_by_cached_key(|&i| {
                let m = &self.entries[i].m;
                (m.from.iter().map(|&k| names::name(k).to_lowercase()).collect::<Vec<_>>(), m.app.to_lowercase())
            });
        }
        if self.sort == 2 {
            group.reverse();
        }
        group
    }
    /// Writes both files. A file that cannot be read is left as it is.
    fn save(&mut self) {
        let (file, editor) = self.paths();
        let r = Store::read(&file).and_then(|mut f| {
            let mut e = Store::read(&editor)?;
            store::save_editor(&mut self.entries, &mut e, &self.profile, new_id);
            store::save_config(&self.entries, &mut f);
            Store::write(&file, &f)?;
            Store::write(&editor, &e)
        });
        self.error = r.as_ref().err().map(ToString::to_string);
        log_err("save the keyboard configuration", r);
    }

    fn record(&mut self, target: Target) {
        self.stop();
        let _ = unsafe { SetEvent(self.aside) };
        RECORDER.set(Some(Recorder::default()));
        // Installed last, it sees the keys before anything else does.
        self.hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(sys::instance()), 0) }.ok();
        self.recording = Some(target);
    }
    fn stop(&mut self) {
        if let Some(h) = self.hook.take() {
            let _ = unsafe { UnhookWindowsHookEx(h) };
        }
        if self.recording.take().is_some() {
            RECORDER.set(None);
            let _ = unsafe { ResetEvent(self.aside) };
        }
    }
    /// Takes what has been recorded so far.
    fn follow(&mut self) {
        let Some(target) = self.recording else { return };
        let Some((codes, done)) = RECORDER.with_borrow(|r| r.as_ref().map(|r| (r.codes(), r.done))) else { return };
        if let Some(d) = &mut self.draft
            && !codes.is_empty()
        {
            match target {
                Target::From => d.from = codes,
                Target::To => d.keys = codes,
            }
            d.warned = false;
        }
        if done {
            self.stop();
        }
    }

    /// Returns the problem that stops the draft from being saved.
    pub(super) fn accept(&mut self) -> Option<Problem> {
        let d = self.draft.as_mut()?;
        let m = d.mapping();
        if let Err(p) = store::validate(&m, &self.entries, d.at) {
            return Some(p);
        }
        let mut entries = self.entries.clone();
        match d.at {
            // It keeps its identity in the editor's settings.
            Some(i) => entries[i].m = m,
            None => entries.push(Entry { m, active: true, ids: vec![] }),
        }
        let before = store::orphans(&self.entries);
        if !d.warned && store::orphans(&entries).iter().any(|k| !before.contains(k)) {
            d.warned = true;
            return None;
        }
        self.entries = entries;
        self.draft = None;
        self.save();
        None
    }

    fn keys_card(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, target: Target) -> f32 {
        let recording = self.recording == Some(target);
        let Some(d) = &mut self.draft else { return 0. };
        let codes = if target == Target::From { &mut d.from } else { &mut d.keys };
        const BOX: f32 = 150.;
        let per_row = ((w - 2. * PAD + 8.) / (BOX + 8.)).floor().max(1.) as usize;
        // One more for the button that adds a key.
        let rows = (codes.len() + 1).div_ceil(per_row);
        let r = rect(x, y, w, 52. + rows as f32 * (ROW + 6.) + 6.);
        ui.card(r);
        ui.say(title, STRONG, x + PAD, y + 22., w - 2. * PAD - 160., ui.th.ink);
        let label = if recording { tr("Press the keys…", "Pulsa las teclas…") } else { tr("Record", "Grabar") };
        let mut start = false;
        let mut stop = false;
        let width = ui.button_width(label, Some('\u{E7C8}')).max(130.);
        let kind = if recording { Kind::Accent } else { Kind::Standard };
        if ui.button(ui.id((title, "record")), rect(r.right() - PAD - width, y + 8., width, ROW), label, Some('\u{E7C8}'), kind, true) {
            (start, stop) = (!recording, recording);
        }
        let mut list = self.keys.clone();
        list.extend(codes.iter().filter(|k| !self.keys.iter().any(|(c, _)| c == *k)).map(|&k| (k, names::name(k))));
        let options: Vec<&str> = list.iter().map(|(_, n)| n.as_str()).collect();
        let at = |i: usize| rect(x + PAD + (i % per_row) as f32 * (BOX + 8.), y + 46. + (i / per_row) as f32 * (ROW + 6.), BOX, ROW);
        let mut changed = None;
        for (i, code) in codes.iter().enumerate() {
            let b = at(i);
            if let Some(n) = ui.dropdown(ui.id((title, i)), rect(b.x, b.y, b.w - 30., b.h), &options, list.iter().position(|(k, _)| k == code), true) {
                changed = Some((i, Some(list[n].0)));
            }
            if ui.button(ui.id((title, "remove", i)), rect(b.right() - 28., b.y, 28., b.h), "", Some('\u{E711}'), Kind::Subtle, true) {
                changed = Some((i, None));
            }
        }
        if codes.len() < 6 {
            let b = at(codes.len());
            let add = tr("Add key", "Añadir tecla");
            if let Some(n) = ui.dropdown(ui.id((title, "add")), b, &options, None, true) {
                codes.push(list[n].0);
                d.warned = false;
            } else if !ui.is_open(ui.id((title, "add"))) {
                ui.say(add, BODY, b.x + 12., b.cy(), b.w - 40., ui.th.ink2);
            }
        }
        match changed {
            Some((i, Some(k))) => codes[i] = k,
            Some((i, None)) => drop(codes.remove(i)),
            None => {}
        }
        if changed.is_some() {
            d.warned = false;
        }
        if start {
            self.record(target);
        }
        if stop {
            self.stop();
        }
        r.h + 6.
    }

    /// A title over a box of text.
    fn field(ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, value: &mut String, lines: bool) -> f32 {
        let h = if lines { 92. } else { ROW };
        let r = rect(x, y, w, h + 42.);
        ui.card(r);
        ui.say(title, BODY, x + PAD, y + 18., w - 2. * PAD, ui.th.ink);
        ui.label = (title.to_string(), String::new());
        if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(ui.id(title), rect(x + PAD, y + 32., w - 2. * PAD, h), value, BoxOpts { lines, ..Default::default() }) {
            *value = s;
        }
        ui.label = Default::default();
        r.h + 6.
    }

    fn choice(ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, options: &[&str], value: usize) -> (f32, Option<usize>) {
        let control = ui.dropdown_width(options);
        let row = Row { icon: None, title, desc: "", control, enabled: true };
        let r = rect(x, y, w, ui.row_height(w, &row, 48.));
        ui.card(r);
        let at = ui.row(r, &row);
        let picked = ui.dropdown(ui.id(title), at, options, Some(value.min(options.len() - 1)), true);
        ui.label = Default::default();
        (r.h + 6., picked)
    }

    fn switch(ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, desc: &str, on: &mut bool) -> f32 {
        let row = Row { icon: None, title, desc, control: 40., enabled: true };
        let r = rect(x, y, w, ui.row_height(w, &row, 48.));
        ui.card(r);
        let at = ui.row(r, &row);
        if ui.toggle(ui.id(title), at.right(), at.cy(), *on, true) {
            *on = !*on;
        }
        ui.label = Default::default();
        r.h + 6.
    }

    fn edit(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let Some(d) = &self.draft else { return y };
        let title = if d.at.is_some() { tr("Edit mapping", "Editar asignación") } else { tr("New mapping", "Nueva asignación") };
        ui.heading(title, TITLE, x, y + 14., w);
        y += 40.;
        y += self.keys_card(ui, x, y, w, tr("When I press", "Al pulsar"), Target::From);
        let kinds: [&str; KINDS] = [tr("Send a key or shortcut", "Enviar una tecla o atajo"), tr("Write a text", "Escribir un texto"), tr("Open a program", "Abrir un programa"), tr("Open an address", "Abrir una dirección"), tr("Do nothing", "No hacer nada")];
        let Some(d) = &mut self.draft else { return y };
        let (h, picked) = Self::choice(ui, x, y, w, tr("Then", "Entonces"), &kinds, d.kind);
        y += h;
        if let Some(k) = picked {
            (d.kind, d.warned) = (k, false);
        }
        match d.kind {
            0 => y += self.keys_card(ui, x, y, w, tr("Send", "Enviar"), Target::To),
            1 => y += Self::field(ui, x, y, w, tr("Text", "Texto"), &mut d.text, true),
            2 => {
                y += Self::field(ui, x, y, w, tr("Program", "Programa"), &mut d.path, false);
                y += Self::field(ui, x, y, w, tr("Arguments", "Argumentos"), &mut d.args, false);
                y += Self::field(ui, x, y, w, tr("Start in", "Iniciar en"), &mut d.dir, false);
                let lists: [(&str, [&str; 6], usize, &mut i64); 3] = [
                    (tr("Run as", "Ejecutar como"), [tr("Normal", "Normal"), tr("Administrator", "Administrador"), tr("Another user", "Otro usuario"), "", "", ""], 3, &mut d.elevation),
                    (tr("If it is already running", "Si ya está abierto"), [tr("Show it", "Mostrarlo"), tr("Start another", "Abrir otro"), tr("Do nothing", "No hacer nada"), tr("Close it", "Cerrarlo"), tr("End task", "Finalizar tarea"), tr("Close, or end task", "Cerrar o finalizar")], 6, &mut d.running),
                    (tr("Window", "Ventana"), [tr("Normal", "Normal"), tr("Hidden", "Oculta"), tr("Minimized", "Minimizada"), tr("Maximized", "Maximizada"), "", ""], 4, &mut d.window),
                ];
                for (title, options, n, value) in lists {
                    let (h, picked) = Self::choice(ui, x, y, w, title, &options[..n], (*value).max(0) as usize);
                    y += h;
                    if let Some(v) = picked {
                        *value = v as i64;
                    }
                }
            }
            3 => y += Self::field(ui, x, y, w, tr("Address", "Dirección"), &mut d.uri, false),
            _ => {}
        }
        let Some(d) = &mut self.draft else { return y };
        if d.from.len() > 1 {
            y += Self::field(ui, x, y, w, tr("Only in this program (for example notepad.exe); empty for all", "Solo en este programa (por ejemplo notepad.exe); vacío para todos"), &mut d.app, false);
            y += Self::switch(ui, x, y, w, tr("Exact match", "Coincidencia exacta"), tr("Do not apply it while other keys are held too.", "No aplicarlo si además hay otras teclas pulsadas."), &mut d.exact);
        } else if matches!(d.kind, 0 | DISABLE) {
            y += Self::switch(ui, x, y, w, tr("Only when pressed alone", "Solo al pulsarla sola"), tr("Combined with other keys it keeps its own meaning.", "Combinada con otras teclas mantiene su función."), &mut d.alone);
        }
        let problem = store::validate(&d.mapping(), &self.entries, d.at).err();
        // What is not filled in yet is only reported when saving.
        let pending = matches!(problem, Some(Problem::NoKeys | Problem::NoTarget | Problem::NoText | Problem::NoUri | Problem::NoProgram));
        let told = self.error.clone().or_else(|| problem.filter(|_| !pending).map(|p| message(p).to_string()));
        if let Some(text) = told {
            y += ui.info(x, y, w, Tone::Bad, &text) + 6.;
        } else if d.warned {
            let mut after = self.entries.clone();
            let entry = Entry { m: d.mapping(), active: true, ids: vec![] };
            match d.at {
                Some(i) => after[i] = entry,
                None => after.push(entry),
            }
            let text = format!("{} {}. {}", tr("Nothing will produce these keys any more:", "Ya nada producirá estas teclas:"), store::orphans(&after).iter().map(|&k| names::name(k)).collect::<Vec<_>>().join(", "), tr("Press Save again to accept it.", "Pulsa Guardar otra vez para aceptarlo."));
            y += ui.info(x, y, w, Tone::Warn, &text) + 6.;
        }
        let (save, cancel) = (tr("Save", "Guardar"), tr("Cancel", "Cancelar"));
        let sw = ui.button_width(save, None).max(96.);
        let cw = ui.button_width(cancel, None).max(96.);
        let done = ui.button(ui.id("save"), rect(x, y + 6., sw, ROW), save, None, Kind::Accent, true);
        if ui.button(ui.id("cancel"), rect(x + sw + 8., y + 6., cw, ROW), cancel, None, Kind::Standard, true) {
            self.stop();
            (self.draft, self.error) = (None, None);
        } else if done {
            self.stop();
            self.error = self.accept().map(|p| message(p).to_string());
        }
        y + 6. + ROW
    }

    fn sort_button(&mut self, ui: &mut Ui, at: Rect) {
        let (owner, name) = (ui.id("sort"), tr("Sort mappings", "Ordenar asignaciones"));
        if ui.button(owner, at, "", Some('\u{E8CB}'), Kind::Subtle, true) {
            ui.open(owner, true);
        }
        if let Some(n) = ui.nodes.last_mut() {
            n.name = name.into();
        }
        ui.tip(owner, name);
        let options = [tr("In the order added", "En el orden en que se añadieron"), tr("From A to Z", "De la A a la Z"), tr("From Z to A", "De la Z a la A")];
        let now = self.sort;
        let chosen = ui.popup(owner, |ui, _| {
            let width = options.iter().map(|o| ui.measure(o, BODY)).fold(120., f32::max) + 56.;
            let list = ui.place(at, width, 3. * 36. + 8.);
            ui.node(id_of(owner, "face"), list, Role::Handle, "", true, 0);
            ui.fill(list, 8., ui.th.flyout);
            ui.stroke(list, 8., ui.th.flyout_line, 1.);
            let mut chosen = None;
            for (n, o) in options.iter().enumerate() {
                let r = rect(list.x + 4., list.y + 4. + n as f32 * 36., list.w - 8., 36.);
                if ui.list_item(id_of(owner, n), r, (now == n as i64).then_some('\u{E73E}'), o, false, owner) {
                    chosen = Some(n as i64);
                }
            }
            chosen
        });
        if let Some(Some(n)) = chosen {
            self.sort = n;
            let saved = Store::update(&self.paths().1, |e| e["SortOrder"] = n.into());
            self.error = saved.as_ref().err().map(ToString::to_string);
            log_err("save the order of the mappings", saved);
            ui.close_popup();
        }
    }

    fn list(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        ui.heading("Keyboard Manager", TITLE, x, y + 14., w - 200.);
        let add = tr("Add mapping", "Añadir asignación");
        let aw = ui.button_width(add, Some('\u{E710}'));
        if ui.button(ui.id("add"), rect(x + w - aw, y, aw, ROW), add, Some('\u{E710}'), Kind::Accent, true) {
            (self.draft, self.error) = (Some(Draft::new(None, None)), None);
        }
        if self.entries.len() > 1 {
            self.sort_button(ui, rect(x + w - aw - 40., y, 32., ROW));
        }
        y += 40.;
        if let Some(e) = &self.error {
            y += ui.info(x, y, w, Tone::Bad, e) + 8.;
        }
        let orphans = store::orphans(&self.entries);
        if !orphans.is_empty() {
            let text = format!("{} {}", tr("No mapping produces these keys, so they cannot be typed:", "Ninguna asignación produce estas teclas, así que no se pueden escribir:"), orphans.iter().map(|&k| names::name(k)).collect::<Vec<_>>().join(", "));
            y += ui.info(x, y, w, Tone::Warn, &text) + 8.;
        }
        if self.entries.is_empty() {
            y += ui.paragraph(tr("Nothing is remapped yet.", "Todavía no hay nada reasignado."), BODY, x, y + 8., w, ui.th.ink2) + 16.;
        }
        let (mut toggle, mut open) = (None, None);
        for (title, single) in [(tr("Keys", "Teclas"), true), (tr("Shortcuts", "Atajos"), false)] {
            let group = self.sorted(single);
            if group.is_empty() {
                continue;
            }
            ui.heading(title, HEADING, x, y + 14., w);
            y += 32.;
            for i in group {
                let e = &self.entries[i];
                let from = show(&e.m.from);
                let mut note = describe(&e.m.to);
                let mut extra = vec![];
                if !e.m.app.is_empty() {
                    extra.push(format!("{} {}", tr("only in", "solo en"), e.m.app));
                }
                if e.m.alone {
                    extra.push(tr("when pressed alone", "al pulsarla sola").into());
                }
                if e.m.exact {
                    extra.push(tr("exact match", "coincidencia exacta").into());
                }
                if !extra.is_empty() {
                    note = format!("{note}  ({})", extra.join(", "));
                }
                let row = Row { icon: None, title: &from, desc: &note, control: 120., enabled: e.active };
                let r = rect(x, y, w, ui.row_height(w, &row, 52.));
                ui.card(r);
                let at = ui.row(r, &row);
                let on = e.active;
                ui.scope(i, |ui| {
                    if ui.toggle(ui.id(("on", &from)), at.x + 40., at.cy(), on, true) {
                        toggle = Some(i);
                    }
                    if ui.button(ui.id("edit"), rect(at.x + 48., at.y, 32., at.h), "", Some('\u{E70F}'), Kind::Subtle, true) {
                        open = Some(i);
                    }
                    name_last(ui, tr("Edit", "Editar"), &from);
                    if ui.button(ui.id("delete"), rect(at.x + 84., at.y, 32., at.h), "", Some('\u{E74D}'), Kind::Subtle, true) {
                        self.deleting = Some(i);
                        ui.open(id_of(2, "delete"), false);
                    }
                    name_last(ui, tr("Delete", "Eliminar"), &from);
                });
                ui.label = Default::default();
                y += r.h + 4.;
            }
        }
        if let Some(i) = open {
            (self.draft, self.error) = (Some(Draft::new(Some(i), Some(&self.entries[i].m))), None);
        }
        if let Some(i) = toggle {
            let e = &self.entries[i];
            match store::validate(&e.m, &self.entries, Some(i)) {
                Err(p) if !e.active => self.error = Some(message(p).into()),
                _ => {
                    self.entries[i].active ^= true;
                    self.save();
                }
            }
        }
        y
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        self.stop();
        if !self.aside.is_invalid() {
            let _ = unsafe { CloseHandle(self.aside) };
        }
    }
}

impl View for Editor {
    fn view(&mut self, ui: &mut Ui) {
        self.follow();
        let (w, h) = ui.size;
        ui.icon('\u{E92E}', 16., 24., window::CAPTION / 2., ui.th.accent);
        ui.say("ToysRust", STRONG, 42., window::CAPTION / 2., 200., ui.th.ink);
        let panel = rect(8., window::CAPTION, w - 16., h - window::CAPTION - 8.);
        ui.card(panel);
        let page = if self.draft.is_some() { "edit" } else { "list" };
        ui.scroll_area(ui.id(page), panel.inset(1., 1.), |ui, top| {
            let cw = (panel.w - 48.).min(820.);
            let x = panel.x + (panel.w - cw) / 2.;
            let y = if self.draft.is_some() { self.edit(ui, x, top + 16., cw) } else { self.list(ui, x, top + 16., cw) };
            y + 24.
        });
        if let Some(i) = self.deleting {
            let text = format!("{}\n{}", tr("Are you sure you want to delete this entry?", "¿Seguro que quieres eliminar esta entrada?"), self.entries.get(i).map_or(String::new(), |e| show(&e.m.from)));
            if let Some(yes) = ask(ui, id_of(2, "delete"), tr("Delete", "Eliminar"), &text, tr("Yes", "Sí"), tr("No", "No")) {
                self.deleting = None;
                if yes && i < self.entries.len() {
                    self.entries.remove(i);
                    self.save();
                }
            }
        }
        ui.caption_buttons();
    }

    fn notice(&mut self, _ui: &mut Ui, n: Notice) {
        match n {
            Notice::Closing | Notice::Active(false) => self.stop(),
            // Something else may have written the files.
            Notice::Signal | Notice::Active(true) if self.draft.is_none() && self.deleting.is_none() => {
                self.error = None;
                self.reload();
            }
            _ => {}
        }
    }
}
