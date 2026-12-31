//! The preview handler: a child window of Explorer's preview pane.
use crate::{Alive, ids::What, settings::Settings, thumbnail, view::View};
use std::{cell::{Cell, RefCell}, ffi::c_void, path::PathBuf, sync::OnceLock};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::{Common::*, *}, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Gdi::*},
        System::{LibraryLoader::*, Ole::*},
        UI::{
            HiDpi::GetDpiForWindow,
            Controls::SetScrollInfo,
            Input::KeyboardAndMouse::*,
            Shell::{IPreviewHandler, IPreviewHandler_Impl, IPreviewHandlerFrame, PropertiesSystem::*, ShellExecuteW},
            WindowsAndMessaging::*,
        },
    },
    core::*,
};

const CLASS: PCWSTR = w!("ToysRustPreview");
static REGISTERED: OnceLock<usize> = OnceLock::new();

pub fn registered() -> bool {
    REGISTERED.get().is_some()
}

fn instance() -> HINSTANCE {
    let handle = *REGISTERED.get_or_init(|| unsafe {
        let mut module = HMODULE::default();
        let here = window_proc as *const () as *const u16;
        let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(here), &mut module);
        let class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(window_proc), hInstance: module.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassExW(&class);
        module.0 as usize
    });
    HINSTANCE(handle as *mut c_void)
}

/// Where this DLL is.
pub fn path() -> Option<std::path::PathBuf> {
    let mut name = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(HMODULE(instance().0)), &mut name) } as usize;
    (len > 0 && len < name.len()).then(|| String::from_utf16_lossy(&name[..len]).into())
}

struct State {
    view: View,
    target: Option<ID2D1DCRenderTarget>,
    scroll: (f32, f32),
}

impl State {
    /// The size of the window in device-independent pixels, and the scale.
    fn room(window: HWND) -> (f32, f32, f32) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(window, &mut r) };
        let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.;
        (r.right as f32 / scale, r.bottom as f32 / scale, scale)
    }

    /// Lays out for the window and sets the scroll bars, which change the room there is.
    fn arrange(&mut self, window: HWND) {
        for _ in 0..3 {
            let (width, height, scale) = State::room(window);
            if width < 1. || height < 1. || self.view.lay(width, height, scale).is_err() {
                return;
            }
            let size = self.view.size;
            self.scroll = (self.scroll.0.clamp(0., (size.0 - width).max(0.)), self.scroll.1.clamp(0., (size.1 - height).max(0.)));
            for (bar, all, page, at) in [(SB_VERT, size.1, height, self.scroll.1), (SB_HORZ, size.0, width, self.scroll.0)] {
                let info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMax: all as i32 - 1, nPage: page.ceil() as u32, nPos: at as i32, ..Default::default() };
                unsafe { SetScrollInfo(window, bar, &info, true) };
            }
            if State::room(window) == (width, height, scale) {
                return;
            }
        }
    }

    fn scroll_to(&mut self, window: HWND, to: (f32, f32)) {
        self.scroll = to;
        self.arrange(window);
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    }

    fn paint(&mut self, window: HWND, dc: HDC) -> Result<()> {
        self.arrange(window);
        let mut r = RECT::default();
        unsafe { GetClientRect(window, &mut r) }?;
        if self.target.is_none() {
            let props = D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96., dpiY: 96., ..Default::default() };
            self.target = Some(unsafe { thumbnail::d2d()?.CreateDCRenderTarget(&props) }?);
        }
        let target = self.target.clone().unwrap();
        let scale = State::room(window).2;
        let drawn = unsafe {
            target.BindDC(dc, &r)?;
            target.SetDpi(96. * scale, 96. * scale);
            target.BeginDraw();
            let drawn = self.view.draw(&target, self.scroll);
            target.EndDraw(None, None).and(drawn)
        };
        if drawn.is_err() {
            // The graphics card was reset: start again next time.
            self.view.forget();
            self.target = None;
        }
        drawn
    }
}

