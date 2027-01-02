//! The shelf on the screen. It has a thread of its own for as long as it is shown, because dragging something
//! out of it keeps that thread busy until it is dropped.
use super::{items::{self, Item}, ole};
use crate::{app::{log_err, tr}, sys, ui::{gfx::*, theme::{Mode, Theme}, widgets::Kind, window, *}};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, rc::Rc, sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, mpsc}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::InvalidateRect,
        System::{Com::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS, Threading::{CreateEventW, SetEvent}},
        UI::{Input::KeyboardAndMouse::*, Shell::{IShellItem, SHCreateItemFromParsingName, SHDoDragDrop, ShellExecuteW}, WindowsAndMessaging::*},
    },
    core::*,
};

/// In device-independent pixels.
pub const SIZE: (f32, f32) = (272., 340.);
const HEAD: f32 = 44.;
const FOOT: f32 = 48.;
const ITEM: f32 = 48.;
const PICTURE: f32 = 32.;

/// What the module and the shelf's thread both see.
pub struct Shared {
    pub items: Mutex<Vec<Item>>,
    pub next: AtomicU64,
    /// Where the files of dropped texts, links and pictures are kept.
    pub dir: PathBuf,
    /// Items stay after being dragged out.
    pub keep: AtomicBool,
    pub close_empty: AtomicBool,
    /// Something is being dragged out, so it must not be taken back in.
    pub(super) dragging: AtomicBool,
}

impl Shared {
    pub fn new(dir: PathBuf) -> Self {
        Self { items: Default::default(), next: AtomicU64::new(0), dir, keep: AtomicBool::new(false), close_empty: AtomicBool::new(true), dragging: AtomicBool::new(false) }
    }
    pub fn items(&self) -> MutexGuard<'_, Vec<Item>> {
        self.items.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Off the shelf for good: our files of these go too.
    fn remove(&self, ids: &[u64]) {
        for item in items::take(&mut self.items(), ids) {
            if item.ours {
                items::delete_ours(&self.dir, &item.path);
            }
        }
    }
    /// After being dragged to `effect`. Their files wait until ToysRust closes: whoever took them may still be reading.
    fn dragged(&self, ids: &[u64], effect: DROPEFFECT) {
        if effect != DROPEFFECT_NONE && !self.keep.load(SeqCst) {
            items::take(&mut self.items(), ids);
        }
    }
}

/// An event that closes itself.
pub struct Wake(HANDLE);
unsafe impl Send for Wake {}
unsafe impl Sync for Wake {}
impl Wake {
    pub fn new() -> Result<Self> {
        Ok(Self(unsafe { CreateEventW(None, false, false, None) }?))
    }
    pub fn set(&self) {
        let _ = unsafe { SetEvent(self.0) };
    }
}
impl Drop for Wake {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// What the module asks of a shelf that is shown.
pub struct Asks {
    pub close: AtomicBool,
    /// Close if nothing was dropped.
    pub close_if_empty: AtomicBool,
    /// Where to move to.
    pub go: Mutex<Option<RECT>>,
    pub wake: Wake,
}

/// Paints this thread's shelf again. Without one, as in tests, nothing: no window at all would mean every window.
fn redraw() {
    let hwnd = sys::host();
    if !hwnd.is_invalid() {
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }
}

/// Where the shelf goes: beside the pointer, on the other side if it does not fit, and inside the screen.
pub fn beside(at: POINT, (w, h): (i32, i32), work: RECT, gap: i32, left: bool) -> RECT {
    let right_of = at.x + gap;
    let left_of = at.x - gap - w;
    let x = match left {
        false if right_of + w <= work.right => right_of,
        true if left_of >= work.left => left_of,
        false => left_of,
        true => right_of,
    }
    .clamp(work.left, (work.right - w).max(work.left));
    let y = (at.y - h / 4).clamp(work.top, (work.bottom - h).max(work.top));
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn place(at: POINT) -> RECT {
    let screen = sys::Monitor::at(at);
    let px = |v: f32| (v * screen.scale).round() as i32;
    beside(at, (px(SIZE.0), px(SIZE.1)), screen.work, px(28.), crate::lang::rtl())
}

/// Premultiplied BGRA rows as the pictures of `ui`.
fn image(p: crate::peek::shell::Pixels) -> Image {
    Image { size: (p.width, p.height), pixels: Rc::new(p.data.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect()) }
}

fn thumbnail(path: &Path, size: i32) -> Option<crate::peek::shell::Pixels> {
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) }.ok()?;
    crate::peek::shell::thumbnail(&item, size)
}

