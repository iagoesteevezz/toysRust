//! Language, starting with Windows and running as administrator.
use super::{*, super::catalog::{self, GROUPS, Item, MOUSE}};

/// The page the window starts on when none is asked for; None is Home.
pub(in crate::settings_ui) fn opening(own: &Value) -> Option<&str> {
    own[if prefs::flag(own, "reopen_last_page", false) { "last_page" } else { "open_page" }].as_str()
}

/// Every page that can be chosen to start on: (its word, its name), in the order of the navigation.
fn pages() -> Vec<(&'static str, &'static str)> {
    let utilities = GROUPS.iter().flat_map(|g| g.2).filter_map(|item| match item {
        Item::Mouse => Some((MOUSE[0].0, res("MouseUtils.ModuleTitle"))),
        Item::Module(key) => ALL.iter().position(|m| m.key == *key).map(|i| (*key, catalog::name(i))),
    });
    Part::ALL.into_iter().map(|p| (p.word(), p.title())).chain(utilities).collect()
}

/// What is chosen, in words.
pub(super) fn opening_name(own: &Value) -> &'static str {
    if prefs::flag(own, "reopen_last_page", false) {
        return tr("The last page I visited", "La última página que visité");
    }
    opening(own).and_then(|w| pages().into_iter().find(|p| p.0 == w)).map_or(res("DashboardTitle.Text"), |p| p.1)
}

#[derive(Default)]
pub struct State {
    /// The expander, closed by the user or opened.
    admin: Option<bool>,
}

impl Settings {
    pub(super) fn start_page(&mut self, ui: &mut Ui, c: &mut Col) {
        self.language(ui, c);
        cards::group(ui, c, res("StartupAndPermissions.Header"));
        if let Some((on, set)) = self.startup {
            let desc = tr("Only for your user. PowerToys and ToysRust cannot run together, so turn off its automatic start.", "Solo para tu usuario. PowerToys y ToysRust no pueden funcionar a la vez, así que desactiva su inicio automático.");
            let what = Card { art: Art::Glyph('\u{E7E8}'), desc, ..Card::new(res("GeneralPage_RunAtStartUp.Header")) };
            if cards::switch_card(ui, id_of(2, "startup"), c, what, on, crate::gpo::run_at_startup().is_some()) {
                let r = set(!on);
                self.startup = Some((if r.is_ok() { !on } else { on }, set));
                self.data.done(r);
            }
        }
        let desc = tr("To turn off PowerToys there, or anything else that starts with Windows.", "Para desactivar ahí PowerToys o cualquier otra cosa que se inicie con Windows.");
        let what = Card { art: Art::Glyph('\u{E71D}'), desc, ..Card::new(tr("Windows startup apps", "Aplicaciones de inicio de Windows")) };
        if cards::link_card(ui, id_of(2, "startup_apps"), c, &what) {
            cards::open_url("ms-settings:startupapps");
        }
        self.administrator(ui, c);
        cards::group(ui, c, tr("This window", "Esta ventana"));
        self.first_page(ui, c);
    }

