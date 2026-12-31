//! The web view PowerToys' Peek draws web files with: Microsoft Edge's WebView2, when its runtime
//! is installed. Its loader library is not needed: the runtime's own DLL is loaded and asked for an
//! environment, as that loader does. As in Peek, pages run no scripts and only load what sits in
//! the folder of the file.
// The methods of the interfaces keep the names WebView2 gives them.
#![allow(non_snake_case)]
use crate::{app::log_err, sys};
use std::{cell::RefCell, ffi::c_void, path::{Path, PathBuf}, rc::Rc};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::*, Registry::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
use windows_core::{implement, interface};

/// Keys that act on Peek while the page has the focus.
const FORWARDED: [VIRTUAL_KEY; 7] = [VK_ESCAPE, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_RETURN, VK_DELETE];

/// The DLL of the installed runtime.
pub fn runtime() -> Option<PathBuf> {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let key = w!("SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\ClientState\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}");
    let user = w!("Software\\Microsoft\\EdgeUpdate\\ClientState\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}");
    [(HKEY_LOCAL_MACHINE, key), (HKEY_CURRENT_USER, user)].into_iter().find_map(|(hive, key)| {
        let mut buffer = [0u16; 520];
        let mut size = size_of_val(&buffer) as u32;
        unsafe { RegGetValueW(hive, key, w!("EBWebView"), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size)) }.ok().ok()?;
        let version = PathBuf::from(text_of(&buffer));
        let dll = version.join("EBWebView").join(arch).join("EmbeddedBrowserWebView.dll");
        dll.is_file().then_some(dll)
    })
}

fn text_of(wide: &[u16]) -> String {
    String::from_utf16_lossy(&wide[..wide.iter().position(|&c| c == 0).unwrap_or(wide.len())])
}

/// Where this process writes the pages it makes.
pub fn temp() -> PathBuf {
    std::env::temp_dir().join("ToysRust").join(format!("Peek-{}", std::process::id()))
}

pub fn file_url(path: &Path) -> Option<String> {
    let wide = sys::wide(&path.to_string_lossy());
    let mut out = [0u16; 2100];
    let mut len = out.len() as u32;
    unsafe { UrlCreateFromPathW(PCWSTR(wide.as_ptr()), PWSTR(out.as_mut_ptr()), &mut len, 0) }.ok()?;
    Some(text_of(&out))
}

/// `%41` back to `A`, and so on.
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether a page at `source` may load `uri`: itself, data in the address, or a file at or under
/// `folder` (a `file:` URL).
pub fn allowed(uri: &str, source: &str, folder: &str) -> bool {
    let plain = |u: &str| decode(u.split(['#', '?']).next().unwrap_or("")).to_lowercase();
    let uri_plain = plain(uri);
    if uri.starts_with("data:") || uri_plain == plain(source) {
        return true;
    }
    let folder = decode(folder).to_lowercase();
    let folder = folder.trim_end_matches('/');
    uri_plain.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/') && !rest.split(['/', '\\']).any(|p| p == ".."))
}

#[interface("4e8a3389-c9d8-4bd2-b6b5-124fee6cc14d")]
unsafe trait IEnvironmentDone: IUnknown {
    unsafe fn Invoke(&self, hr: HRESULT, environment: *mut c_void) -> HRESULT;
}
#[interface("6c4819f3-c9b7-4260-8127-c9f5bde7f68c")]
unsafe trait IControllerDone: IUnknown {
    unsafe fn Invoke(&self, hr: HRESULT, controller: *mut c_void) -> HRESULT;
}
#[interface("ab00b74c-15f1-4646-80e8-e76341d25d71")]
unsafe trait IResourceHandler: IUnknown {
    unsafe fn Invoke(&self, sender: *mut c_void, args: *mut c_void) -> HRESULT;
}
#[interface("9adbe429-f36d-432b-9ddc-f8881fbd76e3")]
unsafe trait INavigationHandler: IUnknown {
    unsafe fn Invoke(&self, sender: *mut c_void, args: *mut c_void) -> HRESULT;
}
#[interface("d4c185fe-c81c-4989-97af-2d3fa7ab5651")]
unsafe trait INewWindowHandler: IUnknown {
    unsafe fn Invoke(&self, sender: *mut c_void, args: *mut c_void) -> HRESULT;
}
#[interface("b29c7e28-fa79-41a8-8e44-65811c76dcb2")]
unsafe trait IKeyHandler: IUnknown {
    unsafe fn Invoke(&self, sender: *mut c_void, args: *mut c_void) -> HRESULT;
}

