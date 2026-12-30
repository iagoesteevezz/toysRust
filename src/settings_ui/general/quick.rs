//! Quick Access and the icon next to the clock.
use super::*;
use crate::app;

#[derive(Default)]
pub struct State {
    icons: bool,
}

impl Settings {
    pub(super) fn quick_page(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("Icon next to the clock", "Icono junto al reloj"));
        self.tray_icon(ui, c);
        cards::group(ui, c, tr("Quick Access", "Acceso rápido"));
        self.flyout(ui, c);
    }

    /// Whether the icon is there, and what pressing it does.
    fn tray_icon(&mut self, ui: &mut Ui, c: &mut Col) {
        let shown = self.data.general["show_tray_icon"].as_bool().unwrap_or(true);
        let desc = tr("To see the settings, open ToysRust again. Without the icon there are no notifications.", "Para ver los ajustes, abre ToysRust otra vez. Sin el icono no salen notificaciones.");
        let what = Card { art: Art::Glyph('\u{E75B}'), desc, ..Card::new(res("ShowSystemTrayIcon.Header")) };
        if cards::switch_card(ui, id_of(2, "tray"), c, what, shown, false) {
            self.save_general("show_tray_icon", json!(!shown));
        }
        // Its menu is the other way out.
        if !shown && !self.host.is_invalid() {
            let (title, button) = (tr("Close ToysRust", "Cerrar ToysRust"), tr("Exit", "Salir"));
            let desc = tr("Its utilities stop until you open it again.", "Sus utilidades se paran hasta que lo abras otra vez.");
            let control = ui.button_width(button, None);
            let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E7E8}'), desc, control, ..Card::new(title) });
            if ui.button(id_of(2, "exit"), at, button, None, Button::Standard, true) {
                let _ = unsafe { PostMessageW(Some(self.host), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                ui.close = true;
            }
        }
        let names = [tr("Quick Access", "Acceso rápido"), tr("Settings", "Ajustes"), tr("Menu", "Menú"), tr("Nothing", "Nada")];
        let titles = [tr("Click on the icon", "Clic en el icono"), tr("Double click on the icon", "Doble clic en el icono"), tr("Middle click on the icon", "Clic central en el icono")];
        for (n, title) in titles.into_iter().enumerate() {
            let desc = if n == 0 { tr("The right click always opens the menu.", "El clic derecho siempre abre el menú.") } else { "" };
            let control = ui.dropdown_width(&names).max(200.);
            let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E962}'), desc, control, enabled: shown, ..Card::new(title) });
            if let Some(to) = ui.dropdown(id_of(2, ("press", n)), at, &names, Some(app::chosen(&self.data.own, n)), shown) {
                self.data.save_own(app::PRESSES[n].0, json!(app::OPENS[to]));
            }
        }
    }

    /// The flyout of the tray icon and the shortcut that shows it.
    fn flyout(&mut self, ui: &mut Ui, c: &mut Col) {
        let on = self.data.general["enable_quick_access"].as_bool().unwrap_or(true);
        let desc = res("GeneralPage_EnableQuickAccess.Description");
        let what = Card { art: Art::Glyph('\u{E7C4}'), desc, ..Card::new(res("GeneralPage_EnableQuickAccess.Header")) };
        if cards::switch_card(ui, id_of(2, "quick"), c, what, on, false) {
            self.save_general("enable_quick_access", json!(!on));
        }
        let keys = Props(&json!({ "properties": { "keys": self.data.general["quick_access_shortcut"] } })).hotkey("keys", Default::default());
        let control = ui.hotkey_width(keys);
        let what = Card { art: Art::Glyph('\u{E765}'), control, enabled: on, ..Card::new(res("GeneralPage_QuickAccessShortcut.Header")) };
        let at = cards::card(ui, c, &what);
        let data = &self.data;
        if let Some(h) = ui.hotkey(id_of(2, "quick-keys"), at, keys, Default::default(), on, &|h| data.clash(h, usize::MAX, "")) {
            self.save_general("quick_access_shortcut", model::hotkey(h));
        }
        let names = ["3", "4", "5"];
        let control = ui.dropdown_width(&names).max(100.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E80A}'), desc: tr("Utilities in each row of Quick Access.", "Utilidades en cada fila del acceso rápido."), control, ..Card::new(tr("Columns", "Columnas")) });
        if let Some(n) = ui.dropdown(id_of(2, "columns"), at, &names, Some(panel::columns(&self.data.own) - 3), true) {
            self.data.save_own("quick_access_columns", json!(n + 3));
        }
        self.quick_access_icons(ui, c);
    }

    /// Which utilities Quick Access shows, and their order.
    fn quick_access_icons(&mut self, ui: &mut Ui, c: &mut Col) {
        let what = Card { art: Art::Glyph('\u{E8FD}'), desc: tr("Choose which ones appear, and in what order.", "Elige cuáles salen y en qué orden."), ..Card::new(tr("Quick access icons", "Iconos del acceso rápido")) };
        self.host_page.quick.icons = cards::expander(ui, id_of(2, "quick-icons"), c, what, self.host_page.quick.icons).1;
        if !self.host_page.quick.icons {
            return;
        }
        let mut all = panel::arranged(&self.data.own);
        // Those that are off do not appear, wherever they are.
        let on: Vec<(usize, usize)> = (0..all.len()).filter_map(|n| Some((n, ALL.iter().position(|m| m.key == all[n].0)?))).filter(|(_, i)| self.data.enabled(*i)).collect();
        if on.is_empty() {
            cards::card(ui, c, &Card::new(res("NoActionsToShow.Text")));
        }
        let mut changed = false;
        for (row, &(n, i)) in on.iter().enumerate() {
            let (key, shown) = all[n];
            let control = cards::switch_width(ui) + 88.;
            let at = cards::card(ui, c, &Card { art: Art::Icon(catalog::entry(i).icon), control, ..Card::new(catalog::name(i)) });
            let arrows = [("up", '\u{E70E}', tr("Move up", "Subir"), row.checked_sub(1)), ("down", '\u{E70D}', tr("Move down", "Bajar"), Some(row + 1).filter(|r| *r < on.len()))];
            for (k, (id, glyph, name, to)) in arrows.into_iter().enumerate() {
                let id = id_of(2, (id, key));
                let label = std::mem::replace(&mut ui.label, (format!("{}: {name}", catalog::name(i)), String::new()));
                if ui.button(id, rect(at.x + k as f32 * 36., at.cy() - 16., 32., 32.), "", Some(glyph), Button::Subtle, to.is_some())
                    && let Some(to) = to
                {
                    all.swap(n, on[to].0);
                    changed = true;
                }
                ui.label = label;
                ui.tip(id, name);
            }
            if cards::switch(ui, id_of(2, ("shown", key)), at, shown, true) {
                all.iter_mut().filter(|q| q.0 == key).for_each(|q| q.1 = !shown);
                changed = true;
            }
        }
        ui.label = Default::default();
        cards::close(c);
        if changed {
            let hidden: Vec<_> = all.iter().filter(|q| !q.1).map(|q| q.0).collect();
            self.data.save_own("quick_access", json!({"order": all.iter().map(|q| q.0).collect::<Vec<_>>(), "hidden": hidden}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::tests::{click, flip, start, temp};

    #[test]
    fn the_icon_and_the_columns_are_saved() {
        let root = temp("quick-page");
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Quick);
        let mut ui = start(&mut view, (1000., 4000.));
        flip(&mut ui, &mut view, res("ShowSystemTrayIcon.Header"));
        assert_eq!(Store::read(&root.join("settings.json")).unwrap()["show_tray_icon"], json!(false));
        assert!(ui.nodes.iter().any(|n| n.name == tr("Click on the icon", "Clic en el icono") && !n.enabled), "nothing to press");
        flip(&mut ui, &mut view, res("ShowSystemTrayIcon.Header"));
        click(&mut ui, &mut view, tr("Middle click on the icon", "Clic central en el icono"));
        click(&mut ui, &mut view, tr("Menu", "Menú"));
        click(&mut ui, &mut view, tr("Columns", "Columnas"));
        click(&mut ui, &mut view, "5");
        let data = Data::new(root.clone(), true);
        assert_eq!((app::chosen(&data.own, 2), panel::columns(&data.own)), (2, 5));
        assert_eq!(panel::size(&data, false).0, 632.);
        std::fs::remove_dir_all(root).unwrap();
    }
}