fn low(l: isize) -> i32 {
    (l & 0xFFFF) as i16 as i32
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<State>;
    let default = || unsafe { DefWindowProcW(window, message, wparam, lparam) };
    if pointer.is_null() {
        return default();
    }
    if message == WM_NCDESTROY {
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            drop(Box::from_raw(pointer as *mut RefCell<State>));
        }
        return default();
    }
    // Setting the scroll bars sends messages back here while the state is in use.
    let Ok(mut state) = unsafe { &*pointer }.try_borrow_mut() else { return default() };
    let (width, height, scale) = State::room(window);
    let (x, y) = state.scroll;
    match message {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut paint);
            let _ = state.paint(window, dc);
            let _ = EndPaint(window, &paint);
        },
        WM_PRINTCLIENT => {
            let _ = state.paint(window, HDC(wparam.0 as *mut c_void));
        }
        WM_SIZE => state.scroll_to(window, (x, y)),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let turned = (wparam.0 >> 16) as u16 as i16 as f32 / WHEEL_DELTA as f32 * 60.;
            let to = if message == WM_MOUSEHWHEEL { (x + turned, y) } else { (x, y - turned) };
            state.scroll_to(window, to);
        }
        WM_VSCROLL | WM_HSCROLL => {
            let vertical = message == WM_VSCROLL;
            let (at, page) = if vertical { (y, height) } else { (x, width) };
            let to = match SCROLLBAR_COMMAND(low(wparam.0 as isize)) {
                SB_LINEUP => at - 20.,
                SB_LINEDOWN => at + 20.,
                SB_PAGEUP => at - page,
                SB_PAGEDOWN => at + page,
                SB_TOP => 0.,
                SB_BOTTOM => f32::MAX,
                SB_THUMBTRACK | SB_THUMBPOSITION => {
                    let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, ..Default::default() };
                    let _ = unsafe { GetScrollInfo(window, if vertical { SB_VERT } else { SB_HORZ }, &mut info) };
                    info.nTrackPos as f32
                }
                _ => at,
            };
            state.scroll_to(window, if vertical { (x, to) } else { (to, y) });
        }
        WM_KEYDOWN => {
            let to = match VIRTUAL_KEY(wparam.0 as u16) {
                VK_UP => (x, y - 20.),
                VK_DOWN => (x, y + 20.),
                VK_LEFT => (x - 20., y),
                VK_RIGHT => (x + 20., y),
                VK_PRIOR => (x, y - height),
                VK_NEXT => (x, y + height),
                VK_HOME => (0., 0.),
                VK_END => (x, f32::MAX),
                _ => return default(),
            };
            state.scroll_to(window, to);
        }
        WM_LBUTTONDOWN => {
            let _ = unsafe { SetFocus(Some(window)) };
        }
        WM_LBUTTONUP => {
            let at = (low(lparam.0) as f32 / scale + x, low(lparam.0 >> 16) as f32 / scale + y);
            // Only addresses: a link in someone's file must not start programs.
            if let Some(link) = state.view.link_at(at.0, at.1).filter(|l| ["http://", "https://", "mailto:"].iter().any(|p| l.starts_with(p))) {
                let link: Vec<u16> = link.encode_utf16().chain([0]).collect();
                drop(state);
                unsafe { ShellExecuteW(None, w!("open"), PCWSTR(link.as_ptr()), None, None, SW_SHOWNORMAL) };
            }
        }
        _ => return default(),
    }
    LRESULT(0)
}

#[implement(IPreviewHandler, IInitializeWithFile, IObjectWithSite, IOleWindow, Agile = false)]
pub struct Preview {
    what: What,
    file: RefCell<Option<PathBuf>>,
    parent: Cell<HWND>,
    area: Cell<RECT>,
    window: Cell<HWND>,
    site: RefCell<Option<IUnknown>>,
    _alive: Alive,
}

