//! The page of a utility, and the one that gathers the mouse utilities.
use super::{cards::{Art, Card, Col}, catalog::MOUSE, jump_preview, light_switch, pages::Page as ModulePage, *};
use crate::{lang::res, modules::audio_switch, ui::widgets::Kind as Button};

/// Controls of PowerToys' cards are at least this wide.
const WIDE: f32 = 240.;

/// A card, or the header of an expander that is open or not: the place for its control, and whether
/// it is open now.
fn place(ui: &mut Ui, c: &mut Col, expand: Option<bool>, card: &Card) -> (Rect, Option<bool>) {
    match expand {
        Some(open) => {
            let id = ui.id("expander");
            let (at, now) = cards::expander(ui, id, c, *card, open);
            (at, Some(now))
        }
        None => (cards::card(ui, c, card), None),
    }
}

impl Settings {
    /// The switch that turns the utility on.
    fn enable_card(&mut self, ui: &mut Ui, c: &mut Col, i: usize) {
        let what = Card { art: Art::Icon(catalog::entry(i).icon), ..Card::new(catalog::name(i)) };
        let on = self.data.enabled(i);
        if cards::switch_card(ui, id_of(3, i), c, what, on, self.data.policies[i].is_some()) {
            if !on && ALL[i].key == crate::power_display::data::KEY {
                self.power_warn(ui, power_display::Warn::Module, 0);
            } else {
                self.data.set_enabled(i, !on);
            }
        }
    }

    /// Scrolls to what was searched for, if this is it.
    pub(super) fn reveal(&mut self, ui: &mut Ui, c: &Col, top: f32, i: usize, key: &str) {
        if self.target.is_some_and(|t| t == (i, key)) {
            self.target = None;
            ui.scroll_to(id_of(1, "page"), (c.y - top - 80.).max(0.));
            ui.wake_at(ui.now);
        }
    }

    fn fields(&mut self, ui: &mut Ui, c: &mut Col, top: f32, i: usize, grouped: bool) {
        let Some(page) = pages::of(ALL[i].key) else { return };
        // Its page only installs and uninstalls, without a switch.
        let enabled = self.data.enabled(i) || page.key == "CmdNotFound";
        let mut n = 0;
        while n < page.fields.len() {
            let f = &page.fields[n];
            let rows = &page.fields[n + 1..];
            let rows = &rows[..rows.iter().take_while(|r| r.sub).count()];
            n += 1 + rows.len();
            if !self.data.visible(i, f) {
                continue;
            }
            if matches!(f.kind, Kind::Group) {
                if grouped {
                    // Within the section of a utility, smaller than the sections.
                    ui.label = Default::default();
                    c.y += 10.;
                    ui.heading(t(f.title), CAPTION, c.x + 1., c.y + 8., c.w);
                    c.y += 22.;
                } else {
                    cards::group(ui, c, t(f.title));
                }
                continue;
            }
            self.reveal(ui, c, top, i, f.key);
            let usable = enabled && self.data.usable(i, f);
            if rows.is_empty() {
                ui.scope((i, f.key), |ui| self.field(ui, c, i, page, f, usable, None));
                continue;
            }
            // Searching for a row opens its expander.
            if self.target.is_some_and(|(m, key)| m == i && rows.iter().any(|r| r.key == key)) {
                self.opened.insert((i, f.key), true);
            }
            let open = self.opened.get(&(i, f.key)).copied().unwrap_or(f.open);
            if ui.scope((i, f.key), |ui| self.field(ui, c, i, page, f, usable, Some(open))) == Some(true) {
                self.opened.insert((i, f.key), true);
                for r in rows {
                    if !self.data.visible(i, r) {
                        continue;
                    }
                    self.reveal(ui, c, top, i, r.key);
                    let usable = enabled && self.data.usable(i, r);
                    ui.scope((i, r.key), |ui| self.field(ui, c, i, page, r, usable, None));
                }
                cards::close(c);
            } else {
                self.opened.insert((i, f.key), false);
            }
        }
        ui.label = Default::default();
    }

