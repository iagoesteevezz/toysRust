//! The editor: the list of workspaces, one of them being edited, and the capture of a new one.
//! It runs in a process of its own (`toysrust --workspaces`).
use super::{
    arrange::{self, Ago, Window},
    data::{App, Files, Monitor, Rect as Area, Workspace},
    desktop, shortcut,
};
use crate::{
    app::{log_err, tr},
    settings::{Props, Store},
    sys,
    ui::{gfx::*, theme::{Mode, Theme}, widgets::*, window, *},
};
use crate::file_windows::check;
use serde_json::json;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc},
};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Com::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

/// What a capture found: the windows of applications and the monitors.
pub(super) type Snapshot = (Vec<Window>, Vec<Monitor>);

/// What the editor asks of the system; tests give their own.
#[derive(Clone, Copy)]
pub(super) struct Host {
    /// `true` for the windows of every virtual desktop.
    pub capture: fn(bool) -> Snapshot,
    /// How many virtual desktops there are.
    pub desktops: fn() -> usize,
    /// Starts `toysrust` with these arguments; `true` to wait for it and say whether it went well.
    pub spawn: fn(&[String]) -> Option<std::process::Child>,
}

fn capture_desktop(every: bool) -> Snapshot {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let monitors = desktop::displays().into_iter().map(|d| d.saved).collect();
    (desktop::Desktop::new().windows(every), monitors)
}

fn spawn(args: &[String]) -> Option<std::process::Child> {
    let child = std::process::Command::new(std::env::current_exe().ok()?).args(args).spawn();
    log_err("launch a workspace", child.as_ref().map(|_| ()));
    let child = child.ok()?;
    let _ = unsafe { AllowSetForegroundWindow(child.id()) };
    Some(child)
}

