//! The top of `MouseWithoutBordersPage.xaml`, the security key and the device layout; the options
//! below them are an entry of `pages.rs`.
use super::{cards::{Art, Card, Col}, *};
use crate::mwb::{self, engine::ENCRYPTED, machines::{MAX_MACHINE, same}, options::Options, service, wire};
use crate::ui::widgets::{Kind as Button, Tone};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT};

const KEY: &str = crate::modules::mouse_without_borders::KEY;
const RECONNECT: &str = "PowerToysMWB-ReconnectEvent-b8d7c6a5-f4e3-2b1c-0a9d-8e7f6a5b4c3d";
/// A device of the layout.
const TILE: (f32, f32) = (136., 90.);

#[derive(Default)]
pub struct Form {
    device: String,
    key: String,
    /// The tile being dragged and where the pointer is.
    drag: Option<(usize, (f32, f32))>,
    status: Value,
    read_at: f64,
    /// The lock screen service is registered.
    service: bool,
}

/// The colors of PowerToys' borders.
fn status_of(status: Option<&str>) -> (&'static str, Option<Argb>) {
    match status {
        Some("Connected") => (tr("Connected", "Conectado"), Some(Argb::rgb(0x008000))),
        Some("Resolving") => (tr("Connecting...", "Conectando..."), Some(Argb::rgb(0xFFFF00))),
        Some("Connecting") => (tr("Connecting...", "Conectando..."), Some(Argb::rgb(0xFFA500))),
        Some("InvalidKey") => (tr("Invalid security key", "Clave de seguridad no válida"), Some(Argb::rgb(0xA52A2A))),
        Some("Timeout") => (tr("Not found", "No encontrado"), Some(Argb::rgb(0xFFC0CB))),
        Some(_) => (tr("Error", "Error"), Some(Argb::rgb(0xFF0000))),
        None => (tr("Not connected", "Sin conexión"), None),
    }
}

/// The machines with the one at `from` moved to `to`, the others keeping their order.
fn moved(mut matrix: [String; MAX_MACHINE], from: usize, to: usize) -> [String; MAX_MACHINE] {
    if from < to {
        matrix[from..=to].rotate_left(1);
    } else {
        matrix[to..=from].rotate_right(1);
    }
    matrix
}

impl Settings {
    /// Writes a pairing at once, so the resident process never sees half of it.
    fn mwb_pair(&mut self, key: String, matrix: [String; MAX_MACHINE], easy_mouse: Option<i32>) {
        let pool: Vec<String> = matrix.iter().map(|m| if m.is_empty() { ":".into() } else { format!("{m}:") }).collect();
        let r = Store::update(&self.data.store.module_path(KEY), |d| {
            d["name"] = json!(KEY);
            if d["version"].is_null() {
                d["version"] = json!("1.1");
            }
            let p = &mut d["properties"];
            p["SecurityKey"] = json!({ "value": key });
            p["MachineMatrixString"] = json!(matrix);
            p["MachinePool"] = json!({ "value": pool.join(",") });
            if let Some(v) = easy_mouse {
                p["EasyMouse"] = json!({ "value": v });
            }
        });
        self.data.done(r);
    }

    pub(super) fn mouse_without_borders(&mut self, ui: &mut Ui, c: &mut Col, top: f32, i: usize) {
        let enabled = self.data.enabled(i);
        let o = Options::read(&Props(&self.data.docs[i]));
        let me = crate::modules::mouse_without_borders::machine_name();
        if ui.now >= self.mwb.read_at {
            self.mwb.status = Store::read(&mwb::status_path(self.data.private)).unwrap_or(Value::Null);
            self.mwb.service = service::installed();
            self.mwb.read_at = ui.now + 1000.;
        }
        ui.wake_at(self.mwb.read_at);
        self.mwb_pairing(ui, c, top, i, &o, &me, enabled);
        self.mwb_layout(ui, c, top, i, &o, &me, enabled);
        self.mwb_service(ui, c, enabled);
        ui.label = Default::default();
    }

