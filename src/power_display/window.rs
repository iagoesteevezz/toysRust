//! Power Display's flyout: PowerToys' `MainWindow.xaml`. It only asks; a `Worker` talks to the
//! monitors, so the window never waits for them.
use super::{
    caps,
    data::{self, Profile, Settings, WheelMode},
    engine::{self, Feature, Monitor, Screen},
};
use crate::{
    app::{log_err, tr},
    settings::Store,
    ui::{gfx::*, widgets::*, *},
};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::mpsc, time::{Duration, Instant}};
use windows::Win32::UI::{Input::KeyboardAndMouse::{VK_Y, VK_Z}, WindowsAndMessaging::*};

pub const WIDTH: f32 = 348.;
const MAX_HEIGHT: f32 = 650.;
const BAR: f32 = 48.;
const EDGE: f32 = 16.;
const HEADER: f32 = 24.;
const SLIDER: f32 = 32.;
const BRIGHTNESS: char = '\u{EC8A}';
/// The half circle, which Windows 10's font lacks: there, its half sun.
fn contrast_icon() -> char {
    if crate::win::windows_10() { '\u{E793}' } else { '\u{E7A1}' }
}
const VOLUME: char = '\u{E994}';

/// What the flyout wants from the monitors.
#[derive(Debug, PartialEq)]
pub enum Cmd {
    /// Looks for monitors again, after `delay` seconds. `restore` sets back what was saved.
    Discover { max_compat: bool, restore: bool, delay: u32 },
    Set(String, Feature, u32),
    /// Adds a monitor to the desktop, or takes it out.
    Connect(String, bool),
}

/// What the worker found, or what the monitors are really at after a change failed.
pub enum Reply {
    /// With how many were left out for not saying what they can do, and every display plugged in.
    Monitors(Vec<Monitor>, usize, Vec<Screen>),
    /// Windows did not connect or disconnect the monitor.
    Refused,
}

/// What can be undone: every level, and which monitors are linked and hidden.
#[derive(Clone, Default, PartialEq)]
struct Shape {
    levels: Vec<(String, Feature, u32)>,
    linked: bool,
    excluded: Vec<String>,
    hidden: Vec<String>,
}

struct Step {
    before: Shape,
    after: Shape,
    at: Instant,
}

impl Step {
    /// The levels it changed; None if it changed more than levels.
    fn levels(&self) -> Option<Vec<(&str, Feature)>> {
        let (a, b) = (&self.before, &self.after);
        let same = (a.linked, &a.excluded, &a.hidden) == (b.linked, &b.excluded, &b.hidden);
        same.then(|| b.levels.iter().filter(|l| !a.levels.contains(l)).map(|l| (l.0.as_str(), l.1)).collect())
    }
}

pub struct Flyout {
    pub root: PathBuf,
    pub private: bool,
    pub settings: Settings,
    pub monitors: Vec<Monitor>,
    pub silent: usize,
    pub screens: Vec<Screen>,
    refused: bool,
    profiles: Vec<Profile>,
    pub scanning: bool,
    /// Where the "All displays" slider is.
    linked_at: u32,
    individual: bool,
    send: Box<dyn Fn(Cmd)>,
    receive: Option<mpsc::Receiver<Reply>>,
    /// A LightSwitch theme that arrived before the monitors were found.
    theme: Option<bool>,
    /// The tallest the window may be.
    pub max_height: f32,
    /// How tall the content is, and the height of the list that is open.
    pub wanted: f32,
    list_height: f32,
    /// Part of a percent that the wheel has turned over a slider.
    turned: f32,
    /// How everything was when the last step was written down.
    last: Shape,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Whether this is a real window that can be moved and hidden.
    pub real: bool,
}

impl Flyout {
    pub fn new(root: PathBuf, private: bool, send: Box<dyn Fn(Cmd)>, receive: Option<mpsc::Receiver<Reply>>) -> Self {
        let mut me = Self { root, private, settings: Settings::read(&Value::Null), monitors: vec![], silent: 0, screens: vec![], refused: false, profiles: vec![], scanning: true, linked_at: 50, individual: false, send, receive, theme: None, max_height: MAX_HEIGHT, wanted: 0., list_height: 0., turned: 0., last: Shape::default(), undo: vec![], redo: vec![], real: false };
        me.read();
        me
    }

    /// Settings and profiles as they are on disk now.
    pub fn read(&mut self) {
        self.note();
        match Settings::load(&self.root) {
            Ok(s) => self.settings = s,
            // Being written right now: the last settings stay.
            Err(e) => log_err("read the settings", Err(e)),
        }
        self.profiles = data::load_profiles(&self.root);
        // What the settings page changed is not for the flyout to undo.
        self.last = self.shape();
    }

    fn shape(&self) -> Shape {
        use Feature::*;
        let all = [Brightness, Contrast, Volume, ColorTemperature, InputSource, PowerState, Rotation, RefreshRate];
        Shape {
            levels: self.monitors.iter().flat_map(|m| all.into_iter().filter(|f| m.supports(*f)).map(|f| (m.id.clone(), f, m.value(f)))).collect(),
            linked: self.settings.linked,
            excluded: self.settings.excluded.clone(),
            hidden: self.monitors.iter().filter(|m| m.hidden(&self.settings)).map(|m| m.id.clone()).collect(),
        }
    }

    /// Writes down what changed since the last time, as one step.
    fn note(&mut self) {
        let now = self.shape();
        if now == self.last {
            return;
        }
        let step = Step { before: std::mem::replace(&mut self.last, now.clone()), after: now, at: Instant::now() };
        self.redo.clear();
        // Turning the wheel or holding an arrow is one change, not twenty.
        if let Some(top) = self.undo.last_mut()
            && top.at.elapsed() < Duration::from_secs(1)
            && step.levels().is_some_and(|l| top.levels() == Some(l))
        {
            (top.after, top.at) = (step.after, step.at);
            return;
        }
        if self.undo.len() == 100 {
            self.undo.remove(0);
        }
        self.undo.push(step);
    }

