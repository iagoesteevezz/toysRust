//! What the machines say to each other and what that does here (`Receiver.cs`, `Event.cs`,
//! `InputHook.cs`, `InputSimulation.cs`, `Clipboard.cs`, `DragDrop.cs`). Everything runs on one thread
//! and reaches Windows through `Desk`, so two of these can talk inside a test.
use super::{
    clip,
    machines::{self, Area, MAX_MACHINE, Pool, Screens, Switching, same},
    net::{self, Incoming, Net, NetEvent, Offer, Peer, Post, Status},
    options::Options,
    wire::{self, ALL, NONE, Packet, kind},
};
use crate::settings::Hotkey;
use std::{collections::HashMap, net::IpAddr, path::PathBuf};

/// Start of a key protected by PowerToys' service mode.
pub const ENCRYPTED: &str = "mwb-dpapi:";
pub const WM_MOUSEMOVE: u32 = 0x200;
const WM_LBUTTONDOWN: u32 = 0x201;
const WM_LBUTTONUP: u32 = 0x202;
const WM_RBUTTONUP: u32 = 0x205;
/// Offsets that tell a relative movement, or a position in pixels, from a place in 0..65535.
const RELATIVE: i32 = 100_000;
const BY_PIXEL: i32 = 300_000;
const CLIPBOARD_BEAT: u64 = 30_000;
pub const LLKHF_EXTENDED: u32 = 1;
pub const LLKHF_UP: u32 = 0x80;

/// One mouse input to inject, as `SendInput` takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouseInput {
    pub flags: u32,
    pub x: i32,
    pub y: i32,
    pub data: i32,
}

pub enum Content {
    Text(clip::Text),
    /// A picture file, PNG when it comes from us.
    Image(Vec<u8>),
    File(PathBuf),
}

/// Everything that touches this PC.
pub trait Desk {
    fn now(&self) -> u64;
    fn screens(&self) -> Screens;
    fn cursor(&self) -> (i32, i32);
    fn set_cursor(&mut self, at: (i32, i32));
    fn mouse(&mut self, input: MouseInput);
    fn key(&mut self, vk: u16, up: bool, extended: bool);
    /// Releases the modifiers that are down.
    fn release_modifiers(&mut self);
    fn hide_cursor(&mut self, hidden: bool);
    fn lock(&mut self);
    /// A full screen program in front, other than the excluded ones.
    fn fullscreen(&self, excluded: &[String]) -> bool;
    fn notify(&mut self, text: &str);
    fn set_clipboard(&mut self, content: Content);
    /// A dropped file arrived, or a captured screen.
    fn open(&mut self, path: PathBuf, post: Post);
    /// Looks for a file being dragged under the pointer; it answers with `Engine::drag_found`.
    fn probe_drag(&mut self);
}

pub struct Setup {
    pub name: String,
    pub bind: Vec<IpAddr>,
    pub inbox: PathBuf,
    pub drops: PathBuf,
}

/// What must be written to the settings file.
#[derive(Debug)]
pub struct Persist {
    pub key: String,
    pub machine_id: u32,
    pub matrix: [String; MAX_MACHINE],
    pub pool: String,
    pub one_row: bool,
    pub wrap: bool,
    pub easy_mouse: i32,
}

#[derive(Default)]
struct Modifiers {
    win: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

impl Modifiers {
    fn update(&mut self, vk: u32, down: bool) {
        match vk {
            0x5B | 0x5C => self.win = down,
            0xA2 | 0xA3 => self.ctrl = down,
            0xA4 | 0xA5 => self.alt = down,
            0xA0 | 0xA1 => self.shift = down,
            _ => {}
        }
    }
    fn matches(&self, vk: u32, k: Hotkey) -> bool {
        k.key != 0 && vk == u32::from(k.key) && (!k.win || self.win) && (!k.ctrl || self.ctrl) && (!k.alt || self.alt) && (!k.shift || self.shift)
    }
}

pub struct Engine<D: Desk> {
    pub desk: D,
    pub opts: Options,
    setup: Setup,
    net: Option<Net>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    pool: Pool,
    pub me: u32,
    /// The machine being controlled: us, another, or `ALL`.
    pub des: u32,
    new_des: u32,
    des_name: String,
    /// Where the pointer appears after switching, and for how many events.
    place: (i32, i32),
    place_count: u8,
    /// A switch that still has to move the pointer, once the hook has returned.
    pending: bool,
    /// The pointer of the other machine, as this one computes it.
    virtual_at: (i32, i32),
    parked: (i32, i32),
    last_jump: u64,
    last_next_machine: u64,
    hook: Modifiers,
    received: Modifiers,
    easy_key: bool,
    last_lock_key: u64,
    next_id: i32,
    seen: [i32; 50],
    seen_at: usize,
    /// Clipboard data arriving in pieces, by connection.
    pieces: HashMap<u32, (bool, Vec<u8>)>,
    /// Who announced big data, and when.
    beat: u64,
    beat_from: String,
    last_clipboard: u64,
    switched_since_copy: bool,
    last_copy: Vec<u8>,
    hidden: bool,
    mouse_down: bool,
    drag_machine: u32,
    drop_machine: u32,
    dragging: bool,
    dropping: bool,
    local_events: u64,
    events_at_beat: u64,
    events_at_awake: u64,
    ticks: u64,
    save: bool,
    pub status: Vec<(String, Status)>,
}

impl<D: Desk> Engine<D> {
    pub fn new(mut opts: Options, setup: Setup, desk: D, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let mut save = false;
        if opts.key.is_empty() {
            opts.key = wire::random_key();
            save = true;
        }
        if opts.machine_id == NONE || opts.machine_id == ALL {
            opts.machine_id = new_id();
            save = true;
        }
        let mut pool = Pool::parse(&opts.pool);
        // The machines of the matrix are known ones: otherwise the first to connect would redo the layout.
        for name in std::iter::once(&setup.name).chain(&opts.matrix).filter(|n| !n.is_empty()) {
            pool.learn(name, &opts.matrix);
        }
        pool.set_id(&setup.name, opts.machine_id, desk.now());
        // Ids from another run mean nothing for machines that are not there.
        for m in &mut pool.0 {
            if !machines::in_matrix(&opts.matrix, &m.name) && !same(&m.name, &setup.name) {
                m.id = NONE;
            }
        }
        if !machines::in_matrix(&opts.matrix, &setup.name)
            && let Some(free) = opts.matrix.iter_mut().find(|m| m.is_empty())
        {
            free.clone_from(&setup.name);
            save = true;
        }
        let me = opts.machine_id;
        let mut e = Self {
            desk, opts, setup, net: None, wake: std::sync::Arc::new(wake), pool, me, des: me, new_des: me, des_name: String::new(),
            place: (0, 0), place_count: 0, pending: false, virtual_at: (0, 0), parked: (0, 0), last_jump: 0, last_next_machine: 0,
            hook: Default::default(), received: Default::default(), easy_key: false, last_lock_key: 0, next_id: 0, seen: [0; 50], seen_at: 0,
            pieces: Default::default(), beat: 0, beat_from: String::new(), last_clipboard: 0, switched_since_copy: false, last_copy: vec![],
            hidden: false, mouse_down: false, drag_machine: NONE, drop_machine: NONE, dragging: false, dropping: false,
            local_events: 0, events_at_beat: 0, events_at_awake: 0, ticks: 0, save, status: vec![],
        };
        e.des_name.clone_from(&e.setup.name);
        // Random, so a restart is not taken for a repeat of what was sent before.
        let mut id = [0; 4];
        wire::random(&mut id);
        e.next_id = i32::from_le_bytes(id) & 0x3FFF_FFFF;
        e.parked = e.desk.cursor();
        e.start();
        e
    }

