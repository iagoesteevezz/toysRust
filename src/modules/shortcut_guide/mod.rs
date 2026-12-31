//! Shortcut Guide: a card with the shortcuts of Windows and of the programs in use, and numbers over the
//! taskbar buttons. It opens with its hotkey or by holding the Windows key.
use super::*;
use crate::{app::log_err, comp::{Overlay, dark}, settings::Store, settings_ui::Data, shortcuts::*, sys::{self, Event, Monitor}, win, zones::Rect};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex}};
use windows::{
    Win32::{
        Foundation::*,
        System::ProcessStatus::EnumProcesses,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

mod card;
mod taskbar;
mod texts;
use card::{App, Card, Out};

/// PowerToys' own shortcuts, and the name under which they are pinned.
const OWN: &str = "Microsoft.PowerToys";

const T_HOLD: usize = 0;
/// Posted by the thread that asks Explorer for the taskbar buttons.
const T_BUTTONS: usize = 1;
/// Follows a taskbar that hides.
const T_BAR: usize = 2;
/// The frames of the list while it glides.
const T_GLIDE: usize = 3;

/// What the thread found, with the number of the request.
type Found = Arc<Mutex<(u32, Vec<(String, Rect)>)>>;

struct Options {
    win_key: WinKey,
    press_ms: u32,
    close_on_release: bool,
    on_right: bool,
    dark: Option<bool>,
    disabled: Vec<String>,
}

struct Open {
    source: Source,
    surface: Surface,
    screen: taskbar::Screen,
    card: Option<Card>,
    marks: Option<Overlay>,
    buttons: Vec<Rect>,
    /// The user moved the card: it stays there.
    moved: bool,
}
impl Open {
    fn numbers(&self) -> bool {
        self.surface == Surface::Indicators || self.card.as_ref().is_some_and(Card::shows_taskbar)
    }
}

pub struct ShortcutGuide {
    cx: Cx,
    hotkey: Hotkey,
    options: Options,
    win_held: bool,
    open: Option<Open>,
    found: Found,
    request: u32,
}

impl ShortcutGuide {
    pub fn new(cx: Cx) -> Self {
        let options = Options { win_key: WinKey::Indicators, press_ms: 900, close_on_release: true, on_right: false, dark: None, disabled: vec![] };
        Self { cx, hotkey: Hotkey::default(), options, win_held: false, open: None, found: Default::default(), request: 0 }
    }

    fn close(&mut self) {
        self.open = None;
        sys::kill_timer(self.cx.timer(T_BAR));
        sys::kill_timer(self.cx.timer(T_GLIDE));
    }

    fn activate(&mut self, source: Source) -> Result<()> {
        if source == Source::WinHold && !sys::win_down() {
            return Ok(());
        }
        let front = unsafe { GetForegroundWindow() };
        let excluded = self.open.is_none() && sys::is_excluded(front, &self.options.disabled);
        let surface = match action(source, excluded, self.open.as_ref().map(|o| (o.source, o.surface)), self.options.win_key) {
            Action::Nothing => return Ok(()),
            Action::Close => {
                self.close();
                return Ok(());
            }
            Action::Show(s) => s,
        };
        // Windows would open Start when a key held this long is released.
        if source == Source::WinHold {
            sys::mask_win_key();
        }
        if let Some(open) = self.open.as_mut().filter(|o| o.surface == Surface::Guide && surface == Surface::Guide) {
            open.source = source;
            return Ok(());
        }
        self.close();
        let screen = taskbar::Screen::new(Monitor::at(sys::cursor()));
        let card = match surface {
            Surface::Guide => Some(self.card(&screen, front)?),
            Surface::Indicators => None,
        };
        if let Some(c) = &card {
            win::activate(c.hwnd);
        }
        if screen.autohide {
            sys::set_timer(self.cx.timer(T_BAR), 100);
        }
        self.open = Some(Open { source, surface, screen, card, marks: None, buttons: vec![], moved: false });
        self.ask_for_buttons();
        Ok(())
    }

    /// The card with the shortcuts of what is running, on the screen.
    fn card(&self, screen: &taskbar::Screen, front: HWND) -> Result<Card> {
        let dir = self.manifests_folder();
        prepare(&dir, self.cx.private);
        let index = std::fs::read_to_string(dir.join("index.yml")).unwrap_or_default();
        let running = running_programs();
        let ids = applications(&index, &sys::process_path(front), |name| running.get(&name.to_lowercase()).cloned()).unwrap_or_default();
        let mut apps: Vec<App> = ids.into_iter().filter(|(id, _)| id != OWN).filter_map(|(id, path)| {
            let text = std::fs::read_to_string(dir.join(format!("{id}.en-US.yml"))).ok()?;
            let mut manifest = Manifest::parse(&text)?;
            if id == SHELL && crate::win::windows_10() {
                without_new(&mut manifest);
            }
            Some(App::new(id, path, manifest))
        }).collect();
        // Ours, whether or not a program called PowerToys is running, and in the user's language.
        let own = own_manifest("ToysRust", Data::new(self.cx.store.root.clone(), self.cx.private).shortcuts());
        let exe = std::env::current_exe().ok().map(|e| e.to_string_lossy().into_owned());
        apps.insert(apps.len().min(2), App::new(OWN.into(), exe, own));
        let pins = self.cx.store.root.join("Shortcut Guide").join("Pinned.json");
        let dark = self.options.dark.unwrap_or_else(dark);
        let mut card = Card::new(apps, pins, dark, screen.monitor.scale, key_name)?;
        card.place(self.pane(screen, card.uses_taskbar()));
        card.show();
        Ok(card)
    }

    fn pane(&self, s: &taskbar::Screen, uses_taskbar: bool) -> Rect {
        // Choosing the other side in the settings brings it back.
        let place = Store::read(&self.place_file()).ok().filter(|p| p["right"] == self.options.on_right);
        let place = place.and_then(|p| Some((p["x"].as_f64()? as f32, p["y"].as_f64()? as f32)));
        pane(s.usable, s.edge, self.options.on_right, uses_taskbar && s.visible, place, s.monitor.scale)
    }

    /// Where the user left the card. PowerToys has nothing like it.
    fn place_file(&self) -> PathBuf {
        self.cx.store.root.join("Shortcut Guide").join("toysrust_place.json")
    }

    fn keep_place(&mut self) {
        let path = self.place_file();
        let Some(open) = &mut self.open else { return };
        open.moved = true;
        let Some(r) = open.card.as_ref().and_then(|c| win::rect(c.hwnd)) else { return };
        let screen = taskbar::Screen::new(Monitor::at(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }));
        let far = |v: i32| v as f32 / screen.monitor.scale;
        let place = serde_json::json!({"right": self.options.on_right, "x": far(r.left - screen.usable.left), "y": far(r.top - screen.usable.top)});
        let _ = path.parent().map(std::fs::create_dir_all);
        log_err("save the place of the shortcut guide", Store::write(&path, &place));
    }

    fn manifests_folder(&self) -> PathBuf {
        if self.cx.private { self.cx.store.root.join("KeyboardShortcuts") } else { shared_folder() }
    }

    fn ask_for_buttons(&mut self) {
        let Some(open) = &self.open else { return };
        self.request += 1;
        if (open.surface == Surface::Indicators || open.card.as_ref().is_some_and(Card::uses_taskbar)) && open.screen.visible {
            taskbar::find_buttons(open.screen.monitor, self.request, self.found.clone(), self.cx.timer(T_BUTTONS));
        }
    }

    /// Whether the numbers must come or go, after the list moved.
    fn renumber(&mut self) -> Result<()> {
        let stale = self.open.as_ref().is_some_and(|o| o.marks.is_some() != (o.numbers() && o.screen.visible && !o.buttons.is_empty()));
        if stale { self.number() } else { Ok(()) }
    }

    /// Draws the numbers, or takes them away.
    fn number(&mut self) -> Result<()> {
        let dark = self.options.dark.unwrap_or_else(dark);
        let Some(open) = &mut self.open else { return Ok(()) };
        open.marks = None;
        if open.numbers() && open.screen.visible && !open.buttons.is_empty() {
            open.marks = Some(taskbar::indicators(&open.screen, &open.buttons, dark)?);
        }
        Ok(())
    }

    /// After a change of the selected application or of the taskbar.
    fn rearrange(&mut self) -> Result<()> {
        let Some(open) = &self.open else { return Ok(()) };
        let rect = open.card.as_ref().filter(|_| !open.moved).map(|c| self.pane(&open.screen, c.uses_taskbar()));
        if let (Some(rect), Some(card)) = (rect, self.open.as_mut().and_then(|o| o.card.as_mut())) {
            card.place(rect);
        }
        self.ask_for_buttons();
        self.number()
    }

    fn timer(&mut self, t: usize) -> Result<()> {
        if t == self.cx.timer(T_HOLD) {
            sys::kill_timer(t);
            if self.win_held {
                return self.activate(Source::WinHold);
            }
        } else if t == self.cx.timer(T_GLIDE) {
            if !self.open.as_mut().and_then(|o| o.card.as_mut()).is_some_and(Card::step) {
                sys::kill_timer(t);
            }
            return self.renumber();
        } else if t == self.cx.timer(T_BUTTONS) {
            let (request, buttons) = std::mem::take(&mut *self.found.lock().unwrap());
            if let Some(open) = self.open.as_mut().filter(|_| request == self.request) {
                open.buttons = numbered(buttons);
                return self.number();
            }
        } else if t == self.cx.timer(T_BAR)
            && let Some(open) = &mut self.open
        {
            let screen = taskbar::Screen::new(open.screen.monitor);
            if screen != open.screen {
                open.screen = screen;
                open.buttons.clear();
                return self.rearrange();
            }
        }
        Ok(())
    }

    fn key(&mut self, vk: u32, down: bool) {
        let timer = self.cx.timer(T_HOLD);
        if vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32 {
            // Holding it repeats the press: only the first one counts.
            if down && !self.win_held && self.options.win_key != WinKey::Off {
                sys::set_timer(timer, self.options.press_ms);
            }
            self.win_held = down;
            if !down {
                sys::kill_timer(timer);
                if self.open.as_ref().is_some_and(|o| closes_with_win((o.source, o.surface), self.options.close_on_release)) {
                    self.close();
                }
            }
        } else if down {
            // It is a shortcut being typed, not a wait.
            sys::kill_timer(timer);
        }
    }

    fn panel(&mut self, hwnd: HWND, msg: u32, wp: usize, lp: isize) -> Result<()> {
        let Some(card) = self.open.as_mut().and_then(|o| o.card.as_mut()).filter(|c| c.hwnd == hwnd) else { return Ok(()) };
        match card.message(msg, wp, lp)? {
            Out::Nothing => {}
            Out::Close => self.close(),
            Out::Selected => return self.rearrange(),
            Out::Moving => sys::set_timer(self.cx.timer(T_GLIDE), 10),
            Out::Moved => self.keep_place(),
        }
        self.renumber()
    }
}

impl Module for ShortcutGuide {
    fn configure(&mut self, p: &Props) {
        let usual = keys(true, false, true, false, 0xBF);
        self.hotkey = Some(p.hotkey("open_shortcutguide", usual)).filter(|k| k.win || k.ctrl || k.alt || k.shift).unwrap_or(usual);
        let position = &p.0["properties"]["window_position"]["value"];
        self.options = Options {
            win_key: match p.int("win_key_action", 1, 0..=2) {
                0 => WinKey::Off,
                2 => WinKey::Guide,
                _ => WinKey::Indicators,
            },
            press_ms: p.int("press_time", 900, 100..=5000) as u32,
            close_on_release: p.bool("close_on_windows_key_release", true),
            on_right: position.as_i64() == Some(1) || position.as_str().is_some_and(|s| s.eq_ignore_ascii_case("right")),
            dark: match p.str("theme") {
                Some("dark") => Some(true),
                Some("light") => Some(false),
                _ => None,
            },
            disabled: p.excluded_apps(),
        };
        self.close();
    }
    fn hotkeys(&self) -> Vec<(u8, Hotkey, bool)> {
        vec![(0, self.hotkey, false)]
    }
    fn watches_keys(&self) -> bool {
        self.options.win_key != WinKey::Off
    }
    fn event(&mut self, ev: &Event) {
        let done = match *ev {
            Event::Hotkey { id, .. } => self.activate(if id == 0 { Source::Hotkey } else { Source::WinHold }),
            Event::Key { vk, down } => {
                self.key(vk, down);
                Ok(())
            }
            Event::Timer(t) => self.timer(t),
            Event::Panel { hwnd, msg, wp, lp } => self.panel(hwnd, msg, wp, lp),
            Event::Repaint(w) => {
                self.open.iter().filter_map(|o| o.card.as_ref()).filter(|c| c.hwnd == w).for_each(Card::present);
                Ok(())
            }
            Event::SessionLock(_) | Event::DisplayChange => {
                self.win_held = false;
                self.close();
                Ok(())
            }
            _ => Ok(()),
        };
        if done.is_err() {
            self.close();
        }
        log_err("shortcut guide", done);
    }
}

impl Drop for ShortcutGuide {
    fn drop(&mut self) {
        sys::kill_timer(self.cx.timer(T_HOLD));
        self.close();
    }
}

// ---- manifest files ------------------------------------------------------

fn env_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_default())
}
/// Where PowerToys (and winget) keep the manifests.
fn shared_folder() -> PathBuf {
    env_path("LOCALAPPDATA").join(r"Microsoft\WinGet\KeyboardShortcuts")
}

