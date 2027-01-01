//! Controls. Each one draws itself in the given place and returns what the user did with it.
use super::{edit::Edit, gfx::*, *};
use crate::settings::Argb;

pub const ROW: f32 = 32.;
/// Horizontal space of a card before and after its contents.
pub const PAD: f32 = 16.;
const TEXT_X: f32 = 54.;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Standard,
    Accent,
    /// Only visible under the pointer.
    Subtle,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Info,
    Good,
    Warn,
    Bad,
}

/// Values a slider or a number box can take.
#[derive(Clone, Copy)]
pub struct Span {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

pub enum Typed {
    No,
    /// Still typing.
    Changed(String),
    /// Enter was pressed or the box lost the focus.
    Done(String),
}

#[derive(Clone, Copy)]
pub struct BoxOpts<'a> {
    pub placeholder: &'a str,
    pub lines: bool,
    pub mono: bool,
    pub icon: Option<char>,
    pub enabled: bool,
    /// Space kept free at the right.
    pub right: f32,
    /// No face of its own, as in a search box that fills its window.
    pub bare: bool,
    /// Text size, if not the usual one.
    pub size: Option<f32>,
    /// A password or key: dots are shown, and it is not copied or read out.
    pub secret: bool,
}

impl Default for BoxOpts<'_> {
    fn default() -> Self {
        Self { placeholder: "", lines: false, mono: false, icon: None, enabled: true, right: 0., bare: false, size: None, secret: false }
    }
}

/// Icon, title, description and room for a control at the right.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub icon: Option<char>,
    pub title: &'a str,
    pub desc: &'a str,
    pub control: f32,
    pub enabled: bool,
}

impl Ui {
    fn dim(&self, enabled: bool) -> f32 {
        // High contrast has its own color for this.
        if enabled || self.th.contrast { 1. } else { 0.42 }
    }
    fn ink_for(&self, enabled: bool) -> Argb {
        if enabled || !self.th.contrast { self.th.ink } else { self.th.ink3 }
    }
    pub fn ring(&mut self, st: State, r: Rect, radius: f32) {
        if st.focus && self.focus_ring {
            self.stroke(r.inset(-3., -3.), radius + 3., self.th.ink, 2.);
        }
    }
    /// Background of buttons, boxes and drop-downs.
    fn face(&mut self, id: Id, r: Rect, radius: f32, st: State, kind: Kind, enabled: bool) {
        let th = &self.th;
        let (rest, hover, press, line) = match kind {
            Kind::Standard => (th.control, th.control_hover, th.control_press, th.control_line),
            Kind::Accent => (th.accent, th.accent.alpha(0.9), th.accent.alpha(0.8), th.accent.alpha(0.)),
            Kind::Subtle => (th.hover.alpha(0.), th.hover, th.press, th.hover.alpha(0.)),
        };
        let h = self.anim(id_of(id, "hover"), st.hover as u8 as f32, 83.);
        let c = if st.press { press } else { rest.mix(hover, h) };
        let dim = self.dim(enabled);
        self.fill(r, radius, c.alpha(dim));
        if line.a > 0 {
            self.stroke(r, radius, line.alpha(dim.max(0.7)), 1.);
        }
    }

    pub fn button_width(&mut self, label: &str, icon: Option<char>) -> f32 {
        let text = if label.is_empty() { 0. } else { self.measure(label, BODY) + 24. };
        (text + if icon.is_some() { if label.is_empty() { 32. } else { 22. } } else { 0. }).max(32.)
    }
    pub fn button(&mut self, id: Id, r: Rect, label: &str, icon: Option<char>, kind: Kind, enabled: bool) -> bool {
        let st = self.node(id, r, Role::Button, label, enabled, 0);
        self.face(id, r, 5., st, kind, enabled);
        let dim = self.dim(enabled);
        let ink = if kind == Kind::Accent { self.th.on_accent } else { self.ink_for(enabled) }.alpha(if st.press { dim * 0.75 } else { dim });
        let tw = if label.is_empty() { 0. } else { self.measure(label, BODY).min(r.w - 16.) };
        let total = tw + icon.map_or(0., |_| if label.is_empty() { 0. } else { 22. });
        let mut x = r.x + (r.w - total) / 2.;
        if let Some(i) = icon {
            self.icon(i, 16., if label.is_empty() { r.cx() } else { x + 8. }, r.cy(), ink);
            x += 22.;
        }
        if !label.is_empty() {
            self.say(label, BODY, x - if icon.is_none() { 0. } else { 0.5 }, r.cy(), r.w - 16., ink);
        }
        self.ring(st, r, 5.);
        self.clicked(id)
    }
    pub fn link(&mut self, id: Id, x: f32, cy: f32, label: &str) -> bool {
        let w = self.measure(label, BODY);
        let r = rect(x, cy - 11., w, 22.);
        let st = self.node(id, r, Role::Link, label, true, 0);
        let c = if st.press { self.th.accent.alpha(0.7) } else { self.th.accent };
        self.say(label, BODY, x, cy, w + 1., c);
        if st.hover {
            self.fill(rect(x, cy + 8., w, 1.), 0., c);
        }
        self.ring(st, r, 3.);
        self.clicked(id)
    }

    /// Switch whose right edge is at `right`. Returns true when the user flips it.
    pub fn toggle(&mut self, id: Id, right: f32, cy: f32, on: bool, enabled: bool) -> bool {
        let r = rect(right - 40., cy - 10., 40., 20.);
        let st = self.node(id, r.inset(-4., -6.), Role::Toggle(on), "", enabled, 0);
        let (t, grow) = (self.anim(id_of(id, "on"), on as u8 as f32, 160.), self.anim(id_of(id, "grow"), (st.hover || st.press) as u8 as f32, 120.));
        let dim = self.dim(enabled);
        let th = self.th.clone();
        let shade = if st.press { 0.8 } else if st.hover { 0.9 } else { 1. };
        self.fill(r, 10., if st.hover { th.control_hover } else { th.control }.alpha(dim * (1. - t)));
        self.stroke(r, 10., th.strong_line.alpha(dim * (1. - t)), 1.);
        self.fill(r, 10., th.accent.alpha(dim * t * shade));
        let d = 12. + 2. * grow;
        let cx = r.x + 10. + 20. * t;
        self.fill(rect(cx - d / 2., cy - d / 2., d, d), d / 2., th.strong_line.mix(th.on_accent, t).alpha(dim));
        self.ring(st, r, 10.);
        self.clicked(id)
    }