    pub(super) fn module(&mut self, ui: &mut Ui, c: &mut Col, top: f32, i: usize) {
        let links: Vec<_> = catalog::learn(i).into_iter().collect();
        cards::intro(ui, c, Some(catalog::entry(i).picture), catalog::about(i), &links);
        self.error(ui, c);
        let display = ALL[i].key == crate::power_display::data::KEY;
        if display && self.power_crash(ui, c) {
            return;
        }
        if ALL[i].key == "ZoomIt" {
            c.y += ui.info(c.x, c.y, c.w, crate::ui::widgets::Tone::Warn, res("ZoomIt_SimultaneousStandaloneZoomItWarning.Title")) + 2.;
        }
        if ALL[i].key != "CmdNotFound" {
            self.reveal(ui, c, top, i, "");
            self.enable_card(ui, c, i);
        }
        if ALL[i].key == crate::modules::mouse_without_borders::KEY {
            self.mouse_without_borders(ui, c, top, i);
        }
        self.fields(ui, c, top, i, false);
        if ALL[i].key == crate::cmdpal::KEY {
            self.cmdpal(ui, c, i);
        }
        if ALL[i].key == "AdvancedPaste" {
            self.paste_ai(ui, c, i);
        }
        if ALL[i].key == crate::run::KEY {
            self.run_plugins(ui, c, i);
        }
        if ALL[i].key == audio_switch::KEY {
            self.audio_devices(ui, c, i);
        }
        if ALL[i].key == "LightSwitch" {
            self.light_switch_profiles(ui, c, i);
        }
        if display {
            self.power_display(ui, c, i);
            self.power_dialogs(ui, i);
        }
        self.reset_card(ui, c, i);
        cards::attribution(ui, c, &catalog::attribution(ALL[i].key));
    }

    pub(super) fn mouse(&mut self, ui: &mut Ui, c: &mut Col, top: f32) {
        let link = (res("LearnMore_MouseUtils.Text").to_string(), super::catalog::docs!("mouse-utilities").to_string());
        cards::intro(ui, c, Some("MouseUtils"), res("MouseUtils.ModuleDescription"), &[link]);
        self.error(ui, c);
        for (key, title) in MOUSE {
            let Some(i) = ALL.iter().position(|m| m.key == key) else { continue };
            self.reveal(ui, c, top, i, "");
            cards::group(ui, c, title());
            // PowerToys' description of the utility, under its name.
            c.y += ui.paragraph(catalog::about(i), CAPTION, c.x + 1., c.y - 4., c.w, ui.th.ink2) + 4.;
            self.enable_card(ui, c, i);
            self.fields(ui, c, top, i, true);
            self.reset_card(ui, c, i);
        }
        cards::attribution(ui, c, &catalog::attribution("MouseUtils"));
    }