    /// (Re)opens the ports and connects to the machines of the matrix.
    pub fn start(&mut self) {
        self.net = None;
        self.status.clear();
        self.pieces.clear();
        self.go_local(false);
        // PowerToys in service mode encrypts the key for the SYSTEM account only.
        if self.opts.key.starts_with(ENCRYPTED) || !wire::key_is_valid(&self.opts.key) {
            return;
        }
        let cfg = net::Config {
            key: self.opts.key.clone(),
            name: self.setup.name.clone(),
            id: self.me,
            port: self.opts.port,
            bind: self.setup.bind.clone(),
            inbox: self.setup.inbox.clone(),
            drops: self.setup.drops.clone(),
            name2ip: self.opts.name2ip.clone(),
            same_subnet: self.opts.same_subnet,
        };
        let wake = self.wake.clone();
        match Net::start(cfg, move || wake()) {
            Ok(n) => {
                self.net = Some(n);
                self.connect_missing();
            }
            Err(e) => {
                crate::app::log_err("Mouse Without Borders: listen", Err::<(), _>(&e));
                self.desk.notify(&e.to_string());
            }
        }
    }

    pub fn listening(&self) -> bool {
        self.net.is_some()
    }

    /// Closes the ports and takes the pointer back.
    pub fn stop(&mut self) {
        self.net = None;
        self.status.clear();
        self.go_local(false);
    }

    pub fn connect_missing(&mut self) {
        let Some(net) = &self.net else { return };
        for name in self.opts.matrix.iter().filter(|m| !m.is_empty() && !same(m, &self.setup.name)) {
            net.connect(name);
        }
    }

    pub fn peers(&self) -> Vec<Peer> {
        self.net.as_ref().map_or_else(Vec::new, Net::peers)
    }
    pub fn connected(&self) -> bool {
        !self.peers().is_empty()
    }
    fn is_connected(&self, id: u32) -> bool {
        id == self.me || self.peers().iter().any(|p| p.id == id)
    }

    pub fn take_persist(&mut self) -> Option<Persist> {
        std::mem::take(&mut self.save).then(|| Persist {
            key: self.opts.key.clone(),
            machine_id: self.me,
            matrix: self.opts.matrix.clone(),
            pool: self.pool.serialize(),
            one_row: self.opts.one_row,
            wrap: self.opts.wrap,
            easy_mouse: self.opts.easy_mouse,
        })
    }

    /// The settings file changed.
    pub fn configure(&mut self, mut new: Options) {
        // What we generate and have not saved yet stays.
        if new.key.is_empty() {
            new.key.clone_from(&self.opts.key);
        }
        if new.machine_id == NONE {
            new.machine_id = self.me;
        }
        let old = std::mem::replace(&mut self.opts, new);
        let o = &self.opts;
        let reopen = o.key != old.key || o.port != old.port || o.name2ip != old.name2ip || o.same_subnet != old.same_subnet || o.machine_id != self.me;
        let layout = o.matrix != old.matrix || o.one_row != old.one_row || o.wrap != old.wrap;
        if o.key != old.key {
            // A new pairing starts from the machines in the matrix.
            self.pool.0.retain(|m| same(&m.name, &self.setup.name));
            self.save = true;
        }
        for name in self.opts.matrix.iter().filter(|m| !m.is_empty()) {
            self.pool.learn(name, &self.opts.matrix);
        }
        if reopen {
            self.me = self.opts.machine_id;
            self.pool.set_id(&self.setup.name, self.me, self.desk.now());
            self.start();
        } else if layout {
            self.send_matrix();
            self.connect_missing();
        }
    }

    // ---- sending -----------------------------------------------------------

    /// `SkSend`: to one machine, or to all those of the matrix.
    fn send(&mut self, mut p: Packet) -> usize {
        self.next_id = self.next_id.wrapping_add(1);
        p.set_id(self.next_id);
        if p.src() == NONE {
            p.set_src(self.me);
        }
        let (des, me) = (p.des(), self.me);
        let matrix = &self.opts.matrix;
        self.net.as_ref().map_or(0, |n| n.send(&p, |t| t.id == des || (des == ALL && t.id != me && machines::in_matrix(matrix, &t.name))))
    }

    fn package(&self, kind: u8, des: u32) -> Packet {
        let mut p = Packet::new(kind);
        p.set_des(des);
        p.set_name(&self.setup.name);
        p
    }

    fn send_kind(&mut self, kind: u8, des: u32) {
        let p = self.package(kind, des);
        self.send(p);
    }

    pub fn send_matrix(&mut self) {
        for i in 0..MAX_MACHINE {
            let flags = if self.opts.wrap { kind::MATRIX_SWAP } else { 0 } | if self.opts.one_row { 0 } else { kind::MATRIX_TWO_ROW };
            let mut p = self.package(kind::MATRIX | flags, ALL);
            p.set_name(&self.opts.matrix[i]);
            p.set_src(i as u32 + 1);
            self.send(p);
        }
    }

    // ---- switching ---------------------------------------------------------

    fn switching_by_mouse(&self) -> bool {
        self.opts.easy_mouse == 1 || self.easy_key
    }

