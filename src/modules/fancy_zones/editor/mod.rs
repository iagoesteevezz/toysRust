//! FancyZones' layout editor: choosing and managing layouts. It runs in its own process, writes the
//! same files as PowerToys' editor and the running module picks them up by itself.
mod canvas;
mod full;
mod grid;

use super::areas::{self, Place};
use crate::{
    app::{log_err, tr},
    settings::{Props, Store},
    sys,
    ui::{Id, Notice, Ui, View, gfx::*, id_of, widgets::{Kind as Button, *}},
    zone_store::{TEMPLATE_KINDS, ZoneStore},
    zones::{CustomLayout, Guid, Kind, Layout, LayoutData, Shape, template_grid},
};
use std::{io, path::Path};
use windows::Win32::{
    Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint, MonitorFromWindow},
    System::Com::CoCreateGuid,
    UI::{Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::GetForegroundWindow},
};

pub const SIZE: (f32, f32) = (980., 660.);
pub const MIN_SIZE: (f32, f32) = (780., 520.);
const PANEL: f32 = 288.;
const CARD: (f32, f32) = (188., 138.);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Which {
    /// Index into `TEMPLATE_KINDS`.
    Template(usize),
    Custom(Guid),
}

pub struct Editor {
    store: ZoneStore,
    monitors: Vec<Place>,
    current: usize,
    templates: [LayoutData; 6],
    /// Editing the zones of a layout over the monitor.
    screen: Option<full::Screen>,
    /// Name and whether it is a canvas, while the dialog for a new layout is open.
    new: (String, bool),
    /// The layout the delete confirmation is about.
    doomed: Option<Guid>,
    error: Option<String>,
}

fn template_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Blank => tr("No layout", "Sin diseño"),
        Kind::Focus => tr("Focus", "Foco"),
        Kind::Columns => tr("Columns", "Columnas"),
        Kind::Rows => tr("Rows", "Filas"),
        Kind::Grid => tr("Grid", "Cuadrícula"),
        Kind::PriorityGrid => tr("Priority grid", "Cuadrícula con prioridad"),
        Kind::Custom => tr("Custom", "Personalizado"),
    }
}

fn new_guid() -> Guid {
    Guid(unsafe { CoCreateGuid() }.map_or(0, |g| g.to_u128()))
}

/// The monitor to start with: the one under the pointer or, with the setting off, of the active window.
fn starting_monitor(places: &[Place], at_cursor: bool) -> usize {
    let m = unsafe { if at_cursor { MonitorFromPoint(sys::cursor(), MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) } };
    places.iter().position(|p| p.monitor == m).unwrap_or(0)
}

/// Name for a copy: "name (n)", with the next number free.
fn copy_name<'a>(name: &str, all: impl Iterator<Item = &'a str>) -> String {
    let base = name.rfind('(').map_or(name, |i| name[..i].trim_end());
    let number = |n: &str| n.starts_with(base).then(|| n.rsplit_once('(')?.1.strip_suffix(')')?.parse::<u32>().ok()).flatten();
    format!("{base} ({})", all.filter_map(number).max().unwrap_or(0) + 1)
}

impl Editor {
    pub fn new(root: &Path) -> Self {
        let settings = Store { root: root.into() };
        let doc = Store::read(&settings.module_path("FancyZones")).unwrap_or_default();
        let span = Props(&doc).bool("fancyzones_span_zones_across_monitors", false);
        let mut places = areas::places(span, areas::desktops().0).0;
        // Left to right, as they are numbered on screen.
        places.sort_by_key(|p| (p.rect.left, p.rect.top));
        let current = starting_monitor(&places, Props(&doc).bool("use_cursorpos_editor_startupscreen", true));
        Self::with(root, places, current)
    }
    fn with(root: &Path, monitors: Vec<Place>, current: usize) -> Self {
        let store = ZoneStore::new(root.join("FancyZones"));
        let templates = store.templates();
        Self { store, monitors, current, templates, screen: None, new: Default::default(), doomed: None, error: None }
    }
    fn done(&mut self, r: io::Result<()>) {
        self.error = r.as_ref().err().map(ToString::to_string);
        log_err("fancy zones data", r);
    }

