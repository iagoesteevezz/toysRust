//! Grab And Move: what happens to the modifier key and the mouse buttons, and the arithmetic of
//! dragging edges. The key is kept from programs until it is clear that it was not for us, and then
//! given back. Port of the input part of PowerToys' GrabAndMove/main.cpp.
use crate::zones::Rect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Right,
}

/// A key as it was pressed, to give it back exactly.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    pub vk: u32,
    pub scan: u32,
    pub extended: bool,
}

/// Input for the programs, to be injected at once and in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Send {
    KeyDown(Key),
    KeyUp(Key),
    Down(Button),
    Up(Button),
    /// A key that does nothing, so that releasing the modifier alone opens no menu.
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hold {
    Undecided,
    /// Clicks go to the programs until the key is released.
    Passthrough,
    /// Something was dragged already, so the next press drags without waiting for movement.
    Activated,
}

struct Session {
    key: Key,
    hold: Hold,
    pressed: bool,
    /// Programs do not know that the key is down.
    absorbed: bool,
    replayed: bool,
    consumed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Press {
    pub button: Button,
    pub at: (i32, i32),
    /// The edge across from the closest one is to be dragged.
    pub opposite: bool,
}
impl Press {
    pub fn resizes(&self) -> bool {
        self.opposite || self.button == Button::Right
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Idle,
    /// Waiting to know if there is something to drag there. See `decide`.
    Asking { press: Press, moved: bool, released: bool },
    /// Down, but not moved yet: it may be a click.
    Pending(Press),
    Dragging(Press),
    /// Fingers drag it, not a button. See `gesture`.
    Gesture(Press),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Yes,
    NotHere,
    /// Nor anywhere else while the key is held.
    NotNow,
}

pub struct Engine {
    pub win: bool,
    pub absorb_alt: bool,
    pub resize: bool,
    pub opposite: Opposite,
    /// Movement that makes a drag.
    pub threshold: (i32, i32),
    session: Option<Session>,
    phase: Phase,
    /// Releases that nobody should see, because nobody saw the press.
    swallow_up: [bool; 2],
    swallow_key_up: Option<u32>,
    pub send: Vec<Send>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opposite {
    Ctrl,
    Shift,
    Disabled,
}

const SHIFT: [u32; 3] = [0x10, 0xA0, 0xA1];
const CTRL: [u32; 3] = [0x11, 0xA2, 0xA3];
const ALT: [u32; 3] = [0x12, 0xA4, 0xA5];
const WIN: [u32; 2] = [0x5B, 0x5C];

impl Default for Engine {
    fn default() -> Self {
        Self {
            win: false, absorb_alt: true, resize: true, opposite: Opposite::Ctrl, threshold: (4, 4),
            session: None, phase: Phase::Idle, swallow_up: [false; 2], swallow_key_up: None, send: vec![],
        }
    }
}

impl Engine {
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn in_session(&self) -> bool {
        self.session.is_some()
    }
    /// Whether the mouse has to go through here.
    pub fn needs_mouse(&self) -> bool {
        self.session.is_some() || self.phase != Phase::Idle || self.swallow_up.contains(&true)
    }
    fn is_modifier(&self, vk: u32) -> bool {
        if self.win { WIN.contains(&vk) } else { ALT.contains(&vk) }
    }
    pub fn is_opposite(&self, vk: u32) -> bool {
        self.resize && match self.opposite {
            Opposite::Ctrl => CTRL.contains(&vk),
            Opposite::Shift => SHIFT.contains(&vk),
            Opposite::Disabled => false,
        }
    }
    /// The key is held and still means us.
    pub fn armed(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.pressed && s.hold != Hold::Passthrough)
    }