    fn first_page(&mut self, ui: &mut Ui, c: &mut Col) {
        let pages = pages();
        let mut names = vec![res("DashboardTitle.Text"), tr("The last page I visited", "La última página que visité")];
        names.extend(pages.iter().map(|p| p.1));
        let own = &self.data.own;
        let chosen = if prefs::flag(own, "reopen_last_page", false) { 1 } else { opening(own).and_then(|w| pages.iter().position(|p| p.0 == w)).map_or(0, |i| i + 2) };
        let desc = tr("The page it starts on.", "La página por la que empieza.");
        let control = ui.dropdown_width(&names).max(240.);
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E81C}'), desc, control, ..Card::new(tr("When this window opens", "Al abrir esta ventana")) });
        if let Some(n) = ui.dropdown(id_of(2, "open_page"), at, &names, Some(chosen), true) {
            let word = n.checked_sub(2).map_or("Home", |i| pages[i].0);
            let r = prefs::update(&self.data.store.root, |d| (d["reopen_last_page"], d["open_page"]) = (json!(n == 1), json!(word)));
            self.data.done(r);
        }
    }

    fn administrator(&mut self, ui: &mut Ui, c: &mut Col) {
        let elevated = sys::elevated();
        let title = if elevated { res("GeneralSettings_RunningAsAdminText") } else { res("GeneralSettings_RunningAsUserText") };
        let desc = tr("Needed to manage windows of programs that run as administrator.", "Necesario para manejar las ventanas de programas que se ejecutan como administrador.");
        let button = own(res("GeneralPage_RestartAsAdmin_Button.Content"));
        let control = if elevated { 0. } else { ui.button_width(button, None) };
        let open = self.host_page.start.admin.unwrap_or(true);
        let id = id_of(2, "admin");
        let (at, now) = cards::expander(ui, id, c, Card { art: Art::Glyph('\u{E7EF}'), desc, control, ..Card::new(title) }, open);
        self.host_page.start.admin = Some(now);
        // Only the real instance can be replaced.
        let possible = !self.data.private && !self.host.is_invalid();
        if !elevated && ui.button(id_of(2, "elevate"), at, button, None, Button::Standard, possible) {
            ui.close |= sys::run_as_administrator(&["--replace".into(), (self.host.0 as usize).to_string()]);
        }
        if !now {
            return;
        }
        let title = res("GeneralSettings_AlwaysRunAsAdminText.Header");
        let desc = tr("Windows asks for permission each time ToysRust starts.", "Windows pide permiso cada vez que se inicia ToysRust.");
        let y = c.y;
        let at = cards::card(ui, c, &Card { desc, control: 20., ..Card::new(title) });
        let on = self.data.general["run_elevated"].as_bool().unwrap_or(false);
        if ui.checkbox(id_of(2, "run_elevated"), at.x, (y + c.y) / 2., on, true) {
            let saved = Store::update(&self.data.store.general_path(), |g| g["run_elevated"] = json!(!on));
            self.data.done(saved);
        }
        let y = c.y;
        cards::card(ui, c, &Card::new(""));
        let link = res("GeneralPage_ToggleSwitch_AlwaysRunElevated_Link.Content");
        cards::web_link(ui, c.x + 58., (y + c.y) / 2., link, super::catalog::docs!("running-as-administrator"));
        cards::close(c);
    }

    /// The language of every window, shared with PowerToys through its `language.json`.
    fn language(&mut self, ui: &mut Ui, c: &mut Col) {
        let desc = tr("Of all the windows of ToysRust. PowerToys uses the same choice.", "De todas las ventanas de ToysRust. PowerToys usa la misma elección.");
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{F2B7}'), desc, control: 240., ..Card::new(res("LanguageHeader.Header")) });
        self.language_box(ui, id_of(2, "language"), at);
    }

    pub(in crate::settings_ui) fn language_box(&mut self, ui: &mut Ui, id: Id, at: Rect) {
        let root = self.data.store.root.clone();
        let mut names = vec![tr("Windows language", "Idioma de Windows")];
        names.extend(LANGS.iter().map(|l| l.2));
        let chosen = match lang::saved(&root) {
            None => 1,
            Some(t) if t.is_empty() => 0,
            Some(t) => 1 + lang::of_tag(&t) as usize,
        };
        if let Some(n) = ui.dropdown(id, at, &names, Some(chosen), true) {
            let tag = if n == 0 { "" } else { LANGS[n - 1].1 };
            let saved = lang::save(&root, tag);
            if saved.is_ok() {
                lang::set(lang::of_tag(tag));
            }
            self.data.done(saved);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_starts_where_it_is_told() {
        assert_eq!(opening(&json!({"last_page": "Peek"})), None);
        assert_eq!(opening(&json!({"reopen_last_page": true, "last_page": "Peek", "open_page": "Awake"})), Some("Peek"));
        assert_eq!(opening(&json!({"reopen_last_page": false, "last_page": "Peek", "open_page": "Awake"})), Some("Awake"));
        // Each one offered is a page that opens.
        for (word, name) in pages() {
            assert!(Page::named(word).is_some() && !name.is_empty(), "{word}");
        }
    }
}
