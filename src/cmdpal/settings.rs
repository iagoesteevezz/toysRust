//! Command Palette's `settings.json`, `state.json` and `bookmarks.json`.
use crate::{settings::{Argb, Hotkey, Store}, logic::format_iso};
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
/// Win+Alt+J.
pub const DEFAULT_DOCK_HOTKEY: Hotkey = Hotkey { key: 0x4A, ..DEFAULT_HOTKEY };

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
    /// Gives the keyboard to the dock, and then goes from thing to thing.
    pub dock_hotkey: Option<Hotkey>,
    pub dock_primary_first: bool,
    pub dock_across: bool,
    pub dock_remember: bool,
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

/// What the dock has behind, besides its material.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Back {
    /// Position in `COLOR_NAMES`.
    pub mode: i64,
    /// Transparent if none was chosen.
    pub color: Argb,
    /// From 0 to 100, as the opacity; the brightness, from -100.
    pub intensity: i64,
    pub image: String,
    pub opacity: i64,
    pub blur: i64,
    pub brightness: i64,
    pub stretch: bool,
}

/// What tells a screen from others, and what is saved of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    /// The path of the device, which changes with the port.
    pub id: String,
    /// `\\.\DISPLAY1`, which older settings have as the id.
    pub gdi: String,
    /// Maker, model and serial number, if it says them.
    pub hardware: Option<String>,
    pub primary: bool,
}

/// What is saved of the dock of one screen (`MonitorConfigs`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub screen: Screen,
    pub enabled: bool,
    /// Given by the user.
    pub name: String,
    pub side: Option<i64>,
    /// Its own things: start, center and end.
    pub own: Option<[Vec<Band>; 3]>,
}

/// Which of the saved places is that of each screen, looked for in PowerToys' order: the same port, the same
/// monitor in another port, the names of older settings, and the primary one.
pub fn places(saved: &[Place], screens: &[Screen]) -> Vec<Option<usize>> {
    type Same = fn(&Screen, &Screen) -> bool;
    const SAME: [Same; 4] = [
        |a, b| a.id.eq_ignore_ascii_case(&b.id),
        |a, b| a.hardware.is_some() && a.hardware == b.hardware,
        |a, b| a.id.eq_ignore_ascii_case(&b.gdi),
        |a, b| a.primary && b.primary,
    ];
    let mut found = vec![None; screens.len()];
    for (n, same) in SAME.iter().enumerate() {
        for (i, screen) in screens.iter().enumerate() {
            // Two identical monitors without a serial number of their own cannot be told apart.
            let twins = n == 1 && (screens.iter().filter(|s| s.hardware == screen.hardware).count() > 1 || saved.iter().filter(|p| p.screen.hardware == screen.hardware).count() > 1);
            if found[i].is_none() && !twins {
                found[i] = (0..saved.len()).find(|p| !found.contains(&Some(*p)) && same(&saved[*p].screen, screen));
            }
        }
    }
    found
}

/// Changes what is saved of the dock of `screens[n]`, which may be nothing yet.
pub fn change_place(doc: &mut Value, screens: &[Screen], n: usize, change: impl FnOnce(&mut Value)) {
    let at = places(&Dock::read(&doc["DockSettings"]).monitors, screens)[n];
    if !doc["DockSettings"].is_object() {
        doc["DockSettings"] = json!({});
    }
    let all = &mut doc["DockSettings"]["MonitorConfigs"];
    if !all.is_array() {
        *all = json!([]);
    }
    let all = all.as_array_mut().unwrap();
    let screen = &screens[n];
    let at = at.unwrap_or_else(|| {
        all.push(json!({"Enabled": screen.primary}));
        all.len() - 1
    });
    let place = &mut all[at];
    place["MonitorDeviceId"] = json!(screen.id);
    place["IsPrimary"] = json!(screen.primary);
    if screen.hardware.is_some() {
        place["MonitorHardwareId"] = json!(screen.hardware);
    }
    change(place);
}