    /// True if nobody else should see the key. `may_start` is asked only when the modifier goes down.
    pub fn key(&mut self, key: Key, down: bool, may_start: impl FnOnce() -> bool) -> bool {
        if self.swallow_key_up.take_if(|vk| *vk == key.vk).is_some() && !down {
            return true;
        }
        let modifier = self.is_modifier(key.vk);
        let opposite = self.is_opposite(key.vk);
        if let Some(s) = &mut self.session {
            if modifier {
                return if down { s.absorbed } else { self.key_released() };
            }
            // A shortcut after all.
            if s.absorbed && !s.consumed && !s.replayed {
                self.send.push(Send::KeyDown(s.key));
                (s.absorbed, s.replayed) = (false, true);
                s.pressed &= opposite;
            }
            s.pressed &= s.consumed || !down || opposite;
            return false;
        }
        if !modifier || !down || !may_start() {
            return false;
        }
        let absorbed = self.win || self.absorb_alt;
        self.session = Some(Session { key, hold: Hold::Undecided, pressed: true, absorbed, replayed: false, consumed: false });
        absorbed
    }
    fn key_released(&mut self) -> bool {
        self.flush_click();
        let dragging = matches!(self.phase, Phase::Dragging(_));
        self.stop_drag();
        let Some(s) = self.session.take() else { return false };
        let used = dragging || s.consumed;
        if !s.absorbed {
            if used && (self.win || (self.absorb_alt && s.replayed)) {
                self.send.push(Send::Nothing);
            }
            return false;
        }
        if used {
            return true;
        }
        if !s.replayed {
            self.send.push(Send::KeyDown(s.key));
            if self.win {
                self.send.push(Send::KeyUp(s.key));
                return true;
            }
        }
        false
    }
    fn replay_key(&mut self) {
        if let Some(s) = self.session.as_mut().filter(|s| s.absorbed && !s.replayed) {
            s.replayed = true;
            self.send.push(Send::KeyDown(s.key));
        }
    }
    fn click(&mut self, b: Button) {
        self.replay_key();
        self.send.extend([Send::Down(b), Send::Up(b)]);
    }
    /// A press that did not become a drag is given back as a click; its release will be extra.
    fn flush_click(&mut self) {
        let (press, released) = match self.phase {
            Phase::Asking { press, released, .. } => (press, released),
            Phase::Pending(press) => (press, false),
            _ => return,
        };
        self.phase = Phase::Idle;
        self.click(press.button);
        self.swallow_up[press.button as usize] |= !released;
    }
    fn stop_drag(&mut self) {
        if let Phase::Dragging(p) = self.phase {
            self.swallow_up[p.button as usize] = true;
        }
        if matches!(self.phase, Phase::Dragging(_) | Phase::Gesture(_)) {
            self.phase = Phase::Idle;
        }
    }
    /// The press belongs to the program below.
    fn pass_press(&mut self, b: Button) {
        self.replay_key();
        if let Some(s) = self.session.as_mut().filter(|s| s.replayed) {
            s.absorbed = false;
        }
        self.send.push(Send::Down(b));
    }