// The `_n` methods are the ones not used, which keep the others in their places.
#[interface("b96d755e-0319-4e92-a296-23436f46a1fc")]
unsafe trait IEnvironment: IUnknown {
    unsafe fn CreateController(&self, parent: HWND, done: *mut c_void) -> HRESULT;
    unsafe fn CreateResponse(&self, content: *mut c_void, status: i32, reason: PCWSTR, headers: PCWSTR, response: *mut *mut c_void) -> HRESULT;
}
#[interface("4d00c0d1-9434-4eb6-8078-8697a560334f")]
unsafe trait IController: IUnknown {
    unsafe fn _0(&self) -> HRESULT;
    unsafe fn put_IsVisible(&self, visible: BOOL) -> HRESULT;
    unsafe fn _2(&self) -> HRESULT;
    unsafe fn put_Bounds(&self, bounds: RECT) -> HRESULT;
    unsafe fn _4(&self) -> HRESULT;
    unsafe fn _5(&self) -> HRESULT;
    unsafe fn _6(&self) -> HRESULT;
    unsafe fn _7(&self) -> HRESULT;
    unsafe fn _8(&self) -> HRESULT;
    unsafe fn _9(&self) -> HRESULT;
    unsafe fn _10(&self) -> HRESULT;
    unsafe fn _11(&self) -> HRESULT;
    unsafe fn _12(&self) -> HRESULT;
    unsafe fn _13(&self) -> HRESULT;
    unsafe fn _14(&self) -> HRESULT;
    unsafe fn _15(&self) -> HRESULT;
    unsafe fn add_AcceleratorKeyPressed(&self, handler: *mut c_void, token: *mut i64) -> HRESULT;
    unsafe fn _17(&self) -> HRESULT;
    unsafe fn _18(&self) -> HRESULT;
    unsafe fn _19(&self) -> HRESULT;
    unsafe fn _20(&self) -> HRESULT;
    unsafe fn Close(&self) -> HRESULT;
    unsafe fn get_CoreWebView2(&self, view: *mut *mut c_void) -> HRESULT;
}
#[interface("76eceacb-0462-4d94-ac83-423a6793775e")]
unsafe trait IView: IUnknown {
    unsafe fn get_Settings(&self, settings: *mut *mut c_void) -> HRESULT;
    unsafe fn _1(&self) -> HRESULT;
    unsafe fn Navigate(&self, uri: PCWSTR) -> HRESULT;
    unsafe fn _3(&self) -> HRESULT;
    unsafe fn add_NavigationStarting(&self, handler: *mut c_void, token: *mut i64) -> HRESULT;
    unsafe fn _5(&self) -> HRESULT;
    unsafe fn _6(&self) -> HRESULT;
    unsafe fn _7(&self) -> HRESULT;
    unsafe fn _8(&self) -> HRESULT;
    unsafe fn _9(&self) -> HRESULT;
    unsafe fn _10(&self) -> HRESULT;
    unsafe fn _11(&self) -> HRESULT;
    unsafe fn _12(&self) -> HRESULT;
    unsafe fn _13(&self) -> HRESULT;
    unsafe fn _14(&self) -> HRESULT;
    unsafe fn _15(&self) -> HRESULT;
    unsafe fn _16(&self) -> HRESULT;
    unsafe fn _17(&self) -> HRESULT;
    unsafe fn _18(&self) -> HRESULT;
    unsafe fn _19(&self) -> HRESULT;
    unsafe fn _20(&self) -> HRESULT;
    unsafe fn _21(&self) -> HRESULT;
    unsafe fn _22(&self) -> HRESULT;
    unsafe fn _23(&self) -> HRESULT;
    unsafe fn _24(&self) -> HRESULT;
    unsafe fn _25(&self) -> HRESULT;
    unsafe fn _26(&self) -> HRESULT;
    unsafe fn _27(&self) -> HRESULT;
    unsafe fn _28(&self) -> HRESULT;
    unsafe fn _29(&self) -> HRESULT;
    unsafe fn _30(&self) -> HRESULT;
    unsafe fn _31(&self) -> HRESULT;
    unsafe fn _32(&self) -> HRESULT;
    unsafe fn _33(&self) -> HRESULT;
    unsafe fn _34(&self) -> HRESULT;
    unsafe fn _35(&self) -> HRESULT;
    unsafe fn _36(&self) -> HRESULT;
    unsafe fn _37(&self) -> HRESULT;
    unsafe fn _38(&self) -> HRESULT;
    unsafe fn _39(&self) -> HRESULT;
    unsafe fn _40(&self) -> HRESULT;
    unsafe fn add_NewWindowRequested(&self, handler: *mut c_void, token: *mut i64) -> HRESULT;
    unsafe fn _42(&self) -> HRESULT;
    unsafe fn _43(&self) -> HRESULT;
    unsafe fn _44(&self) -> HRESULT;
    unsafe fn get_DocumentTitle(&self, title: *mut PWSTR) -> HRESULT;
    unsafe fn _46(&self) -> HRESULT;
    unsafe fn _47(&self) -> HRESULT;
    unsafe fn _48(&self) -> HRESULT;
    unsafe fn _49(&self) -> HRESULT;
    unsafe fn _50(&self) -> HRESULT;
    unsafe fn _51(&self) -> HRESULT;
    unsafe fn add_WebResourceRequested(&self, handler: *mut c_void, token: *mut i64) -> HRESULT;
    unsafe fn _53(&self) -> HRESULT;
    unsafe fn AddWebResourceRequestedFilter(&self, uri: PCWSTR, context: i32) -> HRESULT;
}
#[interface("e562e4f0-d7fa-43ac-8d71-c05150499f00")]
unsafe trait ISettings: IUnknown {
    unsafe fn _0(&self) -> HRESULT;
    unsafe fn put_IsScriptEnabled(&self, on: BOOL) -> HRESULT;
    unsafe fn _2(&self) -> HRESULT;
    unsafe fn put_IsWebMessageEnabled(&self, on: BOOL) -> HRESULT;
    unsafe fn _4(&self) -> HRESULT;
    unsafe fn put_AreDefaultScriptDialogsEnabled(&self, on: BOOL) -> HRESULT;
    unsafe fn _6(&self) -> HRESULT;
    unsafe fn put_IsStatusBarEnabled(&self, on: BOOL) -> HRESULT;
    unsafe fn _8(&self) -> HRESULT;
    unsafe fn put_AreDevToolsEnabled(&self, on: BOOL) -> HRESULT;
    unsafe fn _10(&self) -> HRESULT;
    unsafe fn _11(&self) -> HRESULT;
    unsafe fn _12(&self) -> HRESULT;
    unsafe fn put_AreHostObjectsAllowed(&self, on: BOOL) -> HRESULT;
}
#[interface("453e667f-12c7-49d4-be6d-ddbe7956f57a")]
unsafe trait IResourceArgs: IUnknown {
    unsafe fn get_Request(&self, request: *mut *mut c_void) -> HRESULT;
    unsafe fn _1(&self) -> HRESULT;
    unsafe fn put_Response(&self, response: *mut c_void) -> HRESULT;
}
#[interface("97055cd4-512c-4264-8b5f-e3f446cea6a5")]
unsafe trait IRequest: IUnknown {
    unsafe fn get_Uri(&self, uri: *mut PWSTR) -> HRESULT;
}
#[interface("5b495469-e119-438a-9b18-7604f25f2e49")]
unsafe trait INavigationArgs: IUnknown {
    unsafe fn get_Uri(&self, uri: *mut PWSTR) -> HRESULT;
    unsafe fn get_IsUserInitiated(&self, user: *mut BOOL) -> HRESULT;
    unsafe fn _2(&self) -> HRESULT;
    unsafe fn _3(&self) -> HRESULT;
    unsafe fn _4(&self) -> HRESULT;
    unsafe fn put_Cancel(&self, cancel: BOOL) -> HRESULT;
}
#[interface("34acb11c-fc37-4418-9132-f9c21d1eafb9")]
unsafe trait INewWindowArgs: IUnknown {
    unsafe fn get_Uri(&self, uri: *mut PWSTR) -> HRESULT;
    unsafe fn _1(&self) -> HRESULT;
    unsafe fn _2(&self) -> HRESULT;
    unsafe fn put_Handled(&self, handled: BOOL) -> HRESULT;
}
#[interface("9f760f8a-fb79-42be-9990-7b56900fa9c7")]
unsafe trait IKeyArgs: IUnknown {
    unsafe fn get_KeyEventKind(&self, kind: *mut i32) -> HRESULT;
    unsafe fn get_VirtualKey(&self, vk: *mut u32) -> HRESULT;
    unsafe fn _2(&self) -> HRESULT;
    unsafe fn _3(&self) -> HRESULT;
    unsafe fn _4(&self) -> HRESULT;
    unsafe fn put_Handled(&self, handled: BOOL) -> HRESULT;
}

