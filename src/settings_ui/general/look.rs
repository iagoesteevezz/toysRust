//! The theme, the accent, the size of the text and how much moves.
use super::*;

const THEMES: [&str; 3] = ["dark", "light", "system"];

impl Settings {
    pub(super) fn look_page(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("Colors", "Colores"));
        self.appearance(ui, c);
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
        ];
        let desc = tr("Of ToysRust's windows. High contrast always wins.", "De las ventanas de ToysRust. El alto contraste siempre manda.");
        let control = ui.dropdown_width(&names).max(240.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E771}'), desc, control, ..Card::new(tr("Accent color", "Color de énfasis")) });
        if let Some(n) = ui.dropdown(id_of(4, "accent"), at, &names, Some(prefs::accent_of(&own)), true) {
            self.data.save_own("accent", json!(n.checked_sub(1).map_or("windows", |i| prefs::ACCENTS[i].0)));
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
