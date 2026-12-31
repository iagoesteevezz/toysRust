//! PowerToys' "File Explorer" settings, read when a file is shown. Also its language and Windows'
//! light or dark mode.
use serde_json::Value;
use std::path::Path;
use windows::{Win32::System::Registry::*, core::w};

#[derive(Default)]
pub struct Settings {
    doc: Value,
    pub spanish: bool,
    pub dark: bool,
}

fn read(path: &Path) -> Value {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()).unwrap_or_default()
}

fn dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut _ as *mut _), Some(&mut size)) };
    light == 0
}

impl Settings {
    pub fn load() -> Settings {
        let portable = crate::preview::path().and_then(|dll| crate::portable::of(&dll)).map(|f| crate::portable::settings(&f));
        let root = portable.or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("Microsoft").join("PowerToys"))).unwrap_or_default();
        let language = read(&root.join("language.json"));
        let spanish = language["language"].as_str().is_some_and(|l| l.starts_with("es"));
        Settings { doc: read(&root.join("File Explorer").join("settings.json")), spanish, dark: dark() }
    }

    #[cfg(test)]
    pub fn of(properties: Value) -> Settings {
        Settings { doc: serde_json::json!({ "properties": properties }), ..Default::default() }
    }

    pub fn tr(&self, english: &'static str, spanish: &'static str) -> &'static str {
        if self.spanish { spanish } else { english }
    }

    fn get(&self, key: &str) -> &Value {
        let v = &self.doc["properties"][key];
        v.get("value").unwrap_or(v)
    }
    pub fn bool(&self, key: &str, default: bool) -> bool {
        self.get(key).as_bool().unwrap_or(default)
    }
    pub fn int(&self, key: &str, default: i64, range: std::ops::RangeInclusive<i64>) -> i64 {
        self.get(key).as_i64().unwrap_or(default).clamp(*range.start(), *range.end())
    }
    /// `#RRGGBB` or `#AARRGGBB` as 0xRRGGBB.
    fn color(&self, key: &str, default: u32) -> u32 {
        let text = self.get(key).as_str().and_then(|s| s.strip_prefix('#'));
        text.filter(|s| s.len() == 6 || s.len() == 8).and_then(|s| u32::from_str_radix(s, 16).ok()).map_or(default, |v| v & 0xFF_FFFF)
    }

    pub fn stl_color(&self) -> [u8; 3] {
        let [_, r, g, b] = self.color("stl-thumbnail-color-setting", 0xFFC924).to_be_bytes();
        [r, g, b]
    }

    /// The two colours of the squares behind an SVG drawing; twice the same for a plain one.
    pub fn svg_background(&self) -> (u32, u32) {
        match self.int("svg-previewer-background-color-mode", 0, 0..=2) {
            1 => {
                let c = self.color("svg-previewer-background-solid-color", 0xFFFFFF);
                (c, c)
            }
            // The light, medium and dark squares of PowerToys.
            2 => [(0xFFFFFF, 0xE5E5E5), (0x808080, 0x666666), (0x333333, 0x1F1F1F)][self.int("svg-previewer-background-checkered-shade", 0, 0..=2) as usize],
            _ => {
                let c = if self.dark { 0x1E1E1E } else { 0xFFFFFF };
                (c, c)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_powertoys_shapes_and_defaults() {
        let none = Settings::of(json!({}));
        assert_eq!((none.stl_color(), none.svg_background()), ([255, 201, 36], (0xFFFFFF, 0xFFFFFF)));
        let s = Settings::of(json!({"stl-thumbnail-color-setting": {"value": "#102030"}, "svg-previewer-background-color-mode": {"value": 1}, "svg-previewer-background-solid-color": {"value": "#FF0000"}, "x": {"value": 500}}));
        assert_eq!((s.stl_color(), s.svg_background(), s.int("x", 50, 2..=100)), ([16, 32, 48], (0xFF0000, 0xFF0000), 100));
    }
}
