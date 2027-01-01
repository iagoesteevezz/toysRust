//! What `PowerDisplayPage.xaml` has besides plain settings: the warnings, the custom names of VCP
//! values, the profiles and the monitors. Light Switch's choice of profiles is here too.
use super::{cards::{Art, Card, Col}, special::Dialog, *};
use crate::{
    lang::res,
    power_display::{caps, data::{self, Profile, ProfileMonitor, Settings as Options}, process},
    ui::widgets::{Kind as Button, Tone},
};
use std::path::Path;

/// What turning something on can break.
#[derive(Clone, Copy, PartialEq)]
pub enum Warn {
    Module,
    MaxCompat,
    ColorTemperature,
    InputSource,
    PowerState,
}

pub enum Form {
    /// The place of the monitor, when it is one of its controls.
    Warning(Warn, usize),
    DeleteProfile(u64, String),
    DeleteMapping(usize),
    Mapping(Mapping),
    Profile(Editor),
}

pub struct Mapping {
    pub index: Option<usize>,
    pub code: u8,
    /// Chosen in the list; 0 while none is.
    pub value: u32,
    /// Typed instead of chosen.
    pub custom: Option<String>,
    pub name: String,
    pub all: bool,
    pub monitor: Option<String>,
}

impl Mapping {
    fn value(&self) -> Option<u32> {
        match &self.custom {
            Some(text) => {
                let text = text.trim();
                let n = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")).map_or_else(|| text.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok());
                n.filter(|v| (1..=0xFF).contains(v))
            }
            None => (self.value > 0).then_some(self.value),
        }
    }
    fn complete(&self) -> bool {
        self.value().is_some() && !self.name.trim().is_empty() && (self.all || self.monitor.is_some())
    }
}

/// One monitor in the profile editor.
pub struct Row {
    pub id: String,
    pub name: String,
    pub include: bool,
    /// Brightness, contrast and volume: whether each is saved, its level, and whether it can be.
    pub levels: [(bool, i32, bool); 3],
    pub color: Option<u32>,
    pub colors: Vec<u32>,
}

pub struct Editor {
    /// 0 for a new one.
    pub id: u64,
    pub name: String,
    pub rows: Vec<Row>,
    /// What was saved for monitors that are not here now.
    pub kept: Vec<ProfileMonitor>,
}

impl Editor {
    fn new(profile: Profile, monitors: &[Value]) -> Self {
        let mut kept = profile.monitors;
        let rows = monitors
            .iter()
            .filter(|m| m["isHidden"].as_bool() != Some(true))
            .filter_map(|m| {
                let id = m["id"].as_str()?.to_string();
                let saved = kept.iter().position(|p| data::same_id(&p.id, &id)).map(|i| kept.remove(i));
                let level = |key: &str, saved: Option<Option<i32>>, supported: bool| {
                    let saved = saved.flatten();
                    (saved.is_some(), saved.unwrap_or(m[key].as_i64().unwrap_or(50) as i32), supported || saved.is_some())
                };
                let has = |key: &str| m[key].as_bool() == Some(true);
                let s = saved.as_ref();
                Some(Row {
                    name: format!("{} {}", m["name"].as_str().unwrap_or(""), m["monitorNumber"].as_u64().unwrap_or(0)),
                    include: s.is_some(),
                    levels: [
                        level("currentBrightness", s.map(|p| p.brightness), true),
                        level("contrast", s.map(|p| p.contrast), has("supportsContrast")),
                        level("volume", s.map(|p| p.volume), has("supportsVolume")),
                    ],
                    color: s.and_then(|p| p.color_temperature),
                    colors: values_of(m, caps::COLOR_PRESET),
                    id,
                })
            })
            .collect();
        Self { id: profile.id, name: profile.name, rows, kept }
    }

    /// What would be saved.
    fn profile(&self) -> Profile {
        let mine = self.rows.iter().filter(|r| r.include).map(|r| {
            let level = |k: usize| r.levels[k].0.then_some(r.levels[k].1);
            ProfileMonitor { id: r.id.clone(), brightness: level(0), contrast: level(1), volume: level(2), color_temperature: r.color }
        });
        let monitors = self.kept.iter().cloned().chain(mine).filter(|m| m.brightness.is_some() || m.contrast.is_some() || m.volume.is_some() || m.color_temperature.is_some()).collect();
        Profile { id: self.id, name: self.name.trim().to_string(), monitors }
    }

    fn complete(&self) -> bool {
        !self.name.trim().is_empty() && !self.profile().monitors.is_empty()
    }
}

/// The values a monitor's settings entry lists for a code.
fn values_of(monitor: &Value, code: u8) -> Vec<u32> {
    let code = format!("0x{code:02X}");
    let formatted = monitor["vcpCodesFormatted"].as_array().into_iter().flatten().find(|c| c["code"].as_str().is_some_and(|c| c.eq_ignore_ascii_case(&code)));
    formatted
        .and_then(|c| c["valueList"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| u32::from_str_radix(v["value"].as_str()?.trim_start_matches("0x"), 16).ok())
        .collect()
}

/// PowerToys' text for the diagnostics of a monitor.
fn diagnostics(m: &Value) -> String {
    let mut out = serde_json::to_string_pretty(m).unwrap_or_default();
    out.push('\n');
    out
}

fn codes_text(m: &Value) -> Vec<String> {
    m["vcpCodesFormatted"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let title = c["title"].as_str().unwrap_or_default();
            match c["values"].as_str().filter(|v| !v.is_empty()) {
                Some(values) => format!("{title}: {values}"),
                None => title.to_string(),
            }
        })
        .collect()
}

fn code_title(code: u8) -> String {
    let name = match code {
        caps::COLOR_PRESET => res("PowerDisplay_VcpCode_Name_0x14"),
        caps::INPUT_SOURCE => res("PowerDisplay_VcpCode_Name_0x60"),
        _ => caps::code_name(code),
    };
    format!("{name} (0x{code:02X})")
}