    pub fn segmented_width(&mut self, options: &[&str]) -> f32 {
        options.iter().map(|o| self.measure(o, BODY) + 24.).sum::<f32>() + 4.
    }
    /// One of a few options, all in sight.
    pub fn segmented(&mut self, id: Id, right: f32, cy: f32, options: &[&str], chosen: Option<usize>, enabled: bool) -> Option<usize> {
        let w = self.segmented_width(options);
        let r = rect(right - w, cy - 16., w, 32.);
        let (dim, th) = (self.dim(enabled), self.th.clone());
        self.fill(r, 6., th.control.alpha(0.6 * dim));
        self.stroke(r, 6., th.control_line.alpha(dim), 1.);
        let mut x = r.x + 2.;
        let mut picked = None;
        for (i, o) in options.iter().enumerate() {
            let oid = id_of(id, i);
            let seg = rect(x, r.y + 2., self.measure(o, BODY) + 24., 28.);
            x += seg.w;
            let on = chosen == Some(i);
            let st = self.node(oid, seg, Role::Choice(on), o, enabled, id);
            if on {
                self.fill(seg, 5., th.chosen.alpha(dim));
                self.stroke(seg, 5., th.control_line.alpha(dim), 1.);
            } else if st.hover {
                self.fill(seg, 5., th.hover);
            }
            let ink = if !enabled { self.ink_for(false).alpha(dim) } else if on { th.ink } else { th.ink2 };
            self.centered(o, BODY, seg.inset(6., 0.), ink);
            self.ring(st, seg, 5.);
            if self.clicked(oid) && !on {
                picked = Some(i);
            }
        }
        picked
    }

    pub fn dropdown_width(&mut self, options: &[&str]) -> f32 {
        options.iter().map(|o| self.measure(o, BODY)).fold(80., f32::max) + 46.
    }
    /// One of many options, in a list that opens below.
    pub fn dropdown(&mut self, id: Id, r: Rect, options: &[&str], chosen: Option<usize>, enabled: bool) -> Option<usize> {
        let value = chosen.and_then(|i| options.get(i)).copied().unwrap_or("");
        let open = self.is_open(id);
        let st = self.node(id, r, Role::Combo { open, value: value.into() }, "", enabled, 0);
        self.face(id, r, 5., st, Kind::Standard, enabled);
        let dim = self.dim(enabled);
        let ink = self.ink_for(enabled);
        self.say(value, BODY, r.x + 12., r.cy(), r.w - 42., ink.alpha(dim));
        self.icon('\u{E70D}', 10., r.right() - 17., r.cy(), self.th.ink2.alpha(dim));
        self.ring(st, r, 5.);
        let mut picked = None;
        if let Some((key, mods)) = self.key_for(id)
            && !open
        {
            let at = chosen.unwrap_or(0);
            match key {
                VK_DOWN | VK_UP if mods.alt => {
                    self.take_key();
                    self.open(id, true);
                }
                VK_DOWN | VK_UP => {
                    self.take_key();
                    let to = if key == VK_DOWN { (at + 1).min(options.len() - 1) } else { at.saturating_sub(1) };
                    picked = (Some(to) != chosen).then_some(to);
                }
                VK_F4 => {
                    self.take_key();
                    self.open(id, true);
                }
                _ => {}
            }
        }
        if self.clicked(id) {
            self.open(id, true);
        }
        let list_h = options.len() as f32 * ROW + 8.;
        let list = self.place(r, r.w, list_h.min(8.5 * ROW + 8.));
        let clicked = self.popup(id, |ui, t| {
            // Unrolls from the edge it hangs from.
            let shown = Rect { h: list.h * (0.4 + 0.6 * t), ..list };
            ui.fill(shown, 7., ui.th.flyout);
            ui.stroke(shown, 7., ui.th.flyout_line, 1.);
            let mut hit = None;
            ui.scroll_area(id_of(id, "list"), shown.inset(0., 4.), |ui, top| {
                for (i, o) in options.iter().enumerate() {
                    let item = rect(list.x + 4., top + i as f32 * ROW, list.w - 8., ROW);
                    if ui.list_item(id_of(id, i), item, None, o, chosen == Some(i), id) {
                        hit = Some(i);
                    }
                }
                top + options.len() as f32 * ROW
            });
            hit
        });
        if let Some(Some(i)) = clicked {
            self.close_popup();
            picked = (Some(i) != chosen).then_some(i);
        }
        picked
    }
    pub fn list_item(&mut self, id: Id, r: Rect, icon: Option<char>, label: &str, chosen: bool, group: Id) -> bool {
        let st = self.node(id, r, Role::ListItem(chosen), label, true, group);
        let bg = r.inset(0., 1.);
        if chosen || st.hover || st.press {
            self.fill(bg, 5., if st.press { self.th.press } else { self.th.hover });
        }
        if chosen {
            self.fill(rect(r.x, r.cy() - 8., 3., 16.), 1.5, self.th.accent);
        }
        let x = r.x + 9. + icon.map_or(0., |_| 26.);
        if let Some(i) = icon {
            self.icon(i, 16., r.x + 18., r.cy(), self.th.ink);
        }
        self.say(label, BODY, x, r.cy(), r.right() - x - 6., self.th.ink);
        self.ring(st, bg.inset(3., 3.), 3.);
        self.clicked(id)
    }

    /// A "…" button with a menu of actions, some of them unavailable. Returns the one chosen.
    pub fn more(&mut self, id: Id, r: Rect, name: &str, items: &[(&str, bool)], enabled: bool) -> Option<usize> {
        self.label = (name.to_string(), std::mem::take(&mut self.label).0);
        if self.button(id, r, "", Some('\u{E712}'), Kind::Subtle, enabled) {
            self.open(id, true);
        }
        self.label = Default::default();
        let shown: Vec<usize> = (0..items.len()).filter(|i| items[*i].1).collect();
        let list = self.place(r, 180., shown.len() as f32 * ROW + 8.);
        let hit = self.popup(id, |ui, t| {
            ui.fade = t;
            ui.fill(list, 7., ui.th.flyout);
            ui.stroke(list, 7., ui.th.flyout_line, 1.);
            let mut hit = None;
            for (n, i) in shown.iter().enumerate() {
                let item = rect(list.x + 4., list.y + 4. + n as f32 * ROW, list.w - 8., ROW);
                if ui.list_item(id_of(id, *i), item, None, items[*i].0, false, id) {
                    hit = Some(*i);
                }
            }
            hit
        });
        let hit = hit.flatten();
        if hit.is_some() {
            self.close_popup();
        }
        hit
    }