type Loaded = (PathBuf, Option<crate::peek::shell::Pixels>);

pub struct Shelf {
    shared: Arc<Shared>,
    asks: Arc<Asks>,
    pictures: HashMap<PathBuf, Image>,
    asked: HashSet<PathBuf>,
    loaded: (mpsc::Sender<Loaded>, mpsc::Receiver<Loaded>),
    /// What the mouse is pressing, and where: it becomes a drag once it moves.
    press: Option<(Id, (f32, f32))>,
    /// Something is being dragged over the shelf.
    over: Arc<AtomicBool>,
    target: bool,
}

impl Shelf {
    pub fn new(shared: Arc<Shared>, asks: Arc<Asks>) -> Self {
        Self { shared, asks, pictures: Default::default(), asked: Default::default(), loaded: mpsc::channel(), press: None, over: Default::default(), target: false }
    }

    /// Reads off this thread the pictures that are missing: a video or a network folder can take a while.
    fn load(&mut self, all: &[Item], size: i32) {
        while let Ok((path, pixels)) = self.loaded.1.try_recv() {
            if let Some(p) = pixels {
                self.pictures.insert(path, image(p));
            }
        }
        let new: Vec<PathBuf> = all.iter().filter(|i| !self.asked.contains(&i.path)).map(|i| i.path.clone()).collect();
        if new.is_empty() {
            return;
        }
        self.asked.extend(new.iter().cloned());
        let (send, asks) = (self.loaded.0.clone(), self.asks.clone());
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            for path in new {
                let pixels = thumbnail(&path, size);
                if send.send((path, pixels)).is_err() {
                    break;
                }
                asks.wake.set();
            }
        });
    }

    fn open(path: &Path) {
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(path.as_os_str()), None, None, SW_SHOWNORMAL) };
    }

    /// Drags these out once the painting is done: the drag has a message loop of its own.
    fn drag(&mut self, ui: &mut Ui, out: Vec<Item>) {
        let shared = self.shared.clone();
        ui.after.push(Box::new(move || {
            let hwnd = sys::host();
            // Tells the view that the mouse is no longer pressing.
            let _ = unsafe { ReleaseCapture() };
            let data = match ole::data_object(&out) {
                Ok(Some(d)) => d,
                Ok(None) => return,
                Err(e) => return log_err("drag from the shelf", Err(e)),
            };
            shared.dragging.store(true, SeqCst);
            // From here on the user is in another program.
            window::leave_keys();
            // Escape and a refusal come back as no effect.
            let effect = unsafe { SHDoDragDrop(Some(hwnd), &data, None::<&IDropSource>, ole::offered(&out)) };
            shared.dragging.store(false, SeqCst);
            shared.dragged(&out.iter().map(|i| i.id).collect::<Vec<_>>(), effect.unwrap_or(DROPEFFECT_NONE));
            redraw();
            if shared.items().is_empty() && shared.close_empty.load(SeqCst) {
                let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }));
    }

    /// Whether what is pressed has moved far enough to be dragged.
    fn pulled(&mut self, ui: &Ui, id: Id) -> bool {
        match (self.press, &ui.event) {
            (Some((p, from)), Some(Ev::Drag { id: d, at })) if p == id && *d == id && (at.0 - from.0).hypot(at.1 - from.1) > 5. => {
                self.press = None;
                true
            }
            _ => false,
        }
    }

    fn remove(&mut self, ui: &mut Ui, ids: &[u64]) {
        self.shared.remove(ids);
        if self.shared.items().is_empty() && self.shared.close_empty.load(SeqCst) {
            ui.close = true;
        }
    }

    fn register(&mut self, ui: &mut Ui) {
        if std::mem::replace(&mut self.target, true) {
            return;
        }
        let target: IDropTarget = Target { shared: self.shared.clone(), over: self.over.clone() }.into();
        ui.after.push(Box::new(move || log_err("take drops", unsafe { RegisterDragDrop(sys::host(), &target) })));
    }
}