    /// Takes the last step back, or gives it again.
    fn step(&mut self, back: bool) {
        self.note();
        let Some(step) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return };
        let (from, to) = if back { (&step.after, &step.before) } else { (&step.before, &step.after) };
        for (id, f, v) in to.levels.iter().filter(|l| !from.levels.contains(l)) {
            // A 0 here is a value the monitor did not tell, and no contrast at all is a black screen.
            let unknown = *v == 0 && matches!(f, Feature::Contrast | Feature::ColorTemperature | Feature::InputSource | Feature::PowerState);
            if !unknown {
                self.set(id, *f, *v);
            }
        }
        if from.linked != to.linked {
            self.settings.linked = to.linked;
            self.save("linked_levels_active", json!(to.linked));
        }
        if from.excluded != to.excluded {
            self.settings.excluded = to.excluded.clone();
            self.save("excluded_from_sync_monitor_ids", json!(to.excluded));
        }
        for id in from.hidden.iter().filter(|id| !to.hidden.contains(id)) {
            self.set_hidden(id, false);
        }
        for id in to.hidden.iter().filter(|id| !from.hidden.contains(id)) {
            self.set_hidden(id, true);
        }
        if let Some(seed) = engine::linked_seed(&self.monitors, &self.settings) {
            self.linked_at = seed;
        }
        self.last = self.shape();
        if back { self.redo.push(step) } else { self.undo.push(step) }
    }

    /// Takes a monitor out of the flyout or brings it back; the same switch as in the settings.
    fn set_hidden(&mut self, id: &str, hidden: bool) {
        // The worker writes this list too: the one on disk is the newest.
        let mut list = Settings::load(&self.root).map_or_else(|_| self.settings.monitors.clone(), |s| s.monitors);
        match list.iter_mut().find(|m| m["id"].as_str().is_some_and(|i| data::same_id(i, id))) {
            Some(m) => m["isHidden"] = json!(hidden),
            None => {
                let Some(m) = self.monitors.iter().find(|m| m.id == id) else { return };
                let mut entry = m.entry(&data::now());
                entry["isHidden"] = json!(hidden);
                list.push(entry);
            }
        }
        self.save("monitors", json!(list));
        self.settings.monitors = list;
    }

    pub fn discover(&mut self, restore: bool, delay: u32) {
        (self.scanning, self.refused) = (true, false);
        (self.send)(Cmd::Discover { max_compat: self.settings.max_compat, restore, delay });
    }

    /// Takes what the worker sent.
    pub fn take(&mut self) {
        while let Some(reply) = self.receive.as_ref().and_then(|r| r.try_recv().ok()) {
            match reply {
                Reply::Monitors(found, silent, screens) => {
                    (self.silent, self.screens) = (silent, screens);
                    self.found(found);
                }
                Reply::Refused => (self.scanning, self.refused) = (false, true),
            }
        }
    }

    fn connect(&mut self, id: &str, on: bool) {
        (self.scanning, self.refused) = (true, false);
        (self.send)(Cmd::Connect(id.into(), on));
    }

    /// Whether a monitor can leave: never the last one.
    fn can_leave(&self) -> bool {
        self.screens.iter().filter(|s| s.on).count() > 1
    }

    pub fn found(&mut self, found: Vec<Monitor>) {
        self.note();
        self.monitors = found;
        self.last = self.shape();
        self.scanning = false;
        if let Some(seed) = engine::linked_seed(&self.monitors, &self.settings) {
            self.linked_at = seed;
        }
        if let Some(dark) = self.theme.take() {
            self.theme_changed(dark);
        }
    }

    fn set(&mut self, id: &str, f: Feature, v: u32) {
        let Some(m) = self.monitors.iter_mut().find(|m| m.id == id) else { return };
        if m.value(f) != v {
            m.put(f, v);
            (self.send)(Cmd::Set(id.into(), f, v));
        }
    }

    fn apply(&mut self, changes: Vec<(String, Feature, u32)>) {
        for (id, f, v) in changes {
            if let Some(m) = self.monitors.iter_mut().find(|m| m.id == id) {
                m.put(f, v);
                (self.send)(Cmd::Set(id, f, v));
            }
        }
    }

    fn save(&self, key: &str, v: Value) {
        log_err("save the settings", data::save_property(&self.root, key, v));
    }

    pub fn apply_profile(&mut self, id: u64) {
        let Some(profile) = self.profiles.iter().find(|p| p.id == id) else { return };
        let changes = engine::profile_changes(&self.monitors, &self.settings, &profile.monitors);
        // A profile gives each monitor its own levels.
        if self.settings.linked {
            self.settings.linked = false;
            self.save("linked_levels_active", json!(false));
        }
        self.apply(changes);
    }

    /// LightSwitch changed the theme: applies the profile chosen for it, if one was.
    pub fn theme_changed(&mut self, dark: bool) {
        if self.scanning {
            self.theme = Some(dark);
            return;
        }
        let store = Store { root: self.root.clone() };
        let Ok(doc) = Store::read(&store.module_path("LightSwitch")) else { return };
        let p = crate::settings::Props(&doc);
        let (enable, id) = if dark { ("enableDarkModeProfile", "darkModeProfileId") } else { ("enableLightModeProfile", "lightModeProfileId") };
        if p.bool(enable, false) {
            self.profiles = data::load_profiles(&self.root);
            let id = p.int(id, 0, 0..=i32::MAX);
            self.apply_profile(id as u64);
        }
    }

    /// The shortcuts of the brightness: on the monitors of the wheel, or on all if it is off.
    pub fn keys(&mut self, up: bool, primary: &str) {
        self.dim(up, primary, if self.settings.wheel_mode == WheelMode::Off { WheelMode::All } else { self.settings.wheel_mode });
    }

    /// The wheel over the tray icon.
    pub fn wheel(&mut self, up: bool, primary: &str) {
        self.dim(up, primary, self.settings.wheel_mode);
    }

    fn dim(&mut self, up: bool, primary: &str, mode: WheelMode) {
        let delta = if up { self.settings.wheel_step } else { -self.settings.wheel_step };
        let changes = engine::wheel_changes(&self.monitors, &self.settings, mode, primary, delta);
        self.apply(changes);
        if let Some(seed) = engine::linked_seed(&self.monitors, &self.settings) {
            self.linked_at = seed;
        }
    }

    fn linkable(&self) -> Vec<&Monitor> {
        self.monitors.iter().filter(|m| !m.hidden(&self.settings) && m.supports(Feature::Brightness)).collect()
    }

    fn set_linked(&mut self, percent: u32) {
        self.linked_at = percent;
        let ids: Vec<String> = self.linkable().iter().filter(|m| !self.settings.excluded(&m.id)).map(|m| m.id.clone()).collect();
        ids.iter().for_each(|id| self.set(id, Feature::Brightness, percent));
    }

    fn toggle_link(&mut self) {
        self.settings.linked = !self.settings.linked;
        self.save("linked_levels_active", json!(self.settings.linked));
        if self.settings.linked
            && let Some(seed) = engine::linked_seed(&self.monitors, &self.settings)
        {
            self.set_linked(seed);
        }
    }

    fn toggle_excluded(&mut self, id: &str) {
        let list = &mut self.settings.excluded;
        match list.iter().position(|e| data::same_id(e, id)) {
            Some(i) => _ = list.remove(i),
            None => list.push(id.into()),
        }
        let list = json!(list);
        self.save("excluded_from_sync_monitor_ids", list);
    }

    pub fn hide(&self, ui: &mut Ui) {
        ui.close_popup();
        if self.real {
            ui.after.push(Box::new(|| unsafe {
                let _ = ShowWindow(crate::sys::host(), SW_HIDE);
            }));
        }
    }

    /// Name, with its number when there is more than one monitor.
    fn title(&self, m: &Monitor) -> String {
        if self.monitors.len() > 1 { format!("{} {}", m.name, m.number) } else { m.name.clone() }
    }

    /// The open list of `owner`: a header and rows, the chosen one marked. Returns the row picked.
    /// Rows without a number are headings.
    fn list(&mut self, ui: &mut Ui, owner: Id, anchor: Rect, rows: &[(String, Option<usize>, bool)]) -> Option<usize> {
        if !ui.is_open(owner) {
            return None;
        }
        let row_h = |r: &(String, Option<usize>, bool)| if r.1.is_some() { ROW } else { 24. };
        let full: f32 = rows.iter().map(row_h).sum::<f32>() + 8.;
        self.list_height = full.min(self.max_height - 16.);
        let width = rows.iter().map(|r| ui.measure(&r.0, BODY) + 56.).fold(180., f32::max).min(WIDTH - 16.);
        let at = ui.place(anchor, width, self.list_height);
        let hit = ui.popup(owner, |ui, t| {
            ui.fade = t;
            ui.fill(at, 8., ui.th.flyout);
            ui.stroke(at, 8., ui.th.flyout_line, 1.);
            let mut hit = None;
            ui.scroll_area(id_of(owner, "list"), at.inset(0., 4.), |ui, top| {
                let mut y = top;
                for (i, row) in rows.iter().enumerate() {
                    match row.1 {
                        None => {
                            ui.say(&row.0, CAPTION, at.x + 16., y + 12., at.w - 32., ui.th.ink2);
                        }
                        Some(n) => {
                            let r = rect(at.x + 4., y, at.w - 8., ROW);
                            if ui.list_item(id_of(owner, i), r, None, &row.0, row.2, owner) {
                                hit = Some(n);
                            }
                            if row.2 {
                                ui.icon('\u{E73E}', 12., r.right() - 16., r.cy(), ui.th.ink);
                            }
                        }
                    }
                    y += row_h(row);
                }
                y
            });
            hit
        });
        let hit = hit.flatten();
        if hit.is_some() {
            ui.close_popup();
        }
        hit
    }

    /// A small button with only a glyph; returns whether it was pressed.
    fn glyph(ui: &mut Ui, id: Id, r: Rect, glyph: char, name: &str, enabled: bool) -> bool {
        ui.label = (name.into(), String::new());
        let pressed = ui.button(id, r, "", Some(glyph), Kind::Subtle, enabled);
        ui.label = Default::default();
        ui.tip(id, name);
        pressed
    }

    /// The icon at the start of a row, which says what it is for when the pointer rests on it.
    fn sign(ui: &mut Ui, row: Id, r: Rect, glyph: char, size: f32, about: &str) {
        ui.icon(glyph, size, r.x + 10., r.cy(), ui.th.ink);
        let id = id_of(row, "sign");
        ui.node(id, rect(r.x - 2., r.y, 26., r.h), Role::Handle, "", true, 0);
        ui.tip(id, about);
    }

    fn slider_row(&mut self, ui: &mut Ui, id: Id, r: Rect, glyph: char, name: &str, value: u32) -> Option<u32> {
        let about = match glyph {
            BRIGHTNESS => tr("Brightness: how much light the screen gives off. Lower it in a dark room.", "Brillo: cuánta luz da la pantalla. Bájalo si la habitación está a oscuras."),
            i if i == contrast_icon() => tr("Contrast: the difference between the lightest and the darkest parts of the picture. If it is too high, details in the whites are lost.", "Contraste: la diferencia entre lo más claro y lo más oscuro de la imagen. Si es demasiado alto, se pierden detalles en los blancos."),
            _ => tr("Volume: how loud the monitor's own speakers sound.", "Volumen: lo alto que suenan los altavoces del propio monitor."),
        };
        Self::sign(ui, id, r, glyph, 16., about);
        ui.label.1 = about.into();
        let track = rect(r.x + 28., r.y, r.w - 28., r.h);
        // The wheel over a slider moves it: a notch by the step chosen, a touchpad little by little.
        let over = !ui.any_popup() && track.has(ui.pointer());
        let mut turned = None;
        if over && ui.notches != 0. {
            self.turned += std::mem::take(&mut ui.notches) * self.settings.wheel_step.max(1) as f32;
            turned = Some((value as f32 + self.turned.trunc()).clamp(0., 100.) as f64);
            self.turned = self.turned.fract();
        }
        let new = ui.slider(id, track, value as f64, Span { min: 0., max: 100., step: 1. }, true).or(turned);
        ui.tip(id, &format!("{name}: {value}%"));
        new.map(|v| v.round() as u32).filter(|v| *v != value)
    }

    /// A labelled box that opens a list, as a combo box.
    fn combo(&mut self, ui: &mut Ui, id: Id, r: Rect, value: &str, name: &str) {
        let st = ui.node(id, r, Role::Combo { open: ui.is_open(id), value: value.into() }, name, true, 0);
        ui.fill(r, 5., if st.hover { ui.th.control_hover } else { ui.th.control });
        ui.stroke(r, 5., ui.th.control_line, 1.);
        ui.say(value, BODY, r.x + 12., r.cy(), r.w - 36., ui.th.ink);
        ui.icon('\u{E70D}', 10., r.right() - 14., r.cy(), ui.th.ink2);
        ui.ring(st, r, 5.);
        if ui.clicked(id) {
            ui.open(id, true);
        }
    }

    fn card(&mut self, ui: &mut Ui, m: &Monitor, y: f32) -> f32 {
        let x = EDGE;
        let w = WIDTH - 2. * EDGE;
        let (inner_x, inner_w) = (x + 8., w - 16.);
        let s = self.settings.clone();
        let key = |name: &str| id_of(1, (name, &m.id));
        let has_color = m.shown(Feature::ColorTemperature, &s) && !m.caps.values(caps::COLOR_PRESET).is_empty();
        let has_input = m.shown(Feature::InputSource, &s) && !m.caps.values(caps::INPUT_SOURCE).is_empty();
        let has_power = m.shown(Feature::PowerState, &s) && !m.caps.values(caps::POWER_MODE).is_empty();
        let sliders = [(Feature::Brightness, BRIGHTNESS, tr("Brightness", "Brillo")), (Feature::Contrast, contrast_icon(), tr("Contrast", "Contraste")), (Feature::Volume, VOLUME, tr("Volume", "Volumen"))];
        let sliders: Vec<_> = sliders.into_iter().filter(|(f, ..)| m.shown(*f, &s)).collect();
        let rows = sliders.len() + m.shown(Feature::RefreshRate, &s) as usize + m.shown(Feature::Rotation, &s) as usize;
        let height = 8. + 32. + rows as f32 * (SLIDER + 8.) + 8.;
        let r = rect(x, y, w, height);
        ui.fill(r, 8., ui.th.card);
        ui.stroke(r, 8., ui.th.card_line, 1.);

        let top = y + 8.;
        // The monitor with its number.
        ui.icon(if m.internal { '\u{E7F8}' } else { '\u{E7F4}' }, 20., inner_x + 10., top + 16., ui.th.ink);
        ui.centered(&m.number.to_string(), CAPTION, rect(inner_x, top + 8., 20., 14.), ui.th.ink);
        let mut right = inner_x + inner_w;
        let leaves = self.can_leave();
        if has_input || has_power || leaves {
            right -= 32.;
            let id = key("more");
            let at = rect(right, top, 32., 32.);
            if Self::glyph(ui, id, at, '\u{E712}', tr("More options", "Más opciones"), true) {
                ui.open(id, true);
            }
            let mut list = vec![];
            let mut choices = vec![];
            for (on, f, code, header) in [(has_input, Feature::InputSource, caps::INPUT_SOURCE, tr("Input source", "Fuente de entrada")), (has_power, Feature::PowerState, caps::POWER_MODE, tr("Power state", "Estado de energía"))] {
                if !on {
                    continue;
                }
                list.push((header.to_string(), None, false));
                for &v in m.caps.values(code) {
                    list.push((data::value_label(&s.mappings, &m.id, code, v), Some(choices.len()), m.value(f) == v));
                    choices.push((f, v));
                }
            }
            if leaves {
                list.push((tr("Monitor", "Monitor").to_string(), None, false));
                list.push((tr("Disconnect", "Desconectar").to_string(), Some(choices.len()), false));
            }
            match self.list(ui, id, at, &list) {
                Some(i) if i == choices.len() => self.connect(&m.id, false),
                Some(i) => self.set(&m.id, choices[i].0, choices[i].1),
                None => {}
            }
        }
        if has_color {
            right -= 36.;
            let id = key("color");
            let at = rect(right, top, 32., 32.);
            if Self::glyph(ui, id, at, '\u{E790}', tr("Color temperature", "Temperatura de color"), true) {
                ui.open(id, true);
            }
            let values = m.caps.values(caps::COLOR_PRESET).to_vec();
            let mut list = vec![(tr("Color temperature", "Temperatura de color").to_string(), None, false)];
            list.extend(values.iter().enumerate().map(|(i, &v)| (data::value_label(&s.mappings, &m.id, caps::COLOR_PRESET, v), Some(i), m.color == v)));
            if let Some(i) = self.list(ui, id, at, &list) {
                self.set(&m.id, Feature::ColorTemperature, values[i]);
            }
        }
        if s.linked && m.supports(Feature::Brightness) {
            right -= 36.;
            let id = key("sync");
            let at = rect(right, top, 32., 32.);
            let out = s.excluded(&m.id);
            let name = if out { tr("Include this display in linked brightness", "Incluir esta pantalla en el brillo vinculado") } else { tr("Exclude from linked brightness", "Excluir del brillo vinculado") };
            if Self::glyph(ui, id, at, ' ', name, true) {
                self.toggle_excluded(&m.id);
            }
            ui.icon('\u{E71B}', 16., at.cx(), at.cy(), if out { ui.th.ink2 } else { ui.th.accent });
            if out {
                ui.line((at.cx() - 6., at.cy() + 6.), (at.cx() + 6., at.cy() - 6.), ui.th.ink2, 2.);
            }
        }
        // The last one stays: hiding is for the others.
        if self.monitors.iter().filter(|m| !m.hidden(&self.settings)).count() > 1 {
            right -= 36.;
            if Self::glyph(ui, key("hide"), rect(right, top, 32., 32.), '\u{ED1A}', tr("Hide this monitor", "Ocultar este monitor"), true) {
                self.set_hidden(&m.id, true);
            }
        }
        let title = self.title(m);
        ui.say(&title, BODY, inner_x + 28., top + 16., right - inner_x - 32., ui.th.ink);

        let mut row = top + 32. + 8.;
        for (f, glyph, name) in sliders {
            let id = key(name);
            ui.label = (format!("{title}: {name}"), String::new());
            let at = rect(inner_x, row, inner_w, SLIDER);
            if let Some(v) = self.slider_row(ui, id, at, glyph, name, m.value(f)) {
                self.set(&m.id, f, v);
                if f == Feature::Brightness && self.settings.linked && !self.settings.excluded(&m.id) {
                    // A monitor moved by hand in linked mode leaves the group, as in PowerToys.
                    self.toggle_excluded(&m.id);
                }
            }
            ui.label = Default::default();
            row += SLIDER + 8.;
        }
        if m.shown(Feature::RefreshRate, &s) {
            let about = tr("Refresh rate: how many times a second the picture is drawn. Higher looks smoother.", "Frecuencia de actualización: cuántas veces por segundo se dibuja la imagen. Cuanto más alta, más fluida se ve.");
            Self::sign(ui, key("rate"), rect(inner_x, row, inner_w, SLIDER), '\u{E7F4}', 14., about);
            let label = tr("Refresh rate", "Frecuencia de actualización");
            ui.say(label, BODY, inner_x + 28., row + 16., inner_w - 28. - 116., ui.th.ink);
            let id = key("rate");
            let at = rect(inner_x + inner_w - 112., row, 112., SLIDER);
            self.combo(ui, id, at, &format!("{} Hz", m.mode.rate), label);
            let rates = m.mode.rates.clone();
            let list: Vec<_> = rates.iter().enumerate().map(|(i, v)| (format!("{v} Hz"), Some(i), m.mode.rate == *v)).collect();
            if let Some(i) = self.list(ui, id, at, &list) {
                self.set(&m.id, Feature::RefreshRate, rates[i]);
            }
            row += SLIDER + 8.;
        }
        if m.shown(Feature::Rotation, &s) {
            let about = tr("Rotation: which way up the picture is, for a monitor that stands on its side.", "Rotación: hacia dónde está girada la imagen, para un monitor puesto de lado.");
            Self::sign(ui, key("rotation"), rect(inner_x, row, inner_w, SLIDER), '\u{E7AD}', 14., about);
            let names = [tr("Landscape", "Horizontal"), tr("Portrait", "Vertical"), tr("Landscape (flipped)", "Horizontal (volteado)"), tr("Portrait (flipped)", "Vertical (volteado)")];
            let id = key("rotation");
            let at = rect(inner_x + 28., row, inner_w - 28., SLIDER);
            self.combo(ui, id, at, names[m.mode.orientation.min(3) as usize], tr("Rotation", "Rotación"));
            let list: Vec<_> = names.iter().enumerate().map(|(i, n)| (n.to_string(), Some(i), m.mode.orientation == i as u32)).collect();
            if let Some(i) = self.list(ui, id, at, &list) {
                self.set(&m.id, Feature::Rotation, i as u32);
            }
        }
        y + height + 16.
    }

    /// A display with nothing to adjust here: one that is disconnected, or that only shows a picture.
    fn screen(&mut self, ui: &mut Ui, s: &Screen, y: f32) -> f32 {
        let r = rect(EDGE, y, WIDTH - 2. * EDGE, 52.);
        ui.fill(r, 8., ui.th.card);
        ui.stroke(r, 8., ui.th.card_line, 1.);
        let ink = if s.on { ui.th.ink } else { ui.th.ink2 };
        ui.icon(if s.internal { '\u{E7F8}' } else { '\u{E7F4}' }, 20., r.x + 18., r.cy(), ink);
        let label = if s.on { tr("Disconnect", "Desconectar") } else { tr("Connect", "Conectar") };
        let width = ui.button_width(label, None);
        let at = rect(r.right() - 8. - width, r.cy() - 16., width, 32.);
        let room = at.x - r.x - 44.;
        ui.say(&s.name, BODY, r.x + 36., y + 17., room, ink);
        ui.say(if s.on { tr("Connected", "Conectado") } else { tr("Disconnected", "Desconectado") }, CAPTION, r.x + 36., y + 36., room, ui.th.ink2);
        ui.label = (s.name.clone(), String::new());
        if ui.button(id_of(3, &s.id), at, label, None, Kind::Standard, true) {
            self.connect(&s.id, !s.on);
        }
        ui.label = Default::default();
        r.bottom() + 16.
    }

    fn all_displays(&mut self, ui: &mut Ui, y: f32) -> f32 {
        let (x, w) = (EDGE, WIDTH - 2. * EDGE);
        let r = rect(x, y, w, 8. + 36. + 8. + SLIDER + 8.);
        ui.fill(r, 8., ui.th.card);
        ui.stroke(r, 8., ui.th.card_line, 1.);
        ui.icon('\u{E975}', 16., x + 18., y + 26., ui.th.ink);
        ui.say(tr("All displays", "Todas las pantallas"), BODY, x + 36., y + 18., w - 44., ui.th.ink);
        let out = self.linkable().iter().filter(|m| self.settings.excluded(&m.id)).count();
        let linked = self.linkable().len() - out;
        let mut text = format!("{linked} {}", tr("linked", "vinculadas"));
        if out > 0 {
            text += &format!(" • {out} {}", tr("excluded", "excluidas"));
        }
        ui.say(&text, CAPTION, x + 36., y + 36., w - 44., ui.th.ink2);
        let at = rect(x + 8., y + 52., w - 16., SLIDER);
        let name = tr("All displays brightness", "Brillo de todas las pantallas");
        ui.label = (name.into(), String::new());
        if let Some(v) = self.slider_row(ui, ui.id("all"), at, BRIGHTNESS, name, self.linked_at) {
            self.set_linked(v);
        }
        ui.label = Default::default();
        r.bottom() + 16.
    }

    /// Says why monitors are missing, and offers to ask them anyway: PowerToys' maximum compatibility
    /// mode, with its warning, as it can upset some.
    fn silent_card(&mut self, ui: &mut Ui, y: f32) -> f32 {
        let text = tr(
            "Some monitors do not report what they can do, so they are left out. They can be asked anyway: they may go black for a moment, and a few react badly until they are turned off and on.",
            "Algunos monitores no dicen qué saben hacer y por eso no salen. Se les puede preguntar igualmente: puede que se queden en negro un momento, y unos pocos responden mal hasta que se apagan y se encienden."
        );
        let y = y + ui.info(EDGE, y, WIDTH - 2. * EDGE, Tone::Warn, text) + 8.;
        let label = tr("Ask them anyway", "Preguntarles igualmente");
        let width = ui.button_width(label, None);
        let id = ui.id("ask");
        if ui.button(id, rect(WIDTH - EDGE - width, y, width, 32.), label, None, Kind::Accent, true) {
            self.settings.max_compat = true;
            self.save("max_compatibility_mode", json!(true));
            self.discover(false, 0);
        }
        y + 32. + EDGE
    }

    /// Everything above the status bar; returns where it ends.
    fn content(&mut self, ui: &mut Ui, top: f32) -> f32 {
        let y = top + EDGE;
        if self.scanning {
            // PowerToys' ring: dots that chase each other.
            let turn = (ui.now / 100.) as usize;
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.;
                let (cx, cy) = (WIDTH / 2. + a.cos() * 10., y + 12. + a.sin() * 10.);
                let alpha = 0.2 + 0.8 * ((i + 8 - turn % 8) % 8) as f32 / 7.;
                ui.fill(rect(cx - 2., cy - 2., 4., 4.), 2., ui.th.accent.alpha(alpha));
            }
            ui.wake_at(ui.now + 100.);
            ui.centered(tr("Scanning monitors..", "Buscando monitores.."), CAPTION, rect(0., y + 40., WIDTH, 16.), ui.th.ink2);
            return y + 56. + EDGE;
        }
        let monitors: Vec<Monitor> = self.monitors.iter().filter(|m| !m.hidden(&self.settings)).cloned().collect();
        let leaves = self.can_leave();
        let others: Vec<Screen> = self.screens.iter().filter(|s| (!s.on || leaves) && !self.monitors.iter().any(|m| data::same_id(&m.id, &s.id))).cloned().collect();
        let mut y = y;
        if self.refused {
            let text = tr("Windows could not change that monitor. Check that it is turned on and that its cable is plugged in.", "Windows no ha podido cambiar ese monitor. Comprueba que está encendido y con el cable conectado.");
            y += ui.info(EDGE, y, WIDTH - 2. * EDGE, Tone::Warn, text) + EDGE;
        }
        if self.silent > 0 {
            y = self.silent_card(ui, y);
        } else if monitors.is_empty() && others.is_empty() {
            let text = if self.monitors.is_empty() { tr("No monitors detected", "No se detectó ningún monitor") } else { tr("All the monitors are hidden. The eye below brings them back.", "Todos los monitores están ocultos. El ojo de abajo los devuelve.") };
            let h = ui.info(EDGE, y, WIDTH - 2. * EDGE, Tone::Info, text);
            return y + h + EDGE;
        }
        if self.settings.linked {
            y = self.all_displays(ui, y);
            let name = tr("Individual displays", "Pantallas individuales");
            let id = ui.id("individual");
            let r = rect(EDGE, y - 8., WIDTH - 2. * EDGE, HEADER);
            let st = ui.node(id, r, Role::Expander(self.individual), name, true, 0);
            let end = ui.say(name, BODY, r.x, r.cy(), r.w, ui.th.ink);
            ui.icon(if self.individual { '\u{E70E}' } else { '\u{E70D}' }, 12., r.x + end + 14., r.cy(), ui.th.ink2);
            let from = r.x + end + 28.;
            ui.line((from, r.cy()), (r.right(), r.cy()), ui.th.line, 1.);
            ui.ring(st, r, 4.);
            if ui.clicked(id) {
                self.individual = !self.individual;
            }
            y = r.bottom() + 8.;
        }
        if !self.settings.linked || self.individual {
            for m in &monitors {
                y = self.card(ui, m, y);
            }
        } else {
            y += 8.;
        }
        for s in &others {
            y = self.screen(ui, s, y);
        }
        y
    }

    fn bar(&mut self, ui: &mut Ui, y: f32) {
        ui.line((0., y), (WIDTH, y), ui.th.line, 1.);
        let cy = y + BAR / 2.;
        let button = |x| rect(x, cy - 16., 32., 32.);
        if self.settings.profile_switcher && !self.profiles.is_empty() {
            let id = ui.id("profiles");
            let at = button(12.);
            if Self::glyph(ui, id, at, '\u{E748}', tr("Profiles", "Perfiles"), !self.scanning) {
                self.profiles = data::load_profiles(&self.root);
                ui.open(id, true);
            }
            let mut list = vec![(tr("Profiles", "Perfiles").to_string(), None, false)];
            list.extend(self.profiles.iter().enumerate().map(|(i, p)| (p.name.clone(), Some(i), false)));
            if let Some(i) = self.list(ui, id, at, &list) {
                let id = self.profiles[i].id;
                self.apply_profile(id);
            }
        }
        let mut x = if self.settings.profile_switcher && !self.profiles.is_empty() { 48. } else { 12. };
        for (back, glyph, name, key) in [(true, '\u{E7A7}', tr("Undo", "Deshacer"), VK_Z), (false, '\u{E7A6}', tr("Redo", "Rehacer"), VK_Y)] {
            let can = !self.scanning && !if back { &self.undo } else { &self.redo }.is_empty();
            let id = id_of(2, ("step", back));
            if Self::glyph(ui, id, button(x), glyph, name, can) || can && ui.shortcut(key, true) {
                self.step(back);
            }
            x += 36.;
        }
        let hidden: Vec<(String, String)> = self.monitors.iter().filter(|m| m.hidden(&self.settings)).map(|m| (m.id.clone(), self.title(m))).collect();
        if !hidden.is_empty() {
            let id = ui.id("hidden");
            let at = button(x);
            if Self::glyph(ui, id, at, '\u{E7B3}', tr("Hidden monitors", "Monitores ocultos"), !self.scanning) {
                ui.open(id, true);
            }
            let mut list = vec![(tr("Show again", "Volver a mostrar").to_string(), None, false)];
            list.extend(hidden.iter().enumerate().map(|(i, h)| (h.1.clone(), Some(i), false)));
            if let Some(i) = self.list(ui, id, at, &list) {
                self.set_hidden(&hidden[i].0, false);
            }
        }
        let mut x = WIDTH - 12. - 32.;
        let id = ui.id("settings");
        if Self::glyph(ui, id, button(x), '\u{E713}', tr("Settings", "Ajustes"), true) {
            if self.real {
                crate::settings_ui::open_page(&self.root, self.private, Default::default(), data::KEY);
            }
            self.hide(ui);
        }
        x -= 36.;
        let id = ui.id("refresh");
        let at = button(x);
        let name = tr("Rescan connected monitors", "Volver a buscar monitores");
        if Self::glyph(ui, id, at, '\u{E777}', name, !self.scanning) {
            if self.settings.identify_button {
                ui.open(id, true);
            } else {
                self.discover(false, 0);
            }
        }
        let list = [(tr("Refresh", "Actualizar").to_string(), Some(0), false), (tr("Identify monitors", "Identificar monitores").to_string(), Some(1), false)];
        match self.list(ui, id, at, &list) {
            Some(0) => self.discover(false, 0),
            Some(_) if self.real => {
                    let shown = self.monitors.iter().map(|m| (m.gdi.clone(), m.number)).collect();
                    ui.after.push(Box::new(move || super::process::identify(shown)));
            }
            _ => {}
        }
        x -= 36.;
        if self.settings.linked || self.linkable().len() >= 2 {
            let id = ui.id("link");
            let at = button(x);
            if self.settings.linked {
                ui.fill(at, 5., ui.th.chosen);
            }
            let name = tr("Link brightness across monitors", "Vincular el brillo de los monitores");
            if Self::glyph(ui, id, at, '\u{E71B}', name, !self.scanning) {
                self.toggle_link();
            }
        }
    }
}

