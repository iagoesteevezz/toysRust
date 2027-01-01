//! The window of the guide, painted with GDI: title and search box, the applications at the left and the
//! shortcuts of the selected one.
use crate::{app::{log_err, tr}, comp::{animations, ui_color}, gdi::Canvas, settings::Store, shortcuts::*, sys, zones::Rect};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Instant};
use windows::{
    UI::ViewManagement::UIColorType,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, Shell::ExtractIconExW, WindowsAndMessaging::*},
    },
    core::*,
};

// Sizes at 96 dpi.
const HEADER: i32 = 48;
const RAIL: i32 = 72;
const TAB: i32 = 60;
const PAD: i32 = 16;
const KEYS: i32 = 160;
const CAP: i32 = 24;
/// Where the scroll bar can be grabbed; what is drawn is thinner.
const BAR: i32 = 14;
const MENU_PIN: usize = 1;

pub struct App {
    id: String,
    title: String,
    manifest: Manifest,
    icon: Option<HICON>,
}
impl App {
    pub fn new(id: String, path: Option<String>, manifest: Manifest) -> Self {
        let title = match id.as_str() {
            SHELL => "Windows".into(),
            _ => manifest.name.clone(),
        };
        let icon = path.and_then(|p| {
            let mut icon = HICON::default();
            let p = sys::wide(&p);
            let n = unsafe { ExtractIconExW(PCWSTR(p.as_ptr()), 0, Some(&mut icon), None, 1) };
            (n > 0 && !icon.is_invalid()).then_some(icon)
        });
        Self { id, title, manifest, icon }
    }
}
impl App {
    /// A text of its manifest as the user reads it.
    fn said(&self, text: &str) -> String {
        if self.id == SHELL { super::texts::windows(text).unwrap_or(text).into() } else { text.into() }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if let Some(i) = self.icon {
            let _ = unsafe { DestroyIcon(i) };
        }
    }
}

pub enum Out {
    Nothing,
    Close,
    /// Another application is shown.
    Selected,
    /// The list is on its way: `step` must be called until it arrives.
    Moving,
    /// The user left the window in another place.
    Moved,
}

/// What the pointer is over.
#[derive(Clone, Copy, PartialEq)]
enum Hot {
    Nothing,
    Close,
    Bar,
    Tab(usize),
    Row(usize),
}

struct Theme {
    back: COLORREF,
    content: COLORREF,
    ink: COLORREF,
    faint: COLORREF,
    line: COLORREF,
    cap: COLORREF,
    hover: COLORREF,
    /// The scroll bar at rest.
    bar: COLORREF,
    accent: COLORREF,
}

/// A row with its place in the scrolled list.
struct Item {
    row: Row,
    top: i32,
    height: i32,
}

/// Fonts and the picture that is painted.
struct Gdi {
    dc: HDC,
    bitmap: HBITMAP,
    size: (i32, i32),
    body: HFONT,
    bold: HFONT,
    small: HFONT,
    icons: HFONT,
}
impl Drop for Gdi {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            for o in [self.bitmap.into(), self.body.into(), self.bold.into(), self.small.into(), self.icons.into()] {
                let _ = DeleteObject(o);
            }
        }
    }
}

pub struct Card {
    pub hwnd: HWND,
    apps: Vec<App>,
    selected: usize,
    query: String,
    /// Where the list is and where it is going.
    scroll: i32,
    target: f32,
    moved: Instant,
    /// How far the applications are scrolled, when they do not fit.
    rail: i32,
    hot: Hot,
    /// Where in the thumb it was grabbed.
    grab: Option<i32>,
    /// Where in the window it was taken, to move it, and whether it did move.
    carry: Option<(POINT, bool)>,
    items: Vec<Item>,
    pins: Value,
    pins_path: PathBuf,
    theme: Theme,
    dark: bool,
    scale: f32,
    gdi: Gdi,
    key_name: fn(u32) -> String,
}

fn rgb(v: u32) -> COLORREF {
    COLORREF((v >> 16) | (v & 0xFF00) | (v & 0xFF) << 16)
}
fn rect(left: i32, top: i32, width: i32, height: i32) -> RECT {
    RECT { left, top, right: left + width, bottom: top + height }
}