    #[allow(clippy::too_many_arguments)]
    fn mwb_pairing(&mut self, ui: &mut Ui, c: &mut Col, top: f32, i: usize, o: &Options, me: &str, enabled: bool) {
        cards::group(ui, c, res("MouseWithoutBorders_KeySettings.Header"));
        self.reveal(ui, c, top, i, "SecurityKey");
        // PowerToys' service mode keeps the key for itself.
        let encrypted = o.key.starts_with(ENCRYPTED);
        let open = self.opened.get(&(i, "SecurityKey")).copied().unwrap_or(false);
        let (new_key, connect) = (res("MouseWithoutBorders_NewKey.Content"), res("MouseWithoutBorders_Connect.Content"));
        let widths = (ui.button_width(new_key, None), if open { 0. } else { ui.button_width(connect, None) + 8. });
        let card = Card { art: Art::Glyph('\u{E8D7}'), desc: res("MouseWithoutBorders_SecurityKey.Description"), enabled, control: 170. + 8. + widths.0 + widths.1, ..Card::new(res("MouseWithoutBorders_SecurityKey.Header")) };
        let (at, mut now) = cards::expander(ui, ui.id("key"), c, card, open);
        let shown = if encrypted { "" } else { &o.key };
        let text = rect(at.x, at.y, (at.w - 8. - widths.0 - widths.1).max(40.), at.h);
        ui.label = (res("MouseWithoutBorders_SecurityKey.Header").to_string(), String::new());
        let id = ui.id("shown key");
        // Read only: it can be selected and copied, and typing does not stay.
        if !matches!(ui.text_box(id, text, shown, BoxOpts { enabled, mono: true, ..Default::default() }), Typed::No) {
            ui.reset_text(id);
        }
        let b = rect(text.right() + 8., at.y, widths.0, at.h);
        if ui.button(ui.id("new key"), b, new_key, None, Button::Accent, enabled) {
            let mut matrix: [String; MAX_MACHINE] = Default::default();
            matrix[0] = me.to_string();
            self.mwb_pair(wire::random_key(), matrix, Some(1));
        }
        if !open && ui.button(ui.id("show connect"), rect(b.right() + 8., at.y, widths.1 - 8., at.h), connect, None, Button::Accent, enabled) {
            (now, c.inside) = (true, true);
        }
        self.opened.insert((i, "SecurityKey"), now);
        if now {
            let r = cards::panel(ui, c, ROW + 20.);
            let button = ui.button_width(connect, None);
            let field = ((r.w - 58. - PAD - button - 16.) / 2.).clamp(60., 248.);
            let mut x = r.right() - PAD - button - 2. * (field + 8.);
            for (text, hint) in [(&mut self.mwb.key, res("MWB_SecurityKeyLabel.PlaceholderText")), (&mut self.mwb.device, res("MWB_PCNameLabel.PlaceholderText"))] {
                ui.label = (hint.to_string(), connect.to_string());
                if let Typed::Changed(s) | Typed::Done(s) = ui.text_box(ui.id(hint), rect(x, r.y + 10., field, ROW), text, BoxOpts { placeholder: hint, enabled, ..Default::default() }) {
                    *text = s;
                }
                x += field + 8.;
            }
            let (device, key) = (self.mwb.device.trim().to_uppercase(), self.mwb.key.trim().to_string());
            let ready = enabled && !device.is_empty() && !same(&device, me) && wire::key_is_valid(&key) && !key.starts_with(ENCRYPTED);
            ui.label = Default::default();
            if ui.button(ui.id("connect"), rect(x, r.y + 10., button, ROW), connect, None, Button::Accent, ready) {
                self.mwb_pair(key, [device, me.to_string(), String::new(), String::new()], None);
                (self.mwb.device, self.mwb.key) = Default::default();
            }
            cards::close(c);
        }
        ui.label = Default::default();
        if encrypted {
            c.y += ui.info(c.x, c.y, c.w, Tone::Info, res("MouseWithoutBorders_PairingSetupRequired.Title")) + 2.;
        }

        let name = res("MouseWithoutBorders_ThisMachineNameLabel.Header");
        let width = ui.measure(me, BODY) + 40.;
        let at = cards::card(ui, c, &Card { enabled, control: width, ..Card::new(name) });
        ui.say(me, BODY, at.x, at.cy(), width - 36., ui.th.ink2);
        ui.label = (res("MouseWithoutBorders_CopyMachineNameButton.[using:Microsoft.UI.Xaml.Automation]AutomationProperties.Name").to_string(), String::new());
        if ui.button(ui.id("copy name"), rect(at.right() - 32., at.y, 32., at.h), "", Some('\u{E8C8}'), Button::Subtle, enabled) {
            sys::set_clipboard(me);
        }
    }