fn warning(kind: Warn) -> (&'static str, &'static str) {
    match kind {
        Warn::Module => (res("PowerDisplay_Warning_EnableModule_InfoBar"), res("PowerDisplay_Warning_EnableModule_Body")),
        Warn::MaxCompat => (res("PowerDisplay_Warning_MaxCompatibility_InfoBar"), res("PowerDisplay_Warning_MaxCompatibility_Body")),
        Warn::ColorTemperature => (res("PowerDisplay_Warning_ColorTemperature_InfoBar"), res("PowerDisplay_Warning_ColorTemperature_Body")),
        Warn::InputSource => (res("PowerDisplay_Warning_InputSource_InfoBar"), res("PowerDisplay_Warning_InputSource_Body")),
        Warn::PowerState => (res("PowerDisplay_Warning_PowerState_InfoBar"), res("PowerDisplay_Warning_PowerState_Body")),
    }
}

/// A button with only a glyph, named for assistive programs and on hover.
fn glyph(ui: &mut Ui, id: Id, r: Rect, g: char, name: &str, enabled: bool) -> bool {
    ui.label = (name.to_string(), String::new());
    let pressed = ui.button(id, r, "", Some(g), Button::Subtle, enabled);
    ui.tip(id, name);
    ui.label = Default::default();
    pressed
}

/// The expander with this key; its rows are laid out while it is open.
fn expander(ui: &mut Ui, c: &mut Col, opened: &mut std::collections::HashMap<(usize, &'static str), bool>, key: (usize, &'static str), what: Card) -> (Rect, bool) {
    let open = opened.get(&key).copied().unwrap_or(false);
    let (at, now) = cards::expander(ui, ui.id("expander"), c, what, open);
    opened.insert(key, now);
    (at, now)
}

/// Keys of expanders must be `'static`: monitors are told apart by their place.
const MONITOR: [&str; 8] = ["monitor0", "monitor1", "monitor2", "monitor3", "monitor4", "monitor5", "monitor6", "monitor7"];

impl Settings {
    fn options(&self, i: usize) -> Options {
        Options::read(&self.data.docs[i])
    }

    fn root(&self) -> &Path {
        &self.data.store.root
    }

    fn put(&mut self, key: &str, v: Value) {
        let r = data::save_property(self.root(), key, v);
        self.data.done(r);
    }

    pub(super) fn power_warn(&mut self, ui: &mut Ui, kind: Warn, monitor: usize) {
        self.show(ui, Dialog::Power(Form::Warning(kind, monitor)));
    }

    /// PowerToys' page after a crash: nothing else until the user has read why it was turned off.
    pub(super) fn power_crash(&mut self, ui: &mut Ui, c: &mut Col) -> bool {
        let flag = data::crash_flag(self.root());
        if !flag.exists() {
            return false;
        }
        ui.label = Default::default();
        let text = format!("{} {}", res("PowerDisplay_CrashDetectedInfoBar.Title"), res("PowerDisplay_CrashDetectedInfoBar.Message"));
        c.y += ui.info(c.x, c.y, c.w, Tone::Bad, &text) + 4.;
        let label = res("PowerDisplay_CrashDetected_IgnoreButton.Content");
        let w = ui.button_width(label, None).max(100.);
        if ui.button(ui.id("ignore"), rect(c.x, c.y, w, ROW), label, None, Button::Standard, true) {
            log_err("remove the crash flag", std::fs::remove_file(flag));
        }
        c.y += ROW + 8.;
        true
    }

    /// Below the plain settings: compatibility, names of values, profiles and monitors.
    pub(super) fn power_display(&mut self, ui: &mut Ui, c: &mut Col, i: usize) {
        let enabled = self.data.enabled(i);
        let options = self.options(i);

        cards::group(ui, c, res("PowerDisplay_AdvancedSettings.Header"));
        let what = Card { art: Art::Glyph('\u{E7B5}'), desc: res("PowerDisplay_MaxCompatibilityMode.Description"), enabled, control: cards::switch_width(ui), ..Card::new(res("PowerDisplay_MaxCompatibilityMode.Header")) };
        let at = cards::card(ui, c, &what);
        if cards::switch(ui, ui.id("compat"), at, options.max_compat, enabled) {
            if options.max_compat {
                self.put("max_compatibility_mode", json!(false));
            } else {
                self.power_warn(ui, Warn::MaxCompat, 0);
            }
        }
        ui.label = Default::default();

        self.power_mappings(ui, c, i, &options, enabled);
        self.power_profiles(ui, c, i, &options, enabled);
        self.power_monitors(ui, c, i, &options, enabled);
    }

