//! Command Palette's `settings.json`, `state.json` and `bookmarks.json`.
use crate::{settings::{Hotkey, Store}, logic::format_iso};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Where Command Palette keeps its files: the folder of its package if it is installed, or else the
/// one it uses unpackaged. In private and portable mode, inside the settings.
pub fn folder(root: &Path, private: bool) -> PathBuf {
    if private || crate::app::portable().is_some() {
        return root.join(crate::portable::PALETTE);
    }
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
    let packaged = local.join(r"Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState");
    if packaged.is_dir() { packaged } else { local.join(crate::portable::PALETTE) }
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}
pub fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}
pub fn bookmarks_path(dir: &Path) -> PathBuf {
    dir.join("bookmarks.json")
}

pub const DEFAULT_HOTKEY: Hotkey = Hotkey { win: true, ctrl: false, shift: false, alt: true, key: 0x20 };

/// [prefix, command id]. A prefix ending in a space only counts once the space is typed.
pub const DEFAULT_ALIASES: &[[&str; 2]] = &[
    [":", "com.microsoft.cmdpal.registry"],
    ["$", "com.microsoft.cmdpal.windowsSettings"],
    ["=", "com.microsoft.cmdpal.calculator"],
    [">", "com.microsoft.cmdpal.run"],
    ["<", "com.microsoft.cmdpal.windowwalker"],
    ["??", "com.microsoft.cmdpal.websearch"],
    ["file ", "com.microsoft.indexer.fileSearch"],
    [")", "com.microsoft.cmdpal.timedate"],
];

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub hotkey: Option<Hotkey>,
    /// PowerToys' "Use low-level keyboard hook": off means the activation shortcut is an OS hotkey.
    pub use_low_level_hook: bool,
    pub command_hotkeys: Vec<(Hotkey, String)>,
    pub show_app_details: bool,
    pub backspace_goes_back: bool,
    pub single_click: bool,
    pub highlight_search: bool,
    pub keep_query: bool,
    pub ignore_full_screen: bool,
    pub compact: bool,
    /// 0 pointer, 1 primary, 2 focused window, 3 in place, 4 last.
    pub summon_on: i64,
    /// 0 clear then back, 1 back, 2 dismiss (home), 3 hide.
    pub escape: i64,
    pub aliases: Vec<(String, String)>,
    /// (provider id, command id)
    pub pinned: Vec<(String, String)>,
    pub disabled: Vec<String>,
    pub enable_dock: bool,
    pub dock: Dock,
    /// 0 Windows', 1 light, 2 dark.
    pub theme: i64,
    /// Position in `BACKDROP_NAMES`.
    pub backdrop: i64,
    /// Alt and a number only select the result.
    pub number_selects: bool,
    pub last: Option<Last>,
    /// Run's settings with the options of the extensions; `options::load` reads them.
    pub options: Value,
}

/// Where the palette was left, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Last {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub dpi: i32,
}

impl Last {
    fn read(v: &Value) -> Option<Last> {
        let n = |k: &str| v[k].as_i64().and_then(|n| i32::try_from(n).ok());
        let last = Last { x: n("X")?, y: n("Y")?, w: n("Width")?, h: n("Height")?, dpi: n("Dpi").filter(|d| *d >= 96).unwrap_or(96) };
        (last.w > 0 && last.h > 0).then_some(last)
    }
    /// Its size without scaling.
    pub fn size(&self) -> (f32, f32) {
        let scale = self.dpi as f32 / 96.;
        (self.w as f32 / scale, self.h as f32 / scale)
    }
    /// `screen` is the size of the monitor's work area.
    pub fn write(&self, doc: &mut Value, screen: (i32, i32)) {
        doc["LastWindowPosition"] = json!({"X": self.x, "Y": self.y, "Width": self.w, "Height": self.h, "ScreenWidth": screen.0, "ScreenHeight": screen.1, "Dpi": self.dpi});
    }
}

/// A command and the id of its provider: (provider id, command id).
pub type Pin = (String, String);

/// One of the things on the dock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Band {
    pub pin: Pin,
    pub titles: bool,
    pub subtitles: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dock {
    /// 0 left, 1 top, 2 right, 3 bottom.
    pub side: i64,
    pub always_on_top: bool,
    pub labels: bool,
    /// Lower, with one line of text. Only along the top or the bottom, as in PowerToys.
    pub compact: bool,
    /// Positions in `THEME_NAMES` and `BACKDROP_NAMES`.
    pub theme: i64,
    pub backdrop: i64,
    pub start: Vec<Band>,
    pub center: Vec<Band>,
    pub end: Vec<Band>,
}

