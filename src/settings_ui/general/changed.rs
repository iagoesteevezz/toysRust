//! Every setting that is not as it came.
use super::*;
use crate::{app, material, modules::zoomit::config as zoomit, ui::hotkey::describe};

#[derive(Default)]
pub struct State {
    /// The last one put back: its name, and what to write to have it again.
    undo: Option<(String, Vec<Set>)>,
}

/// One write: a value, or with None the property is taken out so that its default counts.
#[derive(Clone, Debug, PartialEq)]
enum Set {
    Module(usize, &'static str, Option<Value>),
    Own(&'static str, Option<Value>),
    General(&'static str, Option<Value>),
    Enabled(usize, bool),
}

struct Change {
    group: &'static str,
    title: String,
    now: String,
    before: String,
    place: Page,
    /// The field to scroll to.
    target: Option<(usize, &'static str)>,
    back: Vec<Set>,
}

fn yes(on: bool) -> String {
    if on { tr("Yes", "Sí") } else { tr("No", "No") }.into()
}

fn short(s: &str) -> String {
    match s.char_indices().nth(40) {
        Some((end, _)) => format!("{}…", &s[..end]),
        None => s.into(),
    }
}

fn keys_words(h: Hotkey) -> String {
    if h.key == 0 { tr("None", "Ninguno").into() } else { describe(h) }
}

/// The saved value of `a/b` in a utility's settings, bare.
fn raw<'a>(doc: &'a Value, key: &str) -> Option<&'a Value> {
    let v = key.split('/').try_fold(&doc["properties"], |v, k| v.get(k))?;
    Some(v.get("value").unwrap_or(v)).filter(|v| !v.is_null())
}

/// A setting's saved value and its default, in words, if both are known and they differ.
fn differs(f: &Field, doc: &Value) -> Option<(String, String)> {
    let p = Props(doc);
    let key = f.key.split('#').next().unwrap_or(f.key);
    let saved = || raw(doc, key);
    let flag = || saved()?.as_bool();
    let number = || saved()?.as_i64();
    let word = || saved()?.as_str();
    let named = |names: &[pages::Text], i: i64| usize::try_from(i).ok().and_then(|i| names.get(i)).map(|n| t(*n).to_string());
    let pair = |now: String, before: String| (now != before).then_some((now, before));
    match &f.kind {
        Kind::Switch(d) | Kind::Check(d) => flag().filter(|v| v != d).map(|v| (yes(v), yes(*d))),
        Kind::Unticks(d) => flag().filter(|v| v != d).map(|v| (yes(!v), yes(!d))),
        Kind::Flag { default, first, options } => flag().filter(|v| v != default).map(|v| (t(options[usize::from(v != *first)]).into(), t(options[usize::from(default != first)]).into())),
        Kind::Seconds { default, .. } => number().filter(|v| *v != i64::from(*default) * 1000).map(|v| (format!("{} s", v as f64 / 1000.), format!("{default} s"))),
        Kind::Number { default, .. } => number().filter(|v| *v != i64::from(*default)).map(|v| (v.to_string(), default.to_string())),
        Kind::Clock(d) => number().filter(|v| *v != i64::from(*d)).map(|v| (format!("{:02}:{:02}", v / 60, v % 60), format!("{:02}:{:02}", d / 60, d % 60))),
        Kind::Slider { default, .. } => saved()?.as_f64().filter(|v| (v - default).abs() > 0.005).map(|v| (((v * 100.).round() / 100.).to_string(), default.to_string())),
        Kind::Choice { default, options } => number().filter(|v| *v != i64::from(*default)).and_then(|v| Some((named(options, v)?, named(options, (*default).into())?))),
        Kind::Numbers { default, options } | Kind::Values { default, options } => {
            let of = |n: i64| options.iter().find(|o| i64::from(o.0) == n).map(|o| t(o.1).to_string());
            number().filter(|v| *v != i64::from(*default)).and_then(|v| Some((of(v)?, of((*default).into())?)))
        }
        Kind::Words { default, options } => {
            let of = |w: &str| options.iter().find(|o| o.0.eq_ignore_ascii_case(w)).map(|o| t(o.1).to_string());
            word().filter(|v| !v.eq_ignore_ascii_case(default)).and_then(|v| Some((of(v)?, of(default)?)))
        }
        Kind::Size { width, height } => {
            let v = saved()?;
            let now = (v["width"].as_i64()?, v["height"].as_i64()?);
            (now != (i64::from(*width), i64::from(*height))).then(|| (format!("{}×{}", now.0, now.1), format!("{width}×{height}")))
        }
        Kind::Color { default, .. } => {
            let now = word()?;
            crate::settings::parse_color(now)?;
            (Some(p.color(f.key, default)) != crate::settings::parse_color(default)).then(|| (now.to_uppercase(), default.to_uppercase()))
        }
        Kind::Keys(default) => {
            saved()?.as_object()?;
            let (now, before) = (p.hotkey(f.key, *default), crate::settings::below_esc(*default, *default));
            (now != before).then(|| (keys_words(now), keys_words(before)))
        }
        // None of Advanced Paste's extra actions comes with a shortcut.
        Kind::Action(_) => {
            saved()?.as_object()?;
            let now = p.hotkey(f.key, Default::default());
            (now.key != 0).then(|| (keys_words(now), keys_words(Default::default())))
        }
        Kind::Apps => {
            let list = word()?.split(['\r', '\n']).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
            (!list.is_empty()).then(|| (short(&list), tr("None", "Ninguno").into()))
        }
        Kind::Sets(options) => {
            let now = word().filter(|v| !v.eq_ignore_ascii_case("ALL"))?;
            let names = now.split(',').filter_map(|w| options.iter().find(|o| o.0.eq_ignore_ascii_case(w.trim()))).map(|o| t(o.1)).collect::<Vec<_>>().join(", ");
            let all = res("QuickAccent_SelectedLanguage_Summary_All");
            Some((if names.is_empty() { res("QuickAccent_SelectedLanguage_Summary_None").into() } else { short(&names) }, all.into()))
        }
        Kind::CopiedFormat => word().filter(|v| *v != "HEX").map(|v| (v.into(), "HEX".into())),
        Kind::Highlight => {
            raw(doc, "spotlight_mode").or_else(|| raw(doc, "ripple_mode"))?;
            let names = [res("HighlightMode_Spotlight_Mode.Content"), res("HighlightMode_Circle_Highlight_Mode.Content"), res("HighlightMode_Ripple_Mode.Content")];
            let now = if p.bool("spotlight_mode", false) { 0 } else if p.bool("ripple_mode", true) { 2 } else { 1 };
            pair(names[now].into(), names[2].into())
        }
        Kind::Background(options) => {
            raw(doc, "BreakShowBackgroundFile")?;
            let now = if !p.bool("BreakShowBackgroundFile", false) { 0 } else if p.bool("BreakShowDesktop", true) { 1 } else { 2 };
            pair(t(options[now]).into(), t(options[0]).into())
        }
        // Their defaults are not known here.
        _ => None,
    }
}

/// The settings of every utility that differ from their defaults.
fn utilities(data: &Data) -> Vec<Change> {
    let mut out = vec![];
    // ZoomIt writes values the page's defaults do not list: what it starts with counts too.
    let zoomit_start = zoomit::Config::default().to_json();
    for (i, info) in ALL.iter().enumerate() {
        let Some(page) = pages::of(info.key) else { continue };
        let registry = matches!(page.shape, Shape::Registry);
        let doc = &data.docs[i];
        let place = if catalog::is_mouse(info.key) { Page::Mouse } else { Page::Module(i) };
        let mut head = "";
        for f in page.fields {
            if !f.sub {
                head = t(f.title);
            }
            if !data.visible(i, f) {
                continue;
            }
            let parts: Vec<(&'static Field, String)> = match f.kind {
                Kind::Pair(two) => two.iter().map(|g| (g, format!("{} – {}", t(f.title), t(g.title)))).collect(),
                // A box of applications is named by what heads it.
                Kind::Apps if !head.is_empty() => vec![(f, head.to_string())],
                _ => vec![(f, t(f.title).to_string())],
            };
            for (g, title) in parts {
                let Some((now, before)) = differs(g, doc) else { continue };
                if registry && raw(&zoomit_start, g.key) == raw(doc, g.key) {
                    continue;
                }
                let keys = match g.kind {
                    Kind::Action(_) => vec![g.key],
                    _ => own::keys(g),
                };
                let back = keys.into_iter().map(|k| Set::Module(i, k, None)).collect();
                out.push(Change { group: catalog::name(i), title, now, before, place, target: Some((i, f.key)), back });
            }
        }
    }
    out
}

/// ToysRust's own options and those of General.
fn program(data: &Data) -> Vec<Change> {
    let mut out = vec![];
    let mut add = |part: Part, title: &str, set: Set, now: String, before: String| {
        if now != before {
            out.push(Change { group: "ToysRust", title: title.into(), now, before, place: Page::General(part), target: None, back: vec![set] });
        }
    };
    let (general, own) = (&data.general, &data.own);
    let flags = [
        (false, Part::Start, "run_elevated", false, res("GeneralSettings_AlwaysRunAsAdminText.Header")),
        (false, Part::Quick, "enable_quick_access", true, res("GeneralPage_EnableQuickAccess.Header")),
        (false, Part::Updates, "download_updates_automatically", true, res("GeneralPage_AutoDownloadAndInstallUpdates.Header")),
        (false, Part::Updates, "show_new_updates_toast_notification", true, res("GeneralPage_ShowNewUpdatesToast.Header")),
        (false, Part::Updates, "show_whats_new_after_updates", true, res("GeneralPage_ShowWhatsNewAfterUpdates.Content")),
        (true, Part::Notices, "notifications", true, tr("Notifications", "Notificaciones")),
        (true, Part::Notices, "notification_sound", true, tr("Notification sound", "Sonido de las notificaciones")),
        (true, Part::Notices, "quiet_full_screen", false, tr("Not in full screen", "No en pantalla completa")),
        (true, Part::Keys, "shortcuts_off_fullscreen", false, tr("Not while a full-screen program is in front", "No con un programa a pantalla completa delante")),
        (false, Part::Quick, "show_tray_icon", true, res("ShowSystemTrayIcon.Header")),
        (true, Part::Look, "black_dark", false, tr("Black background in the dark theme", "Fondo negro en el tema oscuro")),
        (true, Part::Look, "compact", false, tr("Compact view", "Vista compacta")),
        (true, Part::Look, "wide_scrollbars", false, tr("Wide scrollbars", "Barras de desplazamiento anchas")),
        (true, Part::Look, "animations", true, tr("Animations", "Animaciones")),
        (true, Part::Glass, "solid_maximized", false, tr("Solid when maximized", "Sólido al maximizar")),
    ];
    for (ours, part, key, default, title) in flags {
        let file = if ours { own } else { general };
        let set = if ours { Set::Own(key, None) } else { Set::General(key, None) };
        add(part, title, set, yes(file[key].as_bool().unwrap_or(default)), yes(default));
    }
    let theme = |mode: Mode| match mode {
        Mode::Dark => res("Radio_Theme_Dark.Content").to_string(),
        Mode::Light => res("Radio_Theme_Light.Content").into(),
        Mode::System => res("Radio_Theme_Default.Content").into(),
    };
    add(Part::Look, res("ColorModeHeader.Header"), Set::General("theme", None), theme(mode_of(general)), theme(Mode::System));
    let keys = Props(&json!({ "properties": { "keys": general["quick_access_shortcut"] } })).hotkey("keys", Default::default());
    add(Part::Quick, res("GeneralPage_QuickAccessShortcut.Header"), Set::General("quick_access_shortcut", None), keys_words(keys), keys_words(Default::default()));

    let accents = [tr("Windows color", "Color de Windows"), tr("Blue", "Azul"), tr("Teal", "Verde azulado"), tr("Green", "Verde"), tr("Orange", "Naranja"), tr("Red", "Rojo"), tr("Pink", "Rosa"), tr("Purple", "Morado"), tr("Custom", "Personalizado")];
    add(Part::Look, tr("Accent color", "Color de énfasis"), Set::Own("accent", None), accents[prefs::accent_of(own)].into(), accents[0].into());
    let size = |n: usize| if n == 0 { tr("Same as Windows", "Como en Windows").to_string() } else { format!("{n} %") };
    add(Part::Look, tr("Text size", "Tamaño del texto"), Set::Own("text_size", None), size(prefs::text_size_of(own)), size(0));

    if prefs::accent_of(own) > prefs::ACCENTS.len() {
        let color = |v: &Value| format!("#{:06X}", prefs::custom_of(v));
        add(Part::Look, tr("Custom color", "Color personalizado"), Set::Own("accent_color", None), color(own), color(&Value::Null));
    }
    let opens = [tr("Quick Access", "Acceso rápido"), tr("Settings", "Ajustes"), tr("Menu", "Menú"), tr("Nothing", "Nada")];
    let presses = [tr("Click on the icon", "Clic en el icono"), tr("Double click on the icon", "Doble clic en el icono"), tr("Middle click on the icon", "Clic central en el icono")];
    for (n, title) in presses.into_iter().enumerate() {
        add(Part::Quick, title, Set::Own(app::PRESSES[n].0, None), opens[app::chosen(own, n)].into(), opens[app::chosen(&Value::Null, n)].into());
    }
    let columns = |v: &Value| panel::columns(v).to_string();
    add(Part::Quick, tr("Columns", "Columnas"), Set::Own("quick_access_columns", None), columns(own), columns(&Value::Null));
    let times = [tr("Short", "Poco"), tr("Normal", "Normal"), tr("Long", "Mucho")];
    add(Part::Notices, tr("Time on the screen", "Tiempo en pantalla"), Set::Own("sign_time", None), times[prefs::sign_time_of(own)].into(), times[1].into());
    let apps = own["shortcuts_off_apps"].as_str().unwrap_or("").lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
    let none = tr("None", "Ninguno");
    add(Part::Keys, tr("Not in these programs", "No en estos programas"), Set::Own("shortcuts_off_apps", None), if apps.is_empty() { none.into() } else { short(&apps) }, none.into());
    let words = [("day", tr("Every day", "Cada día")), ("week", tr("Every week", "Cada semana")), ("never", tr("Only when I ask", "Solo cuando yo lo pida"))];
    let often = |key: &str, d: usize| words.iter().find(|w| own[key] == w.0).unwrap_or(&words[d]).1.to_string();
    add(Part::Updates, tr("How often to look for a new version", "Cada cuánto buscar una versión nueva"), Set::Own("update_check", None), often("update_check", 0), words[0].1.into());
    add(Part::Backup, tr("Automatic copies", "Copias automáticas"), Set::Own("backup_every", None), often("backup_every", 2), words[2].1.into());
    let page = |v: &Value| start::opening_name(v).to_string();
    let (title, back) = (tr("When this window opens", "Al abrir esta ventana"), vec![Set::Own("reopen_last_page", None), Set::Own("open_page", None)]);
    if page(own) != page(&Value::Null) {
        out.push(Change { group: "ToysRust", title: title.into(), now: page(own), before: page(&Value::Null), place: Page::General(Part::Start), target: None, back });
    }
    let console = crate::run::console_of(own);
    if console != 0 && let Some(i) = ALL.iter().position(|m| m.key == crate::run::KEY) {
        let name = |n: usize| crate::run::text(crate::run::CONSOLES[n].1).to_string();
        let title = tr("Console for \"Open in console\"", "Consola para \"Abrir en la consola\"").into();
        out.push(Change { group: catalog::name(i), title, now: name(console), before: name(0), place: Page::Module(i), target: None, back: vec![Set::Own(crate::run::CONSOLE, None)] });
    }
    out.extend(glass(own));
    out
}

/// What the windows are made of.
fn glass(own: &Value) -> Vec<Change> {
    let mut out = vec![];
    let mut add = |part: Part, title: &str, set: Set, now: String, before: String| {
        if now != before {
            out.push(Change { group: "ToysRust", title: title.into(), now, before, place: Page::General(part), target: None, back: vec![set] });
        }
    };
    let (now, start) = (material::Choice::read(own), material::Choice::default());
    let surfaces = |first: &'static str| [first, tr("None (solid)", "Ninguno (sólido)"), "Mica", "Mica Alt", tr("Acrylic", "Acrílico"), tr("Glass", "Cristal")];
    let surface = |names: [&'static str; 6], kind| material::KINDS.iter().position(|k| k.1 == kind).map_or(names[0], |n| names[n]).to_string();
    let rows = [
        ("material", tr("Window material", "Material de las ventanas"), surfaces(tr("As PowerToys", "Como PowerToys")), now.window),
        ("flyout_material", tr("Flyouts and pop-ups material", "Material de los paneles emergentes"), surfaces(tr("Same as windows", "Como las ventanas")), now.flyout),
    ];
    for (key, title, names, kind) in rows {
        add(Part::Glass, title, Set::Own(key, None), surface(names, kind), surface(names, Default::default()));
    }
    let tint = |c: u32| format!("#{c:06X}");
    add(Part::Glass, tr("Tint color", "Color del tinte"), Set::Own("glass_tint", None), tint(now.glass.tint), tint(start.glass.tint));
    let sliders = [
        ("glass_frost", tr("Frost", "Esmerilado"), now.glass.frost, start.glass.frost),
        ("glass_strength", tr("Tint strength", "Intensidad del tinte"), now.glass.strength, start.glass.strength),
        ("glass_saturation", tr("Saturation", "Saturación"), now.glass.saturation, start.glass.saturation),
        ("glass_opacity", tr("Opacity", "Opacidad"), now.glass.opacity, start.glass.opacity),
    ];
    for (key, title, v, d) in sliders {
        add(Part::Glass, title, Set::Own(key, None), format!("{v} %"), format!("{d} %"));
    }
    let icons = |v: &Value| {
        let all = panel::arranged(v);
        let hidden = all.iter().filter(|q| !q.1).count();
        match (hidden, all == panel::arranged(&Value::Null)) {
            (_, true) => tr("As they came", "Como venían").to_string(),
            (0, false) => tr("Another order", "Otro orden").into(),
            (n, false) => format!("{} {n}", tr("Hidden:", "Ocultos:")),
        }
    };
    add(Part::Quick, tr("Quick access icons", "Iconos del acceso rápido"), Set::Own("quick_access", None), icons(own), icons(&Value::Null));
    out
}

/// The utilities that are on or off differently from how they come.
fn switched(data: &Data) -> Vec<Change> {
    let group = tr("Utilities on or off", "Utilidades activadas o desactivadas");
    let changed = ALL.iter().enumerate().filter_map(|(i, info)| {
        let on = data.general["enabled"][info.key].as_bool().filter(|on| *on != info.default_on && data.policies[i].is_none())?;
        let word = |on| res(if on { "ToggleSwitch.OnContent" } else { "ToggleSwitch.OffContent" }).to_string();
        let place = if catalog::is_mouse(info.key) { Page::Mouse } else { Page::Module(i) };
        Some(Change { group, title: catalog::name(i).into(), now: word(on), before: word(info.default_on), place, target: Some((i, "")), back: vec![Set::Enabled(i, info.default_on)] })
    });
    changed.collect()
}

fn all(data: &Data) -> Vec<Change> {
    let mut out = switched(data);
    out.extend(program(data));
    out.extend(utilities(data));
    out
}

impl Settings {
    /// What would write back what `set` is about to replace.
    fn current(&self, set: &Set) -> Set {
        let at = |file: &Value, key: &str| file.get(key).cloned();
        match set {
            Set::Module(i, key, _) => Set::Module(*i, key, raw(&self.data.docs[*i], key).cloned()),
            Set::Own(key, _) => Set::Own(key, at(&self.data.own, key)),
            Set::General(key, _) => Set::General(key, at(&self.data.general, key)),
            Set::Enabled(i, _) => Set::Enabled(*i, self.data.enabled(*i)),
        }
    }

    fn write_setting(&mut self, set: Set) {
        fn put(d: &mut Value, key: &str, v: Option<Value>) {
            match v {
                Some(v) => d[key] = v,
                None => _ = d.as_object_mut().map(|o| o.shift_remove(key)),
            }
        }
        match set {
            Set::Module(i, key, Some(v)) => {
                if let Some(page) = pages::of(ALL[i].key) {
                    self.data.save(page, key, v);
                }
            }
            Set::Module(i, key, None) => _ = self.data.reset_keys(i, vec![key]),
            Set::Own(key, v) => {
                let r = prefs::update(&self.data.store.root, |d| put(d, key, v));
                self.data.done(r);
                prefs::apply(&self.data.own);
            }
            Set::General(key, v) => {
                let r = Store::update(&self.data.store.general_path(), |g| put(g, key, v));
                self.data.done(r);
            }
            Set::Enabled(i, on) => self.data.set_enabled(i, on),
        }
    }

    pub(super) fn changed_page(&mut self, ui: &mut Ui, c: &mut Col) {
        if let Some((title, _)) = &self.host_page.changed.undo {
            let text = format!("{}: {title}", tr("Back to how it came", "Devuelto a como venía"));
            let button = tr("Undo", "Deshacer");
            let control = ui.button_width(button, None);
            let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E7A7}'), control, ..Card::new(&text) });
            if ui.button(id_of(2, "changed-undo"), at, button, None, Button::Standard, true)
                && let Some((_, sets)) = self.host_page.changed.undo.take()
            {
                sets.into_iter().for_each(|s| self.write_setting(s));
            }
            ui.label = Default::default();
        }
        let changes = all(&self.data);
        if changes.is_empty() {
            ui.label = Default::default();
            c.y += ui.info(c.x, c.y, c.w, Tone::Good, tr("Nothing is changed: everything is as it came.", "No hay nada cambiado: todo está como venía.")) + 2.;
            return;
        }
        let (mut group, mut go, mut back) = ("", None, None);
        for (n, ch) in changes.iter().enumerate() {
            if ch.group != group {
                group = ch.group;
                cards::group(ui, c, group);
            }
            let desc = format!("{} {} · {} {}", tr("Now:", "Ahora:"), ch.now, tr("Default:", "De fábrica:"), ch.before);
            let at = cards::card(ui, c, &Card { desc: &desc, control: 68., ..Card::new(&ch.title) });
            let buttons = [('\u{E8A7}', tr("Go to it", "Ir al ajuste")), ('\u{E7A7}', tr("Put back", "Devolver a como venía"))];
            for (k, (glyph, name)) in buttons.into_iter().enumerate() {
                let id = id_of(2, ("changed", n, k));
                ui.label = (format!("{}: {name}", ch.title), desc.clone());
                if ui.button(id, rect(at.x + k as f32 * 36., at.cy() - 16., 32., 32.), "", Some(glyph), Button::Subtle, true) {
                    if k == 0 {
                        go = Some((ch.place, ch.target));
                    } else {
                        back = Some(n);
                    }
                }
                ui.tip(id, name);
            }
        }
        ui.label = Default::default();
        if let Some(n) = back {
            let ch = &changes[n];
            let undo = ch.back.iter().map(|s| self.current(s)).collect();
            ch.back.iter().for_each(|s| self.write_setting(s.clone()));
            self.host_page.changed.undo = Some((ch.title.clone(), undo));
            ui.wake_at(ui.now);
        }
        if let Some((place, target)) = go {
            self.go(ui, place);
            self.target = target;
            ui.wake_at(ui.now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{click, start, temp};
    use super::*;

    fn fancy() -> usize {
        ALL.iter().position(|m| m.key == "AlwaysOnTop").unwrap()
    }

    #[test]
    fn light_switch_following_the_monitors_is_listed_and_found() {
        let root = temp("changed-monitors");
        Store::write(&root.join("LightSwitch").join("settings.json"), &json!({"properties": {"scheduleMode": {"value": "ExternalMonitor"}, "monitor_theme": {"value": "Dark"}}})).unwrap();
        let found: Vec<String> = all(&Data::new(root.clone(), true)).iter().map(|c| c.title.clone()).collect();
        let title = tr("Theme with an external monitor", "Tema con un monitor externo");
        assert!(found.len() == 2 && found.contains(&title.to_string()), "{found:?}");
        assert!(crate::settings_ui::search::find(title).1.iter().any(|h| h.target.is_some_and(|t| t.1 == "monitor_theme")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn untouched_files_have_nothing_changed() {
        let root = temp("changed-none");
        assert!(all(&Data::new(root.clone(), true)).is_empty(), "no file, nothing changed");
        // Written, but with the defaults.
        Store::write(&root.join("AlwaysOnTop").join("settings.json"), &json!({"properties": {"sound-enabled": {"value": true}, "frame-thickness": {"value": 4}, "hotkey": {"value": {"win": true, "ctrl": true, "alt": false, "shift": false, "code": 84}}}})).unwrap();
        Store::write(&prefs::path(&root), &json!({"animations": true, "text_size": 0, "material": "default", "last_page": "Home"})).unwrap();
        let found: Vec<String> = all(&Data::new(root.clone(), true)).iter().map(|c| c.title.clone()).collect();
        assert!(found.is_empty(), "{found:?}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_option_of_the_program_is_listed_and_put_back() {
        let root = temp("changed-own");
        let own = json!({"open_page": "About", "quiet_full_screen": true, "shortcuts_off_fullscreen": true, "shortcuts_off_apps": "game.exe", "black_dark": true, "accent": "custom", "accent_color": "#FF0000",
            "tray_click": "menu", "tray_double_click": "menu", "tray_middle_click": "menu", "quick_access_columns": 5, "sign_time": "long", "update_check": "week", "backup_every": "day"});
        Store::write(&prefs::path(&root), &own).unwrap();
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        let found = all(&view.data);
        assert_eq!(found.len(), own.as_object().unwrap().len(), "{:?}", found.iter().map(|c| &c.title).collect::<Vec<_>>());
        found.into_iter().flat_map(|c| c.back).for_each(|s| view.write_setting(s));
        assert!(all(&view.data).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_switch_and_a_shortcut_are_listed_put_back_and_undone() {
        let root = temp("changed-some");
        let module = root.join("AlwaysOnTop").join("settings.json");
        let shortcut = json!({"win": true, "ctrl": true, "alt": false, "shift": false, "code": 75, "key": ""});
        Store::write(&module, &json!({"properties": {"sound-enabled": {"value": false}, "hotkey": {"value": shortcut.clone()}, "other": 1}})).unwrap();
        Store::write(&root.join("settings.json"), &json!({"enabled": {"AlwaysOnTop": false}})).unwrap();
        let mut view = Settings::new(Data::new(root.clone(), true), HWND::default());
        let listed: Vec<_> = utilities(&view.data).into_iter().filter(|c| c.target.is_some_and(|t| t.0 == fancy())).collect();
        assert_eq!(listed.len(), 2);
        assert_eq!((listed[1].now.as_str(), listed[1].before.as_str()), (tr("No", "No"), tr("Yes", "Sí")));
        assert_eq!(listed[0].now, "Win + Ctrl + K");
        assert_eq!(switched(&view.data).len(), 1);

        view.page = Page::General(Part::Changed);
        let mut ui = start(&mut view, (1000., 4000.));
        let sound = format!("{}: {}", listed[1].title, tr("Put back", "Devolver a como venía"));
        click(&mut ui, &mut view, &sound);
        let saved = Store::read(&module).unwrap();
        assert_eq!(saved["properties"], json!({"hotkey": {"value": shortcut}, "other": 1}));
        click(&mut ui, &mut view, &format!("{}: {}: {}", tr("Back to how it came", "Devuelto a como venía"), listed[1].title, tr("Undo", "Deshacer")));
        assert_eq!(Store::read(&module).unwrap()["properties"]["sound-enabled"], json!({"value": false}));
        // Going to a setting opens its page.
        click(&mut ui, &mut view, &format!("{}: {}", listed[1].title, tr("Go to it", "Ir al ajuste")));
        assert_eq!(view.page, Page::Module(fancy()));
        std::fs::remove_dir_all(root).unwrap();
    }
}
