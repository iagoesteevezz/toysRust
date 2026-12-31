//! Editing the zones of a custom layout, over the whole monitor it is for.
use super::{canvas::{self, Edge}, grid::{self, Grid}};
use crate::{
    app::tr,
    ui::{Ev, Id, Role, Ui, gfx::*, id_of, widgets::*},
    zones::{CustomLayout, Layout, Shape},
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// PowerToys' smallest grid zone, besides the space around it.
const MIN_GRID: f32 = 100.;

enum Gesture {
    /// Pressed on a grid zone: a click splits it, a drag selects zones to merge.
    Select { from: usize, over: usize, at: (f32, f32), moved: bool, shift: bool },
    /// Dragging an edge of the grid, from how it was.
    Resize { which: usize, from: f32, grid: Grid },
    /// Moving or resizing a canvas zone; the last position, in canvas units.
    Canvas { zone: usize, x: Option<canvas::Drag>, y: Option<canvas::Drag>, last: (i32, i32) },
    /// Moving the toolbar.
    Bar { last: (f32, f32) },
}

pub struct Screen {
    layout: CustomLayout,
    drag: Option<Gesture>,
    /// Zones selected for merging and where the selection ended.
    merge: Option<(Vec<usize>, (f32, f32))>,
    /// How far the toolbar was dragged.
    bar: (f32, f32),
}

/// What a zone editor says when it is done: the layout to save, or nothing if cancelled.
pub type Outcome = Option<CustomLayout>;

fn number(ui: &mut Ui, r: Rect, n: usize) {
    let big = Style { size: 40f32.min(r.h * 0.6).max(10.), ..TITLE };
    ui.centered(&(n + 1).to_string(), big, r, ui.th.ink);
}

fn zone_name(n: usize) -> String {
    format!("{} {}", tr("Zone", "Zona"), n + 1)
}

impl Screen {
    pub fn new(layout: CustomLayout) -> Self {
        Self { layout, drag: None, merge: None, bar: (0., 0.) }
    }

    /// Gives the canvas the units of this monitor, `size` wide and high.
    pub fn fit(&mut self, to: (i32, i32)) {
        let Shape::Canvas { size, zones } = &mut self.layout.shape else { return };
        *zones = canvas::scale(zones, *size, to);
        *size = to;
        if zones.is_empty() {
            canvas::add(zones, to);
        }
    }

    pub fn view(&mut self, ui: &mut Ui) -> Option<Outcome> {
        ui.follow = true;
        let esc = ui.shortcut(VK_ESCAPE, false);
        if self.merge.is_some() {
            if esc {
                self.merge = None;
            }
        } else if esc {
            return Some(None);
        }
        if ui.shortcut(VK_S, true) {
            return Some(Some(self.result()));
        }
        // The release of the button, wherever it happens.
        let released = matches!(ui.event, Some(Ev::Click(_)));
        let all = rect(0., 0., ui.size.0, ui.size.1);
        match self.layout.shape {
            Shape::Grid { .. } => ui.straight(all, |ui| self.grid_view(ui, released)),
            Shape::Canvas { .. } => ui.straight(all, |ui| self.canvas_view(ui)),
        }
        let done = self.toolbar(ui);
        if released {
            self.drag = None;
        }
        done
    }

    fn result(&self) -> CustomLayout {
        let mut l = self.layout.clone();
        l.data.zone_count = match &l.shape {
            Shape::Grid { map, .. } => map.iter().flatten().max().map_or(0, |m| m + 1),
            Shape::Canvas { zones, .. } => zones.len() as i32,
        };
        l
    }

    fn toolbar(&mut self, ui: &mut Ui) -> Option<Outcome> {
        let on_canvas = matches!(self.layout.shape, Shape::Canvas { .. });
        let w = 480f32.min(ui.size.0 - 16.);
        let hint = if on_canvas {
            tr(
                "Drag zones and their edges. Arrows move the focused zone, with Shift they resize it, with Ctrl in small steps. Delete removes it.",
                "Arrastra las zonas y sus bordes. Las flechas mueven la zona enfocada, con Mayús cambian su tamaño y con Ctrl en pasos pequeños. Supr la elimina.",
            )
        } else {
            tr(
                "Click to split a zone, with Shift the other way. Drag across zones to merge them, drag the edges to resize. Keyboard: S splits, arrows move an edge, Delete removes it.",
                "Haz clic para dividir una zona, con Mayús en la otra dirección. Arrastra entre zonas para combinarlas y arrastra los bordes para cambiar el tamaño. Teclado: S divide, las flechas mueven un borde y Supr lo quita.",
            )
        };
        let text = ui.paragraph_height(hint, CAPTION, w - 32.);
        let h = text + 100.;
        let r = rect(((ui.size.0 - w) / 2. + self.bar.0).clamp(0., (ui.size.0 - w).max(0.)), (24. + self.bar.1).clamp(0., (ui.size.1 - h).max(0.)), w, h);
        let face = ui.id("toolbar");
        ui.node(face, r, Role::Handle, "", true, 0);
        match ui.event {
            Some(Ev::Press { id, at, .. }) if id == face => self.drag = Some(Gesture::Bar { last: at }),
            Some(Ev::Drag { id, at }) if id == face => {
                if let Some(Gesture::Bar { last }) = &mut self.drag {
                    self.bar = (self.bar.0 + at.0 - last.0, self.bar.1 + at.1 - last.1);
                    *last = at;
                }
            }
            _ => {}
        }
        ui.fill(r, 8., ui.th.flyout);
        ui.stroke(r, 8., ui.th.flyout_line, 1.);
        ui.heading(&self.layout.name, HEADING, r.x + 16., r.y + 22., w - 32.);
        ui.paragraph(hint, CAPTION, r.x + 16., r.y + 40., w - 32., ui.th.ink2);
        let y = r.bottom() - 44.;
        let bw = (w - 32. - 16.) / 3.;
        let at = |i: f32| rect(r.x + 16. + i * (bw + 8.), y, bw, ROW);
        if let Shape::Canvas { size, zones } = &mut self.layout.shape
            && ui.button(ui.id("add"), at(0.), tr("Add zone", "Añadir zona"), Some('\u{E710}'), Kind::Standard, zones.len() < 128)
        {
            canvas::add(zones, *size);
        }
        if ui.button(ui.id("cancel"), at(1.), tr("Cancel", "Cancelar"), None, Kind::Standard, true) {
            return Some(None);
        }
        ui.button(ui.id("save"), at(2.), tr("Save", "Guardar"), None, Kind::Accent, true).then(|| Some(self.result()))
    }

    fn grid_view(&mut self, ui: &mut Ui, released: bool) {
        let Shape::Grid { rows, columns, map } = &self.layout.shape else { return };
        let mut g = Grid { rows: rows.clone(), columns: columns.clone(), map: map.clone() };
        let Some(zones) = g.zones() else { return };
        let (w, h) = ui.size;
        let spacing = if self.layout.data.show_spacing { self.layout.data.spacing } else { 0 };
        let full = grid::FULL as f32;
        let min = ((full / w * (MIN_GRID + 2. * spacing as f32)) as i32, (full / h * (MIN_GRID + 2. * spacing as f32)) as i32);
        let place = |z: &crate::zones::Rect| rect(z.left as f32 / full * w, z.top as f32 / full * h, z.width() as f32 / full * w, z.height() as f32 / full * h);
        // Exactly where the zones will be, spacing included.
        let px = ((w * ui.scale) as i32, (h * ui.scale) as i32);
        let drawn = Layout::new(self.layout.data, Some(&self.layout.shape), px.0, px.1, 96);
        let pointer = ui.pointer();
        let under = (0..zones.len()).find(|i| place(&zones[*i]).has(pointer));
        let selected: Vec<usize> = match (&self.drag, &self.merge) {
            (Some(Gesture::Select { from, over, moved: true, .. }), _) => g.closure(&[*from, *over]).0,
            (_, Some((chosen, _))) => chosen.clone(),
            _ => vec![],
        };
        // Zones are cut along a line snapped to the other edges.
        let cut = |g: &Grid, z: usize, at: (f32, f32), flat: bool| {
            let r = zones[z];
            let (parts, size, pixel, low, high) = if flat { (&g.rows, h, at.1, r.top, r.bottom) } else { (&g.columns, w, at.0, r.left, r.right) };
            let keys = grid::sums(parts);
            grid::snap(&keys[1..keys.len() - 1], size as f64, pixel as f64, low, high).0
        };
        let halve = |g: &mut Grid, z: usize, flat: bool| {
            let r = zones[z];
            let at = ((r.left + r.right) as f32 / 2. / full * w, (r.top + r.bottom) as f32 / 2. / full * h);
            let line = cut(g, z, at, flat);
            g.split(z, line, flat, min)
        };

        let mut split = None;
        for (i, z) in zones.iter().enumerate() {
            let id = ui.id(("zone", i));
            let r = place(z);
            let st = ui.node(id, r, Role::Button, &zone_name(i), true, 0);
            match ui.event {
                Some(Ev::Press { id: p, at, shift, .. }) if p == id => {
                    self.merge = None;
                    self.drag = Some(Gesture::Select { from: i, over: i, at, moved: false, shift });
                }
                Some(Ev::Drag { id: p, at }) if p == id => {
                    if let Some(Gesture::Select { over, at: start, moved, .. }) = &mut self.drag {
                        *moved |= (at.0 - start.0).abs().max((at.1 - start.1).abs()) > 4.;
                        *over = under.unwrap_or(*over);
                    }
                }
                // Assistive programs: no press came before.
                Some(Ev::Click(p)) if p == id && self.drag.is_none() => split = Some((i, true)),
                _ => {}
            }
            if let Some((VK_RETURN | VK_SPACE | VK_S, mods)) = ui.key_for(id)
                && !mods.ctrl
            {
                ui.take_key();
                split = Some((i, !mods.shift));
            }
            if let Some(d) = drawn.zones.get(&i) {
                let d = rect(d.left as f32 / ui.scale, d.top as f32 / ui.scale, d.width() as f32 / ui.scale, d.height() as f32 / ui.scale);
                ui.fill(d, 6., ui.th.accent.alpha(if selected.contains(&i) { 0.6 } else if st.hover { 0.4 } else { 0.25 }));
                ui.stroke(d, 6., ui.th.accent, 2.);
                number(ui, d, i);
                ui.ring(st, d.inset(3., 3.), 4.);
            }
        }
        if released
            && let Some(Gesture::Select { from, over, moved, shift, .. }) = self.drag.take()
        {
            if !moved {
                // With Shift the line stands up instead of lying flat.
                let flat = !shift;
                let line = cut(&g, from, pointer, flat);
                g.split(from, line, flat, min);
            } else if g.closure(&[from, over]).0.len() > 1 {
                self.merge = Some((g.closure(&[from, over]).0, pointer));
            }
        }
        if let Some((z, flat)) = split {
            halve(&mut g, z, flat);
        }
        // Where a click would cut.
        if self.drag.is_none()
            && self.merge.is_none()
            && let Some(z) = under.filter(|z| *z < zones.len() && ui.hot_role() == Some(&Role::Button))
        {
            let flat = !unsafe { GetKeyState(VK_SHIFT.0 as i32) }.is_negative();
            let line = cut(&g, z, pointer, flat) as f32 / full;
            let r = place(&zones[z]);
            let (a, b) = if flat { ((r.x, line * h), (r.right(), line * h)) } else { ((line * w, r.y), (line * w, r.bottom())) };
            ui.line(a, b, ui.th.ink, 2.);
        }

        for (i, z) in g.resizers().into_iter().enumerate() {
            // The stretch both sides have in common.
            let zones = g.zones().unwrap_or_default();
            let side = |ids: &[usize]| ids.iter().filter_map(|i| zones.get(*i).copied()).reduce(|a, b| a.union(&b)).unwrap_or_default();
            let (a, b) = (place(&side(&z.before)), place(&side(&z.after)));
            let handle = if z.horizontal {
                let (l, r) = (a.x.max(b.x), a.right().min(b.right()));
                rect(l + 8., b.y - 8., r - l - 16., 16.)
            } else {
                let (t, bottom) = (a.y.max(b.y), a.bottom().min(b.bottom()));
                rect(b.x - 8., t + 8., 16., bottom - t - 16.)
            };
            let id = ui.id(("edge", i));
            let name = if z.horizontal { tr("Horizontal edge", "Borde horizontal") } else { tr("Vertical edge", "Borde vertical") };
            let st = ui.node(id, handle, Role::Button, &format!("{name} {}", i + 1), true, 0);
            let along = |at: (f32, f32)| if z.horizontal { at.1 / h } else { at.0 / w };
            match ui.event {
                Some(Ev::Press { id: p, at, .. }) if p == id => {
                    self.merge = None;
                    self.drag = Some(Gesture::Resize { which: i, from: along(at), grid: g.clone() });
                }
                Some(Ev::Drag { id: p, at }) if p == id => {
                    if let Some(Gesture::Resize { which, from, grid }) = &self.drag {
                        let mut moved = grid.clone();
                        if moved.drag(*which, ((along(at) - from) * full).round() as i32, min) {
                            g = moved;
                        }
                    }
                }
                _ => {}
            }
            if let Some((key, mods)) = ui.key_for(id) {
                let step = match (z.horizontal, key) {
                    (true, VK_UP) | (false, VK_LEFT) => -1.,
                    (true, VK_DOWN) | (false, VK_RIGHT) => 1.,
                    _ => 0.,
                };
                if step != 0. {
                    ui.take_key();
                    let by = step * full / if z.horizontal { h } else { w } * if mods.shift { 10. } else { 1. };
                    g.drag(i, (by.abs().ceil() * step) as i32, min);
                } else if key == VK_DELETE {
                    ui.take_key();
                    g.merge(&[z.before.clone(), z.after.clone()].concat());
                }
            }
            let grip = if z.horizontal { rect(handle.cx() - 20., handle.cy() - 3., 40., 6.) } else { rect(handle.cx() - 3., handle.cy() - 20., 6., 40.) };
            ui.fill(grip, 3., if st.hover || st.press { ui.th.ink } else { ui.th.ink2 });
            ui.ring(st, grip.inset(-3., -3.), 4.);
        }

        if let Some((chosen, at)) = self.merge.clone() {
            let r = rect(at.0.min(w - 208.), at.1.min(h - 48.), 200., 40.);
            ui.node(ui.id("merge panel"), r, Role::Handle, "", true, 0);
            ui.fill(r, 8., ui.th.flyout);
            ui.stroke(r, 8., ui.th.flyout_line, 1.);
            let accept = ui.shortcut(VK_RETURN, false);
            if ui.button(ui.id("merge"), rect(r.x + 4., r.y + 4., 94., 32.), tr("Merge", "Combinar"), None, Kind::Accent, true) || accept {
                g.merge(&chosen);
                self.merge = None;
            }
            if ui.button(ui.id("keep"), rect(r.x + 102., r.y + 4., 94., 32.), tr("Cancel", "Cancelar"), None, Kind::Standard, true) {
                self.merge = None;
            }
        }
        self.layout.shape = Shape::Grid { rows: g.rows, columns: g.columns, map: g.map };
    }

    fn canvas_view(&mut self, ui: &mut Ui) {
        let Shape::Canvas { size, zones } = &mut self.layout.shape else { return };
        let size = *size;
        if size.0 <= 0 || size.1 <= 0 {
            return;
        }
        // Canvas units per unit of the window.
        let k = (size.0 as f32 / ui.size.0, size.1 as f32 / ui.size.1);
        let units = |at: (f32, f32)| ((at.0 * k.0).round() as i32, (at.1 * k.1).round() as i32);
        let mut removed = None;
        for i in 0..zones.len() {
            let [x, y, zw, zh] = zones[i];
            let r = rect(x as f32 / k.0, y as f32 / k.1, zw as f32 / k.0, zh as f32 / k.1);
            let id = ui.id(("zone", i));
            let st = ui.node(id, r, Role::Button, &zone_name(i), true, 0);
            ui.fill(r, 6., ui.th.back.alpha(0.55));
            ui.fill(r, 6., ui.th.accent.alpha(if st.hover || st.focus { 0.4 } else { 0.25 }));
            ui.stroke(r, 6., ui.th.accent, 2.);
            number(ui, r, i);
            ui.ring(st, r.inset(3., 3.), 4.);

            // The body moves; edges and corners resize.
            let mut grips: Vec<(Id, Option<Edge>, Option<Edge>)> = vec![(id, Some(Edge::Both), Some(Edge::Both))];
            const SIDE: f32 = 10.;
            let sides = [None, Some(Edge::Start), Some(Edge::End)];
            for (a, ex) in sides.iter().enumerate() {
                for (b, ey) in sides.iter().enumerate() {
                    if ex.is_none() && ey.is_none() {
                        continue;
                    }
                    let along = |at: f32, len: f32, edge: &Option<Edge>| match edge {
                        None => (at + SIDE, len - 2. * SIDE),
                        Some(Edge::Start) => (at, SIDE),
                        _ => (at + len - SIDE, SIDE),
                    };
                    let ((gx, gw), (gy, gh)) = (along(r.x, r.w, ex), along(r.y, r.h, ey));
                    let grip = id_of(id, (a, b));
                    ui.node(grip, rect(gx, gy, gw, gh), Role::Handle, "", true, 0);
                    grips.push((grip, *ex, *ey));
                }
            }
            for (grip, ex, ey) in grips {
                match ui.event {
                    Some(Ev::Press { id: p, at, .. }) if p == grip => {
                        let drag = |edge: Option<Edge>, x: bool| edge.map(|e| canvas::Drag::new(zones, i, x, e, if x { size.0 } else { size.1 }));
                        self.drag = Some(Gesture::Canvas { zone: i, x: drag(ex, true), y: drag(ey, false), last: units(at) });
                    }
                    Some(Ev::Drag { id: p, at }) if p == grip => {
                        if let Some(Gesture::Canvas { zone, x, y, last }) = &mut self.drag
                            && let Some(z) = zones.get_mut(*zone)
                        {
                            let now = units(at);
                            if let Some(d) = x {
                                d.by(z, true, now.0 - last.0, true);
                            }
                            if let Some(d) = y {
                                d.by(z, false, now.1 - last.1, true);
                            }
                            *last = now;
                        }
                    }
                    _ => {}
                }
            }
            if let Some((key, mods)) = ui.key_for(id) {
                let dir = match key {
                    VK_LEFT => (-1, 0),
                    VK_RIGHT => (1, 0),
                    VK_UP => (0, -1),
                    VK_DOWN => (0, 1),
                    _ => (0, 0),
                };
                if dir != (0, 0) {
                    ui.take_key();
                    canvas::key(zones, i, dir, if mods.ctrl { 1 } else { 10 }, mods.shift, size);
                } else if key == VK_DELETE {
                    ui.take_key();
                    removed = Some(i);
                }
            }
            if r.w > 60. && r.h > 40. && ui.button(id_of(id, "close"), rect(r.right() - 36., r.y + 12., 24., 24.), "", Some('\u{E711}'), Kind::Subtle, true) {
                removed = Some(i);
            }
        }
        if let Some(i) = removed {
            zones.remove(i);
            self.drag = None;
        }
    }
}

#[cfg(test)]
impl Screen {
    pub fn shape(&self) -> &Shape {
        &self.layout.shape
    }
}