fn new_guid() -> String {
    let g = unsafe { CoCreateGuid() }.unwrap_or_default();
    format!("{{{g:?}}}").to_uppercase()
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// How long ago that second was, in words.
pub(crate) fn when(at: Option<i64>, now: i64) -> String {
    let n = |text: &str, n: i64| text.replace("{}", &n.to_string());
    match arrange::ago(at, now) {
        Ago::Never => tr("never", "nunca").into(),
        Ago::Recently => tr("recently", "hace un momento").into(),
        Ago::Minute => tr("a minute ago", "hace un minuto").into(),
        Ago::Minutes(x) => n(tr("{} minutes ago", "hace {} minutos"), x),
        Ago::Hour => tr("an hour ago", "hace una hora").into(),
        Ago::Hours(x) => n(tr("{} hours ago", "hace {} horas"), x),
        Ago::Yesterday => tr("yesterday", "ayer").into(),
        Ago::Days(x) => n(tr("{} days ago", "hace {} días"), x),
        Ago::Month => tr("one month ago", "hace un mes").into(),
        Ago::Months(x) => n(tr("{} months ago", "hace {} meses"), x),
        Ago::Year => tr("one year ago", "hace un año").into(),
        Ago::Years(x) => n(tr("{} years ago", "hace {} años"), x),
    }
}

pub(super) fn last_launched(at: Option<i64>, now: i64) -> String {
    format!("{}: {}", tr("Last launched", "Último inicio"), when(at, now))
}

fn app_count(n: usize) -> String {
    format!("{n} {}", if n == 1 { tr("app", "aplicación") } else { tr("apps", "aplicaciones") })
}

/// A workspace being edited. Nothing is written until it is saved.
pub(super) struct Draft {
    pub w: Workspace,
    pub new: bool,
    pub included: Vec<bool>,
    pub open: Option<usize>,
    /// Ids of applications whose position was written by hand.
    edited: Vec<String>,
    old_name: String,
    /// The workspace and what was in it before the last capture, to go back to.
    before: Option<Box<(Workspace, Vec<bool>)>>,
}

impl Draft {
    fn new(w: Workspace, new: bool) -> Draft {
        Draft { included: vec![true; w.apps.len()], old_name: w.name.clone(), w, new, open: None, edited: vec![], before: None }
    }
    /// What would be saved.
    pub fn result(&self) -> Workspace {
        let mut w = self.w.clone();
        let mut keep = self.included.iter();
        w.apps.retain(|_| *keep.next().unwrap_or(&true));
        w
    }
    pub fn can_save(&self) -> bool {
        !self.w.name.trim().is_empty() && self.included.contains(&true) && !self.w.unresolved()
    }
}

pub(super) enum Page {
    List,
    Edit(Box<Draft>),
    /// Waiting for the user to arrange the windows; with the draft when capturing again.
    Capture(Option<Box<Draft>>),
}

pub struct Editor {
    files: Files,
    root: PathBuf,
    private: bool,
    exe: PathBuf,
    desktop: PathBuf,
    host: Host,
    pub(super) list: Vec<Workspace>,
    pub(super) page: Page,
    /// Whether to capture every virtual desktop; None until chosen.
    every: Option<bool>,
    /// The back button was pressed.
    leave: bool,
    sort: usize,
    search: String,
    error: Option<String>,
    delete: Option<String>,
    icons: HashMap<(String, String), Option<Image>>,
    captured: (mpsc::Sender<Snapshot>, mpsc::Receiver<Snapshot>),
    capturing: bool,
    /// Set when the launcher of "Launch and edit" ends.
    launched: Arc<AtomicBool>,
    waiting: bool,
    /// Signaled when something the window has to look at happened.
    pub(super) wake: isize,
    /// Where the window was before it shrank for the capture.
    frame: Option<RECT>,
}

impl Editor {
    pub(super) fn new(root: &Path, private: bool, host: Host, wake: isize) -> Editor {
        let settings = Store::read(&Store { root: root.into() }.module_path(super::KEY)).unwrap_or_default();
        let mut e = Editor {
            files: Files::new(root),
            root: root.into(),
            private,
            exe: crate::store::lasting_exe().unwrap_or_default(),
            desktop: shortcut::folder(root, private),
            host,
            list: vec![],
            page: Page::List,
            every: None,
            leave: false,
            sort: Props(&settings).int("sortby", 0, 0..=2) as usize,
            search: String::new(),
            error: None,
            delete: None,
            icons: HashMap::new(),
            captured: mpsc::channel(),
            capturing: false,
            launched: Arc::default(),
            waiting: false,
            wake,
            frame: None,
        };
        e.reload();
        e
    }

    pub(super) fn reload(&mut self) {
        match self.files.load() {
            Ok(list) => {
                self.list = list;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{} {e}", tr("Couldn't load the workspaces:", "No se pudieron cargar los espacios de trabajo:"))),
        }
    }

    fn set_sort(&mut self, by: usize) {
        self.sort = by;
        let path = Store { root: self.root.clone() }.module_path(super::KEY);
        log_err("save settings", Store::update(&path, |v| {
            v["properties"]["sortby"] = json!(by);
            v["name"] = json!(super::KEY);
            if v["version"].is_null() {
                v["version"] = json!("0.0.1");
            }
        }));
    }

    fn arguments(&self, id: &str, invoke: u8) -> Vec<String> {
        let mut args = vec![shortcut::FLAG.to_string(), id.into(), invoke.to_string()];
        if self.private {
            args.extend(["--settings-dir".into(), self.root.to_string_lossy().into_owned()]);
        }
        args
    }

    pub(super) fn edit(&mut self, id: &str) {
        let Some(w) = self.list.iter().find(|w| w.id == id) else { return };
        let mut w = w.clone();
        // What ran as administrator can be launched so.
        w.apps.iter_mut().filter(|a| a.elevated).for_each(|a| a.can_elevate = true);
        w.shortcut = shortcut::exists(&self.desktop, &w);
        self.error = None;
        self.page = Page::Edit(Box::new(Draft::new(w, false)));
    }

    pub(super) fn launch(&mut self, id: &str) {
        if self.list.iter().any(|w| w.id == id && w.unresolved()) {
            return self.edit(id);
        }
        // The launcher is left to itself.
        let _ = (self.host.spawn)(&self.arguments(id, 0));
    }

    /// Launches the draft as it is and then captures again.
    fn launch_and_edit(&mut self) {
        let Page::Edit(d) = &self.page else { return };
        let token = new_guid();
        let w = d.result();
        if let Err(e) = self.files.write_draft(Some(&token), &w) {
            self.error = Some(e.to_string());
            return;
        }
        let mut args = self.arguments(&w.id, 2);
        args.push(format!("--editor-draft={token}"));
        let Some(mut child) = (self.host.spawn)(&args) else { return };
        self.waiting = true;
        let (done, wake, file) = (self.launched.clone(), self.wake, self.files.draft(Some(&token)));
        std::thread::spawn(move || {
            let ok = child.wait().is_ok_and(|s| s.success());
            let _ = std::fs::remove_file(file);
            done.store(ok, Ordering::Relaxed);
            let _ = unsafe { SetEvent(HANDLE(wake as *mut _)) };
        });
    }

    /// As chosen, or as the workspace being captured again was.
    fn every_desktop(&self) -> bool {
        self.every.unwrap_or_else(|| matches!(&self.page, Page::Capture(Some(d)) if d.w.apps.iter().any(|a| a.desktop > 0)))
    }

    fn start_capture(&mut self) {
        if self.capturing {
            return;
        }
        self.capturing = true;
        let (send, take, wake, every) = (self.captured.0.clone(), self.host.capture, self.wake, self.every_desktop());
        std::thread::spawn(move || {
            if send.send(take(every)).is_ok() && wake != 0 {
                let _ = unsafe { SetEvent(HANDLE(wake as *mut _)) };
            }
        });
    }

    /// Takes in what a capture or a launch found.
    pub(super) fn collect(&mut self) {
        while let Ok((windows, monitors)) = self.captured.1.try_recv() {
            self.capturing = false;
            self.every = None;
            let Page::Capture(before) = std::mem::replace(&mut self.page, Page::List) else { continue };
            let apps = arrange::capture(&windows, &monitors, new_guid);
            let draft = match before {
                Some(old) => {
                    let mut w = Workspace { apps, monitors, ..Default::default() };
                    arrange::recaptured(&mut w, &old.result(), &old.edited);
                    let before = Some(Box::new((old.w, old.included)));
                    Draft { old_name: old.old_name, new: old.new, edited: old.edited, before, ..Draft::new(w, false) }
                }
                None => {
                    let name = arrange::default_name(tr("Workspace", "Espacio de trabajo"), self.list.iter().map(|w| w.name.as_str()));
                    Draft::new(Workspace { id: new_guid(), name, created: now(), apps, monitors, ..Default::default() }, true)
                }
            };
            self.page = Page::Edit(Box::new(draft));
        }
        if self.launched.swap(false, Ordering::Relaxed) && std::mem::take(&mut self.waiting)
            && let Page::Edit(d) = std::mem::replace(&mut self.page, Page::List) {
                self.page = Page::Capture(Some(d));
            }
    }

    pub(super) fn save(&mut self) {
        let Page::Edit(d) = &self.page else { return };
        if !d.can_save() {
            return;
        }
        let w = d.result();
        if let Err(e) = self.files.save(&w) {
            self.error = Some(format!("{} {e}", tr("Couldn't save the changes:", "No se pudieron guardar los cambios:")));
            return;
        }
        let old = d.old_name.clone();
        let mut result = Ok(());
        if old != w.name || !w.shortcut {
            result = shortcut::remove(&self.desktop, &old, &w.id);
        }
        if w.shortcut {
            result = result.and_then(|_| shortcut::create(&self.desktop, &w, &self.exe, self.private.then_some(self.root.as_path())));
        }
        self.page = Page::List;
        self.reload();
        if let Err(e) = result {
            self.error = Some(format!("{} {e}", tr("The workspace was saved, but not its desktop shortcut:", "Se guardó el espacio de trabajo, pero no su acceso directo:")));
        }
    }

    pub(super) fn remove(&mut self, id: &str) {
        let name = self.list.iter().find(|w| w.id == id).map(|w| w.name.clone()).unwrap_or_default();
        match self.files.delete(id) {
            Ok(()) => {
                self.page = Page::List;
                self.reload();
                log_err("remove the shortcut", shortcut::remove(&self.desktop, &name, id));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn icon(&mut self, ui: &mut Ui, app: &App, r: Rect) {
        let key = (app.path.clone(), app.aumid.clone());
        let image = self.icons.entry(key).or_insert_with(|| desktop::icon(&app.path, &app.aumid, 32));
        match image {
            Some(image) => ui.image(r, image),
            None => ui.icon('\u{E7C4}', r.w - 4., r.cx(), r.cy(), ui.th.ink2),
        }
    }

    /// The monitors with the windows where they will be, drawn small in `area`.
    fn preview(&mut self, ui: &mut Ui, area: Rect, w: &Workspace, included: &[bool]) {
        let rects: Vec<Area> = w.monitors.iter().map(|m| m.unaware).collect();
        let Some(all) = rects.iter().copied().reduce(union) else { return };
        let k = (area.w / all.width.max(1) as f32).min(area.h / all.height.max(1) as f32);
        let (ox, oy) = (area.cx() - all.width as f32 * k / 2., area.cy() - all.height as f32 * k / 2.);
        let place = |r: Area| rect(ox + (r.x - all.x) as f32 * k, oy + (r.y - all.y) as f32 * k, r.width as f32 * k, r.height as f32 * k);
        for m in &w.monitors {
            let r = place(m.unaware).inset(1., 1.);
            ui.fill(r, 4., ui.th.control);
            ui.stroke(r, 4., ui.th.strong_line, 1.);
            ui.say(&m.number.to_string(), CAPTION, r.x + 4., r.y + 9., r.w, ui.th.ink3);
        }
        // The last one is on top.
        for (app, _) in w.apps.iter().zip(included).rev().filter(|(a, on)| **on && !a.minimized) {
            let Some(m) = w.monitors.iter().find(|m| m.number == app.monitor) else { continue };
            let r = place(if app.maximized { m.unaware } else { app.position }).intersect(&area).inset(2., 2.);
            if r.is_empty() {
                continue;
            }
            ui.fill(r, 3., ui.th.flyout);
            ui.stroke(r, 3., ui.th.accent, 1.);
            let side = 20f32.min(r.w - 4.).min(r.h - 4.);
            if side > 6. {
                self.icon(ui, app, rect(r.cx() - side / 2., r.cy() - side / 2., side, side));
            }
        }
    }

    fn list_view(&mut self, ui: &mut Ui) {
        let (w, h) = ui.size;
        // As wide as PowerToys lets it grow, in the middle.
        let wide = (w - 48.).min(1000.);
        let x = (w - wide) / 2.;
        let mut y = window::CAPTION + 12.;
        let create = tr("Create Workspace", "Crear espacio de trabajo");
        let bw = ui.button_width(create, Some('\u{E710}')) + 8.;
        if ui.button(id_of(1, "create"), rect(x, y, bw, ROW), create, Some('\u{E710}'), Kind::Accent, true) {
            self.page = Page::Capture(None);
            return;
        }
        let options = [tr("Last launched", "Último inicio"), tr("Created", "Creado"), tr("Name", "Nombre")];
        let dw = ui.dropdown_width(&options).max(140.);
        let sort = tr("Sort by", "Ordenar por");
        let tw = ui.measure(sort, BODY);
        ui.say(sort, BODY, x + wide - dw - tw - 8., y + ROW / 2., tw + 2., ui.th.ink2);
        ui.label = (sort.into(), String::new());
        if let Some(by) = ui.dropdown(id_of(1, "sort"), rect(x + wide - dw, y, dw, ROW), &options, Some(self.sort), true) {
            self.set_sort(by);
        }
        ui.label = Default::default();
        y += ROW + 24.;
        if let Some(e) = self.error.clone() {
            y += ui.info(x, y, wide, Tone::Bad, &e) + 8.;
        }
        let order = arrange::sorted(&self.list, self.sort, &self.search);
        if order.is_empty() {
            let text = if self.list.is_empty() { tr("There are no saved Workspaces.", "No hay espacios de trabajo guardados.") } else { tr("No Workspaces match the current search.", "Ningún espacio de trabajo coincide con la búsqueda.") };
            ui.centered(text, BODY, rect(x, y, wide, h - y), ui.th.ink2);
            return;
        }
        let area = rect(x, y, wide, h - y - 10.);
        let list = std::mem::take(&mut self.list);
        let (mut edit, mut launch) = (None, None);
        ui.scroll_area(id_of(1, "list"), area, |ui, top| {
            let mut y = top;
            for &i in &order {
                let ws = &list[i];
                let r = rect(area.x, y, area.w, 92.);
                ui.card(r);
                let id = id_of(1, ("card", &ws.id));
                let st = ui.node(id, r, Role::Button, &ws.name, true, 0);
                if st.hover {
                    ui.fill(r, 7., ui.th.hover);
                }
                ui.ring(st, r, 7.);
                if ui.clicked(id) {
                    edit = Some(ws.id.clone());
                }
                ui.say(&ws.name, STRONG, r.x + 16., r.y + 20., r.w - 170., ui.th.ink);
                let mut x = r.x + 16.;
                for app in ws.apps.iter().take(12) {
                    self.icon(ui, app, rect(x, r.y + 39., 16., 16.));
                    x += 20.;
                }
                ui.say(&app_count(ws.apps.len()), BODY, x + 4., r.y + 47., r.w - (x - r.x) - 150., ui.th.ink2);
                ui.icon('\u{E81C}', 12., r.x + 22., r.y + 72., ui.th.ink2);
                ui.say(&last_launched(ws.last_launched, now()), CAPTION, r.x + 36., r.y + 72., r.w - 190., ui.th.ink2);
                let label = tr("Launch", "Iniciar");
                let bw = ui.button_width(label, Some('\u{E8A7}')) + 8.;
                ui.label = (ws.name.clone(), String::new());
                if ui.button(id_of(id, "launch"), rect(r.right() - 16. - bw, r.cy() - ROW / 2., bw, ROW), label, Some('\u{E8A7}'), Kind::Standard, true) {
                    launch = Some(ws.id.clone());
                }
                ui.label = Default::default();
                y += 96.;
            }
            y
        });
        self.list = list;
        if let Some(id) = launch {
            self.launch(&id);
        } else if let Some(id) = edit {
            self.edit(&id);
        }
    }

    fn edit_view(&mut self, ui: &mut Ui, mut d: Box<Draft>) {
        let (w, h) = ui.size;
        let wide = (w - 48.).min(1000.);
        let x = (w - wide) / 2.;
        let mut y = window::CAPTION + 8.;
        let text = tr("Save", "Guardar");
        let bw = ui.button_width(text, Some('\u{E74E}')) + 8.;
        let save = ui.button(id_of(2, "save"), rect(x, y, bw, ROW), text, Some('\u{E74E}'), Kind::Accent, d.can_save());
        let text = tr("Delete workspace", "Eliminar el espacio de trabajo");
        ui.tip(id_of(2, "delete"), text);
        ui.label = (text.into(), String::new());
        // A new one is not there to delete yet: it is only dropped.
        let delete = ui.button(id_of(2, "delete"), rect(x + bw + 8., y, ROW, ROW), "", Some('\u{E74D}'), Kind::Subtle, true);
        ui.label = Default::default();
        let again = tr("Launch & edit", "Iniciar y editar");
        let aw = ui.button_width(again, Some('\u{E8A7}')) + 8.;
        let launch = ui.button(id_of(2, "again"), rect(x + wide - aw, y, aw, ROW), again, Some('\u{E8A7}'), Kind::Standard, !self.waiting && d.can_save());
        let text = tr("Revert", "Revertir");
        ui.tip(id_of(2, "revert"), text);
        ui.label = (text.into(), String::new());
        if ui.button(id_of(2, "revert"), rect(x + wide - aw - ROW - 8., y, ROW, ROW), "", Some('\u{E7A7}'), Kind::Subtle, d.before.is_some())
            && let Some((before, included)) = d.before.take().map(|b| *b)
        {
            (d.w, d.included, d.open) = (before, included, None);
        }
        ui.label = Default::default();
        y += ROW + 12.;
        if let Some(e) = self.error.clone() {
            y += ui.info(x, y, wide, Tone::Bad, &e) + 8.;
        }
        let mut recapture = false;
        if d.w.unresolved() {
            y += ui.info(x, y, wide, Tone::Warn, tr("The saved display layout is invalid. Arrange your windows and capture the desktop again.", "La disposición de pantallas guardada no es válida. Coloca las ventanas y vuelve a capturar el escritorio.")) + 6.;
            let text = tr("Recapture current layout", "Volver a capturar");
            let bw = ui.button_width(text, None) + 8.;
            recapture = ui.button(id_of(2, "recapture"), rect(x, y, bw, ROW), text, None, Kind::Standard, true);
            y += ROW + 8.;
        }
        // The preview and what belongs to the whole workspace stay in sight.
        let (tall, pad) = if h >= 620. { (200., 16.) } else { (140., 12.) };
        let card = rect(x, y, wide, tall + 2. * pad);
        ui.card(card);
        let side = (wide / 2.).clamp(280., 360.).min(wide - 2. * pad - 160.);
        let column = card.right() - pad - side;
        let screens = rect(x + pad, y + pad, column - x - pad - 24., tall);
        ui.straight(screens, |ui| self.preview(ui, screens, &d.w, &d.included));
        let name = tr("Workspace name", "Nombre del espacio de trabajo");
        ui.label = (name.into(), String::new());
        if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(id_of(2, "name"), rect(column, y + pad, side, ROW), &d.w.name, BoxOpts { placeholder: name, ..Default::default() }) {
            d.w.name = s;
        }
        ui.label = Default::default();
        let mut cy = y + pad + ROW + 20.;
        for (key, text, value) in [("shortcut", tr("Create desktop shortcut", "Crear acceso directo en el escritorio"), &mut d.w.shortcut), ("move", tr("Move existing windows", "Mover las ventanas ya abiertas"), &mut d.w.move_existing)] {
            if check(ui, id_of(2, key), column, cy, text, *value, true) {
                *value = !*value;
            }
            cy += 32.;
        }
        y = card.bottom() + 8.;
        let area = rect(x, y, wide, h - y - 10.);
        ui.scroll_area(id_of(2, "apps"), area, |ui, top| {
            let width = area.w - 12.;
            let mut y = top;
            if d.w.apps.is_empty() {
                y += ui.paragraph(tr("No applications were found.", "No se encontraron aplicaciones."), BODY, area.x, y, width, ui.th.ink2);
            }
            // By monitor, the minimized ones apart.
            let mut groups: Vec<(u32, bool)> = d.w.apps.iter().map(|a| (if a.minimized { u32::MAX } else { a.monitor }, a.minimized)).collect();
            groups.sort();
            groups.dedup();
            for (monitor, minimized) in groups {
                let header = if minimized { tr("Minimized apps", "Aplicaciones minimizadas").to_string() } else { format!("{} {monitor}", tr("Screen", "Pantalla")) };
                ui.heading(&header, STRONG, area.x, y + 20., width);
                y += 36.;
                for i in 0..d.w.apps.len() {
                    // Opening a row or writing a position may move it to another group: seen next pass.
                    if d.w.apps[i].minimized == minimized && (minimized || d.w.apps[i].monitor == monitor) {
                        y += self.app_row(ui, &mut d, i, area.x, y, width) + 4.;
                    }
                }
            }
            y
        });
        // The back button of the title bar was pressed.
        if std::mem::take(&mut self.leave) {
            self.error = None;
            self.waiting = false;
            return;
        }
        let (new, id) = (d.new, d.w.id.clone());
        self.page = Page::Edit(d);
        if delete {
            self.delete = Some(if new { String::new() } else { id });
            ui.open(id_of(1, "confirm"), false);
        } else if save || (ui.shortcut(windows::Win32::UI::Input::KeyboardAndMouse::VK_S, true)) {
            self.save();
        } else if launch {
            self.launch_and_edit();
        } else if recapture
            && let Page::Edit(d) = std::mem::replace(&mut self.page, Page::List) {
                self.page = Page::Capture(Some(d));
            }
    }

    /// One application of the draft. Returns its height.
    fn app_row(&mut self, ui: &mut Ui, d: &mut Draft, i: usize, x: f32, y: f32, width: f32) -> f32 {
        let on = d.included[i];
        // A removed one stays closed.
        let open = on && d.open == Some(i);
        // Which of several windows of one program this is, as in PowerToys.
        let same = |a: &App| (a.path.clone(), a.pwa_app_id.clone()) == (d.w.apps[i].path.clone(), d.w.apps[i].pwa_app_id.clone());
        let nth = d.w.apps[..=i].iter().zip(&d.included).filter(|(a, on)| **on && same(a)).count();
        let app = &mut d.w.apps[i];
        let id = id_of(3, i);
        let placed = !app.minimized && !app.maximized;
        let r = rect(x, y, width, 56. + if open { 40. + 68. + 80. + if placed { 40. } else { 0. } + 8. } else { 0. });
        ui.card(r);
        self.icon(ui, app, rect(x + 16., y + 16., 24., 24.));
        let mut summary = vec![];
        if app.desktop > 0 {
            summary.push(format!("{} {}", tr("Desktop", "Escritorio"), app.desktop));
        }
        if app.elevated {
            summary.push(tr("Admin", "Administrador").to_string());
        }
        if !app.args.is_empty() {
            summary.push(format!("{}: {}", tr("Args", "Argumentos"), app.args));
        }
        let summary = summary.join(" | ");
        let (text, glyph) = if on { (tr("Remove", "Quitar"), '\u{E74D}') } else { (tr("Add back", "Volver a añadir"), '\u{E710}') };
        let bw = ui.button_width(text, Some(glyph)) + 8.;
        let remove = r.right() - ROW - 16. - bw;
        let ink = if on { ui.th.ink } else { ui.th.ink3 };
        let text_w = remove - x - 64.;
        let title = if on && nth > 1 { format!("{} {nth}", app.name) } else { app.name.clone() };
        ui.say(&title, BODY, x + 56., y + if summary.is_empty() { 28. } else { 20. }, text_w, ink);
        ui.say(&summary, CAPTION, x + 56., y + 39., text_w, if on { ui.th.accent } else { ui.th.ink3 });
        ui.label = (app.name.clone(), String::new());
        if ui.button(id_of(id, "include"), rect(remove, y + 12., bw, ROW), text, Some(glyph), Kind::Standard, true) {
            d.included[i] = !on;
        }
        ui.label = (format!("{} {}", tr("Options", "Opciones"), app.name), String::new());
        if ui.button(id_of(id, "open"), rect(r.right() - ROW - 8., y + 12., ROW, ROW), "", Some(if open { '\u{E70E}' } else { '\u{E70D}' }), Kind::Subtle, on) {
            d.open = (!open).then_some(i);
        }
        ui.label = Default::default();
        if !open {
            return r.h;
        }
        let app = &mut d.w.apps[i];
        let mut y = y + 56.;
        let field = x + 56.;
        let inner = r.right() - 16. - field;
        if check(ui, id_of(id, "admin"), field, y + ROW / 2., tr("Launch as admin", "Iniciar como administrador"), app.elevated, app.can_elevate) {
            app.elevated = !app.elevated;
        }
        y += 40.;
        let args = tr("CLI arguments", "Argumentos");
        ui.say(args, BODY, field, y + 10., inner, ui.th.ink);
        ui.label = (args.into(), String::new());
        let box_ = BoxOpts { placeholder: tr("Write arguments here", "Escribe aquí los argumentos"), ..Default::default() };
        if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(id_of(id, "args"), rect(field, y + 24., inner, ROW), &app.args, box_) {
            app.args = s;
        }
        y += 68.;
        let numbers: Vec<String> = (1..=((self.host.desktops)() as u32).max(app.desktop).max(2)).map(|n| format!("{} {n}", tr("Desktop", "Escritorio"))).collect();
        let desktops: Vec<&str> = [tr("The one in use", "El que esté en uso")].into_iter().chain(numbers.iter().map(String::as_str)).collect();
        let name = tr("Opens on virtual desktop", "Se abre en el escritorio virtual");
        ui.say(name, BODY, field, y + ROW / 2., inner / 2., ui.th.ink);
        ui.label = (name.into(), String::new());
        let dw = ui.dropdown_width(&desktops).max(140.).min(inner / 2.);
        if let Some(n) = ui.dropdown(id_of(id, "desktop"), rect(r.right() - 16. - dw, y, dw, ROW), &desktops, Some(app.desktop as usize), true) {
            app.desktop = n as u32;
        }
        y += 40.;
        let kinds = [tr("Custom", "Personalizada"), tr("Maximized", "Maximizada"), tr("Minimized", "Minimizada")];
        let chosen = if app.maximized { 1 } else if app.minimized { 2 } else { 0 };
        let position = tr("Window position", "Posición de la ventana");
        ui.say(position, BODY, field, y + ROW / 2., inner / 2., ui.th.ink);
        ui.label = (position.into(), String::new());
        let dw = ui.dropdown_width(&kinds).max(140.).min(inner / 2.);
        let mut moved = false;
        if let Some(k) = ui.dropdown(id_of(id, "kind"), rect(r.right() - 16. - dw, y, dw, ROW), &kinds, Some(chosen), true) {
            (app.maximized, app.minimized) = (k == 1, k == 2);
            moved = true;
        }
        y += 40.;
        if !app.minimized && !app.maximized {
            let each = inner / 4.;
            let p = app.position;
            let fields = [(tr("Left", "Izquierda"), p.x), (tr("Top", "Arriba"), p.y), (tr("Width", "Ancho"), p.width), (tr("Height", "Alto"), p.height)];
            for (k, (name, value)) in fields.into_iter().enumerate() {
                let fx = field + k as f32 * each;
                let short = each >= 130.;
                if short {
                    ui.say(name, CAPTION, fx, y + ROW / 2., 56., ui.th.ink2);
                }
                ui.label = (name.into(), String::new());
                let at = rect(fx + if short { 58. } else { 0. }, y, each - if short { 66. } else { 6. }, ROW);
                let span = Span { min: -100_000., max: 100_000., step: 10. };
                if let Some(v) = ui.number(id_of(id, ("p", k)), at, value as f64, span, true) {
                    let target = [&mut app.position.x, &mut app.position.y, &mut app.position.width, &mut app.position.height];
                    let [a, b, c, e] = target;
                    *[a, b, c, e][k] = v as i32;
                    moved = true;
                }
            }
        }
        ui.label = Default::default();
        if moved && !d.edited.contains(&app.id) {
            d.edited.push(app.id.clone());
        }
        r.h
    }

    /// The title bar: the search box in the list, the way back in a workspace.
    fn title_bar(&mut self, ui: &mut Ui) {
        let (w, _) = ui.size;
        let cy = window::CAPTION / 2.;
        let (title, back) = match &self.page {
            Page::Capture(_) => (tr("Snapshot Creator", "Captura"), false),
            Page::Edit(d) if d.new => (tr("Create Workspace", "Crear espacio de trabajo"), true),
            Page::Edit(_) => (tr("Edit Workspace", "Editar espacio de trabajo"), true),
            Page::List => (tr("Workspaces Editor", "Editor de Workspaces"), false),
        };
        let mut left = 16.;
        if back {
            ui.label = (tr("Back", "Atrás").into(), String::new());
            self.leave = ui.button(id_of(2, "back"), rect(6., cy - ROW / 2., ROW, ROW), "", Some('\u{E72B}'), Kind::Subtle, true);
            ui.label = Default::default();
            left = 48.;
        }
        ui.icon('\u{E737}', 16., left + 8., cy, ui.th.accent);
        let search = matches!(self.page, Page::List);
        let title_at = left + 26.;
        let after = title_at + ui.measure(title, STRONG) + 12.;
        // The box is in the middle if the title leaves room; a window too narrow for both keeps the box.
        let end = w - 146.;
        let fits = !search || end - after >= 120.;
        if fits {
            ui.say(title, STRONG, title_at, cy, after - title_at, ui.th.ink);
        }
        if search {
            let from = if fits { after } else { title_at };
            let box_w = (end - from).min(360.);
            let at = ((w - box_w) / 2.).clamp(from, end - box_w);
            let name = tr("Search for Workspaces or apps", "Buscar espacios de trabajo o aplicaciones");
            let id = id_of(1, "search");
            if ui.shortcut(windows::Win32::UI::Input::KeyboardAndMouse::VK_F, true) {
                ui.set_focus(id, false);
            }
            ui.label = (name.into(), String::new());
            let opts = BoxOpts { placeholder: name, icon: Some('\u{E721}'), ..Default::default() };
            if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(id, rect(at, cy - ROW / 2., box_w, ROW), &self.search, opts) {
                self.search = s;
            }
            ui.label = Default::default();
        }
        ui.caption_buttons();
    }

    fn capture_view(&mut self, ui: &mut Ui) {
        let (w, h) = ui.size;
        let text = tr("Edit your layout and click \"Capture\" when finished.", "Coloca las ventanas y pulsa \"Capturar\" al terminar.");
        let text = if self.capturing { tr("Capturing…", "Capturando…") } else { text };
        ui.paragraph(text, BODY, 16., window::CAPTION, w - 32., ui.th.ink);
        // One that is open while they are made is told too.
        let every = self.every_desktop();
        if (every || (self.host.desktops)() > 1) && check(ui, id_of(4, "every"), 16., h - 66., tr("Windows of every virtual desktop", "Ventanas de todos los escritorios virtuales"), every, !self.capturing) {
            self.every = Some(!every);
        }
        let half = (w - 40.) / 2.;
        if ui.button(id_of(4, "capture"), rect(16., h - 44., half, ROW), tr("Capture", "Capturar"), Some('\u{E722}'), Kind::Accent, !self.capturing) {
            self.start_capture();
        }
        if ui.button(id_of(4, "cancel"), rect(24. + half, h - 44., half, ROW), tr("Cancel", "Cancelar"), None, Kind::Standard, !self.capturing)
            && let Page::Capture(before) = std::mem::replace(&mut self.page, Page::List) {
                self.page = before.map_or(Page::List, Page::Edit);
            }
    }

    /// The window becomes small and stays on top while the user arranges the others.
    fn frame(&mut self, ui: &mut Ui) {
        let capture = matches!(self.page, Page::Capture(_));
        if capture == self.frame.is_some() || self.wake == 0 {
            return;
        }
        let hwnd = sys::host();
        if capture {
            let mut old = RECT::default();
            let _ = unsafe { GetWindowRect(hwnd, &mut old) };
            self.frame = Some(old);
            let monitor = sys::Monitor::at(sys::cursor());
            let (w, h) = ((420. * ui.scale) as i32, (200. * ui.scale) as i32);
            let (x, y) = ((monitor.work.left + monitor.work.right - w) / 2, monitor.work.bottom - h - 24);
            ui.after.push(Box::new(move || {
                let _ = unsafe { ShowWindow(hwnd, SW_RESTORE) };
                let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE) };
            }));
        } else if let Some(r) = self.frame.take() {
            ui.after.push(Box::new(move || {
                let _ = unsafe { SetWindowPos(hwnd, Some(HWND_NOTOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE) };
                let _ = unsafe { SetForegroundWindow(hwnd) };
            }));
        }
    }
}

fn union(a: Area, b: Area) -> Area {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Area { x, y, width: (a.x + a.width).max(b.x + b.width) - x, height: (a.y + a.height).max(b.y + b.height) - y }
}

impl View for Editor {
    fn view(&mut self, ui: &mut Ui) {
        self.collect();
        self.title_bar(ui);
        match std::mem::replace(&mut self.page, Page::List) {
            Page::List => self.list_view(ui),
            Page::Edit(d) => self.edit_view(ui, d),
            page @ Page::Capture(_) => {
                self.page = page;
                self.capture_view(ui);
            }
        }
        self.frame(ui);
        let owner = id_of(1, "confirm");
        if ui.is_open(owner) {
            let name = self.delete.as_ref().and_then(|id| self.list.iter().find(|w| &w.id == id)).map(|w| w.name.clone()).unwrap_or_default();
            let text = format!("{}\n\n{name}", tr("Are you sure you want to delete this Workspace?", "¿Seguro que quieres eliminar este espacio de trabajo?"));
            let height = ui.paragraph_height(&text, BODY, 372.);
            let buttons = [(tr("Delete", "Eliminar"), Kind::Accent, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
            let hit = ui.dialog(owner, tr("Are you sure?", "¿Seguro?"), 420., height + 8., &buttons, |ui, r| {
                ui.paragraph(&text, BODY, r.x, r.y, r.w, ui.th.ink);
            });
            if let Some(hit) = hit {
                ui.close_popup();
                if let (0, Some(id)) = (hit, self.delete.take()) {
                    if id.is_empty() {
                        self.page = Page::List;
                    } else {
                        self.remove(&id);
                    }
                }
            }
        }
    }

    fn notice(&mut self, _ui: &mut Ui, n: Notice) {
        if let Notice::Signal = n {
            self.collect();
            if matches!(self.page, Page::List) {
                self.reload();
            }
        }
    }
}

/// Wakes the window when something changes in the folder of the workspaces.
fn watch(dir: PathBuf, wake: isize) {
    let name = sys::wide(&dir.to_string_lossy());
    let Ok(change) = (unsafe { FindFirstChangeNotificationW(PCWSTR(name.as_ptr()), false, FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME) }) else { return };
    let change = change.0 as isize;
    std::thread::spawn(move || {
        let handle = HANDLE(change as *mut _);
        while unsafe { WaitForSingleObject(handle, INFINITE) } == WAIT_OBJECT_0 {
            // Writers make several changes in a row.
            std::thread::sleep(std::time::Duration::from_millis(150));
            let _ = unsafe { FindNextChangeNotification(handle) };
            let _ = unsafe { SetEvent(HANDLE(wake as *mut _)) };
        }
    });
}

pub fn run(root: PathBuf, private: bool, icon: HICON) -> Result<()> {
    let wake = unsafe { CreateEventW(None, false, false, None) }?;
    let files = Files::new(&root);
    log_err("create the folder", std::fs::create_dir_all(&files.dir));
    watch(files.dir.clone(), wake.0 as isize);
    let view = Editor::new(&root, private, Host { capture: capture_desktop, desktops: || desktop::desktops().1.len(), spawn }, wake.0 as isize);
    fn again(_: HANDLE) {}
    let class = crate::editors::Editor::Workspaces.class(private);
    let title = tr("Workspaces Editor", "Editor de Workspaces").into();
    let options = window::Options { class, title, size: (1100., 760.), min: (420., 170.), icon, flyout: None, hidden: false, signal: Some(wake), on_signal: again };
    window::run(options, Theme::load(Mode::System), Box::new(view))
}
