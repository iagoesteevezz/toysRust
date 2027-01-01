//! Every shortcut of every utility, in one list, and when they are left to the program in front.
use super::*;
use crate::{cmdpal::{self, pages::PROVIDERS, settings as palette}, settings::{Hotkey, below_esc}, settings_ui::catalog::{GROUPS, modules_of}, ui::hotkey::describe};

#[derive(Default)]
pub struct State {
    query: String,
    /// The place in the dropdown; None is the one it starts with.
    show: Option<usize>,
    apps_open: bool,
    /// The list of programs as typed and not saved yet.
    pub(in crate::settings_ui) apps: Option<String>,
}

/// The places of the dropdown.
const ALL_OF_THEM: usize = 0;
const ON: usize = 1;
const CONFLICT: usize = 2;
const CHANGED: usize = 3;
const UNSET: usize = 4;

/// Where a shortcut is saved.
enum Setting {
    Field(&'static ModulePage, &'static Field),
    /// The id of a saved prompt of Advanced Paste.
    Prompt(i64),
    Palette,
    Command(String),
    Quick,
}

struct Row {
    /// Its place in `ALL`; None for Quick Access.
    owner: Option<usize>,
    setting: Setting,
    title: String,
    keys: Hotkey,
    default: Hotkey,
    /// Its utility is on.
    on: bool,
    /// The control takes input, as on the utility's own page.
    usable: bool,
    /// The keys are taken while its utility is on.
    counts: bool,
}

impl Row {
    fn name(&self) -> &'static str {
        self.owner.map_or_else(|| Part::Quick.title(), catalog::name)
    }
}

/// Every shortcut there is, by utility, in the order of the navigation.
fn rows(data: &Data) -> Vec<Row> {
    let quick = data.general["enable_quick_access"].as_bool().unwrap_or(true);
    let keys = Props(&json!({ "properties": { "keys": data.general["quick_access_shortcut"] } })).hotkey("keys", Default::default());
    let mut rows = vec![Row { owner: None, setting: Setting::Quick, title: res("GeneralPage_QuickAccessShortcut.Header").into(), keys, default: Default::default(), on: quick, usable: quick, counts: true }];
    for i in GROUPS.iter().flat_map(|g| modules_of(g.2)) {
        let on = data.enabled(i);
        if ALL[i].key == cmdpal::KEY {
            let cfg = palette::Config::load(&palette::folder(&data.store.root, data.private));
            let mut row = |setting, title: String, keys: Option<Hotkey>, default| rows.push(Row { owner: Some(i), setting, title, keys: keys.unwrap_or_default(), default, on, usable: on, counts: true });
            row(Setting::Palette, tr("Activation shortcut", "Atajo de activación").into(), cfg.hotkey, palette::DEFAULT_HOTKEY);
            let own = |command: &str| cfg.command_hotkeys.iter().find(|h| h.1 == command).map(|h| h.0);
            for p in PROVIDERS {
                row(Setting::Command(p.command.into()), tr(p.name.0, p.name.1).into(), own(p.command), Default::default());
            }
            // Those of installed extensions go by the name of their command.
            for (h, command) in cfg.command_hotkeys.iter().filter(|h| PROVIDERS.iter().all(|p| p.command != h.1)) {
                row(Setting::Command(command.clone()), command.clone(), Some(*h), Default::default());
            }
            continue;
        }
        let Some(page) = pages::of(ALL[i].key) else { continue };
        for f in page.fields {
            let (default, shown) = match f.kind {
                Kind::Keys(default) => (default, true),
                Kind::Action(shown) => (Default::default(), Props(&data.docs[i]).bool(shown, false)),
                _ => continue,
            };
            if !data.visible(i, f) {
                continue;
            }
            let keys = Props(&data.docs[i]).hotkey(f.key, default);
            rows.push(Row { owner: Some(i), setting: Setting::Field(page, f), title: t(f.title).into(), keys, default: below_esc(default, default), on, usable: on && shown && data.usable(i, f), counts: shown });
        }
        rows.extend(data.prompts(i).into_iter().map(|p| Row { owner: Some(i), setting: Setting::Prompt(p.id), title: p.name, keys: p.keys, default: Default::default(), on, usable: on && p.counts, counts: p.counts }));
    }
    rows
}

/// Who else takes `h`, seen from the row `me`: the same rule as `Data::clash`, with Command Palette's and Quick Access' own.
fn clash_of(rows: &[Row], me: usize, h: Hotkey) -> Option<String> {
    if h.key == 0 {
        return None;
    }
    let mut who: Vec<&str> = vec![];
    for (n, r) in rows.iter().enumerate() {
        if n != me && r.counts && r.keys == h && (r.on || r.owner == rows[me].owner) && !who.contains(&r.name()) {
            who.push(r.name());
        }
    }
    (!who.is_empty()).then(|| who.join(", "))
}

