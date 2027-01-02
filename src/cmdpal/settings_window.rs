//! Command Palette's own settings window: General, Dock and Extensions.
use super::{ext, options, pages::PROVIDERS, screens, settings::{self, Config}, *};
use crate::{
    app::{log_err, tr},
    lang::res,
    run::{PLUGINS, text},
    settings::{Argb, Hotkey, Store},
    settings_ui::{cards::{self, Art, Card, Col}, pick_file, run_plugins},
    sys,
    ui::{gfx::*, theme::{Mode, Theme}, widgets::*, window, *},
};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::mpsc::Receiver};
use windows::{Win32::{UI::WindowsAndMessaging::*}, core::*};

const SIZE: (f32, f32) = (680., 640.);
/// Set for a window that is to start with the dock's settings.
pub const DOCK_TAB: &str = "TOYSRUST_CMDPAL_DOCK";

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
    /// ToysRust's own options.
    own: Value,
    cfg: Config,
    /// The options of the extensions, as Run's settings.
    options: crate::run::Config,
    /// General, the dock or the extensions.
    pub tab: usize,
    opened: Option<&'static str>,
    /// The third-party extensions installed.
    third: Vec<ext::Installed>,
    screens: Vec<screens::Found>,
    /// The screen whose card is open.
    screen: Option<usize>,
    /// The dialog to choose a picture.
    picking: Option<Receiver<PathBuf>>,
    /// The dock has to be told of something that is still being dragged.
    untold: bool,
}

impl SettingsView {
    pub fn new(root: PathBuf, private: bool) -> Self {
        let dir = settings::folder(&root, private);
        let mut me = Self { root, dir, doc: Value::Null, own: Value::Null, cfg: Config::default(), options: crate::run::Config::read(&Value::Null), tab: 0, opened: None, third: vec![], screens: screens::all(), screen: None, picking: None, untold: false };
        me.read();
        if !private {
            me.third = ext::installed().unwrap_or_default();
            me.third.retain(|e| !e.id.starts_with(ext::POWERTOYS));
        }
        me
    }

    /// For the pictures.
    #[cfg(test)]
    pub fn open_screen(&mut self) {
        self.screen = Some(0);
    }

