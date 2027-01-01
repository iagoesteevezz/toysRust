use super::{plate::{INK, Plate}, *};
use crate::{app::{log_err, tr}, logic, sys};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::System::Power::*;

pub(super) const PASSIVE: i32 = 0;
pub(super) const INDEFINITE: i32 = 1;
pub(super) const TIMED: i32 = 2;
pub(super) const EXPIRABLE: i32 = 3;

const T_SIGN: usize = 1;
const T_FADED: usize = 2;
/// What the shortcuts start, in their order, after the one that turns it on and off.
const MINUTES: [i32; 3] = [30, 60, 120];

pub struct Awake {
    cx: Cx,
    mode: i32,
    display: bool,
    display_off_when_locked: bool,
    locked: bool,
    /// Unix time at which a timed or expirable session ends.
    until: i64,
    /// Settings that started the current session, to ignore unrelated file changes.
    applied: Option<(i32, bool, i64)>,
    /// Off for a session asked in the command line, which leaves the settings file alone.
    pub persist: bool,
    hotkeys: [Hotkey; 4],
    plate: Option<Plate>,
}

pub(super) fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Awake {
    pub fn new(cx: Cx) -> Self {
        Self { cx, mode: PASSIVE, display: false, display_off_when_locked: true, locked: false, until: 0, applied: None, persist: true, hotkeys: Default::default(), plate: None }
    }
    fn apply(&self) {
        let mut state = ES_CONTINUOUS;
        if self.mode != PASSIVE {
            state |= ES_SYSTEM_REQUIRED;
            if self.display && !(self.locked && self.display_off_when_locked) {
                state |= ES_DISPLAY_REQUIRED;
            }
        }
        unsafe { SetThreadExecutionState(state) };
    }
    /// `span` is the length of a timed session in seconds, or when an expirable one ends.
    pub fn start(&mut self, mode: i32, display: bool, span: i64) {
        if self.applied.replace((mode, display, span)) == Some((mode, display, span)) && mode == self.mode {
            return self.apply();
        }
        (self.mode, self.display) = (mode, display);
        sys::kill_timer(self.cx.timer(0));
        match mode {
            TIMED => self.until = unix_now() + span,
            EXPIRABLE if span <= unix_now() => {
                // Same as PowerToys: a date in the past becomes "five minutes from now".
                self.until = unix_now() + 300;
                self.applied = Some((mode, display, self.until));
                self.save("expirationDateTime", json!(logic::format_iso(self.until)));
            }
            EXPIRABLE => self.until = span,
            _ => {}
        }
        if matches!(mode, TIMED | EXPIRABLE) {
            self.arm();
        }
        self.apply();
    }
    fn arm(&self) {
        let left = self.until - unix_now();
        // Long waits are split: SetTimer takes 32-bit milliseconds and does not count sleep time.
        sys::set_timer(self.cx.timer(0), (left.clamp(0, 60) * 1000).max(10) as u32);
    }
    fn finish(&mut self) {
        self.mode = PASSIVE;
        self.apply();
        sys::kill_timer(self.cx.timer(0));
        self.save("mode", json!(PASSIVE));
    }
    pub fn passive(&self) -> bool {
        self.mode == PASSIVE
    }
    /// What a shortcut asks for: mode and minutes.
    fn asked(&self, id: u8) -> (i32, i32) {
        match (id as usize).checked_sub(1).and_then(|n| MINUTES.get(n)) {
            Some(minutes) => (TIMED, *minutes),
            None => (if self.passive() { INDEFINITE } else { PASSIVE }, 0),
        }
    }
    fn say(&mut self, text: &str) {
        sys::kill_timer(self.cx.timer(T_FADED));
        if self.plate.is_none() {
            self.plate = Plate::new().map_err(|e| log_err("Awake sign", Err::<(), _>(e))).ok();
        }
        if let Some(p) = &self.plate {
            log_err("Awake sign", p.show(Some(('\u{EC32}', INK)), text, 14., 1));
        }
        sys::set_timer(self.cx.timer(T_SIGN), crate::prefs::sign_time());
    }
    fn save(&self, key: &str, v: serde_json::Value) {
        if !self.persist {
            return;
        }
        let path = self.cx.store.module_path("Awake");
        log_err("save Awake settings", Store::update(&path, |s| s["properties"][key] = v));
    }
}

