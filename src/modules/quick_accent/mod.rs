//! Quick Accent: hold a letter and press Space or an arrow to type one of its accented forms.
use super::{Cx, Module};
use crate::{app::log_err, comp, material::{self, Kind}, prefs, win, settings::{Argb, Props, Store}, sys::{self, Event, HookKey, KeyRemap, WinEventHook}};
use crate::ui::{gfx::{BODY, Cmd, Renderer, Style, TextEngine, Wrap, rect}, glass::{self, Glass}, theme::{Mode, Theme}};
use gesture::{Action, Gesture, LEFT, SPACE, Timing, World};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
use windows::{
    UI::ViewManagement::UIColorType,
    Win32::{
        Foundation::*,
        Globalization::{U_ZERO_ERROR, U_UNICODE_CHAR_NAME, u_charName},
        Graphics::{DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER, Dwm::*, Gdi::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

mod gesture;
pub(crate) mod picker;
#[cfg(test)]
mod tests;

pub const KEY: &str = "QuickAccent";
/// Sizes of PowerToys' bar, in DIPs.
const ITEM: f64 = 48.;
const ROW: f64 = 92.;
const DESCRIPTION: f64 = 36.;
const MARGIN: f64 = 24.;

#[derive(Default)]
struct Rules {
    timing: Timing,
    accents: Vec<u32>,
    no_games: bool,
    excluded: Vec<String>,
}

/// The part that lives in the keyboard hook: it only decides, the module acts later.
struct Filter {
    wake: usize,
    rules: RefCell<Rules>,
    gesture: RefCell<Gesture>,
    actions: RefCell<Vec<Action>>,
}

struct Windows<'a>(&'a Rules);

impl World for Windows<'_> {
    fn has_accents(&self, vk: u32) -> bool {
        self.0.accents.contains(&vk)
    }
    fn held(&self, vk: u32) -> bool {
        sys::is_down(VIRTUAL_KEY(vk as u16))
    }
    fn blocking_modifier(&self) -> bool {
        sys::is_down(VK_CONTROL) || sys::is_down(VK_MENU) || sys::win_down()
    }
    fn suppressed(&self) -> bool {
        self.0.no_games && sys::game_mode() || sys::is_excluded(unsafe { GetForegroundWindow() }, &self.0.excluded)
    }
    fn now(&self) -> u64 {
        sys::now()
    }
}

impl KeyRemap for Filter {
    fn key(&self, k: &HookKey) -> bool {
        if k.sys {
            return false;
        }
        let rules = self.rules.borrow();
        let mut actions = self.actions.borrow_mut();
        let idle = actions.is_empty();
        let mut gesture = self.gesture.borrow_mut();
        let swallow = if k.down {
            gesture.down(k.vk, rules.timing, &Windows(&rules), &mut actions)
        } else {
            gesture.up(k.vk, &Windows(&rules), &mut actions);
            false
        };
        if idle && !actions.is_empty() {
            sys::push(Event::Timer(self.wake));
        }
        swallow
    }
}

/// The bar of one gesture.
struct Bar {
    characters: Vec<String>,
    descriptions: Vec<String>,
    selected: Option<usize>,
    shift_at_start: bool,
    foreground: HWND,
    window: Option<HWND>,
    /// What draws it, made with the window.
    drawing: Option<Drawing>,
}

struct Drawing {
    renderer: Renderer,
    text: TextEngine,
    /// The glass it is made of; None is solid.
    look: Option<material::Glass>,
    /// Kept for as long as the window.
    _glass: Option<Glass>,
}

impl Drop for Bar {
    fn drop(&mut self) {
        // What draws in the window goes before it.
        self.drawing = None;
        if let Some(w) = self.window {
            let _ = unsafe { DestroyWindow(w) };
        }
    }
}

pub struct QuickAccent {
    cx: Cx,
    filter: Rc<Filter>,
    languages: String,
    position: String,
    description: bool,
    by_usage: bool,
    from_left: bool,
    usage: picker::Usage,
    used: bool,
    bar: Option<Bar>,
    _foreground: Option<WinEventHook>,
}

pub(crate) fn name_of(c: char) -> String {
    let mut name = [0u8; 128];
    let mut error = U_ZERO_ERROR;
    let n = unsafe { u_charName(c as i32, U_UNICODE_CHAR_NAME, PSTR(name.as_mut_ptr()), name.len() as i32, &mut error) };
    String::from_utf8_lossy(&name[..(n.max(0) as usize).min(name.len())]).into_owned()
}

fn read_usage(v: &Value) -> picker::Usage {
    let counts = v["CharacterUsageCounters"].as_object();
    counts.into_iter().flatten().map(|(c, n)| (c.clone(), (n.as_u64().unwrap_or(0), v["CharacterUsageTimestamp"][c].as_u64().unwrap_or(0)))).collect()
}

fn usage_json(usage: &picker::Usage) -> Value {
    let pick = |f: fn(&(u64, u64)) -> u64| usage.iter().map(|(c, u)| (c.clone(), json!(f(u)))).collect::<serde_json::Map<_, _>>();
    json!({"CharacterUsageCounters": pick(|u| u.0), "CharacterUsageTimestamp": pick(|u| u.1)})
}

/// Backspace over the letter if `over`, then the text.
fn insert(text: &str, over: bool) {
    let key = |vk: VIRTUAL_KEY, scan, flags| KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, ..Default::default() };
    if over {
        sys::send_tagged(&[key(VK_BACK, 0, Default::default()), key(VK_BACK, 0, KEYEVENTF_KEYUP)]);
        // Some programs, like Terminal, ignore the text without a little wait.
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let units: Vec<_> = text.encode_utf16().flat_map(|u| [key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE), key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect();
    sys::send_tagged(&units);
}

impl QuickAccent {
    pub fn new(cx: Cx) -> Self {
        let filter = Rc::new(Filter { wake: cx.timer(0), rules: Default::default(), gesture: Default::default(), actions: Default::default() });
        let usage = read_usage(&Store::read(&cx.store.root.join(KEY).join("UsageInfo.json")).unwrap_or_default());
        sys::set_remap(cx.index, Some(filter.clone()));
        Self {
            cx, filter, usage, languages: "ALL".into(), position: "Top center".into(), description: false, by_usage: false, from_left: false, used: false, bar: None,
            _foreground: WinEventHook::new(EVENT_SYSTEM_FOREGROUND, 0),
        }
    }

    fn cancel(&mut self) {
        sys::kill_timer(self.cx.timer(1));
        self.bar = None;
    }
    fn reset(&mut self) {
        self.filter.gesture.borrow_mut().reset();
        self.filter.actions.borrow_mut().clear();
        self.cancel();
    }

    fn summon(&mut self, letter: u32, delay: u32) {
        self.cancel();
        let usage_file = self.cx.store.root.join(KEY).join("UsageInfo.json");
        if !self.by_usage && !self.usage.is_empty() {
            self.usage.clear();
            let _ = std::fs::remove_file(usage_file);
        }
        let shift = sys::is_down(VK_SHIFT);
        let caps = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0;
        let characters = picker::rank(picker::characters(letter, &self.languages), shift || caps, self.by_usage.then_some(&self.usage));
        if characters.is_empty() {
            return;
        }
        let descriptions = if self.description { characters.iter().map(|c| picker::describe(c, name_of)).collect() } else { vec![] };
        self.bar = Some(Bar { characters, descriptions, selected: None, shift_at_start: shift, foreground: unsafe { GetForegroundWindow() }, window: None, drawing: None });
        sys::set_timer(self.cx.timer(1), delay.max(1));
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Show { letter, delay } => self.summon(letter, delay),
            Action::Cancel => self.cancel(),
            Action::Next { trigger, shift } => {
                let from_left = self.from_left;
                let Some(bar) = &mut self.bar else { return };
                // In case the hook missed Shift; not if it was already held to type a capital.
                let shift = shift || sys::is_down(VK_SHIFT) && !bar.shift_at_start;
                bar.selected = Some(picker::select(bar.selected, bar.characters.len(), trigger, shift, from_left));
                self.paint();
                self.announce();
            }
            Action::Accept => {
                if let Some(c) = self.bar.as_ref().and_then(|b| Some(b.characters[b.selected?].clone())) {
                    insert(&c, true);
                    if self.by_usage {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                        let entry = self.usage.entry(c).or_default();
                        (entry.0, entry.1, self.used) = (entry.0 + 1, now, true);
                    }
                }
                self.cancel();
            }
            Action::Abort(trigger) => {
                match trigger {
                    Some(SPACE) => insert(" ", false),
                    Some(t) => {
                        let vk = if t == LEFT { VK_LEFT } else { VK_RIGHT };
                        let key = |flags| KEYBDINPUT { wVk: vk, dwFlags: KEYEVENTF_EXTENDEDKEY | flags, ..Default::default() };
                        sys::send_tagged(&[key(Default::default()), key(KEYEVENTF_KEYUP)]);
                    }
                    None => {}
                }
                self.cancel();
            }
        }
    }

    /// Puts the bar on the screen of the active window.
    fn show(&mut self) -> Result<()> {
        let Some(bar) = &mut self.bar else { return Ok(()) };
        let hwnd = sys::create_overlay(WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, RECT::default())?;
        // Its name for assistive programs, as PowerToys'.
        let _ = unsafe { SetWindowTextW(hwnd, w!("Quick Accent")) };
        bar.window = Some(hwnd);
        let round = DWMWCP_ROUND;
        let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4) };
        // Acrylic, as PowerToys' bar, unless another material or a solid one was chosen.
        let theme = Theme::load(Mode::System);
        let choice = prefs::material();
        let kind = choice.now(true, false, theme.contrast || material::system_plain());
        let look = material::layer(kind, true, choice.glass);
        let mut glass = None;
        let look = look.filter(|g| glass::dress(hwnd, Kind::Glass, g.frost, g.saturation, &mut glass));
        bar.drawing = Some(Drawing { renderer: Renderer::for_window(hwnd, (1, 1))?, text: TextEngine::new()?, look, _glass: glass });
        self.paint();
        Ok(())
    }

    /// Screen readers hear the chosen character, as they do from PowerToys' list.
    fn announce(&self) {
        let Some(bar) = &self.bar else { return };
        let (Some(window), Some(at)) = (bar.window, bar.selected) else { return };
        let mut text = bar.characters[at].clone();
        if let Some(d) = bar.descriptions.get(at) {
            text = format!("{text} {d}");
        }
        crate::ui::access::say(window, &text);
    }

    /// Sizes, places and draws the window, if it is up.
    fn paint(&mut self) {
        let Some(bar) = &mut self.bar else { return };
        let (Some(hwnd), Some(d)) = (bar.window, &mut bar.drawing) else { return };
        unsafe {
            let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let _ = GetGUIThreadInfo(0, &mut info);
            let monitor = MonitorFromWindow(info.hwndActive, MONITOR_DEFAULTTONEAREST);
            let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(monitor, &mut screen);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let (work, dpi) = (screen.rcWork, dx as f64 / 96.);
            let s = |v: f64| (v * dpi).round() as i32;
            let big = Style { size: 18., wrap: Wrap::No, ..BODY };
            let small = Style { size: 12., wrap: Wrap::No, ..BODY };

            // Two lines of margin, border and rounding around the items.
            let chrome = MARGIN * 2. + 3.;
            let mut widest = 0.;
            if self.description {
                for text in &bar.descriptions {
                    // It can take two lines.
                    widest = f64::max(widest, d.text.layout(text, small, 1e5).w as f64 / 2. + 24. + chrome);
                }
            }
            let size = (
                picker::width(bar.characters.len(), ITEM, chrome, widest, (work.right - work.left) as f64 / dpi - 150.),
                ROW + if self.description { DESCRIPTION } else { 0. },
            );
            let (x, y) = picker::place(&self.position, (work.left as f64, work.top as f64, (work.right - work.left) as f64, (work.bottom - work.top) as f64), size, dpi);
            let (w, h) = (s(size.0 - MARGIN * 2.), s(size.1 - MARGIN - 16.));
            let (vw, vh) = ((w as f64 / dpi) as f32, (h as f64 / dpi) as f32);

            let theme = Theme::load(Mode::System);
            let dark = win::light_theme(w!("AppsUseLightTheme")) == Some(false);
            let (back, fore, faint, line) = if dark { (0x2B2B2B, 0xFFFFFF, 0xC5C5C5, 0x404040) } else { (0xF9F9F9, 0x1A1A1A, 0x5F5F5F, 0xE0E0E0) };
            let thumb_color = if dark { 0x9F9F9F } else { 0x8A8A8A };
            let [mut back, mut fore, mut faint, line, thumb_color] = [back, fore, faint, line, thumb_color].map(Argb::rgb);
            let mut accent = comp::ui_color(if dark { UIColorType::AccentLight2 } else { UIColorType::AccentDark1 }).unwrap_or(Argb::rgb(0x0067C0));
            let mut on_accent = Argb::rgb(if dark { 0 } else { 0xFFFFFF });
            if theme.contrast {
                (back, fore, faint, accent, on_accent) = (theme.back, theme.ink, theme.ink, theme.accent, theme.on_accent);
            }
            let under = match d.look {
                Some(g) => {
                    faint = material::over(material::glass_inks(dark).0, back);
                    material::glass_back(g, dark, back, Argb { a: 0, ..back }).0
                }
                None => back,
            };

            // Centered; if they do not fit, scrolled so the selection is in view.
            let item = ITEM as f32;
            let all = item * bar.characters.len() as f32;
            let start = if all <= vw { (vw - all) / 2. } else { -(bar.selected.map_or(0., |i| i as f32 * item + item / 2. - vw / 2.)).clamp(0., all - vw) };
            let mut cmds = vec![];
            for (i, c) in bar.characters.iter().enumerate() {
                let left = start + i as f32 * item;
                let chosen = bar.selected == Some(i);
                if chosen {
                    cmds.push(Cmd::Fill { r: rect(left + 7., 7., item - 14., item - 14.), radius: 4., c: accent });
                }
                let l = d.text.layout(c, big, item * 2.);
                cmds.push(Cmd::Text { x: left + (item - l.w) / 2., y: (item - l.h) / 2., l, c: if chosen { on_accent } else { fore } });
            }

            // The thin scroll bar of a list that does not fit.
            if all > vw {
                let track = vw - 16.;
                let thumb = (track * vw / all).max(30.);
                let left = 8. + (track - thumb) * -start / (all - vw);
                cmds.push(Cmd::Fill { r: rect(left, item + 1., thumb, 2.), radius: 0., c: thumb_color });
            }

            if self.description {
                let top = (ROW - MARGIN - 16.) as f32;
                cmds.push(Cmd::Fill { r: rect(0., top, vw, 1.), radius: 0., c: line });
                if let Some(text) = bar.selected.and_then(|i| bar.descriptions.get(i)) {
                    let l = d.text.layout(text, small.wrap(Wrap::Words), vw - 16.);
                    let _ = l.raw.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                    let y = top + (vh - top - l.h).max(0.) / 2.;
                    cmds.push(Cmd::Text { x: 8., y, l, c: faint });
                }
            }
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x.round() as i32 + s(MARGIN), y.round() as i32 + s(MARGIN), w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOREDRAW);
            log_err("draw the accent bar", d.renderer.resize((w as u32, h as u32)).and_then(|_| d.renderer.draw(&[cmds], under, dpi as f32)));
        }
    }
}

