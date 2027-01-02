//! Decides what happens to each key, inside the low-level hook. Sending keys calls the hook again before
//! returning, so the state is never borrowed while sending.
use super::{keys::*, launch::Launch};
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc, sync::Arc};

/// The keyboard and the system, so the tests can replace them.
pub trait Input {
    fn down(&self, vk: u32) -> bool;
    /// False only if nothing could be sent, for example because the active window has more privileges.
    fn send(&self, keys: &[Key]) -> bool;
    /// File name of the active program.
    fn foreground(&self) -> String;
    fn launch(&self, what: &Arc<Launch>);
    /// In milliseconds.
    fn now(&self) -> u64;
}

/// Windows waits at most a second before it repeats a key.
const REPEAT_MS: u64 = 2000;

#[derive(Clone, Copy, Debug)]
pub struct Press {
    /// With `NUMPAD` when it applies.
    pub code: u32,
    pub down: bool,
    pub tag: usize,
}

#[derive(Clone, Debug)]
pub enum Target {
    /// Perhaps `DISABLED`.
    Key(u32),
    Shortcut(Shortcut),
    Text(Rc<str>),
    Launch(Arc<Launch>),
}

impl Target {
    /// Every key it presses.
    pub fn codes(&self) -> Vec<u32> {
        match self {
            Self::Key(k) => vec![real(*k)],
            Self::Shortcut(s) => s.codes().collect(),
            _ => vec![],
        }
    }
    /// Presses or releases all of it.
    fn keys(&self, up: bool) -> Vec<Key> {
        let mut out = vec![];
        match self {
            Self::Key(k) => out.push(Key::new(real(*k), up, SINGLE_TAG)),
            Self::Shortcut(s) => {
                let modifiers = |out: &mut _| s.push_modifiers(out, &Mods::default(), up, SINGLE_TAG, &Shortcut::default(), 0);
                if up {
                    out.push(Key::new(s.action, up, SINGLE_TAG));
                    modifiers(&mut out);
                } else {
                    modifiers(&mut out);
                    out.push(Key::new(s.action, up, SINGLE_TAG));
                }
            }
            _ => {}
        }
        out
    }
}

/// A shortcut with a new meaning.
#[derive(Clone, Debug)]
pub struct Remap {
    pub from: Shortcut,
    pub to: Target,
    /// Not even with other keys held.
    pub exact: bool,
    /// The user holds it and programs see `to` instead.
    pub invoked: bool,
    /// Which modifiers the user pressed, for those that can be on either side.
    held: Mods,
    /// Only for disabled shortcuts: its action key is still held.
    pub action_down: bool,
    /// The first key of its chord was pressed.
    chord: bool,
}

impl Remap {
    pub fn new(from: Shortcut, to: Target, exact: bool) -> Self {
        Self { from, to, exact, invoked: false, held: Mods::default(), action_down: false, chord: false }
    }
    fn reset(&mut self) {
        (self.invoked, self.held, self.action_down) = (false, Mods::default(), false);
    }
}

/// The configuration file. Longer shortcuts go first.
#[derive(Clone, Default, Debug)]
pub struct Config {
    pub keys: HashMap<u32, Target>,
    /// For keys pressed and released with nothing in between.
    pub alone: HashMap<u32, Target>,
    pub texts: HashMap<u32, Rc<str>>,
    pub global: Vec<Remap>,
    pub apps: HashMap<String, Vec<Remap>>,
}

impl Config {
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.alone.is_empty() && self.texts.is_empty() && self.global.is_empty() && self.apps.is_empty()
    }
    pub fn sort(&mut self) {
        self.apps.values_mut().chain([&mut self.global]).for_each(|t| t.sort_by_key(|r| std::cmp::Reverse(r.from.size())));
    }
    /// `app` must have shortcuts of its own.
    fn table(&mut self, app: Option<&str>) -> &mut Vec<Remap> {
        match app {
            Some(app) => self.apps.get_mut(app).unwrap(),
            None => &mut self.global,
        }
    }
}

#[derive(Default)]
pub struct State {
    pub config: Config,
    /// Keys of `alone` that are held: nothing else happened yet, or they already act as themselves.
    pending: Vec<u32>,
    combined: Vec<u32>,
    /// Their replacement could not be sent, so programs got the original.
    failed: Vec<u32>,
    numpad: Vec<u32>,
    /// Program whose shortcut is being held, even if another one becomes active.
    pub app: Option<String>,
    alt_gr: bool,
    /// Keys the user holds, and keys that programs see pressed because of us.
    physical: Vec<u32>,
    injected: Vec<u32>,
}

