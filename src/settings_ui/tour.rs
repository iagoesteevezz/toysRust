//! The short tour of the first time: six stops over the real window, with Bricky, the brick of the logo, as the guide.
//! It can be left at any moment and taken again from the General page.
use super::{assets, mascot::{Mascot, Pose}, *};
use crate::ui::{hotkey::describe, widgets::Kind as Button};
use windows::Win32::Graphics::Direct2D::{Common::*, *};

/// The utility to try: it does something at once and changes nothing.
const TRIED: &str = "ColorPicker";
const TRIED_KEYS: &str = "ActivationShortcut";
/// Three to begin with, on the last stop.
const FIRST: [&str; 3] = ["FancyZones", "AdvancedPaste", "Peek"];
const STEPS: usize = 6;

pub struct Tour {
    step: usize,
    /// Stop whose surroundings are ready.
    set: Option<usize>,
    mascot: Mascot,
    /// Where the brick was, where it goes and since when.
    from: (f32, f32),
    to: (f32, f32),
    since: f64,
    pointer: ((f32, f32), f64),
}

impl Default for Tour {
    fn default() -> Self {
        Self { step: 0, set: None, mascot: Mascot::new(false), from: (0., 0.), to: (0., 0.), since: 0., pointer: ((0., 0.), 0.) }
    }
}

/// Milliseconds it takes to become a brick, and then to jump to its next place.
const CROUCH: f64 = 420.;
const JUMP: f64 = 460.;

fn tried() -> usize {
    ALL.iter().position(|m| m.key == TRIED).unwrap_or(0)
}

fn d2d(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}

/// A veil over the window with a hole, whose outline is `ring`.
fn veil(ui: &mut Ui, hole: Rect, c: Argb, ring: Argb) {
    let all = rect(0., 0., ui.size.0, ui.size.1);
    // It covers the window, so only the hole changes sides.
    let hole = if ui.rtl { hole.mirror(ui.size.0) } else { hole };
    let look = ([hole.x, hole.y, hole.w, hole.h].map(f32::to_bits), [c, ring].map(|c| [c.a, c.r, c.g, c.b]));
    ui.custom_as(all, look, move |ctx| unsafe {
        let factory = ctx.GetFactory()?;
        let rounded = factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: d2d(hole), radiusX: 8., radiusY: 8. })?;
        let whole = factory.CreateRectangleGeometry(&d2d(all))?;
        let group = factory.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &[Some(whole.cast()?), Some(rounded.cast()?)])?;
        let brush = |c: Argb| ctx.CreateSolidColorBrush(&D2D1_COLOR_F { r: c.r as f32 / 255., g: c.g as f32 / 255., b: c.b as f32 / 255., a: c.a as f32 / 255. }, None);
        ctx.FillGeometry(&group, &brush(c)?, None);
        ctx.DrawGeometry(&rounded, &brush(ring)?, 2., None::<&ID2D1StrokeStyle>);
        Ok(())
    });
}

/// The corner of the taskbar with our icon in it.
fn taskbar(ui: &mut Ui, r: Rect) {
    ui.fill(r, 6., ui.th.control);
    ui.stroke(r, 6., ui.th.control_line, 1.);
    let clock = "12:30";
    let w = ui.measure(clock, CAPTION);
    let mut x = r.right() - 14. - w;
    ui.say(clock, CAPTION, x, r.cy(), w + 1., ui.th.ink2);
    for glyph in ['\u{E767}', '\u{E701}'] {
        x -= 24.;
        ui.icon(glyph, 14., x + 7., r.cy(), ui.th.ink2);
    }
    x -= 40.;
    let own = rect(x, r.y + 5., 32., r.h - 10.);
    ui.fill(own, 5., ui.th.press);
    ui.stroke(own, 5., ui.th.accent, 2.);
    super::logo(ui, 18., own.cx(), own.cy());
    ui.icon('\u{E70E}', 10., x - 16., r.cy(), ui.th.ink2);
}