/// Gives the dock of a screen its own things, starting with those of all, or takes them away.
pub fn own_things(doc: &mut Value, screens: &[Screen], n: usize, on: bool) {
    let mut lists = vec![];
    change_bands(doc, Which::Shared, |key, all| lists.push((key.to_string(), all.clone())));
    change_place(doc, screens, n, |place| {
        place["IsCustomized"] = json!(on);
        for (key, all) in lists {
            place[key] = if on { Value::Array(all) } else { json!([]) };
        }
    });
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dock {
    /// 0 left, 1 top, 2 right, 3 bottom.
    pub side: i64,
    pub always_on_top: bool,
    pub labels: bool,
    /// Out of sight until the pointer touches its edge.
    pub auto_hide: bool,
    /// Lower, with one line of text. `small` tells if it can be.
    pub compact: bool,
    /// Positions in `THEME_NAMES` and `DOCK_BACKDROP_NAMES`.
    pub theme: i64,
    pub backdrop: i64,
    pub back: Back,
    pub start: Vec<Band>,
    pub center: Vec<Band>,
    pub end: Vec<Band>,
    /// As many as are saved, for screens that may not be there.
    pub monitors: Vec<Place>,
}

pub const SIDE_NAMES: &[&str] = &["Left", "Top", "Right", "Bottom"];
pub const SIZE_NAMES: &[&str] = &["Default", "Compact"];
pub const COLOR_NAMES: &[&str] = &["None", "WindowsAccentColor", "CustomColor", "Image"];
pub const FIT_NAMES: &[&str] = &["Fill", "Stretch"];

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
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let list = |v: &Value| v.as_array().map(|all| all.iter().map(|b| band(b, b["ProviderId"].as_str().unwrap_or(""), b["CommandId"].as_str().unwrap_or(""))).collect());
        let bands = |key: &str, default: &[[&str; 2]]| list(&v[key]).unwrap_or_else(|| default.iter().map(|[p, c]| band(&Value::Null, p, c)).collect::<Vec<_>>());
        let shared = [bands("StartBands", START), bands("CenterBands", &[]), bands("EndBands", END)];
        let place = |m: &Value| Place {
            screen: Screen { id: text(&m["MonitorDeviceId"]), gdi: String::new(), hardware: m["MonitorHardwareId"].as_str().map(String::from), primary: m["IsPrimary"] == true },
            enabled: m["Enabled"].as_bool().unwrap_or(true),
            name: text(&m["DisplayNameOverride"]),
            side: Some(choice(&m["Side"], SIDE_NAMES, -1)).filter(|s| (0..4).contains(s)),
            // A list that is not there is that of all.
            own: (m["IsCustomized"] == true).then(|| std::array::from_fn(|n| list(&m[LISTS[n]]).unwrap_or_else(|| shared[n].clone()))),
        };
        let number = |key: &str, from: i64, to: i64, default: i64| v[key].as_i64().unwrap_or(default).clamp(from, to);
        let color = &v["CustomThemeColor"];
        let part = |key: &str| color[key].as_u64().unwrap_or(0).min(255) as u8;
        let monitors = v["MonitorConfigs"].as_array().map(|all| all.iter().map(place).collect()).unwrap_or_default();
        let [start, center, end] = shared.clone();
        Dock {
            side: choice(&v["Side"], SIDE_NAMES, 1).clamp(0, 3),
            auto_hide: v["AutoHide"] == true,
            compact: choice(&v["DockSize"], SIZE_NAMES, 0) == 1,
            theme: choice(&v["Theme"], THEME_NAMES, 0),
            backdrop: choice(&v["Backdrop"], DOCK_BACKDROP_NAMES, 0),
            back: Back {
                mode: choice(&v["ColorizationMode"], COLOR_NAMES, 0),
                color: Argb { a: part("A"), r: part("R"), g: part("G"), b: part("B") },
                intensity: number("CustomThemeColorIntensity", 0, 100, 100),
                image: text(&v["BackgroundImagePath"]),
                opacity: number("BackgroundImageOpacity", 0, 100, 20),
                blur: number("BackgroundImageBlurAmount", 0, 50, 0),
                brightness: number("BackgroundImageBrightness", -100, 100, 0),
                stretch: choice(&v["BackgroundImageFit"], FIT_NAMES, 0) == 1,
            },
            always_on_top: v["AlwaysOnTop"].as_bool().unwrap_or(true),
            labels,
            start,
            center,
            end,
            monitors,
        }
    }

    /// The compact size is only for the top and the bottom, as in PowerToys.
    pub fn small(&self) -> bool {
        self.compact && matches!(self.side, 1 | 3)
    }

    /// What the dock of a screen is like, or nothing if that screen has none.
    pub fn on(&self, screens: &[Screen], n: usize) -> Option<Dock> {
        let Some(at) = places(&self.monitors, screens)[n] else { return screens[n].primary.then(|| self.clone()) };
        let place = &self.monitors[at];
        let mut dock = place.enabled.then(|| self.clone())?;
        dock.side = place.side.unwrap_or(self.side);
        if let Some(own) = &place.own {
            [dock.start, dock.center, dock.end] = own.clone();
        }
        Some(dock)
    }

    pub fn has(&self, command: &str) -> bool {
        self.start.iter().chain(&self.center).chain(&self.end).any(|b| b.pin.1 == command)
    }
}