    /// One setting. With `expand`, it heads an expander; returns whether that one is open.
    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, ui: &mut Ui, c: &mut Col, i: usize, page: &'static ModulePage, f: &'static Field, enabled: bool, expand: Option<bool>) -> Option<bool> {
        let id = ui.id("control");
        let doc = self.data.docs[i].clone();
        let p = Props(&doc);
        let (title, desc) = (t(f.title), t(f.desc));
        match &f.kind {
            Kind::Apps | Kind::List => {
                let value = match &self.pending {
                    Some((m, g, text)) if *m == i && g.key == f.key => text.clone(),
                    _ if matches!(f.kind, Kind::List) => {
                        let all = p.0["properties"][f.key]["value"].as_array();
                        all.into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")
                    }
                    _ => p.str(f.key).unwrap_or("").replace("\r\n", "\n").replace('\r', "\n"),
                };
                let r = cards::panel(ui, c, 116.);
                ui.label = (title.to_string(), String::new());
                let at = rect(r.x + 58., r.y + 12., r.w - 58. - PAD, 92.);
                let typed = ui.text_box(id, at, &value, BoxOpts { placeholder: title, lines: true, enabled, ..Default::default() });
                self.typed(typed, i, f);
                return None;
            }
            Kind::Check(default) | Kind::Unticks(default) => {
                let v = p.bool(f.key, *default);
                let ticked = v != matches!(f.kind, Kind::Unticks(_));
                if cards::check(ui, id, c, title, desc, ticked, enabled) {
                    self.data.save(page, f.key, json!(!v));
                }
                return None;
            }
            Kind::Info(tone, link) => {
                ui.label = Default::default();
                let text = if desc.is_empty() { title.to_string() } else { format!("{title} {desc}") };
                c.y += ui.info(c.x, c.y, c.w, *tone, &text) + if c.inside { -1. } else { 2. };
                if let Some((label, url)) = link {
                    let r = cards::panel(ui, c, 36.);
                    cards::web_link(ui, r.x + 48., r.cy(), t(*label), url);
                }
                return None;
            }
            Kind::Legend(entries) => {
                ui.label = Default::default();
                let mut text = title.to_string();
                for (n, (code, what)) in entries.iter().enumerate() {
                    text.push_str(if n == 0 && title.is_empty() { "" } else { "\n" });
                    text.push_str(&format!("{code} – {}", t(*what)));
                }
                c.y += ui.info(c.x, c.y, c.w, crate::ui::widgets::Tone::Info, &text) + 2.;
                return None;
            }
            Kind::Faq(from) => {
                let mut text = title.replace("**", "").replace(['\r', '\t'], "").trim_end().to_string();
                if let Some((key, default)) = from {
                    let mut h = p.hotkey(key, *default);
                    h.shift = !h.shift;
                    text = text.replace("{0}", &crate::ui::hotkey::describe(h));
                }
                let indent = if c.inside { 58. } else { PAD };
                let height = ui.paragraph_height(&text, BODY, c.w - indent - PAD);
                let r = cards::panel(ui, c, height + 24.);
                ui.paragraph(&text, BODY, r.x + indent, r.y + 12., r.w - indent - PAD, ui.th.ink2);
                return None;
            }
            Kind::Link(url) => {
                let r = cards::panel(ui, c, 40.);
                cards::web_link(ui, r.x + if c.inside { 58. } else { PAD }, r.cy(), title, url);
                return None;
            }
            Kind::Open(which, button) if button.0.is_empty() => {
                let what = Card { desc, enabled, ..Card::new(title) };
                if cards::action_card(ui, id, c, &what, '\u{E8A7}') {
                    open_window(*which, &self.data.store.root, self.data.private, self.host);
                }
                return None;
            }
            Kind::Sets(options) => return self.sets(ui, c, i, page, f, options, enabled, expand),
            Kind::JumpPreview => {
                jump_preview::show(ui, c, &doc, title);
                return None;
            }
            Kind::Location => {
                self.location(ui, c, i, page, enabled);
                return None;
            }
            Kind::KeptClipboard => {
                self.kept_clipboard(ui, c, title, desc, enabled);
                return None;
            }
            Kind::Model => {
                self.ai_model(ui, c, i, f, enabled);
                return None;
            }
            Kind::Timeline => {
                self.timeline(ui, c, i);
                return None;
            }
            Kind::LocationWarning => {
                self.location_warning(ui, c, i);
                return None;
            }
            Kind::ColorFormats => {
                self.color_formats(ui, c, i, enabled);
                return None;
            }
            Kind::Sizes => {
                self.sizes(ui, c, i, page, enabled);
                return None;
            }
            _ => {}
        }
        let formats;
        let languages;
        let mut microphones = vec![];
        let mut names: Vec<&str> = Vec::new();
        let control = match &f.kind {
            Kind::Switch(_) => cards::switch_width(ui),
            Kind::Number { .. } | Kind::Seconds { .. } | Kind::Slider { .. } | Kind::Text | Kind::Size { .. } => WIDE,
            Kind::Clock(_) | Kind::Date | Kind::Time => 140.,
            Kind::Pair(_) => 300.,
            Kind::Choice { options, .. } => {
                names = options.iter().map(|o| t(*o)).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Flag { options, .. } => {
                names = options.iter().map(|o| t(*o)).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Numbers { options, .. } => {
                names = options.iter().map(|o| t(o.1)).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Words { options, .. } => {
                names = options.iter().map(|o| t(o.1)).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Values { options, .. } => {
                names = options.iter().map(|o| t(o.1)).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Highlight => {
                names = vec![res("HighlightMode_Spotlight_Mode.Content"), res("HighlightMode_Circle_Highlight_Mode.Content"), res("HighlightMode_Ripple_Mode.Content")];
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::CopiedFormat => {
                formats = crate::modules::color_formats(&p);
                names = formats.iter().filter(|f| f.shown).map(|f| f.name.as_str()).collect();
                WIDE
            }
            Kind::OcrLanguage => {
                languages = special::ocr_languages();
                names = languages.iter().map(String::as_str).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Microphone => {
                microphones = special::microphones();
                names = std::iter::once(res("ZoomIt_Record_Microphones_Default_Name")).chain(microphones.iter().map(|m| m.0.as_str())).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Color { alpha, .. } => Ui::color_width(*alpha),
            Kind::Keys(default) => {
                let h = p.hotkey(f.key, *default);
                ui.hotkey_width(h).max(150.)
            }
            Kind::Action(_) => {
                let h = p.hotkey(f.key, Default::default());
                ui.hotkey_width(h).max(150.) + cards::switch_width(ui) + 12.
            }
            Kind::Open(_, button) => ui.button_width(t(*button), None).max(120.),
            Kind::Signal(_, button) => ui.button_width(t(*button), None).max(120.),
            Kind::Font(button) => ui.button_width(t(*button), None).max(100.),
            Kind::File(button) => ui.button_width(t(*button), None).max(100.),
            Kind::Background(options) => {
                names = options.iter().map(|o| t(*o)).collect();
                ui.dropdown_width(&names).max(WIDE)
            }
            Kind::Folder(button) => ui.button_width(t(*button), None).max(100.),
            _ => 0.,
        };
        // A folder's card says which one it is.
        let path;
        let desc = match &f.kind {
            Kind::Folder(_) => {
                path = p.str(f.key).filter(|s| !s.is_empty()).map_or_else(
                    // The folders that are used while none is chosen.
                    || match page.key {
                        "NewPlus" => self.data.store.root.join(page.key).join("Templates").display().to_string(),
                        "Hosts" => std::env::var("SystemRoot").map(|r| format!(r"{r}\System32\drivers\etc")).unwrap_or_default(),
                        _ => desc.to_string(),
                    },
                    String::from,
                );
                path.as_str()
            }
            Kind::File(_) | Kind::Font(_) => p.str(f.key).unwrap_or(""),
            _ => desc,
        };
        let (at, open) = place(ui, c, expand, &Card { desc, control, enabled, ..Card::new(title) });
        let new = match &f.kind {
            Kind::Switch(default) => {
                let v = p.bool(f.key, *default);
                let hit = cards::switch(ui, id, at, v, enabled);
                // Turned off, it offers to erase what it kept.
                if hit && v && f.key == crate::modules::advanced_paste::keep::KEY && crate::modules::advanced_paste::keep::path(&self.data.store.root).exists() {
                    self.show(ui, special::Dialog::ForgetClipboard);
                }
                hit.then(|| json!(!v))
            }
            Kind::Number { default, min, max } => {
                // Two cards may write one property: `key#card`.
                let v = p.int(f.key.split('#').next().unwrap_or(f.key), *default, *min..=*max);
                let step = if *max >= 5000 { 100. } else if *max >= 1000 { 10. } else { 1. };
                ui.number(id, at, v as f64, Span { min: *min as f64, max: *max as f64, step }, enabled).map(|v| json!(v.round() as i64))
            }
            Kind::Seconds { default, min, max } => {
                let v = p.int(f.key, default * 1000, min * 1000..=max * 1000);
                ui.number(id, at, v as f64 / 1000., Span { min: *min as f64, max: *max as f64, step: 1. }, enabled).map(|v| json!((v * 1000.).round() as i64))
            }
            Kind::Pair(two) => {
                for (n, g) in two.iter().enumerate() {
                    let Kind::Number { default, min, max } = g.kind else { continue };
                    let name = t(g.title);
                    let w = ui.measure(name, CAPTION).min(at.w / 2. - 90.);
                    let x = at.x + n as f32 * (at.w / 2. + 4.);
                    let ink = if enabled { ui.th.ink2 } else { ui.th.ink3 };
                    ui.say(name, CAPTION, x, at.cy(), w + 1., ink);
                    ui.label = (name.to_string(), title.to_string());
                    // Light Switch keeps the offsets within the day.
                    let v = p.int(g.key, default, min..=max);
                    let (min, max) = if page.key == "LightSwitch" { light_switch::offset_range(&p, n) } else { (min, max) };
                    let r = rect(x + w + 8., at.y, at.w / 2. - 12. - w, at.h);
                    if let Some(new) = ui.number(ui.id(g.key), r, v as f64, Span { min: min as f64, max: max as f64, step: 1. }, enabled) {
                        self.data.save(page, g.key, json!(new.round() as i64));
                    }
                }
                None
            }
            Kind::Clock(default) => {
                let v = p.int(f.key, *default, 0..=1439);
                let shown = format!("{:02}:{:02}", v / 60, v % 60);
                match ui.text_box(id, at, &shown, BoxOpts { enabled, ..Default::default() }) {
                    Typed::Done(s) => special::minutes(&s).map(|m| json!(m)),
                    _ => None,
                }
            }
            Kind::Date | Kind::Time => {
                let date = matches!(f.kind, Kind::Date);
                // Both boxes write the one property.
                let key = f.key.split('#').next().unwrap_or(f.key);
                let (day, hour) = special::local_moment(p.str(key));
                let shown = if date { &day } else { &hour };
                match ui.text_box(id, at, shown, BoxOpts { enabled, ..Default::default() }) {
                    Typed::Done(s) if s.trim() != shown => {
                        let new = if date { special::moment(&s, &hour) } else { special::moment(&day, &s) };
                        if let Some(v) = new {
                            self.data.save(page, key, json!(v));
                        }
                        ui.reset_text(id);
                        None
                    }
                    _ => None,
                }
            }
            Kind::Slider { default, min, max, step } => {
                let v = (p.float(f.key, *default as f32) as f64).clamp(*min, *max);
                let v = (v * 100.).round() / 100.;
                ui.say(&v.to_string(), CAPTION, at.x, at.cy(), 36., ui.th.ink2);
                let rail = rect(at.x + 40., at.y, at.w - 40., at.h);
                ui.slider(id, rail, v, Span { min: *min, max: *max, step: *step }, enabled).map(|v| if step.fract() == 0. { json!(v.round() as i64) } else { json!((v * 100.).round() / 100.) })
            }
            Kind::Choice { default, .. } => {
                let v = p.int(f.key, *default, 0..=names.len() as i32 - 1);
                ui.dropdown(id, at, &names, Some(v as usize), enabled).map(|n| json!(n))
            }
            Kind::Flag { default, first, .. } => {
                let v = p.bool(f.key, *default);
                ui.dropdown(id, at, &names, Some((v != *first) as usize), enabled).map(|n| json!((n == 0) == *first))
            }
            Kind::Numbers { default, options } => {
                let v = p.int(f.key, *default, 0..=i32::MAX);
                ui.dropdown(id, at, &names, options.iter().position(|o| o.0 == v), enabled).map(|n| json!(options[n].0))
            }
            Kind::Words { default, options } => {
                let v = p.str(f.key).unwrap_or(default);
                ui.dropdown(id, at, &names, options.iter().position(|o| o.0.eq_ignore_ascii_case(v)), enabled).map(|n| json!(options[n].0))
            }
            Kind::Values { default, options } => {
                let v = p.int(f.key, *default, 0..=255);
                ui.dropdown(id, at, &names, options.iter().position(|o| o.0 == v), enabled).map(|n| json!(options[n].0))
            }
            Kind::Highlight => {
                let now = if p.bool("spotlight_mode", false) { 0 } else if p.bool("ripple_mode", true) { 2 } else { 1 };
                if let Some(n) = ui.dropdown(id, at, &names, Some(now), enabled) {
                    self.data.save(page, "spotlight_mode", json!(n == 0));
                    self.data.save(page, "ripple_mode", json!(n == 2));
                }
                None
            }
            Kind::CopiedFormat => {
                let v = p.str(f.key).unwrap_or("HEX");
                ui.dropdown(id, at, &names, names.iter().position(|o| *o == v), enabled).map(|n| json!(names[n]))
            }
            Kind::OcrLanguage => {
                // Without a saved one, the language of the keyboard is used.
                let keyboard = crate::ocr::input_language().map(|l| l.name).unwrap_or_default();
                let v = p.str(f.key).filter(|s| !s.is_empty()).unwrap_or(&keyboard);
                ui.dropdown(id, at, &names, names.iter().position(|o| *o == v), enabled).map(|n| json!(names[n]))
            }
            Kind::Microphone => {
                let v = p.str(f.key).unwrap_or("");
                let now = microphones.iter().position(|m| m.1 == v).map_or(0, |n| n + 1);
                ui.dropdown(id, at, &names, Some(now), enabled).map(|n| json!(n.checked_sub(1).map_or("", |n| &microphones[n].1)))
            }
            Kind::Size { width, height } => {
                let side = |k: &str, d: i32| doc["properties"][f.key][k].as_i64().map_or(d, |v| v as i32);
                let mut size = [side("width", *width), side("height", *height)];
                let mut changed = false;
                for (n, (v, name)) in size.iter_mut().zip([res("MouseUtils_MouseJump_ThumbnailSize_Edit_Width.Header"), res("MouseUtils_MouseJump_ThumbnailSize_Edit_Height.Header")]).enumerate() {
                    let r = rect(at.x + n as f32 * (at.w / 2. + 2.), at.y, at.w / 2. - 2., at.h);
                    ui.label = (name.to_string(), title.to_string());
                    if let Some(new) = ui.number(ui.id(n), r, *v as f64, Span { min: 120., max: 16384., step: 10. }, enabled) {
                        (*v, changed) = (new.round() as i32, true);
                    }
                }
                changed.then(|| json!({"width": size[0], "height": size[1]}))
            }
            Kind::Color { default, alpha } => {
                let v = p.color(f.key, default);
                ui.color(id, at, v, *alpha, enabled).map(|c| json!(hex(c, *alpha)))
            }
            Kind::Keys(default) => {
                let v = p.hotkey(f.key, *default);
                let data = &self.data;
                ui.hotkey(id, at, v, crate::settings::below_esc(*default, *default), enabled, &|h| data.clash(h, i, f.key)).map(model::hotkey)
            }
            Kind::Action(shown) => {
                let on = p.bool(shown, false);
                let sw = cards::switch_width(ui);
                let v = p.hotkey(f.key, Default::default());
                let data = &self.data;
                let keys = rect(at.x, at.y, at.w - sw - 12., at.h);
                if let Some(h) = ui.hotkey(id, keys, v, Default::default(), enabled && on, &|h| data.clash(h, i, f.key)) {
                    self.data.save(page, f.key, model::hotkey(h));
                }
                ui.label = (title.to_string(), desc.to_string());
                if cards::switch(ui, ui.id("shown"), rect(at.right() - sw, at.y, sw, at.h), on, enabled) {
                    self.data.save(page, shown, json!(!on));
                }
                None
            }
            Kind::Text => {
                let value = p.str(f.key).unwrap_or("").to_string();
                let typed = ui.text_box(id, at, &value, BoxOpts { mono: true, enabled, ..Default::default() });
                self.typed(typed, i, f);
                None
            }
            Kind::Open(which, button) => {
                if ui.button(id, at, t(*button), None, Button::Standard, enabled) {
                    open_window(*which, &self.data.store.root, self.data.private, self.host);
                }
                None
            }
            Kind::Signal(name, button) => {
                if ui.button(id, at, t(*button), None, Button::Standard, enabled) {
                    panel::signal(name, self.data.private);
                }
                None
            }
            Kind::Background(_) => {
                let now = if !p.bool("BreakShowBackgroundFile", false) { 0 } else if p.bool("BreakShowDesktop", true) { 1 } else { 2 };
                if let Some(n) = ui.dropdown(id, at, &names, Some(now), enabled) {
                    self.data.save(page, "BreakShowBackgroundFile", json!(n != 0));
                    if n != 0 {
                        self.data.save(page, "BreakShowDesktop", json!(n == 1));
                    }
                }
                None
            }
            Kind::File(button) => {
                if ui.button(id, at, t(*button), None, Button::Standard, enabled) {
                    self.picking = Some((general::pick(owner(), false), i, f.key));
                }
                None
            }
            Kind::Font(button) => {
                if ui.button(id, at, t(*button), None, Button::Standard, enabled) {
                    self.fonting = Some(special::pick_font(owner(), self.data.zoomit_font()));
                }
                None
            }
            Kind::Folder(button) => {
                if ui.button(id, at, t(*button), None, Button::Standard, enabled) {
                    self.picking = Some((general::pick(owner(), true), i, f.key));
                }
                None
            }
            _ => None,
        };
        if let Some(v) = new {
            self.data.save(page, f.key.split('#').next().unwrap_or(f.key), v);
        }
        open
    }

    /// Saves the folder that was chosen, if it has arrived.
    pub(super) fn picked(&mut self) {
        if let Some(font) = self.fonting.as_ref().and_then(|from| from.try_recv().ok()) {
            self.fonting = None;
            if let Some(page) = pages::of("ZoomIt") {
                self.data.save(page, "Font", json!(font));
            }
        }
        let Some((from, i, key)) = &self.picking else { return };
        let (i, key) = (*i, *key);
        if let Ok(path) = from.try_recv() {
            self.picking = None;
            if let Some(page) = pages::of(ALL[i].key) {
                self.data.save(page, key, json!(path.to_string_lossy()));
            }
        }
    }

    /// Saved when the box is left, so half-typed text never takes effect.
    pub(super) fn typed(&mut self, typed: Typed, i: usize, f: &'static Field) {
        match typed {
            Typed::No => {}
            Typed::Changed(s) => self.pending = Some((i, f, s)),
            Typed::Done(s) => {
                self.pending = Some((i, f, s));
                self.flush();
            }
        }
    }
}

fn owner() -> isize {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() }.0 as isize
}

fn hex(c: Argb, alpha: bool) -> String {
    if alpha { format!("#{:02X}{:02X}{:02X}{:02X}", c.a, c.r, c.g, c.b) } else { format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b) }
}