impl Settings {
    pub fn start_tour(&mut self) {
        self.tour = Some(Tour::default());
    }

    /// Before the page is laid out: shows the one the stop is about.
    pub(super) fn prepare_tour(&mut self, ui: &mut Ui) {
        let Some(t) = &mut self.tour else { return };
        if t.set == Some(t.step) {
            return;
        }
        let (step, first) = (t.step, t.set.is_none());
        t.set = Some(step);
        if first {
            ui.close_popup();
            ui.open(id_of(12, "tour"), false);
        }
        match step {
            2 | 3 => {
                self.go(ui, Page::Module(tried()));
                self.target = Some((tried(), if step == 2 { "" } else { TRIED_KEYS }));
            }
            _ if self.page != Page::Home => self.go(ui, Page::Home),
            _ => {}
        }
    }

    /// After everything else is laid out. `side` is the width of the navigation pane, 0 if it is hidden, and
    /// `column` where the cards of the page go from and how wide they are.
    pub(super) fn show_tour(&mut self, ui: &mut Ui, side: f32, column: (f32, f32)) {
        let owner = id_of(12, "tour");
        // One asked for in this very pass, from the General page, is prepared in the next.
        let Some(mut t) = self.tour.take_if(|t| t.set.is_some()) else { return };
        if !ui.is_open(owner) {
            // Esc.
            return;
        }
        let i = tried();
        let (sw, sh) = ui.size;
        let toggle = ui.nodes.iter().find(|n| n.id == id_of(3, i)).map(|n| n.rect);
        let card = |r: Rect, h: f32| rect(column.0, r.cy() - h / 2., column.1, h).inset(-4., -4.);
        let keys = self.data.shortcut(i, TRIED_KEYS);
        let target = match t.step {
            1 if side > 0. => Some(rect(4., window::CAPTION, side - 8., sh - window::CAPTION - 8.)),
            1 => Some(rect(4., 8., 40., 32.)),
            2 => toggle.map(|r| card(r, 68.)),
            3 => ui.nodes.iter().find(|n| n.layer == 0 && n.role == Role::Button && n.name.starts_with(res("Activation_Shortcut.Header"))).map(|n| card(n.rect, 68.)),
            _ => None,
        }
        .filter(|r| r.w > 20. && r.h > 20. && r.y < sh - 40.);

        let on = self.data.enabled(i);
        let name = catalog::name(i);
        let (title, text) = match t.step {
            0 => (tr("Hi! I'm Bricky", "¡Hola! Soy Bricky"), tr("ToysRust adds a box of small tools to Windows. Shall I show you around? It takes a minute.", "ToysRust añade a Windows una caja de pequeñas herramientas. ¿Te la enseño? Es un minuto.").to_string()),
            1 => (
                tr("Everything lives here", "Aquí está todo"),
                if side > 0. { tr("The tools are in groups. Open one, choose a tool and its options appear at the right. The box above finds anything by its name.", "Las herramientas están en grupos. Abre uno, elige una y sus opciones salen a la derecha. La caja de arriba encuentra cualquier cosa por su nombre.") }
                else { tr("This button shows the tools, in groups. Choose one and its options appear. The box beside it finds anything by its name.", "Este botón muestra las herramientas, en grupos. Elige una y salen sus opciones. La caja de al lado encuentra cualquier cosa por su nombre.") }.to_string(),
            ),
            2 => (
                tr("One switch for each tool", "Un interruptor para cada una"),
                if on { tr("{0} is on. Try its switch: what is off uses nothing at all.", "{0} está activado. Prueba su interruptor: lo que está apagado no gasta nada.") }
                else { tr("{0} is off, so it uses nothing at all. Try its switch to turn it on.", "{0} está apagado, así que no gasta nada. Prueba su interruptor para activarlo.") }.replace("{0}", name),
            ),
            3 => (
                tr("Shortcuts work everywhere", "Los atajos funcionan en todas partes"),
                match keys.filter(|_| on) {
                    Some(h) => tr("Press {0} in any program to pick a color from the screen. This is where you change the keys.", "Pulsa {0} en cualquier programa para capturar un color de la pantalla. Aquí es donde se cambian las teclas.").replace("{0}", &describe(h)),
                    None => tr("Many tools open with a few keys, in any program. This is where you choose them.", "Muchas herramientas se abren con unas teclas, en cualquier programa. Aquí es donde se eligen.").to_string(),
                },
            ),
            4 => (tr("I live by the clock", "Vivo junto al reloj"), tr("Click me there for your tools at hand, or right-click me for the menu. If you do not see me, look behind the little arrow.", "Haz clic en mí para tener tus herramientas a mano, o clic derecho para ver el menú. Si no me ves, mira tras la flechita.").to_string()),
            _ => (tr("All yours", "Todo tuyo"), tr("Make it your own, or start with one of these.", "Ponlo a tu gusto, o empieza por una de estas.").to_string()),
        };

        // The size of the bubble, and room above it for the brick.
        let last = t.step + 1 == STEPS;
        let w = if last { 560f32 } else { 420. }.min(sw - 32.);
        let inner = w - 48.;
        let extra = match t.step {
            4 => 56.,
            5 => 2. * (ROW + 8.) + 60. + ROW + 8.,
            _ => 0.,
        };
        let title_style = Style { size: 20., ..TITLE };
        let title_h = ui.paragraph_height(title, title_style, inner);
        let h = 22. + title_h + 6. + ui.paragraph_height(&text, BODY, inner) + 16. + extra + ROW + 20.;
        let want = if t.step == 0 { 170f32 } else if last { 120. } else { 132. };
        // No room for it, no brick.
        let free = sh - window::CAPTION - 24. - h - if matches!(t.step, 2 | 3) { target.map_or(0., |r| r.bottom() - window::CAPTION) } else { 0. };
        let size = want.min(free / 1.3);
        let size = if size < 56. { 0. } else { size };
        let head = size * 1.24;
        let (x, y) = match (t.step, target) {
            (1, Some(r)) if side > 0. => (r.right() + 40., (sh - h + head) / 2.),
            (1, Some(r)) => (16., r.bottom() + 20. + head),
            (2 | 3, Some(r)) => (r.right() - w, r.bottom() + 14. + head),
            (4, _) => (sw - w - 28., sh - h - 28.),
            _ => ((sw - w) / 2., (sh + window::CAPTION - h + head) / 2.),
        };
        let b = rect(x.clamp(8., (sw - w - 8.).max(8.)), y.min(sh - h - 8.).max(8.), w, h);
        let (place, pose) = match t.step {
            1 => (b.x + size * 0.95, Pose::Point(-1., if side > 0. { 0. } else { 45. })),
            2 | 3 => (b.right() - size * 1.15, Pose::Point(1., 48.)),
            4 => (b.right() - size * 1.3, Pose::Point(1., -34.)),
            _ => (b.cx(), Pose::Idle),
        };

        // The brick: what it does when the stop or the place changes.
        let to = (place, b.y + 1.);
        let now = ui.now;
        if t.to == (0., 0.) {
            (t.from, t.to, t.since) = (to, to, now - 1e6);
            t.mascot.wake(false);
        } else if t.to.0 != to.0 && t.since + CROUCH + JUMP < now {
            (t.from, t.to, t.since) = (t.to, to, now);
            t.mascot.hide();
        }
        t.to = to;
        let gone = now - t.since - CROUCH;
        let u = if ui.motion { (gone / JUMP).clamp(0., 1.) as f32 } else { 1. };
        if u >= 1. && !t.mascot.awake() {
            t.mascot.act(pose);
            t.mascot.talk(1.6);
        }
        if ui.pointer() != t.pointer.0 {
            t.pointer = (ui.pointer(), now);
        }
        let smooth = u * u * (3. - 2. * u);
        let at = (t.from.0 + (to.0 - t.from.0) * smooth, t.from.1 + (to.1 - t.from.1) * smooth - 70. * 4. * u * (1. - u));
        // It follows the pointer with its eyes while it moves, and a little after.
        let (px, py) = ui.pointer();
        t.mascot.look = (px >= 0. && t.pointer.1 > 0. && now - t.pointer.1 < 1500. && t.mascot.awake()).then(|| {
            let (dx, dy) = (px - at.0, py - (at.1 - size * 0.45));
            let d = dx.hypot(dy).max(140.);
            (dx / d, dy / d)
        });

        let scrim = std::mem::replace(&mut ui.th.scrim, Argb { a: 0, r: 0, g: 0, b: 0 });
        ui.popup(owner, |ui, shown| {
            let c = scrim.alpha(shown);
            let hole = target.unwrap_or(rect(b.cx(), b.cy(), 0., 0.));
            let mut edge = |n: u8, v: f32| ui.anim(id_of(owner, ("hole", n)), v, 380.);
            let hole = rect(edge(0, hole.x), edge(1, hole.y), edge(2, hole.w), edge(3, hole.h));
            let accent = ui.th.accent.alpha(if target.is_some() { shown } else { 0. });
            veil(ui, hole, c, accent);

            ui.node(id_of(owner, "face"), b, Role::Handle, "", true, 0);
            ui.fill(b, 12., ui.th.flyout);
            ui.stroke(b, 12., ui.th.flyout_line, 1.);
            let (x, mut y) = (b.x + 24., b.y + 22.);
            // The first of the buttons is the one that has the keyboard.
            let foot = rect(x, b.bottom() - 20. - ROW, inner, ROW);
            let next = match t.step {
                0 => tr("Show me", "Enséñamela"),
                _ if last => tr("Start using it", "Empezar a usarlo"),
                _ => tr("Next", "Siguiente"),
            };
            let nw = ui.button_width(next, None).max(96.);
            let mut to = t.step;
            if ui.button(id_of(owner, "next"), rect(foot.right() - nw, foot.y, nw, ROW), next, None, Button::Accent, true) {
                to += 1;
            }
            let other = if t.step == 0 { tr("Not now", "Ahora no") } else { tr("Back", "Atrás") };
            let ow = ui.button_width(other, None).max(80.);
            if ui.button(id_of(owner, "back"), rect(foot.right() - nw - 8. - ow, foot.y, ow, ROW), other, None, Button::Standard, true) {
                to = t.step.checked_sub(1).unwrap_or(STEPS);
            }
            if t.step == 0 {
                let note = tr("Also in General", "También en General");
                let room = foot.w - nw - ow - 24.;
                // With very large text the buttons need its place.
                if ui.measure(note, CAPTION) <= room {
                    ui.say(note, CAPTION, x, foot.cy(), room, ui.th.ink3);
                }
            } else {
                let leave = tr("Skip", "Omitir");
                let lw = ui.button_width(leave, None);
                // Long words take the place of the dots.
                let dots = last || STEPS as f32 * 14. + 6. + lw <= foot.w - nw - 8. - ow - 4.;
                for n in 0..if dots { STEPS } else { 0 } {
                    let long = ui.anim(id_of(owner, ("dot", n)), (n == t.step) as u8 as f32, 200.);
                    let before: f32 = (0..n).map(|m| 14. + if m == t.step { 12. } else { 0. }).sum();
                    ui.fill(rect(x + before, foot.cy() - 3., 6. + 12. * long, 6.), 3., if n <= t.step { ui.th.accent } else { ui.th.ink3 });
                }
                if !last {
                    let at = if dots { STEPS as f32 * 14. + 6. } else { 0. };
                    if ui.button(id_of(owner, "skip"), rect(x + at, foot.y, lw, ROW), leave, None, Button::Subtle, true) {
                        to = STEPS;
                    }
                }
            }

            // Read out at each stop.
            ui.node(id_of(owner, ("said", t.step, on)), rect(x, y, inner, 20.), Role::Alert, &format!("{title}. {text}"), true, 0);
            y += ui.paragraph(title, title_style, x, y, inner, ui.th.ink) + 6.;
            y += ui.paragraph(&text, BODY, x, y, inner, ui.th.ink2) + 16.;
            match t.step {
                2 => {
                    // Over the real switch, which is under the veil.
                    if let Some(r) = toggle.filter(|_| target.is_some()) {
                        let id = id_of(owner, "try");
                        let st = ui.node(id, r, Role::Toggle(on), name, self.data.policies[i].is_none(), 0);
                        ui.ring(st, r, 6.);
                        if ui.clicked(id) {
                            self.data.set_enabled(i, !on);
                            t.mascot.act(if on { pose } else { Pose::Joy });
                            ui.wake_at(ui.now);
                        }
                    }
                }
                4 => taskbar(ui, rect(x, y, inner.min(280.), 40.)),
                5 => {
                    let bw = 240f32.min(inner * 0.6);
                    for (n, label) in [res("LanguageHeader.Header"), res("ColorModeHeader.Header")].into_iter().enumerate() {
                        ui.say(label, BODY, x, y + ROW / 2., inner - bw - 12., ui.th.ink);
                        ui.label = (label.to_string(), String::new());
                        let (id, at) = (id_of(owner, ("own", n)), rect(x + inner - bw, y, bw, ROW));
                        if n == 0 { self.language_box(ui, id, at) } else { self.theme_box(ui, id, at) }
                        ui.label = Default::default();
                        y += ROW + 8.;
                    }
                    y += 4.;
                    let some = if inner < 480. { 2 } else { FIRST.len() };
                    let each = (inner + 8.) / some as f32 - 8.;
                    for (n, key) in FIRST[..some].iter().enumerate() {
                        let Some(m) = ALL.iter().position(|m| m.key == *key) else { continue };
                        let r = rect(x + n as f32 * (each + 8.), y, each, 40.);
                        let id = id_of(owner, ("first", n));
                        let st = ui.node(id, r, Role::Button, catalog::name(m), true, 0);
                        ui.fill(r, 5., if st.press { ui.th.control_press } else if st.hover { ui.th.control_hover } else { ui.th.control });
                        ui.stroke(r, 5., ui.th.control_line, 1.);
                        ui.ring(st, r, 5.);
                        assets::icon(ui, catalog::entry(m).icon, 20., r.x + 20., r.cy());
                        ui.say(catalog::name(m), BODY, r.x + 38., r.cy(), r.w - 44., ui.th.ink);
                        if ui.clicked(id) {
                            self.go(ui, Page::Module(m));
                            to = STEPS;
                        }
                    }
                    let all = tr("See what every tool does", "Ver qué hace cada herramienta");
                    let more = ui.button_width(all, None).min(inner);
                    if ui.button(id_of(owner, "welcome"), rect(x - 12., y + 48., more, ROW), all, None, Button::Subtle, true) {
                        open_window(Window::Oobe, &self.data.store.root, self.data.private, self.host);
                        to = STEPS;
                    }
                }
                _ => {}
            }
            t.mascot.live(ui);
            if u < 1. {
                ui.wake_at(ui.now + 15.);
            }
            if size > 0. {
                t.mascot.draw(ui, size, at.0, at.1);
            }
            if to != t.step {
                t.step = to;
                ui.wake_at(ui.now);
            }
        });
        ui.th.scrim = scrim;
        if t.step < STEPS {
            self.tour = Some(t);
        } else {
            ui.close_popup();
        }
    }
}