    // ---- the layouts -------------------------------------------------------

    /// The layout of the chosen monitor.
    fn applied(&self) -> LayoutData {
        let Some(m) = self.monitors.get(self.current) else { return LayoutData::default() };
        self.store.layout(&m.id).unwrap_or_else(|| self.store.default_layout(m.rect.width() < m.rect.height()))
    }
    fn which(data: LayoutData) -> Which {
        match TEMPLATE_KINDS.iter().position(|k| *k == data.kind) {
            Some(i) => Which::Template(i),
            None => Which::Custom(data.uuid),
        }
    }
    /// The values a layout would be applied with.
    fn data(&self, which: Which) -> Option<LayoutData> {
        match which {
            // What this monitor already uses goes first.
            Which::Template(i) => Some(Some(self.applied()).filter(|a| a.kind == TEMPLATE_KINDS[i]).unwrap_or(self.templates[i])),
            Which::Custom(id) => self.store.custom(id).map(|c| c.data),
        }
    }
    fn apply(&mut self, which: Which) {
        let (Some(data), Some(m)) = (self.data(which), self.monitors.get(self.current)) else { return };
        self.store.set_layout(&m.id, data);
        let r = self.store.save_applied();
        self.done(r);
    }
    /// Changes the values of the layout the chosen monitor uses, and of whatever else refers to it.
    fn change(&mut self, data: LayoutData) {
        let r = self.try_change(data);
        self.done(r);
    }
    fn try_change(&mut self, data: LayoutData) -> io::Result<()> {
        let which = Self::which(data);
        match which {
            Which::Template(i) => {
                self.templates[i] = data;
                self.store.save_templates(&self.templates)?;
                if let Some(m) = self.monitors.get(self.current) {
                    self.store.set_layout(&m.id, data);
                }
            }
            Which::Custom(id) => {
                let Some(mut c) = self.store.custom(id).cloned() else { return Ok(()) };
                c.data = data;
                self.store.save_custom(&c)?;
                self.store.applied.iter_mut().filter(|a| a.1.uuid == id).for_each(|a| a.1 = data);
            }
        }
        self.store.save_applied()?;
        for vertical in [false, true] {
            let d = self.store.default_layout(vertical);
            if Self::which(d) == which && d != data {
                self.store.set_default(vertical, data)?;
            }
        }
        Ok(())
    }
    fn rename(&mut self, id: Guid, name: &str) {
        let Some(mut c) = self.store.custom(id).cloned() else { return };
        if name.trim().is_empty() || c.name == name {
            return;
        }
        c.name = name.into();
        let r = self.store.save_custom(&c);
        self.done(r);
    }
    /// A custom layout with the same zones as `which` shows on the chosen monitor.
    fn duplicate(&mut self, which: Which) {
        let Some(m) = self.monitors.get(self.current) else { return };
        let names = self.store.custom.iter().map(|c| c.name.as_str());
        let copy = match which {
            Which::Custom(id) => self.store.custom(id).map(|c| CustomLayout { name: copy_name(&c.name, names), ..c.clone() }),
            Which::Template(i) => self.data(which).and_then(|d| {
                // In the units of the screen, as PowerToys' editor records canvases.
                let size = (m.rect.width() * 96 / m.dpi as i32, m.rect.height() * 96 / m.dpi as i32);
                let shape = match d.kind {
                    Kind::Focus => {
                        let zones = Layout::new(d, None, size.0, size.1, 96).zones.values().map(|r| [r.left, r.top, r.width(), r.height()]).collect();
                        Some(Shape::Canvas { size, zones })
                    }
                    k => template_grid(k, d.zone_count),
                };
                Some(CustomLayout { name: copy_name(template_name(TEMPLATE_KINDS[i]), names), shape: shape?, data: LayoutData { kind: Kind::Custom, ..d } })
            }),
        };
        let Some(mut copy) = copy else { return };
        copy.data.uuid = new_guid();
        let r = self.store.save_custom(&copy);
        self.done(r);
    }
    /// Its quick key and default go with it; monitors that used it are left without a layout.
    fn delete(&mut self, id: Guid) {
        let r = self.try_delete(id);
        self.done(r);
    }
    fn try_delete(&mut self, id: Guid) -> io::Result<()> {
        for vertical in [false, true] {
            if self.store.default_layout(vertical).uuid == id {
                let kind = if vertical { Kind::Rows } else { Kind::PriorityGrid };
                self.store.set_default(vertical, LayoutData { kind, ..Default::default() })?;
            }
        }
        if self.store.hotkeys.values().any(|v| *v == id) {
            self.store.hotkeys.retain(|_, v| *v != id);
            self.store.save_hotkeys()?;
        }
        self.store.remove_custom(id)?;
        let blank = self.templates[0];
        self.store.applied.iter_mut().filter(|a| a.1.uuid == id).for_each(|a| a.1 = blank);
        self.store.save_applied()
    }
    fn set_key(&mut self, id: Guid, key: Option<i32>) {
        self.store.hotkeys.retain(|_, v| *v != id);
        if let Some(k) = key {
            self.store.hotkeys.insert(k, id);
        }
        let r = self.store.save_hotkeys();
        self.done(r);
    }
    /// Starts editing the zones of a custom layout, or of a new one if it is not saved yet.
    fn edit(&mut self, ui: &mut Ui, layout: CustomLayout) {
        let Some(m) = self.monitors.get(self.current) else { return };
        ui.full = Some((m.rect.left, m.rect.top, m.rect.right, m.rect.bottom));
        let mut screen = full::Screen::new(layout);
        screen.fit((m.rect.width() * 96 / m.dpi as i32, m.rect.height() * 96 / m.dpi as i32));
        self.screen = Some(screen);
    }
    fn start_new(&mut self, ui: &mut Ui) {
        let (name, on_canvas) = std::mem::take(&mut self.new);
        let data = LayoutData { kind: Kind::Custom, uuid: new_guid(), ..Default::default() };
        let shape = if on_canvas { Shape::Canvas { size: (0, 0), zones: vec![] } } else { let g = grid::Grid::single(); Shape::Grid { rows: g.rows, columns: g.columns, map: g.map } };
        self.edit(ui, CustomLayout { name, shape, data });
    }
    /// The zone editor finished; `saved` has the result unless it was cancelled.
    fn finish(&mut self, ui: &mut Ui, saved: Option<CustomLayout>) {
        (self.screen, ui.full) = (None, None);
        let Some(layout) = saved else { return };
        let id = layout.data.uuid;
        let r = self.store.save_custom(&layout);
        self.done(r);
        self.apply(Which::Custom(id));
        // Other monitors with this layout get the new values too.
        if let Some(d) = self.data(Which::Custom(id)) {
            self.change(d);
        }
    }

