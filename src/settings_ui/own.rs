//! What PowerToys' settings do not have: ToysRust's own options, the pages visited last and going
//! back to the defaults of a utility.
use super::{cards::{Art, Card, Col}, catalog::MOUSE, *};
use crate::{lang::res, material::{self, Kind as Surface}, modules::zoomit, prefs, ui::widgets::{Kind as Button, Span}};

const RECENT: usize = 5;

/// What `reset` replaced, to put it back.
pub enum Undo {
    Files(Vec<(PathBuf, Value)>),
    ZoomIt(zoomit::config::Config),
}

/// The properties a setting writes.
fn keys(f: &Field) -> Vec<&'static str> {
    let key = f.key.split('#').next().unwrap_or(f.key);
    match f.kind {
        Kind::Group | Kind::None | Kind::Info(..) | Kind::Legend(_) | Kind::Faq(_) | Kind::Link(_) | Kind::Open(..) | Kind::Signal(..) | Kind::JumpPreview | Kind::Timeline | Kind::LocationWarning => vec![],
        Kind::Pair(two) => two.iter().flat_map(keys).collect(),
        Kind::Action(shown) => vec![key, shown],
        Kind::Highlight => vec!["spotlight_mode", "ripple_mode"],
        Kind::Background(_) => vec!["BreakShowBackgroundFile", "BreakShowDesktop"],
        Kind::Location => vec!["latitude", "longitude"],
        _ => vec![key],
    }
}

fn page_keys(page: &ModulePage) -> Vec<&'static str> {
    page.fields.iter().flat_map(keys).collect()
}

/// Takes `a/b` out of an object.
fn remove(at: &mut Value, key: &str) {
    let (path, last) = key.rsplit_once('/').map_or((None, key), |(a, b)| (Some(a), b));
    let mut slot = Some(at);
    for k in path.into_iter().flat_map(|p| p.split('/')) {
        slot = slot.and_then(|s| s.get_mut(k));
    }
    if let Some(o) = slot.and_then(Value::as_object_mut) {
        o.shift_remove(last);
    }
}

impl Data {
    /// Takes the properties of its page out of a utility's files, so its defaults count again. The
    /// switch that turns it on, and what the page does not show, stay.
    pub fn reset(&mut self, i: usize) -> Option<Undo> {
        let page = pages::of(ALL[i].key)?;
        let keys = page_keys(page);
        if matches!(page.shape, Shape::Registry) {
            let registry = zoomit::config::key_path(self.private, &self.store.root);
            let before = zoomit::config::Config::load(&registry);
            let mut now = before.clone();
            keys.iter().for_each(|k| now.reset(k));
            let r = now.save(&registry);
            zoomit::settings_changed(self.private);
            self.done(r);
            return Some(Undo::ZoomIt(before));
        }
        // (file, whether its values are under "properties", which of them are in it)
        let own = |file: &str| self.store.root.join(page.key).join(file);
        let files: Vec<(PathBuf, bool, Vec<&str>)> = match page.shape {
            Shape::Flat(file) => vec![(own(file), false, keys)],
            Shape::Split(file, second) => {
                let (there, here): (Vec<_>, Vec<_>) = keys.into_iter().partition(|k| second.contains(k));
                vec![(self.store.module_path(page.key), true, here), (own(file), false, there)]
            }
            _ => vec![(self.store.module_path(page.key), true, keys)],
        };
        let mut before = vec![];
        let mut result = Ok(());
        for (path, nested, keys) in files {
            let Ok(old) = Store::read(&path) else { continue };
            if !old.is_object() {
                continue;
            }
            let mut new = old.clone();
            if let Some(at) = if nested { new.get_mut("properties") } else { Some(&mut new) } {
                keys.iter().for_each(|k| remove(at, k));
            }
            if new != old {
                result = result.and(Store::write(&path, &new));
                before.push((path, old));
            }
        }
        self.done(result);
        Some(Undo::Files(before))
    }

    pub fn undo(&mut self, undo: Undo) {
        let r = match undo {
            Undo::Files(files) => {
                let mut r = Ok(());
                files.into_iter().for_each(|(path, v)| r = std::mem::replace(&mut r, Ok(())).and(Store::write(&path, &v)));
                r
            }
            Undo::ZoomIt(config) => {
                let r = config.save(&zoomit::config::key_path(self.private, &self.store.root));
                zoomit::settings_changed(self.private);
                r
            }
        };
        self.done(r);
    }