/// Whether every word of the query is in the texts or is one of the keys: "win shift" finds Win + Shift + anything.
fn matches(query: &str, text: &str, keys: Hotkey) -> bool {
    let text = text.to_lowercase();
    let mut caps: Vec<String> = if keys.key == 0 { vec![] } else { describe(keys).to_lowercase().split(" + ").map(str::to_string).collect() };
    // The English name works in every language.
    caps.extend((keys.shift && keys.key != 0).then(|| "shift".to_string()));
    query.to_lowercase().split([' ', '+']).filter(|w| !w.is_empty()).all(|w| {
        // A single letter is a key, not a piece of a word.
        if w.chars().count() == 1 { caps.iter().any(|c| c == w) } else { text.contains(w) || caps.iter().any(|c| c.starts_with(w)) }
    })
}

impl Settings {
    pub(super) fn keys_page(&mut self, ui: &mut Ui, c: &mut Col) {
        self.when_they_work(ui, c);
        let rows = rows(&self.data);
        let (query, show) = self.filter(ui, c);
        let conflicts: Vec<Option<String>> = (0..rows.len()).map(|n| clash_of(&rows, n, rows[n].keys).filter(|_| rows[n].counts)).collect();
        let found: Vec<usize> = (0..rows.len())
            .filter(|&n| {
                let r = &rows[n];
                let kept = match show {
                    ON => r.on,
                    CONFLICT => r.on && conflicts[n].is_some(),
                    CHANGED => r.keys != r.default,
                    UNSET => r.keys.key == 0,
                    _ => true,
                };
                kept && matches(&query, &format!("{} {}", r.name(), r.title), r.keys)
            })
            .collect();
        if found.is_empty() {
            cards::card(ui, c, &Card::new(tr("No shortcut matches.", "Ningún atajo coincide.")));
            ui.label = Default::default();
        }
        for group in found.chunk_by(|a, b| rows[*a].owner == rows[*b].owner) {
            let first = &rows[group[0]];
            let art = first.owner.map_or(Art::Glyph(Part::Quick.glyph()), |i| Art::Icon(catalog::entry(i).icon));
            let off = if first.on { "" } else { res("ToggleSwitch.OffContent") };
            c.y += 6.;
            cards::card(ui, c, &Card { art, desc: off, ..Card::new(first.name()) });
            c.inside = true;
            for &n in group {
                self.shortcut_row(ui, c, &rows, n, conflicts[n].as_deref());
            }
            cards::close(c);
        }
        ui.label = Default::default();
    }

    fn shortcut_row(&mut self, ui: &mut Ui, c: &mut Col, rows: &[Row], n: usize, conflict: Option<&str>) {
        let r = &rows[n];
        let desc = conflict.map_or_else(String::new, |who| format!("\u{26A0} {} {who}", tr("Also used by", "También lo usa")));
        let control = ui.hotkey_width(r.keys).max(150.) + 40.;
        let at = cards::card(ui, c, &Card { desc: &desc, control, enabled: r.usable, ..Card::new(&r.title) });
        let name = format!("{}: {}", r.name(), r.title);
        let prompt;
        let key = match &r.setting {
            Setting::Prompt(id) => {
                prompt = id.to_string();
                &prompt
            }
            Setting::Field(_, f) => f.key,
            Setting::Command(command) => command,
            Setting::Palette | Setting::Quick => "",
        };
        let id = id_of(4, ("keys", r.owner, key));
        ui.label = (name.clone(), String::new());
        let keys = rect(at.x, at.y, at.w - 40., at.h);
        let mut new = ui.hotkey(id, keys, r.keys, r.default, r.usable, &|h| clash_of(rows, n, h));
        if r.keys != r.default {
            let back = tr("Back to the default", "Volver al predeterminado");
            let reset = id_of(id, "back");
            ui.label = (format!("{name}: {back}"), String::new());
            if ui.button(reset, rect(at.right() - 32., at.y, 32., at.h), "", Some('\u{E7A7}'), Button::Subtle, r.usable) {
                new = Some(r.default);
            }
            ui.tip(reset, back);
        }
        ui.label = Default::default();
        if let Some(h) = new {
            self.set_keys(&r.setting, h);
        }
    }