pub const SIDE_NAMES: &[&str] = &["Left", "Top", "Right", "Bottom"];
pub const SIZE_NAMES: &[&str] = &["Default", "Compact"];

/// The bands Command Palette's dock starts with.
const START: &[[&str; 2]] = &[["com.microsoft.cmdpal.builtin.core", "com.microsoft.cmdpal.home"]];
const END: &[[&str; 2]] = &[
    ["PerformanceMonitor", "com.microsoft.cmdpal.performanceWidget"],
    ["PerformanceMonitor", "com.microsoft.cmdpal.performanceWidget.networkSpeed"],
    ["com.microsoft.cmdpal.builtin.datetime", "com.microsoft.cmdpal.timedate.dockBand"],
];

impl Dock {
    fn read(v: &Value) -> Dock {
        let labels = v["ShowLabels"].as_bool().unwrap_or(true);
        // What a band does not say about its texts is what the whole dock says.
        let band = |b: &Value, provider: &str, command: &str| Band { pin: (provider.into(), command.into()), titles: b["ShowTitles"].as_bool().unwrap_or(labels), subtitles: b["ShowSubtitles"].as_bool().unwrap_or(labels) };
        let bands = |key: &str, default: &[[&str; 2]]| match v[key].as_array() {
            Some(all) => all.iter().map(|b| band(b, b["ProviderId"].as_str().unwrap_or(""), b["CommandId"].as_str().unwrap_or(""))).collect(),
            None => default.iter().map(|[p, c]| band(&Value::Null, p, c)).collect(),
        };
        let side = choice(&v["Side"], SIDE_NAMES, 1).clamp(0, 3);
        Dock {
            side,
            compact: matches!(side, 1 | 3) && choice(&v["DockSize"], SIZE_NAMES, 0) == 1,
            theme: choice(&v["Theme"], THEME_NAMES, 0),
            backdrop: choice(&v["Backdrop"], BACKDROP_NAMES, 0),
            always_on_top: v["AlwaysOnTop"].as_bool().unwrap_or(true),
            labels,
            start: bands("StartBands", START),
            center: bands("CenterBands", &[]),
            end: bands("EndBands", END),
        }
    }

    pub fn has(&self, command: &str) -> bool {
        self.start.iter().chain(&self.center).chain(&self.end).any(|b| b.pin.1 == command)
    }
}

/// Changes each of the three lists of the dock.
fn change_bands(doc: &mut Value, mut change: impl FnMut(&str, &mut Vec<Value>)) {
    // The lists not yet written hold the defaults.
    let now = Dock::read(&doc["DockSettings"]);
    if !doc["DockSettings"].is_object() {
        doc["DockSettings"] = json!({});
    }
    for (key, bands) in [("StartBands", now.start), ("CenterBands", now.center), ("EndBands", now.end)] {
        let mut all = doc["DockSettings"][key].as_array().cloned().unwrap_or_else(|| bands.iter().map(|b| json!({"ProviderId": b.pin.0, "CommandId": b.pin.1})).collect());
        change(key, &mut all);
        doc["DockSettings"][key] = Value::Array(all);
    }
}

/// Adds a command at the end of the dock's start, or takes it off the dock.
pub fn pin_to_dock(doc: &mut Value, provider: &str, command: &str, on: bool) {
    change_bands(doc, |key, all| {
        all.retain(|b| b["CommandId"] != command);
        if on && key == "StartBands" {
            // Only its title, as the dock shows the commands that are not of extensions.
            all.push(json!({"ProviderId": provider, "CommandId": command, "ShowSubtitles": false}));
        }
    });
}

/// Shows or hides the titles (`ShowTitles`) or the subtitles (`ShowSubtitles`) of a band.
pub fn set_label(doc: &mut Value, command: &str, which: &str, on: bool) {
    change_bands(doc, |_, all| all.iter_mut().filter(|b| b["CommandId"] == command).for_each(|b| b[which] = json!(on)));
}

fn hotkey(v: &Value) -> Option<Hotkey> {
    let flag = |k: &str| v[k].as_bool().unwrap_or(false);
    let key = v["code"].as_u64().unwrap_or(0) as u8;
    (v.is_object() && key != 0).then(|| Hotkey { win: flag("win"), ctrl: flag("ctrl"), shift: flag("shift"), alt: flag("alt"), key })
}