    pub(super) fn save_own(&mut self, key: &str, v: Value) {
        let r = prefs::update(&self.store.root, |d| d[key] = v);
        self.done(r);
        prefs::apply(&self.own);
    }
}

/// The word a page is saved as, which `Page::named` reads back.
fn word(page: Page) -> Option<&'static str> {
    match page {
        Page::Home => Some("Home"),
        Page::General => Some("General"),
        Page::Performance => Some("Performance"),
        Page::Mouse => Some(MOUSE[0].0),
        Page::Module(i) => Some(ALL[i].key),
        Page::Search => None,
    }
}

impl Settings {
    /// Remembers the page that was just opened.
    pub(super) fn visited(&mut self, page: Page) {
        let Some(word) = word(page) else { return };
        if self.data.own["last_page"] == word {
            return;
        }
        let mut recent: Vec<Value> = self.data.own["recent_pages"].as_array().cloned().unwrap_or_default();
        recent.retain(|w| w != word);
        recent.insert(0, json!(word));
        // One more, as the current one is not offered.
        recent.truncate(RECENT + 1);
        let r = prefs::update(&self.data.store.root, |d| (d["last_page"], d["recent_pages"]) = (json!(word), Value::Array(recent)));
        self.data.done(r);
    }

    /// The pages visited before this one, newest first.
    pub(super) fn recent(&self) -> Vec<Page> {
        let words = self.data.own["recent_pages"].as_array();
        let pages = words.into_iter().flatten().filter_map(|w| Page::named(w.as_str()?));
        pages.filter(|p| *p != self.page && *p != Page::Home).take(RECENT).collect()
    }