    fn check(&self, (x, y): (i32, i32), des: u32) -> Option<(u32, (i32, i32))> {
        // In one row, only the machines that answer take part, so the others are skipped.
        let live = if self.opts.one_row {
            self.opts.matrix.clone().map(|m| if self.is_connected(self.pool.id_of(&m)) { m } else { String::new() })
        } else {
            self.opts.matrix.clone()
        };
        let o = &self.opts;
        Switching { screens: &self.desk.screens(), matrix: &live, pool: &self.pool, one_row: o.one_row, circle: o.wrap, relative: o.relative, block_corners: o.block_corners, me: self.me }
            .check(x, y, des)
    }

    fn set_des(&mut self, des: u32) {
        self.des = des;
        self.des_name = self.pool.name_of(des).unwrap_or("").to_string();
    }

    /// `PrepareToSwitchToMachine`.
    fn switch(&mut self, new: u32, at: (i32, i32)) {
        let now = self.desk.now();
        let elapsed = now.saturating_sub(self.last_jump);
        if (elapsed > 0 && elapsed < 100) || self.des == ALL || !self.is_connected(new) {
            return;
        }
        self.last_jump = now;
        self.new_des = new;
        (self.place, self.place_count, self.pending) = (at, 1, true);
        (self.wake)();
        self.switch_drag(new);
        if self.des != new {
            if new != ALL && self.des != self.me {
                self.send_kind(kind::HIDE_MOUSE, self.des);
            }
            self.set_des(new);
            self.switched_since_copy = true;
            if self.des == self.me {
                if now.saturating_sub(self.beat) < CLIPBOARD_BEAT {
                    self.beat = 0;
                    self.remote_clipboard(Post::Clipboard);
                }
            } else {
                self.send_kind(kind::MACHINE_SWITCHED, self.des);
            }
        }
    }

    /// What PowerToys' helper thread does after a switch.
    pub fn after_switch(&mut self) {
        if !std::mem::take(&mut self.pending) {
            return;
        }
        if self.new_des != self.me && self.new_des != ALL {
            self.park(false);
        } else {
            self.show_cursor();
            if self.place_count > 0 {
                self.place_count -= 1;
                let (x, y) = self.place;
                if x > BY_PIXEL - RELATIVE || y > BY_PIXEL - RELATIVE {
                    self.desk.set_cursor((x - BY_PIXEL, y - BY_PIXEL));
                } else {
                    self.inject_move_to((x, y));
                }
            }
        }
        if self.new_des == self.me {
            self.desk.release_modifiers();
        }
    }

    /// `HideMouseCursor`: keeps the pointer in the middle (or at the top) while elsewhere.
    fn park(&mut self, by_message: bool) {
        let p = self.desk.screens().primary;
        let (x, y) = p.center();
        self.parked = (x, if self.opts.hide_mouse { p.top + 4 } else { y });
        if (self.des != self.me && self.des != ALL) || by_message {
            self.desk.set_cursor(self.parked);
            if self.opts.hide_mouse {
                self.hidden = true;
                self.desk.hide_cursor(true);
            }
        } else {
            self.parked = self.desk.cursor();
        }
    }

    fn show_cursor(&mut self) {
        if std::mem::take(&mut self.hidden) {
            self.desk.hide_cursor(false);
        }
    }

    /// Back to controlling only this machine, without asking the others.
    fn go_local(&mut self, center: bool) {
        (self.des, self.new_des, self.place_count, self.pending) = (self.me, self.me, 0, false);
        self.des_name.clone_from(&self.setup.name);
        self.show_cursor();
        if center {
            let at = self.desk.screens().primary.center();
            self.desk.set_cursor(at);
        }
    }

    fn switch_to(&mut self, name: &str) {
        let id = self.pool.id_of(name);
        if id == NONE || !self.is_connected(id) {
            return;
        }
        if self.des != self.me {
            self.send_kind(kind::HIDE_MOUSE, self.des);
        }
        self.new_des = id;
        self.set_des(id);
        let (x, y) = self.desk.screens().primary.center();
        (self.place, self.place_count, self.pending) = ((BY_PIXEL + x, BY_PIXEL + y), 1, true);
        self.park(false);
        (self.wake)();
    }

    fn switch_all(&mut self, all: bool) {
        if all {
            self.new_des = ALL;
            self.set_des(ALL);
            self.show_cursor();
        } else {
            self.go_local(false);
        }
        let at = self.desk.screens().primary.center();
        self.desk.set_cursor(at);
        self.desk.release_modifiers();
    }

    // ---- this machine's mouse and keyboard ---------------------------------

    /// From the low level hook. True keeps the event from this machine.
    pub fn mouse(&mut self, msg: u32, pt: (i32, i32), data: u32) -> bool {
        self.local_events += 1;
        let local = self.new_des == self.me || self.new_des == ALL;
        let (mut dx, mut dy) = (0, 0);
        let screens = self.desk.screens();
        let p = screens.primary;
        if local {
            self.virtual_at = pt;
            self.show_cursor();
        } else if self.place_count > 0 {
            self.place_count -= 1;
            let (x, y) = self.place;
            self.virtual_at = if x > BY_PIXEL - RELATIVE || y > BY_PIXEL - RELATIVE {
                (x - BY_PIXEL, y - BY_PIXEL)
            } else {
                let scale = |v: i32, size: i32, from: i32| (i64::from(v) * i64::from(size) / 65535) as i32 + from;
                (scale(x, p.width(), p.left), scale(y, p.height(), p.top))
            };
            self.park(false);
        } else {
            (dx, dy) = (pt.0 - self.parked.0, pt.1 - self.parked.1);
            let x = (self.virtual_at.0 + dx).clamp(p.left - 1, p.right + 1);
            let y = (self.virtual_at.1 + dy).clamp(p.top - 1, p.bottom + 1);
            self.virtual_at = (x, y);
            dx += if dx < 0 { -RELATIVE } else { RELATIVE };
            dy += if dy < 0 { -RELATIVE } else { RELATIVE };
        }
        if msg == WM_MOUSEMOVE
            && self.switching_by_mouse()
            && self.connected()
            && (self.des == self.me || !self.opts.relative)
            && let Some((new, at)) = self.check(self.virtual_at, self.des)
            && !(self.opts.disable_in_fullscreen && self.des == self.me && self.desk.fullscreen(&self.opts.fullscreen_excluded))
        {
            self.switch(new, at);
        }
        if self.des != self.me && self.place_count == 0 {
            let mut m = self.package(kind::MOUSE, self.des);
            m.set_mouse_flags(msg as i32);
            m.set_wheel(i32::from((data >> 16) as i16));
            if self.opts.relative && dx.abs() >= RELATIVE && dy.abs() >= RELATIVE {
                m.set_x(dx);
                m.set_y(dy);
            } else {
                let (x, y) = p.universal(self.virtual_at);
                m.set_x(x);
                m.set_y(y);
            }
            self.send(m);
            self.parked = self.desk.cursor();
        }
        self.drag_event(msg);
        !local
    }

