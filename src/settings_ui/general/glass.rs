//! What is behind the windows and flyouts, and the adjustable glass.
use super::*;
use crate::{material::{self, Kind as Surface}, ui::widgets::Span};

/// The window material of each ready-made look; in all of them flyouts are "default" and a maximized window is not apart.
const LOOKS: [&str; 3] = ["default", "glass", "none"];

/// The ready-made look that is seen, if any.
fn ready_made(choice: &material::Choice) -> Option<usize> {
    LOOKS.iter().position(|l| {
        let look = material::Choice::read(&json!({"material": l}));
        // With everything solid, maximizing changes nothing.
        [false, true].iter().all(|f| look.kind(*f) == choice.kind(*f)) && (!choice.solid_maximized || look.kind(false) == Surface::Solid)
    })
}

impl Settings {
    /// What is behind the windows and flyouts, and the adjustable glass.
    pub(super) fn glass_page(&mut self, ui: &mut Ui, c: &mut Col) {
        if !material::supported() {
            let text = tr("Transparency needs Windows 11 22H2. On this computer ToysRust's windows are solid.", "La transparencia necesita Windows 11 22H2. En este equipo las ventanas de ToysRust son sólidas.");
            c.y += ui.info(c.x, c.y + 4., c.w, Tone::Info, text) + 8.;
            return;
        }
        let choice = material::Choice::read(&self.data.own);
        self.looks(ui, c, &choice);
        cards::group(ui, c, tr("Materials", "Materiales"));
        let rows = [
            ("material", choice.window, '\u{E7B5}', tr("Window material", "Material de las ventanas"), tr("Behind ToysRust's windows. Needs Windows 11 22H2; otherwise they are solid.", "Detrás de las ventanas de ToysRust. Necesita Windows 11 22H2; si no, son sólidas."), tr("As PowerToys", "Como PowerToys")),
            ("flyout_material", choice.flyout, '\u{E8A7}', tr("Flyouts and pop-ups material", "Material de los paneles emergentes"), tr("Quick Access, PowerToys Run, Command Palette, the Quick Accent bar and other pop-up panels.", "Quick Access, PowerToys Run, Command Palette, la barra de Quick Accent y otros paneles emergentes."), tr("Same as windows", "Como las ventanas")),
        ];
        for (key, chosen, glyph, title, desc, first) in rows {
            let names = [first, tr("None (solid)", "Ninguno (sólido)"), "Mica", "Mica Alt", tr("Acrylic", "Acrílico"), tr("Glass", "Cristal")];
            let control = ui.dropdown_width(&names).max(240.);
            let at = cards::card(ui, c, &Card { art: Art::Glyph(glyph), desc, control, ..Card::new(title) });
            let now = material::KINDS.iter().position(|k| k.1 == chosen);
            if let Some(n) = ui.dropdown(id_of(4, key), at, &names, now, true) {
                self.data.save_own(key, json!(material::KINDS[n].0));
            }
        }
        let title = tr("Solid when maximized", "Sólido al maximizar");
        let desc = tr("A maximized window has nothing of interest behind it.", "Una ventana maximizada no tiene nada que merezca verse detrás.");
        if cards::switch_card(ui, id_of(4, "solid_maximized"), c, Card { art: Art::Glyph('\u{E922}'), desc, ..Card::new(title) }, choice.solid_maximized, false) {
            self.data.save_own("solid_maximized", json!(!choice.solid_maximized));
        }
        let kinds = [choice.kind(false), choice.kind(true)];
        let plain = ui.th.contrast || material::system_plain();
        if ui.th.black && !plain && kinds[0] != Surface::Solid {
            let text = tr("The black background of the dark theme makes the windows solid.", "El fondo negro del tema oscuro hace que las ventanas sean sólidas.");
            c.y += ui.info(c.x, c.y + 4., c.w, Tone::Info, text) + 8.;
        }
        if plain && kinds != [Surface::Solid; 2] {
            let text = tr("Transparency is off (Windows' setting, high contrast or battery saver), so everything is solid.", "La transparencia está desactivada (ajuste de Windows, contraste alto o ahorro de batería): todo se ve sólido.");
            c.y += ui.info(c.x, c.y + 4., c.w, Tone::Info, text) + 8.;
        }
        self.preview(ui, c, &choice);
        if kinds.contains(&Surface::Glass) {
            cards::group(ui, c, tr("Adjustable glass", "Cristal ajustable"));
            self.glass_settings(ui, c, choice.glass);
        }
    }