impl View for Flyout {
    fn view(&mut self, ui: &mut Ui) {
        self.list_height = 0.;
        // A drag is written down when it ends.
        if !ui.holding() {
            self.note();
        }
        let area = rect(0., 0., WIDTH, (ui.size.1 - BAR).max(0.));
        let mut content = 0.;
        let id = ui.id("content");
        ui.scroll_area(id, area, |ui, top| {
            let end = self.content(ui, top);
            content = end - top;
            end
        });
        if !ui.holding() {
            self.note();
        }
        self.bar(ui, area.bottom());
        (ui.spin, ui.notches) = (0., 0.);
        let content = content.max(100. - BAR);
        let open = if self.list_height > 0. { self.list_height + 64. } else { 0. };
        self.wanted = (content + BAR).max(open).min(self.max_height).ceil();
        if self.real && (self.wanted - ui.size.1).abs() > 1. {
            let height = self.wanted;
            ui.after.push(Box::new(move || super::process::place(height)));
        }
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Signal => self.take(),
            Notice::Active(false) => ui.keep = true,
            // Escape only hides it.
            Notice::Closing if self.real => {
                ui.keep = true;
                self.hide(ui);
            }
            Notice::Message(text) => super::process::message(self, ui, &text),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{power_display::engine::tests::Fake, settings::Argb, ui::theme::Theme};
    use std::{cell::RefCell, rc::Rc};

    type Sent = Rc<RefCell<Vec<Cmd>>>;

    fn all_on(root: &std::path::Path, linked: bool) -> (Flyout, Sent) {
        let found = engine::discover(&mut Fake::desk(), false).0;
        let monitors: Vec<Value> = found.iter().map(|m| json!({"id": m.id, "enableContrast": true, "enableVolume": true, "enableColorTemperature": true, "enableInputSource": true, "enablePowerState": true, "enableRefreshRate": true, "enableRotation": true})).collect();
        Store::write(&Store { root: root.into() }.module_path(data::KEY), &json!({"properties": {"monitors": monitors, "linked_levels_active": linked}})).unwrap();
        data::save_profile(root, &Profile { id: 0, name: "Night".into(), monitors: vec![data::ProfileMonitor { id: found[1].id.clone(), brightness: Some(10), contrast: None, volume: None, color_temperature: Some(5) }] }).unwrap();
        let sent = Sent::default();
        let to = sent.clone();
        let mut view = Flyout::new(root.into(), true, Box::new(move |c| to.borrow_mut().push(c)), None);
        view.found(found);
        (view, sent)
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("toysrust-pd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn click(ui: &mut Ui, view: &mut Flyout, name: &str) {
        let id = ui.nodes.iter().find(|n| n.name == name && n.enabled).unwrap_or_else(|| panic!("no {name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id;
        ui.click(view, id);
        ui.pass(view);
    }

    fn start(view: &mut Flyout) -> Ui {
        let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
        ui.size = (WIDTH, 2000.);
        ui.motion = false;
        view.max_height = 2000.;
        ui.pass(view);
        ui
    }

    #[test]
    fn linking_excluding_and_profiles() {
        let root = temp("flyout");
        let (mut view, sent) = all_on(&root, false);
        let mut ui = start(&mut view);
        let sets = |sent: &Sent| sent.borrow_mut().drain(..).filter(|c| matches!(c, Cmd::Set(..))).count();
        assert_eq!(sets(&sent), 0, "showing changes nothing");
        // Linking takes all to the level of the first.
        click(&mut ui, &mut view, tr("Link brightness across monitors", "Vincular el brillo de los monitores"));
        assert!(view.settings.linked && Settings::load(&root).unwrap().linked);
        let level = view.monitors[0].brightness;
        assert!(view.monitors.iter().all(|m| m.brightness == level));
        assert_eq!(sets(&sent), 2);
        // The shortcuts work with the wheel off, on every monitor.
        assert!(view.settings.wheel_mode == WheelMode::Off);
        view.wheel(false, "");
        assert_eq!(sets(&sent), 0);
        view.keys(false, "");
        assert!(sets(&sent) > 0 && view.monitors.iter().all(|m| m.brightness == level - 5));
        view.keys(true, "");
        sets(&sent);
        // A profile gives each its own again.
        click(&mut ui, &mut view, tr("Profiles", "Perfiles"));
        click(&mut ui, &mut view, "Night");
        assert!(!view.settings.linked);
        assert_eq!(view.monitors[1].brightness, 10);
        assert_eq!(sets(&sent), 2);
        assert!(!ui.any_popup());
        // The LightSwitch theme applies the chosen profile, and only if enabled.
        let id = view.profiles[0].id;
        let light = |on| Store::write(&Store { root: root.clone() }.module_path("LightSwitch"), &json!({"properties": {"enableDarkModeProfile": {"value": on}, "darkModeProfileId": {"value": id}}})).unwrap();
        view.monitors[1].brightness = 90;
        light(false);
        view.theme_changed(true);
        assert_eq!(sets(&sent), 0);
        light(true);
        view.theme_changed(true);
        assert_eq!(view.monitors[1].brightness, 10);
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_wheel_moves_a_slider_little_by_little() {
        let root = temp("wheel");
        let (mut view, _) = all_on(&root, false);
        let mut ui = start(&mut view);
        let at = ui.nodes.iter().find(|n| matches!(n.role, Role::Slider { .. })).map(|n| (n.rect.cx(), n.rect.cy())).unwrap();
        ui.mouse_move(&mut view, at);
        let was = view.monitors[0].brightness;
        ui.wheel(at, 3., 1.);
        ui.pass(&mut view);
        assert_eq!(view.monitors[0].brightness, was + 5, "a notch of a mouse");
        for _ in 0..32 {
            ui.wheel(at, -0.09375, -0.03125);
            ui.pass(&mut view);
        }
        assert_eq!(view.monitors[0].brightness, was, "a touchpad, in all as much");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn hiding_undoing_and_redoing() {
        let root = temp("undo");
        let (mut view, sent) = all_on(&root, false);
        let mut ui = start(&mut view);
        let (undo, redo) = (tr("Undo", "Deshacer"), tr("Redo", "Rehacer"));
        let can = |ui: &Ui, name: &str| ui.nodes.iter().any(|n| n.name == name && n.enabled);
        assert!(!can(&ui, undo) && !can(&ui, redo), "nothing to undo yet");
        // The icon of each slider is there for the pointer, so that it can say what it is.
        for n in ui.nodes.iter().filter(|n| matches!(n.role, Role::Slider { .. })) {
            let icon = ui.node_at((EDGE + 18., n.rect.cy())).expect("an icon");
            assert_eq!(icon.id, id_of(n.id, "sign"), "{}", n.name);
            assert!(!n.help.is_empty(), "{}", n.name);
        }
        let id = view.monitors[1].id.clone();
        let was = view.monitors[1].brightness;
        // Several moves of one slider in a row are one step.
        for v in [was + 1, was + 2, was + 3] {
            view.set(&id, Feature::Brightness, v);
            ui.pass(&mut view);
        }
        view.set(&id, Feature::Contrast, 20);
        ui.pass(&mut view);
        assert_eq!(view.undo.len(), 2);
        ui.pass(&mut view);
        click(&mut ui, &mut view, undo);
        assert_eq!((view.monitors[1].contrast, view.monitors[1].brightness), (75, was + 3));
        click(&mut ui, &mut view, undo);
        assert_eq!(view.monitors[1].brightness, was);
        assert_eq!(sent.borrow().last(), Some(&Cmd::Set(id.clone(), Feature::Brightness, was)), "the monitor is told");
        assert!(!can(&ui, undo));
        click(&mut ui, &mut view, redo);
        assert_eq!(view.monitors[1].brightness, was + 3);
        // Something new leaves nothing to redo.
        let cards = |ui: &Ui| ui.nodes.iter().filter(|n| n.name == tr("Hide this monitor", "Ocultar este monitor")).count();
        assert_eq!(cards(&ui), 3);
        click(&mut ui, &mut view, tr("Hide this monitor", "Ocultar este monitor"));
        ui.pass(&mut view);
        assert!(!can(&ui, redo) && cards(&ui) == 2);
        let first = view.monitors[0].clone();
        assert!(first.hidden(&Settings::load(&root).unwrap()), "it stays hidden the next time");
        click(&mut ui, &mut view, undo);
        ui.pass(&mut view);
        assert!(cards(&ui) == 3 && !first.hidden(&Settings::load(&root).unwrap()));
        click(&mut ui, &mut view, redo);
        ui.pass(&mut view);
        // The eye brings it back.
        click(&mut ui, &mut view, tr("Hidden monitors", "Monitores ocultos"));
        let title = view.title(&first);
        click(&mut ui, &mut view, &title);
        ui.pass(&mut view);
        assert_eq!(cards(&ui), 3);
        // A new search is not a change of the user.
        let steps = view.undo.len();
        let mut found = view.monitors.clone();
        found[1].brightness = 5;
        view.found(found);
        ui.pass(&mut view);
        assert_eq!(view.undo.len(), steps);
        // The last monitor in sight cannot be hidden.
        click(&mut ui, &mut view, tr("Hide this monitor", "Ocultar este monitor"));
        ui.pass(&mut view);
        click(&mut ui, &mut view, tr("Hide this monitor", "Ocultar este monitor"));
        ui.pass(&mut view);
        assert_eq!(cards(&ui), 0);
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
        let _ = std::fs::remove_dir_all(root);
    }

    fn silent(root: &std::path::Path) -> (Flyout, Sent) {
        let sent = Sent::default();
        let to = sent.clone();
        let mut view = Flyout::new(root.into(), true, Box::new(move |c| to.borrow_mut().push(c)), None);
        view.silent = 2;
        view.found(vec![]);
        (view, sent)
    }

    #[test]
    fn silent_monitors_are_explained_and_can_be_asked() {
        let root = temp("silent");
        let (mut view, sent) = silent(&root);
        let mut ui = start(&mut view);
        assert!(sent.borrow().is_empty(), "nothing is asked without permission");
        click(&mut ui, &mut view, tr("Ask them anyway", "Preguntarles igualmente"));
        assert_eq!(*sent.borrow(), [Cmd::Discover { max_compat: true, restore: false, delay: 0 }]);
        assert!(view.scanning && Settings::load(&root).unwrap().max_compat);
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn monitors_leave_and_come_back() {
        let root = temp("connect");
        let (mut view, sent) = all_on(&root, false);
        let mut ui = start(&mut view);
        let (off, on, more) = (tr("Disconnect", "Desconectar"), tr("Connect", "Conectar"), tr("More options", "Más opciones"));
        // Not known yet, or the only one: it cannot leave.
        click(&mut ui, &mut view, more);
        assert!(!ui.nodes.iter().any(|n| n.name == off));
        ui.close_popup();
        let mut desk = Fake::desk();
        desk.targets.push(engine::Target { id: "tv".into(), name: "TV".into(), ..Default::default() });
        view.screens = engine::Hardware::screens(&mut desk);
        ui.pass(&mut view);
        click(&mut ui, &mut view, more);
        click(&mut ui, &mut view, off);
        let gone = view.monitors[0].id.clone();
        assert_eq!(sent.borrow().last(), Some(&Cmd::Connect(gone.clone(), false)));
        assert!(view.scanning);
        // The answer: it is below, to connect it again, and so is the TV, which has no controls.
        assert!(engine::Hardware::connect(&mut desk, &gone, false));
        view.screens = engine::Hardware::screens(&mut desk);
        view.found(engine::discover(&mut desk, false).0);
        ui.pass(&mut view);
        assert!(ui.nodes.iter().any(|n| n.name == format!("TV: {off}")));
        click(&mut ui, &mut view, &format!("Built-in display: {on}"));
        assert_eq!(sent.borrow().last(), Some(&Cmd::Connect(gone, true)));
        // Windows says no.
        (view.scanning, view.refused) = (false, true);
        ui.pass(&mut view);
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
        let _ = std::fs::remove_dir_all(root);
    }

    /// `cargo test capture_flyout -- --ignored`
    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture_flyout() {
        for (name, linked) in [("power-display", false), ("power-display-linked", true)] {
            let root = temp(name);
            let height = {
                let (mut view, _) = all_on(&root, linked);
                start(&mut view);
                view.wanted
            };
            let at = root.clone();
            crate::settings_ui::tests::capture::shot(name, (WIDTH, height), true, move || Box::new(all_on(&at, linked).0));
            let _ = std::fs::remove_dir_all(root);
        }
        let root = temp("shot-hidden");
        let make = |root: &std::path::Path| {
            let mut view = all_on(root, false).0;
            let id = view.monitors[2].id.clone();
            view.set_hidden(&id, true);
            view
        };
        let height = {
            let mut view = make(&root);
            start(&mut view);
            view.wanted
        };
        let at = root.clone();
        crate::settings_ui::tests::capture::shot("power-display-hidden", (WIDTH, height), true, move || Box::new(make(&at)));
        let _ = std::fs::remove_dir_all(root);
        let root = temp("shot-off");
        let make = |root: &std::path::Path| {
            let mut view = all_on(root, false).0;
            let mut desk = Fake::desk();
            desk.off.push(engine::Target { id: "tv".into(), name: "LG TV".into(), ..Default::default() });
            view.screens = engine::Hardware::screens(&mut desk);
            view
        };
        let height = {
            let mut view = make(&root);
            start(&mut view);
            view.wanted
        };
        let at = root.clone();
        crate::settings_ui::tests::capture::shot("power-display-off", (WIDTH, height), true, move || Box::new(make(&at)));
        let _ = std::fs::remove_dir_all(root);
        let root = temp("shot-silent");
        let height = {
            let mut view = silent(&root).0;
            start(&mut view);
            view.wanted
        };
        let at = root.clone();
        crate::settings_ui::tests::capture::shot("power-display-silent", (WIDTH, height), true, move || Box::new(silent(&at).0));
        let _ = std::fs::remove_dir_all(root);
    }
}