impl View for Shelf {
    fn view(&mut self, ui: &mut Ui) {
        ui.set_mode(Mode::System);
        self.register(ui);
        let all = self.shared.items().clone();
        self.load(&all, (PICTURE * ui.scale).round() as i32);
        let (w, h) = ui.size;
        let th = ui.th.clone();
        if let Some(Ev::Press { id, at, .. }) = ui.event {
            self.press = Some((id, at));
        }

        let title = tr("Drop Shelf", "Bandeja");
        let used = ui.say(title, STRONG, 14., HEAD / 2., w - 100., th.ink);
        if !all.is_empty() {
            ui.say(&all.len().to_string(), CAPTION, 14. + used + 8., HEAD / 2., 40., th.ink2);
        }
        let close = ui.id("close");
        ui.label.0 = tr("Close", "Cerrar").into();
        if ui.button(close, rect(w - 40., 6., 32., 32.), "", Some('\u{E711}'), Kind::Subtle, true) {
            ui.close = true;
        }
        ui.label.0.clear();
        ui.fill(rect(0., HEAD, w, 1.), 0., th.line);

        let body = rect(0., HEAD + 1., w, h - HEAD - FOOT - 2.);
        if all.is_empty() {
            ui.icon('\u{E896}', 32., w / 2., body.cy() - 24., th.ink2);
            let hint = tr("Drop files, text or pictures here", "Suelta aquí archivos, texto o imágenes");
            let tall = ui.paragraph_height(hint, BODY, w - 48.);
            let wide = ui.measure(hint, BODY).min(w - 48.);
            ui.paragraph(hint, BODY, (w - wide) / 2., body.cy() + 4., w - 48., th.ink2);
            ui.node(ui.id("hint"), rect(24., body.cy() + 4., w - 48., tall), Role::Text, hint, true, 0);
        } else {
            let list = ui.id("list");
            let (rows, removes) = (ui.id("rows"), ui.id("removes"));
            ui.scroll_area(list, body, |ui, top| {
                let mut y = top + 4.;
                for item in &all {
                    let name = item.name();
                    let r = rect(6., y, w - 12., ITEM - 2.);
                    ui.scope(item.id, |ui| {
                        let (row, x) = (ui.id("row"), ui.id("remove"));
                        let st = ui.node(row, rect(r.x, r.y, r.w - 38., r.h), Role::ListItem(false), &name, true, rows);
                        if st.hover || st.press {
                            ui.fill(r, 5., if st.press { th.press } else { th.hover });
                        }
                        let picture = rect(r.x + 8., r.cy() - PICTURE / 2., PICTURE, PICTURE);
                        match self.pictures.get(&item.path) {
                            Some(p) => {
                                // As wide or as tall as the square, keeping its shape.
                                let k = PICTURE / p.size.0.max(p.size.1).max(1) as f32;
                                let (pw, ph) = (p.size.0 as f32 * k, p.size.1 as f32 * k);
                                ui.image(rect(picture.cx() - pw / 2., picture.cy() - ph / 2., pw, ph), p);
                            }
                            None => ui.icon('\u{E8A5}', 20., picture.cx(), picture.cy(), th.ink2),
                        }
                        ui.say(&name, BODY, picture.right() + 10., r.cy(), r.w - PICTURE - 66., th.ink);
                        ui.ring(st, r.inset(3., 3.), 3.);
                        ui.label.0 = format!("{}: {name}", tr("Remove", "Quitar"));
                        let st = ui.node(x, rect(r.right() - 34., r.cy() - 15., 30., 30.), Role::Button, "", true, removes);
                        ui.label.0.clear();
                        let b = rect(r.right() - 34., r.cy() - 15., 30., 30.);
                        if st.hover || st.press {
                            ui.fill(b, 5., if st.press { th.press } else { th.hover });
                        }
                        ui.icon('\u{E711}', 12., b.cx(), b.cy(), th.ink2);
                        ui.ring(st, b, 5.);
                        if ui.clicked(x) {
                            self.remove(ui, &[item.id]);
                        }
                        match ui.event {
                            // A double click, or Enter and what assistive programs do, which come without a press.
                            Some(Ev::Press { id, clicks: 2, .. }) if id == row => {
                                // The press stays, so that letting go does not open it a second time.
                                Self::open(&item.path);
                            }
                            Some(Ev::Click(id)) if id == row && self.press.take().is_none_or(|p| p.0 != row) => Self::open(&item.path),
                            _ => {}
                        }
                        if self.pulled(ui, row) {
                            self.drag(ui, vec![item.clone()]);
                        }
                    });
                    y += ITEM;
                }
                y + 4.
            });
        }

        ui.fill(rect(0., h - FOOT - 1., w, 1.), 0., th.line);
        let (drag, clear) = (ui.id("drag"), ui.id("clear"));
        let some = !all.is_empty();
        let half = (w - 24.) / 2.;
        ui.button(drag, rect(8., h - FOOT + 8., half, 32.), tr("Drag all", "Arrastrar todo"), Some('\u{E7C2}'), Kind::Standard, some);
        if self.pulled(ui, drag) {
            self.drag(ui, all.clone());
        }
        if ui.button(clear, rect(16. + half, h - FOOT + 8., half, 32.), tr("Clear all", "Vaciar"), None, Kind::Standard, some) {
            self.remove(ui, &all.iter().map(|i| i.id).collect::<Vec<_>>());
        }
        if self.over.load(SeqCst) {
            ui.stroke(rect(1., 1., w - 2., h - 2.), 7., th.accent, 2.);
        }
        if ui.shortcut(VK_ESCAPE, false) {
            ui.close = true;
        }
    }

