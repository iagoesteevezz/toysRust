//! PowerToys Run's list of plugins, under the options of its page (`PowerLauncherPage.xaml`).
use super::{cards::{Art, Card, Col}, *};
use crate::{run::{self, Config, KEY, Opt, OptKind, PLUGINS, PluginCfg, Spec, community::{self, Outside}, complete, default_option, text, window::picture}, ui::widgets::{Kind as Button, Tone}};
use std::{collections::{HashMap, HashSet}, sync::mpsc::Receiver};

const WIDE: f32 = 240.;
/// In `opened`, the plugins are kept apart from the fields of the pages.
const PLUGIN: usize = usize::MAX;

/// What the page keeps about the plugins that others make.
#[derive(Default)]
pub(super) struct State {
    /// The ones with their options in view.
    pub open: HashSet<String>,
    icons: HashMap<(run::Icon, bool), Option<Image>>,
    /// The .zip being chosen, and then what became of it.
    file: Option<Receiver<PathBuf>>,
    adding: Option<Receiver<std::result::Result<Vec<String>, String>>>,
    status: Option<(Tone, String)>,
}

/// One of ours, or one that others make.
#[derive(Clone, Copy)]
enum Which<'a> {
    Ours(&'static Spec),
    Other(&'a Outside),
}

/// The box of a text of several lines, under its card.
fn lines(ui: &mut Ui, c: &mut Col, label: &str, value: &str, enabled: bool) -> Option<(&'static str, Value)> {
    let r = cards::panel(ui, c, 116.);
    ui.label = (label.to_string(), String::new());
    let at = rect(r.x + 58., r.y + 12., r.w - 58. - 16., 92.);
    match ui.text_box(ui.id("option"), at, value, BoxOpts { lines: true, enabled, ..Default::default() }) {
        // PowerToys separates the lines with a carriage return.
        Typed::Changed(typed) | Typed::Done(typed) if typed != value => Some(("TextValue", json!(typed.replace("\r\n", "\n").replace('\n', "\r")))),
        _ => None,
    }
}

/// An option of a plugin that others make, as it describes it (`PluginAdditionalOption.cs`).
fn described(ui: &mut Ui, c: &mut Col, o: &Value, mut enabled: bool) -> Option<(&'static str, Value)> {
    let word = |k: &str| o[k].as_str().unwrap_or_default();
    let (mut label, mut desc) = (word("DisplayLabel"), word("DisplayDescription"));
    let kind = o["PluginOptionType"].as_i64().unwrap_or(0);
    let mut out = None;
    if kind == 0 || kind > 10 {
        let on = o["Value"] == true;
        out = cards::check(ui, ui.id("check"), c, label, desc, on, enabled).then(|| ("Value", json!(!on)));
        // The second setting counts only with the first.
        (label, desc, enabled) = (word("SecondDisplayLabel"), word("SecondDisplayDescription"), enabled && on);
    }
    let kind = kind % 10;
    if kind == 0 {
        return out;
    }
    let id = ui.id("option");
    let names: Vec<&str> = o["ComboBoxItems"].as_array().into_iter().flatten().map(|x| x["Key"].as_str().unwrap_or_default()).collect();
    let control = match kind {
        1 => ui.dropdown_width(&names).max(WIDE),
        4 => 0.,
        _ => WIDE,
    };
    let at = cards::card(ui, c, &Card { desc, control, enabled, ..Card::new(label) });
    let changed = match kind {
        1 => {
            let value = |i: usize| o["ComboBoxItems"][i]["Value"].as_str().and_then(|v| v.parse::<i64>().ok());
            let chosen = (0..names.len()).find(|i| value(*i) == o["ComboBoxValue"].as_i64());
            ui.dropdown(id, at, &names, chosen, enabled).and_then(value).map(|v| ("ComboBoxValue", json!(v)))
        }
        2 => match ui.text_box(id, at, word("TextValue"), BoxOpts { placeholder: word("PlaceholderText"), enabled, ..Default::default() }) {
            Typed::Changed(typed) | Typed::Done(typed) if typed != word("TextValue") => Some(("TextValue", json!(typed))),
            _ => None,
        },
        3 => {
            let number = |k: &str, or: f64| o[k].as_f64().unwrap_or(or);
            let span = Span { min: number("NumberBoxMin", f64::MIN), max: number("NumberBoxMax", f64::MAX), step: number("NumberBoxSmallChange", 1.) };
            ui.number(id, at, number("NumberValue", 0.), span, enabled).map(|v| ("NumberValue", json!(v)))
        }
        _ => lines(ui, c, label, &word("TextValue").replace('\r', "\n"), enabled),
    };
    out.or(changed)
}

/// Draws one option of a plugin; returns the field and value the user gave it.
pub(crate) fn option(ui: &mut Ui, c: &mut Col, spec: &Spec, p: &PluginCfg, o: &Opt, enabled: bool) -> Option<(&'static str, Value)> {
    let label = text(o.label);
    match o.kind {
        OptKind::Switch(_) => {
            let on = p.flag(spec, o.key);
            cards::check(ui, ui.id("option"), c, label, text(o.desc), on, enabled).then(|| ("Value", json!(!on)))
        }
        OptKind::Lines => {
            cards::card(ui, c, &Card { desc: text(o.desc), enabled, ..Card::new(label) });
            lines(ui, c, label, &p.lines(o.key).join("\n"), enabled)
        }
        OptKind::Choice(_, items) => {
            let names: Vec<&str> = items.iter().map(|x| text(x.1)).collect();
            let value = p.choice(spec, o.key);
            let control = ui.dropdown_width(&names).max(WIDE);
            let at = cards::card(ui, c, &Card { desc: text(o.desc), control, enabled, ..Card::new(label) });
            ui.dropdown(ui.id("option"), at, &names, items.iter().position(|x| x.0 == value), enabled).map(|k| ("ComboBoxValue", json!(items[k].0)))
        }
    }
}

/// The choice of the console, the same for PowerToys Run and Command Palette. Returns the word of a new one.
pub(crate) fn console_card(ui: &mut Ui, c: &mut Col, art: Art, own: &Value, enabled: bool) -> Option<&'static str> {
    let names = run::CONSOLES.map(|x| text(x.1));
    let control = ui.dropdown_width(&names).max(WIDE);
    let desc = tr("For PowerToys Run and Command Palette. If it is not installed, Command Prompt opens.", "Para PowerToys Run y la Paleta de comandos. Si no está instalada, se abre el Símbolo del sistema.");
    let at = cards::card(ui, c, &Card { art, desc, control, enabled, ..Card::new(tr("Console for \"Open in console\"", "Consola para \"Abrir en la consola\"")) });
    ui.dropdown(id_of(4, run::CONSOLE), at, &names, Some(run::console_of(own)), enabled).map(|k| run::CONSOLES[k].0)
}

