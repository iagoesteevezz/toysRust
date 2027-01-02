//! Shows a key combination as key caps and records a new one.
use super::{gfx::*, widgets::*, *};
use crate::{app::tr, modules::keyboard_manager::{remapped_keys, with_origin}, settings::Hotkey, sys};
use std::{cell::{Cell, RefCell}, collections::HashMap};
use windows::Win32::{Foundation::*, Graphics::Gdi::InvalidateRect, UI::WindowsAndMessaging::*};

#[derive(PartialEq, Debug)]
pub(crate) enum Cap {
    Win,
    Icon(char),
    Text(String),
}

fn key_cap(vk: u8) -> Cap {
    let name = match VIRTUAL_KEY(vk as u16) {
        VK_UP => return Cap::Icon('\u{E74A}'),
        VK_DOWN => return Cap::Icon('\u{E74B}'),
        VK_LEFT => return Cap::Icon('\u{E72B}'),
        VK_RIGHT => return Cap::Icon('\u{E72A}'),
        VK_ESCAPE => "Esc",
        VK_TAB => "Tab",
        VK_RETURN => tr("Enter", "Intro"),
        VK_SPACE => tr("Space", "Espacio"),
        VK_BACK => tr("Backspace", "Retroceso"),
        VK_PRIOR => tr("Page Up", "Re Pág"),
        VK_NEXT => tr("Page Down", "Av Pág"),
        VK_HOME => tr("Home", "Inicio"),
        VK_END => tr("End", "Fin"),
        VK_INSERT => "Insert",
        VK_DELETE => tr("Del", "Supr"),
        _ => "",
    };
    if !name.is_empty() {
        return Cap::Text(name.into());
    }
    // The small letters are the codes of the number pad and the function keys.
    if vk.is_ascii_digit() || vk.is_ascii_uppercase() {
        return Cap::Text((vk as char).into());
    }
    // The rest depends on the keyboard layout.
    let mut buf = [0u16; 32];
    let n = unsafe { GetKeyNameTextW((MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) << 16) as i32, &mut buf) };
    let name = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    Cap::Text(if name.is_empty() { format!("{vk:#04X}") } else { name })
}

/// The key in one or two words.
pub fn key_name(vk: u8) -> String {
    match (key_cap(vk), VIRTUAL_KEY(vk as u16)) {
        (Cap::Text(t), _) => t,
        (_, VK_UP) => "↑".into(),
        (_, VK_DOWN) => "↓".into(),
        (_, VK_LEFT) => "←".into(),
        _ => "→".into(),
    }
}

fn caps_of(h: Hotkey) -> Vec<Cap> {
    let mut v = vec![];
    if h.win {
        v.push(Cap::Win);
    }
    for (on, name) in [(h.ctrl, "Ctrl"), (h.alt, "Alt"), (h.shift, tr("Shift", "Mayús"))] {
        if on {
            v.push(Cap::Text(name.into()));
        }
    }
    if h.key != 0 {
        v.push(key_cap(h.key));
    }
    v
}

pub fn describe(h: Hotkey) -> String {
    let names = caps_of(h).into_iter().map(|c| match c {
        Cap::Win => "Win".to_string(),
        Cap::Icon('\u{E74A}') => tr("Up", "Arriba").into(),
        Cap::Icon('\u{E74B}') => tr("Down", "Abajo").into(),
        Cap::Icon('\u{E72B}') => tr("Left", "Izquierda").into(),
        Cap::Icon(_) => tr("Right", "Derecha").into(),
        Cap::Text(t) => t,
    });
    names.collect::<Vec<_>>().join(" + ")
}

/// Follows the keys while a shortcut is being recorded.
#[derive(Default)]
pub struct Recorder {
    held: Hotkey,
    /// Keys whose press was taken: the release must be taken too.
    taken: Vec<u8>,
    /// What Keyboard Manager turns keys into: a shortcut is used after it has.
    remapped: HashMap<u32, Vec<u8>>,
    pub done: Hotkey,
}