impl Module for Awake {
    fn configure(&mut self, p: &Props) {
        self.display_off_when_locked = p.bool("allowDisplayOffWhileLocked", true);
        let (mode, display) = (p.int("mode", PASSIVE, 0..=3), p.bool("keepDisplayOn", false));
        let span = match mode {
            TIMED => p.int("intervalHours", 0, 0..=100_000) as i64 * 3600 + p.int("intervalMinutes", 1, 0..=100_000) as i64 * 60,
            EXPIRABLE => p.str("expirationDateTime").and_then(logic::parse_iso).unwrap_or(0),
            _ => 0,
        };
        self.start(mode, display, span);
        self.hotkeys = ["toggle_shortcut", "minutes_30_shortcut", "hour_1_shortcut", "hours_2_shortcut"].map(|k| p.hotkey(k, Hotkey::default()));
    }
    fn hotkeys(&self) -> Vec<(u8, Hotkey, bool)> {
        (0..).zip(self.hotkeys).map(|(id, h)| (id, h, false)).collect()
    }
    fn event(&mut self, ev: &Event) {
        match *ev {
            Event::Timer(t) if t == self.cx.timer(0) => {
                if unix_now() >= self.until { self.finish() } else { self.arm() }
            }
            Event::Hotkey { id, .. } => {
                let (mode, minutes) = self.asked(id);
                log_err("save settings", set_mode(&self.cx.store, mode, minutes));
                // The same time again counts from now, though the settings do not change.
                self.applied = None;
                self.start(mode, self.display, minutes as i64 * 60);
                if let Some((.., text)) = menu(&Props(&json!({}))).into_iter().find(|i| (i.0, i.1) == (mode, minutes)) {
                    self.say(&text);
                }
            }
            Event::Timer(t) if t == self.cx.timer(T_SIGN) => {
                sys::kill_timer(t);
                if let Some(p) = &self.plate {
                    log_err("Awake sign", p.fade(200));
                    sys::set_timer(self.cx.timer(T_FADED), 250);
                }
            }
            Event::Timer(t) if t == self.cx.timer(T_FADED) => {
                sys::kill_timer(t);
                self.plate = None;
            }
            Event::SessionLock(locked) => {
                self.locked = locked;
                self.apply();
            }
            Event::PowerResume if self.mode != PASSIVE => {
                if matches!(self.mode, TIMED | EXPIRABLE) {
                    self.arm();
                }
                self.apply();
            }
            _ => {}
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        for t in [0, T_SIGN, T_FADED] {
            sys::kill_timer(self.cx.timer(t));
        }
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

/// Tray menu entry: writes the settings file, which then takes effect like any other change.
pub fn set_mode(store: &Store, mode: i32, minutes: i32) -> std::io::Result<()> {
    Store::update(&store.module_path("Awake"), |s| {
        s["properties"]["mode"] = json!(mode);
        if mode == TIMED {
            s["properties"]["intervalHours"] = json!(minutes / 60);
            s["properties"]["intervalMinutes"] = json!(minutes % 60);
        }
    })
}
pub fn toggle_display(store: &Store) -> std::io::Result<()> {
    Store::update(&store.module_path("Awake"), |s| {
        let on = s["properties"]["keepDisplayOn"].as_bool().unwrap_or(false);
        s["properties"]["keepDisplayOn"] = json!(!on);
    })
}
/// Tray entries: mode, minutes and text. The times come from `customTrayTimes` (name -> seconds), as in PowerToys.
pub fn menu(p: &Props) -> Vec<(i32, i32, String)> {
    let mut items = vec![
        (PASSIVE, 0, tr("Off (use the power plan)", "Desactivado (según el plan de energía)").to_string()),
        (INDEFINITE, 0, tr("Keep awake indefinitely", "Mantener activo indefinidamente").to_string()),
    ];
    let custom: Vec<(String, i32)> = p.0["properties"]["customTrayTimes"].as_object().into_iter().flatten().filter_map(|(name, s)| Some((name.clone(), s.as_u64()?.div_ceil(60).min(i32::MAX as u64) as i32))).filter(|t| t.1 > 0).collect();
    let times = if custom.is_empty() {
        [(30, tr("Keep awake for 30 minutes", "Mantener activo 30 minutos")), (60, tr("Keep awake for 1 hour", "Mantener activo 1 hora")), (120, tr("Keep awake for 2 hours", "Mantener activo 2 horas"))].map(|(m, t)| (t.to_string(), m)).to_vec()
    } else {
        custom
    };
    items.extend(times.into_iter().map(|(name, minutes)| (TIMED, minutes, name)));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_start_a_time_again_and_turn_it_off() {
        let root = std::env::temp_dir().join(format!("toysrust-awake-{}", std::process::id()));
        let store = Rc::new(Store { root: root.clone() });
        let mut awake = Awake::new(Cx { index: 0, store: store.clone(), private: true });
        let read = || Store::read(&store.module_path("Awake")).unwrap()["properties"].clone();
        assert!(awake.hotkeys().iter().all(|h| h.1.key == 0), "none until the user chooses");
        assert_eq!([0, 1, 2, 3].map(|id| awake.asked(id)), [(INDEFINITE, 0), (TIMED, 30), (TIMED, 60), (TIMED, 120)]);
        let mut press = |id| {
            awake.event(&Event::Hotkey { module: 0, id });
            let was = (awake.mode, awake.until - unix_now());
            awake.until = 0;
            was
        };
        for _ in 0..2 {
            let (mode, left) = press(2);
            assert!(mode == TIMED && (3598..=3600).contains(&left), "{left}");
        }
        assert_eq!((&read()["mode"], &read()["intervalHours"], &read()["intervalMinutes"]), (&json!(TIMED), &json!(1), &json!(0)));
        assert_eq!(press(0).0, PASSIVE);
        assert_eq!(press(0).0, INDEFINITE);
        assert_eq!(read()["mode"], json!(INDEFINITE));
        drop(awake);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn tray_times_from_settings() {
        let none = json!({"properties": {}});
        let times: Vec<i32> = menu(&Props(&none)).iter().map(|m| m.1).collect();
        assert_eq!(times, [0, 0, 30, 60, 120]);
        let custom = json!({"properties": {"customTrayTimes": {"Meeting": 2700, "Lunch break": 61, "Never": 0}}});
        let items = menu(&Props(&custom));
        assert_eq!(items[2..], [(TIMED, 45, "Meeting".to_string()), (TIMED, 2, "Lunch break".to_string())]);
    }
}