impl Module for QuickAccent {
    fn configure(&mut self, p: &Props) {
        self.languages = p.str("selected_lang").unwrap_or("ALL").into();
        self.position = p.str("toolbar_position").unwrap_or("Top center").into();
        self.description = p.bool("show_description", false);
        self.by_usage = p.bool("sort_by_usage_frequency", false);
        self.from_left = p.bool("start_selection_from_the_left", false);
        let d = Timing::default();
        use gesture::Activation::*;
        let mut rules = self.filter.rules.borrow_mut();
        *rules = Rules {
            timing: Timing {
                activation: [Arrows, Space, Both, Hold].get(p.int("activation_key", 2, 0..=3) as usize).copied().unwrap_or_default(),
                input_time: p.int("input_time_ms", d.input_time as i32, 0..=10_000) as u32,
                hold_duration: p.int("hold_duration_ms", d.hold_duration as i32, 0..=10_000) as u32,
            },
            accents: (0..256).filter(|&vk| gesture::is_letter(vk) && !picker::characters(vk, &self.languages).is_empty()).collect(),
            no_games: p.bool("do_not_activate_on_game_mode", true),
            excluded: p.excluded_apps(),
        };
    }
    fn files_changed(&mut self) {
        // Cleared from the settings: the counts in memory must not be saved again.
        let file = Store::read(&self.cx.store.root.join(KEY).join("UsageInfo.json")).unwrap_or_default();
        if file["CharacterUsageCounters"].as_object().is_some_and(|c| c.is_empty()) {
            (self.usage, self.used) = (Default::default(), false);
        }
    }

