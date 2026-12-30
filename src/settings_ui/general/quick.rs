//! Quick Access and the icon next to the clock.
use super::*;

#[derive(Default)]
pub struct State {
    icons: bool,
}

impl Settings {
    /// The flyout of the tray icon and the shortcut that shows it.
    pub(super) fn quick_page(&mut self, ui: &mut Ui, c: &mut Col) {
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