    fn power_mappings(&mut self, ui: &mut Ui, c: &mut Col, i: usize, options: &Options, enabled: bool) {
        cards::group(ui, c, res("PowerDisplay_CustomVcpMappings_GroupSettings.Header"));
        let add = res("PowerDisplay_AddCustomMapping_Text.Text");
        let width = ui.button_width(add, Some('\u{E710}'));
        let what = Card { art: Art::Glyph('\u{E70F}'), desc: res("PowerDisplay_CustomVcpMappings.Description"), control: width, enabled, ..Card::new(res("PowerDisplay_CustomVcpMappings.Header")) };
        let (at, open) = expander(ui, c, &mut self.opened, (i, "mappings"), what);
        ui.label = Default::default();
        if ui.button(ui.id("add-mapping"), at, add, Some('\u{E710}'), Button::Standard, enabled) {
            self.show(ui, Dialog::Power(Form::Mapping(Mapping { index: None, code: caps::COLOR_PRESET, value: 0, custom: None, name: String::new(), all: true, monitor: None })));
        }
        if !open {
            return;
        }
        for (n, m) in options.mappings.iter().enumerate() {
            let code = m["vcpCode"].as_u64().unwrap_or(0) as u8;
            let value = m["value"].as_u64().unwrap_or(0) as u32;
            let name = m["customName"].as_str().unwrap_or("");
            let target = m["targetMonitorId"].as_str().filter(|_| m["applyToAll"].as_bool() == Some(false));
            let target = target.map(|t| options.entry(t).and_then(|e| e["name"].as_str()).unwrap_or(t).to_string());
            let summary = format!("0x{value:02X} → {name}{}", target.map_or_else(String::new, |t| format!(" ({t})")));
            let header = code_title(code);
            let what = Card { desc: &header, control: 72., enabled, ..Card::new(&summary) };
            let at = cards::card(ui, c, &what);
            if glyph(ui, ui.id(("edit", n)), rect(at.x, at.y, 32., ROW), '\u{E70F}', res("PowerDisplay_EditCustomMapping_Button.ToolTipService.ToolTip"), enabled) {
                let offered = self.offered(options, code).contains(&value);
                let form = Mapping { index: Some(n), code, value, custom: (!offered).then(|| format!("0x{value:02X}")), name: name.into(), all: m["applyToAll"].as_bool().unwrap_or(true), monitor: m["targetMonitorId"].as_str().filter(|s| !s.is_empty()).map(String::from) };
                self.show(ui, Dialog::Power(Form::Mapping(form)));
            }
            if glyph(ui, ui.id(("delete", n)), rect(at.x + 40., at.y, 32., ROW), '\u{E74D}', res("PowerDisplay_DeleteCustomMapping_Button.ToolTipService.ToolTip"), enabled) {
                self.show(ui, Dialog::Power(Form::DeleteMapping(n)));
            }
        }
        cards::close(c);
    }

