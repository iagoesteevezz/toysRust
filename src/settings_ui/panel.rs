//! The flyout of the tray icon, as PowerToys' Quick Access (`QuickAccess.UI`): the utilities that
//! can be opened from it, and behind "More" the switch of every one.
use super::{assets, *};
use crate::{editors::Editor, ui::{hotkey::describe, widgets::Kind as Button}};
use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};

/// Around the tiles of the first page.
const SIDES: f32 = 52.;
/// The tallest it gets, where the screen has room.
const HEIGHT: f32 = 664.;
/// The bar of buttons below the first page.
const FOOT: f32 = 48.;
const HEAD: f32 = 64.;
pub const TILE: (f32, f32) = (116., 84.);
const ITEM: f32 = 44.;
/// Between the rows of the first page, and around them.
const GAP: f32 = 4.;
const AROUND: f32 = 12.;

/// Utilities in a row of the first page: 3, as PowerToys, unless more were chosen.
pub fn columns(own: &Value) -> usize {
    own["quick_access_columns"].as_u64().filter(|n| (3..=5).contains(n)).unwrap_or(3) as usize
}

/// As tall as what it shows, so that nothing is empty nor scrolls without need.
pub fn size(data: &Data, all: bool) -> (f32, f32) {
    let columns = columns(&data.own);
    let height = if all {
        HEAD + 24. + ALL.len() as f32 * ITEM
    } else {
        let rows = quick(data).len().div_ceil(columns).max(1) as f32;
        HEAD + rows * (TILE.1 + GAP) - GAP + 2. * AROUND + FOOT
    };
    (columns as f32 * TILE.0 + SIDES, height.min(HEIGHT))
}