    // ---- the window --------------------------------------------------------

    /// Zones of a layout, drawn small as they would be on the chosen monitor.
    fn thumbnail(&self, ui: &mut Ui, r: Rect, data: LayoutData) {
        let Some(m) = self.monitors.get(self.current) else { return };
        let (w, h) = (m.rect.width(), m.rect.height());
        let k = (r.w / w as f32).min(r.h / h as f32);
        let screen = rect(r.x + (r.w - w as f32 * k) / 2., r.y + (r.h - h as f32 * k) / 2., w as f32 * k, h as f32 * k);
        ui.fill(screen, 3., ui.th.control);
        let layout = Layout::new(data, self.store.custom(data.uuid).map(|c| &c.shape), w, h, m.dpi);
        for z in layout.zones.values() {
            let z = rect(screen.x + z.left as f32 * k, screen.y + z.top as f32 * k, z.width() as f32 * k, z.height() as f32 * k).inset(0.5, 0.5);
            ui.fill(z, 2., ui.th.accent.alpha(0.28));
            ui.stroke(z, 2., ui.th.accent, 1.);
        }
        ui.stroke(screen, 3., ui.th.control_line, 1.);
    }
    fn card(&self, ui: &mut Ui, id: Id, r: Rect, (name, data): (&str, LayoutData), chosen: bool, key: Option<i32>) -> bool {
        let st = ui.node(id, r, crate::ui::Role::ListItem(chosen), name, true, id_of(0, "cards"));
        ui.fill(r, 7., if st.hover || st.press { ui.th.control_hover } else { ui.th.card });
        ui.stroke(r, 7., if chosen { ui.th.accent } else { ui.th.line }, if chosen { 2. } else { 1. });
        let screen = rect(r.x + 12., r.y + 12., r.w - 24., r.h - 48.);
        ui.straight(screen, |ui| self.thumbnail(ui, screen, data));
        let mut right = r.right() - 10.;
        if let Some(k) = key {
            let badge = rect(right - 18., r.bottom() - 27., 18., 18.);
            ui.fill(badge, 4., ui.th.control);
            ui.centered(&k.to_string(), CAPTION, badge, ui.th.ink2);
            right -= 24.;
        }
        ui.say(name, BODY, r.x + 12., r.bottom() - 18., right - r.x - 12., ui.th.ink);
        ui.ring(st, r.inset(3., 3.), 5.);
        ui.clicked(id)
    }
    /// Cards in rows from `y` down. Returns where they end.
    fn cards(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let columns = (((w + 12.) / (CARD.0 + 12.)) as usize).max(1);
        let at = |i: usize, y: f32| rect(x + (i % columns) as f32 * (CARD.0 + 12.), y + (i / columns) as f32 * (CARD.1 + 12.), CARD.0, CARD.1);
        let height = |n: usize| n.div_ceil(columns) as f32 * (CARD.1 + 12.);
        let applied = Self::which(self.applied());
        let mut clicked = None;

        ui.heading(tr("Templates", "Plantillas"), HEADING, x, y + 10., w);
        let y = y + 30.;
        for (i, kind) in TEMPLATE_KINDS.iter().enumerate() {
            let which = Which::Template(i);
            let Some(data) = self.data(which) else { continue };
            if self.card(ui, ui.id(("template", i)), at(i, y), (template_name(*kind), data), applied == which, None) {
                clicked = Some(which);
            }
        }
        let y = y + height(TEMPLATE_KINDS.len()) + 8.;
        ui.heading(tr("Custom", "Personalizados"), HEADING, x, y + 10., w);
        let y = y + 30.;
        for (i, c) in self.store.custom.iter().enumerate() {
            let which = Which::Custom(c.data.uuid);
            let key = self.store.hotkeys.iter().find(|h| *h.1 == c.data.uuid).map(|h| *h.0);
            if self.card(ui, ui.id(("custom", c.data.uuid.0)), at(i, y), (&c.name, c.data), applied == which, key) {
                clicked = Some(which);
            }
        }
        let n = self.store.custom.len();
        let add = ui.id("new");
        let r = at(n, y);
        if ui.button(add, rect(r.x, r.y, r.w, r.h), tr("New layout", "Nuevo diseño"), Some('\u{E710}'), Button::Standard, true) {
            self.new = (format!("{} {}", tr("Custom layout", "Diseño personalizado"), n + 1), false);
            ui.open(add, false);
        }
        let buttons = [(tr("Create", "Crear"), Button::Accent, !self.new.0.trim().is_empty()), (tr("Cancel", "Cancelar"), Button::Standard, true)];
        let (mut name, mut on_canvas) = (self.new.0.clone(), self.new.1);
        let pressed = ui.dialog(add, tr("New layout", "Nuevo diseño"), 380., 116., &buttons, |ui, r| {
            let id = ui.id("new name");
            ui.label = (tr("Name", "Nombre").into(), String::new());
            if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(id, rect(r.x, r.y + 8., r.w, ROW), &name, BoxOpts::default()) {
                name = s;
            }
            ui.label = Default::default();
            ui.say(tr("Type of layout", "Tipo de diseño"), BODY, r.x, r.y + 80., r.w - 160., ui.th.ink);
            if let Some(i) = ui.segmented(ui.id("kind"), r.right(), r.y + 80., &[tr("Grid", "Cuadrícula"), tr("Canvas", "Lienzo")], Some(on_canvas as usize), true) {
                on_canvas = i == 1;
            }
        });
        self.new = (name, on_canvas);
        match pressed {
            Some(0) => {
                ui.close_popup();
                self.start_new(ui);
            }
            Some(_) => ui.close_popup(),
            None => {}
        }
        if let Some(which) = clicked {
            self.apply(which);
        }
        y + height(n + 1)
    }