    fn set_keys(&mut self, setting: &Setting, h: Hotkey) {
        match setting {
            Setting::Field(page, f) => self.data.save(page, f.key, model::hotkey(h)),
            Setting::Prompt(id) => self.data.change_prompt(*id, |p| p["shortcut"] = model::hotkey(h)),
            Setting::Quick => self.save_general("quick_access_shortcut", model::hotkey(h)),
            Setting::Palette => self.save_palette(|d| d["Hotkey"] = palette::hotkey_json(h)),
            Setting::Command(command) => self.save_palette(|d| palette::set_command_hotkey(d, command, h)),
        }
    }

    fn save_palette(&mut self, change: impl FnOnce(&mut Value)) {
        let saved = Store::update(&palette::path(&palette::folder(&self.data.store.root, self.data.private)), change);
        cmdpal::settings_window::poke(&self.data.store.root);
        self.data.done(saved);
    }

    /// The search box and what to show. Returns what they say.
    fn filter(&mut self, ui: &mut Ui, c: &mut Col) -> (String, usize) {
        let options = [
            tr("All the shortcuts", "Todos los atajos"),
            tr("Of the utilities that are on", "De las utilidades activadas"),
            tr("With a conflict", "Con conflicto"),
            tr("Changed by me", "Cambiados por mí"),
            tr("Not set", "Sin asignar"),
        ];
        let list = ui.dropdown_width(&options).min(c.w);
        let beside = c.w - list - 8. >= 200.;
        c.y += 16.;
        let width = if beside { c.w - list - 8. } else { c.w };
        let placeholder = tr("Search by utility, name or keys", "Busca por utilidad, nombre o teclas");
        ui.label = Default::default();
        match ui.text_box(id_of(4, "keys-search"), rect(c.x, c.y, width, ROW), &self.host_page.keys.query, BoxOpts { placeholder, icon: Some('\u{E721}'), ..Default::default() }) {
            Typed::Changed(s) | Typed::Done(s) => self.host_page.keys.query = s,
            Typed::No => {}
        }
        let at = if beside { rect(c.x + width + 8., c.y, list, ROW) } else { rect(c.x, c.y + ROW + 8., list, ROW) };
        let show = self.host_page.keys.show.unwrap_or(ON).clamp(ALL_OF_THEM, UNSET);
        ui.label = (tr("Show", "Mostrar").to_string(), String::new());
        if let Some(n) = ui.dropdown(id_of(4, "keys-show"), at, &options, Some(show), true) {
            self.host_page.keys.show = Some(n);
        }
        ui.label = Default::default();
        c.y = at.bottom() + 8.;
        (self.host_page.keys.query.clone(), self.host_page.keys.show.unwrap_or(ON))
    }

    /// Kept by the resident process, which asks only when keys have matched.
    fn when_they_work(&mut self, ui: &mut Ui, c: &mut Col) {
        cards::group(ui, c, tr("When they work", "Cuándo funcionan"));
        let desc = tr("Games, films and presentations keep their keys", "Los juegos, las películas y las presentaciones se quedan con sus teclas");
        let title = tr("Not while a full-screen program is in front", "No con un programa a pantalla completa delante");
        self.own_switches(ui, c, &[("shortcuts_off_fullscreen", false, '\u{E740}', title, desc)]);
        let desc = tr("While one of them is in front, its keys reach it. One per line, such as game.exe", "Con uno de ellos delante, las teclas le llegan a él. Uno por línea, como juego.exe");
        let title = tr("Not in these programs", "No en estos programas");
        let what = Card { art: Art::Glyph('\u{E8FD}'), desc, ..Card::new(title) };
        self.host_page.keys.apps_open = cards::expander(ui, id_of(4, "keys-apps"), c, what, self.host_page.keys.apps_open).1;
        ui.label = Default::default();
        if !self.host_page.keys.apps_open {
            return;
        }
        let saved = self.data.own["shortcuts_off_apps"].as_str().unwrap_or("");
        let value = self.host_page.keys.apps.as_deref().unwrap_or(saved).to_string();
        let r = cards::panel(ui, c, 116.);
        ui.label = (title.to_string(), String::new());
        match ui.text_box(id_of(4, "keys-apps-box"), rect(r.x + 58., r.y + 12., r.w - 74., 92.), &value, BoxOpts { placeholder: "game.exe", lines: true, ..Default::default() }) {
            Typed::Changed(s) => self.host_page.keys.apps = Some(s),
            Typed::Done(s) => {
                self.host_page.keys.apps = Some(s);
                self.flush_apps();
            }
            Typed::No => {}
        }
        ui.label = Default::default();
        cards::close(c);
    }

