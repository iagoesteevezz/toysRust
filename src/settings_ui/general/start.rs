//! Language, starting with Windows and running as administrator.
use super::*;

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
        self.administrator(ui, c);
        cards::group(ui, c, tr("This window", "Esta ventana"));
        self.own_switches(ui, c, &[
            ("reopen_last_page", false, '\u{E81C}', tr("Open on the last page", "Abrir por la última página"), tr("This window starts where you left it instead of on Home.", "Esta ventana empieza donde la dejaste y no en Inicio.")),
        ]);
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