    /// The service that lets the other PCs in at the lock and login screens.
    fn mwb_service(&mut self, ui: &mut Ui, c: &mut Col, enabled: bool) {
        let title = tr("Control this PC from the lock and login screens", "Controlar este equipo desde las pantallas de bloqueo e inicio de sesión");
        let desc = tr("Installs a Windows service (asks for administrator rights). It takes only mouse and keyboard. Turn it off and on again after pairing, moving devices or updating ToysRust.", "Instala un servicio de Windows (pide permisos de administrador). Solo recibe ratón y teclado. Desactívalo y vuelve a activarlo después de emparejar, mover equipos o actualizar ToysRust.");
        // Tests and private folders never touch the machine's services.
        let enabled = enabled && !self.data.private;
        let control = cards::switch_width(ui);
        let at = cards::card(ui, c, &Card { desc, enabled, control, ..Card::new(title) });
        let on = self.mwb.service;
        ui.label = (title.to_string(), desc.to_string());
        if cards::switch(ui, ui.id("mwb service"), at, on, enabled) {
            let args = if on { vec![service::REMOVE.into()] } else { vec![service::INSTALL.into(), self.data.store.root.to_string_lossy().into_owned()] };
            sys::run_as_administrator(&args);
        }
        ui.label = Default::default();
    }