    fn looks(&mut self, ui: &mut Ui, c: &mut Col, choice: &material::Choice) {
        let mut names = vec![tr("As PowerToys", "Como PowerToys"), tr("Glass everywhere", "Cristal en todo"), tr("Solid, for recording and sharing the screen", "Sólido, para grabar y compartir pantalla")];
        let chosen = ready_made(choice);
        // Only there while it is what is seen: choosing it would do nothing.
        if chosen.is_none() {
            names.push(tr("Custom", "Personalizado"));
        }
        let desc = tr("Sets at once the materials of windows and pop-ups.", "Ajusta de una vez los materiales de ventanas y paneles.");
        let control = ui.dropdown_width(&names).max(240.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E771}'), desc, control, ..Card::new(tr("Ready-made looks", "Estilos preparados")) });
        if let Some(n) = ui.dropdown(id_of(4, "ready_made"), at, &names, chosen.or(Some(LOOKS.len())), true)
            && let Some(window) = LOOKS.get(n)
        {
            self.data.save_own("material", json!(window));
            self.data.save_own("flyout_material", json!("default"));
            self.data.save_own("solid_maximized", json!(false));
        }
    }

    /// The window and the flyout material over a colorful desktop.
    fn preview(&mut self, ui: &mut Ui, c: &mut Col, choice: &material::Choice) {
        const SIZE: (usize, usize) = (240, 104);
        let r = cards::panel(ui, c, SIZE.1 as f32 + 24.);
        let plain = ui.th.contrast || material::system_plain();
        let w = ((r.w - 36.) / 2.).min(SIZE.0 as f32);
        for (i, (flyout, name)) in [(false, tr("Windows", "Ventanas")), (true, tr("Pop-ups", "Emergentes"))].into_iter().enumerate() {
            let kind = choice.now(flyout, false, plain || ui.th.black && !flyout);
            let th = &ui.th;
            let layer = material::layer(kind, flyout, choice.glass);
            let kind = if layer.is_some() { Surface::Glass } else { kind };
            let pixels = material::preview(kind, layer.unwrap_or(choice.glass), th.dark, th.back, th.card, SIZE);
            let at = rect(r.x + 12. + i as f32 * (w + 12.), r.y + 12., w, SIZE.1 as f32);
            ui.image(at, &Image { size: (SIZE.0 as u32, SIZE.1 as u32), pixels: std::rc::Rc::new(pixels) });
            let inside = at.inset(at.w / 10. + 10., at.h / 8. + 14.);
            let (ink, ink2) = if kind == Surface::Glass { (ui.th.ink, material::glass_inks(ui.th.dark).0) } else { (ui.th.ink, ui.th.ink2) };
            ui.say(name, STRONG, inside.x, inside.y + 10., inside.w, ink);
            ui.say(tr("Sample text", "Texto de ejemplo"), CAPTION, inside.x, inside.y + 34., inside.w, ink2);
        }
    }

    fn glass_settings(&mut self, ui: &mut Ui, c: &mut Col, g: material::Glass) {
        let floor = material::glass_back(g, ui.th.dark, ui.th.back, ui.th.card).1;
        let faint = tr("Below {} %, texts may be hard to read over some backgrounds.", "Por debajo del {} %, los textos pueden costar de leer sobre algunos fondos.").replace("{}", &floor.to_string());
        let sliders = [
            ("glass_frost", g.frost, 100., tr("Frost", "Esmerilado"), tr("Extra blur of what is behind.", "Desenfoque añadido a lo que hay detrás.")),
            ("glass_strength", g.strength, 100., tr("Tint strength", "Intensidad del tinte"), ""),
            ("glass_saturation", g.saturation, 200., tr("Saturation", "Saturación"), ""),
            ("glass_opacity", g.opacity, 100., tr("Opacity", "Opacidad"), if g.opacity < floor { faint.as_str() } else { "" }),
        ];
        let title = tr("Tint color", "Color del tinte");
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E790}'), control: Ui::color_width(false), ..Card::new(title) });
        if let Some(n) = ui.color(id_of(4, "glass_tint"), at, Argb::rgb(g.tint), false, true) {
            self.data.save_own("glass_tint", json!(format!("#{:02X}{:02X}{:02X}", n.r, n.g, n.b)));
        }
        for (key, value, max, name, desc) in sliders {
            let title = format!("{name}: {value} %");
            let at = cards::card(ui, c, &Card { desc, control: 240., ..Card::new(&title) });
            if let Some(v) = ui.slider(id_of(4, key), at, value as f64, Span { min: 0., max, step: 5. }, true) {
                self.data.save_own(key, json!(v.round() as u64));
            }
        }
        ui.label = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_made_looks_are_told_from_the_values() {
        let look = |v: Value| ready_made(&material::Choice::read(&v));
        assert_eq!(look(json!({})), Some(0));
        assert_eq!(look(json!({"material": "mica", "flyout_material": "acrylic"})), Some(0));
        assert_eq!(look(json!({"material": "glass"})), Some(1));
        assert_eq!(look(json!({"material": "none", "solid_maximized": true})), Some(2));
        for v in [json!({"material": "acrylic"}), json!({"flyout_material": "glass"}), json!({"material": "glass", "solid_maximized": true})] {
            assert_eq!(look(v.clone()), None, "{v}");
        }
    }
}