pub fn hotkey_json(h: Hotkey) -> Value {
    json!({"win": h.win, "ctrl": h.ctrl, "alt": h.alt, "shift": h.shift, "code": h.key, "key": ""})
}

/// The global shortcut of a command; no key takes it away.
pub fn set_command_hotkey(doc: &mut Value, command: &str, h: Hotkey) {
    let mut all = doc["CommandHotkeys"].as_array().cloned().unwrap_or_default();
    all.retain(|x| x["CommandId"] != command);
    if h.key != 0 {
        all.push(json!({"CommandId": command, "Hotkey": hotkey_json(h)}));
    }
    doc["CommandHotkeys"] = Value::Array(all);
}

/// C# writes enums as names; numbers are accepted too.
fn choice(v: &Value, names: &[&str], default: i64) -> i64 {
    v.as_i64().or_else(|| names.iter().position(|n| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(n))).map(|i| i as i64)).unwrap_or(default)
}

pub const SUMMON_NAMES: &[&str] = &["ToMouse", "ToPrimary", "ToFocusedWindow", "InPlace", "ToLast"];
pub const THEME_NAMES: &[&str] = &["Default", "Light", "Dark"];
/// Acrylic is what the palette starts with: there, the material chosen for all of ToysRust.
pub const BACKDROP_NAMES: &[&str] = &["Acrylic", "Mica", "MicaAlt"];
pub const NUMBER_NAMES: &[&str] = &["Run", "Select"];
pub const ESCAPE_NAMES: &[&str] = &["ClearSearchFirstThenGoBack", "AlwaysGoBack", "AlwaysDismiss", "AlwaysHide"];

impl Config {
    pub fn read(doc: &Value) -> Self {
        let flag = |k: &str, d: bool| doc[k].as_bool().unwrap_or(d);
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let aliases: Vec<(String, String)> = match doc["Aliases"].as_object() {
            Some(m) if !m.is_empty() => m.iter().map(|(k, v)| (k.clone(), text(&v["CommandId"]))).collect(),
            _ => DEFAULT_ALIASES.iter().map(|[a, c]| (a.to_string(), c.to_string())).collect(),
        };
        let list = |k: &str| doc[k].as_array().cloned().unwrap_or_default();
        Self {
            hotkey: if doc["Hotkey"].is_object() { hotkey(&doc["Hotkey"]) } else { Some(DEFAULT_HOTKEY) },
            use_low_level_hook: flag("UseLowLevelGlobalHotkey", false),
            command_hotkeys: list("CommandHotkeys").iter().filter_map(|h| Some((hotkey(&h["Hotkey"])?, text(&h["CommandId"])))).collect(),
            show_app_details: flag("ShowAppDetails", false),
            backspace_goes_back: flag("BackspaceGoesBack", false),
            single_click: flag("SingleClickActivates", false),
            highlight_search: flag("HighlightSearchOnActivate", true),
            keep_query: flag("KeepPreviousQuery", false),
            ignore_full_screen: flag("IgnoreShortcutWhenFullscreen", true),
            compact: flag("CompactMode", false),
            summon_on: choice(&doc["SummonOn"], SUMMON_NAMES, 0),
            escape: choice(&doc["EscapeKeyBehaviorSetting"], ESCAPE_NAMES, 0),
            aliases,
            pinned: list("PinnedCommands").iter().map(|p| (text(&p["ProviderId"]), text(&p["CommandId"]))).collect(),
            disabled: doc["ProviderSettings"].as_object().map(|m| m.iter().filter(|p| p.1["IsEnabled"] == false).map(|p| p.0.clone()).collect()).unwrap_or_default(),
            enable_dock: flag("EnableDock", false),
            dock: Dock::read(&doc["DockSettings"]),
            theme: choice(&doc["Theme"], THEME_NAMES, 0),
            backdrop: choice(&doc["BackdropStyle"], BACKDROP_NAMES, 0),
            number_selects: choice(&doc["ListItemAltNumberBehavior"], NUMBER_NAMES, 0) == 1,
            last: Last::read(&doc["LastWindowPosition"]),
            options: Value::Null,
        }
    }

    pub fn load(dir: &Path) -> Self {
        Self::read(&Store::read(&path(dir)).unwrap_or_default())
    }

    pub fn enabled(&self, provider: &str) -> bool {
        !self.disabled.iter().any(|d| d == provider)
    }
    pub fn alias_of(&self, command: &str) -> Option<&str> {
        self.aliases.iter().find(|a| a.1 == command).map(|a| a.0.as_str())
    }
}