    /// The devices, which are dragged or moved with the arrows. Returns the one that moves and where to.
    fn mwb_tiles(&mut self, ui: &mut Ui, tiles: &[Rect], o: &Options, me: &str, enabled: bool) -> Option<(usize, usize)> {
        let mut change = None;
        for (slot, &at) in tiles.iter().enumerate() {
            let name = o.matrix[slot].as_str();
            let (status, border) = if name.is_empty() {
                ("", None)
            } else if same(name, me) {
                ("", Some(Argb::rgb(0x008000)))
            } else {
                status_of(self.mwb.status.as_object().and_then(|s| s.iter().find(|s| same(s.0, name))).and_then(|s| s.1.as_str()))
            };
            let id = ui.id(("tile", slot));
            ui.label = (format!("{} {}", res("MWB_PCNameLabel.PlaceholderText"), slot + 1), status.to_string());
            let st = ui.node(id, at, Role::Button, name, enabled && !name.is_empty(), 0);
            ui.fill(at, 4., if st.hover || st.press { ui.th.hover } else { ui.th.card });
            ui.stroke(at, 4., border.unwrap_or(ui.th.card_line), 2.);
            ui.ring(st, at, 4.);
            ui.icon('\u{E7F8}', 32., at.x + at.w / 2., at.y + 36., if name.is_empty() { ui.th.ink3 } else { ui.th.ink });
            let w = ui.measure(name, CAPTION).min(at.w - 12.);
            ui.say(name, CAPTION, at.x + (at.w - w) / 2., at.bottom() - 16., w + 1., ui.th.ink2);
            match ui.event {
                Some(Ev::Press { id: hit, at, .. }) if hit == id => self.mwb.drag = Some((slot, at)),
                Some(Ev::Drag { id: hit, at }) if hit == id => self.mwb.drag = Some((slot, at)),
                _ => {}
            }
            // The keyboard moves the device that has the focus.
            if let Some((key, _)) = ui.key_for(id) {
                let to = if key == VK_LEFT { slot.checked_sub(1) } else if key == VK_RIGHT { Some(slot + 1).filter(|&s| s < MAX_MACHINE) } else { None };
                if let Some(to) = to {
                    ui.take_key();
                    change = Some((slot, to));
                }
            }
        }
        // Released, here or anywhere else.
        if matches!(ui.event, Some(Ev::Click(_)))
            && let Some((from, at)) = self.mwb.drag.take()
            && let Some(to) = tiles.iter().position(|t| (t.x..t.right()).contains(&at.0) && (t.y..t.bottom()).contains(&at.1))
            && to != from
        {
            change = Some((from, to));
        }
        change
    }
    #[allow(clippy::too_many_arguments)]
    fn mwb_layout(&mut self, ui: &mut Ui, c: &mut Col, top: f32, i: usize, o: &Options, me: &str, enabled: bool) {
        cards::group(ui, c, res("MouseWithoutBorders_DeviceLayoutSettings.Header"));
        self.reveal(ui, c, top, i, "MachineMatrixString");
        let fit = (((c.w - 2. * PAD) / (TILE.0 + 8.)) as usize).max(1);
        let columns = if o.one_row { MAX_MACHINE } else { 2 }.min(fit);
        let rows = MAX_MACHINE.div_ceil(columns);
        let desc = res("MouseWithoutBorders_DeviceLayoutSettings.Description");
        let head = ui.paragraph_height(desc, CAPTION, c.w - 2. * PAD) + 20.;
        let r = cards::panel(ui, c, head + rows as f32 * (TILE.1 + 8.) + ROW + 20.);
        ui.paragraph(desc, CAPTION, r.x + PAD, r.y + 12., r.w - 2. * PAD, ui.th.ink2);
        let left = r.x + (r.w - columns as f32 * (TILE.0 + 8.) + 8.) / 2.;
        let tiles: [Rect; MAX_MACHINE] = std::array::from_fn(|n| rect(left + (n % columns) as f32 * (TILE.0 + 8.), r.y + head + (n / columns) as f32 * (TILE.1 + 8.), TILE.0, TILE.1));
        // They are where the devices are, whichever way the language goes.
        let change = ui.straight(r, |ui| self.mwb_tiles(ui, &tiles, o, me, enabled));
        if let Some((from, to)) = change
            && let Some(page) = pages::of(KEY)
        {
            self.data.save(page, "MachineMatrixString", json!(moved(o.matrix.clone(), from, to)));
        }
        let label = res("MouseWithoutBorders_ReconnectButton.Text");
        let width = ui.button_width(label, None);
        ui.label = (label.to_string(), res("MouseWithoutBorders_ReconnectTooltip.Text").to_string());
        if ui.button(ui.id("reconnect"), rect(r.right() - PAD - width, r.bottom() - ROW - 12., width, ROW), label, None, Button::Standard, enabled) {
            super::panel::signal(RECONNECT, self.data.private);
        }
        ui.label = Default::default();
        let control = cards::switch_width(ui);
        let at = cards::card(ui, c, &Card { desc: res("MouseWithoutBorders_MatrixOneRow.Description"), enabled, control, ..Card::new(res("MouseWithoutBorders_MatrixOneRow.Header")) });
        if cards::switch(ui, ui.id("MatrixOneRow"), at, o.one_row, enabled)
            && let Some(page) = pages::of(KEY)
        {
            self.data.save(page, "MatrixOneRow", json!(!o.one_row));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_device_moves_and_the_others_keep_their_order() {
        let m = ["A", "B", "C", ""].map(String::from);
        assert_eq!(moved(m.clone(), 0, 2), ["B", "C", "A", ""].map(String::from));
        assert_eq!(moved(m, 3, 1), ["A", "", "B", "C"].map(String::from));
    }
}