/// What to do with a key press, once the state is not borrowed.
enum Step {
    Pass,
    Swallow,
    Send(Vec<Key>),
    Text(Vec<Key>, Rc<str>),
    Launch(Arc<Launch>),
}

pub struct Engine<I> {
    pub input: I,
    pub state: RefCell<State>,
    depth: Cell<usize>,
    /// The key being handled was already held.
    repeated: Cell<bool>,
    /// The last key pressed, and when.
    last: Cell<(u32, u64)>,
}

fn set(list: &mut Vec<u32>, code: u32, on: bool) {
    list.retain(|&k| k != code);
    if on {
        list.push(code);
    }
}
/// Windows reports the left key when it is sent the code for either side.
fn sided(vk: u32) -> u32 {
    modifier(vk).map_or(vk, |(i, side)| if side == Side::Both { MODS[i][1] } else { vk })
}

impl<I: Input> Engine<I> {
    pub fn new(input: I) -> Self {
        Self { input, state: Default::default(), depth: Cell::new(0), repeated: Cell::new(false), last: Cell::new((0, 0)) }
    }

    /// Whether to hide the key from everything else.
    pub fn key(&self, press: Press) -> bool {
        if press.tag == SUPPRESS_TAG {
            return true;
        }
        let (vk, ours) = (press.code & !NUMPAD, press.tag & 1 != 0);
        // The user's key, not the copy of it that we send to be looked at again.
        let outer = !ours && self.depth.get() == 0;
        if outer {
            // With Num Lock, Shift changes the code of a key of the numeric pad between its press and its release.
            let key = numpad_digit(press.code).unwrap_or(vk);
            let physical = &mut self.state.borrow_mut().physical;
            // One released where the hook does not see it, like the lock screen, still looks held: it does not repeat.
            let now = self.input.now();
            let (last, at) = self.last.get();
            self.repeated.set(press.down && physical.contains(&key) && last == key && now.saturating_sub(at) < REPEAT_MS);
            if press.down {
                self.last.set((key, now));
            }
            set(physical, key, press.down);
        }
        self.depth.update(|d| d + 1);
        let mut p = press;
        let mut swallow = self.alone(p) || self.single(&mut p) || self.app(p) || self.text(p) || self.global(p);
        self.depth.update(|d| d - 1);
        // Its state changes before the hook runs, so swallowing the key is not enough.
        if swallow && press.down && vk == NUM_LOCK {
            self.input.send(&[Key::new(vk, true, SUPPRESS_TAG), Key::new(vk, false, SUPPRESS_TAG)]);
        }
        let key = sided(vk);
        // Programs saw it pressed before we started to replace it: they must see it released.
        if swallow && outer && !press.down && self.input.down(vk) && !self.state.borrow().injected.contains(&key) {
            swallow = false;
        }
        if !swallow {
            let mut s = self.state.borrow_mut();
            // A key we send again for the shortcuts may be one that a remap of ours pressed, not the user.
            let injected = press.down && (ours || !outer && !s.physical.contains(&vk));
            set(&mut s.injected, key, injected);
        }
        if outer && !press.down && self.state.borrow().physical.is_empty() {
            self.release_injected();
        }
        swallow
    }

    /// A click or the wheel: keys waiting to be tapped alone are being used as themselves.
    pub fn click(&self) {
        self.use_pending(0);
    }
    pub fn has_pending(&self) -> bool {
        !self.state.borrow().pending.is_empty()
    }

    /// Changes the configuration, leaving nothing pressed that the user is not pressing.
    pub fn set_config(&self, config: Config) {
        self.release_injected();
        let mut s = self.state.borrow_mut();
        *s = State { config, physical: std::mem::take(&mut s.physical), ..Default::default() };
    }
    /// For when the next key releases will not reach us.
    pub fn release(&self) {
        self.release_injected();
        self.state.borrow_mut().physical.clear();
    }
    fn release_injected(&self) {
        let mut keys = dummy(SHORTCUT_TAG).to_vec();
        {
            let mut s = self.state.borrow_mut();
            (s.pending, s.combined, s.failed, s.app, s.alt_gr) = Default::default();
            let State { config, .. } = &mut *s;
            config.global.iter_mut().chain(config.apps.values_mut().flatten()).for_each(|r| {
                if r.invoked {
                    r.reset();
                }
            });
            keys.extend(std::mem::take(&mut s.injected).into_iter().filter(|&k| self.input.down(k)).map(|k| Key::new(k, true, SHORTCUT_TAG)));
        }
        if keys.len() > 2 {
            self.input.send(&keys);
        }
    }