    fn read(&mut self) {
        self.doc = Store::read(&settings::path(&self.dir)).unwrap_or_default();
        self.cfg = Config::read(&self.doc);
        self.own = Store::read(&crate::prefs::path(&self.root)).unwrap_or_default();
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

    /// A number of the dock.
    fn dock_number(&mut self, ui: &mut Ui, c: &mut Col, key: &'static str, title: &str, (min, max): (i64, i64), value: i64) {
        let at = cards::card(ui, c, &Card { control: 240., ..Card::new(title) });
        ui.say(&value.to_string(), BODY, at.x, at.cy(), 40., ui.th.ink2);
        if let Some(v) = ui.slider(id_of(1, ("dock", key)), rect(at.x + 40., at.y, at.w - 40., at.h), value as f64, Span { min: min as f64, max: max as f64, step: 1. }, true) {
            self.change(|d| d["DockSettings"][key] = json!(v as i64));
            self.untold = true;
        }
    }

    fn dock_color(&mut self, ui: &mut Ui, c: &mut Col, title: &str, color: Argb) {
        let at = cards::card(ui, c, &Card { control: Ui::color_width(false), ..Card::new(title) });
        // One not chosen yet is transparent.
        let shown = if color.a == 0 { ui.th.accent } else { color.solid() };
        if let Some(v) = ui.color(id_of(1, "dock color"), at, shown, false, true) {
            self.change(|d| d["DockSettings"]["CustomThemeColor"] = json!({"A": 255, "R": v.r, "G": v.g, "B": v.b}));
            self.untold = true;
        }
    }

    /// What goes behind the dock, besides its material.
    fn dock_back(&mut self, ui: &mut Ui, c: &mut Col, back: &settings::Back) {
        let modes = [tr("None", "Ninguno"), tr("Accent color", "Color de énfasis"), tr("Custom color", "Color personalizado"), tr("Image", "Imagen")];
        self.dock_choice(ui, c, "ColorizationMode", tr("Background", "Fondo"), settings::COLOR_NAMES, &modes, back.mode);
        if back.mode == 3 {
            let (title, button) = (tr("Background image", "Imagen de fondo"), tr("Browse…", "Examinar…"));
            let control = ui.button_width(button, None);
            let at = cards::card(ui, c, &Card { control, desc: &back.image, ..Card::new(title) });
            if ui.button(id_of(1, "dock image"), at, button, None, Kind::Standard, self.picking.is_none()) {
                self.picking = Some(pick_file(sys::host().0 as isize, false, tr("Images", "Imágenes"), "png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp"));
            }
            self.dock_number(ui, c, "BackgroundImageOpacity", tr("Image opacity", "Opacidad de la imagen"), (0, 100), back.opacity);
            self.dock_number(ui, c, "BackgroundImageBrightness", tr("Image brightness", "Brillo de la imagen"), (-100, 100), back.brightness);
            self.dock_number(ui, c, "BackgroundImageBlurAmount", tr("Image blur", "Desenfoque de la imagen"), (0, 50), back.blur);
            let fits = [tr("Fill", "Rellenar"), tr("Stretch", "Estirar")];
            self.dock_choice(ui, c, "BackgroundImageFit", tr("Image fit", "Ajuste de la imagen"), settings::FIT_NAMES, &fits, back.stretch as i64);
        }
        if back.mode >= 2 {
            self.dock_color(ui, c, if back.mode == 2 { tr("Custom color", "Color personalizado") } else { tr("Color tint", "Tinte de color") }, back.color);
        }
        if back.mode == 1 || back.mode >= 2 && back.color.a > 0 {
            self.dock_number(ui, c, "CustomThemeColorIntensity", tr("Color intensity", "Intensidad del color"), (1, 100), back.intensity);
        }
        if back.mode == 3 {
            let button = tr("Reset", "Restablecer");
            let control = ui.button_width(button, None);
            let at = cards::card(ui, c, &Card { control, ..Card::new(tr("Reset image settings", "Restablecer los ajustes de la imagen")) });
            if ui.button(id_of(1, "dock image reset"), at, button, None, Kind::Standard, true) {
                self.change(|d| {
                    for key in ["BackgroundImageOpacity", "BackgroundImageBrightness", "BackgroundImageBlurAmount", "BackgroundImageFit", "CustomThemeColor", "CustomThemeColorIntensity"] {
                        d["DockSettings"].as_object_mut().and_then(|o| o.remove(key));
                    }
                });
                self.poke();
            }
        }
    }

    /// The dock of each screen.
    fn dock_screens(&mut self, ui: &mut Ui, c: &mut Col, dock: &settings::Dock) {
        cards::group(ui, c, tr("Dock on each screen", "Dock en cada pantalla"));
        let found = self.screens.clone();
        let keys: Vec<_> = found.iter().map(|s| s.key.clone()).collect();
        let places = settings::places(&dock.monitors, &keys);
        for (n, screen) in found.iter().enumerate() {
            ui.scope(("screen", &screen.key.id), |ui| {
                let place = places[n].map(|at| dock.monitors[at].clone()).unwrap_or_else(|| settings::Place { enabled: screen.key.primary, ..Default::default() });
                let name = if place.name.is_empty() { &screen.name } else { &place.name };
                let size = format!("{} × {}", screen.monitor.area.right - screen.monitor.area.left, screen.monitor.area.bottom - screen.monitor.area.top);
                let desc = if screen.key.primary { format!("{size} · {}", tr("Primary screen", "Pantalla principal")) } else { size };
                let control = cards::switch_width(ui);
                let (at, open) = cards::expander(ui, ui.id("expander"), c, Card { art: Art::Glyph('\u{E7F4}'), desc: &desc, control, ..Card::new(name) }, self.screen == Some(n));
                if open {
                    self.screen = Some(n);
                } else if self.screen == Some(n) {
                    self.screen = None;
                }
                ui.label = (name.clone(), desc.clone());
                if cards::switch(ui, ui.id("on"), at, place.enabled, true) {
                    self.change(|d| settings::change_place(d, &keys, n, |p| p["Enabled"] = json!(!place.enabled)));
                    self.poke();
                }
                if !open {
                    return;
                }
                let sides = [tr("The same as the rest", "El mismo que el resto"), tr("Left", "Izquierda"), tr("Top", "Arriba"), tr("Right", "Derecha"), tr("Bottom", "Abajo")];
                let at = cards::card(ui, c, &Card { control: 240., ..Card::new(tr("Screen edge", "Borde de la pantalla")) });
                if let Some(i) = ui.dropdown(ui.id("side"), at, &sides, Some(place.side.map_or(0, |s| s as usize + 1)), true) {
                    let side = i.checked_sub(1).map(|i| settings::SIDE_NAMES[i]);
                    self.change(|d| settings::change_place(d, &keys, n, |p| p["Side"] = json!(side)));
                    self.poke();
                }
                let own = place.own.is_some();
                let what = Card { desc: tr("What you unpin or change here stays on this screen", "Lo que desancles o cambies aquí se queda en esta pantalla"), ..Card::new(tr("Its own items", "Elementos propios")) };
                if cards::switch_card(ui, ui.id("own"), c, what, own, false) {
                    self.change(|d| settings::own_things(d, &keys, n, !own));
                    self.poke();
                }
                let at = cards::card(ui, c, &Card { control: 240., desc: tr("Leave it blank to use the name of the monitor", "Déjalo en blanco para usar el nombre del monitor"), ..Card::new(tr("Name", "Nombre")) });
                if let Typed::Done(word) = ui.text_box(ui.id("name"), at, &place.name, BoxOpts::default())
                    && word.trim() != place.name
                {
                    let word = Some(word.trim()).filter(|w| !w.is_empty());
                    self.change(|d| settings::change_place(d, &keys, n, |p| p["DisplayNameOverride"] = json!(word)));
                }
                cards::close(c);
            });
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
        if let Some(word) = run_plugins::console_card(ui, c, Art::None, &self.own, true) {
            log_err("save the console", crate::prefs::update(&self.root, |d| d[crate::run::CONSOLE] = json!(word)));
            self.read();
        }
        cards::group(ui, c, tr("Appearance", "Aspecto"));
        let themes = [res("Radio_Theme_Default.Content"), res("Radio_Theme_Light.Content"), res("Radio_Theme_Dark.Content")];
        let materials = [tr("The same as ToysRust", "El mismo que ToysRust"), "Mica", "Mica Alt"];
        self.choice(ui, c, "Theme", res("ColorModeHeader.Header"), settings::THEME_NAMES, &themes, cfg.theme);
        self.choice(ui, c, "BackdropStyle", tr("Background material", "Material del fondo"), settings::BACKDROP_NAMES, &materials, cfg.backdrop);
    }

    fn dock(&mut self, ui: &mut Ui, c: &mut Col) {
        let cfg = self.cfg.clone();
        let themes = [res("Radio_Theme_Default.Content"), res("Radio_Theme_Light.Content"), res("Radio_Theme_Dark.Content")];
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
            let materials = [tr("The same as ToysRust", "El mismo que ToysRust"), "Mica", "Mica Alt", tr("Transparent", "Transparente")];
            self.dock_choice(ui, c, "Backdrop", tr("Background material", "Material del fondo"), settings::DOCK_BACKDROP_NAMES, &materials, dock.backdrop);
            // Mica is the color of the desktop's picture, and has no other.
            if !matches!(dock.backdrop, 1 | 2) {
                self.dock_back(ui, c, &dock.back);
            }
            self.dock_flag(ui, c, "ShowLabels", tr("Show labels", "Mostrar etiquetas"), dock.labels);
            self.dock_flag(ui, c, "AlwaysOnTop", tr("Always on top", "Siempre visible"), dock.always_on_top);
            let what = Card { desc: tr("It comes out when the pointer touches its edge. If the taskbar hides at that same edge, the dock stays in view.", "Sale cuando el puntero toca su borde. Si la barra de tareas se oculta en ese mismo borde, el dock se queda a la vista."), ..Card::new(tr("Hide the dock automatically", "Ocultar el dock automáticamente")) };
            if cards::switch_card(ui, id_of(1, "AutoHide"), c, what, dock.auto_hide, false) {
                self.change(|d| d["DockSettings"]["AutoHide"] = json!(!dock.auto_hide));
                self.poke();
            }
            cards::group(ui, c, tr("Dock with the keyboard", "Dock con el teclado"));
            let desc = tr("Gives the keyboard to the dock; press it again to go to the next item. Enter opens it and Escape leaves.", "Lleva el teclado al dock; púlsalo otra vez para ir al siguiente elemento. Intro lo abre y Escape sale.");
            let at = cards::card(ui, c, &Card { control: 240., desc, ..Card::new(tr("Dock shortcut", "Atajo del dock")) });
            if let Some(h) = self.keys(ui, at, id_of(1, "DockFocusHotkey"), cfg.dock_hotkey, settings::DEFAULT_DOCK_HOTKEY) {
                self.change(|d| d["DockFocusHotkey"] = settings::hotkey_json(h));
                self.poke();
            }
            for (key, title, on) in [
                ("DockFocusPrimaryFirst", tr("Start on the primary screen", "Empezar en la pantalla principal"), cfg.dock_primary_first),
                ("DockFocusAcrossMonitors", tr("Go through the docks of all screens", "Recorrer los docks de todas las pantallas"), cfg.dock_across),
                ("DockRememberLastFocusedItem", tr("Go back to the last item", "Volver al último elemento"), cfg.dock_remember),
            ] {
                if cards::switch_card(ui, id_of(1, key), c, Card::new(title), on, false) {
                    self.change(|d| d[key] = json!(!on));
                    self.poke();
                }
            }
            self.dock_screens(ui, c, dock);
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
        if let Some(answer) = &self.picking {
            match answer.try_recv() {
                Ok(path) => {
                    self.picking = None;
                    self.change(|d| d["DockSettings"]["BackgroundImagePath"] = json!(path.to_string_lossy()));
                    self.poke();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ui.wake_at(ui.now + 200.),
                Err(_) => self.picking = None,
            }
        }
        // The dock starts again with each change, so not while something is dragged.
        if self.untold && !ui.holding() {
            self.untold = false;
            self.poke();
        }
        let w = ui.size.0;
        let tabs = [res("Shell_General.Content"), "Dock", tr("Extensions", "Extensiones")];
        if let Some(i) = ui.segmented(id_of(1, "tabs"), w - 24., 56., &tabs, Some(self.tab), true) {
            self.tab = i;
        }
        ui.say(tr("Settings", "Ajustes"), TITLE, 24., 56., w - 320., ui.th.ink);
        let area = rect(0., 80., w, ui.size.1 - 80.);
        ui.scroll_area(id_of(1, "page"), area, |ui, top| {
            let mut c = Col { x: 24., y: top, w: w - 48., inside: false };
            match self.tab {
                0 => self.general(ui, &mut c),
                1 => self.dock(ui, &mut c),
                _ => self.extensions(ui, &mut c),
            }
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
    let mut view = SettingsView::new(root, private);
    view.tab = std::env::var_os(DOCK_TAB).is_some() as usize;
    window::run(options, theme, Box::new(view))
}
