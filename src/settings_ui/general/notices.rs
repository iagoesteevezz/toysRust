//! What ToysRust says next to the clock.
use super::*;

impl Settings {
    pub(super) fn notices_page(&mut self, ui: &mut Ui, c: &mut Col) {
        self.own_switches(ui, c, &[
            ("notifications", true, '\u{EA8F}', tr("Notifications", "Notificaciones"), tr("Warnings that the utilities show next to the tray icon.", "Avisos que las utilidades muestran junto al icono de la bandeja.")),
            ("notification_sound", true, '\u{E767}', tr("Notification sound", "Sonido de las notificaciones"), tr("Off shows them in silence.", "Desactivado, aparecen en silencio.")),
        ]);
    }
}