/// Makes `alias` the only alias of `command`; empty removes it. An alias belongs to one command.
pub fn set_alias(doc: &mut Value, command: &str, alias: &str) {
    let mut all: serde_json::Map<String, Value> = doc["Aliases"].as_object().cloned().unwrap_or_default();
    if all.is_empty() {
        for [a, c] in DEFAULT_ALIASES {
            all.insert(a.to_string(), json!({"CommandId": c, "Alias": a.trim_end(), "IsDirect": !a.ends_with(' ')}));
        }
    }
    let word = alias.trim_end();
    all.retain(|_, v| v["CommandId"] != command && (word.is_empty() || v["Alias"] != word));
    if !word.is_empty() {
        all.insert(alias.to_string(), json!({"CommandId": command, "Alias": word, "IsDirect": !alias.ends_with(' ')}));
    }
    doc["Aliases"] = Value::Object(all);
}

pub fn set_provider(doc: &mut Value, provider: &str, on: bool) {
    if !doc["ProviderSettings"].is_object() {
        doc["ProviderSettings"] = json!({});
    }
    doc["ProviderSettings"][provider]["IsEnabled"] = json!(on);
}

pub fn pin(doc: &mut Value, provider: &str, command: &str, on: bool) {
    let mut all = doc["PinnedCommands"].as_array().cloned().unwrap_or_default();
    all.retain(|p| !(p["ProviderId"] == provider && p["CommandId"] == command));
    if on {
        all.push(json!({"ProviderId": provider, "CommandId": command}));
    }
    doc["PinnedCommands"] = Value::Array(all);
}

/// Counts a used command, most recent first, as `RecentCommandsManager`.
pub fn record(state: &mut Value, command: &str, now: i64) {
    let mut all = state["RecentCommands"]["History"].as_array().cloned().unwrap_or_default();
    let uses = all.iter().find(|h| h["CommandId"] == command).and_then(|h| h["Uses"].as_i64()).unwrap_or(0);
    all.retain(|h| h["CommandId"] != command);
    all.insert(0, json!({"CommandId": command, "Uses": uses.saturating_add(1), "LastUsed": format!("{}+00:00", format_iso(now).trim_end_matches('Z'))}));
    all.truncate(500);
    if !state["RecentCommands"].is_object() {
        state["RecentCommands"] = json!({});
    }
    state["RecentCommands"]["History"] = Value::Array(all);
}

/// Seconds since 1970 of `2026-01-02T03:04:05…`, ignoring the offset (days are what matter).
fn parse_iso(s: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let days = crate::run::timedate::days(n(0..4)?, n(5..7)? as u32, n(8..10)? as u32);
    Some(days * 86400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?)
}

/// Command Palette's frecency: up to 70 points, halving every three days without use.
pub fn weight(state: &Value, command: &str, now: i64) -> i32 {
    let Some(h) = state["RecentCommands"]["History"].as_array().and_then(|a| a.iter().find(|h| h["CommandId"] == command)) else { return 0 };
    let last = h["LastUsed"].as_str().and_then(parse_iso).unwrap_or(now - 86400);
    let recency = 0.5f64.powf((now - last).max(0) as f64 / 86400. / 3.);
    let uses = h["Uses"].as_i64().unwrap_or(0).max(0) as f64;
    (10. * recency + 10. * (uses + 1.).log2() * recency).min(70.) as i32
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub id: String,
    pub name: String,
    pub target: String,
}

pub fn bookmarks(doc: &Value) -> Vec<Bookmark> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    doc["Data"].as_array().map(|a| a.iter().map(|b| Bookmark { id: text(&b["Id"]), name: text(&b["Name"]), target: text(&b["Bookmark"]) }).filter(|b| !b.target.is_empty()).collect()).unwrap_or_default()
}

/// A GUID made from a number.
pub fn new_id(seed: u128) -> String {
    let h = format!("{seed:032x}");
    format!("{}-{}-4{}-8{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..])
}

pub fn add_bookmark(doc: &mut Value, name: &str, target: &str, seed: u128) {
    if !doc["Data"].is_array() {
        doc["Data"] = json!([]);
    }
    doc["Data"].as_array_mut().unwrap().push(json!({"Id": new_id(seed), "Name": name, "Bookmark": target}));
}

pub fn remove_bookmark(doc: &mut Value, id: &str) {
    if let Some(a) = doc["Data"].as_array_mut() {
        a.retain(|b| b["Id"] != id);
    }
}