    /// After the secure desktop, where the hook does not see keys being released.
    pub fn forget_keys(&mut self) {
        (self.hook, self.received) = Default::default();
    }

    /// From the low level hook, with `KBDLLHOOKSTRUCT`'s key and flags. True keeps it from this machine.
    pub fn key(&mut self, vk: u32, flags: u32) -> bool {
        self.local_events += 1;
        let down = flags & LLKHF_UP == 0;
        if !down {
            self.easy_key = false;
        } else {
            self.easy_key = (self.opts.easy_mouse == 2 && matches!(vk, 0xA2 | 0xA3)) || (self.opts.easy_mouse == 3 && matches!(vk, 0xA0 | 0xA1));
        }
        self.hook.update(vk, down);
        if down {
            if vk == 0x2E && self.hook.ctrl && self.hook.alt {
                (self.hook.ctrl, self.hook.alt) = (false, false);
                self.forward_key(vk, flags);
                if self.des != ALL {
                    let me = self.setup.name.clone();
                    self.switch_to(&me);
                }
            } else if self.hotkey(vk, flags) {
                return true;
            }
        }
        self.forward_key(vk, flags);
        !(self.des == NONE || self.des == ALL || self.des == self.me)
    }

    fn forward_key(&mut self, vk: u32, flags: u32) {
        if self.des != self.new_des {
            self.set_des(self.new_des);
        }
        if self.des != self.me {
            let mut p = self.package(kind::KEYBOARD, self.des);
            p.set_date_time(self.desk.now() as i64);
            p.set_vk(vk as i32);
            p.set_key_flags(flags as i32);
            self.send(p);
        }
    }

    /// `ProcessHotKeys`. True if the key goes no further.
    fn hotkey(&mut self, vk: u32, flags: u32) -> bool {
        if self.hook.matches(vk, self.opts.switch_all) {
            self.hook = Default::default();
            self.switch_all(self.des != ALL);
        }
        if self.hook.matches(vk, self.opts.toggle_easy_mouse) {
            if self.opts.easy_mouse <= 1 {
                self.opts.easy_mouse ^= 1;
                self.save = true;
                let state = if self.opts.easy_mouse == 1 { "Enable" } else { "Disable" };
                self.desk.notify(&format!("Easy Mouse: {state}"));
                return true;
            }
        } else if self.hook.matches(vk, self.opts.lock_machines) {
            // Twice in a row locks every machine.
            let now = self.desk.now();
            if now.saturating_sub(self.last_lock_key) < 500 {
                self.switch_all(true);
                let k = self.opts.lock_machines;
                let keys: Vec<u32> = [(k.alt, 0x12), (k.shift, 0x10), (k.win, 0x5B), (k.ctrl, 0x11), (true, u32::from(k.key))].iter().filter(|k| k.0).map(|k| k.1).collect();
                keys.iter().for_each(|&key| self.forward_key(key, flags));
                keys.iter().for_each(|&key| self.forward_key(key, flags | LLKHF_UP));
                self.switch_all(false);
                self.desk.lock();
            } else {
                self.forward_key(vk, flags);
            }
            self.last_lock_key = now;
            return true;
        } else if self.hook.matches(vk, self.opts.reconnect) {
            self.desk.notify("Reconnecting...");
            self.start();
            return true;
        }
        if self.hook.ctrl && self.hook.alt && !self.hook.shift && !self.hook.win && self.opts.switch_key != 0 {
            let n = vk.wrapping_sub(self.opts.switch_key) as usize;
            if n < MAX_MACHINE && !self.opts.matrix[n].is_empty() {
                let name = self.opts.matrix[n].clone();
                if !same(&name, &self.setup.name) {
                    self.desk.release_modifiers();
                }
                self.switch_to(&name);
                return true;
            }
        }
        false
    }

    pub fn toggle_easy_mouse(&mut self) {
        if self.opts.easy_mouse <= 1 {
            self.opts.easy_mouse ^= 1;
            self.save = true;
        }
    }

    // ---- drag and drop -----------------------------------------------------

    fn drag_event(&mut self, msg: u32) {
        if !self.opts.transfer_file {
            return;
        }
        match msg {
            WM_LBUTTONDOWN => {
                (self.mouse_down, self.drag_machine, self.drop_machine) = (true, self.des, NONE);
            }
            WM_LBUTTONUP => {
                self.mouse_down = false;
                if self.dropping {
                    (self.dropping, self.dragging) = (false, false);
                    self.remote_clipboard(Post::Desktop);
                } else {
                    self.dragging = false;
                }
            }
            WM_RBUTTONUP => self.dropping = false,
            _ => {}
        }
    }

    /// `DragDropStep02`, `ChangeDropMachine` and `DragDropStep11`.
    fn switch_drag(&mut self, new: u32) {
        if new == self.drag_machine {
            // Back where the drag started: it is an ordinary drag again.
            if self.dragging || self.dropping {
                if self.des != self.me {
                    self.send_kind(kind::CLIPBOARD_DRAG_DROP_END, self.des);
                }
                (self.dragging, self.dropping, self.mouse_down, self.drag_machine) = (false, false, false, NONE);
                if let Some(n) = &self.net {
                    n.set_offer(Offer::Nothing);
                }
            }
        } else if !self.dragging && !self.dropping {
            if self.mouse_down {
                self.drop_machine = new;
                if self.des == self.me {
                    self.desk.probe_drag();
                } else {
                    let mut p = self.package(kind::EXPLORER_DRAG_DROP, self.des);
                    // The machine where the file will be dropped.
                    p.set_src(new);
                    self.send(p);
                }
            }
        } else if self.dragging {
            if self.drop_machine != self.me && self.des != self.me {
                self.send_kind(kind::CLIPBOARD_DRAG_DROP_END, self.des);
            }
            if new != self.me {
                self.drop_machine = new;
                self.send_kind(kind::CLIPBOARD_DRAG_DROP_OPERATION, new);
            } else {
                self.dropping = true;
            }
        }
    }