    fn event(&mut self, ev: &Event) {
        match *ev {
            Event::Timer(id) if id == self.cx.timer(0) => {
                let actions = std::mem::take(&mut *self.filter.actions.borrow_mut());
                actions.into_iter().for_each(|a| self.act(a));
            }
            Event::Timer(id) if id == self.cx.timer(1) => {
                sys::kill_timer(id);
                log_err("show the accent bar", self.show());
            }
            // The gesture belongs to the window it started in.
            Event::Win { event: EVENT_SYSTEM_FOREGROUND, hwnd, object: 0, .. } => {
                if self.bar.as_ref().is_some_and(|b| b.foreground != hwnd) && hwnd == unsafe { GetForegroundWindow() } {
                    self.reset();
                }
            }
            Event::SessionLock(true) => self.reset(),
            Event::Repaint(hwnd) if self.bar.as_ref().is_some_and(|b| b.window == Some(hwnd)) => self.paint(),
            _ => {}
        }
    }
}

impl Drop for QuickAccent {
    fn drop(&mut self) {
        sys::set_remap(self.cx.index, None);
        self.reset();
        if self.by_usage && self.used {
            let path = self.cx.store.root.join(KEY).join("UsageInfo.json");
            log_err("save the accent usage", Store::write(&path, &usage_json(&self.usage)));
        }
    }
}
