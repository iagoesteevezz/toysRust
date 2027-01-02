//! The settings that are more than one control: lists with their dialogs, and values that need
//! converting to be shown.
use windows::Win32::{Graphics::Gdi::LOGFONTW, UI::Controls::Dialogs::{CF_INITTOLOGFONTSTRUCT, CF_SCREENFONTS, CHOOSEFONTW, ChooseFontW}};
use super::{cards::{Card, Col}, pages::{Page as ModulePage, Text}, *};
use crate::{color::{self, Rgb}, lang::res, modules::{ColorFormat, audio_switch, color_formats}, ui::widgets::{Kind as Button, Tone}};

pub enum Dialog {
    /// A color format: the name it had, if it already existed.
    Format { old: Option<String>, name: String, text: String },
    /// A preset of Image Resizer: its place, if it already existed.
    Size { index: Option<usize>, name: String, fit: usize, unit: usize, width: f64, height: f64 },
    /// Quick Accent's character sets.
    Sets { chosen: Vec<bool>, query: String },
    /// Light Switch's location.
    Location(super::light_switch::Form),
    Power(super::power_display::Form),
    /// A saved prompt: its id, if it already existed.
    Prompt { id: Option<i64>, name: String, text: String },
    DeletePrompt(i64, String),
    /// Erasing the texts Advanced Paste keeps.
    ForgetClipboard,
}

pub(super) fn owner() -> Id {
    id_of(7, "dialog")
}

/// Minutes after midnight of a text such as `18:05`.
pub fn minutes(s: &str) -> Option<i64> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// (day, hour) by the local clock of a saved moment, or of now.
pub fn local_moment(saved: Option<&str>) -> (String, String) {
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let t = saved.and_then(crate::logic::parse_iso).unwrap_or_else(now);
    let local = crate::logic::format_iso(2 * t - crate::modules::awake_cli::from_local(t));
    (local[..10].to_string(), local[11..16].to_string())
}

/// The moment to save for a day and an hour typed by the user.
pub fn moment(day: &str, hour: &str) -> Option<String> {
    let local = crate::logic::parse_iso(&format!("{}T{}:00", day.trim(), hour.trim()))?;
    Some(crate::logic::format_iso(crate::modules::awake_cli::from_local(local)))
}

/// Names of the languages Windows can read text in.
pub fn ocr_languages() -> Vec<String> {
    thread_local!(static FOUND: std::cell::OnceCell<Vec<String>> = const { std::cell::OnceCell::new() });
    FOUND.with(|f| f.get_or_init(|| crate::ocr::languages().map(|l| l.into_iter().map(|l| l.name).collect()).unwrap_or_default()).clone())
}

/// The microphones: name, and id as ZoomIt keeps it (that of the WinRT device).
pub fn microphones() -> Vec<(String, String)> {
    thread_local!(static FOUND: std::cell::OnceCell<Vec<(String, String)>> = const { std::cell::OnceCell::new() });
    let list = || {
        let all = audio_switch::devices(windows::Win32::Media::Audio::eCapture).unwrap_or_default();
        all.into_iter().map(|d| (d.name, format!(r"\\?\SWD#MMDEVAPI#{}#{{2eef81be-33fa-4800-9670-1cd474972c3f}}", d.id))).collect()
    };
    FOUND.with(|f| f.get_or_init(list).clone())
}

/// The playback devices and the microphones, asked for again when what is known is two seconds old:
/// they are plugged in and out while the page is open.
#[cfg(not(test))]
fn audio_devices(now: u64) -> [Vec<audio_switch::Device>; 2] {
    use windows::Win32::Media::Audio::*;
    thread_local!(static FOUND: std::cell::RefCell<(u64, [Vec<audio_switch::Device>; 2])> = Default::default());
    FOUND.with_borrow_mut(|f| {
        if f.0 == 0 || now.saturating_sub(f.0) > 2000 {
            *f = (now, [eRender, eCapture].map(|flow| audio_switch::devices(flow).unwrap_or_default()));
        }
        f.1.clone()
    })
}
#[cfg(test)]
fn audio_devices(_: u64) -> [Vec<audio_switch::Device>; 2] {
    let all = |names: &[&str]| names.iter().map(|n| audio_switch::Device { id: n.to_lowercase(), name: n.to_string() }).collect();
    [all(&["Speakers (Realtek Audio)", "Headphones (USB Audio)", "Monitor (HDMI Audio)"]), all(&["Microphone (USB Audio)"])]
}