    /// True if nobody else should see the press.
    pub fn press(&mut self, b: Button, at: (i32, i32), opposite: bool) -> bool {
        self.swallow_up[b as usize] = false;
        if !self.armed() {
            // Left over from before another key was pressed.
            let old = match self.phase {
                Phase::Asking { press, released: false, .. } | Phase::Pending(press) | Phase::Dragging(press) => press.button,
                _ => return false,
            };
            self.flush_click();
            self.stop_drag();
            if let Some(s) = self.session.as_mut().filter(|s| s.replayed) {
                (s.absorbed, s.hold) = (false, Hold::Passthrough);
            }
            self.swallow_up[old as usize] = old != b;
            // What we just injected has to arrive first.
            self.send.push(Send::Down(b));
            return true;
        }
        match self.phase {
            Phase::Dragging(p) => {
                self.swallow_up[b as usize] = p.button != b;
                true
            }
            // Pressing the touchpad while sliding on it.
            Phase::Gesture(_) => {
                self.swallow_up[b as usize] = true;
                true
            }
            Phase::Asking { press, .. } | Phase::Pending(press) if press.button != b => false,
            _ if b == Button::Right && !self.resize => {
                self.pass_press(b);
                true
            }
            _ => {
                self.phase = Phase::Asking { press: Press { button: b, at, opposite }, moved: false, released: false };
                true
            }
        }
    }
    /// True if nobody else should see the release.
    pub fn release(&mut self, b: Button) -> bool {
        if std::mem::take(&mut self.swallow_up[b as usize]) {
            return true;
        }
        match &mut self.phase {
            Phase::Asking { press, released, .. } if press.button == b => *released = true,
            Phase::Pending(p) if p.button == b => {
                self.phase = Phase::Idle;
                self.click(b);
                self.hold(Hold::Passthrough);
            }
            Phase::Dragging(p) if p.button == b => self.phase = Phase::Idle,
            _ => return false,
        }
        true
    }
    pub fn moved(&mut self, at: (i32, i32)) {
        let (tx, ty) = self.threshold;
        let far = |p: &Press| (at.0 - p.at.0).abs() >= tx || (at.1 - p.at.1).abs() >= ty;
        match &mut self.phase {
            Phase::Asking { press, moved, released: false } => *moved |= far(press),
            Phase::Pending(p) if far(p) => {
                let p = *p;
                self.drag(p);
            }
            _ => {}
        }
    }
    /// Answers `Phase::Asking`.
    pub fn decide(&mut self, answer: Answer) {
        let Phase::Asking { press, moved, released } = self.phase else { return };
        self.phase = Phase::Idle;
        let again = self.session.as_ref().is_some_and(|s| s.hold == Hold::Activated);
        match answer {
            Answer::Yes if released && again => {}
            Answer::Yes if released => {
                self.click(press.button);
                self.hold(Hold::Passthrough);
            }
            Answer::Yes if moved || again => self.drag(press),
            Answer::Yes => self.phase = Phase::Pending(press),
            _ => {
                self.pass_press(press.button);
                if released {
                    self.send.push(Send::Up(press.button));
                }
                if answer == Answer::NotNow {
                    self.hold(Hold::Passthrough);
                }
            }
        }
    }
    /// Fingers start dragging, as `press` would have. False if it is not the moment.
    pub fn gesture(&mut self, press: Press) -> bool {
        let yes = self.armed() && self.phase == Phase::Idle;
        if yes {
            self.phase = Phase::Gesture(press);
            self.hold(Hold::Activated);
        }
        yes
    }
    pub fn end_gesture(&mut self) {
        if matches!(self.phase, Phase::Gesture(_)) {
            self.phase = Phase::Idle;
        }
    }
    fn drag(&mut self, p: Press) {
        self.phase = Phase::Dragging(p);
        self.hold(Hold::Activated);
    }
    fn hold(&mut self, h: Hold) {
        if let Some(s) = &mut self.session {
            s.hold = h;
            s.consumed |= h == Hold::Activated;
        }
    }
    /// The key was released where we could not see it, or we are leaving: nothing may stay pressed.
    pub fn abandon(&mut self) {
        self.flush_click();
        self.stop_drag();
        if let Some(s) = self.session.take().filter(|s| s.replayed) {
            self.send.push(Send::KeyUp(s.key));
            self.swallow_key_up = Some(s.key.vk);
        }
    }
}

/// An edge or corner: -1 left or top, 1 right or bottom, 0 neither.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Handle {
    pub x: i32,
    pub y: i32,
}

impl Handle {
    pub fn closest(at: (i32, i32), r: Rect) -> Self {
        const ALL: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
        let pick = |v, from, to| match v {
            -1 => from,
            1 => to,
            _ => (from + to) / 2,
        };
        let (x, y) = ALL.into_iter().min_by_key(|(x, y)| {
            let (dx, dy) = ((at.0 - pick(*x, r.left, r.right)) as i64, (at.1 - pick(*y, r.top, r.bottom)) as i64);
            dx * dx + dy * dy
        }).unwrap();
        Self { x, y }
    }
    pub fn across(self) -> Self {
        Self { x: -self.x, y: -self.y }
    }
    pub fn drag(self, r: Rect, dx: i32, dy: i32) -> Rect {
        const MIN: (i32, i32) = (150, 50);
        let axis = |side, from, to, by, min| match side {
            -1 => (i32::min(from + by, to - min), to),
            1 => (from, i32::max(to + by, from + min)),
            // Grows if it was too small, as the original does.
            _ => (from, i32::max(to, from + min)),
        };
        let (left, right) = axis(self.x, r.left, r.right, dx, MIN.0);
        let (top, bottom) = axis(self.y, r.top, r.bottom, dy, MIN.1);
        Rect { left, top, right, bottom }
    }
}

/// Where a maximized window of size `max` goes when restored to `size`, so that `at` stays over the
/// same part of it.
pub fn restored(at: (i32, i32), max: Rect, size: (i32, i32)) -> Rect {
    let along = |p: i32, from: i32, len: i32, new: i32| {
        let ratio = if len > 0 { (p - from) as f32 / len as f32 } else { 0.5 };
        p - (new as f32 * ratio) as i32
    };
    let (x, y) = (along(at.0, max.left, max.width(), size.0), along(at.1, max.top, max.height(), size.1));
    Rect::new(x, y, x + size.0, y + size.1)
}

#[cfg(test)]
mod tests {
    use super::{Button::*, *};

    const KEY: Key = Key { vk: 0xA4, scan: 0x38, extended: false };
    const LWIN: Key = Key { vk: 0x5B, scan: 0x5B, extended: true };
    const CTRL_KEY: Key = Key { vk: 0xA2, scan: 0x1D, extended: false };
    const F4: Key = Key { vk: 0x73, scan: 0x3E, extended: false };
    const FROM: (i32, i32) = (100, 100);