const LISTS: [&str; 3] = ["StartBands", "CenterBands", "EndBands"];

/// Whose things are changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Which<'a> {
    /// Those of every dock.
    All,
    /// Those of the docks without their own.
    Shared,
    /// Those of the dock with its own on the screen with this id.
    Own(&'a str),
}

/// Changes each of the three lists of a dock.
fn change_bands(doc: &mut Value, which: Which, mut change: impl FnMut(&str, &mut Vec<Value>)) {
    // The lists not yet written hold the defaults.
    let now = Dock::read(&doc["DockSettings"]);
    if !doc["DockSettings"].is_object() {
        doc["DockSettings"] = json!({});
    }
    let shared = [now.start, now.center, now.end].map(|bands| Value::Array(bands.iter().map(|b| json!({"ProviderId": b.pin.0, "CommandId": b.pin.1})).collect()));
    let shared: [Value; 3] = std::array::from_fn(|n| if doc["DockSettings"][LISTS[n]].is_array() { doc["DockSettings"][LISTS[n]].clone() } else { shared[n].clone() });
    let mut lists = |holder: &mut Value| {
        for (key, shared) in LISTS.iter().zip(&shared) {
            let mut all = holder[*key].as_array().or(shared.as_array()).cloned().unwrap_or_default();
            change(key, &mut all);
            holder[*key] = Value::Array(all);
        }
    };
    if !matches!(which, Which::Own(_)) {
        lists(&mut doc["DockSettings"]);
    }
    for place in doc["DockSettings"]["MonitorConfigs"].as_array_mut().into_iter().flatten().filter(|p| p["IsCustomized"] == true) {
        if which == Which::All || matches!(which, Which::Own(id) if place["MonitorDeviceId"] == id) {
            lists(place);
        }
    }
}

/// Adds a command at the end of the dock's start, or takes it off the dock.
pub fn pin_to_dock(doc: &mut Value, which: Which, provider: &str, command: &str, on: bool) {
    change_bands(doc, which, |key, all| {
        all.retain(|b| b["CommandId"] != command);
        if on && key == "StartBands" {
            // Only its title, as the dock shows the commands that are not of extensions.
            all.push(json!({"ProviderId": provider, "CommandId": command, "ShowSubtitles": false}));
        }
    });
}