impl Recorder {
    /// Returns whether the key must not reach any program.
    pub fn key(&mut self, vk: u8, down: bool) -> bool {
        let slot = match VIRTUAL_KEY(vk as u16) {
            VK_LWIN | VK_RWIN => Some(&mut self.held.win),
            VK_CONTROL | VK_LCONTROL | VK_RCONTROL => Some(&mut self.held.ctrl),
            VK_SHIFT | VK_LSHIFT | VK_RSHIFT => Some(&mut self.held.shift),
            VK_MENU | VK_LMENU | VK_RMENU => Some(&mut self.held.alt),
            _ => None,
        };
        let modifier = slot.is_some();
        if let Some(s) = slot {
            *s = down;
        }
        if !down {
            let was = self.taken.iter().position(|k| *k == vk);
            return was.map(|i| self.taken.remove(i)).is_some();
        }
        let h = self.held;
        // The dialog itself is used with these.
        let navigates = [VK_TAB, VK_RETURN, VK_ESCAPE, VK_SPACE, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN].iter().any(|k| k.0 == vk as u16);
        if !modifier && navigates && !h.win && !h.ctrl && !h.alt && (!h.shift || vk as u16 == VK_TAB.0) {
            return false;
        }
        if !modifier {
            self.done = Hotkey { key: vk, ..h };
        }
        if !self.taken.contains(&vk) {
            self.taken.push(vk);
        }
        true
    }
    /// The same for a key of the keyboard, `code` being the one Keyboard Manager gives it.
    fn physical(&mut self, code: u32, down: bool) -> bool {
        match self.remapped.get(&code).cloned() {
            Some(keys) => keys.into_iter().fold(false, |taken, vk| self.key(vk, down) | taken),
            None => self.key(code as u8, down),
        }
    }
    /// What to show: the keys held right now or the last full combination.
    pub fn shown(&self) -> Hotkey {
        if self.taken.contains(&self.done.key) || self.held == Hotkey::default() { self.done } else { self.held }
    }
}

pub fn is_valid(h: Hotkey) -> bool {
    h.key != 0 && (h.win || h.ctrl || h.alt || h.shift)
}

thread_local! {
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
    static HOOK: Cell<Option<(HHOOK, HWND)>> = const { Cell::new(None) };
}

/// The recorder of the dialog that is open, if any.
pub fn recorder<R>(f: impl FnOnce(&mut Recorder) -> R) -> Option<R> {
    RECORDER.with_borrow_mut(|r| r.as_mut().map(f))
}

unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let (vk, down) = (k.vkCode, matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN));
        // One that Keyboard Manager sends is not changed again.
        let take = |r: &mut Recorder| if k.dwExtraInfo & 1 != 0 { r.key(vk as u8, down) } else { r.physical(with_origin(vk, k.flags.contains(LLKHF_EXTENDED)), down) };
        if vk != 0xFF && recorder(take) == Some(true) {
            if let Some((_, hwnd)) = HOOK.get() {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// The hook lives only while a recording dialog is open in the active window.
pub(super) fn sync_hook(hwnd: HWND, active: bool) {
    let wanted = active && RECORDER.with_borrow(Option::is_some);
    match (wanted, HOOK.get()) {
        (true, None) => {
            // Installed last, it sees the keys before the resident process does.
            let h = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(sys::instance()), 0) };
            HOOK.set(h.ok().map(|h| (h, hwnd)));
        }
        (false, Some((h, _))) => {
            let _ = unsafe { UnhookWindowsHookEx(h) };
            HOOK.set(None);
            recorder(|r| *r = Recorder { done: r.done, remapped: std::mem::take(&mut r.remapped), ..Default::default() });
        }
        _ => {}
    }
}