    /// Properties of the layout the monitor uses.
    fn panel(&mut self, ui: &mut Ui, r: Rect) {
        ui.card(r);
        let data = self.applied();
        let which = Self::which(data);
        let custom = self.store.custom(data.uuid).filter(|_| data.kind == Kind::Custom).cloned();
        let (x, w) = (r.x + 16., r.w - 32.);
        let title = custom.as_ref().map_or(template_name(data.kind), |c| c.name.as_str()).to_string();
        ui.heading(&title, HEADING, x, r.y + 24., w);
        if data.kind == Kind::Custom && custom.is_none() {
            return;
        }
        let mut y = r.y + 46.;
        let mut changed = data;
        if let Some(c) = &custom {
            let id = ui.id(("name", c.data.uuid.0));
            ui.label = (tr("Name", "Nombre").into(), String::new());
            if let Typed::Done(s) = ui.text_box(id, rect(x, y, w, ROW), &c.name, BoxOpts::default()) {
                self.rename(c.data.uuid, &s);
            }
            ui.label = Default::default();
            y += ROW + 10.;
        }
        let on_grid = match &custom {
            Some(c) => matches!(c.shape, Shape::Grid { .. }),
            None => !matches!(data.kind, Kind::Blank | Kind::Focus),
        };
        let line = |ui: &mut Ui, y: f32, label: &str, room: f32| {
            ui.say_whole(label, x, y + ROW / 2., w - room - 8., ui.th.ink);
            ui.label = (label.into(), String::new());
        };
        let mut number = |ui: &mut Ui, name: &str, label: &str, value: i32, span: (f64, f64), enabled: bool| {
            line(ui, y, label, 88.);
            let new = ui.number(ui.id((name, data.uuid.0, data.kind.name())), rect(x + w - 88., y, 88., ROW), value as f64, Span { min: span.0, max: span.1, step: 1. }, enabled);
            ui.label = Default::default();
            y += ROW + 8.;
            new.map_or(value, |v| v as i32)
        };
        if custom.is_none() && data.kind != Kind::Blank {
            changed.zone_count = number(ui, "count", tr("Number of zones", "Número de zonas"), data.zone_count, (1., 128.), true);
        }
        if on_grid {
            changed.spacing = number(ui, "gap", tr("Spacing", "Separación"), data.spacing, (0., 1000.), data.show_spacing);
        }
        if data.kind != Kind::Blank {
            changed.radius = number(ui, "radius", tr("Highlight distance", "Distancia de resaltado"), data.radius, (0., 1000.), true);
        }
        let switch = |ui: &mut Ui, y: &mut f32, name: &str, label: &str, on: bool, enabled: bool| {
            line(ui, *y, label, 40.);
            let hit = ui.toggle(ui.id(name), x + w, *y + ROW / 2., on, enabled);
            ui.label = Default::default();
            *y += ROW + 4.;
            hit
        };
        if on_grid && switch(ui, &mut y, "show gap", tr("Space around zones", "Espacio entre zonas"), data.show_spacing, true) {
            changed.show_spacing = !data.show_spacing;
        }
        if changed != data {
            self.change(changed);
        }
        for (vertical, label) in [(false, tr("Default for horizontal", "Predeterminado horizontal")), (true, tr("Default for vertical", "Predeterminado vertical"))] {
            let is = Self::which(self.store.default_layout(vertical)) == which;
            // There is always a default: it moves by choosing another.
            if switch(ui, &mut y, ["horizontal", "vertical"][vertical as usize], label, is, !is) {
                let r = self.store.set_default(vertical, changed);
                self.done(r);
            }
        }
        if let Some(c) = &custom {
            let id = c.data.uuid;
            let free: Vec<i32> = (0..10).filter(|k| self.store.hotkeys.get(k).is_none_or(|v| *v == id)).collect();
            let none = tr("None", "Ninguna").to_string();
            let names: Vec<String> = std::iter::once(none).chain(free.iter().map(|k| k.to_string())).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let now = free.iter().position(|k| self.store.hotkeys.get(k) == Some(&id)).map_or(0, |i| i + 1);
            line(ui, y, tr("Quick switch key", "Tecla de cambio rápido"), 100.);
            if let Some(i) = ui.dropdown(ui.id(("key", id.0)), rect(x + w - 100., y, 100., ROW), &names, Some(now), true) {
                self.set_key(id, i.checked_sub(1).map(|i| free[i]));
            }
            ui.label = Default::default();
            y += ROW + 8.;
        }

        y += 8.;
        let half = (w - 8.) / 2.;
        if let Some(c) = &custom
            && ui.button(ui.id("edit"), rect(x, y, w, ROW), tr("Edit zones", "Editar zonas"), Some('\u{E70F}'), Button::Accent, true)
        {
            self.edit(ui, c.clone());
        }
        y += if custom.is_some() { ROW + 8. } else { 0. };
        if data.kind != Kind::Blank && ui.button(ui.id("duplicate"), rect(x, y, if custom.is_some() { half } else { w }, ROW), tr("Duplicate", "Duplicar"), None, Button::Standard, true) {
            self.duplicate(which);
        }
        let delete = ui.id("delete");
        if let Some(c) = &custom
            && ui.button(delete, rect(x + half + 8., y, half, ROW), tr("Delete", "Eliminar"), None, Button::Standard, true)
        {
            self.doomed = Some(c.data.uuid);
            ui.open(delete, false);
        }
        let buttons = [(tr("Delete", "Eliminar"), Button::Accent, true), (tr("Cancel", "Cancelar"), Button::Standard, true)];
        let pressed = ui.dialog(delete, tr("Delete the layout?", "¿Eliminar el diseño?"), 360., 48., &buttons, |ui, r| {
            ui.paragraph(tr("This cannot be undone.", "No se puede deshacer."), BODY, r.x, r.y + 8., r.w, ui.th.ink2);
        });
        if let Some(i) = pressed {
            ui.close_popup();
            if let Some(id) = self.doomed.take().filter(|_| i == 0) {
                self.delete(id);
            }
        }
    }

