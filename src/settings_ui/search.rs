//! The search box of the title bar and its page of results (`SearchResultsPage.xaml`).
use super::{assets, cards::{Art, Card, Col}, *};
use crate::lang::res;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_F, VK_RETURN, VK_UP};

const SHOWN: usize = 6;

#[derive(Default)]
pub struct Search {
    pub query: String,
    /// The suggestions under the box.
    open: bool,
    /// Whether the box had the focus last time.
    focused: bool,
    highlight: usize,
}

pub struct Hit {
    pub page: Page,
    /// The module and, for a setting of its page, the key of the field to scroll to.
    pub target: Option<(usize, &'static str)>,
    pub title: &'static str,
    /// The page it is on.
    pub place: &'static str,
    pub desc: &'static str,
    icon: &'static str,
}

/// Modules and settings whose texts have `query`; those that start with it first.
pub fn find(query: &str) -> (Vec<Hit>, Vec<Hit>) {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Default::default();
    }
    let has = |s: &str| s.to_lowercase().contains(&q);
    let (mut modules, mut settings) = (Vec::new(), Vec::new());
    for (i, info) in ALL.iter().enumerate() {
        let (name, about, icon) = (catalog::name(i), catalog::about(i), catalog::entry(i).icon);
        let mouse = catalog::is_mouse(info.key);
        let page = if mouse { Page::Mouse } else { Page::Module(i) };
        if has(name) || has(about) {
            modules.push(Hit { page, target: mouse.then_some((i, "")), title: name, place: name, desc: about, icon });
        }
        for f in pages::of(info.key).map_or(&[][..], |p| p.fields) {
            let (title, desc) = (t(f.title), t(f.desc));
            if !matches!(f.kind, Kind::Group | Kind::Info(..) | Kind::Legend(_) | Kind::Faq(_) | Kind::Apps | Kind::List) && !title.is_empty() && (has(title) || has(desc)) {
                settings.push(Hit { page, target: Some((i, f.key)), title, place: name, desc, icon });
            }
        }
    }
    let general = res("Shell_General.Content");
    for title in [res("GeneralPage_RunAtStartUp.Header"), res("GeneralSettings_AlwaysRunAsAdminText.Header"), res("LanguageHeader.Header"), res("ColorModeHeader.Header"), res("General_SettingsBackupAndRestore.Header"), tr("Accent color", "Color de énfasis"), tr("Text size", "Tamaño del texto"), tr("Animations", "Animaciones"), tr("Compact view", "Vista compacta"), tr("Wide scrollbars", "Barras de desplazamiento anchas"), tr("Notifications", "Notificaciones"), tr("Notification sound", "Sonido de las notificaciones"), tr("Open on the last page", "Abrir por la última página"), res("General_VersionAndUpdate.Header"), res("GeneralPage_AutoDownloadAndInstallUpdates.Header"), tr("Tour", "Recorrido"), res("GeneralPage_EnableQuickAccess.Header"), res("GeneralPage_QuickAccessShortcut.Header"), tr("Quick access icons", "Iconos del acceso rápido"), tr("Window material", "Material de las ventanas"), tr("Flyouts and pop-ups material", "Material de los paneles emergentes")] {
        // "Back up" is also "backup".
        if has(title) || has(&title.replace(' ', "")) {
            settings.push(Hit { page: Page::General, target: None, title, place: general, desc: "", icon: "PowerToys" });
        }
    }
    modules.sort_by_key(|h| !h.title.to_lowercase().starts_with(&q));
    (modules, settings)
}

