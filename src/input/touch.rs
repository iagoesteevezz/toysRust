//! Grab And Move with fingers: what one or two of them mean on a touch screen and on a touchpad. Port of
//! PowerToys' TouchMove, TouchpadMove and InputSource; `Host` moves and resizes the window.
use crate::zones::Rect;

pub type At = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Move,
    /// Both fingers drag the closest edge or corner.
    Drag,
    /// The distance between them is what the window grows.
    Pinch,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Gestures {
    pub one_moves: bool,
    pub two_resize: bool,
    pub pinch: bool,
    /// Movement that makes a drag.
    pub threshold: At,
}
impl Gestures {
    pub fn any(&self) -> bool {
        self.one_moves || self.two_resize
    }
    fn far(&self, from: At, to: At) -> bool {
        (to.0 - from.0).abs() >= self.threshold.0 || (to.1 - from.1).abs() >= self.threshold.1
    }
}

pub trait Host {
    /// The modifier is held and still means us.
    fn held(&self) -> bool;
    /// Nothing is being dragged nor about to be.
    fn idle(&self) -> bool;
    /// What `begin` started goes on.
    fn active(&self) -> bool;
    fn can_move(&mut self, at: At) -> bool;
    /// False if the window there cannot.
    fn begin(&mut self, how: How, at: At) -> bool;
    fn to(&mut self, at: At);
    /// A window being moved is pinched from now on. False if its size cannot change.
    fn pinch(&mut self) -> bool;
    /// Pixels that a pinched window has grown since the pinch began, around a point.
    fn spread(&mut self, around: (f64, f64), by: At);
    /// Back to moving, from here.
    fn move_again(&mut self, at: At);
    fn finish(&mut self);
    fn cursor(&self) -> At;
    /// Takes the pointer there, and says where it ended.
    fn lead(&mut self, at: At) -> At;
    fn screen_width(&self, at: At) -> i32;
}

fn middle((a, b): (At, At)) -> (f64, f64) {
    ((a.0 as f64 + b.0 as f64) / 2., (a.1 as f64 + b.1 as f64) / 2.)
}
fn span((a, b): (At, At)) -> (f64, f64) {
    ((a.0 as f64 - b.0 as f64).abs(), (a.1 as f64 - b.1 as f64).abs())
}
/// How much `f` of two fingers changed, in pixels.
fn change(f: fn((At, At)) -> (f64, f64), from: (At, At), to: (At, At), scale: f64) -> At {
    let (a, b) = (f(from), f(to));
    (((b.0 - a.0) * scale).round() as i32, ((b.1 - a.1) * scale).round() as i32)
}

/// `r` grown by `by`, with the point `around` over the same part of it.
pub fn resize_around(r: Rect, around: (f64, f64), by: At, min: At, max: At) -> Rect {
    let (w, h) = (r.width() as f64, r.height() as f64);
    if w <= 0. || h <= 0. {
        return r;
    }
    let size = |old: f64, by: i32, min: i32, max: i32| (old + by as f64).min(max as f64).max(min as f64);
    let (nw, nh) = (size(w, by.0, min.0, max.0), size(h, by.1, min.1, max.1));
    let left = (around.0 + (r.left as f64 - around.0) * nw / w).round() as i32;
    let top = (around.1 + (r.top as f64 - around.1) * nh / h).round() as i32;
    Rect::new(left, top, left + nw.round() as i32, top + nh.round() as i32)
}