/// Gives our window another height. The side next to the taskbar stays where it is.
fn grow(height: f32) {
    use windows::Win32::{Graphics::Gdi::*, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*}};
    let window = sys::host();
    unsafe {
        let (mut r, mut mi) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        if GetWindowRect(window, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            return;
        }
        let (work, scale) = (mi.rcWork, GetDpiForWindow(window).max(96) as f32 / 96.);
        let gap = (12. * scale) as i32;
        let below = r.top + r.bottom > work.top + work.bottom;
        let room = if below { r.bottom - work.top - gap } else { work.bottom - gap - r.top };
        let h = ((height * scale) as i32).min(room);
        let y = if below { r.bottom - h } else { r.top };
        let _ = SetWindowPos(window, None, r.left, y, r.right - r.left, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// What a utility is for in one line, with its shortcut under it: shown when the pointer rests on it.
pub fn reminder(module: usize, keys: &str) -> String {
    let about = catalog::own(catalog::about(module).lines().next().unwrap_or_default());
    [about, keys].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

/// What a utility does from "Quick access".
#[derive(Clone, Copy)]
pub enum Launch {
    Window(Window),
    /// The event, among its `signals`, that the resident process waits for.
    Signal(usize),
}

/// (module, how, its shortcut), in the order of `QuickAccessViewModel.cs`. Those of utilities we do
/// not have are skipped, and those only we have go at the end.
const QUICK: [(&str, Launch, &str); 21] = [
    ("ColorPicker", Launch::Signal(0), "ActivationShortcut"),
    ("CmdPal", Launch::Signal(0), "Hotkey"),
    ("EnvironmentVariables", Launch::Window(Window::Editor(Editor::Environment)), ""),
    ("FancyZones", Launch::Signal(0), "fancyzones_editor_hotkey"),
    ("Hosts", Launch::Window(Window::Editor(Editor::Hosts)), ""),
    ("Keyboard Manager", Launch::Window(Window::Keyboard), "EditorShortcut"),
    ("LightSwitch", Launch::Signal(0), "toggle-theme-hotkey"),
    ("MousePointerCrosshairs", Launch::Signal(0), "activation_shortcut"),
    ("MouseWithoutBorders", Launch::Signal(1), "ReconnectShortcut"),
    ("PowerDisplay", Launch::Signal(0), "activation_shortcut"),
    ("PowerToys Run", Launch::Signal(0), "open_powerlauncher"),
    ("TextExtractor", Launch::Signal(0), "ActivationShortcut"),
    ("RegistryPreview", Launch::Window(Window::Editor(Editor::Registry)), ""),
    ("Measure Tool", Launch::Signal(0), "ActivationShortcut"),
    ("Shortcut Guide", Launch::Signal(0), "open_shortcutguide"),
    ("Workspaces", Launch::Window(Window::Editor(Editor::Workspaces)), "hotkey"),
    ("MicMute", Launch::Signal(0), "activation_shortcut"),
    ("KeysOnScreen", Launch::Signal(0), "activation_shortcut"),
    ("AudioSwitch", Launch::Signal(0), "playback_shortcut"),
    ("ReopenWindow", Launch::Signal(1), "list_shortcut"),
    ("DropShelf", Launch::Signal(0), "activation_shortcut"),
];

pub struct Quick {
    module: usize,
    pub name: &'static str,
    how: Launch,
    keys: String,
}

/// The keys of `QUICK` in the order the user chose, each with whether it is shown. One the user never
/// touched goes after the others.
pub fn arranged(own: &Value) -> Vec<(&'static str, bool)> {
    let list = |what: &str| own["quick_access"][what].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>();
    let (order, hidden) = (list("order"), list("hidden"));
    let mut all: Vec<_> = QUICK.iter().map(|q| (q.0, !hidden.contains(&q.0))).collect();
    all.sort_by_key(|q| order.iter().position(|o| *o == q.0).unwrap_or(usize::MAX));
    all
}

/// The utilities of "Quick access" that are on and not hidden.
pub fn quick(data: &Data) -> Vec<Quick> {
    arranged(&data.own)
        .into_iter()
        .filter(|q| q.1)
        .filter_map(|q| QUICK.iter().find(|w| w.0 == q.0))
        .filter_map(|(key, how, field)| {
            let module = ALL.iter().position(|m| m.key == *key).filter(|i| data.enabled(*i))?;
            let name = if *key == "MouseWithoutBorders" { res("MouseWithoutBorders_ReconnectButton.Text") } else { catalog::name(module) };
            Some(Quick { module, name, how: *how, keys: data.shortcut(module, field).map(describe).unwrap_or_default() })
        })
        .collect()
}

pub fn how(key: &str) -> Option<Launch> {
    QUICK.iter().find(|q| q.0 == key).map(|q| q.1)
}

pub fn signal(name: &str, private: bool) {
    let suffix = if private { "-private" } else { "" };
    let name = sys::wide(&format!("Local\\{name}{suffix}"));
    unsafe {
        // There is nobody to tell without a resident process.
        if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) {
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
        }
    }
}

pub fn launch(data: &Data, host: HWND, module: usize, how: Launch) {
    match how {
        Launch::Window(which) => open_window(which, &data.store.root, data.private, host),
        Launch::Signal(n) => signal(ALL[module].signals[n], data.private),
    }
}

/// The items in rows of `columns` from `y`, as PowerToys' `QuickAccessList`. Returns where it ends
/// and whether one was launched.
#[allow(clippy::too_many_arguments)]
pub fn tiles(ui: &mut Ui, data: &Data, host: HWND, items: &[Quick], x: f32, y: f32, columns: usize, gap: f32) -> (f32, bool) {
    let mut launched = false;
    for (n, item) in items.iter().enumerate() {
        let r = rect(x + (n % columns) as f32 * TILE.0, y + (n / columns) as f32 * (TILE.1 + gap), TILE.0, TILE.1);
        let id = id_of(4, ("quick", item.module));
        let tip = reminder(item.module, &item.keys);
        ui.label = (String::new(), tip.clone());
        let st = ui.node(id, r, Role::Button, item.name, true, 0);
        ui.label = Default::default();
        if st.press || st.hover {
            ui.fill(r.inset(2., 2.), 4., if st.press { ui.th.press } else { ui.th.control });
        }
        assets::icon(ui, catalog::entry(item.module).icon, if st.press { 28. } else { 32. }, r.cx(), r.y + 28.);
        // Long names take two lines, as in PowerToys.
        let (w, ink) = (r.w - 8., ui.th.ink);
        if ui.measure(item.name, CAPTION) <= w {
            ui.centered(item.name, CAPTION, rect(r.x + 4., r.y + 50., w, 18.), ink);
        } else if let Some((one, two)) = item.name.match_indices(' ').rev().map(|(i, _)| (&item.name[..i], &item.name[i + 1..])).find(|(one, two)| ui.measure(one, CAPTION) <= w && ui.measure(two, CAPTION) <= w) {
            ui.centered(one, CAPTION, rect(r.x + 4., r.y + 48., w, 16.), ink);
            ui.centered(two, CAPTION, rect(r.x + 4., r.y + 64., w, 16.), ink);
        } else {
            ui.clipped(rect(r.x, r.y + 50., r.w, 34.), |ui| ui.paragraph(item.name, CAPTION, r.x + 4., r.y + 50., w, ink));
        }
        ui.ring(st, r.inset(2., 2.), 4.);
        ui.tip_by(id, &tip, Some(r));
        if ui.clicked(id) {
            launch(data, host, item.module, item.how);
            launched = true;
        }
    }
    let rows = items.len().div_ceil(columns) as f32;
    (y + (rows * (TILE.1 + gap) - gap).max(0.), launched)
}

pub struct Panel {
    pub data: Data,
    host: HWND,
    /// The second page, with every utility.
    pub all: bool,
}

impl Panel {
    pub fn new(data: Data, host: HWND) -> Self {
        Self { data, host, all: false }
    }

    fn go(&mut self, ui: &mut Ui, all: bool) {
        self.all = all;
        let height = size(&self.data, all).1;
        ui.after.push(Box::new(move || grow(height)));
        ui.replay(id_of(4, "slide"), 200.);
        // The focus stays on the way back.
        ui.set_focus(id_of(4, if all { "back" } else { "more" }), false);
    }

    /// The first page: the shortcuts to the utilities and the buttons of the bar.
    fn launcher(&mut self, ui: &mut Ui, dx: f32) {
        let (w, h) = ui.size;
        ui.fill(rect(0., 0., w, h - FOOT), 0., ui.th.card);
        ui.fill(rect(0., h - FOOT, w, 1.), 0., ui.th.card_line);
        ui.label = Default::default();
        ui.heading(res("QuickAccessTxt.Text"), HEADING, 36. + dx, 46., w - 160.);
        let more = res("MoreLabel.Text");
        let bw = ui.measure(more, CAPTION) + 44.;
        if header_button(ui, "more", rect(w - 36. - bw + dx, 34., bw, 26.), more, '\u{E76C}', false) {
            self.go(ui, true);
        }
        let items = quick(&self.data);
        ui.scroll_area(id_of(4, "quick"), rect(0., HEAD, w, h - HEAD - FOOT), |ui, top| {
            if items.is_empty() {
                ui.say(res("NoActionsToShow.Text"), BODY, 36. + dx, top + 28., w - 72., ui.th.ink2);
                return top + 56.;
            }
            let columns = columns(&self.data.own);
            let side = (w - columns as f32 * TILE.0) / 2.;
            let (end, launched) = tiles(ui, &self.data, self.host, &items, side + dx, top + AROUND, columns, GAP);
            ui.close |= launched;
            end + AROUND
        });
        let buttons = [
            ("docs", '\u{E8A5}', res("DocsTooltip.Text")),
            ("bug", '\u{EBE8}', res("BugReportTooltip.Text")),
            ("settings", '\u{E713}', res("SettingsTooltip.Text")),
        ];
        for (n, (id, glyph, name)) in buttons.into_iter().enumerate() {
            let at = rect(w - 12. - 32. - (2 - n) as f32 * 40., h - FOOT + 8., 32., 32.);
            let id = id_of(4, id);
            ui.label = (name.to_string(), String::new());
            let hit = ui.button(id, at, "", Some(glyph), Button::Subtle, true);
            ui.label = Default::default();
            ui.tip(id, name);
            if !hit {
                continue;
            }
            match n {
                0 => cards::open_url(super::catalog::docs!("toysrust-utilities")),
                1 => cards::open_url("https://github.com/iagoesteevezz/toysRust/issues/new/choose"),
                _ => open(&self.data.store.root, self.data.private, self.host),
            }
            ui.close = true;
        }
    }

    fn apps(&mut self, ui: &mut Ui, dx: f32) {
        let (w, h) = ui.size;
        ui.fill(rect(0., 0., w, h), 0., ui.th.card);
        ui.label = Default::default();
        ui.heading(res("AllAppsTxt.Text"), HEADING, 24. + dx, 46., w - 180.);
        let back = res("BackLabel.Text");
        let bw = ui.measure(back, CAPTION) + 44.;
        let at = rect(w - 24. - bw + dx, 34., bw, 26.);
        if header_button(ui, "back", at, back, '\u{E76B}', true) {
            self.go(ui, false);
        }
        let owner = id_of(4, "sort");
        let button = rect(at.x - 40., 31., 32., 32.);
        ui.label = (res("Dashboard_SortBy.[using:Microsoft.UI.Xaml.Automation]AutomationProperties.Name").to_string(), String::new());
        if ui.button(owner, button, "", Some('\u{E8CB}'), Button::Subtle, true) {
            ui.open(owner, true);
        }
        ui.label = Default::default();
        ui.tip(owner, res("Dashboard_SortBy_ToolTip.Text"));
        let list = ui.place(button, 180., 2. * ROW + 8.);
        let status = self.data.general["dashboard_sort_order"].as_i64() == Some(1);
        let chosen = ui
            .popup(owner, |ui, t| {
                ui.fade = t;
                ui.fill(list, 7., ui.th.flyout);
                ui.stroke(list, 7., ui.th.flyout_line, 1.);
                let mut chosen = None;
                for (n, label) in [res("Dashboard_SortAlphabetical.Text"), res("Dashboard_SortByStatus.Text")].into_iter().enumerate() {
                    let item = rect(list.x + 4., list.y + 4. + n as f32 * ROW, list.w - 8., ROW);
                    let tick = (status == (n == 1)).then_some('\u{E73E}');
                    if ui.list_item(id_of(owner, n), item, tick, label, status == (n == 1), owner) {
                        chosen = Some(n);
                    }
                }
                chosen
            })
            .flatten();
        if let Some(n) = chosen {
            ui.close_popup();
            let saved = Store::update(&self.data.store.general_path(), |g| g["dashboard_sort_order"] = json!(n));
            self.data.done(saved);
        }
        let mut order: Vec<usize> = (0..ALL.len()).collect();
        order.sort_by_key(|i| (status && !self.data.enabled(*i), catalog::name(*i).to_lowercase()));
        ui.scroll_area(id_of(4, "modules"), rect(0., HEAD + 4., w, h - HEAD - 4.), |ui, top| {
            let mut y = top + 8.;
            for i in order {
                let on = self.data.enabled(i);
                let cy = y + ITEM / 2.;
                // Only for the pointer: the switch already says its name.
                let id = id_of(4, ("about", i));
                let words = rect(12. + dx, y + 2., w - 92., ITEM - 4.);
                if ui.node(id, words, Role::Handle, "", true, 0).hover {
                    ui.fill(words, 4., ui.th.control);
                }
                ui.tip_by(id, &reminder(i, ""), Some(words));
                assets::icon(ui, catalog::entry(i).icon, 20., 30. + dx, cy);
                let locked = self.data.policies[i].is_some();
                let name = catalog::name(i);
                let used = ui.say_whole(name, 52. + dx, cy, w - if locked { 160. } else { 128. }, ui.th.ink);
                if locked {
                    ui.icon('\u{E72E}', 14., 64. + dx + used, cy, ui.th.ink2);
                }
                ui.label = (name.to_string(), String::new());
                if ui.toggle(id_of(4, i), w - 24. + dx, cy, on, !locked) {
                    self.data.set_enabled(i, !on);
                }
                y += ITEM;
            }
            y + 12.
        });
        ui.label = Default::default();
    }
}

/// "More >" and "< Back".
fn header_button(ui: &mut Ui, id: &str, r: Rect, label: &str, glyph: char, before: bool) -> bool {
    let id = id_of(4, id);
    ui.label = Default::default();
    let st = ui.node(id, r, Role::Button, label, true, 0);
    ui.fill(r, 4., if st.press { ui.th.control_press } else if st.hover { ui.th.control_hover } else { ui.th.control });
    ui.stroke(r, 4., ui.th.control_line, 1.);
    let (text_x, icon_x) = if before { (r.x + 30., r.x + 14.) } else { (r.x + 10., r.right() - 14.) };
    ui.say(label, CAPTION, text_x, r.cy(), r.w - 36., ui.th.ink);
    ui.icon(glyph, 10., icon_x, r.cy(), ui.th.ink);
    ui.ring(st, r, 4.);
    ui.clicked(id)
}

impl View for Panel {
    fn view(&mut self, ui: &mut Ui) {
        // The pages slide in from their side.
        let t = ui.anim(id_of(4, "slide"), 1., 200.);
        if self.all {
            self.apps(ui, (1. - t) * 60.);
        } else {
            self.launcher(ui, (t - 1.) * 60.);
        }
        if self.data.error.is_some() {
            let h = ui.size.1;
            ui.say(tr("The change could not be saved", "No se pudo guardar el cambio"), CAPTION, 16., h - if self.all { 10. } else { FOOT / 2. }, 240., ui.th.danger);
        }
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Signal => self.data.reload(),
            Notice::SystemColors => ui.th = Theme::load(general::mode_of(&self.data.general)),
            _ => {}
        }
    }
}
