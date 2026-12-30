//! Colors. Neutral tones are Windows' own Fluent tokens; the accent is the one chosen in Windows.
use crate::settings::Argb;
use windows::{
    Win32::{Graphics::Gdi::*, System::Registry::*, UI::{Accessibility::*, WindowsAndMessaging::*}},
    core::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    System,
    Light,
    Dark,
}

#[derive(Clone, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// The user's high contrast colors: no tints and no transparency.
    pub contrast: bool,
    /// The dark theme over pure black, for OLED screens.
    pub black: bool,
    pub back: Argb,
    pub ink: Argb,
    pub ink2: Argb,
    pub ink3: Argb,
    pub accent: Argb,
    pub on_accent: Argb,
    pub card: Argb,
    pub card_line: Argb,
    pub line: Argb,
    pub control: Argb,
    pub control_hover: Argb,
    pub control_press: Argb,
    pub control_line: Argb,
    /// Outline of an unchecked switch or a slider rail: visible on its own.
    pub strong_line: Argb,
    pub hover: Argb,
    pub press: Argb,
    /// Chosen item in the navigation or in a segmented choice.
    pub chosen: Argb,
    pub flyout: Argb,
    pub flyout_line: Argb,
    pub scrim: Argb,
    pub danger: Argb,
    pub warn: Argb,
    pub good: Argb,
}

const fn tone(alpha: u8, v: u8) -> Argb {
    Argb { a: alpha, r: v, g: v, b: v }
}

fn registry(key: PCWSTR, name: PCWSTR, buf: &mut [u8]) -> bool {
    let mut size = buf.len() as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_ANY, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.is_ok() && size as usize == buf.len()
}

/// Whether Windows asks apps to be dark.
pub fn system_dark() -> bool {
    let mut v = [1u8; 4];
    registry(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), &mut v) && v[0] == 0
}

/// Windows' accent in the shade meant for a dark or a light background.
fn accent(dark: bool) -> Argb {
    // Eight RGBA colors, from the lightest to the darkest; the last one is a complement.
    let mut p = [0u8; 32];
    if !registry(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent"), w!("AccentPalette"), &mut p) {
        return Argb::rgb(if dark { 0x4CC2FF } else { 0x005FB8 });
    }
    let i = if dark { 4 } else { 16 };
    Argb { a: 255, r: p[i], g: p[i + 1], b: p[i + 2] }
}

fn contrast_on() -> bool {
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as *mut _), Default::default()) }.is_ok() && hc.dwFlags.contains(HCF_HIGHCONTRASTON)
}

impl Theme {
    pub fn load(mode: Mode) -> Self {
        if contrast_on() {
            return Self::high_contrast(|i| {
                let c = unsafe { GetSysColor(i) };
                Argb { a: 255, r: c as u8, g: (c >> 8) as u8, b: (c >> 16) as u8 }
            });
        }
        let dark = match mode {
            Mode::System => system_dark(),
            m => m == Mode::Dark,
        };
        let theme = Self::plain(dark, crate::prefs::accent(dark).map_or_else(|| accent(dark), Argb::rgb));
        if crate::prefs::look().2 { theme.blackened() } else { theme }
    }

    /// Pure black behind and near black on it. The light theme and high contrast stay as they are.
    pub fn blackened(self) -> Self {
        if !self.dark || self.contrast {
            return self;
        }
        // Cards are translucent, so they come out near black; their outline has to be light.
        Self { black: true, back: Argb::rgb(0), flyout: Argb::rgb(0x141414), card_line: tone(0x19, 0xFF), ..self }
    }