    // ---- single keys -------------------------------------------------------

    fn use_pending(&self, except: u32) {
        let pending = self.state.borrow().pending.clone();
        for key in pending.into_iter().filter(|&k| k != except) {
            self.start_combination(key);
        }
    }
    fn start_combination(&self, code: u32) -> bool {
        let sent = self.input.send(&[Key::new(code, false, SINGLE_TAG)]);
        if sent {
            let mut s = self.state.borrow_mut();
            set(&mut s.pending, code, false);
            set(&mut s.combined, code, true);
        }
        sent
    }

    /// Keys with another meaning when tapped alone. Nothing is sent until we know which one it is.
    pub fn alone(&self, p: Press) -> bool {
        if p.tag & 1 != 0 || self.state.borrow().config.alone.is_empty() {
            return false;
        }
        let with_other = self.state.borrow().pending.iter().chain(&self.state.borrow().combined).any(|&k| k != p.code);
        if p.down {
            self.use_pending(p.code);
        }
        let Some(target) = self.state.borrow().config.alone.get(&p.code).cloned() else { return false };
        let combined = self.state.borrow().combined.contains(&p.code);
        if p.down {
            if !combined && with_other {
                return self.start_combination(p.code);
            }
            if !combined {
                set(&mut self.state.borrow_mut().pending, p.code, true);
            }
            return true;
        }
        let keys = if combined {
            vec![Key::new(p.code, true, SINGLE_TAG)]
        } else if !self.state.borrow().pending.contains(&p.code) {
            return false;
        } else if matches!(target, Target::Key(DISABLED)) {
            vec![]
        } else {
            [target.keys(false), target.keys(true)].concat()
        };
        if !keys.is_empty() {
            self.input.send(&keys);
        }
        let mut s = self.state.borrow_mut();
        set(&mut s.pending, p.code, false);
        set(&mut s.combined, p.code, false);
        true
    }

    pub fn single(&self, p: &mut Press) -> bool {
        if p.tag & 1 != 0 || self.state.borrow().config.keys.is_empty() {
            return false;
        }
        let target = {
            let mut s = self.state.borrow_mut();
            // A digit of the numeric pad that acts as Shift turns into an arrow while held: it is still the same key.
            if let Some(digit) = numpad_digit(p.code) && s.numpad.contains(&digit) && let Some(to) = s.config.keys.get(&digit)
                && to.codes().iter().any(|&k| modifier(k).is_some_and(|(i, _)| i == 3))
            {
                p.code = digit;
            }
            if (0x60..=0x69).contains(&p.code) || p.code == 0x6E {
                set(&mut s.numpad, p.code, p.down);
            }
            let Some(target) = s.config.keys.get(&p.code).cloned() else { return false };
            if matches!(target, Target::Key(DISABLED)) {
                return true;
            }
            if !p.down && s.failed.contains(&p.code) {
                set(&mut s.failed, p.code, false);
                return false;
            }
            target
        };
        let action = target.codes().last().copied().unwrap_or(0);
        // Otherwise input methods see Caps Lock with a modifier, and programs see the key as if Alt were held.
        if p.down && is_plain_modifier(p.code) && modifier(action).is_none() {
            self.input.send(&[Key::new(p.code, true, SUPPRESS_TAG)]);
        }
        let sent = self.input.send(&target.keys(!p.down));
        if p.down {
            set(&mut self.state.borrow_mut().failed, p.code, !sent);
            if sent && p.code == CAPS {
                target.codes().into_iter().filter(|&k| is_plain_modifier(k)).for_each(|k| {
                    self.input.send(&[Key::new(k, true, SUPPRESS_TAG)]);
                });
            }
        }
        sent
    }