    /// The file under the pointer, asked for with `Desk::probe_drag` (`DragDropStep05`).
    pub fn drag_found(&mut self, path: PathBuf) {
        if !self.mouse_down || self.dropping || !self.opts.transfer_file || !path.is_file() {
            return;
        }
        let Some(net) = &self.net else { return };
        net.set_offer(Offer::File(path));
        self.dragging = true;
        self.send_kind(kind::CLIPBOARD_DRAG_DROP, ALL);
        if self.drop_machine != NONE && self.drop_machine != self.me {
            self.send_kind(kind::CLIPBOARD_DRAG_DROP_OPERATION, self.drop_machine);
        }
    }

    // ---- clipboard ---------------------------------------------------------

    /// Something was copied here.
    pub fn clipboard_changed(&mut self, content: Content) {
        let now = self.desk.now();
        let recent = now.saturating_sub(self.last_clipboard) < 1000;
        self.last_clipboard = now;
        if !self.opts.share_clipboard || recent || self.net.is_none() {
            return;
        }
        let data = match content {
            Content::File(path) => {
                if !self.opts.transfer_file {
                    return;
                }
                let shown = path.display().to_string();
                let offer = match std::fs::metadata(&path) {
                    Ok(m) if m.is_dir() => Offer::Refused(format!("{shown} - Folder is not supported, zip it first!")),
                    Ok(m) if m.len() > clip::MAX_FILE => Offer::Refused(format!("{shown} - File too big (greater than 100MB), please drag and drop the file instead!")),
                    Ok(_) => Offer::File(path),
                    Err(_) => return,
                };
                self.offer(offer);
                return self.send_kind(kind::CLIPBOARD, ALL);
            }
            Content::Text(t) => clip::pack(&t).map(|d| (false, d)),
            Content::Image(d) => (!d.is_empty() && d.len() <= clip::MAX_IMAGE).then_some((true, d)),
        };
        let Some((image, data)) = data else { return };
        // The same thing again, without having left this machine, is not news.
        if !std::mem::take(&mut self.switched_since_copy) && data == self.last_copy {
            return;
        }
        self.last_copy.clone_from(&data);
        let shared = std::sync::Arc::new(data);
        self.offer(if image { Offer::Image(shared.clone()) } else { Offer::Text(shared.clone()) });
        if shared.len() > clip::INSTANT {
            return self.send_kind(kind::CLIPBOARD, ALL);
        }
        let kind = if image { kind::CLIPBOARD_IMAGE } else { kind::CLIPBOARD_TEXT };
        for chunk in shared.chunks(clip::CHUNK) {
            let mut p = Packet::new(kind);
            p.set_des(ALL);
            p.0[wire::BIG - clip::CHUNK..][..chunk.len()].copy_from_slice(chunk);
            self.send(p);
        }
        let mut end = Packet::new(kind::CLIPBOARD_DATA_END);
        end.set_des(ALL);
        self.send(end);
    }

    fn offer(&self, offer: Offer) {
        if let Some(n) = &self.net {
            n.set_offer(offer);
        }
    }

    /// `GetRemoteClipboard`: from the machine that said it has something.
    fn remote_clipboard(&mut self, post: Post) {
        let name = self.beat_from.clone();
        if name.is_empty() || self.net.as_ref().is_none_or(|n| n.pull(&name, post)) {
            return;
        }
        // We cannot connect to it: it can to us.
        let id = self.pool.id_of(&name);
        if id != NONE {
            let mut p = self.package(kind::CLIPBOARD_ASK, id);
            p.set_post_action(post as i32);
            self.send(p);
        }
    }

    fn take_clipboard(&mut self, content: Content) {
        if self.opts.share_clipboard {
            self.last_clipboard = self.desk.now();
            self.desk.set_clipboard(content);
        }
    }

    // ---- receiving ---------------------------------------------------------

    /// Handles everything that arrived.
    pub fn pump(&mut self) {
        while let Some(ev) = self.net.as_ref().and_then(Net::try_event) {
            self.net_event(ev);
        }
        self.after_switch();
    }

    fn set_status(&mut self, name: &str, status: Status) {
        match self.status.iter_mut().find(|s| same(&s.0, name)) {
            // A second attempt does not hide a working connection.
            Some(s) if s.1 != Status::Connected || status == Status::Connected => s.1 = status,
            Some(_) => {}
            None => self.status.push((name.into(), status)),
        }
    }

    fn net_event(&mut self, ev: NetEvent) {
        match ev {
            NetEvent::Connected { conn } => self.on_connected(conn),
            NetEvent::Packet { conn, packet } => self.receive(conn, packet),
            NetEvent::Closed { name, id, client } => {
                if !self.peers().iter().any(|p| p.id == id) {
                    self.status.retain(|s| !same(&s.0, &name));
                    if self.des == id {
                        self.go_local(true);
                        self.desk.release_modifiers();
                    }
                    if client {
                        // The other end went away: try again.
                        self.connect_missing();
                    }
                }
            }
            NetEvent::Status(name, status) => {
                self.set_status(&name, status);
                if status == Status::InvalidKey && self.opts.status_messages {
                    self.desk.notify(&format!("{name}: invalid security key"));
                }
            }
            NetEvent::Clipboard(data) => match data {
                Incoming::Text(data) => self.take_clipboard(Content::Text(clip::unpack(&data))),
                Incoming::Image(data) => self.take_clipboard(Content::Image(data)),
                Incoming::File(path, post) => {
                    if !self.opts.transfer_file {
                        let _ = std::fs::remove_file(path);
                    } else if post == Post::Clipboard {
                        self.take_clipboard(Content::File(path));
                    } else {
                        self.desk.open(path, post);
                    }
                }
                Incoming::Failed(why) => self.desk.notify(&why),
            },
        }
    }

    fn on_connected(&mut self, conn: u32) {
        let Some(peer) = self.net.as_ref().and_then(|n| n.peer(conn)) else { return };
        if peer.id == self.me {
            // Two machines with one id: the one that called takes another.
            if peer.client {
                self.me = new_id();
                self.opts.machine_id = self.me;
                self.pool.set_id(&self.setup.name, self.me, self.desk.now());
                self.save = true;
                self.start();
            }
            return;
        }
        self.set_status(&peer.name, Status::Connected);
        let heartbeat = self.package(kind::HEARTBEAT_EX, ALL);
        self.send(heartbeat);
        if self.pool.find(&peer.name).is_some() {
            if same(&peer.name, &self.des_name) {
                (self.des, self.new_des) = (peer.id, peer.id);
            }
            self.pool.set_id(&peer.name, peer.id, self.desk.now());
            self.save = true;
        }
        if !peer.client {
            self.connect_missing();
        }
    }

