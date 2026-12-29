//! The window of Hosts File Editor. Every change is saved at once, as PowerToys' does.
use super::{hosts::{self, Entry, Settings}, *};
use crate::settings::{Props, Store};
use std::{fs, io, path::PathBuf, time::SystemTime};
use windows::Win32::{
    Storage::FileSystem::{FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindFirstChangeNotificationW},
    System::SystemInformation::GetLocalTime,
    UI::Shell::ShellExecuteW,
};

struct Draft {
    /// The entry being changed; None adds one.
    at: Option<usize>,
    entry: Entry,
}

pub(super) struct HostsWindow {
    root: PathBuf,
    private: bool,
    path: PathBuf,
    settings: Settings,
    entries: Vec<Entry>,
    repeated: Vec<bool>,
    other: String,
    /// What the file held when it was last read or written.
    known: Vec<u8>,
    elevated: bool,
    backed_up: bool,
    error: Option<String>,
    warn: bool,
    filters: [String; 3],
    /// 0 all, 1 active, 2 inactive.
    state: usize,
    only_repeated: bool,
    draft: Option<Draft>,
    deleting: Option<usize>,
    additional: Option<String>,
}

fn settings_of(root: &std::path::Path) -> Settings {
    let doc = Store::read(&Store { root: root.to_path_buf() }.module_path("Hosts")).unwrap_or_default();
    Settings::read(&Props(&doc))
}