    /// Saved when the box is left, so half-typed names never take effect.
    pub(in crate::settings_ui) fn flush_apps(&mut self) {
        if let Some(text) = self.host_page.keys.apps.take() {
            self.data.save_own("shortcuts_off_apps", json!(text.replace("\r\n", "\n").replace('\r', "\n")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::tests::{click, flip, start, temp};
    use std::fs;

    fn hotkey(win: bool, shift: bool, key: u8) -> Hotkey {
        Hotkey { win, ctrl: false, shift, alt: false, key }
    }

    #[test]
    fn the_filter_finds_by_name_and_by_keys() {
        let keys = hotkey(true, true, b'T');
        for q in ["", "crop", "win shift", "Win+Shift+T", "shi t", "crop win"] {
            assert!(matches(q, "Crop And Lock Thumbnail", keys), "{q}");
        }
        for q in ["ctrl", "win x", "o", "peek"] {
            assert!(!matches(q, "Crop And Lock Thumbnail", keys), "{q}");
        }
        assert!(!matches("win", "Peek", Hotkey::default()));
    }

    #[test]
    fn a_full_screen_program_or_a_listed_one_keeps_its_keys() {
        use crate::logic::shortcuts_off as off;
        let apps = vec!["GAME.EXE".to_string()];
        let at = |path: &'static str| move || path.to_string();
        assert!(!off(false, &[], || panic!("not asked"), || panic!("not asked")));
        assert!(off(true, &[], || true, || panic!("not asked")));
        assert!(!off(true, &[], || false, || panic!("not asked")));
        assert!(off(false, &apps, || panic!("not asked"), at(r"C:\X\GAME.EXE")));
        assert!(!off(false, &apps, || panic!("not asked"), at(r"C:\GAME.EXE\OTHER.EXE")));
    }

    /// A shortcut inside a pair of numbers would be missed by the list, and by `Data::clash`.
    #[test]
    fn no_pair_holds_a_shortcut() {
        for f in ALL.iter().filter_map(|m| pages::of(m.key)).flat_map(|p| p.fields) {
            if let Kind::Pair(two) = f.kind {
                assert!(two.iter().all(|f| !matches!(f.kind, Kind::Keys(_) | Kind::Action(_))), "{}", f.key);
            }
        }
    }

    #[test]
    fn the_list_marks_conflicts_and_goes_back_to_defaults() {
        let root = temp("keys");
        Store::write(&root.join("settings.json"), &json!({"enabled": {"ColorPicker": true, "TextExtractor": true}})).unwrap();
        let taken = json!({"win": true, "shift": true, "code": b'C'});
        Store::write(&root.join("TextExtractor").join("settings.json"), &json!({"properties": {"ActivationShortcut": taken}})).unwrap();
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        view.page = Page::General(Part::Keys);
        let mut ui = start(&mut view, (1000., 8000.));
        let extractor = ALL.iter().position(|m| m.key == "TextExtractor").unwrap();
        let back = format!("{}: {}: {}", catalog::name(extractor), res("Activation_Shortcut.Header"), tr("Back to the default", "Volver al predeterminado"));
        let all = rows(&view.data);
        let n = all.iter().position(|r| r.owner == Some(extractor)).unwrap();
        assert_eq!(clash_of(&all, n, all[n].keys).as_deref(), Some("Color Picker"));
        assert!(all.iter().any(|r| r.owner.is_none()), "Quick Access");
        click(&mut ui, &mut view, &back);
        let all = rows(&view.data);
        assert_eq!((all[n].keys, clash_of(&all, n, all[n].keys)), (all[n].default, None));
        assert!(!ui.nodes.iter().any(|node| node.name == back));
        // Command Palette's commands are saved in its own file.
        view.set_keys(&Setting::Command("com.microsoft.cmdpal.calculator".into()), hotkey(true, false, b'K'));
        assert!(rows(&view.data).iter().any(|r| r.title == tr("Calculator", "Calculadora") && r.keys == hotkey(true, false, b'K')));
        // Nothing matches.
        view.host_page.keys.query = "qqqq".into();
        ui.pass(&mut view);
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
        flip(&mut ui, &mut view, tr("Not while a full-screen program is in front", "No con un programa a pantalla completa delante"));
        view.host_page.keys.apps = Some("game.exe".into());
        view.flush_apps();
        assert_eq!(view.data.own["shortcuts_off_fullscreen"], true);
        assert_eq!(view.data.own["shortcuts_off_apps"], "game.exe");
        fs::remove_dir_all(root).unwrap();
    }
}