    /// `AddToMachinePool`.
    fn add_to_pool(&mut self, p: &Packet) {
        let name = p.name();
        if name.is_empty() {
            return;
        }
        if self.pool.find(&name).is_some() {
            if self.pool.id_of(&name) != p.src() {
                self.save = true;
            }
            self.pool.set_id(&name, p.src(), self.desk.now());
            if same(&name, &self.des_name) {
                (self.des, self.new_des) = (p.src(), p.src());
            }
            return;
        }
        if !self.pool.learn(&name, &self.opts.matrix) {
            return;
        }
        self.pool.set_id(&name, p.src(), self.desk.now());
        // A new machine can be controlled at once, both ways.
        let mut matrix: [String; MAX_MACHINE] = Default::default();
        for (to, m) in matrix.iter_mut().zip(&self.pool.0) {
            if m.id != NONE && m.id != ALL {
                to.clone_from(&m.name);
            }
        }
        self.opts.matrix = matrix;
        self.save = true;
        self.send_matrix();
        self.connect_missing();
    }

    fn repeated(&mut self, id: i32) -> bool {
        if self.seen.contains(&id) {
            return true;
        }
        self.seen_at = (self.seen_at + 1) % self.seen.len();
        self.seen[self.seen_at] = id;
        false
    }

    fn receive(&mut self, conn: u32, p: Packet) {
        let to_me = p.des() == self.me || p.des() == ALL;
        // Clipboard data comes once through each connection, each in its own pieces.
        match p.kind() {
            kind::CLIPBOARD_TEXT | kind::CLIPBOARD_IMAGE => {
                self.beat = 0;
                let (_, data) = self.pieces.entry(conn).or_insert((p.kind() == kind::CLIPBOARD_IMAGE, vec![]));
                if data.len() <= 2 * clip::INSTANT {
                    data.extend(&p.0[wire::BIG - clip::CHUNK..]);
                }
                return;
            }
            kind::CLIPBOARD_DATA_END => {
                if let Some((image, data)) = self.pieces.remove(&conn) {
                    self.take_clipboard(if image { Content::Image(data) } else { Content::Text(clip::unpack(&data)) });
                }
                return;
            }
            _ => {}
        }
        if self.repeated(p.id()) {
            return;
        }
        match p.kind() {
            kind::KEYBOARD if to_me => self.receive_key(p.vk() as u32, p.key_flags() as u32),
            kind::MOUSE => {
                if to_me {
                    self.receive_mouse(&p);
                }
                self.drag_event(p.mouse_flags() as u32);
            }
            kind::NEXT_MACHINE if self.switching_by_mouse() => self.switch(p.wheel() as u32, (p.x(), p.y())),
            kind::EXPLORER_DRAG_DROP if to_me && (self.mouse_down || self.dropping) => {
                self.drop_machine = p.src();
                self.desk.probe_drag();
            }
            kind::CLIPBOARD_DRAG_DROP => self.note_clipboard_owner(p.src()),
            kind::CLIPBOARD_DRAG_DROP_OPERATION if p.des() == self.me => {
                (self.dropping, self.drop_machine) = (true, self.me);
            }
            kind::CLIPBOARD_DRAG_DROP_END => self.dropping = false,
            kind::HEARTBEAT | kind::HEARTBEAT_EX => {
                self.send_kind(kind::HEARTBEAT_EX_L2, ALL);
                self.add_to_pool(&p);
            }
            kind::HEARTBEAT_EX_L2 => self.send_kind(kind::HEARTBEAT_EX_L3, ALL),
            kind::AWAKE => {
                self.add_to_pool(&p);
                // Someone is at the other machine: keep this one's screen on too.
                if self.local_events == self.events_at_awake {
                    for d in [1, -1] {
                        self.desk.mouse(MouseInput { flags: 1, x: d, y: d, data: 0 });
                    }
                }
                self.events_at_awake = self.local_events;
            }
            kind::HELLO => {
                self.send_kind(kind::HEARTBEAT, ALL);
                self.add_to_pool(&p);
            }
            kind::BYE_BYE => {
                if p.src() == self.des {
                    self.go_local(true);
                }
                if let Some(n) = &self.net {
                    n.peers().iter().filter(|t| t.id == p.src()).for_each(|t| n.drop_conn(t.conn));
                }
            }
            kind::CLIPBOARD => {
                self.beat = self.desk.now();
                self.note_clipboard_owner(p.src());
            }
            kind::MACHINE_SWITCHED if p.des() == self.me && self.desk.now().saturating_sub(self.beat) < CLIPBOARD_BEAT => {
                self.beat = 0;
                self.remote_clipboard(Post::Clipboard);
            }
            kind::CLIPBOARD_CAPTURE if to_me => {
                self.note_clipboard_owner(p.src());
                self.remote_clipboard(Post::Mspaint);
            }
            kind::CLIPBOARD_ASK if p.des() == self.me => {
                let post = if p.post_action() == 1 { Post::Desktop } else { Post::Clipboard };
                if let Some(n) = &self.net {
                    n.push(&p.name(), post);
                }
            }
            kind::HIDE_MOUSE => {
                self.switched_since_copy = true;
                self.park(true);
                self.desk.release_modifiers();
                self.received = Default::default();
            }
            k if k & kind::MATRIX == kind::MATRIX && k < kind::ERROR => self.receive_matrix(&p),
            _ => {}
        }
    }

    fn note_clipboard_owner(&mut self, id: u32) {
        if let Some(name) = self.pool.name_of(id) {
            self.beat_from = name.to_string();
        }
    }

    fn receive_matrix(&mut self, p: &Packet) {
        let i = p.src() as usize;
        if !(1..=MAX_MACHINE).contains(&i) {
            return;
        }
        self.opts.matrix[i - 1] = p.name();
        if !self.opts.matrix[i - 1].is_empty() {
            self.pool.learn(&self.opts.matrix[i - 1], &self.opts.matrix);
        }
        if i == MAX_MACHINE {
            self.opts.wrap = p.kind() & kind::MATRIX_SWAP != 0;
            self.opts.one_row = p.kind() & kind::MATRIX_TWO_ROW == 0;
            self.save = true;
            self.connect_missing();
        }
    }