impl Settings {
    pub(super) fn run_plugins(&mut self, ui: &mut Ui, c: &mut Col, i: usize) {
        let enabled = self.data.enabled(i);
        let cfg = Config::with(&self.data.docs[i], self.data.others.clone());
        cards::group(ui, c, res("PowerLauncher_Plugins.Header"));
        if let Some(word) = console_card(ui, c, Art::Glyph('\u{E756}'), &self.data.own, enabled) {
            self.data.save_own(run::CONSOLE, json!(word));
        }
        ui.label = Default::default();
        c.y += ui.info(c.x, c.y, c.w, Tone::Info, catalog::own(res("Run_ConflictingKeywordInfo.Title"))) + 2.;
        let r = cards::panel(ui, c, 36.);
        cards::web_link(ui, r.x + 48., r.cy(), res("Run_ConflictingKeywordInfo_Link.Content"), super::catalog::docs!("direct-activation-commands"));
        let what = Card { art: Art::Glyph('\u{EA86}'), desc: catalog::own(res("Run_PluginUseDescription.Text")), enabled, ..Card::new(res("Run_PluginUse.Header")) };
        cards::card(ui, c, &what);
        let r = cards::panel(ui, c, 36.);
        cards::web_link(ui, r.x + 58., r.cy(), res("Run_PluginUseFindMorePlugins.Content"), super::catalog::docs!("plugins"));
        if cfg.plugins.iter().all(|p| !p.on) {
            ui.label = Default::default();
            let text = format!("{}. {}", catalog::own(res("Run_AllPluginsDisabled.Title")), res("Run_AllPluginsDisabled.Message"));
            c.y += ui.info(c.x, c.y, c.w, Tone::Warn, &text) + 2.;
        }
        if community::supported() {
            self.add_plugins(ui, c, enabled);
        }
        // Those that others make first, under what adds them.
        for k in (PLUGINS.len()..cfg.plugins.len()).chain(0..PLUGINS.len()) {
            let p = &cfg.plugins[k];
            let which = cfg.other(k).map_or_else(|| Which::Ours(&PLUGINS[k]), Which::Other);
            let (id, about) = match which {
                Which::Ours(spec) => (spec.guid, text(spec.about).to_string()),
                Which::Other(o) => (o.id.as_str(), o.about()),
            };
            ui.scope(("run-plugin", id), |ui| {
                let open = match which {
                    Which::Ours(spec) => self.opened.get(&(PLUGIN, spec.guid)).copied().unwrap_or(false),
                    Which::Other(_) => self.run.open.contains(id),
                };
                let control = cards::switch_width(ui);
                // The empty glyph leaves the place for the plugin's picture.
                let what = Card { art: Art::Glyph(' '), desc: &about, control, enabled, ..Card::new(cfg.name(k)) };
                let (at, now) = cards::expander(ui, ui.id("expander"), c, what, open);
                let dark = ui.th.dark;
                let image = match which {
                    Which::Ours(spec) => {
                        self.opened.insert((PLUGIN, spec.guid), now);
                        picture(spec.icon, dark)
                    }
                    Which::Other(o) => {
                        if now != open {
                            self.run.open = std::iter::once(id.to_string()).filter(|_| now).chain(self.run.open.drain().filter(|x| x != id)).collect();
                        }
                        run::window::image(&mut self.run.icons, None, &o.icon(dark), dark, 20, false)
                    }
                };
                if let Some(image) = image {
                    ui.image(rect(c.x + 18., at.cy() - 10., 20., 20.), &image);
                }
                ui.label = (cfg.name(k).to_string(), String::new());
                if cards::switch(ui, ui.id("on"), at, p.on, enabled) {
                    self.plugin(which, |e| e["Disabled"] = json!(p.on));
                }
                if !now {
                    return;
                }
                let enabled = enabled && p.on;
                let at = cards::card(ui, c, &Card { control: WIDE, enabled, ..Card::new(res("PowerLauncher_ActionKeyword.Header")) });
                if let Typed::Changed(word) | Typed::Done(word) = ui.text_box(ui.id("keyword"), at, &p.keyword, BoxOpts { mono: true, enabled, ..Default::default() })
                    && word != p.keyword
                {
                    self.plugin(which, |e| e["ActionKeyword"] = json!(word.trim()));
                }
                if p.keyword.trim().is_empty() && !p.global {
                    ui.label = Default::default();
                    c.y += ui.info(c.x, c.y, c.w, Tone::Warn, res("Run_NotAccessibleWarning.Title")) - 1.;
                }
                if cards::check(ui, ui.id("global"), c, res("PowerLauncher_IncludeInGlobalResultTitle.Text"), res("PowerLauncher_IncludeInGlobalResultDescription.Text"), p.global, enabled) {
                    self.plugin(which, |e| e["IsGlobal"] = json!(!p.global));
                }
                let weighs = enabled && p.global;
                let what = Card { desc: res("PowerLauncher_PluginWeightBoost.Description"), control: WIDE, enabled: weighs, ..Card::new(res("PowerLauncher_PluginWeightBoost.Header")) };
                let at = cards::card(ui, c, &what);
                if let Some(v) = ui.number(ui.id("boost"), at, p.boost as f64, Span { min: -20000., max: 20000., step: 10. }, weighs) {
                    self.plugin(which, |e| e["WeightBoost"] = json!(v.round() as i64));
                }
                match which {
                    Which::Ours(spec) => {
                        for o in spec.options {
                            ui.scope(o.key, |ui| {
                                if let Some((field, v)) = option(ui, c, spec, p, o, enabled) {
                                    self.plugin_option(which, o.key, field, v);
                                }
                            });
                        }
                    }
                    Which::Other(o) => {
                        for o in p.options() {
                            let Some(key) = o["Key"].as_str() else { continue };
                            ui.scope(key, |ui| {
                                if let Some((field, v)) = described(ui, c, o, enabled) {
                                    self.plugin_option(which, key, field, v);
                                }
                            });
                        }
                        if o.website.starts_with("https://") || o.website.starts_with("http://") {
                            ui.label = Default::default();
                            let r = cards::panel(ui, c, 36.);
                            cards::web_link(ui, r.x + 58., r.cy(), res("PowerLauncher_PluginWebsite.Text"), &o.website);
                        }
                    }
                }
                cards::close(c);
            });
        }
        ui.label = Default::default();
    }