/// WebView2 calls a handler on the thread that registered it, which is all `implement` cannot know.
struct Local<T>(T);
unsafe impl<T> Send for Local<T> {}
unsafe impl<T> Sync for Local<T> {}

#[implement(IEnvironmentDone)]
struct EnvironmentDone(Local<Box<dyn Fn(Result<IEnvironment>)>>);
impl IEnvironmentDone_Impl for EnvironmentDone_Impl {
    unsafe fn Invoke(&self, hr: HRESULT, p: *mut c_void) -> HRESULT {
        (self.0.0)(hr.ok().and_then(|_| unsafe { borrowed::<IEnvironment>(p) }));
        S_OK
    }
}
#[implement(IControllerDone)]
struct ControllerDone(Local<Box<dyn Fn(Result<IController>)>>);
impl IControllerDone_Impl for ControllerDone_Impl {
    unsafe fn Invoke(&self, hr: HRESULT, p: *mut c_void) -> HRESULT {
        (self.0.0)(hr.ok().and_then(|_| unsafe { borrowed::<IController>(p) }));
        S_OK
    }
}

type Args = Box<dyn Fn(*mut c_void) -> Result<()>>;
macro_rules! handler {
    ($name:ident, $impl:ident, $interface:ident, $trait:ident) => {
        #[implement($interface)]
        struct $name(Local<Args>);
        impl $trait for $impl {
            unsafe fn Invoke(&self, _: *mut c_void, args: *mut c_void) -> HRESULT {
                log_err("web view", (self.0.0)(args));
                S_OK
            }
        }
    };
}
handler!(OnResource, OnResource_Impl, IResourceHandler, IResourceHandler_Impl);
handler!(OnNavigation, OnNavigation_Impl, INavigationHandler, INavigationHandler_Impl);
handler!(OnNewWindow, OnNewWindow_Impl, INewWindowHandler, INewWindowHandler_Impl);
handler!(OnKey, OnKey_Impl, IKeyHandler, IKeyHandler_Impl);