    fn receive_key(&mut self, vk: u32, flags: u32) {
        let down = flags & LLKHF_UP == 0;
        self.received.update(vk, down);
        if down {
            let m = &self.received;
            // A lock shortcut, and Windows' own, lock here: injected keys would not.
            let lock = m.matches(vk, self.opts.lock_machines) || (vk == u32::from(b'L') && m.win);
            if lock || (vk == 0x2E && m.ctrl && m.alt) {
                self.received = Default::default();
                self.desk.release_modifiers();
                if lock {
                    self.desk.lock();
                }
                return;
            }
        }
        self.desk.key(vk as u16, !down, flags & LLKHF_EXTENDED != 0);
    }

    fn inject_move_to(&mut self, (x, y): (i32, i32)) {
        let s = self.desk.screens();
        self.desk.mouse(injected(&s, WM_MOUSEMOVE, (x, y), 0));
    }

    fn receive_mouse(&mut self, p: &Packet) {
        if self.des != self.me {
            self.go_local(false);
        }
        self.show_cursor();
        let (msg, x, y) = (p.mouse_flags() as u32, p.x(), p.y());
        let screens = self.desk.screens();
        if x.checked_abs().is_some_and(|x| x >= RELATIVE) && y.checked_abs().is_some_and(|y| y >= RELATIVE) {
            if msg == WM_MOUSEMOVE {
                let back = |v: i32| v - RELATIVE * v.signum();
                self.desk.mouse(MouseInput { flags: 1, x: back(x), y: back(y), data: 0 });
                // Moved relatively, this machine is the one that knows when the pointer leaves.
                if let Some((new, at)) = self.check(self.desk.cursor(), self.me) {
                    let now = self.desk.now();
                    if now.saturating_sub(self.last_next_machine) >= 100 {
                        self.last_next_machine = now;
                        let mut next = Packet::new(kind::NEXT_MACHINE);
                        next.set_des(p.src());
                        next.set_x(at.0);
                        next.set_y(at.1);
                        next.set_wheel(new as i32);
                        self.send(next);
                    }
                }
            } else {
                let at = from_zero(screens.primary, self.desk.cursor());
                self.desk.mouse(injected(&screens, msg, at, p.wheel()));
            }
        } else {
            self.desk.mouse(injected(&screens, msg, (x, y), p.wheel()));
        }
    }

    // ---- time --------------------------------------------------------------

