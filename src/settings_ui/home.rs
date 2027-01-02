//! The first page, as PowerToys' `DashboardPage.xaml`: quick access, shortcuts and utilities.
use super::{assets, cards::Col, catalog::{GROUPS, modules_of}, *};
use crate::{lang::res, ui::widgets::Kind as Button};

const HEAD: f32 = 44.;
/// Width of the list of utilities beside the rest.
const SIDE: f32 = 400.;
const TWO_COLUMNS: f32 = 716.;

enum Way {
    Keys(Hotkey),
    Words(String),
}

/// A card with a title, whose rows `f` draws from the given `y`; returns where it ends.
fn card(ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, f: impl FnOnce(&mut Ui, f32) -> f32) -> f32 {
    ui.behind(
        |ui| {
            ui.label = Default::default();
            ui.heading(title, Style { size: 16., ..HEADING }, x + 16., y + HEAD / 2., w - 64.);
            ui.fill(rect(x + 1., y + HEAD, w - 2., 1.), 0., ui.th.card_line);
            f(ui, y + HEAD + 1.) + 4.
        },
        |ui, end| {
            let r = rect(x, y, w, end - y);
            ui.fill(r, 8., ui.th.card);
            ui.stroke(r, 8., ui.th.card_line, 1.);
        },
    )
}