impl Ui {
    pub fn caps_width(&mut self, h: Hotkey, size: f32) -> f32 {
        caps_of(h).iter().map(|c| self.cap_width(c, size) + 4.).sum::<f32>() - 4.
    }
    fn cap_width(&mut self, c: &Cap, size: f32) -> f32 {
        match c {
            Cap::Text(t) => (self.measure(t, Style { size: size * 0.5, ..BODY }) + size * 0.55).max(size),
            _ => size,
        }
    }
    /// Key caps from `x`, `size` tall.
    pub fn caps(&mut self, h: Hotkey, x: f32, cy: f32, size: f32, accent: bool, dim: f32) {
        // The keys go in the same order in every language.
        let r = rect(x, cy - size / 2., self.caps_width(h, size), size);
        self.straight(r, |ui| ui.caps_in(h, x, cy, size, accent, dim));
    }
    fn caps_in(&mut self, h: Hotkey, mut x: f32, cy: f32, size: f32, accent: bool, dim: f32) {
        let (back, ink) = if accent { (self.th.accent, self.th.on_accent) } else { (self.th.control, self.th.ink) };
        for c in caps_of(h) {
            let w = self.cap_width(&c, size);
            let r = rect(x, cy - size / 2., w, size);
            self.fill(r, size * 0.18, back.alpha(dim));
            if !accent {
                self.stroke(r, size * 0.18, self.th.control_line, 1.);
            }
            match c {
                Cap::Win => {
                    let s = (size * 0.19).round();
                    for (i, j) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.)] {
                        self.fill(rect(r.cx() - s - 0.5 + i * (s + 1.), cy - s - 0.5 + j * (s + 1.), s, s), 0., ink.alpha(dim));
                    }
                }
                Cap::Icon(i) => self.icon(i, size * 0.45, r.cx(), cy, ink.alpha(dim)),
                Cap::Text(t) => self.centered(&t, Style { size: size * 0.5, ..BODY }, r, ink.alpha(dim)),
            }
            x += w + 4.;
        }
    }

    pub fn hotkey_width(&mut self, h: Hotkey) -> f32 {
        let text = if h.key == 0 { self.measure(tr("Not set", "Sin asignar"), BODY) } else { self.caps_width(h, 22.) };
        text + 46.
    }
    /// Button that shows the combination and opens the dialog to change it. `clash` says who else uses one.
    pub fn hotkey(&mut self, id: Id, r: Rect, value: Hotkey, default: Hotkey, enabled: bool, clash: &dyn Fn(Hotkey) -> Option<String>) -> Option<Hotkey> {
        let title = self.label.0.clone();
        let words = if value.key == 0 { tr("Not set", "Sin asignar").to_string() } else { describe(value) };
        let pressed = self.button(id, r, "", None, Kind::Standard, enabled);
        if let Some(n) = self.nodes.last_mut() {
            n.name = format!("{title}: {words}");
        }
        let dim = if enabled || self.th.contrast { 1. } else { 0.42 };
        if value.key == 0 {
            self.say(&words, BODY, r.x + 12., r.cy(), r.w - 40., self.th.ink2.alpha(dim));
        } else {
            self.caps(value, r.x + 6., r.cy(), 22., false, dim);
        }
        self.icon('\u{E70F}', 12., r.right() - 18., r.cy(), self.th.ink2.alpha(dim));
        if enabled && let Some(who) = (value.key != 0).then(|| clash(value)).flatten() {
            self.icon('\u{E7BA}', 14., r.x - 14., r.cy(), self.th.warn);
            self.tip(id, &format!("{} {who}", tr("Also used by", "También lo usa")));
        }
        if pressed {
            RECORDER.set(Some(Recorder { done: value, remapped: crate::prefs::root().map(remapped_keys).unwrap_or_default(), ..Default::default() }));
            self.open(id, false);
        }
        if !self.is_open(id) {
            return None;
        }
        let (shown, done) = recorder(|r| (r.shown(), r.done)).unwrap_or_default();
        let who = if done == value { None } else { clash(done) };
        let buttons = [(tr("Save", "Guardar"), Kind::Accent, is_valid(done)), (tr("Reset", "Restablecer"), Kind::Standard, true), (tr("Clear", "Quitar"), Kind::Standard, true), (tr("Cancel", "Cancelar"), Kind::Standard, true)];
        let hit = self.dialog(id, if title.is_empty() { tr("Activation shortcut", "Atajo de activación") } else { &title }, 460., 176., &buttons, |ui, r| {
            ui.paragraph(tr("Press a combination of keys to change this shortcut.", "Pulsa una combinación de teclas para cambiar este atajo."), BODY, r.x, r.y, r.w, ui.th.ink2);
            let field = rect(r.x, r.y + 30., r.w, 92.);
            ui.fill(field, 7., ui.th.control);
            ui.stroke(field, 7., ui.th.line, 1.);
            if shown == Hotkey::default() {
                ui.centered(tr("Not set", "Sin asignar"), BODY, field, ui.th.ink3);
            } else {
                let w = ui.caps_width(shown, 48.);
                ui.caps(shown, field.cx() - w / 2., field.cy(), 48., true, 1.);
            }
            let (glyph, tone, text) = if !is_valid(done) && done != Hotkey::default() {
                ('\u{E783}', Tone::Bad, tr("Use at least one of Win, Ctrl, Alt or Shift with another key.", "Usa al menos Win, Ctrl, Alt o Mayús junto con otra tecla.").to_string())
            } else if let Some(who) = &who {
                ('\u{E7BA}', Tone::Warn, format!("{} {who}", tr("Already used by", "Ya lo usa")))
            } else {
                return;
            };
            let c = ui.tone(tone);
            ui.icon(glyph, 14., r.x + 8., r.y + 146., c);
            ui.say(&text, CAPTION, r.x + 24., r.y + 146., r.w - 24., ui.th.ink);
        });
        let new = match hit {
            Some(0) => Some(done),
            Some(1) => Some(default),
            Some(2) => Some(Hotkey::default()),
            _ => None,
        };
        if hit.is_some() {
            self.close_popup();
        }
        if !self.is_open(id) {
            RECORDER.set(None);
        }
        new.filter(|n| *n != value)
    }
    /// The recorder must not outlive its dialog, however it was closed.
    pub(super) fn drop_recorder(&mut self) {
        if !self.any_popup() {
            RECORDER.set(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(r: &mut Recorder, keys: &[(VIRTUAL_KEY, bool)]) -> Vec<bool> {
        keys.iter().map(|(k, d)| r.key(k.0 as u8, *d)).collect()
    }

    #[test]
    fn records_a_combination_and_swallows_it() {
        let mut r = Recorder::default();
        assert_eq!(press(&mut r, &[(VK_LWIN, true), (VK_LCONTROL, true)]), [true, true]);
        assert_eq!(r.shown(), Hotkey { win: true, ctrl: true, ..Default::default() });
        press(&mut r, &[(VK_T, true)]);
        let want = Hotkey { win: true, ctrl: true, key: b'T', ..Default::default() };
        assert_eq!((r.shown(), r.done), (want, want));
        assert_eq!(press(&mut r, &[(VK_T, false), (VK_LWIN, false), (VK_LCONTROL, false)]), [true, true, true]);
        assert_eq!(r.shown(), want);
    }

    #[test]
    fn function_keys_are_not_letters() {
        assert_eq!([VK_F1, VK_F5, VK_F11, VK_F12, VK_A].map(|k| key_name(k.0 as u8)), ["F1", "F5", "F11", "F12", "A"]);
        assert_ne!(key_name(VK_NUMPAD1.0 as u8), "a");
    }

    #[test]
    fn leaves_the_keys_that_move_around_the_dialog() {
        let mut r = Recorder::default();
        assert_eq!(press(&mut r, &[(VK_TAB, true), (VK_TAB, false), (VK_RETURN, true), (VK_ESCAPE, true)]), [false; 4]);
        assert_eq!(press(&mut r, &[(VK_LMENU, true), (VK_SPACE, true)]), [true, true]);
        assert_eq!(r.done, Hotkey { alt: true, key: 0x20, ..Default::default() });
        // A key that was already down when recording started is released normally.
        assert_eq!(press(&mut Recorder::default(), &[(VK_LSHIFT, false)]), [false]);
    }

    #[test]
    fn records_what_keyboard_manager_turns_the_keys_into() {
        let mut r = Recorder { remapped: [(0xA4, vec![0xA2]), (0x14, vec![0xA2, 0xA0]), (0x15, vec![0x1B])].into(), ..Default::default() };
        assert!([(0xA4, true), (0x20, true), (0x20, false), (0xA4, false)].iter().all(|(k, d)| r.physical(*k, *d)));
        assert_eq!(r.done, Hotkey { ctrl: true, key: 0x20, ..Default::default() });
        assert_eq!(r.held, Hotkey::default());
        r.physical(0x14, true);
        assert_eq!(r.shown(), Hotkey { ctrl: true, shift: true, ..Default::default() });
        r.physical(0x14, false);
        assert!(!r.physical(0x15, true), "turned into Esc, it still closes the dialog");
    }

    #[test]
    fn needs_a_modifier() {
        let mut r = Recorder::default();
        press(&mut r, &[(VK_F5, true)]);
        assert!(!is_valid(r.done));
        press(&mut r, &[(VK_F5, false), (VK_RSHIFT, true), (VK_F5, true)]);
        assert!(is_valid(r.done));
    }
}
