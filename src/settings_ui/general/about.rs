//! What this is, where to ask and how to help.
use super::*;

impl Settings {
    pub(super) fn about_page(&mut self, ui: &mut Ui, c: &mut Col) {
        let links = [
            (res("GeneralPage_Documentation.Text").to_string(), super::catalog::docs!("toysrust-utilities").to_string()),
            (res("General_Repository.Text").to_string(), crate::update::PAGE.to_string()),
        ];
        let about = own(res("General.ModuleDescription").lines().next().unwrap_or_default());
        cards::intro(ui, c, Some(""), &format!("{about} {}", super::catalog::news()), &links);
        let button = tr("Take the tour", "Hacer el recorrido");
        let what = Card { art: Art::Glyph('\u{E7BE}'), desc: tr("A minute around ToysRust, with Bricky, the brick in the logo.", "Un minuto por ToysRust, con Bricky, la pieza del logotipo."), control: ui.button_width(button, None), ..Card::new(tr("Tour", "Recorrido")) };
        let at = cards::card(ui, c, &what);
        if ui.button(id_of(2, "tour"), at, button, None, Button::Standard, true) {
            self.start_tour();
            ui.wake_at(ui.now);
        }
    }
}