    /// Round thumb over a rail; the rail before the thumb is in the accent color.
    pub fn slider(&mut self, id: Id, r: Rect, value: f64, Span { min, max, step }: Span, enabled: bool) -> Option<f64> {
        let st = self.node(id, r, Role::Slider { value, min, max, step }, "", enabled, 0);
        let (th, dim) = (self.th.clone(), self.dim(enabled));
        let rail = rect(r.x + 10., r.cy() - 2., r.w - 20., 4.);
        let k = (((value - min) / (max - min)) as f32).clamp(0., 1.);
        let cx = rail.x + rail.w * k;
        self.fill(rail, 2., th.strong_line.alpha(dim));
        self.fill(rect(rail.x, rail.y, cx - rail.x, 4.), 2., th.accent.alpha(dim));
        let thumb = rect(cx - 10., r.cy() - 10., 20., 20.);
        self.fill(thumb, 10., if th.dark { Argb::rgb(0x454545) } else { Argb::rgb(0xFFFFFF) });
        self.stroke(thumb, 10., th.control_line, 1.);
        let dot = 10. + 4. * self.anim(id_of(id, "dot"), if st.press { -0.5 } else { st.hover as u8 as f32 }, 120.);
        self.fill(rect(cx - dot / 2., r.cy() - dot / 2., dot, dot), dot / 2., if enabled { th.accent } else { th.ink3 });
        self.ring(st, thumb, 10.);

        let at = |x: f32| min + ((x - rail.x) / rail.w).clamp(0., 1.) as f64 * (max - min);
        let new = match self.event {
            Some(Ev::Press { id: i, at: p, .. } | Ev::Drag { id: i, at: p }) if i == id => at(p.0),
            Some(Ev::SetNumber(i, v)) if i == id => v,
            _ => {
                let (key, _) = self.key_for(id)?;
                let by = match key {
                    VK_LEFT | VK_DOWN => -step,
                    VK_RIGHT | VK_UP => step,
                    VK_PRIOR => step * 10.,
                    VK_NEXT => -step * 10.,
                    VK_HOME => min - value,
                    VK_END => max - value,
                    _ => return None,
                };
                self.take_key();
                value + by
            }
        };
        let new = (min + ((new - min) / step).round() * step).clamp(min, max);
        ((new - value).abs() > 1e-9).then_some(new)
    }