/// The manifests that come inside the program, by file name.
fn packed() -> HashMap<String, String> {
    let text = miniz_oxide::inflate::decompress_to_vec(include_bytes!(concat!(env!("OUT_DIR"), "/shortcuts.json.z"))).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

/// What PowerToys does at start: copies newer manifests from the program's folder and rebuilds the index if something changed.
fn prepare(dir: &Path, private: bool) {
    let _ = std::fs::create_dir_all(dir);
    let assets = r"Assets\ShortcutGuide\Manifests";
    let mut sources = vec![];
    sources.extend(std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(assets))));
    sources.extend([env_path("LOCALAPPDATA").join(r"PowerToys\WinUI3Apps"), env_path("ProgramFiles").join(r"PowerToys\WinUI3Apps")].map(|p| p.join(assets)));
    if private {
        sources.push(shared_folder());
    }
    // Ours, unless PowerToys left a newer one.
    if !dir.join(format!("{SHELL}.en-US.yml")).exists() {
        for (name, text) in packed() {
            let to = dir.join(name);
            if !to.exists() {
                log_err("write manifest", std::fs::write(to, text));
            }
        }
    }
    let modified = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    for file in sources.iter().filter_map(|s| s.read_dir().ok()).flatten().flatten().map(|e| e.path()) {
        let Some(name) = file.file_name() else { continue };
        let to = dir.join(name);
        if file.extension().is_some_and(|e| e == "yml") && name != "index.yml" && modified(&file) > modified(&to) {
            log_err("copy manifest", std::fs::copy(&file, &to).map(drop));
        }
    }
    let manifests: Vec<PathBuf> = dir.read_dir().into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "yml") && !p.ends_with("index.yml")).collect();
    let index = dir.join("index.yml");
    let written = modified(&index);
    let ours = |p: &Path| p.ends_with("Microsoft.PowerToys.en-US.yml");
    if written.is_none() || manifests.iter().any(|p| !ours(p) && modified(p) > written) {
        let texts: Vec<String> = manifests.iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect();
        log_err("write index", std::fs::write(index, make_index(texts.iter().map(String::as_str))));
    }
}