    fn picker(&mut self, ui: &mut Ui) {
        let (w, h) = ui.size;
        ui.close |= ui.shortcut(VK_ESCAPE, false);
        ui.heading(tr("FancyZones layouts", "Diseños de FancyZones"), Style { size: 18., ..TITLE }, 16., 24., w - 170.);
        ui.caption_buttons();
        let names: Vec<String> = self.monitors.iter().enumerate().map(|(i, m)| format!("{} · {}×{}", i + 1, m.rect.width(), m.rect.height())).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut y = 52.;
        ui.say(tr("Monitor", "Monitor"), BODY, 16., y + 16., 100., ui.th.ink2);
        let chosen = ui.id("monitor");
        ui.label = (tr("Monitor", "Monitor").into(), String::new());
        let width = ui.segmented_width(&names).min(w - 110.);
        if let Some(i) = ui.segmented(chosen, 90. + width, y + 16., &names, Some(self.current), true) {
            self.current = i;
        }
        ui.label = Default::default();
        y += 44.;
        if let Some(e) = &self.error {
            y += ui.info(16., y, w - 32., Tone::Bad, e) + 8.;
        }
        let list = rect(16., y, w - PANEL - 40., h - y - 8.);
        let area = ui.id("layouts");
        ui.scroll_area(area, list, |ui, top| self.cards(ui, list.x + 2., top, list.w - 16.));
        if self.screen.is_none() {
            self.panel(ui, rect(w - PANEL - 16., y, PANEL, h - y - 16.));
        }
    }
}

impl View for Editor {
    fn view(&mut self, ui: &mut Ui) {
        match &mut self.screen {
            Some(s) => {
                if let Some(result) = s.view(ui) {
                    self.finish(ui, result);
                }
            }
            None => self.picker(ui),
        }
    }
    fn notice(&mut self, _ui: &mut Ui, n: Notice) {
        // The running module, or PowerToys' files being edited by hand.
        if let Notice::Signal = n {
            self.store.refresh();
        }
    }
}

#[cfg(test)]
mod tests;