    pub fn text(&self, p: Press) -> bool {
        if p.tag & 1 != 0 || !p.down {
            return false;
        }
        let Some(text) = self.state.borrow().config.texts.get(&p.code).cloned() else { return false };
        // They would turn the text into shortcuts. They are not pressed again: the user may have let go meanwhile.
        let held = [0xA2, 0xA3, 0xA0, 0xA1, 0xA4, 0xA5, 0x5B, 0x5C].into_iter().filter(|&k| self.input.down(k)).map(|k| Key::new(k, true, SHORTCUT_TAG));
        let keys: Vec<_> = dummy(SHORTCUT_TAG).into_iter().chain(held).collect();
        if keys.len() > 2 && !self.input.send(&keys) {
            return false;
        }
        self.send_text(&text);
        true
    }

    /// One character at a time: programs lose some otherwise. New lines are Shift+Enter, so chats do not send the message.
    fn send_text(&self, text: &str) {
        for unit in text.replace("\r\n", "\n").encode_utf16() {
            if unit == '\n' as u16 || unit == '\r' as u16 {
                let key = |vk, up| Key::new(vk, up, SHORTCUT_TAG);
                self.input.send(&[key(0x10, false), key(0x0D, false), key(0x0D, true), key(0x10, true)]);
            } else {
                self.input.send(&[Key::unicode(unit, false), Key::unicode(unit, true)]);
            }
        }
    }

    // ---- shortcuts ---------------------------------------------------------

    pub fn global(&self, p: Press) -> bool {
        p.tag != SHORTCUT_TAG && self.shortcut(p, None)
    }

    pub fn app(&self, p: Press) -> bool {
        if p.tag == SHORTCUT_TAG || self.state.borrow().config.apps.is_empty() {
            return false;
        }
        let held = self.state.borrow().app.clone();
        let app = held.or_else(|| {
            let name = self.input.foreground().to_lowercase();
            let stem = name.rsplit_once('.').map_or(&*name, |(stem, _)| stem);
            let state = self.state.borrow();
            [&name, stem].into_iter().find(|n| state.config.apps.contains_key(*n)).map(str::to_string)
        });
        app.is_some_and(|app| self.shortcut(p, Some(&app)))
    }

    fn shortcut(&self, p: Press, app: Option<&str>) -> bool {
        let mut suppress = vec![];
        let step = self.shortcut_step(p, app, &mut suppress);
        if let Some(app) = app {
            let mut s = self.state.borrow_mut();
            s.app = s.config.table(Some(app)).iter().any(|r| r.invoked).then(|| app.to_string());
        }
        for key in suppress {
            self.input.send(&[Key::new(key, true, SUPPRESS_TAG)]);
        }
        match step {
            Step::Pass => false,
            Step::Swallow => true,
            Step::Send(keys) => keys.is_empty() || self.input.send(&keys),
            Step::Text(keys, text) => {
                let sent = keys.is_empty() || self.input.send(&keys);
                if sent {
                    self.send_text(&text);
                } else {
                    let mut s = self.state.borrow_mut();
                    s.app = None;
                    s.config.table(app).iter_mut().for_each(Remap::reset);
                }
                sent
            }
            Step::Launch(what) => {
                if !self.repeated.get() {
                    self.input.send(&dummy(SHORTCUT_TAG));
                    self.input.launch(&what);
                }
                true
            }
        }
    }