fn stamp() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:04}{:02}{:02}{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

impl HostsWindow {
    pub(super) fn new(path: PathBuf, root: PathBuf, private: bool) -> Self {
        let settings = settings_of(&root);
        let mut w = Self {
            warn: settings.warning, settings, root, private, path,
            entries: vec![], repeated: vec![], other: String::new(), known: vec![],
            elevated: sys::elevated(), backed_up: false, error: None, filters: Default::default(), state: 0, only_repeated: false,
            draft: None, deleting: None, additional: None,
        };
        w.load();
        w
    }

    fn load(&mut self) {
        self.known = match fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
            Err(e) => return self.error = Some(format!("{}: {e}", tr("The hosts file could not be read", "No se pudo leer el archivo hosts"))),
        };
        (self.entries, self.other) = hosts::read(&String::from_utf8_lossy(&self.known));
        self.check();
        // What was on screen may not be there any more.
        (self.draft, self.deleting, self.additional) = (None, None, None);
    }

    fn check(&mut self) {
        self.repeated = hosts::duplicates(&self.entries, self.settings.loopback_duplicates);
    }

    fn save(&mut self) {
        self.check();
        if hosts::read_only(&self.path) {
            return self.error = Some(tr("The hosts file cannot be saved because it is read-only.", "No se puede guardar el archivo hosts porque es de solo lectura.").into());
        }
        let text = hosts::write_text(&self.other, &self.entries, &self.settings);
        // Without its backup the file is not touched, as in PowerToys.
        let backed_up = if self.backed_up { Ok(true) } else { hosts::back_up(&self.path, &self.settings, &stamp()) };
        let saved = backed_up.and_then(|done| {
            self.backed_up = done;
            hosts::save(&self.path, &text, self.settings.bom)
        });
        self.error = saved.err().map(|e| match e.kind() {
            io::ErrorKind::PermissionDenied if !self.elevated => tr("The hosts file cannot be saved because the program isn't running as administrator.", "No se puede guardar el archivo hosts porque el programa no se ejecuta como administrador.").into(),
            _ => format!("{}: {e}", tr("Unable to save the hosts file", "No se pudo guardar el archivo hosts")),
        });
        if self.error.is_none() {
            self.known = fs::read(&self.path).unwrap_or_default();
        }
    }

    /// The positions of the entries the filters let through.
    fn shown(&self) -> Vec<usize> {
        let [a, h, c] = self.filters.each_ref().map(|f| f.to_lowercase());
        let has = |text: &str, f: &str| f.trim().is_empty() || text.to_lowercase().contains(f);
        (0..self.entries.len()).filter(|&i| {
            let e = &self.entries[i];
            has(&e.address, &a) && has(&e.hosts, &h) && has(&e.comment, &c)
                && (self.state == 0 || e.active == (self.state == 1)) && (!self.only_repeated || self.repeated[i])
        }).collect()
    }

    fn filtered(&self) -> bool {
        self.state != 0 || self.only_repeated || self.filters.iter().any(|f| !f.trim().is_empty())
    }

    fn toolbar(&mut self, ui: &mut Ui, mut y: f32) -> f32 {
        let w = ui.size.0;
        let mut x = 16.;
        if tool(ui, id_of(1, "new"), &mut x, y, tr("New entry", "Nueva entrada"), '\u{E710}', true) {
            self.draft = Some(Draft { at: None, entry: Entry { active: true, ..Default::default() } });
            ui.open(id_of(2, "entry"), false);
        }
        if tool(ui, id_of(1, "other"), &mut x, y, tr("Additional lines", "Líneas adicionales"), '\u{E8A5}', true) {
            self.additional = Some(self.other.replace("\r\n", "\n"));
            ui.open(id_of(2, "additional"), false);
        }
        if tool(ui, id_of(1, "notepad"), &mut x, y, tr("Open in Notepad", "Abrir en el Bloc de notas"), '\u{E70F}', true) {
            let args = sys::wide(&format!("\"{}\"", self.path.display()));
            unsafe { ShellExecuteW(None, w!("open"), w!("notepad.exe"), PCWSTR(args.as_ptr()), None, SW_SHOWNORMAL) };
        }
        if !self.elevated && tool(ui, id_of(1, "elevate"), &mut x, y, tr("Run as administrator", "Ejecutar como administrador"), '\u{E7EF}', true) {
            ui.close |= start(Editor::Hosts, &self.root, self.private, true, None);
        }
        y += ROW + 8.;

        let fixed = 120. + 2. * (ROW + 6.);
        let each = ((w - 32. - fixed - 18.) / 3.).max(80.);
        let names = [tr("Address", "Dirección"), tr("Host names", "Nombres de host"), tr("Comment", "Comentario")];
        for (n, name) in names.into_iter().enumerate() {
            let r = rect(16. + n as f32 * (each + 6.), y, each, ROW);
            let typed = named(ui, &format!("{} {name}", tr("Filter by", "Filtrar por")), |ui| ui.text_box(id_of(3, n), r, &self.filters[n], BoxOpts { placeholder: name, ..Default::default() }));
            if let Typed::Changed(s) | Typed::Done(s) = typed
                && self.filters[n] != s
            {
                self.filters[n] = s;
                ui.wake_at(ui.now);
            }
        }
        let x = 16. + 3. * (each + 6.);
                let states = [tr("All", "Todas"), tr("Active", "Activas"), tr("Inactive", "Inactivas")];
        if let Some(n) = named(ui, tr("State", "Estado"), |ui| ui.dropdown(id_of(3, "state"), rect(x, y, 120., ROW), &states, Some(self.state), true)) {
            self.state = n;
        }
        let kind = if self.only_repeated { Kind::Accent } else { Kind::Standard };
        if small(ui, id_of(3, "repeated"), (x + 126., y), tr("Show only duplicates", "Mostrar solo duplicados"), '\u{E8C8}', kind, true) {
            self.only_repeated = !self.only_repeated;
        }
        if small(ui, id_of(3, "clear"), (x + 126. + ROW + 6., y), tr("Clear filters", "Borrar filtros"), '\u{E894}', Kind::Subtle, self.filtered()) {
            (self.filters, self.state, self.only_repeated) = Default::default();
            (0..3).for_each(|n| ui.reset_text(id_of(3, n)));
        }
        y + ROW + 8.
    }

    fn row(&mut self, ui: &mut Ui, i: usize, y: f32, place: (usize, &[usize])) {
        let w = ui.size.0 - 32.;
        let (n, shown) = place;
        let e = self.entries[i].clone();
        ui.card(rect(16., y, w, 52.));
        ui.scope(("entry", i), |ui| {
            if named(ui, &format!("{} {}", tr("Active", "Activa"), e.hosts), |ui| ui.toggle(ui.id("active"), 68., y + 26., e.active, true)) {
                self.entries[i].active = !e.active;
                self.save();
            }
            let buttons = 16. + w - 8. - 4. * ROW;
            let text = (buttons - 8. - 80.).max(60.);
            let ink = if e.active { ui.th.ink } else { ui.th.ink3 };
            let repeated = self.repeated[i];
            let below = !e.comment.is_empty() || repeated;
            let first = if below { y + 17. } else { y + 26. };
            let address = 150f32.min(text * 0.4);
            ui.say(&e.address, STRONG, 80., first, address - 8., ink);
            ui.say(&e.hosts, BODY, 80. + address, first, text - address, ink);
            if below {
                let mut x = 80.;
                if repeated {
                    let color = ui.tone(Tone::Warn);
                    x = ui.pill(x, y + 37., tr("Duplicated", "Duplicada"), Some(color), false).right() + 8.;
                }
                ui.say(&e.comment, CAPTION, x, y + 37., buttons - x - 8., ui.th.ink2);
            }
            let free = !self.filtered();
            for (k, (name, glyph, enabled)) in [
                (tr("Move up", "Subir"), '\u{E70E}', free && n > 0),
                (tr("Move down", "Bajar"), '\u{E70D}', free && n + 1 < shown.len()),
                (tr("Edit", "Editar"), '\u{E70F}', true),
                (tr("Delete", "Eliminar"), '\u{E74D}', true),
            ].into_iter().enumerate() {
                if !small(ui, ui.id(k), (buttons + k as f32 * ROW, y + 10.), name, glyph, Kind::Subtle, enabled) {
                    continue;
                }
                match k {
                    0 | 1 => {
                        self.entries.swap(i, if k == 0 { i - 1 } else { i + 1 });
                        self.save();
                    }
                    2 => {
                        self.draft = Some(Draft { at: Some(i), entry: e.clone() });
                        ui.open(id_of(2, "entry"), false);
                    }
                    _ => {
                        self.deleting = Some(i);
                        ui.open(id_of(2, "delete"), false);
                    }
                }
            }
        });
    }

    fn entry_dialog(&mut self, ui: &mut Ui) {
        let Some(mut d) = self.draft.take() else { return };
        let owner = id_of(2, "entry");
        let title = if d.at.is_some() { tr("Edit entry", "Editar entrada") } else { tr("New entry", "Nueva entrada") };
        let e = &d.entry;
        let ok = Entry::new(&e.address, &e.hosts, &e.comment, e.active).valid();
        let buttons = [(tr("Save", "Guardar"), Kind::Accent, ok), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
        let hit = ui.dialog(owner, title, 480., 230., &buttons, |ui, r| {
            let entry = &mut d.entry;
            let fields = [
                (tr("IP address", "Dirección IP"), &mut entry.address),
                (tr("Host names, separated by spaces (9 at most)", "Nombres de host, separados por espacios (9 como mucho)"), &mut entry.hosts),
                (tr("Comment", "Comentario"), &mut entry.comment),
            ];
            for (n, (name, value)) in fields.into_iter().enumerate() {
                let y = r.y + n as f32 * 58.;
                ui.say(name, CAPTION, r.x, y + 8., r.w, ui.th.ink2);
                let typed = named(ui, name, |ui| ui.text_box(id_of(owner, ("field", n)), rect(r.x, y + 18., r.w, ROW), value, BoxOpts::default()));
                if let Typed::Changed(s) | Typed::Done(s) = typed
                    && *value != s
                {
                    *value = s;
                    ui.wake_at(ui.now);
                }
            }
            let y = r.y + 196.;
            ui.say(tr("Active", "Activa"), BODY, r.x, y, r.w - 60., ui.th.ink);
            if named(ui, tr("Active", "Activa"), |ui| ui.toggle(id_of(owner, "active"), r.right(), y, entry.active, true)) {
                entry.active = !entry.active;
            }
        });
        if hit.is_none() && ui.is_open(owner) {
            return self.draft = Some(d);
        }
        if ui.is_open(owner) {
            ui.close_popup();
        }
        (0..3).for_each(|n| ui.reset_text(id_of(owner, ("field", n))));
        if hit == Some(0) {
            let e = Entry::new(&d.entry.address, &d.entry.hosts, &d.entry.comment, d.entry.active);
            match d.at {
                Some(i) => self.entries[i] = e,
                None => self.entries.push(e),
            }
            self.save();
        }
    }

    fn other_dialog(&mut self, ui: &mut Ui) {
        let Some(mut text) = self.additional.take() else { return };
        let owner = id_of(2, "additional");
        let buttons = [(tr("Save", "Guardar"), Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
        let (w, h) = (ui.size.0 - 80., ui.size.1 - 190.);
        let title = tr("Additional lines", "Líneas adicionales");
        let hit = ui.dialog(owner, title, w.min(760.), h.min(360.), &buttons, |ui, r| {
            let typed = named(ui, title, |ui| ui.text_box(id_of(owner, "text"), r, &text, BoxOpts { lines: true, mono: true, ..Default::default() }));
            if let Typed::Changed(s) | Typed::Done(s) = typed {
                text = s;
            }
        });
        if hit.is_none() && ui.is_open(owner) {
            return self.additional = Some(text);
        }
        if ui.is_open(owner) {
            ui.close_popup();
        }
        ui.reset_text(id_of(owner, "text"));
        if hit == Some(0) {
            self.other = text.replace('\n', "\r\n");
            self.save();
        }
    }
}

impl View for HostsWindow {
    fn view(&mut self, ui: &mut Ui) {
        let (w, h) = ui.size;
        let title = Editor::Hosts.title();
        let title = if self.elevated { format!("{}: {title}", tr("Administrator", "Administrador")) } else { title.to_string() };
        caption(ui, '\u{E774}', &title);
        let mut y = self.toolbar(ui, window::CAPTION);
        if !self.elevated {
            y += ui.info(16., y, w - 32., Tone::Warn, tr("Changes can only be saved when running as administrator.", "Los cambios solo se pueden guardar al ejecutar como administrador.")) + 6.;
        }
        if let Some(e) = self.error.clone() {
            y += ui.info(16., y, w - 32., Tone::Bad, &e) + 6.;
        }
        if hosts::read_only(&self.path) {
            let mut x = 16.;
            if tool(ui, id_of(1, "writable"), &mut x, y, tr("Make the file writable", "Permitir escribir en el archivo"), '\u{E785}', true) {
                match hosts::make_writable(&self.path) {
                    Ok(()) => self.save(),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            y += ROW + 6.;
        }
        let shown = self.shown();
        let area = rect(0., y, w, h - y - 8.);
        if shown.is_empty() {
            let text = if self.entries.is_empty() { tr("There are no entries.", "No hay entradas.") } else { tr("No entry matches the filters.", "Ninguna entrada coincide con los filtros.") };
            ui.centered(text, BODY, area, ui.th.ink2);
        } else {
            ui.scroll_area(id_of(1, "list"), area, |ui, top| {
                for (n, &i) in shown.iter().enumerate() {
                    let y = top + n as f32 * 56.;
                    // Only the rows in sight: some hosts files have thousands. An edit may drop rows.
                    if y + 56. > area.y && y < area.bottom() && i < self.entries.len() {
                        self.row(ui, i, y, (n, &shown));
                    }
                }
                top + shown.len() as f32 * 56.
            });
        }
        self.entry_dialog(ui);
        self.other_dialog(ui);
        if let Some(i) = self.deleting {
            let text = format!("{}\n{}", tr("Are you sure you want to delete this entry?", "¿Seguro que quieres eliminar esta entrada?"), self.entries.get(i).map_or("", |e| &e.hosts));
            if let Some(yes) = ask(ui, id_of(2, "delete"), tr("Delete", "Eliminar"), &text, tr("Yes", "Sí"), tr("No", "No")) {
                self.deleting = None;
                if yes && i < self.entries.len() {
                    self.entries.remove(i);
                    self.save();
                }
            }
        }
        if self.warn {
            let owner = id_of(2, "warning");
            ui.open(owner, false);
            let text = tr("Altering hosts file has direct real world impact of how this computer resolves domain names.", "Modificar el archivo hosts afecta directamente a cómo este equipo resuelve los nombres de dominio.");
            if let Some(yes) = ask(ui, owner, tr("Warning", "Advertencia"), text, tr("Accept", "Aceptar"), tr("Quit", "Salir")) {
                self.warn = false;
                ui.close |= !yes;
            }
        }
    }

    fn notice(&mut self, _ui: &mut Ui, n: Notice) {
        match n {
            Notice::Active(true) => {
                let s = settings_of(&self.root);
                if s != self.settings {
                    self.settings = s;
                    self.check();
                }
            }
            Notice::Signal if fs::read(&self.path).unwrap_or_default() != self.known => self.load(),
            _ => {}
        }
    }
}

pub(super) fn run(root: PathBuf, private: bool, icon: HICON) -> Result<()> {
    let path = hosts::file();
    let view = HostsWindow::new(path.clone(), root, private);
    hosts::delete_backups(&view.settings, SystemTime::now());
    let folder = sys::wide(&path.parent().unwrap_or(&path).to_string_lossy());
    let watch = unsafe { FindFirstChangeNotificationW(PCWSTR(folder.as_ptr()), false, FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME) }.ok();
    show(Editor::Hosts, private, (960., 680.), (640., 420.), icon, watch, Box::new(view))
}