unsafe fn borrowed<T: Interface + Clone>(p: *mut c_void) -> Result<T> {
    unsafe { T::from_raw_borrowed(&p) }.cloned().ok_or_else(|| E_POINTER.into())
}

/// A pointer some method gave us, which we now hold.
unsafe fn owned<T: Interface>(get: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Result<T> {
    let mut p = std::ptr::null_mut();
    get(&mut p).ok()?;
    if p.is_null() {
        return Err(E_POINTER.into());
    }
    Ok(unsafe { T::from_raw(p) })
}

/// A string some method gave us, which we free.
unsafe fn string(get: impl FnOnce(*mut PWSTR) -> HRESULT) -> Result<String> {
    let mut p = PWSTR::null();
    get(&mut p).ok()?;
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const c_void)) };
    Ok(s)
}

thread_local! {
    static ENVIRONMENT: RefCell<Option<IEnvironment>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct State {
    controller: Option<IController>,
    closed: bool,
    failed: bool,
}

/// One page in a window of its own, which the caller creates and moves.
pub struct Web {
    state: Rc<RefCell<State>>,
}

/// Links are only followed after asking, as Peek does, and only to the web or to mail.
fn follow(owner: HWND, uri: String) {
    if !["http://", "https://", "mailto:"].iter().any(|s| uri.starts_with(s)) {
        return;
    }
    let owner = owner.0 as usize;
    // Off the handler: a message box inside it would run the web view again while it is busy.
    std::thread::spawn(move || {
        let text = sys::wide(&format!("{}\n\n{uri}", crate::app::tr("Open this link in your browser?", "¿Abrir este enlace en el navegador?")));
        let answer = unsafe { MessageBoxW(Some(HWND(owner as *mut _)), PCWSTR(text.as_ptr()), w!("Peek"), crate::sys::reading() | MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) };
        if answer == IDYES {
            super::shell::open(Path::new(&uri), false);
        }
    });
}

fn set_up(owner: HWND, window: HWND, environment: &IEnvironment, controller: &IController, url: &str, folder: &str) -> Result<()> {
    unsafe {
        let view: IView = owned(|p| controller.get_CoreWebView2(p))?;
        let settings: ISettings = owned(|p| view.get_Settings(p))?;
        // Refusing to run scripts is what keeps a previewed page harmless.
        settings.put_IsScriptEnabled(false.into()).ok()?;
        for result in [
            settings.put_IsWebMessageEnabled(false.into()),
            settings.put_AreDefaultScriptDialogsEnabled(false.into()),
            settings.put_IsStatusBarEnabled(false.into()),
            settings.put_AreDevToolsEnabled(false.into()),
            settings.put_AreHostObjectsAllowed(false.into()),
        ] {
            result.ok()?;
        }
        let mut token = 0;
        let (environment, source, under) = (environment.clone(), url.to_string(), folder.to_string());
        let resource: IResourceHandler = OnResource(Local(Box::new(move |args| {
            let args: IResourceArgs = borrowed(args)?;
            let request: IRequest = owned(|p| args.get_Request(p))?;
            if !allowed(&string(|p| request.get_Uri(p))?, &source, &under) {
                let response: IUnknown = owned(|p| environment.CreateResponse(std::ptr::null_mut(), 403, w!("Forbidden"), w!(""), p))?;
                args.put_Response(response.as_raw()).ok()?;
            }
            Ok(())
        }))).into();
        view.AddWebResourceRequestedFilter(w!("*"), 0).ok()?;
        view.add_WebResourceRequested(resource.as_raw(), &mut token).ok()?;
        let source = url.to_string();
        let navigation: INavigationHandler = OnNavigation(Local(Box::new(move |args| {
            let args: INavigationArgs = borrowed(args)?;
            let uri = string(|p| args.get_Uri(p))?;
            if decode(uri.split('#').next().unwrap_or("")) != decode(&source) {
                let mut user = BOOL::default();
                args.get_IsUserInitiated(&mut user).ok()?;
                args.put_Cancel(true.into()).ok()?;
                if user.as_bool() {
                    follow(owner, uri);
                }
            }
            Ok(())
        }))).into();
        view.add_NavigationStarting(navigation.as_raw(), &mut token).ok()?;
        let new_window: INewWindowHandler = OnNewWindow(Local(Box::new(move |args| {
            let args: INewWindowArgs = borrowed(args)?;
            args.put_Handled(true.into()).ok()?;
            follow(owner, string(|p| args.get_Uri(p))?);
            Ok(())
        }))).into();
        view.add_NewWindowRequested(new_window.as_raw(), &mut token).ok()?;
        let keys: IKeyHandler = OnKey(Local(Box::new(move |args| {
            let args: IKeyArgs = borrowed(args)?;
            let (mut kind, mut vk) = (0, 0);
            args.get_KeyEventKind(&mut kind).ok()?;
            args.get_VirtualKey(&mut vk).ok()?;
            let control = GetKeyState(VK_CONTROL.0 as i32) < 0;
            // 0 and 2 are a key, or a key with Alt, going down.
            if (kind == 0 || kind == 2) && (FORWARDED.iter().any(|k| k.0 as u32 == vk) || control && vk == VK_W.0 as u32) {
                args.put_Handled(true.into()).ok()?;
                PostMessageW(Some(owner), WM_KEYDOWN, WPARAM(vk as usize), LPARAM(1))?;
            }
            Ok(())
        }))).into();
        controller.add_AcceleratorKeyPressed(keys.as_raw(), &mut token).ok()?;
        let mut area = RECT::default();
        GetClientRect(window, &mut area)?;
        controller.put_Bounds(area).ok()?;
        controller.put_IsVisible(true.into()).ok()?;
        let url = sys::wide(url);
        view.Navigate(PCWSTR(url.as_ptr())).ok()
    }
}

fn controller(owner: HWND, window: HWND, environment: IEnvironment, state: Rc<RefCell<State>>, url: String, folder: String) -> Result<()> {
    let made = environment.clone();
    let done: IControllerDone = ControllerDone(Local(Box::new(move |controller| {
        if state.borrow().closed {
            if let Ok(c) = controller {
                let _ = unsafe { c.Close() };
            }
            return;
        }
        let result = controller.and_then(|c| {
            state.borrow_mut().controller = Some(c.clone());
            set_up(owner, window, &made, &c, &url, &folder)
        });
        if let Err(e) = result {
            state.borrow_mut().failed = true;
            log_err("web view", Err::<(), _>(e));
            let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(owner), None, false) };
        }
    }))).into();
    unsafe { environment.CreateController(window, done.as_raw()).ok() }
}

