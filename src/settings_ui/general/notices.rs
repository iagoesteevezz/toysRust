//! What ToysRust says next to the clock and on the screen.
use super::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

impl Settings {
    pub(super) fn notices_page(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("Notifications", "Notificaciones"));
        self.own_switches(ui, c, &[
            ("notifications", true, '\u{EA8F}', tr("Notifications", "Notificaciones"), tr("Warnings that the utilities show next to the tray icon.", "Avisos que las utilidades muestran junto al icono de la bandeja.")),
            ("notification_sound", true, '\u{E767}', tr("Notification sound", "Sonido de las notificaciones"), tr("Off shows them in silence.", "Desactivado, aparecen en silencio.")),
            ("quiet_full_screen", false, '\u{E740}', tr("Not in full screen", "No en pantalla completa"), tr("Nothing shows while a game, a film or a presentation has the screen.", "No sale nada mientras un juego, una película o una presentación ocupan la pantalla.")),
        ]);
        let toast = self.data.general["show_new_updates_toast_notification"].as_bool().unwrap_or(true);
        let desc = tr("Asks when there is a new version of ToysRust.", "Te pregunta cuando hay una versión nueva de ToysRust.");
        let what = Card { art: Art::Glyph('\u{E895}'), desc, ..Card::new(res("GeneralPage_ShowNewUpdatesToast.Header")) };
        if cards::switch_card(ui, id_of(2, "toast"), c, what, toast, crate::gpo::no_update_toast()) {
            self.save_general("show_new_updates_toast_notification", json!(!toast));
        }
        // A balloon hangs from the icon of the resident process, which shows it.
        let can = !self.host.is_invalid() && prefs::flag(&self.data.own, "notifications", true) && self.data.general["show_tray_icon"].as_bool().unwrap_or(true);
        let what = Card { art: Art::Glyph('\u{E7E7}'), enabled: can, ..Card::new(tr("Show a test notification", "Mostrar una notificación de prueba")) };
        if cards::action_card(ui, id_of(2, "test-toast"), c, &what, '\u{E724}') {
            let _ = unsafe { PostMessageW(Some(self.host), sys::WM_TEST_NOTIFICATION, WPARAM(0), LPARAM(0)) };
        }
        cards::group(ui, c, tr("Signs on the screen", "Carteles en pantalla"));
        let names = [tr("Short", "Poco"), tr("Normal", "Normal"), tr("Long", "Mucho")];
        let desc = tr("The signs of Mute Microphone and Audio Switch. Where each one appears is on its page.", "Los carteles de Silenciar micrófono y Cambiar audio. Dónde sale cada uno se elige en su página.");
        let control = ui.dropdown_width(&names).max(160.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E916}'), desc, control, ..Card::new(tr("Time on the screen", "Tiempo en pantalla")) });
        if let Some(n) = ui.dropdown(id_of(2, "sign-time"), at, &names, Some(prefs::sign_time_of(&self.data.own)), true) {
            self.data.save_own("sign_time", json!(prefs::SIGN_TIMES[n].0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::tests::{click, flip, start, temp};

    #[test]
    fn what_is_chosen_about_notifications_counts() {
        let root = temp("notices");
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Notices);
        let mut ui = start(&mut view, (1000., 4000.));
        assert!(ui.nodes.iter().any(|n| n.name == tr("Show a test notification", "Mostrar una notificación de prueba") && !n.enabled), "nobody to show it");
        flip(&mut ui, &mut view, tr("Not in full screen", "No en pantalla completa"));
        flip(&mut ui, &mut view, res("GeneralPage_ShowNewUpdatesToast.Header"));
        click(&mut ui, &mut view, tr("Time on the screen", "Tiempo en pantalla"));
        click(&mut ui, &mut view, tr("Long", "Mucho"));
        let data = Data::new(root.clone(), true);
        assert!(prefs::flag(&data.own, "quiet_full_screen", false));
        assert_eq!(prefs::SIGN_TIMES[prefs::sign_time_of(&data.own)].1, 4000);
        assert_eq!(data.general["show_new_updates_toast_notification"], json!(false));
        std::fs::remove_dir_all(root).unwrap();
    }
}