    /// `suppress` gets the modifiers that must look released to programs that read the keyboard below the hooks.
    fn shortcut_step(&self, p: Press, app: Option<&str>, suppress: &mut Vec<u32>) -> Step {
        let down = |code: u32| self.input.down(code & !NUMPAD);
        let mut guard = self.state.borrow_mut();
        let State { config, alt_gr, .. } = &mut *guard;
        let table = config.table(app);
        if table.is_empty() {
            return Step::Pass;
        }
        // AltGr is right Alt plus a left Ctrl that Windows adds.
        if p.code == 0xA5 {
            *alt_gr = p.down && (down(0xA2) || *alt_gr);
        }
        let is_modifier = modifier(p.code).is_some_and(|(_, side)| side != Side::Both);
        if is_modifier {
            table.iter_mut().for_each(|r| r.chord = false);
        }
        let mut in_chord = table.iter().any(|r| r.chord);
        let any_invoked = table.iter().any(|r| r.invoked);
        // Modifiers and Caps Lock together confuse input methods.
        let mut hide_from_caps = |modifier: u32, other: u32| {
            if other == CAPS && is_plain_modifier(modifier) {
                suppress.push(modifier);
            }
        };

        for i in 0..table.len() {
            let r = &mut table[i];
            if !r.invoked {
                if any_invoked || !r.from.modifiers_down(down) {
                    continue;
                }
                let mut chord_done = false;
                if !is_modifier && p.down {
                    if r.exact && !r.from.nothing_else_down(down) {
                        continue;
                    }
                    if r.from.second != 0 {
                        if !in_chord && p.code == r.from.action && !r.chord {
                            table.iter_mut().filter(|r| r.from.action != p.code).for_each(|r| r.chord = false);
                            table[i].chord = true;
                            continue;
                        }
                        if r.chord {
                            chord_done = p.code == r.from.second;
                            r.chord = p.code == r.from.action;
                        }
                        if in_chord && !chord_done {
                            continue;
                        }
                    }
                }
                if !(chord_done || !in_chord && r.from.second == 0 && p.down && p.code == r.from.action) {
                    continue;
                }
                table.iter_mut().for_each(|r| r.chord = false);
                in_chord = false;
                let r = &mut table[i];
                if matches!(r.to, Target::Shortcut(_) | Target::Launch(_) | Target::Key(DISABLED)) && !r.from.nothing_else_down(down) {
                    continue;
                }
                if let Target::Launch(what) = &r.to {
                    return Step::Launch(what.clone());
                }
                r.held = MODS.map(|[_, left, right]| if down(right) { Side::Right } else if down(left) { Side::Left } else { Side::None });
                r.invoked = true;
                let mut out = vec![];
                if r.from.only_win() {
                    r.to.codes().into_iter().for_each(|k| hide_from_caps(k, p.code));
                }
                let empty = Shortcut::default();
                match &r.to {
                    Target::Shortcut(to) => {
                        // Keep the modifiers that both have pressed.
                        if r.from.common_modifiers(to) + 1 != r.from.size() {
                            out.extend(dummy(SHORTCUT_TAG));
                            r.from.push_modifiers(&mut out, &r.held, true, SHORTCUT_TAG, to, 0);
                        }
                        to.push_modifiers(&mut out, &r.held, false, SHORTCUT_TAG, &r.from, 0);
                        out.push(Key::new(to.action, false, SHORTCUT_TAG));
                        return Step::Send(out);
                    }
                    to => {
                        out.extend(dummy(SHORTCUT_TAG));
                        r.from.push_modifiers(&mut out, &r.held, true, SHORTCUT_TAG, &empty, 0);
                        match to {
                            Target::Text(text) => return Step::Text(out, text.clone()),
                            Target::Key(DISABLED) => r.action_down = true,
                            Target::Key(to) => out.push(Key::new(real(*to), false, SHORTCUT_TAG)),
                            _ => {}
                        }
                        return Step::Send(out);
                    }
                }
            }

            // It is already held. First: Windows releases the Ctrl of AltGr on its own; ignore it.
            if *alt_gr && p.code == 0xA2 && !p.down {
                return Step::Pass;
            }
            let (from, held, empty) = (r.from, r.held, Shortcut::default());
            let ours = from.has_modifier(p.code);
            let mut out = vec![];
            let push = |out: &mut Vec<Key>, code, up| out.push(Key::new(code, up, SHORTCUT_TAG));

            // Case 1: one of its modifiers is released. Go back to the ones that are still held.
            if ours && !p.down {
                let except = match &r.to {
                    Target::Shortcut(to) => {
                        if down(to.action) {
                            push(&mut out, to.action, true);
                        }
                        to.push_modifiers(&mut out, &held, true, SHORTCUT_TAG, &from, p.code);
                        *to
                    }
                    Target::Key(to) if *to != DISABLED && down(real(*to)) => {
                        push(&mut out, real(*to), true);
                        empty
                    }
                    _ => empty,
                };
                if !matches!(r.to, Target::Text(_)) {
                    if !std::mem::take(alt_gr) {
                        from.push_modifiers(&mut out, &held, false, SHORTCUT_TAG, &except, p.code);
                    }
                    out.extend(dummy(SHORTCUT_TAG));
                }
                r.reset();
                return Step::Send(out);
            }
            if let Target::Shortcut(to) = &r.to && !to.modifiers_down(down) {
                continue;
            }

            if p.code == from.last() {
                match (&r.to, p.down) {
                    // Case 2: held, so it repeats.
                    (Target::Text(text), true) => return Step::Text(vec![], text.clone()),
                    (Target::Key(DISABLED), _) => {
                        r.action_down = p.down;
                        return Step::Swallow;
                    }
                    (Target::Shortcut(Shortcut { action: to, .. }) | Target::Key(to), true) => {
                        push(&mut out, real(*to), false);
                        return Step::Send(out);
                    }
                    // Case 3: released. The new modifiers stay until something else happens, as when holding Alt after Tab.
                    (Target::Shortcut(to), false) => {
                        push(&mut out, to.action, true);
                        if from.second != 0 {
                            to.push_modifiers(&mut out, &held, true, SHORTCUT_TAG, &from, 0);
                            from.push_modifiers(&mut out, &held, false, SHORTCUT_TAG, to, 0);
                            r.reset();
                        }
                        return Step::Send(out);
                    }
                    (Target::Key(to), false) => {
                        let to = real(*to);
                        push(&mut out, to, true);
                        // With other keys involved, go back to what the user holds.
                        if !Shortcut::new(&[to]).nothing_else_down(down) {
                            if !*alt_gr {
                                from.push_modifiers(&mut out, &held, false, SHORTCUT_TAG, &empty, 0);
                                r.reset();
                            }
                            out.extend(dummy(SHORTCUT_TAG));
                        }
                        return Step::Send(out);
                    }
                    _ => {}
                }
            }
            if !p.down {
                continue;
            }

            let to = r.to.clone();
            match &to {
                Target::Shortcut(to) if to.only_win() => hide_from_caps(p.code, to.action),
                Target::Key(to) => hide_from_caps(p.code, real(*to)),
                _ => {}
            }
            // Case 4: the same modifier on the other side.
            if ours {
                return Step::Swallow;
            }
            // Case 5: another key. Go back to what the user holds and let the key be looked at again.
            let Target::Shortcut(to) = &to else {
                let disabled = matches!(to, Target::Key(DISABLED));
                if let Target::Key(to) = &to && !disabled && down(real(*to)) {
                    // The new key is held too, so they work together: Alt+D -> Win allows Alt+D+A -> Win+A.
                    return Step::Pass;
                }
                if !*alt_gr {
                    from.push_modifiers(&mut out, &held, false, SHORTCUT_TAG, &empty, 0);
                }
                if disabled && r.action_down {
                    push(&mut out, from.last(), false);
                }
                out.push(Key::new(p.code, false, 0));
                if !*alt_gr {
                    r.reset();
                }
                return Step::Send(out);
            };
            if !*alt_gr {
                r.reset();
            }
            let action_down = down(to.action);
            let next = Shortcut { action: p.code, ..from };
            let next = table.iter_mut().find(|r| r.from == next && r.from.second == 0);
            // Straight to the new one, without going through the original keys.
            let new = match next.as_ref().map(|n| &n.to) {
                Some(Target::Shortcut(s)) => Some(*s),
                Some(Target::Key(k)) if *k != DISABLED => Some(Shortcut { action: real(*k), ..empty }),
                _ => None,
            };
            if let (Some(next), Some(new)) = (next, new) {
                if !*alt_gr {
                    to.push_modifiers(&mut out, &held, true, SHORTCUT_TAG, &new, 0);
                }
                if action_down {
                    push(&mut out, to.action, true);
                }
                if !*alt_gr {
                    new.push_modifiers(&mut out, &held, false, SHORTCUT_TAG, to, 0);
                }
                push(&mut out, new.action, false);
                (next.invoked, next.held) = (true, held);
                return Step::Send(out);
            }
            if action_down {
                push(&mut out, to.action, true);
            }
            if !*alt_gr {
                to.push_modifiers(&mut out, &held, true, SHORTCUT_TAG, &from, 0);
                from.push_modifiers(&mut out, &held, false, SHORTCUT_TAG, to, 0);
            }
            if action_down {
                // Marked as ours, or it would invoke the same shortcut again.
                push(&mut out, from.last(), false);
            }
            out.push(Key::new(p.code, false, 0));
            return Step::Send(out);
        }
        Step::Pass
    }
}