    fn held() -> Engine {
        let mut e = Engine::default();
        assert!(e.key(KEY, true, || true) && e.key(KEY, true, || unreachable!()));
        e
    }
    fn sent(e: &mut Engine) -> Vec<Send> {
        std::mem::take(&mut e.send)
    }
    fn dragging(b: Button) -> Engine {
        let mut e = held();
        assert!(e.press(b, FROM, false));
        e.decide(Answer::Yes);
        assert!(matches!(e.phase(), Phase::Pending(_)));
        e.moved((103, 97));
        assert!(matches!(e.phase(), Phase::Pending(_)));
        e.moved((104, 100));
        assert_eq!(e.phase(), Phase::Dragging(Press { button: b, at: FROM, opposite: false }));
        e
    }

    #[test]
    fn tapping_the_key_gives_it_back() {
        let mut e = held();
        // The real release follows the press we inject.
        assert!(!e.key(KEY, false, || true));
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY)]);
        assert!(!e.needs_mouse());
        let mut e = Engine { win: true, ..Default::default() };
        assert!(!e.key(KEY, true, || true) && e.key(LWIN, true, || true) && e.key(LWIN, false, || true));
        assert_eq!(sent(&mut e), [Send::KeyDown(LWIN), Send::KeyUp(LWIN)]);
    }

    #[test]
    fn shortcuts_work_and_stop_us() {
        let mut e = held();
        assert!(!e.key(F4, true, || true));
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY)]);
        assert!(!e.press(Left, FROM, false));
        assert!(!e.key(F4, false, || true) && !e.key(KEY, true, || true) && !e.key(KEY, false, || true));
        assert_eq!(sent(&mut e), []);
        assert!(!e.needs_mouse());
        // The key for the opposite edge does not.
        let mut e = held();
        assert!(!e.key(CTRL_KEY, true, || true));
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY)]);
        assert!(e.press(Left, FROM, true));
        e.decide(Answer::Yes);
        e.moved((200, 100));
        assert!(matches!(e.phase(), Phase::Dragging(p) if p.resizes()));
        assert!(e.release(Left) && !e.key(KEY, false, || true));
        assert_eq!(sent(&mut e), [Send::Nothing]);
    }

    #[test]
    fn not_absorbed() {
        let mut e = Engine { absorb_alt: false, ..Default::default() };
        assert!(!e.key(KEY, true, || true));
        assert!(e.press(Left, FROM, false) && e.release(Left));
        e.decide(Answer::Yes);
        assert_eq!(sent(&mut e), [Send::Down(Left), Send::Up(Left)]);
        assert!(!e.key(KEY, false, || true) && !e.needs_mouse());
        assert!(!e.key(KEY, true, || false) && !e.in_session());
    }

    #[test]
    fn drag_and_release() {
        for b in [Left, Right] {
            let mut e = dragging(b);
            assert!(e.press(if b == Left { Right } else { Left }, FROM, false));
            assert!(e.release(if b == Left { Right } else { Left }));
            assert!(e.release(b) && e.phase() == Phase::Idle);
            // The second drag needs no movement, and a click then does nothing.
            assert!(e.press(b, FROM, false));
            e.decide(Answer::Yes);
            assert!(matches!(e.phase(), Phase::Dragging(_)) && e.release(b));
            assert!(e.press(b, FROM, false) && e.release(b));
            e.decide(Answer::Yes);
            assert!(e.key(KEY, false, || true) && !e.needs_mouse());
            assert_eq!(sent(&mut e), []);
        }
    }

    #[test]
    fn key_released_first() {
        let mut e = dragging(Left);
        assert!(e.key(KEY, false, || true));
        assert_eq!((e.phase(), e.in_session(), e.needs_mouse()), (Phase::Idle, false, true));
        assert!(e.release(Left) && !e.needs_mouse());
        assert_eq!(sent(&mut e), []);
        // Before moving: it was a click.
        let mut e = held();
        e.press(Left, FROM, false);
        e.decide(Answer::Yes);
        assert!(!e.key(KEY, false, || true));
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY), Send::Down(Left), Send::Up(Left)]);
        assert!(e.release(Left) && !e.needs_mouse());
        // A release that never came does not eat the next one.
        let mut e = dragging(Left);
        e.key(KEY, false, || true);
        assert!(!e.press(Left, FROM, false) && !e.release(Left) && !e.needs_mouse());
    }

    #[test]
    fn click_reaches_the_program() {
        for late in [false, true] {
            let mut e = held();
            assert!(e.press(Left, FROM, false));
            if late {
                assert!(e.release(Left));
                e.decide(Answer::Yes);
            } else {
                e.decide(Answer::Yes);
                assert!(e.release(Left));
            }
            assert_eq!(sent(&mut e), [Send::KeyDown(KEY), Send::Down(Left), Send::Up(Left)]);
            // From here on, clicks are normal ones.
            assert!(!e.press(Left, FROM, false) && !e.release(Left));
            assert!(!e.key(KEY, false, || true) && !e.needs_mouse());
            assert_eq!(sent(&mut e), []);
        }
    }

    #[test]
    fn nothing_to_drag_there() {
        let mut e = held();
        assert!(e.press(Left, FROM, false));
        e.decide(Answer::NotHere);
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY), Send::Down(Left)]);
        assert!(!e.release(Left));
        // Another window may still be dragged.
        assert!(e.press(Left, FROM, false) && e.release(Left));
        e.decide(Answer::NotNow);
        assert_eq!(sent(&mut e), [Send::Down(Left), Send::Up(Left)]);
        assert!(!e.press(Left, FROM, false) && !e.key(KEY, false, || true) && !e.needs_mouse());
        // Without resizing, the right button is not ours.
        let mut e = Engine { resize: false, ..held() };
        assert!(e.press(Right, FROM, false) && !e.release(Right));
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY), Send::Down(Right)]);
    }

    #[test]
    fn key_pressed_in_the_middle_of_a_click() {
        let mut e = held();
        e.press(Left, FROM, false);
        e.decide(Answer::Yes);
        assert!(!e.key(F4, true, || true));
        assert!(e.press(Right, FROM, false));
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY), Send::Down(Left), Send::Up(Left), Send::Down(Right)]);
        assert!(e.release(Left) && !e.release(Right));
        assert!(!e.key(KEY, false, || true) && !e.needs_mouse());
    }

    #[test]
    fn abandoning_leaves_nothing_pressed() {
        let mut e = held();
        e.abandon();
        assert!(sent(&mut e).is_empty() && !e.needs_mouse() && !e.key(KEY, false, || true));
        let mut e = held();
        e.press(Left, FROM, false);
        e.abandon();
        assert_eq!(sent(&mut e), [Send::KeyDown(KEY), Send::Down(Left), Send::Up(Left), Send::KeyUp(KEY)]);
        assert!(e.release(Left) && e.key(KEY, false, || true) && !e.key(KEY, false, || true));
        let mut e = dragging(Right);
        e.abandon();
        assert!(sent(&mut e).is_empty() && e.release(Right) && !e.needs_mouse());
    }

    #[test]
    fn fingers_drag_without_a_button() {
        let press = Press { button: Left, at: FROM, opposite: false };
        assert!(!Engine::default().gesture(press), "only with the key");
        let mut e = held();
        assert!(e.gesture(press) && !e.gesture(press) && e.phase() == Phase::Gesture(press));
        assert!(e.press(Left, FROM, false) && e.release(Left), "a click of the touchpad is part of it");
        e.end_gesture();
        assert!(e.phase() == Phase::Idle && e.gesture(press));
        assert!(e.key(KEY, false, || true) && !e.needs_mouse());
        assert_eq!(sent(&mut e), [], "and no menu opens");
        let mut e = held();
        e.key(F4, true, || true);
        assert!(!e.gesture(press));
    }

    #[test]
    fn handles() {
        let r = Rect::new(100, 100, 500, 401);
        for (at, x, y) in [((0, 0), -1, -1), ((300, 90), 0, -1), ((499, 101), 1, -1), ((480, 250), 1, 0), ((600, 600), 1, 1), ((300, 400), 0, 1), ((110, 390), -1, 1), ((101, 249), -1, 0), ((300, 250), 0, -1)] {
            assert_eq!(Handle::closest(at, r), Handle { x, y }, "{at:?}");
        }
        assert_eq!(Handle { x: -1, y: 1 }.across(), Handle { x: 1, y: -1 });
        assert_eq!(Handle { x: -1, y: -1 }.drag(r, 10, -20), Rect::new(110, 80, 500, 401));
        assert_eq!(Handle { x: 1, y: 0 }.drag(r, 10, -20), Rect::new(100, 100, 510, 401));
        assert_eq!(Handle { x: -1, y: -1 }.drag(r, 1000, 1000), Rect::new(350, 351, 500, 401));
        assert_eq!(Handle { x: 1, y: 1 }.drag(r, -1000, -1000), Rect::new(100, 100, 250, 150));
    }

    #[test]
    fn restoring_keeps_the_grabbed_point() {
        let max = Rect::new(-8, -8, 1928, 1048);
        assert_eq!(restored((960, 10), max, (800, 600)), Rect::new(560, 0, 1360, 600));
        assert_eq!(restored((-8, -8), max, (800, 600)), Rect::new(-8, -8, 792, 592));
    }
}
