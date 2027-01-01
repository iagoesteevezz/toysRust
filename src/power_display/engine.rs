//! Finding the monitors and changing them, over any `Hardware`: the real one, or the tests' fake.
use super::{caps::{self, Caps}, data::{self, ProfileMonitor, Settings}};
use serde_json::{Value, json};

/// An active display, as Windows lists it.
#[derive(Clone, Debug, Default)]
pub struct Target {
    /// The device path without its class: stable between runs.
    pub id: String,
    pub name: String,
    /// `\\.\DISPLAY1`
    pub gdi: String,
    /// The number Windows' display settings show.
    pub number: u32,
    /// A built-in panel: never spoken to over DDC/CI.
    pub internal: bool,
}

/// A display that is plugged in, whether Windows uses it or not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    /// As in `Target`.
    pub id: String,
    pub name: String,
    pub internal: bool,
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mode {
    /// 0 to 3, as `DMDO_*`.
    pub orientation: u32,
    pub rate: u32,
    pub rates: Vec<u32>,
}

/// Everything that touches a monitor. Only the real one may run outside tests.
pub trait Hardware {
    fn targets(&mut self) -> Vec<Target>;
    fn screens(&mut self) -> Vec<Screen>;
    /// Adds a display to the desktop or takes it out, as Windows' settings do. Never the last one.
    fn connect(&mut self, id: &str, on: bool) -> bool;
    fn capabilities(&mut self, id: &str) -> Option<String>;
    /// (current, maximum) of a VCP code.
    fn read(&mut self, id: &str, code: u8) -> Option<(u32, u32)>;
    fn write(&mut self, id: &str, code: u8, value: u32) -> bool;
    /// Percent of a built-in panel; None if it is not one Windows can dim.
    fn panel(&mut self, id: &str) -> Option<u32>;
    fn set_panel(&mut self, id: &str, percent: u32) -> bool;
    fn mode(&mut self, gdi: &str) -> Option<Mode>;
    fn set_orientation(&mut self, gdi: &str, orientation: u32) -> bool;
    fn set_rate(&mut self, gdi: &str, rate: u32) -> bool;
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub gdi: String,
    pub number: u32,
    pub internal: bool,
    pub caps_raw: String,
    pub caps: Caps,
    /// Percentages.
    pub brightness: u32,
    pub contrast: u32,
    pub volume: u32,
    /// Raw maximum of brightness, contrast and volume.
    pub max: [u32; 3],
    /// Whether the brightness shown is one that was read.
    pub brightness_read: bool,
    /// Current values of the codes with a fixed list.
    pub color: u32,
    pub input: u32,
    pub power: u32,
    pub mode: Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feature {
    Brightness,
    Contrast,
    Volume,
    ColorTemperature,
    InputSource,
    PowerState,
    Rotation,
    RefreshRate,
}

impl Feature {
    fn code(self) -> u8 {
        match self {
            Self::Brightness => caps::BRIGHTNESS,
            Self::Contrast => caps::CONTRAST,
            Self::Volume => caps::VOLUME,
            Self::ColorTemperature => caps::COLOR_PRESET,
            Self::InputSource => caps::INPUT_SOURCE,
            Self::PowerState => caps::POWER_MODE,
            Self::Rotation | Self::RefreshRate => 0,
        }
    }
    /// Its place in `max`, if it is a range.
    fn range(self) -> Option<usize> {
        [Self::Brightness, Self::Contrast, Self::Volume].iter().position(|f| *f == self)
    }
    /// The name in `monitor_state.json`.
    fn saved(self) -> Option<&'static str> {
        match self {
            Self::Brightness => Some("brightness"),
            Self::Contrast => Some("contrast"),
            Self::Volume => Some("volume"),
            Self::ColorTemperature => Some("colorTemperature"),
            Self::RefreshRate => Some("refreshRate"),
            _ => None,
        }
    }
}