/// Shows or hides the titles (`ShowTitles`) or the subtitles (`ShowSubtitles`) of a band.
pub fn set_label(doc: &mut Value, which: Which, command: &str, label: &str, on: bool) {
    change_bands(doc, which, |_, all| all.iter_mut().filter(|b| b["CommandId"] == command).for_each(|b| b[label] = json!(on)));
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
pub const DOCK_BACKDROP_NAMES: &[&str] = &["Acrylic", "Mica", "MicaAlt", "Transparent"];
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
            // Saved as nothing when the user takes it away.
            dock_hotkey: doc.get("DockFocusHotkey").map_or(Some(DEFAULT_DOCK_HOTKEY), hotkey),
            dock_primary_first: flag("DockFocusPrimaryFirst", false),
            dock_across: flag("DockFocusAcrossMonitors", true),
            dock_remember: flag("DockRememberLastFocusedItem", true),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(id: &str, hardware: Option<&str>, primary: bool) -> Screen {
        Screen { id: id.into(), gdi: format!("gdi {id}"), hardware: hardware.map(String::from), primary }
    }

    #[test]
    fn each_screen_finds_what_is_saved_of_it() {
        let place = |id: &str, hardware, primary| Place { screen: screen(id, hardware, primary), ..Default::default() };
        let saved = [place("gone", Some("DEL-1-1"), true), place("B", None, false), place("gdi c", None, false)];
        // The same monitor in another port, the same port, and an older name.
        assert_eq!(places(&saved, &[screen("a", Some("DEL-1-1"), false), screen("b", None, false), screen("c", None, true)]), [Some(0), Some(1), Some(2)]);
        // A new primary one takes the place of the old one; another new one has none.
        assert_eq!(places(&saved, &[screen("x", None, true), screen("y", None, false)]), [Some(0), None]);
        // Twins are not told apart.
        assert_eq!(places(&saved, &[screen("x", Some("DEL-1-1"), false), screen("y", Some("DEL-1-1"), false)]), [None, None]);
    }

    #[test]
    fn a_screen_can_have_its_own_dock() {
        let screens = [screen("a", None, true), screen("b", None, false)];
        let on = |doc: &Value, n| Dock::read(&doc["DockSettings"]).on(&screens, n);
        let mut doc = json!({"DockSettings": {"Side": "Bottom", "DockSize": "Compact"}});
        // Without anything saved, only the primary one has it.
        assert!(on(&doc, 0).is_some_and(|d| d.small()) && on(&doc, 1).is_none());
        change_place(&mut doc, &screens, 1, |p| {
            p["Enabled"] = json!(true);
            p["Side"] = json!("Left");
        });
        let second = on(&doc, 1).unwrap();
        assert_eq!((second.side, second.small(), second.end.len(), on(&doc, 0).unwrap().side), (0, false, 3, 3));
        // With things of its own, what is changed there stays there, and what is pinned to the dock goes to both.
        own_things(&mut doc, &screens, 1, true);
        pin_to_dock(&mut doc, Which::Own("b"), "", "com.microsoft.cmdpal.home", false);
        pin_to_dock(&mut doc, Which::All, "Bookmarks", "b1", true);
        set_label(&mut doc, Which::Shared, "b1", "ShowTitles", false);
        let (first, second) = (on(&doc, 0).unwrap(), on(&doc, 1).unwrap());
        assert_eq!((first.start.len(), second.start.len(), first.start[1].titles, second.start[0].titles), (2, 1, false, true));
        assert_eq!(doc["DockSettings"]["MonitorConfigs"].as_array().unwrap().len(), 1);
        own_things(&mut doc, &screens, 1, false);
        assert_eq!(on(&doc, 1).unwrap().start.len(), 2);
        change_place(&mut doc, &screens, 0, |p| p["Enabled"] = json!(false));
        assert!(on(&doc, 0).is_none() && on(&doc, 1).is_some());
    }

    #[test]
    fn the_shortcut_of_the_dock_can_be_taken_away() {
        assert_eq!(Config::read(&json!({})).dock_hotkey, Some(DEFAULT_DOCK_HOTKEY));
        assert_eq!(Config::read(&json!({"DockFocusHotkey": hotkey_json(Hotkey::default())})).dock_hotkey, None);
        assert_eq!(Config::read(&json!({"DockFocusHotkey": null})).dock_hotkey, None);
    }
}