/// The central eighth, which is not close to any edge.
pub fn in_dead_zone(at: At, r: Rect) -> bool {
    let off = |p: i32, from: i32, len: i32| (p as f64 - from as f64 - len as f64 / 2.).abs() <= len as f64 / 16.;
    off(at.0, r.left, r.width()) && off(at.1, r.top, r.height())
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Phase {
    #[default]
    Idle,
    /// One finger, not moved yet.
    Armed,
    Moving,
    ArmedResize,
    Resizing,
    Pinching,
    /// Over or refused: waiting for the fingers to be lifted.
    Spent,
}

/// The fingers on a touch screen.
#[derive(Default)]
pub struct Screen {
    phase: Phase,
    ids: [u32; 2],
    start: At,
    last: At,
    origin: Option<(At, At)>,
    seen: Vec<u32>,
}

impl Screen {
    pub fn busy(&self) -> bool {
        self.phase != Phase::Idle
    }
    pub fn end(&mut self, h: &mut dyn Host) {
        if std::mem::take(&mut self.phase) != Phase::Idle && h.active() {
            h.finish();
        }
    }
    /// The fingers that are down, after any change. False if they are not for us: the next touch is let through.
    pub fn contacts(&mut self, h: &mut dyn Host, o: &Gestures, down: &[(u32, At)]) -> bool {
        let before = std::mem::replace(&mut self.seen, down.iter().map(|c| c.0).collect());
        let new = down.iter().find(|c| !before.contains(&c.0)).copied();
        let at = |id| down.iter().find(|c| c.0 == id).map(|c| c.1);
        if matches!(self.phase, Phase::Moving | Phase::Resizing | Phase::Pinching) && !h.active() {
            self.phase = Phase::Spent;
        }
        if self.phase == Phase::Idle {
            let Some((id, p)) = new else { return true };
            if !h.held() || !h.idle() || !h.can_move(p) {
                return false;
            }
            (self.phase, self.ids, self.start, self.last) = (Phase::Armed, [id; 2], p, p);
            return true;
        }
        let fingers = (at(self.ids[0]), at(self.ids[1]));
        match (self.phase, fingers) {
            (Phase::Armed | Phase::Spent, (None, _)) => self.phase = Phase::Idle,
            (Phase::Spent, _) => {}
            (Phase::Armed, _) if !h.held() => self.phase = Phase::Spent,
            (Phase::Armed, (Some(p), _)) => {
                self.last = p;
                if let Some((id, _)) = new.filter(|_| o.two_resize) {
                    (self.ids[1], self.origin) = (id, None);
                    if !o.pinch {
                        self.phase = Phase::ArmedResize;
                    } else if !h.begin(if o.one_moves { How::Move } else { How::Pinch }, self.start) {
                        self.phase = Phase::Idle;
                        return false;
                    } else {
                        self.phase = if !o.one_moves || h.pinch() { Phase::Pinching } else { Phase::Moving };
                    }
                } else if o.one_moves && o.far(self.start, p) {
                    if !h.begin(How::Move, self.start) {
                        self.phase = Phase::Idle;
                        return false;
                    }
                    self.phase = Phase::Moving;
                    h.to(p);
                }
            }
            (Phase::Moving, (Some(p), _)) => {
                self.last = p;
                h.to(p);
                if let Some((id, _)) = new.filter(|_| o.two_resize && o.pinch)
                    && h.pinch()
                {
                    (self.ids[1], self.origin, self.phase) = (id, None, Phase::Pinching);
                }
            }
            (Phase::Pinching, (Some(a), Some(b))) => {
                let from = *self.origin.get_or_insert((a, b));
                h.spread(middle(from), change(span, from, (a, b), 1.));
            }
            (Phase::Pinching, (Some(p), None) | (None, Some(p))) if o.one_moves && h.held() => {
                self.ids = if fingers.0.is_some() { [self.ids[0]; 2] } else { [self.ids[1]; 2] };
                (self.phase, self.last) = (Phase::Moving, p);
                h.move_again(p);
            }
            (Phase::ArmedResize | Phase::Resizing, (Some(a), Some(b))) => {
                let by = change(middle, *self.origin.get_or_insert((a, b)), (a, b), 1.);
                let p = (self.start.0 + by.0, self.start.1 + by.1);
                if self.phase == Phase::ArmedResize && o.far(self.start, p) {
                    if !h.begin(How::Drag, self.start) {
                        self.phase = Phase::Idle;
                        return false;
                    }
                    self.phase = Phase::Resizing;
                }
                if self.phase == Phase::Resizing {
                    h.to(p);
                }
            }
            _ => self.end(h),
        }
        true
    }
}

/// The fingers of one moment, which a touchpad may tell in several reports.
#[derive(Default)]
pub struct Frame {
    owed: u32,
    pub down: u32,
    pub fingers: Vec<(u32, At)>,
}
impl Frame {
    /// `count` is of the contacts told, those just lifted included; zero in the reports that go on with a frame.
    pub fn begin(&mut self, count: u32) {
        if count != 0 || self.done() {
            (self.owed, self.down) = (count, 0);
            self.fingers.clear();
        }
    }
    pub fn done(&self) -> bool {
        self.owed == 0
    }
    /// What comes after the last contact is left from before.
    pub fn add(&mut self, down: bool, finger: Option<(u32, At)>) {
        if self.done() {
            return;
        }
        self.owed -= 1;
        if down {
            self.down += 1;
            self.fingers.extend(finger);
        }
    }
}

/// What is known of the fingers on a touchpad.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Touch {
    /// Tells a touch from another.
    began: u64,
    count: u32,
    moved: bool,
    moved_lately: bool,
    width: i32,
    fingers: Vec<(u32, At)>,
}
impl Touch {
    fn two(&self) -> Option<(At, At)> {
        match self.fingers[..] {
            [a, b] if self.width > 0 && self.count == 2 => Some((a.1, b.1)),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct Pad {
    device: isize,
    touch: Touch,
    /// The device tells when a finger is lifted.
    lifts: bool,
    told: u64,
    motion: u64,
    anchor: At,
}
impl Pad {
    /// Times are in milliseconds.
    pub fn report(&mut self, device: isize, width: i32, lifts: bool, count: u32, fingers: Vec<(u32, At)>, now: u64) {
        let same = count != 0 && self.device == device && self.on(now);
        // Less is a finger at rest.
        let noise = (width / 500).max(1);
        let old = &self.touch;
        let mut moved = false;
        if let ([(id, p)], 1) = (&fingers[..], count) {
            let goes_on = same && old.count == 1 && old.width == width && matches!(old.fingers[..], [(o, _)] if o == *id);
            if goes_on {
                // The way made counts, not each step: a slow finger moves less than the noise at a time.
                for (p, anchor) in [(p.0, &mut self.anchor.0), (p.1, &mut self.anchor.1)] {
                    let by = p.saturating_sub(*anchor);
                    if by.abs() >= noise {
                        *anchor = p - by.signum() * (noise - 1);
                        moved = true;
                    }
                }
            } else {
                self.anchor = *p;
            }
        }
        if same {
            let far = |a: &(u32, At), b: &(u32, At)| a.0 == b.0 && ((a.1.0 - b.1.0).abs() >= noise || (a.1.1 - b.1.1).abs() >= noise);
            moved |= fingers.iter().any(|f| old.fingers.iter().any(|o| far(f, o)));
        } else {
            self.motion = 0;
            if count != 0 {
                self.touch.began = now.max(self.touch.began + 1);
            }
        }
        if moved {
            self.motion = now;
        }
        (self.device, self.lifts, self.told) = (device, lifts, now);
        self.touch = Touch { began: self.touch.began, count, moved, moved_lately: false, width, fingers };
    }
    fn on(&self, now: u64) -> bool {
        // Without a word of the lift, it reports only while touched.
        self.touch.count != 0 && now.saturating_sub(self.told) <= if self.lifts { 1000 } else { 60 }
    }
    pub fn touch(&self, now: u64) -> Touch {
        if !self.on(now) {
            return Touch::default();
        }
        Touch { moved_lately: !self.lifts || now.saturating_sub(self.motion) <= 100, ..self.touch.clone() }
    }
}

/// The fingers on a touchpad. One moves the window with the pointer, as Windows moves it.
#[derive(Default)]
pub struct Slide {
    phase: Phase,
    began: u64,
    start: At,
    last: At,
    /// A finger moved, and the pointer has not been looked at since.
    look: bool,
    ids: [u32; 2],
    origin: (At, At),
    /// Pixels in a unit of the touchpad.
    scale: f64,
    pinch: bool,
    by: At,
}

impl Slide {
    pub fn busy(&self) -> bool {
        self.phase != Phase::Idle
    }
    fn two(&self) -> bool {
        matches!(self.phase, Phase::ArmedResize | Phase::Resizing)
    }
    fn reset(&mut self) {
        (self.phase, self.look) = (Phase::Idle, false);
    }
    pub fn end(&mut self, h: &mut dyn Host) {
        if h.active() {
            if self.phase == Phase::Resizing {
                self.apply(h);
            }
            if self.phase != Phase::Idle {
                h.finish();
            }
        }
        self.reset();
    }
    fn arm_resize(&mut self, h: &dyn Host, t: &Touch, fingers: (At, At), pinch: bool) {
        self.start = h.cursor();
        *self = Self {
            phase: Phase::ArmedResize,
            began: t.began,
            start: self.start,
            last: self.start,
            look: false,
            ids: [t.fingers[0].0, t.fingers[1].0],
            origin: fingers,
            scale: h.screen_width(self.start) as f64 / t.width as f64,
            pinch,
            by: (0, 0),
        };
    }
    fn apply(&mut self, h: &mut dyn Host) {
        if self.pinch {
            return h.spread((self.start.0 as f64, self.start.1 as f64), self.by);
        }
        let to = (self.start.0 + self.by.0, self.start.1 + self.by.1);
        if to != self.last {
            self.last = to;
            let to = h.lead(to);
            h.to(to);
        }
    }

    /// After each frame of the touchpad.
    pub fn report(&mut self, h: &mut dyn Host, t: &Touch, o: &Gestures) {
        if !h.held() || (self.busy() && (t.count == 0 || t.began != self.began)) {
            self.end(h);
        }
        if !h.held() || t.count == 0 {
            return;
        }
        let slid = t.count == 1 && t.moved && o.one_moves;
        let two = t.two().filter(|_| o.two_resize);
        match self.phase {
            Phase::Idle | Phase::Armed => {
                if !h.idle() {
                    self.reset();
                } else if let Some(fingers) = two {
                    self.arm_resize(h, t, fingers, o.pinch);
                } else if slid {
                    if self.phase == Phase::Idle {
                        self.start = h.cursor();
                        (self.phase, self.last, self.began) = (Phase::Armed, self.start, t.began);
                    }
                    self.look = true;
                } else if t.count != 1 {
                    self.reset();
                }
            }
            Phase::Moving => self.look = t.count == 1 && (self.look || slid),
            Phase::ArmedResize | Phase::Resizing => match two {
                Some(fingers) if t.fingers.iter().all(|f| self.ids.contains(&f.0)) => self.by = change(if self.pinch { span } else { middle }, self.origin, fingers, self.scale),
                Some(fingers) => {
                    // Another finger took the place of one.
                    self.end(h);
                    if h.idle() {
                        self.arm_resize(h, t, fingers, o.pinch);
                    }
                }
                None if t.count == 2 && o.two_resize => {}
                None => self.end(h),
            },
            Phase::Pinching | Phase::Spent => {}
        }
    }

    /// Every few milliseconds while `busy`: Windows moves the pointer after the touchpad reports.
    pub fn tick(&mut self, h: &mut dyn Host, t: &Touch, o: &Gestures) {
        if t.count == 0 || t.began != self.began || !h.held() {
            return self.end(h);
        }
        match self.phase {
            Phase::Armed if !h.idle() || !t.moved_lately => self.reset(),
            Phase::Moving | Phase::Resizing if !h.active() => (self.phase, self.look) = (Phase::Spent, false),
            Phase::Armed | Phase::Moving if self.look => {
                if t.count != 1 || !t.moved_lately {
                    self.look = false;
                    return;
                }
                let p = h.cursor();
                if p == self.last {
                    return;
                }
                (self.last, self.look) = (p, false);
                if self.phase == Phase::Armed {
                    if !o.far(self.start, p) {
                        return;
                    }
                    if !h.begin(How::Move, self.start) {
                        self.phase = Phase::Spent;
                        return;
                    }
                    self.phase = Phase::Moving;
                }
                h.to(p);
            }
            _ if self.two() => {
                if self.phase == Phase::ArmedResize {
                    if !o.far((0, 0), self.by) {
                        return;
                    }
                    if !h.idle() || !h.begin(if self.pinch { How::Pinch } else { How::Drag }, self.start) {
                        self.phase = Phase::Spent;
                        return;
                    }
                    self.phase = Phase::Resizing;
                }
                self.apply(h);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        released: bool,
        refuses: bool,
        active: bool,
        pointer: At,
        did: Vec<String>,
    }
    impl Host for Fake {
        fn held(&self) -> bool {
            !self.released
        }
        fn idle(&self) -> bool {
            !self.active
        }
        fn active(&self) -> bool {
            self.active
        }
        fn can_move(&mut self, _: At) -> bool {
            !self.refuses
        }
        fn begin(&mut self, how: How, at: At) -> bool {
            self.did.push(format!("{how:?} {at:?}"));
            self.active = !self.refuses;
            self.active
        }
        fn to(&mut self, at: At) {
            self.did.push(format!("to {at:?}"));
        }
        fn pinch(&mut self) -> bool {
            self.did.push("pinch".into());
            true
        }
        fn spread(&mut self, around: (f64, f64), by: At) {
            self.did.push(format!("{around:?} by {by:?}"));
        }
        fn move_again(&mut self, at: At) {
            self.did.push(format!("again {at:?}"));
        }
        fn finish(&mut self) {
            self.active = false;
            self.did.push("end".into());
        }
        fn cursor(&self) -> At {
            self.pointer
        }
        fn lead(&mut self, at: At) -> At {
            self.pointer = at;
            at
        }
        fn screen_width(&self, _: At) -> i32 {
            2000
        }
    }
    impl Fake {
        fn did(&mut self) -> String {
            std::mem::take(&mut self.did).join("; ")
        }
    }
    const ALL: Gestures = Gestures { one_moves: true, two_resize: true, pinch: false, threshold: (4, 4) };
    const PINCH: Gestures = Gestures { pinch: true, ..ALL };

    /// False if some moment was not for us.
    fn screen(h: &mut Fake, o: Gestures, moments: &[&[(u32, At)]]) -> bool {
        let mut s = Screen::default();
        let ours = moments.iter().all(|m| s.contacts(h, &o, m));
        assert!(!s.busy() || moments.last().is_some_and(|m| !m.is_empty()));
        ours
    }

    #[test]
    fn a_finger_on_the_screen_moves() {
        let mut h = Fake::default();
        assert!(screen(&mut h, ALL, &[&[(1, (10, 10))], &[(1, (12, 11))], &[]]));
        assert_eq!(h.did(), "", "a touch without movement");
        assert!(screen(&mut h, ALL, &[&[(1, (10, 10))], &[(1, (14, 10))], &[(1, (30, 20))], &[]]));
        assert_eq!(h.did(), "Move (10, 10); to (14, 10); to (30, 20); end");
        assert!(screen(&mut h, Gestures { one_moves: false, ..ALL }, &[&[(1, (10, 10))], &[(1, (90, 10))]]));
        assert_eq!(h.did(), "");
        h.refuses = true;
        assert!(!screen(&mut h, ALL, &[&[(1, (10, 10))]]));
        (h.refuses, h.released) = (false, true);
        assert!(!screen(&mut h, ALL, &[&[(1, (10, 10))]]));
    }

    #[test]
    fn two_fingers_on_the_screen_resize() {
        let mut h = Fake::default();
        assert!(screen(&mut h, ALL, &[&[(1, (10, 10))], &[(1, (10, 10)), (2, (50, 10))], &[(1, (0, 10)), (2, (60, 10))], &[(1, (20, 10)), (2, (60, 30))], &[(2, (60, 30))], &[(2, (99, 99))], &[]]));
        // Spreading them does not move the middle, and what is left after lifting one is not another gesture.
        assert_eq!(h.did(), "Drag (10, 10); to (20, 20); end");
        let moments: &[&[(u32, At)]] = &[&[(1, (10, 10))], &[(1, (10, 10)), (2, (50, 10))], &[(1, (0, 10)), (2, (60, 30))], &[(2, (60, 30))], &[(2, (70, 30))], &[]];
        assert!(screen(&mut h, PINCH, moments));
        assert_eq!(h.did(), "Move (10, 10); pinch; (30.0, 20.0) by (0, 0); again (60, 30); to (70, 30); end");
        assert!(screen(&mut h, Gestures { one_moves: false, ..PINCH }, &[&[(1, (0, 0))], &[(1, (0, 0)), (2, (9, 9))], &[(1, (0, 0))]]) && !h.active);
        assert_eq!(h.did(), "Pinch (0, 0); end");
    }

    #[test]
    fn the_modifier_ends_it() {
        let (mut h, mut s) = (Fake::default(), Screen::default());
        s.contacts(&mut h, &ALL, &[(1, (0, 0))]);
        s.contacts(&mut h, &ALL, &[(1, (9, 0))]);
        (h.active, h.released) = (false, true);
        h.did();
        assert!(s.contacts(&mut h, &ALL, &[(1, (50, 0))]) && s.busy());
        assert!(s.contacts(&mut h, &ALL, &[]) && !s.busy());
        assert_eq!(h.did(), "");
    }

    #[test]
    fn sizes() {
        let r = Rect::new(100, 100, 500, 300);
        let max = (9999, 9999);
        assert_eq!(resize_around(r, (100., 100.), (40, -20), (0, 0), max), Rect::new(100, 100, 540, 280));
        assert_eq!(resize_around(r, (300., 200.), (40, 20), (0, 0), max), Rect::new(80, 90, 520, 310));
        assert_eq!(resize_around(r, (500., 300.), (-1000, -1000), (150, 50), max), Rect::new(350, 250, 500, 300));
        assert!(in_dead_zone((300, 200), r) && in_dead_zone((325, 212), r) && !in_dead_zone((326, 200), r) && !in_dead_zone((300, 213), r));
    }

    #[test]
    fn a_frame_may_take_several_reports() {
        let mut f = Frame::default();
        f.begin(3);
        f.add(true, Some((1, (5, 5))));
        f.add(false, None);
        assert!(!f.done());
        f.begin(0);
        f.add(true, Some((2, (6, 6))));
        f.add(true, Some((9, (0, 0))));
        assert!(f.done());
        assert_eq!((f.down, &f.fingers[..]), (2, &[(1, (5, 5)), (2, (6, 6))][..]));
    }

    #[test]
    fn a_finger_at_rest_does_not_move() {
        let mut p = Pad::default();
        let mut now = 0;
        let mut at = |p: &mut Pad, x: i32, after: u64| {
            now += after;
            p.report(1, 5000, true, 1, vec![(1, (x, 0))], now);
            p.touch(now)
        };
        assert!(!at(&mut p, 100, 1000).moved);
        assert!([101, 99, 106, 98].iter().all(|x| !at(&mut p, *x, 10).moved));
        let slow: Vec<bool> = (0..20).map(|i| at(&mut p, 95 + i, 10).moved).collect();
        assert!(!slow[0] && slow[19], "slowly, but it moves");
        let first = at(&mut p, 200, 10);
        assert!(first.moved && first.moved_lately && first.began == 1000);
        // Lifted without a word of it.
        assert_eq!(p.touch(60_000), Touch::default());
        assert_ne!(at(&mut p, 200, 60_000).began, first.began);
    }

    fn one(began: u64, moved: bool) -> Touch {
        Touch { began, count: 1, moved, moved_lately: true, width: 1000, fingers: vec![(1, (0, 0))] }
    }
    fn two(a: At, b: At) -> Touch {
        Touch { began: 1, count: 2, moved: true, moved_lately: true, width: 1000, fingers: vec![(1, a), (2, b)] }
    }

    #[test]
    fn a_finger_on_the_touchpad_moves() {
        let (mut h, mut s) = (Fake { pointer: (50, 50), ..Default::default() }, Slide::default());
        s.report(&mut h, &one(1, false), &ALL);
        assert!(!s.busy());
        s.report(&mut h, &one(1, true), &ALL);
        s.tick(&mut h, &one(1, true), &ALL);
        assert_eq!(h.did(), "", "the pointer has not moved yet");
        for x in [52, 60, 70] {
            h.pointer.0 = x;
            s.report(&mut h, &one(1, true), &ALL);
            s.tick(&mut h, &one(1, true), &ALL);
        }
        assert_eq!(h.did(), "Move (50, 50); to (60, 50); to (70, 50)");
        // The mouse moves the pointer, not the finger.
        h.pointer.0 = 99;
        s.report(&mut h, &one(1, false), &ALL);
        s.tick(&mut h, &one(1, false), &ALL);
        assert_eq!(h.did(), "");
        s.tick(&mut h, &Touch::default(), &ALL);
        assert_eq!((h.did().as_str(), s.busy()), ("end", false));
    }

    #[test]
    fn two_fingers_on_the_touchpad_resize() {
        let (mut h, mut s) = (Fake { pointer: (50, 50), ..Default::default() }, Slide::default());
        let mut go = |h: &mut Fake, o: &Gestures, t: Touch| {
            s.report(h, &t, o);
            s.tick(h, &t, o);
            h.did()
        };
        assert_eq!(go(&mut h, &ALL, two((100, 100), (200, 100))), "");
        assert_eq!(go(&mut h, &ALL, two((90, 100), (210, 100))), "");
        assert_eq!(go(&mut h, &ALL, two((110, 100), (210, 100))), "Drag (50, 50); to (70, 50)");
        assert_eq!(h.pointer, (70, 50), "the pointer goes with it");
        assert_eq!(go(&mut h, &ALL, one(1, true)), "end");
        h.pointer = (50, 50);
        assert_eq!(go(&mut h, &PINCH, two((100, 100), (200, 100))), "");
        assert_eq!(go(&mut h, &PINCH, two((150, 100), (250, 100))), "");
        assert_eq!(go(&mut h, &PINCH, two((100, 100), (250, 130))), "Pinch (50, 50); (50.0, 50.0) by (100, 60)");
        h.released = true;
        assert_eq!(go(&mut h, &PINCH, two((100, 100), (250, 130))), "(50.0, 50.0) by (100, 60); end");
        // Refused: not asked again until the fingers are others.
        let mut h = Fake { refuses: true, ..Default::default() };
        let mut s = Slide::default();
        for x in [100, 200, 300] {
            s.report(&mut h, &two((x, 0), (x + 50, 0)), &ALL);
            s.tick(&mut h, &two((x, 0), (x + 50, 0)), &ALL);
        }
        assert_eq!(h.did(), "Drag (0, 0)");
    }
}