impl Monitor {
    pub fn supports(&self, f: Feature) -> bool {
        match f {
            Feature::Brightness if self.internal => true,
            Feature::Rotation => true,
            Feature::RefreshRate => self.mode.rates.len() > 1,
            _ => !self.internal && self.caps.has(f.code()),
        }
    }
    pub fn value(&self, f: Feature) -> u32 {
        match f {
            Feature::Brightness => self.brightness,
            Feature::Contrast => self.contrast,
            Feature::Volume => self.volume,
            Feature::ColorTemperature => self.color,
            Feature::InputSource => self.input,
            Feature::PowerState => self.power,
            Feature::Rotation => self.mode.orientation,
            Feature::RefreshRate => self.mode.rate,
        }
    }
    pub fn put(&mut self, f: Feature, v: u32) {
        match f {
            Feature::Brightness => self.brightness = v,
            Feature::Contrast => self.contrast = v,
            Feature::Volume => self.volume = v,
            Feature::ColorTemperature => self.color = v,
            Feature::InputSource => self.input = v,
            Feature::PowerState => self.power = v,
            Feature::Rotation => self.mode.orientation = v,
            Feature::RefreshRate => self.mode.rate = v,
        }
    }
    /// Whether the flyout shows the control: the monitor has it and the user did not turn it off.
    pub fn shown(&self, f: Feature, s: &Settings) -> bool {
        // PowerToys' defaults: contrast and volume on where supported, the rest off.
        let (flag, default) = match f {
            Feature::Brightness => return self.supports(f),
            Feature::Contrast => ("enableContrast", true),
            Feature::Volume => ("enableVolume", true),
            Feature::ColorTemperature => ("enableColorTemperature", false),
            Feature::InputSource => ("enableInputSource", false),
            Feature::PowerState => ("enablePowerState", false),
            Feature::Rotation => ("enableRotation", false),
            Feature::RefreshRate => ("enableRefreshRate", false),
        };
        self.supports(f) && s.entry(&self.id).and_then(|m| m[flag].as_bool()).unwrap_or(default)
    }
    pub fn hidden(&self, s: &Settings) -> bool {
        s.entry(&self.id).is_some_and(|m| m["isHidden"].as_bool() == Some(true))
    }

    /// PowerToys' `MonitorInfo`.
    pub fn entry(&self, now: &str) -> Value {
        let has = |f| self.supports(f);
        json!({
            "name": self.name,
            "monitorNumber": self.number,
            "id": self.id,
            "communicationMethod": if self.internal { "WMI" } else { "DDC/CI" },
            "currentBrightness": self.brightness,
            "colorTemperatureVcp": self.color,
            "contrast": self.contrast,
            "volume": self.volume,
            "isHidden": false,
            "enableContrast": has(Feature::Contrast),
            "enableVolume": has(Feature::Volume),
            "enableInputSource": false,
            "enableRotation": false,
            "enableColorTemperature": false,
            "enablePowerState": false,
            "enableRefreshRate": false,
            "lastSeenUtc": now,
            "capabilitiesRaw": self.caps_raw,
            "vcpCodesFormatted": data::formatted_codes(&self.caps),
            "supportsBrightness": has(Feature::Brightness),
            "supportsContrast": has(Feature::Contrast),
            "supportsColorTemperature": has(Feature::ColorTemperature),
            "supportsVolume": has(Feature::Volume),
            "supportsInputSource": has(Feature::InputSource),
            "supportsPowerState": has(Feature::PowerState),
            "supportsRefreshRate": has(Feature::RefreshRate),
        })
    }
}

/// Monitors whose DDC/CI is known to hang Windows (PowerToys' list).
const BLACKLIST: [&str; 2] = ["LTM2C02", "GSM7714"];