    /// Once a minute: a heartbeat (every one if screens must stay on, else one in five) and retries.
    pub fn tick(&mut self) {
        self.ticks += 1;
        if self.opts.block_screensaver || self.ticks % 5 == 0 {
            let human = self.opts.block_screensaver && self.local_events != self.events_at_beat;
            self.send_kind(if human { kind::AWAKE } else { kind::HEARTBEAT }, ALL);
            self.events_at_beat = self.local_events;
        }
        self.connect_missing();
    }
}

impl<D: Desk> Drop for Engine<D> {
    fn drop(&mut self) {
        self.send_kind(kind::BYE_BYE, ALL);
        // Let the writers flush it.
        std::thread::sleep(std::time::Duration::from_millis(20));
        self.show_cursor();
    }
}

fn new_id() -> u32 {
    loop {
        let mut b = [0; 4];
        wire::random(&mut b);
        let id = u32::from_le_bytes(b) & 0x7FFF_FFFF;
        if id != NONE && id != ALL {
            return id;
        }
    }
}

/// `SendMouse`: 0..65535 of the sender's primary screen onto the whole desktop here.
pub fn injected(s: &Screens, msg: u32, (x, y): (i32, i32), wheel: i32) -> MouseInput {
    let (w, h) = (i64::from(s.primary.width()), i64::from(s.primary.height()));
    let map = |v: i32, size: i32, from: i32, primary: i64| ((i64::from(v) * (i64::from(size) * 65535 / primary) / 65535) + i64::from(from) * 65535 / primary) as i32;
    let flags = match msg {
        WM_MOUSEMOVE => 0x8001,
        WM_LBUTTONDOWN => 0x2,
        WM_LBUTTONUP => 0x4,
        0x204 => 0x8,
        WM_RBUTTONUP => 0x10,
        0x207 => 0x20,
        0x208 => 0x40,
        0x20A => 0x800,
        0x20B => 0x80,
        0x20C => 0x100,
        0x20E => 0x1000,
        _ => 0,
    };
    MouseInput { flags, x: map(x, s.desktop.width(), s.desktop.left, w), y: map(y, s.desktop.height(), s.desktop.top, h), data: wheel }
}

/// `lastXY * 65535 / screen size`, without the screen's origin.
fn from_zero(a: Area, (x, y): (i32, i32)) -> (i32, i32) {
    ((i64::from(x) * 65535 / i64::from(a.width())) as i32, (i64::from(y) * 65535 / i64::from(a.height())) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Props;
    use std::{cell::Cell, time::Duration};

    #[derive(Default)]
    struct Fake {
        now: Cell<u64>,
        at: (i32, i32),
        mice: Vec<MouseInput>,
        keys: Vec<(u16, bool)>,
        clips: Vec<String>,
        locked: usize,
        hidden: bool,
    }

    impl Desk for Fake {
        fn now(&self) -> u64 {
            // Time passes by itself, so throttles open.
            self.now.set(self.now.get() + 200);
            self.now.get()
        }
        fn screens(&self) -> Screens {
            let a = Area { left: 0, top: 0, right: 1920, bottom: 1080 };
            Screens { primary: a, desktop: a, monitors: vec![a] }
        }
        fn cursor(&self) -> (i32, i32) {
            self.at
        }
        fn set_cursor(&mut self, at: (i32, i32)) {
            self.at = at;
        }
        fn mouse(&mut self, input: MouseInput) {
            self.mice.push(input);
        }
        fn key(&mut self, vk: u16, up: bool, _: bool) {
            self.keys.push((vk, up));
        }
        fn release_modifiers(&mut self) {}
        fn hide_cursor(&mut self, hidden: bool) {
            self.hidden = hidden;
        }
        fn lock(&mut self) {
            self.locked += 1;
        }
        fn fullscreen(&self, _: &[String]) -> bool {
            false
        }
        fn notify(&mut self, _: &str) {}
        fn set_clipboard(&mut self, content: Content) {
            if let Content::Text(t) = content {
                self.clips.push(t.plain.unwrap_or_default());
            }
        }
        fn open(&mut self, _: PathBuf, _: Post) {}
        fn probe_drag(&mut self) {}
    }

    /// Two machines on this PC, on a port nobody else uses.
    fn pair(port: u16) -> (Engine<Fake>, Engine<Fake>) {
        let engine = |n: u8| {
            let props = serde_json::json!({ "properties": {
                "SecurityKey": { "value": "0123456789abcdef!" },
                "TCPPort": { "value": port },
                "MachineMatrixString": ["MWBTESTA", "MWBTESTB", "", ""],
                "Name2IP": { "value": "MWBTESTA 127.0.0.1\r\nMWBTESTB 127.0.0.2" },
            }});
            let temp = std::env::temp_dir().join("toysrust-mwb-test");
            let setup = Setup {
                name: if n == 1 { "MWBTESTA" } else { "MWBTESTB" }.into(),
                bind: vec![IpAddr::from([127, 0, 0, n])],
                inbox: temp.clone(),
                drops: temp,
            };
            Engine::new(Options::read(&Props(&props)), setup, Fake { at: (900, 500), ..Default::default() }, || {})
        };
        (engine(1), engine(2))
    }

    fn until(a: &mut Engine<Fake>, b: &mut Engine<Fake>, what: &str, done: impl Fn(&Engine<Fake>, &Engine<Fake>) -> bool) {
        for _ in 0..1500 {
            a.pump();
            b.pump();
            if done(a, b) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("never: {what}; {:?} {:?}", a.status, b.status);
    }

    /// Both connections up, each way.
    fn connect(a: &mut Engine<Fake>, b: &mut Engine<Fake>) {
        until(a, b, "connected", |a, b| a.peers().len() == 2 && b.peers().len() == 2 && a.pool.id_of("MWBTESTB") == b.me && b.pool.id_of("MWBTESTA") == a.me);
    }

    #[test]
    fn the_pointer_crosses_and_takes_keyboard_and_clipboard_along() {
        let (mut a, mut b) = pair(42110);
        connect(&mut a, &mut b);
        // Off the right edge of A, which appears at the left of B.
        assert!(!a.mouse(WM_MOUSEMOVE, (1919, 540), 0));
        assert_eq!(a.des, b.me);
        a.after_switch();
        assert!(a.desk.hidden);
        until(&mut a, &mut b, "B switched", |_, b| b.des == b.me);
        // The next movement is kept from A and reaches B.
        let parked = a.desk.at;
        assert!(a.mouse(WM_MOUSEMOVE, parked, 0));
        assert!(a.mouse(WM_LBUTTONDOWN, (parked.0 + 10, parked.1), 0));
        until(&mut a, &mut b, "mouse", |_, b| b.desk.mice.iter().any(|m| m.flags == 2));
        let click = *b.desk.mice.last().unwrap();
        assert!(click.x < 1500 && (32000..34000).contains(&click.y), "{click:?}");
        // A key, once: it goes over two connections.
        assert!(a.key(0x41, 0));
        assert!(a.key(0x41, LLKHF_UP));
        until(&mut a, &mut b, "keys", |_, b| b.desk.keys.len() == 2);
        assert_eq!(b.desk.keys, [(0x41, false), (0x41, true)]);
        // Text copied on A lands on B, short or long.
        let long: String = (0..5000).map(|i| char::from(b'a' + (i * 7 % 26) as u8)).collect();
        a.clipboard_changed(Content::Text(clip::Text { plain: Some(long.clone()), ..Default::default() }));
        until(&mut a, &mut b, "clipboard", |_, b| !b.desk.clips.is_empty());
        std::thread::sleep(Duration::from_millis(50));
        b.pump();
        assert!(b.desk.clips.iter().all(|c| *c == long));
        // Ctrl+Alt+F1 comes back.
        a.key(0xA2, 0);
        a.key(0xA4, 0);
        assert!(a.key(0x70, 0));
        a.after_switch();
        assert_eq!(a.des, a.me);
        assert!(!a.desk.hidden);
    }

    #[test]
    fn keys_released_out_of_sight_are_not_taken_as_held() {
        let (mut a, mut b) = pair(42130);
        connect(&mut a, &mut b);
        // Ctrl+Alt+Del on this one, then F1 alone.
        a.key(0xA2, 0);
        a.key(0xA4, 0);
        a.forget_keys();
        assert!(!a.key(0x70, 0));
        // The other one leaves with Windows held: an L sent later must not lock.
        a.switch_to("MWBTESTB");
        a.after_switch();
        a.key(0x5B, 0);
        until(&mut a, &mut b, "Windows key", |_, b| b.received.win);
        let me = a.setup.name.clone();
        a.switch_to(&me);
        a.after_switch();
        a.send_kind(kind::HIDE_MOUSE, b.me);
        until(&mut a, &mut b, "left", |_, b| !b.received.win);
        b.receive_key(0x4C, 0);
        assert_eq!(b.desk.locked, 0);
    }

    #[test]
    fn a_lost_machine_gives_the_keyboard_back_and_the_matrix_travels() {
        let (mut a, mut b) = pair(42120);
        connect(&mut a, &mut b);
        a.opts.matrix = ["MWBTESTB".into(), "MWBTESTA".into(), String::new(), String::new()];
        a.opts.one_row = false;
        a.send_matrix();
        until(&mut a, &mut b, "matrix", |a, b| b.opts.matrix == a.opts.matrix && !b.opts.one_row);
        assert_eq!(b.take_persist().unwrap().matrix, a.opts.matrix);
        a.switch_to("MWBTESTB");
        a.after_switch();
        assert_eq!(a.des, b.me);
        drop(b);
        for _ in 0..500 {
            a.pump();
            if a.des == a.me {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(a.des, a.me);
        assert!(!a.desk.hidden && !a.mouse(WM_MOUSEMOVE, (500, 500), 0));
    }

    #[test]
    fn a_new_machine_gets_a_key_and_an_encrypted_one_is_left_alone() {
        let setup = || Setup { name: "MWBTESTC".into(), bind: vec![], inbox: PathBuf::new(), drops: PathBuf::new() };
        let mut e = Engine::new(Options::read(&Props(&serde_json::json!({}))), setup(), Fake::default(), || {});
        let p = e.take_persist().unwrap();
        assert!(wire::key_is_valid(&p.key) && p.matrix[0] == "MWBTESTC");
        let props = serde_json::json!({ "properties": { "SecurityKey": { "value": "mwb-dpapi:v1:AAAAAAAAAAAAAAAA" }, "MachineID": { "value": 5 }, "MachineMatrixString": ["MWBTESTC"] } });
        let mut e = Engine::new(Options::read(&Props(&props)), setup(), Fake::default(), || {});
        assert!(e.net.is_none() && e.take_persist().is_none());
    }
}