    /// Where the plugins that others make are put, or taken from a .zip.
    fn add_plugins(&mut self, ui: &mut Ui, c: &mut Col, enabled: bool) {
        if let Some(path) = self.run.file.as_ref().map(Receiver::try_recv) {
            match path {
                Ok(path) => {
                    let (send, receive) = std::sync::mpsc::channel();
                    let (root, private) = (self.data.store.root.clone(), self.data.private);
                    std::thread::spawn(move || {
                        // The files of a plugin that is running cannot be replaced.
                        run::window::close(private);
                        let _ = send.send(community::add(&root, &path));
                    });
                    (self.run.file, self.run.adding) = (None, Some(receive));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.run.file = None,
                Err(_) => {}
            }
        }
        if let Some(Ok(done)) = self.run.adding.as_ref().map(Receiver::try_recv) {
            self.run.adding = None;
            self.run.status = Some(match done {
                Ok(names) => (Tone::Good, format!("{} {}", tr("Added:", "Añadido:"), names.join(", "))),
                Err(e) => (Tone::Bad, e),
            });
            self.run.icons.clear();
            self.data.reload();
        }
        let busy = self.run.file.is_some() || self.run.adding.is_some();
        if busy {
            ui.wake_at(ui.now + 200.);
        }
        let (add, open) = (tr("Add from a .zip…", "Añadir desde un .zip…"), tr("Open folder", "Abrir carpeta"));
        let (w1, w2) = (ui.button_width(add, None), ui.button_width(open, None));
        let desc = tr(
            "The plugins the community makes for PowerToys Run work here too. The first one downloads .NET from Microsoft, once, if this PC does not have it.",
            "Los complementos que la comunidad hace para PowerToys Run también funcionan aquí. El primero descarga .NET de Microsoft, una sola vez, si este PC no lo tiene.",
        );
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{EA86}'), desc, control: w1 + 8. + w2, enabled, ..Card::new(tr("Community plugins", "Complementos de la comunidad")) });
        if ui.button(ui.id("add"), rect(at.x, at.y, w1, at.h), add, None, Button::Standard, enabled && !busy) {
            self.run.file = Some(general::pick_file(sys::host().0 as isize, false, tr("Plugins", "Complementos"), "zip"));
            ui.wake_at(ui.now + 200.);
        }
        if ui.button(ui.id("folder"), rect(at.x + w1 + 8., at.y, w2, at.h), open, None, Button::Standard, enabled) {
            // So that what is there can be deleted or replaced.
            run::window::close(self.data.private);
            let dir = community::folder(&self.data.store.root);
            log_err("create the folder", std::fs::create_dir_all(&dir));
            cards::open_url(&dir.to_string_lossy());
        }
        if let Some((tone, text)) = &self.run.status {
            ui.label = Default::default();
            c.y += ui.info(c.x, c.y + 2., c.w, *tone, text) + 4.;
        }
    }

    /// Changes a plugin's entry in the file, adding what PowerToys would have written.
    fn plugin(&mut self, which: Which, change: impl FnOnce(&mut Value)) {
        let path = self.data.store.module_path(KEY);
        let r = Store::update(&path, |doc| {
            let spec = match which {
                Which::Ours(spec) => spec,
                Which::Other(o) => return community::change(doc, o, change),
            };
            complete(doc);
            if let Some(e) = doc["plugins"].as_array_mut().and_then(|a| a.iter_mut().find(|e| e["Id"].as_str().is_some_and(|id| id.eq_ignore_ascii_case(spec.guid)))) {
                change(e);
            }
        });
        self.data.done(r);
    }

    fn plugin_option(&mut self, which: Which, key: &str, field: &str, v: Value) {
        self.plugin(which, |e| {
            if !e["AdditionalOptions"].is_array() {
                e["AdditionalOptions"] = json!([]);
            }
            let Some(all) = e["AdditionalOptions"].as_array_mut() else { return };
            if let Which::Ours(spec) = which
                && !all.iter().any(|o| o["Key"] == key)
            {
                all.extend(spec.options.iter().filter(|o| o.key == key).map(default_option));
            }
            if let Some(o) = all.iter_mut().find(|o| o["Key"] == key) {
                o[field] = v;
            }
        });
    }
}