    pub fn plain(dark: bool, accent: Argb) -> Self {
        // Black or white text, whichever reads better on the accent.
        let on_accent = if accent.luminance() > 0.3 { Argb::rgb(0x0A1420) } else { Argb::rgb(0xFFFFFF) };
        if dark {
            Self {
                dark,
                contrast: false,
                black: false,
                back: Argb::rgb(0x202020),
                ink: Argb::rgb(0xFFFFFF),
                ink2: tone(0xC5, 0xFF),
                ink3: tone(0x78, 0xFF),
                accent,
                on_accent,
                card: tone(0x0D, 0xFF),
                card_line: tone(0x19, 0),
                line: tone(0x12, 0xFF),
                control: tone(0x0F, 0xFF),
                control_hover: tone(0x17, 0xFF),
                control_press: tone(0x09, 0xFF),
                control_line: tone(0x18, 0xFF),
                strong_line: tone(0x8B, 0xFF),
                hover: tone(0x0C, 0xFF),
                press: tone(0x07, 0xFF),
                chosen: tone(0x1C, 0xFF),
                flyout: Argb::rgb(0x2B2B2C),
                flyout_line: tone(0x24, 0xFF),
                scrim: tone(0x80, 0),
                danger: Argb::rgb(0xFF7B70),
                warn: Argb::rgb(0xFCC94F),
                good: Argb::rgb(0x5FD08A),
            }
        } else {
            Self {
                dark,
                contrast: false,
                black: false,
                back: Argb::rgb(0xF3F3F3),
                ink: Argb::rgb(0x1B1B1D),
                ink2: tone(0xA3, 0),
                ink3: tone(0x80, 0),
                accent,
                on_accent,
                card: tone(0xB3, 0xFF),
                card_line: tone(0x0F, 0),
                line: tone(0x14, 0),
                control: tone(0xCC, 0xFF),
                control_hover: tone(0x90, 0xF6),
                control_press: tone(0x60, 0xF0),
                control_line: tone(0x1C, 0),
                strong_line: tone(0x90, 0),
                hover: tone(0x0A, 0),
                press: tone(0x06, 0),
                chosen: tone(0xFF, 0xFF),
                flyout: Argb::rgb(0xFBFBFC),
                flyout_line: tone(0x20, 0),
                scrim: tone(0x4D, 0),
                danger: Argb::rgb(0xC42B1C),
                warn: Argb::rgb(0x9D5D00),
                good: Argb::rgb(0x0F7B3F),
            }
        }
    }

    fn high_contrast(sys: impl Fn(SYS_COLOR_INDEX) -> Argb) -> Self {
        let (back, ink, button, face) = (sys(COLOR_WINDOW), sys(COLOR_WINDOWTEXT), sys(COLOR_BTNTEXT), sys(COLOR_BTNFACE));
        let (accent, on_accent) = (sys(COLOR_HIGHLIGHT), sys(COLOR_HIGHLIGHTTEXT));
        Self {
            dark: back.luminance() < 0.5,
            contrast: true,
            black: false,
            back,
            ink,
            ink2: ink,
            ink3: sys(COLOR_GRAYTEXT),
            accent,
            on_accent,
            card: back,
            card_line: ink,
            line: ink,
            control: face,
            control_hover: face,
            control_press: face,
            control_line: button,
            strong_line: button,
            hover: accent.alpha(0.35),
            press: accent.alpha(0.5),
            chosen: accent.alpha(0.35),
            flyout: back,
            flyout_line: ink,
            scrim: tone(0xA0, 0),
            danger: ink,
            warn: ink,
            good: ink,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast ratio of a translucent ink over an opaque background.
    fn ratio(ink: Argb, back: Argb) -> f32 {
        let over = back.mix(Argb { a: 255, ..ink }, ink.a as f32 / 255.);
        let (a, b) = (over.luminance() + 0.05, back.luminance() + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn texts_and_states_are_readable() {
        let chosen = crate::prefs::ACCENTS.iter().flat_map(|a| [(false, a.1), (true, a.2)]);
        let custom = [0, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0x808080, 0x0078D4, 0x202020, 0xF3F3F3];
        let custom = custom.into_iter().flat_map(|c| [false, true].map(|dark| (dark, crate::prefs::readable(c, dark))));
        let all = [(true, 0x4CC2FF), (false, 0x005FB8), (true, 0xFFB3B3), (false, 0x7A4B00)].into_iter().chain(chosen).chain(custom);
        for t in all.flat_map(|(dark, accent)| [Theme::plain(dark, Argb::rgb(accent)), Theme::plain(dark, Argb::rgb(accent)).blackened()]) {
            assert!(ratio(t.ink, t.back) > 12., "text");
            assert!(ratio(t.ink2, t.back) > 4.5, "secondary text");
            assert!(ratio(t.ink3, t.back) > 3., "placeholder");
            assert!(ratio(t.strong_line, t.back) > 3., "outlines");
            assert!(ratio(t.accent, t.back) > 3., "accent");
            assert!(ratio(t.on_accent, t.accent) > 4.5, "text on accent");
            for c in [t.warn, t.good, t.danger] {
                assert!(ratio(c, t.back) > 4.5, "status colors");
            }
        }
    }
}