/// The presets PowerToys starts with.
fn default_sizes() -> Vec<Value> {
    [("$small$", 854, 480), ("$medium$", 1366, 768), ("$large$", 1920, 1080), ("$phone$", 320, 568)]
        .iter()
        .enumerate()
        .map(|(id, (name, w, h))| json!({"Id": id, "name": name, "fit": 1, "width": w, "height": h, "unit": 3}))
        .collect()
}

fn size_name(name: &str) -> &str {
    match name {
        "$small$" => res("ImageResizer_DefaultSize_Small"),
        "$medium$" => res("ImageResizer_DefaultSize_Medium"),
        "$large$" => res("ImageResizer_DefaultSize_Large"),
        "$phone$" => res("ImageResizer_DefaultSize_Phone"),
        other => other,
    }
}

fn fits() -> [&'static str; 3] {
    [res("ImageResizer_Sizes_Fit_Fill.Content"), res("ImageResizer_Sizes_Fit_Fit.Content"), res("ImageResizer_Sizes_Fit_Stretch.Content")]
}

fn units() -> [&'static str; 4] {
    [res("ImageResizer_Sizes_Units_CM.Content"), res("ImageResizer_Sizes_Units_Inches.Content"), res("ImageResizer_Sizes_Units_Percent.Content"), res("ImageResizer_Sizes_Units_Pixels.Content")]
}

/// A label over a control of a dialog. Returns the place for the control.
pub(super) fn labelled(ui: &mut Ui, at: Rect, y: &mut f32, label: &str) -> Rect {
    ui.say(label, BODY, at.x, at.y + *y + 8., at.w, ui.th.ink);
    let r = rect(at.x, at.y + *y + 20., at.w, ROW);
    *y += 64.;
    ui.label = (label.to_string(), String::new());
    r
}

pub(super) fn text_of(typed: Typed, value: &mut String) {
    if let Typed::Changed(s) | Typed::Done(s) = typed {
        *value = s;
    }
}

/// A card that opens a dialog when its texts are clicked. Returns the place for its controls and
/// whether it was clicked.
pub(super) fn editable(ui: &mut Ui, c: &mut Col, what: &Card) -> (Rect, bool) {
    let top = c.y;
    let id = ui.id("edit");
    ui.label = Default::default();
    let height = c.y;
    let at = cards::card(ui, c, what);
    let label = std::mem::take(&mut ui.label);
    let face = rect(c.x, top, at.x - c.x - 8., c.y - height - 2.);
    let st = ui.node(id, face, Role::Button, what.title, what.enabled, 0);
    if st.hover && what.enabled {
        ui.fill(face, 4., ui.th.hover);
    }
    ui.ring(st, face, 4.);
    ui.label = label;
    (at, ui.clicked(id))
}

impl Settings {
    /// Which devices Audio Switch goes through.
    pub(super) fn audio_devices(&mut self, ui: &mut Ui, c: &mut Col, i: usize) {
        let enabled = self.data.enabled(i);
        let mut skipped = audio_switch::skipped(&Props(&self.data.docs[i]));
        let titles = [tr("Playback devices", "Dispositivos de salida"), tr("Microphones", "Micrófonos")];
        for (title, all) in titles.into_iter().zip(audio_devices(crate::sys::now())) {
            cards::group(ui, c, title);
            if all.is_empty() {
                ui.label = Default::default();
                c.y += ui.info(c.x, c.y, c.w, Tone::Info, tr("None is connected.", "No hay ninguno conectado.")) + 2.;
            }
            for d in &all {
                let on = !skipped.contains(&d.id);
                if ui.scope(d.id.as_str(), |ui| cards::check(ui, ui.id("device"), c, &d.name, "", on, enabled)) {
                    if on { skipped.push(d.id.clone()) } else { skipped.retain(|s| *s != d.id) }
                    if let Some(page) = pages::of(audio_switch::KEY) {
                        self.data.save(page, "skipped", json!(skipped));
                    }
                }
            }
        }
        ui.label = Default::default();
    }

