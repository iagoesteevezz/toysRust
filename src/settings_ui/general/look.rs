//! The theme, the accent, the size of the text and how much moves.
use super::*;

const THEMES: [&str; 3] = ["dark", "light", "system"];

impl Settings {
    pub(super) fn look_page(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("Colors", "Colores"));
        self.appearance(ui, c);
        self.own_switches(ui, c, &[
            ("black_dark", false, '\u{E708}', tr("Black background in the dark theme", "Fondo negro en el tema oscuro"), tr("For OLED screens. The windows are then solid.", "Para pantallas OLED. Las ventanas quedan sólidas.")),
        ]);
        self.accent_setting(ui, c);
        cards::group(ui, c, tr("Text and size", "Texto y tamaño"));
        self.text_size_setting(ui, c);
        self.own_switches(ui, c, &[
            ("compact", false, '\u{E73F}', tr("Compact view", "Vista compacta"), tr("Shorter rows in this window.", "Filas más bajas en esta ventana.")),
            ("wide_scrollbars", false, '\u{E8CB}', tr("Wide scrollbars", "Barras de desplazamiento anchas"), tr("Always at full width, as when the pointer is on them.", "Siempre a todo su ancho, como al pasar el ratón por encima.")),
        ]);
        cards::group(ui, c, tr("Movement", "Movimiento"));
        self.own_switches(ui, c, &[
            ("animations", true, '\u{E7F4}', tr("Animations", "Animaciones"), tr("Off stops them in ToysRust. On, Windows' own setting still counts.", "Desactivadas, ToysRust no anima nada. Activadas, sigue contando el ajuste de Windows.")),
        ]);
    }

    fn accent_setting(&mut self, ui: &mut Ui, c: &mut Col) {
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
            tr("Custom", "Personalizado"),
        ];
        let desc = tr("Of ToysRust's windows. High contrast always wins.", "De las ventanas de ToysRust. El alto contraste siempre manda.");
        let control = ui.dropdown_width(&names).max(240.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E771}'), desc, control, ..Card::new(tr("Accent color", "Color de énfasis")) });
        let chosen = prefs::accent_of(&own);
        if let Some(n) = ui.dropdown(id_of(4, "accent"), at, &names, Some(chosen), true) {
            let word = n.checked_sub(1).map_or("windows", |i| prefs::ACCENTS.get(i).map_or("custom", |a| a.0));
            self.data.save_own("accent", json!(word));
        }
        if chosen <= prefs::ACCENTS.len() {
            return;
        }
        let desc = tr("It is made lighter or darker where needed so that it reads well.", "Se aclara u oscurece donde haga falta para que se lea bien.");
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E790}'), desc, control: Ui::color_width(false), ..Card::new(tr("Custom color", "Color personalizado")) });
        if let Some(n) = ui.color(id_of(4, "accent_color"), at, Argb::rgb(prefs::custom_of(&own)), false, true) {
            self.data.save_own("accent_color", json!(format!("#{:02X}{:02X}{:02X}", n.r, n.g, n.b)));
        }
    }

    fn theme_names() -> [&'static str; 3] {
        [res("Radio_Theme_Dark.Content"), res("Radio_Theme_Light.Content"), res("Radio_Theme_Default.Content")]
    }

    pub(in crate::settings_ui) fn theme_box(&mut self, ui: &mut Ui, id: Id, at: Rect) {
        let names = Self::theme_names();
        let chosen = match mode_of(&self.data.general) {
            Mode::Dark => 0,
            Mode::Light => 1,
            Mode::System => 2,
        };
        if let Some(n) = ui.dropdown(id, at, &names, Some(chosen), true) {
            let saved = Store::update(&self.data.store.general_path(), |g| g["theme"] = json!(THEMES[n]));
            self.data.done(saved);
        }
    }

    fn appearance(&mut self, ui: &mut Ui, c: &mut Col) {
        let y = c.y;
        // The second line is the link to Windows' own page of colors.
        // Wider than usual with a larger text.
        let control = ui.dropdown_width(&Self::theme_names()).max(240.);
        let link = res("Windows_Color_Settings.Content");
        // A link that does not fit beside the list sends it below, as asking for all the width does.
        let room = if ui.measure(link, BODY) > c.w - 58. - 24. - control - 16. { c.w } else { control };
        let mut at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E790}'), desc: " ", control: room, ..Card::new(res("ColorModeHeader.Header")) });
        at.w = at.w.min(control);
        self.theme_box(ui, id_of(2, "theme"), at);
        ui.label = Default::default();
        // On the second line, however tall the card is. In a narrow window the list goes under it.
        let below = if at.x <= c.x + 58. { ROW + 8. } else { 0. };
        cards::web_link(ui, c.x + 58., y + (c.y - 2. - below - y) / 2. + 10., link, "ms-settings:colors");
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
}

#[cfg(test)]
mod tests {
    use super::{*, super::super::tests::{click, flip, start, temp}};
    use crate::ui::Role;

    #[test]
    fn a_custom_accent_is_read_and_stays_readable() {
        let v = json!({"accent": "custom", "accent_color": "#FFFF00"});
        assert_eq!(prefs::look_of(&v), (prefs::ACCENTS.len() + 1, 0xFFFF00, false));
        // Without a color, or with a broken one, there is still an accent.
        assert_eq!(prefs::custom_of(&json!({"accent_color": "yellow"})), 0x0078D4);
        // Yellow reads on dark as it is, and is darkened for light.
        assert_eq!(prefs::readable(0xFFFF00, true), 0xFFFF00);
        assert_ne!(prefs::readable(0xFFFF00, false), 0xFFFF00);
    }

    #[test]
    fn the_custom_color_and_the_black_theme_are_chosen_on_the_page() {
        let root = temp("look");
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Look);
        let mut ui = start(&mut view, (1000., 4000.));
        let card = |ui: &Ui| ui.nodes.iter().any(|n| matches!(&n.role, Role::Combo { value, .. } if value == "#0078D4"));
        assert!(!card(&ui));
        click(&mut ui, &mut view, "Accent color");
        click(&mut ui, &mut view, "Custom");
        assert!(card(&ui));
        flip(&mut ui, &mut view, "Black background in the dark theme");
        assert_eq!(Store::read(&prefs::path(&root)).unwrap(), json!({"accent": "custom", "black_dark": true}));
        // The other tests expect the defaults.
        prefs::apply(&Value::Null);
        std::fs::remove_dir_all(root).unwrap();
    }
}