pub fn percent(current: u32, maximum: u32) -> u32 {
    (current.min(maximum) * 100 + maximum / 2).checked_div(maximum).unwrap_or(0)
}
pub fn raw(percent: u32, maximum: u32) -> u32 {
    (percent.min(100) * maximum + 50) / 100
}

/// A name for the monitors that have none of their own.
pub fn named(name: &str, internal: bool) -> String {
    match name {
        n if !n.is_empty() && !n.contains("Generic") && !n.contains("PnP") => n.into(),
        _ if internal => "Built-in display".into(),
        _ => "External Display".into(),
    }
}

/// Every monitor that can be controlled. With `max_compat`, one whose capabilities cannot be read is
/// asked about brightness, contrast and volume one by one. Without it, those are only counted.
pub fn discover(hw: &mut dyn Hardware, max_compat: bool) -> (Vec<Monitor>, usize) {
    let (mut found, mut silent) = (vec![], 0);
    for t in hw.targets() {
        let edid = t.id.split('#').nth(1).unwrap_or("");
        if t.id.is_empty() || BLACKLIST.iter().any(|b| b.eq_ignore_ascii_case(edid)) {
            continue;
        }
        let mut m = Monitor { id: t.id.clone(), name: t.name.clone(), gdi: t.gdi.clone(), number: t.number, internal: t.internal, mode: hw.mode(&t.gdi).unwrap_or_default(), ..Default::default() };
        if t.internal {
            let Some(b) = hw.panel(&t.id) else { continue };
            (m.brightness, m.brightness_read) = (b.min(100), true);
        } else {
            // The hardware asks as many times as PowerToys does.
            let text = hw.capabilities(&t.id).filter(|s| !s.is_empty());
            m.caps = text.as_deref().map(caps::parse).unwrap_or_default();
            m.caps_raw = text.unwrap_or_default();
            if m.caps.codes.is_empty() {
                if !max_compat {
                    silent += 1;
                    continue;
                }
                for code in [caps::BRIGHTNESS, caps::CONTRAST, caps::VOLUME] {
                    if hw.read(&t.id, code).is_some_and(|(c, max)| max > 0 && c <= max) {
                        m.caps.codes.insert(code, vec![]);
                    }
                }
                if m.caps.codes.is_empty() {
                    continue;
                }
            }
            for f in [Feature::Brightness, Feature::Contrast, Feature::Volume] {
                let i = f.range().unwrap();
                m.max[i] = 100;
                if m.supports(f)
                    && let Some((current, max)) = hw.read(&t.id, f.code()).filter(|(c, max)| *max > 0 && c <= max)
                {
                    m.max[i] = max;
                    m.put(f, percent(current, max));
                    m.brightness_read |= f == Feature::Brightness;
                }
            }
            if !m.brightness_read {
                m.brightness = 50;
            }
            for f in [Feature::ColorTemperature, Feature::InputSource, Feature::PowerState] {
                if m.supports(f)
                    && let Some((current, _)) = hw.read(&t.id, f.code())
                {
                    // Only the low byte counts for these.
                    m.put(f, current & 0xFF);
                }
            }
        }
        m.name = named(&m.name, m.internal);
        found.push(m);
    }
    found.sort_by_key(|m| m.number);
    (found, silent)
}

/// Changes one thing of one monitor. Values the monitor does not offer are not sent to it.
pub fn set(hw: &mut dyn Hardware, m: &mut Monitor, f: Feature, value: u32) -> bool {
    if !m.supports(f) {
        return false;
    }
    let value = if f.range().is_some() { value.min(100) } else { value };
    let ok = match f {
        Feature::Rotation => value <= 3 && hw.set_orientation(&m.gdi, value),
        Feature::RefreshRate => m.mode.rates.contains(&value) && hw.set_rate(&m.gdi, value),
        Feature::Brightness if m.internal => hw.set_panel(&m.id, value),
        _ => match f.range() {
            Some(i) => hw.write(&m.id, f.code(), raw(value, m.max[i])),
            None => m.caps.values(f.code()).contains(&value) && hw.write(&m.id, f.code(), value),
        },
    };
    if ok {
        m.put(f, value);
    }
    ok
}