    /// The options of ToysRust, on the General page.
    pub(super) fn own_settings(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, "ToysRust");
        let own = self.data.own.clone();
        let names = [
            tr("Windows color", "Color de Windows"),
            tr("Blue", "Azul"),
            tr("Teal", "Verde azulado"),
            tr("Green", "Verde"),
            tr("Orange", "Naranja"),
            tr("Red", "Rojo"),
            tr("Pink", "Rosa"),
            tr("Purple", "Morado"),
        ];
        let desc = tr("Of ToysRust's windows. High contrast always wins.", "De las ventanas de ToysRust. El alto contraste siempre manda.");
        let control = ui.dropdown_width(&names).max(240.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E771}'), desc, control, ..Card::new(tr("Accent color", "Color de énfasis")) });
        if let Some(n) = ui.dropdown(id_of(4, "accent"), at, &names, Some(prefs::accent_of(&own)), true) {
            self.data.save_own("accent", json!(n.checked_sub(1).map_or("windows", |i| prefs::ACCENTS[i].0)));
        }
        self.text_size_setting(ui, c);
        self.material_settings(ui, c);
        let switches = [
            ("animations", true, '\u{E7F4}', tr("Animations", "Animaciones"), tr("Off stops them in ToysRust. On, Windows' own setting still counts.", "Desactivadas, ToysRust no anima nada. Activadas, sigue contando el ajuste de Windows.")),
            ("compact", false, '\u{E73F}', tr("Compact view", "Vista compacta"), tr("Shorter rows in this window.", "Filas más bajas en esta ventana.")),
            ("wide_scrollbars", false, '\u{E8CB}', tr("Wide scrollbars", "Barras de desplazamiento anchas"), tr("Always at full width, as when the pointer is on them.", "Siempre a todo su ancho, como al pasar el ratón por encima.")),
            ("notifications", true, '\u{EA8F}', tr("Notifications", "Notificaciones"), tr("Warnings that the utilities show next to the tray icon.", "Avisos que las utilidades muestran junto al icono de la bandeja.")),
            ("notification_sound", true, '\u{E767}', tr("Notification sound", "Sonido de las notificaciones"), tr("Off shows them in silence.", "Desactivado, aparecen en silencio.")),
            ("reopen_last_page", false, '\u{E81C}', tr("Open on the last page", "Abrir por la última página"), tr("This window starts where you left it instead of on Home.", "Esta ventana empieza donde la dejaste y no en Inicio.")),
        ];
        for (key, default, glyph, title, desc) in switches {
            let on = own[key].as_bool().unwrap_or(default);
            // Nothing to sound without them.
            let enabled = key != "notification_sound" || prefs::flag(&own, "notifications", true);
            if cards::switch_card(ui, id_of(4, key), c, Card { art: Art::Glyph(glyph), desc, enabled, ..Card::new(title) }, on, false) {
                self.data.save_own(key, json!(!on));
            }
        }
    }

    fn text_size_setting(&mut self, ui: &mut Ui, c: &mut Col) {
        let sizes = prefs::TEXT_SIZES.map(|n| format!("{n} %"));
        let mut names = vec![tr("Same as Windows", "Como en Windows")];
        names.extend(sizes.iter().map(String::as_str));
        let desc = tr("Of ToysRust's windows. Icons keep their size.", "De las ventanas de ToysRust. Los iconos no cambian de tamaño.");
        let control = ui.dropdown_width(&names).max(240.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E8D2}'), desc, control, ..Card::new(tr("Text size", "Tamaño del texto")) });
        let now = prefs::text_size_of(&self.data.own);
        let now = prefs::TEXT_SIZES.iter().position(|n| *n == now).map_or(0, |i| i + 1);
        if let Some(n) = ui.dropdown(id_of(4, "text_size"), at, &names, Some(now), true) {
            self.data.save_own("text_size", json!(n.checked_sub(1).map_or(0, |i| prefs::TEXT_SIZES[i])));
        }
    }

    /// What is behind the windows and flyouts, and the adjustable glass.
    fn material_settings(&mut self, ui: &mut Ui, c: &mut Col) {
        let choice = material::Choice::read(&self.data.own);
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
        if (ui.th.contrast || material::system_plain()) && kinds != [Surface::Solid; 2] {
            let text = tr("Transparency is off (Windows' setting, high contrast or battery saver), so everything is solid.", "La transparencia está desactivada (ajuste de Windows, contraste alto o ahorro de batería): todo se ve sólido.");
            c.y += ui.info(c.x, c.y + 4., c.w, Tone::Info, text) + 8.;
        }
        self.preview(ui, c, &choice);
        if kinds.contains(&Surface::Glass) {
            self.glass_settings(ui, c, choice.glass);
        }
    }

    /// The window and the flyout material over a colorful desktop.
    fn preview(&mut self, ui: &mut Ui, c: &mut Col, choice: &material::Choice) {
        const SIZE: (usize, usize) = (240, 104);
        let r = cards::panel(ui, c, SIZE.1 as f32 + 24.);
        let plain = ui.th.contrast || material::system_plain();
        let w = ((r.w - 36.) / 2.).min(SIZE.0 as f32);
        for (i, (flyout, name)) in [(false, tr("Windows", "Ventanas")), (true, tr("Pop-ups", "Emergentes"))].into_iter().enumerate() {
            let kind = choice.now(flyout, false, plain);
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

    /// The card at the end of a utility's page: back to its defaults, or back from that.
    pub(super) fn reset_card(&mut self, ui: &mut Ui, c: &mut Col, i: usize) {
        if pages::of(ALL[i].key).is_none_or(|p| page_keys(p).is_empty()) {
            return;
        }
        let done = self.undo.as_ref().is_some_and(|u| u.0 == i);
        let title = format!("{} – {}", tr("Default settings", "Ajustes predeterminados"), catalog::name(i));
        let desc = if done {
            tr("Restored. You can still undo it while this page is open.", "Restablecidos. Puedes deshacerlo mientras sigas en esta página.")
        } else {
            tr("Puts the options of this page back as they came. It stays on or off.", "Devuelve las opciones de esta página a como venían. Sigue activada o desactivada.")
        };
        let button = if done { tr("Undo", "Deshacer") } else { tr("Restore defaults", "Restablecer") };
        let control = ui.button_width(button, None);
        c.y += 8.;
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E7A7}'), desc, control, ..Card::new(&title) });
        if ui.button(id_of(4, ("reset", i)), at, button, None, Button::Standard, true) {
            match self.undo.take() {
                Some((m, undo)) if m == i => self.data.undo(undo),
                _ => {
                    self.flush();
                    self.undo = self.data.reset(i).map(|u| (i, u));
                }
            }
        }
        ui.label = Default::default();
    }

    /// The name of a page in the list of recent ones, and its icon.
    pub(super) fn page_entry(page: Page) -> (&'static str, &'static str) {
        match page {
            Page::Module(i) => (catalog::name(i), catalog::entry(i).icon),
            Page::Mouse => (res("MouseUtils.ModuleTitle"), "MouseUtils"),
            Page::General => (res("Shell_General.Content"), "PowerToys"),
            Page::Performance => (tr("Performance", "Rendimiento"), "PowerToys"),
            _ => (res("DashboardTitle.Text"), "PowerToys"),
        }
    }
}