/// Takes out what Windows 10 does not have.
fn without_new(m: &mut Manifest) {
    const NEW: [&str; 4] = ["Open widgets", "Open snap layouts", "Open notification center", "Open Click to Do"];
    m.sections.iter_mut().for_each(|s| s.entries.retain(|e| !NEW.contains(&e.name.trim())));
}

/// Path of each running program, by its name without extension.
fn running_programs() -> HashMap<String, String> {
    let mut ids = [0u32; 4096];
    let mut bytes = 0;
    let _ = unsafe { EnumProcesses(ids.as_mut_ptr(), size_of_val(&ids) as u32, &mut bytes) };
    let paths = ids[..bytes as usize / 4].iter().map(|id| sys::path_of_pid(*id));
    paths.filter_map(|p| Some((Path::new(&p).file_stem()?.to_str()?.to_lowercase(), p))).collect()
}

/// What is printed on the key with this virtual key code, in the user's layout.
fn key_name(vk: u32) -> String {
    let typed = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) } & 0x7FFF;
    if let Some(c) = char::from_u32(typed).filter(|c| *c > ' ') {
        return c.to_uppercase().collect();
    }
    let scan = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) } as i32;
    // Keys that share their scan code with the number pad.
    let extended = matches!(vk, 33..=46 | 91..=93 | 111 | 144);
    let mut name = [0u16; 32];
    let n = unsafe { GetKeyNameTextW(scan << 16 | (extended as i32) << 24, &mut name) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_10_is_not_offered_what_it_lacks() {
        let mut m = Manifest::parse(&packed()[&format!("{SHELL}.en-US.yml")]).unwrap();
        let count = |m: &Manifest| m.sections.iter().map(|s| s.entries.len()).sum::<usize>();
        let all = count(&m);
        without_new(&mut m);
        // All four are still called so.
        assert_eq!(count(&m), all - 4);
    }

    /// A PC that never had PowerToys has shortcuts to show too.
    #[test]
    fn brings_its_own_shortcuts() {
        let all = packed();
        assert!(all.len() > 40);
        for (name, text) in &all {
            assert!(Manifest::parse(text).is_some_and(|m| !m.sections.is_empty()), "{name}");
        }
        assert!(all.contains_key(&format!("{SHELL}.en-US.yml")));
    }
}