impl Web {
    /// Shows `url` in `window`; `folder` is the URL under which it may load files.
    pub fn new(owner: HWND, window: HWND, url: String, folder: String) -> Result<Web> {
        let state = Rc::new(RefCell::new(State::default()));
        if let Some(environment) = ENVIRONMENT.with(|e| e.borrow().clone()) {
            controller(owner, window, environment, state.clone(), url, folder)?;
            return Ok(Web { state });
        }
        let dll = runtime().ok_or_else(|| Error::from_hresult(E_NOTIMPL))?;
        let dll = sys::wide(&dll.to_string_lossy());
        let shared = state.clone();
        let done: IEnvironmentDone = EnvironmentDone(Local(Box::new(move |environment| {
            let result = environment.and_then(|environment| {
                ENVIRONMENT.with(|e| *e.borrow_mut() = Some(environment.clone()));
                if shared.borrow().closed {
                    return Ok(());
                }
                controller(owner, window, environment, shared.clone(), url.clone(), folder.clone())
            });
            if let Err(e) = result {
                shared.borrow_mut().failed = true;
                log_err("web view", Err::<(), _>(e));
                let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(owner), None, false) };
            }
        }))).into();
        type Create = unsafe extern "system" fn(BOOL, i32, PCWSTR, *mut c_void, *mut c_void) -> HRESULT;
        let data = sys::wide(&std::env::temp_dir().join("ToysRust").join("Peek-WebView2").to_string_lossy());
        unsafe {
            let module = LoadLibraryW(PCWSTR(dll.as_ptr()))?;
            let create = GetProcAddress(module, s!("CreateWebViewEnvironmentWithOptionsInternal")).ok_or_else(|| Error::from_hresult(E_NOINTERFACE))?;
            let create: Create = std::mem::transmute(create);
            // The second argument is the installed runtime, not a fixed or preview one.
            create(true.into(), 0, PCWSTR(data.as_ptr()), std::ptr::null_mut(), done.as_raw()).ok()?;
        }
        Ok(Web { state })
    }

    pub fn failed(&self) -> bool {
        self.state.borrow().failed
    }

    pub fn resize(&self, width: i32, height: i32) {
        let c = self.state.borrow().controller.clone();
        if let Some(c) = c {
            log_err("resize web view", unsafe { c.put_Bounds(RECT { left: 0, top: 0, right: width, bottom: height }).ok() });
        }
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        let c = {
            let mut s = self.state.borrow_mut();
            s.closed = true;
            s.controller.take()
        };
        // Closing also lets go of the file.
        if let Some(c) = c {
            let _ = unsafe { c.Close() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the installed runtime against our hand-written interfaces, in a window never shown.
    #[test]
    fn the_web_view_loads_a_page_and_runs_no_scripts() {
        if runtime().is_none() {
            return;
        }
        let dir = temp();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.html");
        std::fs::write(&file, "<title>loaded</title><script>document.title='ran'</script>").unwrap();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let window = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 200, 200, None, None, None, None).unwrap();
            let web = Web::new(window, window, file_url(&file).unwrap(), file_url(&dir).unwrap()).unwrap();
            let title = || -> Option<String> {
                let c = web.state.borrow().controller.clone()?;
                let view: IView = owned(|p| c.get_CoreWebView2(p)).ok()?;
                string(|p| view.get_DocumentTitle(p)).ok()
            };
            let start = std::time::Instant::now();
            let mut message = MSG::default();
            while title().as_deref() != Some("loaded") && !web.failed() && start.elapsed().as_secs() < 30 {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(title().as_deref(), Some("loaded"));
            drop(web);
            let _ = DestroyWindow(window);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_page_only_loads_its_own_folder() {
        let (source, folder) = ("file:///C:/a%20b/page.html", "file:///C:/a%20b/");
        assert!(allowed("file:///C:/a%20b/page.html#x", source, folder));
        assert!(allowed("file:///C:/A%20B/img/x.png", source, folder));
        assert!(allowed("data:image/png;base64,AA==", source, folder));
        for no in ["file:///C:/a%20bc/x.png", "file:///C:/x.png", "file:///C:/a%20b/%2e%2e/x", "https://example.com/x", "file://server/share/x"] {
            assert!(!allowed(no, source, folder), "{no}");
        }
    }
}