    /// The values the monitors offer for a code.
    fn offered(&self, options: &Options, code: u8) -> Vec<u32> {
        let mut all: Vec<u32> = options.monitors.iter().flat_map(|m| values_of(m, code)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    fn power_profiles(&mut self, ui: &mut Ui, c: &mut Col, i: usize, options: &Options, enabled: bool) {
        cards::group(ui, c, res("PowerDisplay_Profiles_GroupSettings.Header"));
        let profiles = data::load_profiles(self.root());
        let add = res("PowerDisplay_AddProfile_Text.Text");
        let width = ui.button_width(add, Some('\u{E710}'));
        let what = Card { art: Art::Glyph('\u{E8B7}'), desc: res("PowerDisplay_QuickProfiles.Description"), control: width, enabled, ..Card::new(res("PowerDisplay_QuickProfiles.Header")) };
        let (at, open) = expander(ui, c, &mut self.opened, (i, "profiles"), what);
        ui.label = Default::default();
        let can_add = enabled && !options.monitors.is_empty();
        if ui.button(ui.id("add-profile"), at, add, Some('\u{E710}'), Button::Standard, can_add) {
            let base = res("PowerDisplay_Profile_DefaultBaseName");
            let name = (1..).map(|n| format!("{base} {n}")).find(|name| !profiles.iter().any(|p| p.name.eq_ignore_ascii_case(name))).unwrap_or_default();
            let form = Editor::new(Profile { id: 0, name, monitors: vec![] }, &options.monitors);
            self.show(ui, Dialog::Power(Form::Profile(form)));
        }
        if !open {
            return;
        }
        for (n, p) in profiles.iter().enumerate() {
            ui.scope(("profile", p.id), |ui| {
                let apply = res("PowerDisplay_Profile_ApplyButton.Content");
                let apply_w = ui.button_width(apply, None).max(72.);
                let what = Card { control: apply_w + 40., enabled, ..Card::new(&p.name) };
                let at = cards::card(ui, c, &what);
                ui.label = (format!("{}: {apply}", p.name), String::new());
                if ui.button(ui.id("apply"), rect(at.x, at.y, apply_w, ROW), apply, None, Button::Standard, enabled) {
                    process::send(self.data.private, &format!("apply {}", p.id));
                }
                let items = [
                    (res("PowerDisplay_Profile_EditMenuItem.Text"), true),
                    (res("MoveUp.Text"), n > 0),
                    (res("MoveDown.Text"), n + 1 < profiles.len()),
                    (res("PowerDisplay_Profile_DeleteMenuItem.Text"), true),
                ];
                let more = format!("{}: {}", p.name, res("PowerDisplay_Profile_MoreButton.ToolTipService.ToolTip"));
                match ui.more(ui.id("more"), rect(at.right() - 32., at.y, 32., ROW), &more, &items, enabled) {
                    Some(0) => {
                        let form = Editor::new(p.clone(), &options.monitors);
                        self.show(ui, Dialog::Power(Form::Profile(form)));
                    }
                    Some(1) => {
                        let r = data::move_profile(self.root(), p.id, -1);
                        self.data.done(r);
                    }
                    Some(2) => {
                        let r = data::move_profile(self.root(), p.id, 1);
                        self.data.done(r);
                    }
                    Some(3) => self.show(ui, Dialog::Power(Form::DeleteProfile(p.id, p.name.clone()))),
                    _ => {}
                }
                ui.label = Default::default();
            });
        }
        cards::close(c);
    }

    fn power_monitors(&mut self, ui: &mut Ui, c: &mut Col, i: usize, options: &Options, enabled: bool) {
        cards::group(ui, c, res("PowerDisplay_Monitors.Header"));
        if options.monitors.is_empty() {
            ui.label = Default::default();
            c.y += ui.paragraph(res("PowerDisplay_NoMonitorsDetected.Text"), BODY, c.x + 1., c.y, c.w, ui.th.ink2) + 8.;
            return;
        }
        for (n, m) in options.monitors.iter().enumerate().take(MONITOR.len()) {
            ui.scope(MONITOR[n], |ui| self.power_monitor(ui, c, i, n, m, enabled));
        }
    }

    fn power_monitor(&mut self, ui: &mut Ui, c: &mut Col, i: usize, n: usize, m: &Value, enabled: bool) {
        let has = |key: &str| m[key].as_bool() == Some(true);
        let method = m["communicationMethod"].as_str().unwrap_or("");
        let title = format!("{} {}", m["name"].as_str().unwrap_or(""), m["monitorNumber"].as_u64().unwrap_or(0));
        let art = Art::Glyph(if method == "WMI" { '\u{E7F8}' } else { '\u{E7F4}' });
        let what = Card { art, desc: method, enabled, ..Card::new(&title) };
        let (_, open) = expander(ui, c, &mut self.opened, (i, MONITOR[n]), what);
        ui.label = Default::default();
        if !open {
            return;
        }
        if method == "WMI" {
            let text = format!("{} {}", res("PowerDisplay_Monitor_CapabilitiesWarning.Title"), res("PowerDisplay_Monitor_CapabilitiesWarning.Message"));
            if m["capabilitiesRaw"].as_str().unwrap_or("").is_empty() {
                c.y += ui.info(c.x, c.y, c.w, Tone::Info, &text) - 1.;
            }
        }
        // (property, label, whether the monitor can, what warns before turning it on)
        let rows = [
            ("enableContrast", res("PowerDisplay_Monitor_EnableContrast.Content"), has("supportsContrast"), None),
            ("enableVolume", res("PowerDisplay_Monitor_EnableVolume.Content"), has("supportsVolume"), None),
            ("enableInputSource", res("PowerDisplay_Monitor_EnableInputSource.Content"), has("supportsInputSource"), Some(Warn::InputSource)),
            ("enableRotation", res("PowerDisplay_Monitor_EnableRotation.Content"), true, None),
            ("enableRefreshRate", res("PowerDisplay_Monitor_EnableRefreshRate.Content"), has("supportsRefreshRate"), None),
            ("enableColorTemperature", res("PowerDisplay_Monitor_EnableColorTemperature.Content"), has("supportsColorTemperature"), Some(Warn::ColorTemperature)),
            ("enablePowerState", res("PowerDisplay_Monitor_EnablePowerState.Content"), has("supportsPowerState"), Some(Warn::PowerState)),
            ("isHidden", res("PowerDisplay_Monitor_HideMonitor.Content"), true, None),
        ];
        for (key, label, can, warn) in rows {
            let on = has(key);
            if cards::check(ui, ui.id(key), c, label, "", on, enabled && can) {
                match warn {
                    Some(kind) if !on => self.power_warn(ui, kind, n),
                    _ => self.power_set(i, n, key, !on),
                }
            }
        }
        let copy = res("PowerDisplay_Monitor_Diagnostics_CopyText.Text");
        let width = ui.button_width(copy, Some('\u{E8C8}'));
        let what = Card { desc: res("PowerDisplay_Monitor_Diagnostics.Description"), control: width, ..Card::new(res("PowerDisplay_Monitor_Diagnostics.Header")) };
        let at = cards::card(ui, c, &what);
        if ui.button(ui.id("diagnostics"), at, copy, Some('\u{E8C8}'), Button::Standard, true) {
            crate::sys::set_clipboard(&diagnostics(m));
        }
        ui.label = Default::default();
        let codes = codes_text(m);
        if !codes.is_empty() {
            let copy = res("PowerDisplay_Monitor_VcpCodes_CopyText.Text");
            let width = ui.button_width(copy, Some('\u{E8C8}'));
            let what = Card { desc: res("PowerDisplay_Monitor_VcpCapabilities.Description"), control: width + 40., ..Card::new(res("PowerDisplay_Monitor_VcpCapabilities.Header")) };
            let at = cards::card(ui, c, &what);
            let details = self.opened.get(&(usize::MAX, MONITOR[n])).copied().unwrap_or(false);
            if glyph(ui, ui.id("details"), rect(at.x, at.y, 32., ROW), '\u{E946}', res("PowerDisplay_Monitor_VcpDetails_Button.ToolTipService.ToolTip"), true) {
                self.opened.insert((usize::MAX, MONITOR[n]), !details);
            }
            if ui.button(ui.id("copy-codes"), rect(at.x + 40., at.y, width, ROW), copy, Some('\u{E8C8}'), Button::Standard, true) {
                crate::sys::set_clipboard(&codes.join("\r\n"));
            }
            ui.label = Default::default();
            if details {
                let text = format!("{}\n{}", res("PowerDisplay_Monitor_VcpCodes_Header.Text"), codes.join("\n"));
                let w = c.w - 58. - PAD;
                let height = ui.paragraph_height(&text, CAPTION, w);
                let r = cards::panel(ui, c, height + 24.);
                ui.paragraph(&text, CAPTION, r.x + 58., r.y + 12., w, ui.th.ink2);
            }
        }
        cards::close(c);
    }

    /// One property of the monitor at this place in the list.
    fn power_set(&mut self, i: usize, n: usize, key: &str, on: bool) {
        let mut list = self.options(i).monitors;
        if let Some(m) = list.get_mut(n) {
            m[key] = json!(on);
            self.put("monitors", Value::Array(list));
        }
    }

    /// Whichever of the page's dialogs is open.
    pub(super) fn power_dialogs(&mut self, ui: &mut Ui, i: usize) {
        let Some(Dialog::Power(form)) = &self.dialog else { return };
        let options = self.options(i);
        let cancel = res("PowerDisplay_Dialog_Cancel");
        match form {
            &Form::Warning(kind, monitor) => {
                let (bar, body) = warning(kind);
                let body = body.replace('\r', "");
                let w = 520f32.min(ui.size.0 - 32.) - 48.;
                let height = ui.paragraph_height(&body, BODY, w) + ui.paragraph_height(bar, BODY, w - 48.) + 80.;
                let buttons = [(res("PowerDisplay_Dialog_Enable"), Button::Accent, true), (cancel, Button::Standard, true)];
                let hit = self.dialog_of(ui, res("PowerDisplay_Warning_Title"), 520., height, &buttons, |ui, at, _| {
                    ui.label = Default::default();
                    let mut y = at.y + ui.info(at.x, at.y, at.w, Tone::Warn, bar) + 12.;
                    ui.scroll_area(ui.id("body"), rect(at.x, y, at.w, (at.bottom() - y - 28.).max(40.)), |ui, top| top + ui.paragraph(&body, BODY, at.x, top, at.w, ui.th.ink));
                    y = at.bottom() - 10.;
                    cards::web_link(ui, at.x, y, res("PowerDisplay_Warning_LearnMore"), super::catalog::docs!("monitor-safety-note"));
                });
                if hit == Some(0) {
                    match kind {
                        Warn::Module => self.data.set_enabled(i, true),
                        Warn::MaxCompat => self.put("max_compatibility_mode", json!(true)),
                        Warn::ColorTemperature => self.power_set(i, monitor, "enableColorTemperature", true),
                        Warn::InputSource => self.power_set(i, monitor, "enableInputSource", true),
                        Warn::PowerState => self.power_set(i, monitor, "enablePowerState", true),
                    }
                }
            }
            Form::DeleteProfile(id, name) => {
                let id = *id;
                let text = res("PowerDisplay_DeleteProfile_Content").replace("{0}", name);
                let buttons = [(res("PowerDisplay_DeleteProfile_PrimaryButton"), Button::Accent, true), (cancel, Button::Standard, true)];
                let hit = self.dialog_of(ui, res("PowerDisplay_DeleteProfile_Title"), 420., 48., &buttons, |ui, at, _| {
                    ui.paragraph(&text, BODY, at.x, at.y, at.w, ui.th.ink);
                });
                if hit == Some(0) {
                    let r = data::remove_profile(self.root(), id);
                    self.data.done(r);
                }
            }
            &Form::DeleteMapping(n) => {
                let buttons = [(res("PowerDisplay_DeleteProfile_PrimaryButton"), Button::Accent, true), (cancel, Button::Standard, true)];
                let hit = self.dialog_of(ui, res("PowerDisplay_CustomMapping_Delete_Title"), 420., 48., &buttons, |ui, at, _| {
                    ui.paragraph(res("PowerDisplay_CustomMapping_Delete_Message"), BODY, at.x, at.y, at.w, ui.th.ink);
                });
                let mut list = options.mappings;
                if hit == Some(0) && n < list.len() {
                    list.remove(n);
                    self.put("custom_vcp_mappings", Value::Array(list));
                }
            }
            Form::Mapping(form) => {
                let complete = form.complete();
                let offered = self.offered(&options, form.code);
                let buttons = [(res("PowerDisplay_Dialog_Save"), Button::Accent, complete), (cancel, Button::Standard, true)];
                let hit = self.dialog_of(ui, res("PowerDisplay_CustomMappingEditor_Title"), 440., 400., &buttons, |ui, at, form| {
                    if let Dialog::Power(Form::Mapping(form)) = form {
                        ui.scroll_area(ui.id("body"), at, |ui, top| mapping_body(ui, rect(at.x, top, at.w, at.h), form, &offered, &options.monitors));
                    }
                });
                if hit == Some(0)
                    && let Some(Dialog::Power(Form::Mapping(form))) = self.dialog.take()
                    && let Some(value) = form.value()
                {
                    let mut list = options.mappings;
                    let target = form.monitor.filter(|_| !form.all).unwrap_or_default();
                    let new = json!({"vcpCode": form.code, "value": value, "customName": form.name.trim(), "applyToAll": form.all, "targetMonitorId": target});
                    match form.index.filter(|n| *n < list.len()) {
                        Some(n) => list[n] = new,
                        None => list.push(new),
                    }
                    self.put("custom_vcp_mappings", Value::Array(list));
                }
            }
            Form::Profile(form) => {
                let buttons = [(res("PowerDisplay_Dialog_Save"), Button::Accent, form.complete()), (cancel, Button::Standard, true)];
                let hit = self.dialog_of(ui, res("PowerDisplay_ProfileEditor_Title"), 520., 520., &buttons, |ui, at, form| {
                    if let Dialog::Power(Form::Profile(form)) = form {
                        ui.scroll_area(ui.id("body"), at, |ui, top| profile_body(ui, rect(at.x, top, at.w, at.h), form, &options));
                    }
                });
                if hit == Some(0)
                    && let Some(Dialog::Power(Form::Profile(form))) = self.dialog.take()
                {
                    let r = data::save_profile(self.root(), &form.profile());
                    self.data.done(r);
                }
            }
        }
    }

    /// Light Switch's "Apply monitor settings to": a Power Display profile for each theme.
    pub(super) fn light_switch_profiles(&mut self, ui: &mut Ui, c: &mut Col, i: usize) {
        let Some(display) = ALL.iter().position(|m| m.key == data::KEY) else { return };
        let usable = self.data.enabled(i) && self.data.enabled(display);
        let profiles = data::load_profiles(self.root());
        let names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
        let what = Card { art: Art::Glyph('\u{E7F4}'), desc: res("LightSwitch_ApplyMonitorSettingsExpander.Description"), enabled: usable, ..Card::new(res("LightSwitch_ApplyMonitorSettingsExpander.Header")) };
        c.y += 2.;
        let open = self.opened.get(&(i, "profiles")).copied().unwrap_or(true);
        let (_, now) = cards::expander(ui, ui.id("monitor-settings"), c, what, open);
        self.opened.insert((i, "profiles"), now);
        ui.label = Default::default();
        if !now {
            return;
        }
        // Without this, empty lists look as if monitors were missing from them.
        let on = self.data.enabled(display);
        if !on || names.is_empty() {
            let desc = if on {
                tr("There are none yet: create one there first", "Aún no hay ninguno: crea uno allí primero")
            } else {
                tr("Power Display is off: it must be on, with a profile created there", "Power Display está desactivado: tiene que estar activado y con un perfil creado allí")
            };
            let button = tr("Open Power Display", "Abrir Power Display");
            let control = ui.button_width(button, None);
            let at = cards::card(ui, c, &Card { desc, control, ..Card::new(tr("These are profiles of Power Display", "Son perfiles de Power Display")) });
            if ui.button(ui.id("open-power-display"), at, button, None, Button::Standard, true) {
                self.go(ui, Page::Module(display));
                ui.wake_at(ui.now);
            }
            ui.label = Default::default();
        }
        let doc = self.data.docs[i].clone();
        let p = Props(&doc);
        for (enable, id, label) in [
            ("enableDarkModeProfile", "darkModeProfileId", res("LightSwitch_DarkModeProfileCheckbox.Content")),
            ("enableLightModeProfile", "lightModeProfileId", res("LightSwitch_LightModeProfileCheckbox.Content")),
        ] {
            let on = p.bool(enable, false);
            let r = cards::panel(ui, c, 52.);
            let x = r.x + 58.;
            ui.label = (label.to_string(), String::new());
            if ui.checkbox(ui.id(enable), x, r.cy(), on, usable) {
                self.light_save(i, enable, json!(!on));
            }
            ui.say(label, BODY, x + 32., r.cy(), r.w - 320., if usable { ui.th.ink } else { ui.th.ink3 });
            let chosen = p.int(id, 0, 0..=i32::MAX) as u64;
            let at = rect(r.right() - PAD - 220., r.cy() - ROW / 2., 220., ROW);
            if let Some(n) = ui.dropdown(ui.id(id), at, &names, profiles.iter().position(|x| x.id == chosen), usable) {
                self.light_save(i, id, json!(profiles[n].id));
            }
            ui.label = Default::default();
        }
        cards::close(c);
    }

    fn light_save(&mut self, i: usize, key: &str, v: Value) {
        if let Some(page) = pages::of(ALL[i].key) {
            self.data.save(page, key, v);
        }
    }
}

/// A label over a control; returns the control's place.
fn labelled(ui: &mut Ui, at: Rect, y: &mut f32, label: &str) -> Rect {
    ui.label = Default::default();
    ui.say(label, BODY, at.x, *y + 8., at.w, ui.th.ink);
    let r = rect(at.x, *y + 20., at.w, ROW);
    *y += 64.;
    ui.label = (label.to_string(), String::new());
    r
}

fn mapping_body(ui: &mut Ui, at: Rect, form: &mut Mapping, offered: &[u32], monitors: &[Value]) -> f32 {
    let mut y = at.y;
    let codes = [caps::COLOR_PRESET, caps::INPUT_SOURCE];
    let titles = codes.map(code_title);
    let r = labelled(ui, at, &mut y, res("PowerDisplay_CustomMappingEditor_VcpCode.Header"));
    if let Some(n) = ui.dropdown(ui.id("code"), r, &[&titles[0], &titles[1]], codes.iter().position(|c| *c == form.code), true) {
        (form.code, form.value, form.custom) = (codes[n], 0, None);
    }
    let mut names: Vec<String> = offered.iter().map(|&v| data::value_label(&[], "", form.code, v)).collect();
    names.push(res("PowerDisplay_CustomMappingEditor_CustomValueOption").into());
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let chosen = if form.custom.is_some() { Some(offered.len()) } else { offered.iter().position(|v| *v == form.value) };
    let r = labelled(ui, at, &mut y, res("PowerDisplay_CustomMappingEditor_ValueComboBox.Header"));
    if let Some(n) = ui.dropdown(ui.id("value"), r, &names, chosen, true) {
        match offered.get(n) {
            Some(&v) => (form.value, form.custom) = (v, None),
            None => form.custom = Some(String::new()),
        }
    }
    if let Some(text) = &form.custom {
        let text = text.clone();
        let r = labelled(ui, at, &mut y, res("PowerDisplay_CustomMappingEditor_CustomValueInput.Header"));
        let hint = res("PowerDisplay_CustomMappingEditor_CustomValueInput.PlaceholderText");
        if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(ui.id("custom"), r, &text, BoxOpts { placeholder: hint, enabled: true, ..Default::default() }) {
            form.custom = Some(s);
        }
    }
    let r = labelled(ui, at, &mut y, res("PowerDisplay_CustomMappingEditor_CustomName.Header"));
    let hint = res("PowerDisplay_CustomMappingEditor_CustomName.PlaceholderText");
    if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(ui.id("name"), r, &form.name, BoxOpts { placeholder: hint, enabled: true, ..Default::default() }) {
        form.name = s;
    }
    let label = res("PowerDisplay_CustomMappingEditor_ApplyToAll.Header");
    let r = labelled(ui, at, &mut y, label);
    if ui.toggle(ui.id("all"), r.x + 44., r.cy(), form.all, true) {
        form.all = !form.all;
    }
    if !form.all {
        let names: Vec<String> = monitors.iter().map(|m| format!("{} {}", m["name"].as_str().unwrap_or(""), m["monitorNumber"].as_u64().unwrap_or(0))).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let chosen = form.monitor.as_deref().and_then(|t| monitors.iter().position(|m| m["id"].as_str().is_some_and(|i| data::same_id(i, t))));
        let r = labelled(ui, at, &mut y, res("PowerDisplay_CustomMappingEditor_SelectMonitor.Header"));
        if let Some(n) = ui.dropdown(ui.id("monitor"), r, &names, chosen, true) {
            form.monitor = monitors[n]["id"].as_str().map(String::from);
        }
    }
    ui.label = Default::default();
    y
}

fn profile_body(ui: &mut Ui, at: Rect, form: &mut Editor, options: &Options) -> f32 {
    let mut y = at.y;
    let r = labelled(ui, at, &mut y, res("PowerDisplay_ProfileEditor_ProfileName.Header"));
    let hint = res("PowerDisplay_ProfileEditor_ProfileName.PlaceholderText");
    if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(ui.id("name"), r, &form.name, BoxOpts { placeholder: hint, enabled: true, ..Default::default() }) {
        form.name = s;
    }
    ui.label = Default::default();
    y += ui.paragraph(res("PowerDisplay_ProfileEditor_Description.Text"), CAPTION, at.x, y, at.w, ui.th.ink2) + 8.;
    if !form.kept.is_empty() {
        y += ui.info(at.x, y, at.w, Tone::Info, res("PowerDisplay_ProfileEditor_PreservedSettings.Message")) + 8.;
    }
    let names = [res("PowerDisplay_ProfileEditor_Brightness.Text"), res("PowerDisplay_ProfileEditor_Contrast.Text"), res("PowerDisplay_ProfileEditor_Volume.Text")];
    for (n, row) in form.rows.iter_mut().enumerate() {
        ui.scope(("row", n), |ui| {
            ui.label = (row.name.clone(), String::new());
            if ui.checkbox(ui.id("include"), at.x, y + 16., row.include, true) {
                row.include = !row.include;
                // Including a monitor with nothing chosen saves its brightness.
                if row.include && !row.levels.iter().any(|l| l.0) && row.color.is_none() {
                    row.levels[0].0 = true;
                }
            }
            ui.say(&row.name, BODY, at.x + 30., y + 16., at.w - 30., ui.th.ink);
            y += 36.;
            if !row.include {
                return;
            }
            for (k, (on, level, can)) in row.levels.iter_mut().enumerate() {
                if !*can {
                    continue;
                }
                ui.label = (format!("{}: {}", row.name, names[k]), String::new());
                if ui.checkbox(ui.id(("on", k)), at.x + 28., y + 16., *on, true) {
                    *on = !*on;
                }
                ui.say(names[k], BODY, at.x + 56., y + 16., 100., ui.th.ink);
                let track = rect(at.x + 160., y, at.w - 210., ROW);
                if let Some(v) = ui.slider(ui.id(("level", k)), track, *level as f64, Span { min: 0., max: 100., step: 1. }, *on) {
                    *level = v.round() as i32;
                }
                ui.say(&format!("{level}%"), CAPTION, track.right() + 8., y + 16., 42., ui.th.ink2);
                y += 36.;
            }
            if !row.colors.is_empty() {
                let label = res("PowerDisplay_ProfileEditor_ColorTemperature.Text");
                ui.label = (format!("{}: {label}", row.name), String::new());
                if ui.checkbox(ui.id("color-on"), at.x + 28., y + 16., row.color.is_some(), true) {
                    row.color = if row.color.is_some() { None } else { row.colors.first().copied() };
                }
                ui.say(label, BODY, at.x + 56., y + 16., 130., ui.th.ink);
                let list: Vec<String> = row.colors.iter().map(|&v| data::value_label(&options.mappings, &row.id, caps::COLOR_PRESET, v)).collect();
                let list: Vec<&str> = list.iter().map(String::as_str).collect();
                let chosen = row.color.and_then(|c| row.colors.iter().position(|v| *v == c));
                if let Some(k) = ui.dropdown(ui.id("color"), rect(at.x + 190., y, at.w - 190., ROW), &list, chosen, row.color.is_some()) {
                    row.color = Some(row.colors[k]);
                }
                y += 36.;
            }
            ui.label = Default::default();
        });
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{power_display::{engine, engine::tests::Fake}, settings_ui::tests::capture, ui::theme::Theme};
    use std::path::PathBuf;

    /// Power Display on, with a fake desk's monitors in its settings.
    fn desk(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("toysrust-pd-page-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let monitors: Vec<Value> = engine::discover(&mut Fake::desk(), false).0.iter().map(|m| m.entry("2030-01-01T00:00:00Z")).collect();
        Store::write(&root.join("settings.json"), &json!({"enabled": {"PowerDisplay": true, "LightSwitch": true}})).unwrap();
        data::save_property(&root, "monitors", json!(monitors)).unwrap();
        root
    }

    fn page(root: &Path, key: &str) -> Settings {
        let mut view = Settings::new(Data::new(root.into(), true), HWND::default());
        view.page = Page::Module(ALL.iter().position(|m| m.key == key).unwrap());
        view
    }

    fn click(ui: &mut Ui, view: &mut Settings, name: &str) {
        // What is on top: a dialog repeats names of the page.
        let found = ui.nodes.iter().filter(|n| n.name == name && n.enabled && !matches!(n.role, Role::Nav(_))).max_by_key(|n| n.layer);
        let id = found.unwrap_or_else(|| panic!("no {name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id;
        ui.click(view, id);
        ui.pass(view);
    }

    fn start(view: &mut Settings) -> Ui {
        let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion, ui.now) = ((1000., 6000.), false, 1000.);
        ui.pass(view);
        ui
    }

    fn options(root: &Path) -> Options {
        Options::load(root).unwrap()
    }

    #[test]
    fn warnings_profiles_and_mappings_are_saved_as_powertoys_saves_them() {
        let root = desk("write");
        let mut view = page(&root, "PowerDisplay");
        let mut ui = start(&mut view);
        let enable = res("PowerDisplay_Dialog_Enable");
        let save = res("PowerDisplay_Dialog_Save");

        // What can break something asks first.
        click(&mut ui, &mut view, res("PowerDisplay_MaxCompatibilityMode.Header"));
        assert!(!options(&root).max_compat);
        click(&mut ui, &mut view, res("PowerDisplay_Dialog_Cancel"));
        assert!(!options(&root).max_compat && !ui.any_popup());
        click(&mut ui, &mut view, res("PowerDisplay_MaxCompatibilityMode.Header"));
        click(&mut ui, &mut view, enable);
        assert!(options(&root).max_compat);

        // A new profile with the brightness of the first monitor.
        click(&mut ui, &mut view, res("PowerDisplay_AddProfile_Text.Text"));
        let first = options(&root).monitors[0].clone();
        click(&mut ui, &mut view, &format!("{} {}", first["name"].as_str().unwrap(), first["monitorNumber"]));
        click(&mut ui, &mut view, save);
        let saved = data::load_profiles(&root);
        assert_eq!(saved.len(), 1);
        assert_eq!((saved[0].monitors.len(), saved[0].monitors[0].brightness), (1, Some(first["currentBrightness"].as_i64().unwrap() as i32)));

        // Deleting it asks too.
        click(&mut ui, &mut view, res("PowerDisplay_QuickProfiles.Header"));
        let more = format!("{}: {}", saved[0].name, res("PowerDisplay_Profile_MoreButton.ToolTipService.ToolTip"));
        click(&mut ui, &mut view, &more);
        click(&mut ui, &mut view, res("PowerDisplay_Profile_DeleteMenuItem.Text"));
        click(&mut ui, &mut view, res("PowerDisplay_DeleteProfile_PrimaryButton"));
        assert!(data::load_profiles(&root).is_empty());
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn forms_keep_what_they_cannot_show() {
        let monitors = [json!({"id": "a", "name": "A", "monitorNumber": 1, "currentBrightness": 40, "supportsContrast": false})];
        let away = ProfileMonitor { id: "gone".into(), brightness: Some(5), contrast: None, volume: None, color_temperature: None };
        let here = ProfileMonitor { id: "A".into(), brightness: None, contrast: Some(9), volume: None, color_temperature: None };
        let editor = Editor::new(Profile { id: 3, name: "x".into(), monitors: vec![away.clone(), here] }, &monitors);
        // A saved contrast is shown even if the monitor no longer reports it.
        assert!(editor.rows[0].include && editor.rows[0].levels[1] == (true, 9, true));
        assert_eq!(editor.profile().monitors, [away, ProfileMonitor { id: "a".into(), brightness: None, contrast: Some(9), volume: None, color_temperature: None }]);
        let mut mapping = Mapping { index: None, code: 0x60, value: 0, custom: Some("0x11".into()), name: "Console".into(), all: true, monitor: None };
        assert_eq!(mapping.value(), Some(0x11));
        mapping.custom = Some("300".into());
        assert!(!mapping.complete());
    }

    #[test]
    fn light_switch_says_what_its_profiles_are() {
        let root = desk("profiles");
        let open = format!("{}: {}", tr("These are profiles of Power Display", "Son perfiles de Power Display"), tr("Open Power Display", "Abrir Power Display"));
        let mut view = page(&root, "LightSwitch");
        let mut ui = start(&mut view);
        assert!(ui.nodes.iter().any(|n| n.name == open), "none yet");
        click(&mut ui, &mut view, &open);
        assert!(matches!(view.page, Page::Module(i) if ALL[i].key == data::KEY));
        data::save_profile(&root, &Profile { id: 0, name: "Night".into(), monitors: vec![] }).unwrap();
        let mut view = page(&root, "LightSwitch");
        let ui = start(&mut view);
        assert!(!ui.nodes.iter().any(|n| n.name == open));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_crash_locks_the_page_until_it_is_dismissed() {
        let root = desk("crash");
        std::fs::write(data::crash_flag(&root), "x").unwrap();
        let mut view = page(&root, "PowerDisplay");
        let mut ui = start(&mut view);
        assert!(!ui.nodes.iter().any(|n| n.name == res("PowerDisplay_AddProfile_Text.Text")));
        click(&mut ui, &mut view, res("PowerDisplay_CrashDetected_IgnoreButton.Content"));
        assert!(!data::crash_flag(&root).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    /// `cargo test capture_display_page -- --ignored`
    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture_display_page() {
        let root = desk("capture");
        data::save_profile(&root, &Profile { id: 0, name: "Night".into(), monitors: vec![] }).unwrap();
        data::save_property(&root, "custom_vcp_mappings", json!([{"vcpCode": 96, "value": 17, "customName": "Console", "applyToAll": true}])).unwrap();
        let open = |view: &mut Settings| {
            let i = ALL.iter().position(|m| m.key == "PowerDisplay").unwrap();
            for key in ["mappings", "profiles", "monitor1", "flyout"] {
                view.opened.insert((i, key), true);
            }
        };
        let at = root.clone();
        capture::shot("page-power-display", (1000., 2300.), false, move || {
            let mut view = page(&at, "PowerDisplay");
            open(&mut view);
            Box::new(view)
        });
        struct Down(Settings);
        impl View for Down {
            fn view(&mut self, ui: &mut Ui) {
                ui.scroll_to(id_of(1, "page"), 1150.);
                self.0.view(ui);
            }
        }
        let at = root.clone();
        capture::shot("page-power-display-end", (1000., 2300.), false, move || {
            let mut view = page(&at, "PowerDisplay");
            open(&mut view);
            Box::new(Down(view))
        });
        let at = root.clone();
        capture::shot("page-light-switch", (1000., 1500.), false, move || Box::new(page(&at, "LightSwitch")));
        // Following the monitors, before there is any profile.
        let bare = desk("capture-bare");
        Store::write(&bare.join("LightSwitch").join("settings.json"), &json!({"properties": {"scheduleMode": {"value": "ExternalMonitor"}}})).unwrap();
        let at = bare.clone();
        capture::shot("page-light-switch-monitors", (1000., 1500.), false, move || Box::new(page(&at, "LightSwitch")));
        Store::write(&bare.join("settings.json"), &json!({"enabled": {"LightSwitch": true}})).unwrap();
        let at = bare.clone();
        capture::shot("page-light-switch-no-display", (1000., 1500.), false, move || Box::new(Down(page(&at, "LightSwitch"))));
        let _ = std::fs::remove_dir_all(bare);
        struct Dialogs(Settings, bool);
        impl View for Dialogs {
            fn view(&mut self, ui: &mut Ui) {
                if !std::mem::replace(&mut self.1, true) {
                    let monitors = self.0.data.docs.iter().find_map(|d| d["properties"]["monitors"].as_array().cloned()).unwrap_or_default();
                    let mut form = Editor::new(Profile { id: 0, name: "Night".into(), monitors: vec![] }, &monitors);
                    form.rows[1].include = true;
                    form.rows[1].levels[0].0 = true;
                    self.0.show(ui, Dialog::Power(Form::Profile(form)));
                }
                self.0.view(ui);
            }
        }
        let at = root.clone();
        capture::shot("dialog-profile", (1000., 760.), false, move || Box::new(Dialogs(page(&at, "PowerDisplay"), false)));
        let _ = std::fs::remove_dir_all(root);
    }
}