// As for the thumbnails: one thread only.
unsafe impl Send for Preview {}
unsafe impl Sync for Preview {}

impl Preview {
    pub fn new(what: What) -> Preview {
        Preview { what, file: RefCell::new(None), parent: Cell::default(), area: Cell::default(), window: Cell::default(), site: RefCell::new(None), _alive: Alive::new() }
    }

    fn close(&self) {
        let window = self.window.take();
        if !window.is_invalid() {
            let _ = unsafe { DestroyWindow(window) };
        }
    }

    fn place(&self) {
        let (window, r) = (self.window.get(), self.area.get());
        if !window.is_invalid() {
            let _ = unsafe { MoveWindow(window, r.left, r.top, r.right - r.left, r.bottom - r.top, true) };
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.close();
    }
}

impl IInitializeWithFile_Impl for Preview_Impl {
    fn Initialize(&self, path: &PCWSTR, _: u32) -> Result<()> {
        *self.file.borrow_mut() = Some(PathBuf::from(unsafe { path.to_string() }?));
        Ok(())
    }
}

impl IPreviewHandler_Impl for Preview_Impl {
    fn SetWindow(&self, parent: HWND, area: *const RECT) -> Result<()> {
        if area.is_null() {
            return Err(E_POINTER.into());
        }
        self.parent.set(parent);
        self.area.set(unsafe { *area });
        if !self.window.get().is_invalid() {
            unsafe { SetParent(self.window.get(), Some(parent)) }?;
            self.place();
        }
        Ok(())
    }

    fn SetRect(&self, area: *const RECT) -> Result<()> {
        if area.is_null() {
            return Err(E_POINTER.into());
        }
        self.area.set(unsafe { *area });
        self.place();
        Ok(())
    }

    fn DoPreview(&self) -> Result<()> {
        self.close();
        let file = self.file.borrow().clone().ok_or_else(|| Error::from(E_UNEXPECTED))?;
        let view = View::open(self.what, &file, &Settings::load());
        let r = self.area.get();
        let style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS;
        let window = unsafe { CreateWindowExW(WINDOW_EX_STYLE::default(), { instance(); CLASS }, w!(""), style, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(self.parent.get()), None, Some(instance()), None) }?;
        let state = Box::new(RefCell::new(State { view, target: None, scroll: (0., 0.) }));
        let pointer = Box::into_raw(state);
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, pointer as isize);
            (*pointer).borrow_mut().arrange(window);
            let _ = InvalidateRect(Some(window), None, false);
        }
        self.window.set(window);
        Ok(())
    }

    fn Unload(&self) -> Result<()> {
        self.close();
        *self.file.borrow_mut() = None;
        Ok(())
    }

    fn SetFocus(&self) -> Result<()> {
        unsafe { SetFocus(Some(self.window.get())) }.map(drop)
    }

    fn QueryFocus(&self) -> Result<HWND> {
        let focus = unsafe { GetFocus() };
        if focus.is_invalid() { Err(E_FAIL.into()) } else { Ok(focus) }
    }

    fn TranslateAccelerator(&self, message: *const MSG) -> Result<()> {
        let frame = self.site.borrow().as_ref().and_then(|s| s.cast::<IPreviewHandlerFrame>().ok());
        match frame {
            Some(frame) => unsafe { frame.TranslateAccelerator(message) },
            None => Err(Error::from_hresult(S_FALSE)),
        }
    }
}

impl IObjectWithSite_Impl for Preview_Impl {
    fn SetSite(&self, site: Ref<IUnknown>) -> Result<()> {
        *self.site.borrow_mut() = site.as_ref().cloned();
        Ok(())
    }

    fn GetSite(&self, iid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        match self.site.borrow().as_ref() {
            Some(site) => unsafe { site.query(iid, out) }.ok(),
            None => Err(E_FAIL.into()),
        }
    }
}

impl IOleWindow_Impl for Preview_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(self.parent.get())
    }

    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