/// What a profile changes: only monitors that are here and controls that are in use.
pub fn profile_changes(monitors: &[Monitor], s: &Settings, profile: &[ProfileMonitor]) -> Vec<(String, Feature, u32)> {
    let mut changes = vec![];
    for p in profile {
        let Some(m) = monitors.iter().find(|m| data::same_id(&m.id, &p.id)) else { continue };
        let wanted = [(Feature::Brightness, p.brightness), (Feature::Contrast, p.contrast), (Feature::Volume, p.volume)];
        let wanted = wanted.into_iter().map(|(f, v)| (f, v.map(|v| v.clamp(0, 100) as u32))).chain([(Feature::ColorTemperature, p.color_temperature)]);
        changes.extend(wanted.filter_map(|(f, v)| Some((m.id.clone(), f, v.filter(|_| m.shown(f, s))?))));
    }
    changes
}

/// Keeps what was set in `monitor_state.json`, to restore it the next time.
pub fn record(state: &mut Value, id: &str, f: Feature, value: u32, now: &str) {
    let Some(key) = f.saved() else { return };
    if !state.is_object() {
        *state = json!({});
    }
    if !state["monitors"].is_object() {
        state["monitors"] = json!({});
    }
    let entry = &mut state["monitors"][id];
    entry[key] = json!(value);
    entry["lastUpdated"] = json!(now);
    state["lastUpdated"] = json!(now);
}

/// What to set back at startup, from the saved state.
pub fn restore_changes(monitors: &[Monitor], s: &Settings, state: &Value) -> Vec<(String, Feature, u32)> {
    let mut changes = vec![];
    for m in monitors {
        let saved = &state["monitors"][&m.id];
        for f in [Feature::Brightness, Feature::Contrast, Feature::Volume, Feature::ColorTemperature, Feature::RefreshRate] {
            if let Some(v) = f.saved().and_then(|k| saved[k].as_u64())
                && m.shown(f, s)
            {
                changes.push((m.id.clone(), f, v as u32));
            }
        }
    }
    changes
}

/// The brightness the "All displays" slider starts at: that of the lowest numbered linked monitor.
pub fn linked_seed(monitors: &[Monitor], s: &Settings) -> Option<u32> {
    monitors
        .iter()
        .filter(|m| m.supports(Feature::Brightness) && !s.excluded(&m.id))
        .min_by_key(|m| (if m.number == 0 { u32::MAX } else { m.number }, &m.id))
        .map(|m| m.brightness)
}