    /// Box for a number with buttons to step it.
    pub fn number(&mut self, id: Id, r: Rect, value: f64, Span { min, max, step }: Span, enabled: bool) -> Option<f64> {
        let mut new = None;
        if let Some((key @ (VK_UP | VK_DOWN), _)) = self.key_for(id) {
            self.take_key();
            new = Some(if key == VK_UP { value + step } else { value - step });
        }
        if let Some(Ev::SetNumber(i, v)) = self.event
            && i == id
        {
            new = Some(v);
        }
        let shown = format!("{}", (value * 100.).round() / 100.);
        let typed = self.text_box(id, r, &shown, BoxOpts { enabled, right: 24., ..Default::default() });
        if let Typed::Done(s) = typed {
            match s.trim().replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => new = new.or(Some(v)),
                _ => self.reset_text(id),
            }
        }
        let dim = self.dim(enabled);
        for (up, glyph, y) in [(true, '\u{E70E}', r.y + 4.), (false, '\u{E70D}', r.cy())] {
            let b = rect(r.right() - 26., y, 22., r.h / 2. - 4.);
            let bid = id_of(id, up);
            // Not a Tab stop: the arrow keys do the same.
            let st = self.node(bid, b, Role::Handle, "", enabled, 0);
            if st.hover {
                self.fill(b, 3., self.th.hover);
            }
            self.icon(glyph, 8., b.cx(), b.cy(), self.th.ink2.alpha(dim));
            if self.clicked(bid) {
                new = Some(if up { value + step } else { value - step });
            }
        }
        let v = new?.clamp(min, max);
        self.reset_text(id);
        ((v - value).abs() > 1e-9).then_some(v)
    }

    /// Makes a box that is being edited show the value it is given again.
    pub fn reset_text(&mut self, id: Id) {
        if self.editing.as_ref().is_some_and(|e| e.id == id) {
            self.editing = None;
        }
    }
    /// Puts `text` in the box `id`, with the caret at its end.
    pub fn set_text(&mut self, id: Id, text: &str) {
        self.editing = Some(Editing { id, edit: Edit::new(text), scroll: (0., 0.), selecting: false, since: self.now });
        self.focus = id;
    }
    /// Of the box being edited: whether the caret is at the end, and whether something is selected.
    pub fn caret_state(&self) -> Option<(bool, bool)> {
        self.editing.as_ref().map(|e| (e.edit.caret == e.edit.text.len(), !e.edit.selection().is_empty()))
    }

    pub fn text_box(&mut self, id: Id, r: Rect, value: &str, o: BoxOpts) -> Typed {
        let out = match &self.blurred {
            Some((b, text)) if *b == id => Typed::Done(text.clone()),
            _ => Typed::No,
        };
        let text_now = match &self.editing {
            Some(e) if e.id == id => e.edit.string(),
            _ => value.to_string(),
        };
        let text_now = if o.secret { "•".repeat(text_now.chars().count()) } else { text_now };
        let st = self.node(id, r, Role::Edit(text_now), if self.label.0.is_empty() { o.placeholder } else { "" }, o.enabled, 0);
        let th = self.th.clone();
        let dim = self.dim(o.enabled);
        if !o.bare {
            self.face(id, r, 5., State { press: false, hover: st.hover && !st.focus, ..st }, Kind::Standard, o.enabled);
        }
        if st.focus && !o.bare {
            // Accent line at the bottom that follows the rounded corners.
            self.clipped(rect(r.x, r.bottom() - 2., r.w, 2.), |ui| ui.stroke(r, 5., th.accent, 2.));
        }
        let mut left = 11.;
        if let Some(i) = o.icon {
            self.icon(i, 14., r.x + 18., r.cy(), th.ink2.alpha(dim));
            left = 34.;
        }
        let mut style = if o.mono { MONO } else { BODY }.wrap(if o.lines { Wrap::Anywhere } else { Wrap::No });
        style.size = o.size.unwrap_or(style.size);
        let line = style.line();
        let inner = if o.lines { rect(r.x + left, r.y + 7., r.w - left - 14., r.h - 14.) } else { rect(r.x + left, r.cy() - line / 2., r.w - left - 8. - o.right, line) };

        // Boxes of prose start at the right; code always does at the left.
        let end = self.rtl && !o.mono;
        let r = if self.rtl { r.mirror(inner.x + inner.right()) } else { r };
        self.straight(inner, |ui| ui.box_inside(id, r, inner, value, o, style, st.focus, end, out))
    }
    #[allow(clippy::too_many_arguments)]
    fn box_inside(&mut self, id: Id, r: Rect, inner: Rect, value: &str, o: BoxOpts, style: Style, focused: bool, end: bool, mut out: Typed) -> Typed {
        let (th, dim, line) = (self.th.clone(), self.dim(o.enabled), style.line());
        let width = if o.lines { inner.w } else { 1e5 };
        let shift = |l: &Layout| if end { (inner.w - l.w).max(0.) } else { 0. };
        if !focused {
            let normal = if o.secret { "•".repeat(value.chars().count()) } else { value.replace("\r\n", "\n").replace('\r', "\n") };
            let (s, c) = if value.is_empty() { (o.placeholder, th.ink3) } else { (normal.as_str(), self.ink_for(o.enabled)) };
            let l = self.text.layout(s, if o.lines { style } else { style.wrap(Wrap::Ellipsis) }, inner.w);
            let y = if o.lines { self.box_scroll(id, inner, l.h) } else { 0. };
            self.clipped(inner.inset(-1., 0.), |ui| ui.put(&l, inner.x + shift(&l), inner.y - y, c.alpha(dim)));
            return out;
        }

        let mut e = match self.editing.take() {
            Some(e) if e.id == id => e,
            _ => {
                let mut edit = Edit::new(value);
                if !o.lines {
                    edit.select_all();
                }
                Editing { id, edit, scroll: (0., 0.), selecting: false, since: self.now }
            }
        };
        let before = (e.edit.text.clone(), e.edit.caret, e.edit.anchor);
        // One dot for each unit, so the caret and the selection stay where they are.
        let shown = |t: &[u16]| if o.secret { vec![0x2022; t.len()] } else { t.to_vec() };
        let mut l = self.text.layout16(&shown(&e.edit.text), style, width);
        e.scroll.1 = if o.lines { self.box_scroll(id, inner, l.h) } else { 0. };
        let to_index = |l: &Layout, x: f32, y: f32| {
            let (mut trail, mut inside, mut m) = (Default::default(), Default::default(), Default::default());
            let _ = unsafe { l.raw.HitTestPoint(x, y, &mut trail, &mut inside, &mut m) };
            (m.textPosition + if trail.as_bool() { m.length } else { 0 }) as usize
        };
        let place = |l: &Layout, i: usize| {
            let (mut x, mut y, mut m) = (0., 0., Default::default());
            let _ = unsafe { l.raw.HitTestTextPosition(i as u32, false, &mut x, &mut y, &mut m) };
            (x, y)
        };
        let point = |e: &Editing, l: &Layout, at: (f32, f32)| (at.0 - inner.x - shift(l) + e.scroll.0, at.1 - inner.y + e.scroll.1);
        match self.event.clone() {
            Some(Ev::Press { id: i, at, clicks, shift }) if i == id => {
                let p = point(&e, &l, at);
                let i = to_index(&l, p.0, p.1);
                match clicks {
                    1 => e.edit.move_to(i, shift),
                    2 => e.edit.select_word(i),
                    _ => e.edit.select_all(),
                }
                e.selecting = clicks == 1;
            }
            Some(Ev::Drag { id: i, at }) if i == id && e.selecting => {
                let p = point(&e, &l, at);
                e.edit.move_to(to_index(&l, p.0, p.1), true);
            }
            Some(Ev::SetText(i, s)) if i == id => {
                e.edit = Edit::new(&s);
                out = Typed::Done(s);
            }
            Some(Ev::Char(c)) if c >= 32 && c != 127 || (c == 13 && o.lines) => e.edit.insert(&[if c == 13 { 10 } else { c }]),
            _ => {}
        }
        if let Some((key, m)) = self.key_for(id) {
            let ctrl = m.ctrl && !m.alt;
            let (x, y) = place(&l, e.edit.caret);
            let mut used = true;
            let leftwards = unsafe { l.raw.GetReadingDirection() } == windows::Win32::Graphics::DirectWrite::DWRITE_READING_DIRECTION_RIGHT_TO_LEFT;
            let (first, last) = if leftwards { (1e5, 0.) } else { (0., 1e5) };
            match key {
                VK_LEFT | VK_RIGHT => e.edit.arrow((key == VK_RIGHT) != leftwards, ctrl, m.shift),
                VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT if o.lines => {
                    let by = match key {
                        VK_UP => -line,
                        VK_DOWN => line,
                        VK_PRIOR => -inner.h,
                        _ => inner.h,
                    };
                    let to = y + line / 2. + by;
                    let i = if to < 0. { 0 } else if to > l.h { e.edit.text.len() } else { to_index(&l, x, to) };
                    e.edit.move_to(i, m.shift);
                }
                VK_HOME if ctrl || !o.lines => e.edit.move_to(0, m.shift),
                VK_END if ctrl || !o.lines => e.edit.move_to(usize::MAX, m.shift),
                VK_HOME => {
                    let i = to_index(&l, first, y + line / 2.).max(e.edit.line(e.edit.caret).start);
                    e.edit.move_to(i, m.shift);
                }
                VK_END => {
                    let i = to_index(&l, last, y + line / 2.).min(e.edit.line(e.edit.caret).end);
                    // The end of a wrapped line is also the start of the next one: stay on this one.
                    let i = if place(&l, i).1 > y + 1. { e.edit.step(i, false, false) } else { i };
                    e.edit.move_to(i, m.shift);
                }
                VK_BACK => e.edit.erase(false, ctrl),
                VK_DELETE => e.edit.erase(true, ctrl),
                VK_RETURN if o.lines => {}
                VK_RETURN => out = Typed::Done(e.edit.string()),
                VK_ESCAPE if !o.lines && e.edit.string() != value => {
                    e.edit = Edit::new(value);
                    e.edit.select_all();
                }
                VK_A if ctrl => e.edit.select_all(),
                VK_C | VK_X if ctrl && !o.secret && !e.edit.selection().is_empty() => {
                    self.copy(&e.edit.selected());
                    if key == VK_X {
                        e.edit.erase(true, false);
                    }
                }
                VK_V if ctrl => {
                    let s = self.paste().replace("\r\n", "\n").replace('\r', "\n");
                    let s = if o.lines { s } else { s.lines().next().unwrap_or("").to_string() };
                    e.edit.insert(&s.encode_utf16().collect::<Vec<_>>());
                }
                VK_Z | VK_Y if ctrl => e.edit.undo(key == VK_Y || m.shift),
                _ => used = false,
            }
            if used {
                self.take_key();
            }
        }

        let changed = e.edit.text != before.0;
        if changed {
            l = self.text.layout16(&shown(&e.edit.text), style, width);
            if matches!(out, Typed::No) {
                out = Typed::Changed(e.edit.string());
            }
        }
        let (cx, cy) = place(&l, e.edit.caret);
        if changed || (e.edit.caret, e.edit.anchor) != (before.1, before.2) {
            e.since = self.now;
            // Keep the caret in sight.
            if o.lines {
                let y = e.scroll.1.clamp((cy + line - inner.h).max(0.), cy.max(0.));
                if y != e.scroll.1 {
                    e.scroll.1 = y;
                    self.scrolls.entry(id).or_default().pos = y;
                    self.moving = true;
                }
            }
        }
        if !o.lines {
            e.scroll.0 = e.scroll.0.clamp((cx + 2. - inner.w).max(0.), cx.max(0.)).min((l.w + 2. - inner.w).max(0.));
        }
        let (ox, oy) = (inner.x + shift(&l) - e.scroll.0, inner.y - e.scroll.1);
        let selection = e.edit.selection();
        self.clipped(rect(inner.x - 1., inner.y, inner.w + 2., inner.h), |ui| {
            if !selection.is_empty() {
                let mut n = 0;
                let (start, len) = (selection.start as u32, selection.len() as u32);
                let _ = unsafe { l.raw.HitTestTextRange(start, len, ox, oy, None, &mut n) };
                let mut found = vec![Default::default(); n as usize];
                if unsafe { l.raw.HitTestTextRange(start, len, ox, oy, Some(&mut found), &mut n) }.is_ok() {
                    for m in found {
                        ui.fill(rect(m.left, m.top, m.width.max(3.), m.height), 0., th.accent.alpha(0.4));
                    }
                }
            }
            ui.put(&l, ox, oy, th.ink);
            if e.edit.text.is_empty() {
                let x = if end { inner.right() - ui.measure(o.placeholder, style).min(inner.w) } else { inner.x };
                ui.say(o.placeholder, style.wrap(Wrap::Ellipsis), x, inner.y + line / 2., inner.w, th.ink3);
            }
            let caret = rect(ox + cx, oy + cy + 1., 1., line - 2.);
            ui.caret = Some(caret);
            // Blinks for a few seconds and then stays, so an idle window does nothing.
            const BLINK: f64 = 530.;
            let half = ((ui.now - e.since) / BLINK) as u64;
            if half < 12 && ui.active_window {
                ui.wake_at(e.since + (half + 1) as f64 * BLINK);
            }
            if ui.active_window && (half >= 12 || half.is_multiple_of(2)) {
                ui.fill(caret, 0., th.ink);
            }
        });
        if o.lines && l.h > inner.h {
            self.scroll_bar(id, rect(r.x, r.y, r.w - 1., r.h), e.scroll.1, l.h + 14.);
        }
        self.editing = Some(e);
        out
    }
    /// Lets the wheel scroll the contents of a box. Returns how far it is.
    fn box_scroll(&mut self, id: Id, inner: Rect, height: f32) -> f32 {
        self.areas.push((id, inner.intersect(&self.clip_rect()), self.layer));
        let s = self.scrolls.entry(id).or_default();
        s.max = (height - inner.h).max(0.);
        s.pos = s.pos.min(s.max);
        s.pos
    }
    pub(crate) fn copy(&mut self, s: &str) {
        match &mut self.clipboard {
            Clipboard::System => {
                crate::sys::set_clipboard(&s.replace('\n', "\r\n"));
            }
            Clipboard::Local(c) => *c = s.to_string(),
        }
    }
    fn paste(&self) -> String {
        match &self.clipboard {
            Clipboard::System => window::clipboard_text(),
            Clipboard::Local(c) => c.clone(),
        }
    }

    // ---- color -------------------------------------------------------------

    fn swatch(&mut self, r: Rect, radius: f32, c: Argb) {
        if c.a < 255 {
            // The checkered pattern shows through translucent colors.
            self.fill(r, radius, Argb::rgb(0xFFFFFF));
            self.clipped(r.inset(1., 1.), |ui| {
                let n = |v: f32| (v / 5.).ceil() as i32;
                for (x, y) in (0..n(r.w)).flat_map(|x| (0..n(r.h)).map(move |y| (x, y))).filter(|(x, y)| (x + y) % 2 == 1) {
                    ui.fill(rect(r.x + x as f32 * 5., r.y + y as f32 * 5., 5., 5.), 0., Argb::rgb(0xC4C4C4));
                }
            });
        }
        self.fill(r, radius, c);
        self.stroke(r, radius, self.th.strong_line.alpha(0.6), 1.);
    }
    pub fn color_width(alpha: bool) -> f32 {
        if alpha { 142. } else { 126. }
    }
    pub fn color(&mut self, id: Id, r: Rect, value: Argb, alpha: bool, enabled: bool) -> Option<Argb> {
        let hex = |c: Argb| if alpha { format!("#{:02X}{:02X}{:02X}{:02X}", c.a, c.r, c.g, c.b) } else { format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b) };
        let text = hex(value);
        let open = self.is_open(id);
        let st = self.node(id, r, Role::Combo { open, value: text.clone() }, "", enabled, 0);
        self.face(id, r, 5., st, Kind::Standard, enabled);
        let dim = self.dim(enabled);
        self.swatch(rect(r.x + 6., r.cy() - 10., 20., 20.), 4., value.alpha(dim));
        let ink = self.ink_for(enabled);
        self.say(&text, MONO, r.x + 34., r.cy(), r.w - 38., ink.alpha(dim));
        self.ring(st, r, 5.);
        if self.clicked(id) {
            self.open(id, true);
        }
        let panel = self.place(r, 264., if alpha { 288. } else { 256. });
        let mut new = None;
        self.popup(id, |ui, t| {
            ui.fade = t;
            ui.fill(panel, 8., ui.th.flyout);
            ui.stroke(panel, 8., ui.th.flyout_line, 1.);
            // Hue and saturation cannot be told from a gray, so they are remembered while open.
            let keep = |k: &'static str| id_of(id, k);
            let old = to_hsv(value);
            let mut hsv = [ui.keep(keep("h"), old[0]), ui.keep(keep("s"), old[1]), ui.keep(keep("v"), old[2])];
            if to_rgb(hsv) != value.solid() {
                hsv = old;
            }
            let mut a = value.a;
            let field = rect(panel.x + 12., panel.y + 12., panel.w - 24., 150.);
            ui.fill(field, 4., to_rgb([hsv[0], 1., 1.]));
            ui.gradient(field, 4., Argb::rgb(0xFFFFFF), Argb::rgb(0xFFFFFF).alpha(0.), false);
            ui.gradient(field, 4., Argb::rgb(0).alpha(0.), Argb::rgb(0), true);
            let fid = id_of(id, "field");
            ui.label = (crate::app::tr("Saturation and brightness", "Saturación y brillo").into(), String::new());
            let fst = ui.node(fid, field, Role::Slider { value: hsv[1] as f64 * 100., min: 0., max: 100., step: 1. }, "", true, 0);
            let mut moved = false;
            if let Some(Ev::Press { id: i, at, .. } | Ev::Drag { id: i, at }) = ui.event
                && i == fid
            {
                hsv[1] = ((at.0 - field.x) / field.w).clamp(0., 1.);
                hsv[2] = 1. - ((at.1 - field.y) / field.h).clamp(0., 1.);
                moved = true;
            }
            if let Some((key, _)) = ui.key_for(fid) {
                let (ds, dv) = match key {
                    VK_LEFT => (-0.02, 0.),
                    VK_RIGHT => (0.02, 0.),
                    VK_UP => (0., 0.02),
                    VK_DOWN => (0., -0.02),
                    _ => (0., 0.),
                };
                if (ds, dv) != (0., 0.) {
                    ui.take_key();
                    (hsv[1], hsv[2]) = ((hsv[1] + ds).clamp(0., 1.), (hsv[2] + dv).clamp(0., 1.));
                    moved = true;
                }
            }
            let (px, py) = (field.x + hsv[1] * field.w, field.y + (1. - hsv[2]) * field.h);
            let dot = rect(px - 7., py - 7., 14., 14.);
            ui.stroke(dot, 7., Argb::rgb(0x202020), 3.);
            ui.stroke(dot.inset(0.5, 0.5), 6.5, Argb::rgb(0xFFFFFF), 2.);
            ui.ring(fst, field, 4.);

            let hue = rect(field.x, field.bottom() + 12., field.w, 14.);
            for i in 0..6 {
                let seg = rect(hue.x + 7. + i as f32 * (hue.w - 14.) / 6., hue.y, (hue.w - 14.) / 6. + 0.5, hue.h);
                ui.gradient(seg, 0., to_rgb([i as f32 * 60., 1., 1.]), to_rgb([(i + 1) as f32 % 6. * 60., 1., 1.]), false);
            }
            ui.label.0 = crate::app::tr("Hue", "Tono").into();
            if let Some(v) = ui.color_rail(id_of(id, "hue"), hue, hsv[0] / 359., 359., to_rgb([hsv[0], 1., 1.])) {
                hsv[0] = v * 359.;
                moved = true;
            }
            let mut y = hue.bottom() + 14.;
            if alpha {
                let bar = rect(field.x, y, field.w, 14.);
                let solid = value.solid();
                ui.gradient(bar.inset(7., 0.), 0., solid.alpha(0.), solid, false);
                ui.stroke(bar.inset(7., 0.), 0., ui.th.control_line, 1.);
                ui.label.0 = crate::app::tr("Opacity", "Opacidad").into();
                if let Some(v) = ui.color_rail(id_of(id, "alpha"), bar, a as f32 / 255., 255., solid) {
                    a = (v * 255.).round() as u8;
                    moved = true;
                }
                y = bar.bottom() + 14.;
            }
            ui.label.0 = crate::app::tr("Color code", "Código del color").into();
            let tid = id_of(id, "hex");
            if let Typed::Done(s) = ui.text_box(tid, rect(field.x, y, 120., ROW), &text, BoxOpts { mono: true, ..Default::default() }) {
                match crate::settings::parse_color(&format!("#{}", s.trim().trim_start_matches('#'))) {
                    Some(c) => {
                        new = Some(if alpha { c } else { c.solid() });
                        ui.reset_text(tid);
                    }
                    None => ui.reset_text(tid),
                }
            }
            ui.swatch(rect(field.right() - 48., y, 48., ROW), 5., value);
            if moved {
                [("h", 0), ("s", 1), ("v", 2)].iter().for_each(|(k, i)| ui.set_keep(id_of(id, *k), hsv[*i]));
                new = Some(Argb { a, ..to_rgb(hsv) });
                ui.reset_text(tid);
            }
        });
        new.filter(|c| *c != value)
    }
    /// Values a control remembers by itself.
    fn keep(&mut self, id: Id, first: f32) -> f32 {
        self.anims.entry(id).or_insert(Anim { from: 0., to: first, start: -1e9, ms: 1. }).to
    }
    fn set_keep(&mut self, id: Id, v: f32) {
        self.anims.insert(id, Anim { from: 0., to: v, start: -1e9, ms: 1. });
    }
    fn color_rail(&mut self, id: Id, r: Rect, k: f32, steps: f32, c: Argb) -> Option<f32> {
        let st = self.node(id, r.inset(0., -3.), Role::Slider { value: (k * steps) as f64, min: 0., max: steps as f64, step: 1. }, "", true, 0);
        let (x0, w) = (r.x + 7., r.w - 14.);
        let thumb = rect(x0 + w * k - 8., r.cy() - 8., 16., 16.);
        self.fill(thumb, 8., c);
        self.stroke(thumb, 8., Argb::rgb(0x202020), 3.);
        self.stroke(thumb.inset(0.5, 0.5), 7.5, Argb::rgb(0xFFFFFF), 2.);
        self.ring(st, thumb, 8.);
        match self.event {
            Some(Ev::Press { id: i, at, .. } | Ev::Drag { id: i, at }) if i == id => Some(((at.0 - x0) / w).clamp(0., 1.)),
            Some(Ev::SetNumber(i, v)) if i == id => Some((v as f32 / steps).clamp(0., 1.)),
            _ => {
                let by = match self.key_for(id)?.0 {
                    VK_LEFT | VK_DOWN => -1.,
                    VK_RIGHT | VK_UP => 1.,
                    VK_PRIOR => 20.,
                    VK_NEXT => -20.,
                    _ => return None,
                };
                self.take_key();
                Some((k + by / steps).clamp(0., 1.))
            }
        }
    }

    // ---- structure ---------------------------------------------------------

    pub fn heading(&mut self, s: &str, st: Style, x: f32, cy: f32, max_w: f32) {
        let r = rect(x, cy - st.line() / 2., self.measure(s, st).min(max_w), st.line());
        self.node(id_of(self.id("heading"), s), r, Role::Heading, s, true, 0);
        self.say(s, st, x, cy, max_w, self.th.ink);
    }
    pub fn card(&mut self, r: Rect) {
        self.fill(r, 4., self.th.card);
        self.stroke(r, 4., self.th.card_line, 1.);
    }
    /// A box to tick with its text at the right. Returns true when the user flips it.
    pub fn checkbox(&mut self, id: Id, x: f32, cy: f32, on: bool, enabled: bool) -> bool {
        let r = rect(x, cy - 10., 20., 20.);
        let st = self.node(id, r.inset(-4., -6.), Role::Toggle(on), "", enabled, 0);
        let (dim, th) = (self.dim(enabled), self.th.clone());
        if on {
            self.fill(r, 4., th.accent.alpha(if st.hover { 0.9 * dim } else { dim }));
            self.icon('\u{E73E}', 12., r.cx(), r.cy(), th.on_accent.alpha(dim));
        } else {
            self.fill(r, 4., if st.hover { th.control_hover } else { th.control }.alpha(dim));
            self.stroke(r, 4., th.strong_line.alpha(dim), 1.);
        }
        self.ring(st, r, 4.);
        self.clicked(id)
    }
    fn row_text_width(w: f32, row: &Row) -> (f32, bool) {
        let beside = w - TEXT_X - PAD - row.control - if row.control > 0. { 16. } else { 0. };
        // Without enough room the control goes below the text.
        let below = row.control > 48. && beside < 170.;
        (if below { w - TEXT_X - PAD } else { beside }, below)
    }
    pub fn row_height(&mut self, w: f32, row: &Row, min: f32) -> f32 {
        let (tw, below) = Self::row_text_width(w, row);
        let text = self.paragraph_height(row.title, BODY, tw) + self.paragraph_height(row.desc, CAPTION, tw);
        (text + 24. + if below { ROW + 8. } else { 0. }).max(min)
    }
    /// Draws the icon and texts, and returns the place for the control.
    pub fn row(&mut self, r: Rect, row: &Row) -> Rect {
        let dim = self.dim(row.enabled);
        let (tw, below) = Self::row_text_width(r.w, row);
        let (h1, h2) = (self.paragraph_height(row.title, BODY, tw), self.paragraph_height(row.desc, CAPTION, tw));
        let area = r.h - if below { ROW + 8. } else { 0. };
        let y = r.y + (area - h1 - h2) / 2.;
        if let Some(i) = row.icon {
            self.icon(i, 18., r.x + 27., r.y + area / 2., self.ink_for(row.enabled).alpha(dim));
        }
        self.paragraph(row.title, BODY, r.x + TEXT_X, y, tw, self.ink_for(row.enabled).alpha(dim));
        if !row.desc.is_empty() {
            self.paragraph(row.desc, CAPTION, r.x + TEXT_X, y + h1, tw, if row.enabled { self.th.ink2 } else { self.ink_for(false).alpha(dim) });
        }
        self.label = (row.title.to_string(), row.desc.to_string());
        if below {
            rect(r.x + TEXT_X, r.y + area - 2., row.control, ROW)
        } else {
            rect(r.right() - PAD - row.control, r.cy() - ROW / 2., row.control, ROW)
        }
    }
    /// A strip with something the user should know. Returns its height.
    pub fn info(&mut self, x: f32, y: f32, w: f32, tone: Tone, text: &str) -> f32 {
        let c = self.tone(tone);
        let th = self.paragraph_height(text, BODY, w - 60.);
        let r = rect(x, y, w, th + 22.);
        self.fill(r, 7., self.th.card);
        if !self.th.contrast {
            self.fill(r, 7., c.alpha(0.10));
        }
        self.stroke(r, 7., c.alpha(0.45), 1.);
        let glyph = match tone {
            Tone::Info => '\u{E946}',
            Tone::Good => '\u{E930}',
            Tone::Warn => '\u{E7BA}',
            Tone::Bad => '\u{E783}',
        };
        self.icon(glyph, 16., x + 27., r.y + 11. + BODY.line() / 2., c);
        self.paragraph(text, BODY, x + 48., y + 11., w - 60., self.th.ink);
        self.node(id_of(self.id("info"), text), r, Role::Alert, text, true, 0);
        r.h
    }
    pub fn tone(&self, t: Tone) -> Argb {
        match t {
            Tone::Info => self.th.accent,
            Tone::Good => self.th.good,
            Tone::Warn => self.th.warn,
            Tone::Bad => self.th.danger,
        }
    }
    /// Small rounded label. `right` aligns its right edge instead of the left one. Returns its place.
    pub fn pill(&mut self, x: f32, cy: f32, text: &str, dot: Option<Argb>, right: bool) -> Rect {
        let w = self.measure(text, CAPTION) + 20. + dot.map_or(0., |_| 13.);
        let r = rect(if right { x - w } else { x }, cy - 11., w, 22.);
        self.stroke(r, 11., self.th.line, 1.);
        let mut tx = r.x + 10.;
        if let Some(c) = dot {
            self.fill(rect(tx, cy - 3., 6., 6.), 3., c);
            tx += 13.;
        }
        self.say(text, CAPTION, tx, cy, w, self.th.ink2);
        r
    }
    /// Navigation entry; the current one has a small accent bar.
    pub fn nav(&mut self, id: Id, r: Rect, icon: char, label: &str, current: bool, group: Id) -> bool {
        let label_was = std::mem::take(&mut self.label);
        let st = self.node(id, r, Role::Nav(current), label, true, group);
        self.label = label_was;
        let th = self.th.clone();
        let h = self.anim(id_of(id, "hover"), (st.hover && !current) as u8 as f32, 83.);
        if current {
            self.fill(r, 6., if th.contrast { th.chosen } else { th.chosen.alpha(if th.dark { 0.6 } else { 1. }) });
            self.stroke(r, 6., th.line, 1.);
        } else {
            self.fill(r, 6., if st.press { th.press } else { th.hover.alpha(h) });
        }
        let bar = self.anim(id_of(id, "bar"), current as u8 as f32, 160.);
        if bar > 0. {
            self.fill(rect(r.x, r.cy() - 8. * bar, 3., 16. * bar), 1.5, th.accent);
        }
        let ink = if current || st.hover { th.ink } else { th.ink2 };
        let wide = r.w > 60.;
        self.icon(icon, 16., if wide { r.x + 22. } else { r.cx() }, r.cy(), ink);
        if wide {
            self.say(label, BODY, r.x + 42., r.cy(), r.w - 50., ink);
        } else {
            self.tip(id, label);
        }
        self.ring(st, r.inset(3., 3.), 4.);
        self.clicked(id)
    }

    /// Window with a dark veil behind. `f` draws the body in the given place; returns the button pressed.
    pub fn dialog(&mut self, owner: Id, title: &str, w: f32, body: f32, buttons: &[(&str, Kind, bool)], f: impl FnOnce(&mut Self, Rect)) -> Option<usize> {
        let (sw, sh) = self.size;
        let w = w.min(sw - 32.);
        let h = (body + 58. + 72.).min(sh - 16.);
        self.popup(owner, |ui, t| {
            let r = rect((sw - w) / 2., (sh - h) / 2. + 10. * (1. - t), w, h);
            ui.fade = t;
            // Catches clicks between its controls.
            ui.node(id_of(owner, "face"), r, Role::Handle, "", true, 0);
            ui.fill(r, 8., ui.th.flyout);
            let foot = rect(r.x + 1., r.bottom() - 64., r.w - 2., 1.);
            ui.fill(foot, 0., ui.th.line);
            ui.stroke(r, 8., ui.th.flyout_line, 1.);
            ui.heading(title, Style { size: 17., ..TITLE }, r.x + 24., r.y + 33., w - 48.);
            f(ui, rect(r.x + 24., r.y + 58., w - 48., h - 58. - 72.));
            let n = buttons.len() as f32;
            let bw = (w - 48. - 8. * (n - 1.)) / n;
            let mut hit = None;
            for (i, (label, kind, enabled)) in buttons.iter().enumerate() {
                ui.label = Default::default();
                let b = rect(r.x + 24. + i as f32 * (bw + 8.), r.bottom() - 48., bw, ROW);
                if ui.button(id_of(owner, ("button", i)), b, label, None, *kind, *enabled) {
                    hit = Some(i);
                }
            }
            hit
        })
        .flatten()
    }

    /// Windows' own buttons at the top right corner. The window handles what they do.
    pub fn caption_buttons(&mut self) {
        let label = std::mem::take(&mut self.label);
        for (i, (id, glyph, name)) in [
            (window::CAP_CLOSE, '\u{E8BB}', crate::app::tr("Close", "Cerrar")),
            (window::CAP_MAX, if self.maximized { '\u{E923}' } else { '\u{E922}' }, crate::app::tr("Maximize", "Maximizar")),
            (window::CAP_MIN, '\u{E921}', crate::app::tr("Minimize", "Minimizar")),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(self.size.0 - 46. * (i + 1) as f32, 0., 46., 32.);
            let st = self.node(id, r, Role::Button, name, true, 0);
            // Reached with Alt+Space, like in any other window.
            self.nodes.last_mut().unwrap().focusable = false;
            let close = id == window::CAP_CLOSE;
            let h = self.anim(id_of(id, "hover"), st.hover as u8 as f32, 83.);
            let back = if close { Argb::rgb(0xC42B1C) } else { self.th.control_hover };
            self.fill(r, 0., back.alpha(if st.press { 0.8 } else { h }));
            let ink = if close && st.hover { Argb::rgb(0xFFFFFF) } else { self.th.ink };
            self.icon(glyph, 10., r.cx(), r.cy(), if self.active_window || st.hover { ink } else { self.th.ink3 });
        }
        self.label = label;
    }
}

/// Hue in degrees; saturation and value from 0 to 1.
pub fn to_hsv(c: Argb) -> [f32; 3] {
    let (r, g, b) = (c.r as f32 / 255., c.g as f32 / 255., c.b as f32 / 255.);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0. {
        0.
    } else if max == r {
        ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    };
    [h * 60., if max == 0. { 0. } else { d / max }, max]
}
pub fn to_rgb([h, s, v]: [f32; 3]) -> Argb {
    let f = |n: f32| {
        let k = (n + h / 60.).rem_euclid(6.);
        ((v - v * s * k.min(4. - k).clamp(0., 1.)) * 255.).round() as u8
    };
    Argb { a: 255, r: f(5.), g: f(3.), b: f(1.) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_the_picker() {
        for v in [0, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0x0078D7, 0x7F7F80, 0xE86A2C, 0x010203, 0xFFFF00] {
            assert_eq!(to_rgb(to_hsv(Argb::rgb(v))), Argb::rgb(v), "{v:06X}");
        }
        assert_eq!(to_hsv(Argb::rgb(0x00FF00)), [120., 1., 1.]);
    }
}