impl Settings {
    fn choose(&mut self, ui: &mut Ui, page: Page, target: Option<(usize, &'static str)>) {
        self.search.open = false;
        self.go(ui, page);
        self.target = target;
        ui.set_focus(0, false);
    }

    fn results_page(&mut self, ui: &mut Ui) {
        self.search.open = false;
        self.go(ui, Page::Search);
        ui.set_focus(0, false);
    }

    pub(super) fn search_box(&mut self, ui: &mut Ui, at: Rect) {
        let id = id_of(1, "search");
        ui.label = Default::default();
        if ui.shortcut(VK_F, true) {
            ui.set_focus(id, true);
        }
        // Coming to the empty box shows the pages visited last.
        let empty = self.search.query.trim().is_empty();
        if ui.focus == id && !self.search.focused && empty {
            (self.search.open, self.search.highlight) = (true, 0);
        }
        self.search.focused = ui.focus == id;
        let (modules, settings) = find(&self.search.query);
        let found = modules.len() + settings.len();
        let mut hits: Vec<Hit> = modules.into_iter().chain(settings).take(SHOWN).collect();
        if empty {
            let place = tr("Recent page", "Página reciente");
            hits = self.recent().into_iter().map(|page| {
                let (title, icon) = Self::page_entry(page);
                Hit { page, target: None, title, place, desc: "", icon }
            }).collect();
        }
        // With a last row for all of them.
        let rows = (hits.len() + usize::from(!empty)).max(1);
        let mut go = None;
        if let Some((key, _)) = ui.key_for(id) {
            match key {
                VK_DOWN => (self.search.highlight, self.search.open) = ((self.search.highlight + 1) % rows, true),
                VK_UP => self.search.highlight = (self.search.highlight + rows - 1) % rows,
                VK_ESCAPE => (self.search.query, self.search.open) = (String::new(), false),
                VK_RETURN if !empty => go = Some(if self.search.open && found > 0 { self.search.highlight } else { hits.len() }),
                VK_RETURN if self.search.open && !hits.is_empty() => go = Some(self.search.highlight),
                _ => {}
            }
            if matches!(key, VK_DOWN | VK_UP | VK_RETURN) {
                ui.take_key();
            }
            if key == VK_ESCAPE {
                ui.take_key();
                ui.reset_text(id);
            }
        }
        let placeholder = res("Shell_SearchBox.PlaceholderText");
        match ui.text_box(id, at, &self.search.query, BoxOpts { placeholder, right: 28., ..Default::default() }) {
            Typed::Changed(s) if s != self.search.query => (self.search.query, self.search.open, self.search.highlight) = (s, true, 0),
            _ => {}
        }
        ui.icon('\u{E721}', 14., at.right() - 18., at.cy(), ui.th.ink2);

        let inside = ui.focus == id || (0..rows).any(|n| ui.focus == id_of(id, n));
        if self.search.open && inside && (!empty || !hits.is_empty()) {
            let height = if empty { hits.len() as f32 * 48. } else if found == 0 { 44. } else { hits.len() as f32 * 48. + 40. };
            let list = rect(at.x, at.bottom() + 4., at.w, height + 8.);
            ui.overlay(|ui| {
                ui.label = Default::default();
                ui.node(id_of(id, "face"), list, Role::Handle, "", true, 0);
                ui.fill(list, 8., ui.th.flyout);
                ui.stroke(list, 8., ui.th.flyout_line, 1.);
                if found == 0 && !empty {
                    let text = format!("{} '{}'", res("Shell_Search_NoResults"), self.search.query);
                    ui.say(&text, BODY, list.x + 16., list.cy(), list.w - 32., ui.th.ink2);
                    return;
                }
                let mut y = list.y + 4.;
                for n in 0..rows {
                    let hit = hits.get(n);
                    let r = rect(list.x + 4., y, list.w - 8., if hit.is_some() { 48. } else { 40. });
                    let row = id_of(id, n);
                    let name = hit.map_or(res("Shell_Search_ShowAll.Text"), |h| h.title);
                    let st = ui.node(row, r, Role::ListItem(self.search.highlight == n), name, true, 0);
                    if st.hover || self.search.highlight == n {
                        ui.fill(r, 4., ui.th.hover);
                    }
                    match hit {
                        Some(h) => {
                            assets::icon(ui, h.icon, 16., r.x + 20., r.cy());
                            ui.say(h.title, BODY, r.x + 40., r.y + 16., r.w - 52., ui.th.ink);
                            ui.say(h.place, CAPTION, r.x + 40., r.y + 34., r.w - 52., ui.th.ink2);
                        }
                        None => _ = ui.say(name, BODY, r.x + 12., r.cy(), r.w - 24., ui.th.accent),
                    }
                    ui.ring(st, r, 4.);
                    if ui.clicked(row) {
                        go = Some(n);
                    }
                    y += r.h;
                }
            });
        }
        if let Some(n) = go {
            match hits.get(n) {
                Some(h) => self.choose(ui, h.page, h.target),
                None => self.results_page(ui),
            }
        }
    }

    pub(super) fn results(&mut self, ui: &mut Ui, c: &mut Col) {
        let (modules, settings) = find(&self.search.query);
        if modules.is_empty() && settings.is_empty() {
            let r = rect(c.x, c.y + 40., c.w, 200.);
            ui.icon('\u{E71C}', 48., r.cx(), r.y + 24., ui.th.ink2);
            ui.centered(res("SearchResults_NoResultsHeader.Text"), HEADING, rect(r.x, r.y + 64., r.w, 22.), ui.th.ink);
            ui.centered(res("SearchResults_NoResultsDescription.Text"), BODY, rect(r.x, r.y + 90., r.w, 22.), ui.th.ink2);
            c.y = r.bottom();
            return;
        }
        let mut go = None;
        if !modules.is_empty() {
            cards::group(ui, c, res("SearchResults_ModulesTitle.Header"));
            for (n, h) in modules.iter().enumerate() {
                let card = Card { art: Art::Icon(h.icon), desc: h.desc, ..Card::new(h.title) };
                if cards::link_card(ui, ui.id(("module", n)), c, &card) {
                    go = Some((h.page, h.target));
                }
            }
        }
        let mut place = "";
        for (n, h) in settings.iter().enumerate() {
            if h.place != place {
                place = h.place;
                cards::group(ui, c, place);
            }
            let card = Card { desc: h.desc, ..Card::new(h.title) };
            if cards::link_card(ui, ui.id(("setting", n)), c, &card) {
                go = Some((h.page, h.target));
            }
        }
        if let Some((page, target)) = go {
            self.choose(ui, page, target);
        }
    }
}
