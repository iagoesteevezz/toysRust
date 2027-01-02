//! Command Palette's own settings window: General and Extensions.
use super::{ext, options, pages::PROVIDERS, settings::{self, Config}, *};
use crate::{
    app::{log_err, tr},
    lang::res,
    run::{PLUGINS, text},
    settings::{Hotkey, Store},
    settings_ui::{cards::{self, Art, Card, Col}, run_plugins},
    ui::{gfx::*, theme::{Mode, Theme}, widgets::*, window, *},
};
use serde_json::{Value, json};
use std::path::PathBuf;
use windows::{Win32::{UI::WindowsAndMessaging::*}, core::*};

const SIZE: (f32, f32) = (680., 640.);

/// The resident process reads Command Palette's file again when the module's one is touched.
pub fn poke(root: &std::path::Path) {
    let path = Store { root: root.to_path_buf() }.module_path(KEY);
    log_err("tell the resident process", Store::update(&path, |d| d["toysrust_hotkeys"] = json!(d["toysrust_hotkeys"].as_u64().unwrap_or(0).wrapping_add(1))));
}

pub struct SettingsView {
    /// Where PowerToys keeps its settings.
    root: PathBuf,
    /// Where Command Palette keeps its own.
    dir: PathBuf,
    doc: Value,
    cfg: Config,
    /// The options of the extensions, as Run's settings.
    options: crate::run::Config,
    pub extensions: bool,
    opened: Option<&'static str>,
    /// The third-party extensions installed.
    third: Vec<ext::Installed>,
}

impl SettingsView {
    pub fn new(root: PathBuf, private: bool) -> Self {
        let dir = settings::folder(&root, private);
        let mut me = Self { root, dir, doc: Value::Null, cfg: Config::default(), options: crate::run::Config::read(&Value::Null), extensions: false, opened: None, third: vec![] };
        me.read();
        if !private {
            me.third = ext::installed().unwrap_or_default();
            me.third.retain(|e| !e.id.starts_with(ext::POWERTOYS));
        }
        me
    }

    fn read(&mut self) {
        self.doc = Store::read(&settings::path(&self.dir)).unwrap_or_default();
        self.cfg = Config::read(&self.doc);
        self.options = crate::run::Config::read(&options::load(&self.dir));
    }

    fn change(&mut self, f: impl FnOnce(&mut Value)) {
        log_err("save the settings", Store::update(&settings::path(&self.dir), f));
        self.read();
    }

    /// The resident process registers the shortcuts: a touch of the module's file makes it read
    /// them again.
    fn poke(&self) {
        poke(&self.root);
    }

    fn flag(&mut self, ui: &mut Ui, c: &mut Col, key: &'static str, title: &str, on: bool) {
        if cards::switch_card(ui, id_of(1, key), c, Card::new(title), on, false) {
            self.change(|d| d[key] = json!(!on));
        }
    }