impl Card {
    pub fn new(apps: Vec<App>, pins_path: PathBuf, dark: bool, scale: f32, key_name: fn(u32) -> String) -> Result<Self> {
        let accent = ui_color(if dark { UIColorType::AccentLight2 } else { UIColorType::AccentDark1 });
        let accent = accent.map_or(rgb(0x0078D4), |c| rgb((c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32));
        let [back, content, ink, faint, line, cap, hover, bar] = if dark { [0x202020, 0x272727, 0xFFFFFF, 0xC5C5C5, 0x3A3A3A, 0x373737, 0x2F2F2F, 0x8A8A8A] } else { [0xF3F3F3, 0xFBFBFB, 0x1B1B1B, 0x606060, 0xE0E0E0, 0xFFFFFF, 0xF0F0F0, 0x9A9A9A] }.map(rgb);
        let theme = Theme { back, content, ink, faint, line, cap, hover, bar, accent };
        let font = |size: i32, weight: i32, face: PCWSTR| unsafe { CreateFontW(-(size as f32 * scale).round() as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face) };
        let icons = sys::wide(crate::win::icon_font());
        let pins = Store::read(&pins_path).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
        let hwnd = sys::create_panel(WS_EX_TOPMOST, RECT::default())?;
        sys::panel_cursor(hwnd, Some(IDC_ARROW));
        let round = DWMWCP_ROUND;
        let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4) };
        let gdi = Gdi {
            dc: unsafe { CreateCompatibleDC(None) },
            bitmap: HBITMAP::default(),
            size: (0, 0),
            body: font(14, 400, w!("Segoe UI")),
            bold: font(14, 600, w!("Segoe UI")),
            small: font(12, 400, w!("Segoe UI")),
            icons: font(16, 400, PCWSTR(icons.as_ptr())),
        };
        Ok(Self { hwnd, apps, selected: 0, query: String::new(), scroll: 0, target: 0., moved: Instant::now(), rail: 0, hot: Hot::Nothing, grab: None, carry: None, items: vec![], pins, pins_path, theme, dark, scale, gdi, key_name })
    }

    pub fn uses_taskbar(&self) -> bool {
        self.apps.get(self.selected).is_some_and(|a| a.manifest.uses_taskbar())
    }

    /// Whether the shortcuts that go with the numbers over the taskbar are in sight.
    pub fn shows_taskbar(&self) -> bool {
        self.items.iter().any(|i| i.row == Row::TaskbarNote && i.top + i.height > self.scroll && i.top - self.scroll < self.viewport())
    }

    /// Moves it, and paints it again if its size changed.
    pub fn place(&mut self, r: Rect) {
        let size = (r.right - r.left, r.bottom - r.top);
        let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, size.0, size.1, SWP_NOACTIVATE) };
        if size != self.gdi.size {
            unsafe {
                let screen = GetDC(None);
                let bitmap = CreateCompatibleBitmap(screen, size.0.max(1), size.1.max(1));
                SelectObject(self.gdi.dc, bitmap.into());
                let _ = DeleteObject(self.gdi.bitmap.into());
                ReleaseDC(None, screen);
                self.gdi.bitmap = bitmap;
            }
            self.gdi.size = size;
            self.layout();
            self.paint();
        }
    }

    pub fn show(&self) {
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOW) };
        self.present();
    }

    pub fn present(&self) {
        unsafe {
            let dc = GetDC(Some(self.hwnd));
            // What is painted is already mirrored: copied from a mirrored context it would be turned around.
            SetLayout(self.gdi.dc, Default::default());
            let _ = BitBlt(dc, 0, 0, self.gdi.size.0, self.gdi.size.1, Some(self.gdi.dc), 0, 0, SRCCOPY);
            ReleaseDC(Some(self.hwnd), dc);
        }
    }
    /// From where the pointer is to where it would be from left to right, which is how everything here is placed.
    fn side(&self, x: i32) -> i32 {
        if crate::lang::rtl() { self.gdi.size.0 - 1 - x } else { x }
    }

    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }
    /// Left and width of the list.
    fn list(&self) -> (i32, i32) {
        (self.px(RAIL), self.gdi.size.0 - self.px(RAIL))
    }
    fn viewport(&self) -> i32 {
        self.gdi.size.1 - self.px(HEADER)
    }
    fn name_width(&self) -> i32 {
        (self.list().1 - self.px(PAD * 3 + KEYS)).max(1)
    }

    fn text(&self, text: &str, font: HFONT, ink: COLORREF, mut r: RECT, format: DRAW_TEXT_FORMAT) -> i32 {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        if text.is_empty() {
            return 0;
        }
        unsafe {
            SelectObject(self.gdi.dc, font.into());
            SetTextColor(self.gdi.dc, ink);
            SetBkMode(self.gdi.dc, TRANSPARENT);
            // In a mirrored context it means the opposite: from left to right.
            let reading = if crate::lang::rtl() && !crate::ui::gfx::has_rtl(&text) { DT_RTLREADING } else { Default::default() };
            DrawTextW(self.gdi.dc, &mut text, &mut r, format | reading | DT_NOPREFIX)
        }
    }
    fn said(&self, text: &str) -> String {
        self.apps.get(self.selected).map_or_else(|| text.into(), |a| a.said(text))
    }
    fn wrapped_height(&self, text: &str, font: HFONT, width: i32) -> i32 {
        let mut r = rect(0, 0, width, 0);
        let mut text: Vec<u16> = text.encode_utf16().collect();
        if text.is_empty() {
            return 0;
        }
        unsafe {
            SelectObject(self.gdi.dc, font.into());
            DrawTextW(self.gdi.dc, &mut text, &mut r, DT_WORDBREAK | DT_CALCRECT | DT_NOPREFIX)
        }
    }
    fn width_of(&self, text: &str, font: HFONT) -> i32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            SelectObject(self.gdi.dc, font.into());
            let _ = GetTextExtentPoint32W(self.gdi.dc, &text, &mut size);
        }
        size.cx
    }
    fn fill(&self, r: RECT, color: COLORREF) {
        unsafe {
            let brush = CreateSolidBrush(color);
            FillRect(self.gdi.dc, &r, brush);
            let _ = DeleteObject(brush.into());
        }
    }
    fn round(&self, r: RECT, radius: i32, fill: COLORREF, border: COLORREF) {
        unsafe {
            let (brush, pen) = (CreateSolidBrush(fill), CreatePen(PS_SOLID, 1, border));
            let old = (SelectObject(self.gdi.dc, brush.into()), SelectObject(self.gdi.dc, pen.into()));
            let _ = RoundRect(self.gdi.dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
            SelectObject(self.gdi.dc, old.0);
            SelectObject(self.gdi.dc, old.1);
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(pen.into());
        }
    }

    /// Where each key of an entry goes, relative to the column, and how tall they are together.
    fn caps(&self, e: &Entry) -> (Vec<(Cap, RECT)>, i32) {
        let (mut placed, mut y) = (vec![], 0);
        let (h, gap, column) = (self.px(CAP), self.px(4), self.px(KEYS));
        for chord in &e.chords {
            let mut x = 0;
            for cap in caps(chord, &self.key_name) {
                let inside = match &cap {
                    Cap::Text(t) => self.width_of(t, self.gdi.small),
                    Cap::Glyph(g) => self.width_of(g, self.gdi.icons),
                    Cap::WindowsLogo | Cap::Underlined => self.px(12),
                };
                let w = (inside + self.px(12)).max(h).min(column);
                if x > 0 && x + w > column {
                    (x, y) = (0, y + h + gap);
                }
                placed.push((cap, rect(x, y, w, h)));
                x += w + gap;
            }
            if x > 0 {
                y += h + gap;
            }
        }
        if crate::lang::rtl() {
            // The keys of each line go in the same order in every language.
            let ends: Vec<i32> = placed.iter().map(|(_, r)| placed.iter().filter(|p| p.1.top == r.top).map(|p| p.1.right).max().unwrap_or(0)).collect();
            placed.iter_mut().zip(ends).for_each(|((_, r), end)| (r.left, r.right) = (end - r.right, end - r.left));
        }
        (placed, (y - gap).max(0))
    }

    fn layout(&mut self) {
        let pinned_now = self.apps.get(self.selected).map(|a| pinned(&self.pins, &a.id)).unwrap_or_default();
        let found = self.apps.get(self.selected).map_or_else(Vec::new, |a| rows(&a.manifest, &pinned_now, &self.query, &|s| a.said(s), &self.key_name));
        let width = self.list().1 - self.px(PAD * 2);
        let mut top = 0;
        self.items = found.into_iter().map(|row| {
            let height = match &row {
                Row::Pinned | Row::Recommended | Row::Section(_) | Row::Taskbar => self.px(48),
                Row::NothingPinned => self.px(28),
                Row::TaskbarNote => self.wrapped_height(&text_of(&row), self.gdi.body, width) + self.px(10),
                Row::Shortcut(e) => {
                    let mut name = self.wrapped_height(&self.said(&e.name), self.gdi.body, self.name_width());
                    if let Some(d) = &e.description {
                        name += self.wrapped_height(&self.said(d), self.gdi.small, self.name_width());
                    }
                    name.max(self.caps(e).1) + self.px(16)
                }
            };
            let item = Item { row, top, height };
            top += height;
            item
        }).collect();
        self.jump(self.scroll as f32);
        self.rail = self.rail.min(self.rail_end());
    }

    /// How tall the whole list is.
    fn end(&self) -> i32 {
        self.items.last().map_or(0, |i| i.top + i.height + self.px(24))
    }
    fn furthest(&self) -> i32 {
        (self.end() - self.viewport()).max(0)
    }
    fn rail_end(&self) -> i32 {
        (self.px(TAB) * self.apps.len() as i32 - self.viewport()).max(0)
    }

    fn jump(&mut self, y: f32) {
        self.target = y.clamp(0., self.furthest() as f32);
        self.scroll = self.target.round() as i32;
    }

    /// Goes there smoothly, unless the user does not want animations.
    fn glide(&mut self, y: f32) -> Out {
        if !animations() {
            self.jump(y);
            self.paint();
            return Out::Nothing;
        }
        if self.scroll == self.target.round() as i32 {
            self.moved = Instant::now();
        }
        self.target = y.clamp(0., self.furthest() as f32);
        Out::Moving
    }

    /// The next frame of a glide. Returns whether there are more.
    pub fn step(&mut self) -> bool {
        let left = self.target - self.scroll as f32;
        let part = 1. - (-self.moved.elapsed().as_secs_f32() / 0.06).exp();
        self.moved = Instant::now();
        // A whole pixel at least, so that it arrives.
        let by = (left * part).abs().max(1.).min(left.abs()).copysign(left);
        self.scroll = (self.scroll as f32 + by).round() as i32;
        self.paint();
        self.scroll != self.target.round() as i32
    }

    /// The part of the scroll bar that moves, if the list does not fit.
    fn thumb(&self) -> Option<RECT> {
        let (view, end, gap) = (self.viewport(), self.end(), self.px(4));
        let track = view - gap * 2;
        (end > view).then(|| {
            let tall = (track * view / end).max(self.px(32));
            rect(self.gdi.size.0 - self.px(BAR), self.px(HEADER) + gap + (track - tall) * self.scroll / self.furthest(), self.px(BAR), tall)
        })
    }

    /// Follows the pointer with the thumb held at `grab`.
    fn drag(&mut self, y: i32, grab: i32) {
        let Some(thumb) = self.thumb() else { return };
        let gap = self.px(4);
        let room = (self.viewport() - gap * 2 - (thumb.bottom - thumb.top)).max(1);
        self.jump((y - grab - self.px(HEADER) - gap) as f32 * self.furthest() as f32 / room as f32);
        self.paint();
    }

    fn over(&self, x: i32, y: i32) -> Hot {
        let head = self.px(HEADER);
        if sys::inside(&self.close_button(), POINT { x, y }) {
            return Hot::Close;
        }
        if y < head || !(0..self.gdi.size.0).contains(&x) || y >= self.gdi.size.1 {
            return Hot::Nothing;
        }
        if x < self.list().0 {
            let i = ((y - head + self.rail) / self.px(TAB)) as usize;
            return if i < self.apps.len() { Hot::Tab(i) } else { Hot::Nothing };
        }
        if self.thumb().is_some_and(|t| x >= t.left) {
            return Hot::Bar;
        }
        let at = y - head + self.scroll;
        let row = self.items.iter().position(|i| matches!(i.row, Row::Shortcut(_)) && (i.top..i.top + i.height).contains(&at));
        row.map_or(Hot::Nothing, Hot::Row)
    }
    fn heat(&mut self, hot: Hot) {
        if hot != self.hot {
            self.hot = hot;
            self.paint();
        }
    }

    fn search_box(&self) -> RECT {
        let close = self.close_button();
        let left = self.px(PAD * 2 + 16) + self.width_of("Shortcut Guide", self.gdi.small) + self.px(PAD);
        let width = (close.left - self.px(12) - left).min(self.px(220)).max(0);
        rect(left, self.px(8), width, self.px(32))
    }
    fn close_button(&self) -> RECT {
        rect(self.gdi.size.0 - self.px(PAD + 32), self.px(8), self.px(32), self.px(32))
    }

    fn paint(&self) {
        let t = &self.theme;
        let (w, h) = self.gdi.size;
        if crate::lang::rtl() {
            unsafe { SetLayout(self.gdi.dc, LAYOUT_RTL) };
        }
        let (left, width) = self.list();
        let head = self.px(HEADER);
        self.fill(rect(0, 0, w, h), t.back);
        self.round(rect(left, head, width + self.px(8), h - head + self.px(8)), self.px(8), t.content, t.line);
        let one = DT_SINGLELINE | DT_VCENTER;
        let visible = self.items.iter().enumerate().filter(|(_, i)| i.top + i.height > self.scroll && i.top - self.scroll < self.viewport());
        unsafe {
            SaveDC(self.gdi.dc);
            IntersectClipRect(self.gdi.dc, left + 1, head + 1, w, h);
        }
        for (n, item) in visible {
            let y = head + item.top - self.scroll;
            let line = rect(left + self.px(PAD), y, width - self.px(PAD * 2), item.height);
            match &item.row {
                Row::Shortcut(e) => {
                    if self.hot == Hot::Row(n) {
                        self.fill(rect(left + 1, y, width, item.height - 1), t.hover);
                    }
                    let name = rect(line.left, y + self.px(8), self.name_width(), item.height);
                    let used = self.text(&self.said(&e.name), self.gdi.body, t.ink, name, DT_WORDBREAK);
                    if let Some(d) = &e.description {
                        self.text(&self.said(d), self.gdi.small, t.faint, rect(name.left, name.top + used, self.name_width(), item.height), DT_WORDBREAK);
                    }
                    let (keys, tall) = self.caps(e);
                    let (kx, ky) = (line.right - self.px(KEYS), y + (item.height - tall) / 2);
                    for (cap, r) in keys {
                        self.key(&cap, rect(r.left + kx, r.top + ky, r.right - r.left, r.bottom - r.top));
                    }
                    self.fill(rect(left + 1, y + item.height - 1, width, 1), t.line);
                }
                Row::NothingPinned => drop(self.text(&text_of(&item.row), self.gdi.body, t.faint, line, DT_SINGLELINE)),
                Row::TaskbarNote => drop(self.text(&text_of(&item.row), self.gdi.body, t.faint, line, DT_WORDBREAK)),
                row => drop(self.text(&self.said(&text_of(row)), self.gdi.bold, t.ink, rect(line.left, y + self.px(20), line.right - line.left, self.px(22)), one | DT_END_ELLIPSIS)),
            }
        }
        if self.items.is_empty() && !self.query.trim().is_empty() {
            self.text(tr("No results", "Sin resultados"), self.gdi.body, t.faint, rect(left + self.px(PAD), head + self.px(16), width, self.px(24)), one);
        }
        unsafe {
            let _ = RestoreDC(self.gdi.dc, -1);
        }
        // Thin until the pointer comes near, as in Windows.
        if let Some(thumb) = self.thumb() {
            let near = self.hot == Hot::Bar || self.grab.is_some() || crate::prefs::wide_scrollbars();
            let wide = self.px(if near { 8 } else { 3 });
            let color = if near { t.faint } else { t.bar };
            self.round(rect(w - self.px(3) - wide, thumb.top, wide, thumb.bottom - thumb.top), wide / 2, color, color);
        }

        self.text("\u{E765}", self.gdi.icons, t.accent, rect(self.px(PAD), 0, self.px(20), head), one);
        self.text("Shortcut Guide", self.gdi.small, t.ink, rect(self.px(PAD * 2 + 16), 0, w, head), one);
        let search = self.search_box();
        self.round(search, self.px(4), t.content, t.line);
        self.fill(rect(search.left + 2, search.bottom - 2, search.right - search.left - 4, 2), t.accent);
        let inner = rect(search.left + self.px(8), search.top, search.right - search.left - self.px(32), search.bottom - search.top);
        if self.query.is_empty() {
            self.text(tr("Search shortcuts", "Buscar atajos"), self.gdi.body, t.faint, inner, one | DT_END_ELLIPSIS);
        } else {
            self.text(&self.query, self.gdi.body, t.ink, inner, one);
        }
        // Letters of the left in a box of the right are written towards its edge.
        let still = crate::lang::rtl() && !crate::ui::gfx::has_rtl(&self.query.encode_utf16().collect::<Vec<_>>());
        let caret = if still { inner.left } else { (inner.left + self.width_of(&self.query, self.gdi.body)).min(inner.right) };
        self.fill(rect(caret, search.top + self.px(7), 1, self.px(18)), t.ink);
        self.text("\u{E721}", self.gdi.icons, t.faint, rect(search.right - self.px(24), search.top, self.px(20), self.px(32)), one);
        if self.hot == Hot::Close {
            self.round(self.close_button(), self.px(4), t.hover, t.hover);
        }
        self.text("\u{E711}", self.gdi.icons, t.ink, self.close_button(), one | DT_CENTER);

        unsafe {
            SaveDC(self.gdi.dc);
            IntersectClipRect(self.gdi.dc, 0, head, left, h);
        }
        for (i, app) in self.apps.iter().enumerate() {
            let tab = rect(self.px(4), head + self.px(TAB) * i as i32 - self.rail, self.px(RAIL - 8), self.px(TAB - 4));
            if i == self.selected {
                self.round(tab, self.px(4), t.content, t.line);
                self.fill(rect(tab.left, tab.top + self.px(16), self.px(3), self.px(24)), t.accent);
            } else if self.hot == Hot::Tab(i) {
                self.round(tab, self.px(4), t.hover, t.hover);
            }
            let (x, y, size) = ((tab.left + tab.right - self.px(20)) / 2, tab.top + self.px(8), self.px(20));
            match app.icon {
                Some(icon) => drop(unsafe { DrawIconEx(self.gdi.dc, x, y, icon, size, size, 0, None, DI_NORMAL | DI_NOMIRROR) }),
                None if app.id == SHELL => self.logo(rect(x, y, size, size), t.ink),
                None => drop(self.text("\u{EB91}", self.gdi.icons, t.ink, rect(x, y, size, size), one | DT_CENTER)),
            }
            self.text(&app.title, self.gdi.small, t.ink, rect(tab.left, tab.top + self.px(34), tab.right - tab.left, self.px(18)), one | DT_CENTER | DT_END_ELLIPSIS);
        }
        unsafe {
            let _ = RestoreDC(self.gdi.dc, -1);
        }
        if let Hot::Tab(i) = self.hot
            && self.grab.is_none()
        {
            self.about(i);
        }
        self.present();
    }

    /// The whole name of an application, which rarely fits under its icon, and how much there is of it.
    fn about(&self, i: usize) {
        let (t, app) = (&self.theme, &self.apps[i]);
        let count = app.manifest.sections.iter().map(|s| s.entries.len()).sum::<usize>();
        let lines = [app.title.clone(), format!("{count} {}", tr("shortcuts", "atajos"))];
        let wide = self.width_of(&lines[0], self.gdi.bold).max(self.width_of(&lines[1], self.gdi.small)) + self.px(24);
        let top = self.px(HEADER) + self.px(TAB) * i as i32 - self.rail + self.px(4);
        let r = rect(self.px(RAIL + 4), top, wide.min(self.list().1 - self.px(8)), self.px(48));
        self.round(r, self.px(6), t.back, t.line);
        let line = |y: i32, h: i32| rect(r.left + self.px(12), r.top + self.px(y), r.right - r.left - self.px(24), self.px(h));
        self.text(&lines[0], self.gdi.bold, t.ink, line(5, 20), DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        self.text(&lines[1], self.gdi.small, t.faint, line(25, 17), DT_SINGLELINE | DT_VCENTER);
    }

    fn logo(&self, r: RECT, color: COLORREF) {
        let side = ((r.right - r.left) - 2) / 2;
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            self.fill(rect(r.left + x * (side + 2), r.top + y * (side + 2), side, side), color);
        }
    }

    fn key(&self, cap: &Cap, r: RECT) {
        let t = &self.theme;
        self.round(r, self.px(4), t.cap, t.line);
        let center = DT_SINGLELINE | DT_VCENTER | DT_CENTER;
        let (mid, size) = (((r.left + r.right) / 2, (r.top + r.bottom) / 2), self.px(12));
        match cap {
            Cap::Text(s) => drop(self.text(s, self.gdi.small, t.faint, r, center | DT_END_ELLIPSIS)),
            Cap::Glyph(g) => drop(self.text(g, self.gdi.icons, t.faint, r, center)),
            Cap::WindowsLogo => self.logo(rect(mid.0 - size / 2, mid.1 - size / 2, size, size), t.faint),
            Cap::Underlined => {
                self.text("A", self.gdi.small, t.faint, r, center);
                self.fill(rect(mid.0 - size / 3, r.bottom - self.px(5), size * 2 / 3, 1), t.faint);
            }
        }
    }

    fn select(&mut self, i: usize) -> Out {
        if i == self.selected || i >= self.apps.len() {
            return Out::Nothing;
        }
        (self.selected, self.scroll, self.target) = (i, 0, 0.);
        // With the keyboard it may be one that is out of sight.
        let top = self.px(TAB) * i as i32;
        self.rail = self.rail.clamp((top + self.px(TAB) - self.viewport()).max(0), top);
        self.layout();
        self.paint();
        Out::Selected
    }

    fn search(&mut self, query: String) {
        (self.query, self.scroll, self.target) = (query, 0, 0.);
        self.layout();
        self.paint();
    }

    /// Menu to pin or unpin the shortcut under the pointer.
    fn pin_menu(&mut self, x: i32, y: i32) {
        let at = y - self.px(HEADER) + self.scroll;
        if x < self.list().0 || y < self.px(HEADER) {
            return;
        }
        let Some(Row::Shortcut(entry)) = self.items.iter().find(|i| (i.top..i.top + i.height).contains(&at)).map(|i| i.row.clone()) else { return };
        let Some(app) = self.apps.get(self.selected) else { return };
        let on = pinned(&self.pins, &app.id).contains(&entry);
        if ask_pin(on, self.dark, self.scale, sys::cursor(), self.hwnd) {
            toggle_pin(&mut self.pins, &app.id, &entry);
            if let Some(folder) = self.pins_path.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            log_err("save pinned shortcuts", Store::write(&self.pins_path, &self.pins));
            self.layout();
            self.paint();
        }
    }

    pub fn message(&mut self, msg: u32, wp: usize, lp: isize) -> Result<Out> {
        let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
        let vk = VIRTUAL_KEY(wp as u16);
        match msg {
            // Something else was clicked or started.
            WM_ACTIVATE if wp as u16 == WA_INACTIVE as u16 => return Ok(Out::Close),
            WM_CLOSE => return Ok(Out::Close),
            WM_MOUSEMOVE if let Some((from, moved)) = &mut self.carry => {
                let p = sys::cursor();
                *moved = true;
                let _ = unsafe { SetWindowPos(self.hwnd, None, p.x - from.x, p.y - from.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            }
            WM_MOUSEMOVE => match self.grab {
                Some(grab) => self.drag(y, grab),
                None => self.heat(self.over(self.side(x), y)),
            },
            WM_MOUSELEAVE => self.heat(Hot::Nothing),
            WM_LBUTTONDOWN if self.over(self.side(x), y) == Hot::Bar => {
                let Some(thumb) = self.thumb() else { return Ok(Out::Nothing) };
                let inside = (thumb.top..thumb.bottom).contains(&y);
                // A click elsewhere on the bar brings the thumb there.
                let grab = if inside { y - thumb.top } else { (thumb.bottom - thumb.top) / 2 };
                self.grab = Some(grab);
                unsafe { SetCapture(self.hwnd) };
                self.drag(y, grab);
            }
            // By the title, as any window.
            WM_LBUTTONDOWN if y < self.px(HEADER) && self.over(self.side(x), y) != Hot::Close => {
                self.carry = Some((POINT { x, y }, false));
                unsafe { SetCapture(self.hwnd) };
            }
            WM_LBUTTONUP if let Some((_, moved)) = self.carry.take() => {
                let _ = unsafe { ReleaseCapture() };
                if moved {
                    return Ok(Out::Moved);
                }
            }
            WM_LBUTTONUP if self.grab.take().is_some() => {
                let _ = unsafe { ReleaseCapture() };
                self.hot = self.over(self.side(x), y);
                self.paint();
            }
            WM_CAPTURECHANGED => (self.grab, self.carry) = (None, None),
            WM_LBUTTONUP => match self.over(self.side(x), y) {
                Hot::Close => return Ok(Out::Close),
                Hot::Tab(i) => return Ok(self.select(i)),
                _ => {}
            },
            WM_RBUTTONUP => self.pin_menu(self.side(x), y),
            WM_MOUSEWHEEL => {
                // Touchpads send many small turns.
                let turn = (wp >> 16) as i16 as f32 / 120. * self.px(120) as f32;
                let mut p = POINT { x, y };
                let _ = unsafe { ScreenToClient(self.hwnd, &mut p) };
                p.x = self.side(p.x);
                if p.x < self.list().0 && self.rail_end() > 0 {
                    self.rail = (self.rail - turn.round() as i32).clamp(0, self.rail_end());
                    self.hot = self.over(p.x, p.y);
                    self.paint();
                    return Ok(Out::Nothing);
                }
                if self.grab.is_none() {
                    return Ok(self.glide(self.target - turn));
                }
            }
            WM_KEYDOWN => {
                let page = self.viewport() as f32;
                let to = match vk {
                    VK_ESCAPE if self.query.is_empty() => return Ok(Out::Close),
                    VK_ESCAPE => {
                        self.search(String::new());
                        return Ok(Out::Nothing);
                    }
                    VK_TAB if !self.apps.is_empty() => {
                        let step = if sys::is_down(VK_SHIFT) { self.apps.len() - 1 } else { 1 };
                        return Ok(self.select((self.selected + step) % self.apps.len()));
                    }
                    VK_UP => self.target - self.px(60) as f32,
                    VK_DOWN => self.target + self.px(60) as f32,
                    VK_PRIOR => self.target - page,
                    VK_NEXT => self.target + page,
                    VK_HOME => 0.,
                    VK_END => self.furthest() as f32,
                    _ => return Ok(Out::Nothing),
                };
                return Ok(self.glide(to));
            }
            WM_CHAR => {
                let mut query = self.query.clone();
                match char::from_u32(wp as u32) {
                    Some('\u{8}') => drop(query.pop()),
                    // Ctrl+Backspace.
                    Some('\u{7f}') => query.clear(),
                    Some(c) if !c.is_control() => query.push(c),
                    _ => return Ok(Out::Nothing),
                }
                self.search(query);
            }
            _ => {}
        }
        Ok(Out::Nothing)
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Text of the rows that are not shortcuts.
/// A menu with one command, to pin or unpin, and whether it was chosen.
fn ask_pin(on: bool, dark: bool, scale: f32, at: POINT, owner: HWND) -> bool {
    let (label, glyph) = if on { (tr("Unpin", "Desanclar"), "\u{E77A}") } else { (tr("Pin", "Anclar"), "\u{E718}") };
    let (mut label, icon) = (sys::wide(label), Canvas::glyph(glyph, scale, dark));
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return false };
    let mut item = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_ID | MIIM_STRING, wID: MENU_PIN as u32, dwTypeData: PWSTR(label.as_mut_ptr()), ..Default::default() };
    if let Ok(icon) = &icon {
        (item.fMask, item.hbmpItem) = (item.fMask | MIIM_BITMAP, icon.bitmap());
    }
    // Without the column for check marks, which this menu has no use for.
    let look = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE, dwStyle: MNS_CHECKORBMP, ..Default::default() };
    unsafe {
        let _ = SetMenuInfo(menu, &look);
        let _ = InsertMenuItemW(menu, 0, true, &item);
    }
    sys::show_menu(menu, at, owner, dark) == MENU_PIN
}

fn text_of(row: &Row) -> String {
    match row {
        Row::Pinned => tr("Pinned shortcuts", "Atajos anclados"),
        Row::NothingPinned => tr("No pinned shortcuts", "No hay atajos anclados"),
        Row::Recommended => tr("Recommended shortcuts", "Atajos recomendados"),
        Row::Taskbar => tr("Taskbar shortcuts", "Atajos de la barra de tareas"),
        Row::TaskbarNote => tr("In combination with the number shown above the taskbar", "En combinación con el número que aparece sobre la barra de tareas"),
        Row::Section(name) => return name.clone(),
        Row::Shortcut(e) => return e.name.clone(),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is painted, as a BMP file in the target folder.
    fn picture(card: &Card, name: &str) {
        save(card.gdi.dc, card.gdi.bitmap, card.gdi.size, name);
    }
    fn save(dc: HDC, bitmap: HBITMAP, (w, h): (i32, i32), name: &str) {
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe { GetDIBits(dc, bitmap, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS) };
        let mut file = b"BM".to_vec();
        [54 + px.len() as u32, 0, 54].iter().for_each(|v| file.extend(v.to_le_bytes()));
        file.extend(unsafe { std::slice::from_raw_parts(&header as *const _ as *const u8, 40) });
        file.extend(px);
        std::fs::write(PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join(format!("capture-{name}.bmp")), file).unwrap();
    }

    /// The menu follows the theme asked for: its background, taken while it is open in a corner of the screen.
    #[test]
    #[ignore = "needs a desktop: opens a small menu for a moment"]
    fn menus_follow_the_theme() {
        thread_local!(static SEEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        unsafe extern "system" fn look(_: HWND, _: u32, timer: usize, _: u32) {
            unsafe {
                let _ = KillTimer(None, timer);
                let mut r = RECT::default();
                if let Ok(menu) = FindWindowW(w!("#32768"), None) && GetWindowRect(menu, &mut r).is_ok() {
                    let screen = GetDC(None);
                    let dc = CreateCompatibleDC(Some(screen));
                    let bitmap = CreateCompatibleBitmap(screen, r.right - r.left, r.bottom - r.top);
                    SelectObject(dc, bitmap.into());
                    let _ = windows::Win32::Storage::Xps::PrintWindow(menu, dc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2));
                    SEEN.set(GetPixel(dc, (r.right - r.left) / 2, 5).0);
                    save(dc, bitmap, (r.right - r.left, r.bottom - r.top), if SEEN.get() & 0xFF < 128 { "menu-dark" } else { "menu-light" });
                    let _ = DeleteDC(dc);
                    let _ = DeleteObject(bitmap.into());
                    ReleaseDC(None, screen);
                }
                let _ = EndMenu();
            }
        }
        sys::create_host().unwrap();
        for dark in [true, false] {
            unsafe {
                SetTimer(None, 0, 700, Some(look));
                assert!(!ask_pin(!dark, dark, 1., POINT::default(), sys::host()));
            }
            assert_eq!(SEEN.get() & 0xFF < 128, dark, "{:x}", SEEN.get());
        }
    }

    /// `cargo test capture_guide -- --ignored --nocapture`. Paints it off screen with the manifests of this machine.
    #[test]
    #[ignore = "needs a desktop: opens a window off screen"]
    fn capture_guide() {
        sys::create_host().unwrap();
        let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join(r"Microsoft\WinGet\KeyboardShortcuts");
        let apps = [SHELL, "Google.Chrome", "Microsoft.VisualStudioCode", "Microsoft.PowerToys"].iter().filter_map(|id| Some(App::new(id.to_string(), None, Manifest::parse(&std::fs::read_to_string(dir.join(format!("{id}.en-US.yml"))).ok()?)?)));
        let t = std::time::Instant::now();
        let mut card = Card::new(apps.collect(), std::env::temp_dir().join("toysrust-none.json"), true, 1.25, |vk| char::from_u32(vk).unwrap_or('?').to_string()).unwrap();
        card.place(Rect { left: -20000, top: 0, right: -20000 + 732, bottom: 1000 });
        println!("ready in {:?}", t.elapsed());
        assert!(card.end() > card.viewport(), "a list that does not fit");
        let at = |x: i32, y: i32| (y as isize) << 16 | x as isize;
        let wheel = |card: &mut Card, turn: i16| card.message(WM_MOUSEWHEEL, (turn as u16 as usize) << 16, at(-20000 + 400, 500)).unwrap();
        let settle = |card: &mut Card| while card.scroll != card.target as i32 { card.step(); };
        // The small turns of a touchpad count too.
        for _ in 0..10 {
            wheel(&mut card, -4);
        }
        settle(&mut card);
        assert!((45..=55).contains(&card.scroll), "{}", card.scroll);
        // The bar follows the pointer to the very end, also outside the window, and stops when it is released.
        let thumb = card.thumb().unwrap();
        card.message(WM_LBUTTONDOWN, 1, at(thumb.left + 4, thumb.top + 5)).unwrap();
        card.message(WM_MOUSEMOVE, 1, at(thumb.left - 90, 1500)).unwrap();
        assert_eq!(card.scroll, card.furthest());
        card.message(WM_MOUSEMOVE, 1, at(thumb.left, 400)).unwrap();
        let there = card.scroll;
        assert!(there > 0 && there < card.furthest());
        picture(&card, "guide-bar");
        card.message(WM_LBUTTONUP, 0, at(thumb.left, 400)).unwrap();
        card.message(WM_MOUSEMOVE, 0, at(thumb.left, 700)).unwrap();
        assert_eq!(card.scroll, there);
        // The pointer on an application tells its name.
        card.message(WM_MOUSEMOVE, 0, at(30, 60 + 75 + 20)).unwrap();
        assert!(card.hot == Hot::Tab(1));
        picture(&card, "guide");
        crate::lang::set(crate::lang::Lang::Es);
        card.search("portapapeles".into());
        assert!(card.items.iter().any(|i| matches!(&i.row, Row::Shortcut(e) if e.name == "Open the clipboard history")));
        card.search(String::new());
        card.jump(600.);
        card.paint();
        picture(&card, "guide-es");
        // In Arabic everything is on the other side, for the mouse too.
        crate::lang::set(crate::lang::Lang::Ar);
        card.layout();
        card.paint();
        picture(&card, "guide-ar");
        assert!(matches!(card.message(WM_LBUTTONUP, 0, at(30, 20)).unwrap(), Out::Close));
        crate::lang::set(crate::lang::Lang::Es);
        card.layout();
        // Taken by its title it follows the pointer, and says so when it is left.
        assert!(matches!(card.message(WM_LBUTTONDOWN, 1, at(20, 20)).unwrap(), Out::Nothing) && card.carry.is_some());
        assert!(matches!(card.message(WM_LBUTTONUP, 0, at(20, 20)).unwrap(), Out::Nothing), "a click alone moves nothing");
        card.message(WM_LBUTTONDOWN, 1, at(20, 20)).unwrap();
        card.message(WM_MOUSEMOVE, 1, at(90, 50)).unwrap();
        let (now, p) = (crate::win::rect(card.hwnd).unwrap(), sys::cursor());
        assert!((now.left - (p.x - 20)).abs() < 40 && (now.top - (p.y - 20)).abs() < 40, "{now:?} {p:?}");
        assert!(matches!(card.message(WM_LBUTTONUP, 0, at(20, 20)).unwrap(), Out::Moved));
        // The numbers of the taskbar go with the end of the list.
        card.jump(0.);
        assert!(card.uses_taskbar() && !card.shows_taskbar());
        card.jump(1e6);
        assert!(card.shows_taskbar());
        // Our own shortcuts, with everything on.
        let root = std::env::temp_dir().join(format!("toysrust-guide-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let on: serde_json::Map<_, _> = crate::modules::ALL.iter().map(|m| (m.key.to_string(), json!(true))).collect();
        Store::write(&root.join("settings.json"), &json!({"enabled": on})).unwrap();
        let own = own_manifest("ToysRust", crate::settings_ui::Data::new(root.clone(), true).shortcuts());
        std::fs::remove_dir_all(root).unwrap();
        card.apps[3] = App::new("Microsoft.PowerToys".into(), None, own);
        card.select(3);
        assert!(card.items.len() > 20);
        picture(&card, "guide-own");
        // On a small screen the applications scroll too, and Tab brings the chosen one into sight.
        card.place(Rect { left: -20000, top: 0, right: -20000 + 732, bottom: 220 });
        card.select(2);
        card.select(3);
        assert_eq!(card.rail, card.rail_end());
    }
}