    /// Draws the dialog that is open, if `body` is for it. Returns the button pressed.
    pub(super) fn dialog_of(&mut self, ui: &mut Ui, title: &str, w: f32, h: f32, buttons: &[(&str, Button, bool)], body: impl FnOnce(&mut Ui, Rect, &mut Dialog)) -> Option<usize> {
        if !ui.is_open(owner()) {
            self.dialog = None;
            return None;
        }
        let form = self.dialog.as_mut()?;
        let hit = ui.dialog(owner(), title, w, h, buttons, |ui, at| body(ui, at, form));
        if hit.is_some() {
            ui.close_popup();
        }
        hit
    }

    pub(super) fn show(&mut self, ui: &mut Ui, form: Dialog) {
        self.dialog = Some(form);
        ui.open(owner(), false);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn sets(&mut self, ui: &mut Ui, c: &mut Col, i: usize, page: &'static ModulePage, f: &'static Field, options: &'static [(&'static str, Text)], enabled: bool, expand: Option<bool>) -> Option<bool> {
        let value = Props(&self.data.docs[i]).str(f.key).unwrap_or("ALL").to_string();
        let words: Vec<&str> = value.split(',').map(str::trim).collect();
        let all = words.iter().any(|w| w.eq_ignore_ascii_case("ALL"));
        let chosen: Vec<bool> = options.iter().map(|o| all || words.iter().any(|w| w.eq_ignore_ascii_case(o.0))).collect();
        let summary = if chosen.iter().all(|c| *c) {
            res("QuickAccent_SelectedLanguage_Summary_All").to_string()
        } else if chosen.iter().any(|c| *c) {
            options.iter().zip(&chosen).filter(|o| *o.1).map(|o| t(o.0.1)).collect::<Vec<_>>().join(", ")
        } else {
            res("QuickAccent_SelectedLanguage_Summary_None").to_string()
        };
        let button = res("QuickAccent_EditCharacterSets_Button.Content");
        let desc = format!("{}\n{summary}", t(f.desc));
        let what = Card { desc: &desc, control: ui.button_width(button, None).max(120.), enabled, ..Card::new(t(f.title)) };
        let at = cards::card(ui, c, &what);
        if ui.button(ui.id("manage"), at, button, None, Button::Standard, enabled) {
            self.show(ui, Dialog::Sets { chosen: chosen.clone(), query: String::new() });
        }
        if !chosen.iter().any(|c| *c) {
            ui.label = Default::default();
            let text = format!("{}. {}", res("QuickAccent_NoCharacterSets.Title"), res("QuickAccent_NoCharacterSets.Message"));
            c.y += ui.info(c.x, c.y, c.w, Tone::Warn, &text) + 2.;
        }
        if matches!(self.dialog, Some(Dialog::Sets { .. })) {
            let h = (ui.size.1 - 170.).clamp(200., 520.);
            let buttons = [(res("QuickAccent_CharacterSetsDialog.PrimaryButtonText"), Button::Accent, true), (res("QuickAccent_CharacterSetsDialog.CloseButtonText"), Button::Standard, true)];
            let hit = self.dialog_of(ui, res("QuickAccent_CharacterSetsDialog.Title"), 440., h, &buttons, |ui, at, form| {
                let Dialog::Sets { chosen, query } = form else { return };
                let search = res("QuickAccent_CharacterSetsDialog_Search.PlaceholderText");
                ui.label = (search.to_string(), String::new());
                let typed = ui.text_box(id_of(owner(), "search"), rect(at.x, at.y, at.w, ROW), query, BoxOpts { placeholder: search, ..Default::default() });
                text_of(typed, query);
                let q = query.to_lowercase();
                let found: Vec<usize> = (0..options.len()).filter(|n| t(options[*n].1).to_lowercase().contains(&q)).collect();
                let every = !found.is_empty() && found.iter().all(|n| chosen[*n]);
                let mut y = at.y + ROW + 8.;
                let mut col = Col { x: at.x, y, w: at.w, inside: false };
                if cards::check(ui, id_of(owner(), "all"), &mut col, res("QuickAccent_CharacterSetsDialog_SelectAll.Content"), "", every, !found.is_empty()) {
                    found.iter().for_each(|n| chosen[*n] = !every);
                }
                y = col.y + 4.;
                let list = rect(at.x, y, at.w, at.bottom() - y);
                ui.scroll_area(id_of(owner(), "list"), list, |ui, top| {
                    let mut col = Col { x: list.x, y: top, w: list.w - 10., inside: false };
                    if found.is_empty() {
                        ui.say(res("QuickAccent_CharacterSetsDialog_NoResults.Text"), BODY, col.x, top + 16., col.w, ui.th.ink2);
                        return top + 32.;
                    }
                    // Sets that are not the alphabet of a language.
                    let special = |n: usize| super::accent_guide::SPECIAL.contains(&options[n].0);
                    for (group, name) in [(false, res("QuickAccent_Group_Language")), (true, res("QuickAccent_Group_Special"))] {
                        let of_group: Vec<usize> = found.iter().copied().filter(|n| special(*n) == group).collect();
                        if of_group.is_empty() {
                            continue;
                        }
                        ui.label = Default::default();
                        ui.heading(name, CAPTION, col.x + 1., col.y + 12., col.w);
                        col.y += 24.;
                        for n in of_group {
                            if cards::check(ui, id_of(owner(), options[n].0), &mut col, t(options[n].1), "", chosen[n], true) {
                                chosen[n] = !chosen[n];
                            }
                        }
                    }
                    col.y
                });
            });
            if hit == Some(0)
                && let Some(Dialog::Sets { chosen, .. }) = self.dialog.take()
            {
                let v = if chosen.iter().all(|c| *c) {
                    "ALL".to_string()
                } else {
                    options.iter().zip(&chosen).filter(|o| *o.1).map(|o| o.0.0).collect::<Vec<_>>().join(",")
                };
                self.data.save(page, f.key, json!(v));
            } else if hit.is_some() {
                self.dialog = None;
            }
        }
        expand
    }

    fn save_formats(&mut self, formats: &[ColorFormat], copied: &str) {
        let r = crate::modules::save_color_formats(&self.data.store, formats, copied);
        self.data.done(r);
    }

    pub(super) fn color_formats(&mut self, ui: &mut Ui, c: &mut Col, i: usize, enabled: bool) {
        let p = Props(&self.data.docs[i]);
        let formats = color_formats(&p);
        let copied = p.str("copiedcolorrepresentation").unwrap_or("HEX").to_string();
        let add = res("ColorPickerAddNewFormat.Content");
        let what = Card { desc: res("ColorPicker_ColorFormats.Description"), control: ui.button_width(add, None), enabled, ..Card::new(res("ColorPicker_ColorFormats.Header")) };
        let at = cards::card(ui, c, &what);
        if ui.button(ui.id("add"), at, add, None, Button::Standard, enabled) {
            self.show(ui, Dialog::Format { old: None, name: String::new(), text: String::new() });
        }
        for (n, f) in formats.iter().enumerate() {
            ui.scope(("format", &f.name), |ui| {
                let sample = color::format(Rgb(0, 120, 215), &f.text);
                let what = Card { desc: &sample, control: cards::switch_width(ui) + 44., enabled, ..Card::new(&f.name) };
                let (at, edit) = editable(ui, c, &what);
                if edit {
                    self.show(ui, Dialog::Format { old: Some(f.name.clone()), name: f.name.clone(), text: f.text.clone() });
                }
                ui.label = (f.name.clone(), sample.clone());
                if cards::switch(ui, ui.id("shown"), rect(at.x, at.y, at.w - 44., at.h), f.shown, enabled) {
                    let mut new = formats.clone();
                    new[n].shown = !f.shown;
                    self.save_formats(&new, &copied);
                }
                // The copied format cannot be deleted.
                let items = [(res("MoveUp.Text"), n > 0), (res("MoveDown.Text"), n + 1 < formats.len()), (res("RemoveItem.Text"), f.name != copied)];
                if let Some(chosen) = ui.more(ui.id("more"), rect(at.right() - 32., at.y, 32., at.h), res("More_Options_ButtonTooltip.Text"), &items, enabled) {
                    let mut new = formats.clone();
                    match chosen {
                        0 => new.swap(n, n - 1),
                        1 => new.swap(n, n + 1),
                        _ => _ = new.remove(n),
                    }
                    self.save_formats(&new, &copied);
                }
            });
        }
        if !matches!(self.dialog, Some(Dialog::Format { .. })) {
            return;
        }
        let Some(Dialog::Format { old, name, text }) = &self.dialog else { return };
        // A name of its own.
        let ok = !name.trim().is_empty() && !text.is_empty() && !formats.iter().any(|f| f.name == name.trim() && Some(&f.name) != old.as_ref());
        let title = if old.is_some() { res("ColorPicker_ColorFormats.Header") } else { add };
        let buttons = [(res("Activation_Shortcut_Save"), Button::Accent, ok), (res("ColorFormatDialog.SecondaryButtonText"), Button::Standard, true)];
        let hit = self.dialog_of(ui, title, 480., 250., &buttons, |ui, at, form| {
            let Dialog::Format { name, text, .. } = form else { return };
            let mut y = 0.;
            let r = labelled(ui, at, &mut y, res("NewColorName.Header"));
            text_of(ui.text_box(id_of(owner(), "name"), r, name, BoxOpts::default()), name);
            let r = labelled(ui, at, &mut y, res("NewColorFormat.Header"));
            text_of(ui.text_box(id_of(owner(), "text"), r, text, BoxOpts { mono: true, ..Default::default() }), text);
            let sample = color::format(Rgb(0, 120, 215), text);
            ui.say(&sample, MONO, at.x, at.y + y + 6., at.w, ui.th.ink2);
            let help = format!("{} %Re %Gr %Bl %Al %Cy %Ma %Ye %Bk %Hu %Si %Sl %Sb %Br %In %Hn %Wh %Bn %Na\n{}", res("ColorFormatEditorHelpline1.Text"), res("ColorFormatEditorHelpline4.Text"));
            ui.paragraph(&help, CAPTION, at.x, at.y + y + 22., at.w, ui.th.ink2);
        });
        match hit {
            Some(0) => {
                let Some(Dialog::Format { old, name, text }) = self.dialog.take() else { return };
                let (mut new, mut copied, name) = (formats.clone(), copied, name.trim().to_string());
                match old.and_then(|old| new.iter().position(|f| f.name == old)) {
                    Some(n) => {
                        if copied == new[n].name {
                            copied = name.clone();
                        }
                        (new[n].name, new[n].text) = (name, text);
                    }
                    None => new.push(ColorFormat { name, shown: true, text }),
                }
                self.save_formats(&new, &copied);
            }
            Some(_) => self.dialog = None,
            None => {}
        }
    }

    pub(super) fn sizes(&mut self, ui: &mut Ui, c: &mut Col, i: usize, page: &'static ModulePage, enabled: bool) {
        const KEY: &str = "imageresizer_sizes";
        let saved = &self.data.docs[i]["properties"][KEY];
        let sizes = saved.get("value").unwrap_or(saved).as_array().cloned().unwrap_or_else(default_sizes);
        let add = res("ImageResizer_AddSizeButton.Content");
        let what = Card { desc: res("ImageResizer_Presets.Description"), control: ui.button_width(add, None), enabled, ..Card::new(res("ImageResizer_Presets.Header")) };
        let at = cards::card(ui, c, &what);
        if ui.button(ui.id("add"), at, add, None, Button::Standard, enabled) {
            let prefix = res("ImageResizer_DefaultSize_NewSizePrefix");
            let mut name = prefix.to_string();
            for n in 1.. {
                if !sizes.iter().any(|s| s["name"].as_str() == Some(&name)) {
                    break;
                }
                name = format!("{prefix} {n}");
            }
            self.show(ui, Dialog::Size { index: None, name, fit: 1, unit: 3, width: 1024., height: 640. });
        }
        let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0.);
        for (n, s) in sizes.iter().enumerate() {
            let raw = s["name"].as_str().unwrap_or("");
            let (fit, unit) = (s["fit"].as_u64().unwrap_or(1).min(2) as usize, s["unit"].as_u64().unwrap_or(3).min(3) as usize);
            let (width, height) = (number(&s["width"]), number(&s["height"]));
            ui.scope(("size", n), |ui| {
                // A percentage that is not stretched has a single number.
                let desc = if unit == 2 && fit != 2 { format!("{} {width} {}", fits()[fit], units()[unit]) } else { format!("{} {width} × {height} {}", fits()[fit], units()[unit]) };
                let what = Card { desc: &desc, control: 32., enabled, ..Card::new(size_name(raw)) };
                let (at, edit) = editable(ui, c, &what);
                if edit {
                    self.show(ui, Dialog::Size { index: Some(n), name: size_name(raw).to_string(), fit, unit, width, height });
                }
                ui.label = (size_name(raw).to_string(), String::new());
                if ui.more(ui.id("more"), at, res("More_Options_ButtonTooltip.Text"), &[(res("RemoveItem.Text"), true)], enabled).is_some() {
                    let mut new = sizes.clone();
                    new.remove(n);
                    self.data.save(page, KEY, Value::Array(new));
                }
            });
        }
        let Some(Dialog::Size { index, name, .. }) = &self.dialog else { return };
        let index = *index;
        let ok = !name.trim().is_empty();
        let (title, save) = if index.is_some() {
            (res("ImageResizer_EditSizeDialog_EditTitle"), res("ImageResizer_EditSizeDialog_Update"))
        } else {
            (res("ImageResizer_EditSizeDialog_AddTitle"), res("ImageResizer_EditSizeDialog_Save"))
        };
        let buttons = [(save, Button::Accent, ok), (res("ImageResizer_EditSizeDialog.CloseButtonText"), Button::Standard, true)];
        let hit = self.dialog_of(ui, title, 440., 330., &buttons, |ui, at, form| {
            let Dialog::Size { name, fit, unit, width, height, .. } = form else { return };
            let mut y = 0.;
            let r = labelled(ui, at, &mut y, res("ImageResizer_Name.Header"));
            text_of(ui.text_box(id_of(owner(), "name"), r, name, BoxOpts::default()), name);
            let r = labelled(ui, at, &mut y, res("ImageResizer_Fit.Header"));
            if let Some(v) = ui.dropdown(id_of(owner(), "fit"), r, &fits(), Some(*fit), true) {
                *fit = v;
            }
            let span = Span { min: 0., max: 100_000., step: 1. };
            let single = *unit == 2 && *fit != 2;
            let r = labelled(ui, at, &mut y, if single { res("ImageResizer_Dimensions_Size") } else { res("ImageResizer_Dimensions_Width") });
            if let Some(v) = ui.number(id_of(owner(), "width"), r, *width, span, true) {
                *width = v;
            }
            if !single {
                let r = labelled(ui, at, &mut y, res("ImageResizer_Height.Header"));
                if let Some(v) = ui.number(id_of(owner(), "height"), r, *height, span, true) {
                    *height = v;
                }
            }
            let r = labelled(ui, at, &mut y, res("ImageResizer_Size.Header"));
            if let Some(v) = ui.dropdown(id_of(owner(), "unit"), r, &units(), Some(*unit), true) {
                *unit = v;
            }
        });
        match hit {
            Some(0) => {
                let Some(Dialog::Size { name, fit, unit, width, height, .. }) = self.dialog.take() else { return };
                let mut new = sizes.clone();
                let at = index.unwrap_or(new.len());
                if at == new.len() {
                    let id = new.iter().filter_map(|s| s["Id"].as_i64()).max().map_or(0, |m| m + 1);
                    new.push(json!({ "Id": id }));
                }
                let s = &mut new[at];
                // A preset whose name was not touched keeps being translated.
                if s["name"].as_str().is_none_or(|old| size_name(old) != name.trim()) {
                    s["name"] = json!(name.trim());
                }
                (s["fit"], s["unit"], s["width"], s["height"]) = (json!(fit), json!(unit), json!(width), json!(height));
                self.data.save(page, KEY, Value::Array(new));
            }
            Some(_) => self.dialog = None,
            None => {}
        }
    }
}

/// Windows' font dialog, starting from `font` (a `LOGFONTW`); sends the chosen one.
pub(super) fn pick_font(owner: isize, font: Vec<u8>) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let mut chosen: LOGFONTW = std::ptr::read_unaligned(font.as_ptr().cast());
        let mut dialog = CHOOSEFONTW {
            lStructSize: size_of::<CHOOSEFONTW>() as u32,
            hwndOwner: HWND(owner as _),
            lpLogFont: &mut chosen,
            Flags: CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT,
            ..Default::default()
        };
        if ChooseFontW(&mut dialog).as_bool() {
            let bytes = std::slice::from_raw_parts((&raw const chosen).cast::<u8>(), size_of::<LOGFONTW>());
            let _ = send.send(bytes.to_vec());
        }
    });
    receive
}