    /// An option of the dock, which starts again with it.
    fn dock_flag(&mut self, ui: &mut Ui, c: &mut Col, key: &'static str, title: &str, on: bool) {
        if cards::switch_card(ui, id_of(1, ("dock", key)), c, Card::new(title), on, false) {
            self.change(|d| d["DockSettings"][key] = json!(!on));
            self.poke();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn dock_choice(&mut self, ui: &mut Ui, c: &mut Col, key: &'static str, title: &str, names: &'static [&str], options: &[&str], chosen: i64) {
        let at = cards::card(ui, c, &Card { control: 240., ..Card::new(title) });
        if let Some(i) = ui.dropdown(id_of(1, ("dock", key)), at, options, Some(chosen.max(0) as usize), true) {
            self.change(|d| d["DockSettings"][key] = json!(names[i]));
            self.poke();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn choice(&mut self, ui: &mut Ui, c: &mut Col, key: &'static str, title: &str, names: &'static [&str], options: &[&str], chosen: i64) {
        let at = cards::card(ui, c, &Card { control: 240., ..Card::new(title) });
        if let Some(i) = ui.dropdown(id_of(1, key), at, options, Some(chosen.max(0) as usize), true) {
            self.change(|d| d[key] = json!(names[i]));
        }
    }

    fn keys(&mut self, ui: &mut Ui, at: Rect, id: Id, value: Option<Hotkey>, default: Hotkey) -> Option<Hotkey> {
        ui.hotkey(id, at, value.unwrap_or_default(), default, true, &|_| None)
    }

    fn general(&mut self, ui: &mut Ui, c: &mut Col) {
        let at = cards::card(ui, c, &Card { control: 240., art: Art::Glyph('\u{E765}'), ..Card::new(tr("Activation shortcut", "Atajo de activación")) });
        if let Some(h) = self.keys(ui, at, id_of(1, "Hotkey"), self.cfg.hotkey, settings::DEFAULT_HOTKEY) {
            self.change(|d| d["Hotkey"] = settings::hotkey_json(h));
            self.poke();
        }
        let cfg = self.cfg.clone();
        cards::group(ui, c, tr("Behavior", "Comportamiento"));
        self.flag(ui, c, "HighlightSearchOnActivate", tr("Highlight the search box on activation", "Seleccionar la búsqueda al activar"), cfg.highlight_search);
        self.flag(ui, c, "KeepPreviousQuery", tr("Keep the previous query", "Conservar la consulta anterior"), cfg.keep_query);
        let was = cfg.ignore_full_screen;
        self.flag(ui, c, "IgnoreShortcutWhenFullscreen", tr("Ignore the shortcut in full-screen apps", "Ignorar el atajo en aplicaciones a pantalla completa"), was);
        if was != self.cfg.ignore_full_screen {
            self.poke();
        }
        self.flag(ui, c, "SingleClickActivates", tr("Open with a single click", "Abrir con un solo clic"), cfg.single_click);
        self.flag(ui, c, "BackspaceGoesBack", tr("Backspace goes back", "Retroceso vuelve atrás"), cfg.backspace_goes_back);
        self.flag(ui, c, "ShowAppDetails", tr("Show app details", "Mostrar detalles de las aplicaciones"), cfg.show_app_details);
        self.flag(ui, c, "CompactMode", tr("Compact mode", "Modo compacto"), cfg.compact);
        self.choice(ui, c, "EscapeKeyBehaviorSetting", tr("Escape key", "Tecla Escape"), settings::ESCAPE_NAMES, &[
            tr("Clear the search, then go back", "Borrar la búsqueda y luego volver"),
            tr("Always go back", "Volver siempre"),
            tr("Go home and hide", "Ir al inicio y ocultar"),
            tr("Always hide", "Ocultar siempre"),
        ], cfg.escape);
        self.choice(ui, c, "ListItemAltNumberBehavior", tr("Alt and a number", "Alt y un número"), settings::NUMBER_NAMES, &[
            tr("Opens the result", "Abre el resultado"),
            tr("Selects the result", "Selecciona el resultado"),
        ], cfg.number_selects as i64);
        self.choice(ui, c, "SummonOn", tr("Show on", "Mostrar en"), settings::SUMMON_NAMES, &[
            tr("Screen with the mouse", "Pantalla del ratón"),
            tr("Primary screen", "Pantalla principal"),
            tr("Screen with the focused window", "Pantalla de la ventana activa"),
            tr("Where it was", "Donde estaba"),
            tr("Last position", "Última posición"),
        ], cfg.summon_on);
        cards::group(ui, c, tr("Appearance", "Aspecto"));
        let themes = [res("Radio_Theme_Default.Content"), res("Radio_Theme_Light.Content"), res("Radio_Theme_Dark.Content")];
        let materials = [tr("The same as ToysRust", "El mismo que ToysRust"), "Mica", "Mica Alt"];
        self.choice(ui, c, "Theme", res("ColorModeHeader.Header"), settings::THEME_NAMES, &themes, cfg.theme);
        self.choice(ui, c, "BackdropStyle", tr("Background material", "Material del fondo"), settings::BACKDROP_NAMES, &materials, cfg.backdrop);
        cards::group(ui, c, "Dock");
        let was = cfg.enable_dock;
        self.flag(ui, c, "EnableDock", tr("Show the dock", "Mostrar el dock"), was);
        if was != self.cfg.enable_dock {
            self.poke();
        }
        if self.cfg.enable_dock {
            let dock = &cfg.dock;
            let sides = [tr("Left", "Izquierda"), tr("Top", "Arriba"), tr("Right", "Derecha"), tr("Bottom", "Abajo")];
            self.dock_choice(ui, c, "Side", tr("Screen edge", "Borde de la pantalla"), settings::SIDE_NAMES, &sides, dock.side);
            if matches!(dock.side, 1 | 3) {
                let sizes = [tr("Normal", "Normal"), tr("Compact", "Compacto")];
                self.dock_choice(ui, c, "DockSize", tr("Size", "Tamaño"), settings::SIZE_NAMES, &sizes, dock.compact as i64);
            }
            self.dock_choice(ui, c, "Theme", res("ColorModeHeader.Header"), settings::THEME_NAMES, &themes, dock.theme);
            self.dock_choice(ui, c, "Backdrop", tr("Background material", "Material del fondo"), settings::BACKDROP_NAMES, &materials, dock.backdrop);
            self.dock_flag(ui, c, "ShowLabels", tr("Show labels", "Mostrar etiquetas"), dock.labels);
            self.dock_flag(ui, c, "AlwaysOnTop", tr("Always on top", "Siempre visible"), dock.always_on_top);
        }
    }

    fn extensions(&mut self, ui: &mut Ui, c: &mut Col) {
        for p in PROVIDERS {
            ui.scope(("provider", p.id), |ui| {
                let on = self.cfg.enabled(p.id);
                let control = cards::switch_width(ui);
                let what = Card { art: Art::Glyph(p.glyph), control, ..Card::new(text(p.name)) };
                let (at, open) = cards::expander(ui, ui.id("expander"), c, what, self.opened == Some(p.id));
                if open {
                    self.opened = Some(p.id);
                } else if self.opened == Some(p.id) {
                    self.opened = None;
                }
                ui.label = (text(p.name).to_string(), String::new());
                if cards::switch(ui, ui.id("on"), at, on, true) {
                    self.change(|d| settings::set_provider(d, p.id, !on));
                    self.poke();
                }
                if !open {
                    return;
                }
                let alias = self.cfg.alias_of(p.command).unwrap_or("").to_string();
                let at = cards::card(ui, c, &Card { control: 240., desc: tr("A trailing space waits for it before running", "Con un espacio al final, espera a que lo escriba"), ..Card::new(tr("Alias", "Alias")) });
                if let Typed::Done(word) = ui.text_box(ui.id("alias"), at, &alias, BoxOpts { mono: true, ..Default::default() })
                    && word != alias
                {
                    self.change(|d| settings::set_alias(d, p.command, word.trim_start()));
                }
                let own = self.cfg.command_hotkeys.iter().find(|h| h.1 == p.command).map(|h| h.0);
                let at = cards::card(ui, c, &Card { control: 240., ..Card::new(tr("Global shortcut", "Atajo global")) });
                if let Some(h) = self.keys(ui, at, ui.id("hotkey"), own, Hotkey::default()) {
                    self.change(|d| settings::set_command_hotkey(d, p.command, h));
                    self.poke();
                }
                if let Some(e) = options::EXTENSIONS.iter().find(|e| e.provider == p.id)
                    && let Some(i) = PLUGINS.iter().position(|s| s.id == e.plugin)
                {
                    let spec = e.spec();
                    for o in spec.options {
                        let Some(key) = e.key(o.key) else { continue };
                        ui.scope(o.key, |ui| {
                            if let Some((_, v)) = run_plugins::option(ui, c, spec, &self.options.plugins[i], o, true) {
                                // Command Palette writes every value as text.
                                let value = v.as_str().map_or_else(|| v.to_string(), String::from);
                                log_err("save the settings", Store::update(&e.path(&self.dir), |d| d[key] = json!(value)));
                                self.read();
                            }
                        });
                    }
                }
                cards::close(c);
            });
        }
        if !self.third.is_empty() {
            cards::group(ui, c, tr("Installed extensions", "Extensiones instaladas"));
        }
        for extension in self.third.clone() {
            ui.scope(("extension", &extension.id), |ui| {
                let on = self.cfg.enabled(&extension.id);
                let control = cards::switch_width(ui);
                let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{ECAA}'), control, ..Card::new(&extension.name) });
                ui.label = (extension.name.clone(), String::new());
                if cards::switch(ui, ui.id("on"), at, on, true) {
                    self.change(|d| settings::set_provider(d, &extension.id, !on));
                    self.poke();
                }
            });
        }
    }
}

impl View for SettingsView {
    fn view(&mut self, ui: &mut Ui) {
        let w = ui.size.0;
        let tabs = [res("Shell_General.Content"), tr("Extensions", "Extensiones")];
        if let Some(i) = ui.segmented(id_of(1, "tabs"), w - 24., 56., &tabs, Some(self.extensions as usize), true) {
            self.extensions = i == 1;
        }
        ui.say(tr("Settings", "Ajustes"), TITLE, 24., 56., w - 320., ui.th.ink);
        let area = rect(0., 80., w, ui.size.1 - 80.);
        ui.scroll_area(id_of(1, "page"), area, |ui, top| {
            let mut c = Col { x: 24., y: top, w: w - 48., inside: false };
            if self.extensions { self.extensions(ui, &mut c) } else { self.general(ui, &mut c) }
            c.y + 24.
        });
        ui.caption_buttons();
    }
}

/// The settings window's process.
pub fn run(root: PathBuf, private: bool, icon: HICON) -> Result<()> {
    let class = if private { w!("ToysRust.CmdPalSettings-private") } else { w!("ToysRust.CmdPalSettings") };
    if let Ok(w) = unsafe { FindWindowW(class, None) } {
        let _ = unsafe { ShowWindow(w, SW_RESTORE).as_bool() | SetForegroundWindow(w).as_bool() };
        return Ok(());
    }
    let theme = Theme::load(Mode::System);
    let options = window::Options { class, title: tr("Command Palette settings", "Configuración de Command Palette").into(), size: SIZE, min: (520., 400.), icon, flyout: None, hidden: false, signal: None, on_signal: |_| {} };
    window::run(options, theme, Box::new(SettingsView::new(root, private)))
}