/// New brightness of each monitor the wheel over the tray icon moves, or the shortcuts, which work with the wheel off too.
pub fn wheel_changes(monitors: &[Monitor], s: &Settings, mode: data::WheelMode, primary: &str, delta: i32) -> Vec<(String, Feature, u32)> {
    use data::WheelMode::*;
    monitors
        .iter()
        .filter(|m| mode != Off && m.brightness_read && !m.hidden(s) && (mode != Primary || m.gdi.eq_ignore_ascii_case(primary)))
        .map(|m| (m.id.clone(), Feature::Brightness, (m.brightness as i32 + delta).clamp(0, 100) as u32))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::power_display::caps::tests::{P2416D, U3011};
    use std::collections::HashMap;

    /// A desk that exists only in memory.
    #[derive(Default)]
    pub struct Fake {
        pub targets: Vec<Target>,
        /// Plugged in but not used.
        pub off: Vec<Target>,
        pub caps: HashMap<String, String>,
        pub values: HashMap<(String, u8), (u32, u32)>,
        pub panel: Option<u32>,
        pub writes: Vec<(String, u8, u32)>,
    }

    impl Fake {
        /// A Dell with a range of 0 to 80 in its brightness, a U3011 and a laptop panel.
        pub fn desk() -> Self {
            let target = |id: &str, name: &str, number, internal| Target { id: format!(r"\\?\DISPLAY#{id}"), name: name.into(), gdi: format!(r"\\.\DISPLAY{number}"), number, internal };
            let mut f = Self { targets: vec![target("DELA0EB#1", "DELL P2416D", 2, false), target("DEL4064#2", "DELL U3011", 3, false), target("BOE0900#3", "", 1, true)], panel: Some(70), ..Default::default() };
            let (a, b) = (f.targets[0].id.clone(), f.targets[1].id.clone());
            f.caps.insert(a.clone(), P2416D.into());
            f.caps.insert(b.clone(), U3011.into());
            for (code, v) in [(0x10, (40, 80)), (0x12, (75, 100)), (0x14, (5, 0x0C)), (0x60, (0x0F, 0x12)), (0xD6, (1, 5))] {
                f.values.insert((a.clone(), code), v);
                f.values.insert((b.clone(), code), v);
            }
            f
        }
    }

    impl Hardware for Fake {
        fn targets(&mut self) -> Vec<Target> {
            self.targets.clone()
        }
        fn screens(&mut self) -> Vec<Screen> {
            let all = self.targets.iter().map(|t| (t, true)).chain(self.off.iter().map(|t| (t, false)));
            all.map(|(t, on)| Screen { id: t.id.clone(), name: named(&t.name, t.internal), internal: t.internal, on }).collect()
        }
        fn connect(&mut self, id: &str, on: bool) -> bool {
            let (from, to) = if on { (&mut self.off, &mut self.targets) } else { (&mut self.targets, &mut self.off) };
            let Some(i) = from.iter().position(|t| t.id == id).filter(|_| on || from.len() > 1) else { return false };
            to.push(from.remove(i));
            true
        }
        fn capabilities(&mut self, id: &str) -> Option<String> {
            self.caps.get(id).cloned()
        }
        fn read(&mut self, id: &str, code: u8) -> Option<(u32, u32)> {
            self.values.get(&(id.into(), code)).copied()
        }
        fn write(&mut self, id: &str, code: u8, value: u32) -> bool {
            self.writes.push((id.into(), code, value));
            true
        }
        fn panel(&mut self, _id: &str) -> Option<u32> {
            self.panel
        }
        fn set_panel(&mut self, id: &str, percent: u32) -> bool {
            self.writes.push((id.into(), 0, percent));
            true
        }
        fn mode(&mut self, _gdi: &str) -> Option<Mode> {
            Some(Mode { orientation: 0, rate: 60, rates: vec![60, 75] })
        }
        fn set_orientation(&mut self, gdi: &str, o: u32) -> bool {
            self.writes.push((gdi.into(), 1, o));
            true
        }
        fn set_rate(&mut self, gdi: &str, rate: u32) -> bool {
            self.writes.push((gdi.into(), 2, rate));
            true
        }
    }

    fn settings(monitors: Vec<Value>) -> Settings {
        Settings { monitors, ..Settings::read(&Value::Null) }
    }

    #[test]
    fn discovery_reads_and_scales() {
        let mut hw = Fake::desk();
        let m = discover(&mut hw, false).0;
        assert_eq!(m.iter().map(|m| (m.number, m.name.as_str(), m.internal)).collect::<Vec<_>>(), [(1, "Built-in display", true), (2, "DELL P2416D", false), (3, "DELL U3011", false)]);
        assert_eq!((m[0].brightness, m[0].supports(Feature::Contrast)), (70, false));
        assert_eq!((m[1].brightness, m[1].max[0], m[1].contrast, m[1].color, m[1].input, m[1].power), (50, 80, 75, 5, 15, 1));
        assert!(hw.writes.is_empty(), "discovering must not change anything");
    }

    #[test]
    fn a_silent_monitor_needs_max_compatibility() {
        let mut hw = Fake::desk();
        hw.caps.clear();
        hw.panel = None;
        assert_eq!(discover(&mut hw, false), (vec![], 2));
        let (m, silent) = discover(&mut hw, true);
        assert_eq!(silent, 0);
        assert_eq!(m.len(), 2);
        assert!(m[0].supports(Feature::Brightness) && !m[0].supports(Feature::InputSource));
        // The blacklisted one is never asked.
        hw.targets[0].id = r"\\?\DISPLAY#GSM7714#9".into();
        hw.values.insert((hw.targets[0].id.clone(), 0x10), (1, 100));
        assert_eq!(discover(&mut hw, true).0.len(), 1);
    }

    #[test]
    fn writes_are_scaled_and_checked() {
        let mut hw = Fake::desk();
        let mut m = discover(&mut hw, false).0;
        assert!(set(&mut hw, &mut m[1], Feature::Brightness, 25));
        assert!(set(&mut hw, &mut m[0], Feature::Brightness, 130));
        assert!(set(&mut hw, &mut m[1], Feature::InputSource, 0x11));
        // Not in the monitor's list, not supported, not a rate of its.
        assert!(!set(&mut hw, &mut m[1], Feature::InputSource, 0x12));
        assert!(!set(&mut hw, &mut m[1], Feature::Volume, 10));
        assert!(!set(&mut hw, &mut m[1], Feature::RefreshRate, 144));
        let written: Vec<_> = hw.writes.iter().map(|w| (w.1, w.2)).collect();
        assert_eq!(written, [(0x10, 20), (0, 100), (0x60, 0x11)]);
        assert_eq!((m[1].brightness, m[0].brightness), (25, 100));
    }

    #[test]
    fn profiles_and_restore_only_touch_what_is_in_use() {
        let mut hw = Fake::desk();
        let m = discover(&mut hw, false).0;
        let id = m[1].id.clone();
        let profile = [ProfileMonitor { id: id.to_uppercase(), brightness: Some(30), contrast: Some(40), volume: Some(50), color_temperature: Some(8) }, ProfileMonitor { id: "gone".into(), brightness: Some(1), ..Default::default() }];
        let got = profile_changes(&m, &settings(vec![]), &profile);
        assert_eq!(got, [(id.clone(), Feature::Brightness, 30), (id.clone(), Feature::Contrast, 40)]);
        let s = settings(vec![json!({"id": id, "enableContrast": false, "enableColorTemperature": true})]);
        assert_eq!(profile_changes(&m, &s, &profile).iter().map(|c| c.1).collect::<Vec<_>>(), [Feature::Brightness, Feature::ColorTemperature]);

        let mut state = Value::Null;
        record(&mut state, &id, Feature::Brightness, 33, "now");
        record(&mut state, &id, Feature::InputSource, 17, "now");
        assert_eq!(state["monitors"][&id], json!({"brightness": 33, "lastUpdated": "now"}));
        assert_eq!(restore_changes(&m, &s, &state), [(id, Feature::Brightness, 33)]);
    }

    #[test]
    fn linked_and_wheel() {
        let mut hw = Fake::desk();
        let m = discover(&mut hw, false).0;
        let mut s = settings(vec![]);
        assert_eq!(linked_seed(&m, &s), Some(70));
        s.excluded = vec![m[0].id.clone()];
        assert_eq!(linked_seed(&m, &s), Some(50));
        assert!(wheel_changes(&m, &s, s.wheel_mode, "", 5).is_empty());
        s.wheel_mode = data::WheelMode::Primary;
        assert_eq!(wheel_changes(&m, &s, s.wheel_mode, r"\\.\display2", -60), [(m[1].id.clone(), Feature::Brightness, 0)]);
        s.wheel_mode = data::WheelMode::All;
        assert_eq!(wheel_changes(&m, &s, s.wheel_mode, "", 5).len(), 3);
    }
}