impl Data {
    /// (label, how it is started) of each shortcut of a utility, as the dashboard names them.
    fn ways(&self, i: usize) -> Vec<(String, Way)> {
        let key = ALL[i].key;
        let keys = |field: &str| {
            let f = pages::of(key)?.fields.iter().find(|f| f.key == field)?;
            self.visible(i, f).then(|| self.keys_of(i, f)).flatten().filter(|h| h.key != 0)
        };
        let props = Props(&self.docs[i]);
        let one = |label: &str, field: &str| keys(field).map(|h| (label.to_string(), Way::Keys(h)));
        let activation = res("Dashboard_Activation");
        let words = |text: &str| (activation.to_string(), Way::Words(text.to_string()));
        match key {
            "AlwaysOnTop" => [
                one(res("AlwaysOnTop_ActivationShortcut.Header"), "hotkey"),
                one(res("AlwaysOnTop_IncreaseOpacityShortcut.Header"), "increase-opacity-hotkey"),
                one(res("AlwaysOnTop_DecreaseOpacityShortcut.Header"), "decrease-opacity-hotkey"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            "ColorPicker" => one(res("ColorPicker_ShortDescription"), "ActivationShortcut").into_iter().collect(),
            "CropAndLock" => [
                one(res("CropAndLock_Thumbnail"), "thumbnail-hotkey"),
                one(res("CropAndLock_Reparent"), "reparent-hotkey"),
                one(res("CropAndLock_Screenshot"), "screenshot-hotkey"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            "LightSwitch" => one(res("LightSwitch_ForceDarkMode"), "toggle-theme-hotkey").into_iter().collect(),
            "FancyZones" => {
                let drag = if props.bool("fancyzones_shiftDrag", true) { res("FancyZones_ActivationShiftDrag") } else { res("FancyZones_ActivationNoShiftDrag") };
                let zones = (res("Activate_Zones").to_string(), Way::Words(drag.to_string()));
                [Some(zones), one(res("FancyZones_OpenEditor"), "fancyzones_editor_hotkey")].into_iter().flatten().collect()
            }
            "FindMyMouse" => match props.int("activation_method", 0, 0..=3) {
                3 => one(res("FindMyMouse_ShortDescription"), "activation_shortcut").into_iter().collect(),
                2 => vec![words(res("MouseUtils_FindMyMouse_ActivationShakeMouse.Content"))],
                1 => vec![words(res("MouseUtils_FindMyMouse_ActivationDoubleRightControlPress.Content"))],
                _ => vec![words(res("MouseUtils_FindMyMouse_ActivationDoubleControlPress.Content"))],
            },
            "AltWindowCycle" => [
                one(res("AltWindowCycle_NextWindowShortcut.Header"), "next_window_shortcut"),
                one(res("AltWindowCycle_PreviousWindowShortcut.Header"), "previous_window_shortcut"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            "PowerDisplay" => one(res("PowerDisplay_ToggleWindow"), "activation_shortcut").into_iter().collect(),
            "MouseHighlighter" => one(res("MouseHighlighter_ShortDescription"), "activation_shortcut").into_iter().collect(),
            "MousePointerCrosshairs" => one(res("MouseCrosshairs_ShortDescription"), "activation_shortcut").into_iter().collect(),
            "MouseJump" => one(res("MouseJump_ShortDescription"), "activation_shortcut").into_iter().collect(),
            "CursorWrap" => one(res("MouseUtils_CursorWrap.Header"), "activation_shortcut").into_iter().collect(),
            "AdvancedPaste" => [
                one(res("AdvancedPasteUI_Shortcut.Header"), "advanced-paste-ui-hotkey"),
                one(res("PasteAsPlainText_Shortcut.Header"), "paste-as-plain-hotkey"),
                one(res("PasteAsMarkdown_Shortcut.Header"), "paste-as-markdown-hotkey"),
                one(res("PasteAsJson_Shortcut.Header"), "paste-as-json-hotkey"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            "Peek" if props.bool("EnableSpaceToActivate", true) => vec![(res("Peek_ShortDescription").to_string(), Way::Words(res("Peek_ActivationMethod_SpaceBar.Content").to_string()))],
            "Peek" => one(res("Peek_ShortDescription"), "ActivationShortcut").into_iter().collect(),
            "QuickAccent" => vec![words(match props.int("activation_key", 2, 0..=3) {
                0 => res("QuickAccent_Activation_Key_Arrows.Content"),
                1 => res("QuickAccent_Activation_Key_Space.Content"),
                3 => res("QuickAccent_Activation_Key_PressAndHold.Content"),
                _ => res("QuickAccent_Activation_Key_Either.Content"),
            })],
            "Keyboard Manager" => one(res("Dashboard_KeyboardManager_OpenEditor"), "EditorShortcut").into_iter().collect(),
            "Measure Tool" => one(res("ScreenRuler_ShortDescription"), "ActivationShortcut").into_iter().collect(),
            "Shortcut Guide" => one(res("ShortcutGuide_ShortDescription"), "open_shortcutguide").into_iter().collect(),
            "TextExtractor" => one(res("PowerOcr_ShortDescription"), "ActivationShortcut").into_iter().collect(),
            "AudioSwitch" => [
                one(tr("Next playback device", "Siguiente dispositivo de salida"), "playback_shortcut"),
                one(tr("Next microphone", "Siguiente micrófono"), "recording_shortcut"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            "ReopenWindow" => [
                one(tr("Reopen the window closed last", "Reabrir la última ventana cerrada"), "reopen_shortcut"),
                one(tr("Show the closed windows", "Mostrar las ventanas cerradas"), "list_shortcut"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            "ActiveWindow" | "DropShelf" | "KeysOnScreen" | "MicMute" => one(catalog::name(i), "activation_shortcut").into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The shortcuts of every enabled utility, with what each does if the name does not say it, by groups of the navigation.
    pub fn shortcuts(&self) -> Vec<(&'static str, Vec<crate::shortcuts::Own>)> {
        let usual = [res("Activation_Shortcut.Header"), res("Dashboard_Activation")];
        let mut groups = Vec::new();
        for (title, _, items) in GROUPS {
            let mut found = Vec::new();
            for i in modules_of(items).filter(|i| self.enabled(*i)) {
                let (name, ways) = (catalog::name(i), self.ways(i));
                if ALL[i].key == "CmdPal" {
                    found.extend(self.shortcut(i, "").map(|h| (name, None, h)));
                }
                for f in pages::of(ALL[i].key).map_or(&[][..], |p| p.fields) {
                    let Some(h) = self.keys_of(i, f).filter(|h| h.key != 0 && self.visible(i, f)) else { continue };
                    let way = ways.iter().find(|w| matches!(w.1, Way::Keys(k) if k == h)).map_or(t(f.title), |w| &w.0);
                    found.push((name, (way != name && !usual.contains(&way)).then(|| way.to_string()), h));
                }
                found.extend(self.prompts(i).into_iter().filter(|p| p.counts && p.keys.key != 0).map(|p| (name, Some(p.name), p.keys)));
            }
            if !found.is_empty() {
                groups.push((title(), found));
            }
        }
        groups
    }
}

impl Settings {
    /// Shortcuts that two enabled utilities (or two actions) share.
    pub(super) fn conflicts(&self) -> Vec<(Hotkey, String)> {
        let mut found: Vec<(Hotkey, String)> = Vec::new();
        for (i, info) in ALL.iter().enumerate().filter(|(i, _)| self.data.enabled(*i)) {
            let fields = pages::of(info.key).map_or(&[][..], |p| p.fields);
            let own = fields.iter().filter(|f| self.data.visible(i, f)).filter_map(|f| Some((self.data.keys_of(i, f)?, f.key.to_string())));
            for (h, key) in own.chain(self.data.prompts(i).into_iter().filter(|p| p.counts).map(|p| (p.keys, p.key))) {
                if let Some(other) = self.data.clash(h, i, &key)
                    && !found.iter().any(|c| c.0 == h)
                {
                    found.push((h, format!("{} / {other}", catalog::name(i))));
                }
            }
        }
        found
    }

    fn by_status(&self) -> bool {
        self.data.general["dashboard_sort_order"].as_i64() == Some(1)
    }

    /// The utilities in the order chosen for the dashboard.
    fn sorted(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..ALL.len()).collect();
        let status = self.by_status();
        order.sort_by_key(|i| (status && !self.data.enabled(*i), catalog::name(*i).to_lowercase()));
        order
    }

    pub(super) fn home(&mut self, ui: &mut Ui, c: &mut Col) {
        self.error(ui, c);
        self.header(ui, c);
        let order = self.sorted();
        let (x, y, w) = (c.x, c.y, c.w);
        if w >= TWO_COLUMNS {
            let left = w - SIDE - 8.;
            let a = self.quick_access(ui, x, y, left);
            let a = self.shortcuts(ui, x, a + 8., left, &order);
            let b = self.utilities(ui, x + left + 8., y, SIDE, &order);
            c.y = a.max(b);
        } else {
            let a = self.quick_access(ui, x, y, w);
            let a = self.utilities(ui, x, a + 8., w, &order);
            c.y = self.shortcuts(ui, x, a + 8., w, &order);
        }
    }

    fn header(&mut self, ui: &mut Ui, c: &mut Col) {
        let (x, y, w) = (c.x, c.y, c.w);
        ui.label = Default::default();
        let news = res("LearnWhatsNew.Text");
        let id = id_of(5, "news");
        let version = format!("ToysRust v{}", env!("CARGO_PKG_VERSION"));
        let update = self.new_version();
        // No wider than its words when something has to fit beside it.
        let least = if update.is_some() { ui.measure(&version, CAPTION) + 9. } else { 176. };
        let text = (ui.measure(news, HEADING) + 1.).clamp(least, (w - 54.).max(least));
        let r = rect(x, y, text + 54., 48.);
        let st = ui.node(id, r, Role::Link, news, true, 0);
        if st.hover {
            ui.fill(r, 4., ui.th.hover);
        }
        super::logo(ui, 36., x + 24., y + 24.);
        ui.say(news, HEADING, x + 50., y + 15., text, ui.th.ink);
        ui.say(&version, CAPTION, x + 50., y + 34., 176., ui.th.ink2);
        ui.ring(st, r, 4.);
        if ui.clicked(id) {
            open_window(Window::WhatsNew, &self.data.store.root, self.data.private, self.host);
        }

        let conflicts = self.conflicts();
        let count = match conflicts.len() {
            0 => res("ShortcutConflictControl_NoConflictsFound").to_string(),
            1 => res("ShortcutConflictControl_SingleConflictFound").to_string(),
            n => res("ShortcutConflictControl_MultipleConflictsFound").replace("{0}", &n.to_string()),
        };
        let admin = if sys::elevated() { res("GeneralSettings_RunningAsAdminText") } else { res("GeneralSettings_RunningAsUserText") };
        let glyph = if conflicts.is_empty() { '\u{EDA7}' } else { '\u{E814}' };
        let widths = [ui.button_width(&count, Some(glyph)), ui.button_width(admin, Some('\u{E7EF}'))];
        let both = widths[0] + widths[1] + 8.;
        let (mut bx, mut by) = (x + w - both, y + 8.);
        let label = tr("Update available", "Actualización disponible");
        let pill = if update.is_some() { ui.button_width(label, Some('\u{E896}')) + 8. } else { 0. };
        if both + r.w + 10. + pill > w {
            (bx, by) = (x, y + 56.);
        }
        if let Some(version) = update {
            // Beside the buttons, else beside the version, else in a row of its own.
            let (px, py) = if by == y + 8. { (bx - pill, by) } else if r.w + 8. + pill <= w { (x + r.w + 8., y + 8.) } else { (x, by) };
            if py == by && bx == x {
                by += ROW + 8.;
            }
            if update_button(ui, rect(px, py, pill - 8., ROW), label, &version) {
                self.go(ui, Page::General(Part::Updates));
            }
        }
        let owner = id_of(5, "conflicts");
        ui.label = (res("ShortcutConflictControl_Title.Text").to_string(), String::new());
        if ui.button(owner, rect(bx, by, widths[0], ROW), &count, Some(glyph), Button::Standard, true) {
            ui.open(owner, false);
        }
        ui.label = Default::default();
        let below = both > w;
        let at = if below { rect(x, by + ROW + 8., widths[1], ROW) } else { rect(bx + widths[0] + 8., by, widths[1], ROW) };
        if ui.button(id_of(5, "admin"), at, admin, Some('\u{E7EF}'), Button::Standard, true) {
            self.go(ui, Page::General(Part::Start));
        }
        c.y = at.bottom().max(y + 48.) + 12.;

        let title = res("ShortcutConflictControl_Title.Text");
        let body = if conflicts.is_empty() { 52. } else { conflicts.len() as f32 * 36. };
        let close = [(tr("Close", "Cerrar"), Button::Standard, true)];
        let hit = ui.dialog(owner, title, 480., body, &close, |ui, r| {
            if conflicts.is_empty() {
                ui.say(res("ShortcutConflictWindow_NoConflictsTitle.Text"), HEADING, r.x, r.y + 10., r.w, ui.th.ink);
                ui.say(res("ShortcutConflictWindow_NoConflictsDescription.Text"), BODY, r.x, r.y + 34., r.w, ui.th.ink2);
            }
            for (n, (h, who)) in conflicts.iter().enumerate() {
                let cy = r.y + 18. + n as f32 * 36.;
                let keys = ui.caps_width(*h, 24.);
                ui.say(who, BODY, r.x, cy, r.w - keys - 12., ui.th.ink);
                ui.caps(*h, r.right() - keys, cy, 24., false, 1.);
            }
        });
        if hit.is_some() {
            ui.close_popup();
        }
    }

    fn quick_access(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let items = panel::quick(&self.data);
        card(ui, x, y, w, res("QuickAccessTitle.Title"), |ui, top| {
            if items.is_empty() {
                ui.say(res("NoActionsToShow.Text"), BODY, x + 16., top + 22., w - 32., ui.th.ink2);
                return top + 44.;
            }
            let columns = ((w - 8.) / panel::TILE.0).floor().max(1.) as usize;
            panel::tiles(ui, &self.data, self.host, &items, x + 4., top + 4., columns, 0.).0
        })
    }

    fn shortcuts(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, order: &[usize]) -> f32 {
        let list: Vec<_> = order.iter().filter(|i| self.data.enabled(**i)).map(|i| (*i, self.data.ways(*i))).filter(|m| !m.1.is_empty()).collect();
        card(ui, x, y, w, res("ShortcutsOverview.Title"), |ui, top| {
            let mut y = top + 4.;
            if list.is_empty() {
                ui.say(res("NoShortcutsToShow.Text"), BODY, x + 16., y + 18., w - 32., ui.th.ink2);
                return y + 40.;
            }
            for (i, ways) in &list {
                assets::icon(ui, catalog::entry(*i).icon, 16., x + 24., y + 18.);
                for (label, way) in ways {
                    let room = w - 56.;
                    let keys = match way {
                        Way::Keys(h) => ui.caps_width(*h, 24.),
                        Way::Words(s) => ui.measure(s, CAPTION),
                    }
                    .max(140.)
                    .min(room * 0.6);
                    let tw = room - keys - 12.;
                    let h = (ui.paragraph_height(label, BODY, tw) + 14.).max(36.);
                    let th = ui.paragraph_height(label, BODY, tw);
                    ui.paragraph(label, BODY, x + 44., y + (h - th) / 2., tw, ui.th.ink);
                    let kx = x + w - 12. - keys;
                    match way {
                        Way::Keys(k) => ui.caps(*k, kx, y + h / 2., 24., false, 1.),
                        Way::Words(s) => _ = ui.say(s, CAPTION, kx, y + h / 2., keys + 1., ui.th.ink2),
                    }
                    ui.label = Default::default();
                    let keys_said = match way {
                        Way::Keys(k) => crate::ui::hotkey::describe(*k),
                        Way::Words(s) => s.clone(),
                    };
                    let name = format!("{}: {label}, {keys_said}", catalog::name(*i));
                    ui.node(id_of(5, ("way", &name)), rect(x, y, w, h), Role::Text, &name, true, 0);
                    y += h;
                }
                y += 4.;
            }
            y
        })
    }

    fn utilities(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, order: &[usize]) -> f32 {
        let mut open = None;
        let end = card(ui, x, y, w, res("UtilitiesHeader.Title"), |ui, top| {
            let mut y = top + 2.;
            for &i in order {
                let (on, locked) = (self.data.enabled(i), self.data.policies[i].is_some());
                let r = rect(x + 4., y, w - 8., 40.);
                let id = id_of(5, ("utility", ALL[i].key));
                let about = panel::reminder(i, "");
                let new = catalog::is_new(ALL[i].key);
                ui.label = (String::new(), if new { format!("{}. {about}", cards::only_here()) } else { about.clone() });
                let st = ui.node(id, r, Role::Link, catalog::name(i), true, 0);
                ui.tip_by(id, &about, Some(r));
                if st.hover {
                    ui.fill(r, 4., ui.th.hover);
                }
                assets::icon(ui, catalog::entry(i).icon, 20., x + 22., r.cy());
                let room = w - 140. - if new { cards::pill_width(ui) + 8. } else { 0. };
                let nw = ui.say(catalog::name(i), BODY, x + 48., r.cy(), room, ui.th.ink);
                if new {
                    cards::pill(ui, x + 56. + nw, r.cy());
                }
                ui.icon('\u{E76C}', 12., r.right() - 14., r.cy(), ui.th.ink2);
                ui.ring(st, r, 4.);
                if ui.clicked(id) {
                    open = Some(i);
                }
                ui.label = (catalog::name(i).to_string(), if locked { res("GPO_SettingIsManaged.Title").to_string() } else { String::new() });
                if ui.toggle(id_of(5, ("switch", ALL[i].key)), r.right() - 32., r.cy(), on, !locked) {
                    self.data.set_enabled(i, !on);
                }
                y += 40.;
            }
            ui.label = Default::default();
            y
        });
        // The sort button, in the title row: after the card, to be drawn over it.
        let owner = id_of(5, "sort");
        ui.label = Default::default();
        if ui.button(owner, rect(x + w - 44., y + 6., 32., ROW), "", Some('\u{E8CB}'), Button::Subtle, true) {
            ui.open(owner, true);
        }
        if let Some(n) = ui.nodes.iter_mut().rfind(|n| n.id == owner) {
            n.name = res("Dashboard_SortBy_ToolTip.Text").into();
        }
        ui.tip(owner, res("Dashboard_SortBy_ToolTip.Text"));
        let status = self.by_status();
        let at = rect(x + w - 44., y + 6., 32., ROW);
        let chosen = ui.popup(owner, |ui, _| {
            let options = [res("Dashboard_SortAlphabetical.Text"), res("Dashboard_SortByStatus.Text")];
            let width = options.iter().map(|o| ui.measure(o, BODY)).fold(120., f32::max) + 56.;
            let list = ui.place(at, width, 2. * 36. + 8.);
            ui.node(id_of(owner, "face"), list, Role::Handle, "", true, 0);
            ui.fill(list, 8., ui.th.flyout);
            ui.stroke(list, 8., ui.th.flyout_line, 1.);
            let mut chosen = None;
            for (n, o) in options.iter().enumerate() {
                let r = rect(list.x + 4., list.y + 4. + n as f32 * 36., list.w - 8., 36.);
                if ui.list_item(id_of(owner, n), r, (status == (n == 1)).then_some('\u{E73E}'), o, false, owner) {
                    chosen = Some(n);
                }
            }
            chosen
        });
        if let Some(Some(n)) = chosen {
            let saved = Store::update(&self.data.store.general_path(), |g| g["dashboard_sort_order"] = json!(n));
            self.data.done(saved);
            ui.close_popup();
        }
        if let Some(i) = open {
            let mouse = catalog::is_mouse(ALL[i].key);
            self.go(ui, if mouse { Page::Mouse } else { Page::Module(i) });
            self.target = mouse.then_some((i, ""));
        }
        end
    }
}

/// Tinted with the accent, to be seen without weighing as much as a full button.
fn update_button(ui: &mut Ui, r: Rect, label: &str, version: &str) -> bool {
    let id = id_of(5, "update");
    ui.label = (String::new(), format!("v{version}"));
    let st = ui.node(id, r, Role::Button, label, true, 0);
    ui.label = Default::default();
    ui.tip(id, &format!("v{version}"));
    let accent = ui.th.accent;
    ui.fill(r, r.h / 2., accent.alpha(if st.press { 0.14 } else if st.hover { 0.3 } else { 0.2 }));
    ui.icon('\u{E896}', 16., r.x + 20., r.cy(), accent);
    ui.say(label, BODY, r.x + 33., r.cy(), r.w - 42., accent);
    ui.ring(st, r, r.h / 2.);
    ui.clicked(id)
}