    fn notice(&mut self, ui: &mut Ui, n: Notice) {
        match n {
            Notice::Signal => {
                if self.asks.close.load(SeqCst) || self.asks.close_if_empty.swap(false, SeqCst) && self.shared.items().is_empty() {
                    ui.close = true;
                }
                if let Some(r) = self.asks.go.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    ui.after.push(Box::new(move || {
                        let _ = unsafe { SetWindowPos(sys::host(), Some(HWND_TOPMOST), r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE) };
                    }));
                }
            }
            Notice::Closing => {
                let _ = unsafe { RevokeDragDrop(sys::host()) };
            }
            _ => {}
        }
    }
}

/// Takes what is dropped on the shelf, always as a copy or a link: whoever drags keeps what is theirs.
#[implement(IDropTarget)]
pub struct Target {
    pub(super) shared: Arc<Shared>,
    pub(super) over: Arc<AtomicBool>,
}

impl Target {
    fn effect(&self, allowed: DROPEFFECT) -> DROPEFFECT {
        if self.shared.dragging.load(SeqCst) {
            DROPEFFECT_NONE
        } else if allowed.0 & DROPEFFECT_COPY.0 != 0 {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT(allowed.0 & DROPEFFECT_LINK.0)
        }
    }
    fn light(&self, on: bool) {
        if self.over.swap(on, SeqCst) != on {
            redraw();
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let usable = data.as_ref().is_some_and(ole::usable);
        let out = unsafe { &mut *effect };
        *out = if usable { self.effect(*out) } else { DROPEFFECT_NONE };
        self.light(*out != DROPEFFECT_NONE);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let out = unsafe { &mut *effect };
        *out = if self.over.load(SeqCst) { self.effect(*out) } else { DROPEFFECT_NONE };
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.light(false);
        Ok(())
    }
    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let out = unsafe { &mut *effect };
        *out = self.effect(*out);
        self.light(false);
        if *out != DROPEFFECT_NONE {
            let new = data.as_ref().map_or_else(Vec::new, |d| ole::import(d, &self.shared.dir, &self.shared.next));
            if new.is_empty() {
                *out = DROPEFFECT_NONE;
            }
            // One that was already there is not kept twice.
            items::add(&mut self.shared.items(), new);
            redraw();
        }
        Ok(())
    }
}

/// Shows the shelf on this thread until it is closed.
pub fn run(shared: Arc<Shared>, asks: Arc<Asks>, at: RECT, keys: Option<u8>) -> Result<()> {
    unsafe { OleInitialize(None) }?;
    let options = window::Options {
        class: w!("ToysRustDropShelf"),
        title: tr("Drop Shelf", "Bandeja").into(),
        size: SIZE,
        min: SIZE,
        icon: Default::default(),
        flyout: None,
        hidden: false,
        signal: Some(asks.wake.0),
        on_signal: |_| {},
    };
    let shown = window::run_stays(options, Theme::load(Mode::System), Box::new(Shelf::new(shared, asks)), at, keys);
    unsafe { OleUninitialize() };
    shown
}
