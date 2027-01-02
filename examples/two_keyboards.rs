//! Measures whether Windows tells in time which keyboard a key comes from, for issue #28: the hook can hold a key
//! back but does not know the keyboard; raw input knows it but cannot hold the key. Keys are counted, never kept.
//!
//! Result with two real keyboards, Windows 11 (2027-01-02): it cannot be done this way. Of 284 events only 2 had raw
//! input in time, and for a key that is held back it never comes, not even late: the hook goes first.
//!
//!     cargo run --release --example two_keyboards
#![windows_subsystem = "windows"]
use std::{cell::RefCell, collections::{BTreeMap, VecDeque}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::*, WindowsAndMessaging::*},
    },
    core::w,
};

/// How long the hook waits for raw input before it lets the key through.
const WAIT: Duration = Duration::from_millis(20);
const FIRST: usize = 60;

struct Raw {
    device: isize,
    code: u16,
    up: bool,
    at: Instant,
}

/// What came of the keys of one part of the test.
#[derive(Default)]
struct Count {
    events: usize,
    at_once: usize,
    waited: usize,
    never: usize,
    /// Told after the hook had already answered.
    late: usize,
    /// The same key was there from two keyboards.
    doubtful: usize,
    /// Raw input before the one that matched, which matched nothing.
    skipped: usize,
    /// Microseconds.
    slowest: u128,
    total: u128,
    devices: BTreeMap<String, usize>,
}

#[derive(Default)]
struct State {
    window: HWND,
    raws: VecDeque<Raw>,
    missed: Vec<(u16, bool, Instant)>,
    names: BTreeMap<isize, String>,
    /// 0: every key held, in our window. 1: waiting for the other keyboard. 2: only its keys held, everywhere.
    part: usize,
    counts: [Count; 3],
    usual: String,
    other: String,
    held: usize,
    passed: usize,
}

thread_local!(static STATE: RefCell<State> = RefCell::default());

/// The maker and model, without the serial number there may be in the rest.
fn name(device: isize) -> String {
    let mut text = [0u16; 512];
    let mut size = text.len() as u32;
    let got = unsafe { GetRawInputDeviceInfoW(Some(HANDLE(device as _)), RIDI_DEVICENAME, Some(text.as_mut_ptr() as _), &mut size) };
    let text = String::from_utf16_lossy(&text[..if got == u32::MAX { 0 } else { got as usize }]).to_uppercase();
    match text.find("VID_") {
        Some(i) => text[i..].chars().take(17).collect(),
        None => "no number".into(),
    }
}

fn take_raw(lp: LPARAM) {
    let (mut raw, mut size) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
    let got = unsafe { GetRawInputData(HRAWINPUT(lp.0 as _), RID_INPUT, Some(&mut raw as *mut _ as _), &mut size, size_of::<RAWINPUTHEADER>() as u32) };
    if got == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD.0 || raw.header.hDevice.0.is_null() {
        return;
    }
    let key = unsafe { raw.data.keyboard };
    // Part of a longer sequence, which the hook does not see.
    if key.VKey == 0xFF {
        return;
    }
    let (code, up) = (key.MakeCode & 0xFF, key.Flags & RI_KEY_BREAK as u16 != 0);
    STATE.with_borrow_mut(|s| {
        let part = s.part;
        if let Some(i) = s.missed.iter().position(|m| m.0 == code && m.1 == up) {
            let m = s.missed.remove(i);
            if m.2.elapsed() < Duration::from_secs(1) {
                s.counts[part].late += 1;
                return;
            }
        }
        s.raws.push_back(Raw { device: raw.header.hDevice.0 as isize, code, up, at: Instant::now() });
    });
}

fn drain(window: HWND) {
    let mut m = MSG::default();
    while unsafe { PeekMessageW(&mut m, Some(window), WM_INPUT, WM_INPUT, PM_REMOVE) }.as_bool() {
        unsafe { DispatchMessageW(&m) };
    }
}

/// The keyboard of this key, if raw input has told.
fn find(code: u16, up: bool) -> Option<isize> {
    STATE.with_borrow_mut(|s| {
        s.raws.retain(|r| r.at.elapsed() < Duration::from_secs(1));
        let i = s.raws.iter().position(|r| r.code == code && r.up == up)?;
        let device = s.raws[i].device;
        let doubtful = s.raws.iter().any(|r| r.code == code && r.up == up && r.device != device);
        let c = &mut s.counts[s.part];
        c.doubtful += doubtful as usize;
        c.skipped += i;
        s.raws.drain(..=i);
        Some(device)
    })
}

unsafe extern "system" fn hook(n: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let key = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
    let (window, part) = STATE.with_borrow(|s| (s.window, s.part));
    if n < 0 || key.flags.contains(LLKHF_INJECTED) || (part < 2 && unsafe { GetForegroundWindow() } != window) {
        return unsafe { CallNextHookEx(None, n, wp, lp) };
    }
    let (code, up, start) = (key.scanCode as u16 & 0xFF, key.flags.contains(LLKHF_UP), Instant::now());
    drain(window);
    let mut device = find(code, up);
    let at_once = device.is_some();
    while device.is_none() && start.elapsed() < WAIT {
        unsafe { MsgWaitForMultipleObjects(None, false, 1, QS_RAWINPUT) };
        drain(window);
        device = find(code, up);
    }
    let took = start.elapsed().as_micros();
    let hold = STATE.with_borrow_mut(|s| {
        let named = device.map(|d| s.names.entry(d).or_insert_with(|| name(d)).clone());
        let c = &mut s.counts[part];
        c.events += 1;
        c.total += took;
        c.slowest = c.slowest.max(took);
        match (&named, at_once) {
            (Some(_), true) => c.at_once += 1,
            (Some(_), false) => c.waited += 1,
            _ => {
                c.never += 1;
                s.missed.push((code, up, Instant::now()));
            }
        }
        if let Some(d) = &named {
            *c.devices.entry(d.clone()).or_default() += 1;
        }
        match part {
            0 => {
                if c.events >= FIRST && up {
                    s.usual = s.counts[0].devices.iter().max_by_key(|d| d.1).map(|d| d.0.clone()).unwrap_or_default();
                    s.part = 1;
                }
                true
            }
            1 => {
                if let Some(d) = named.filter(|d| *d != s.usual && up) {
                    s.other = d;
                    s.part = 2;
                }
                true
            }
            _ => {
                let hold = named.is_some_and(|d| d == s.other);
                if hold { s.held += 1 } else { s.passed += 1 }
                // A release does nothing by itself, and one held back could leave a key down.
                hold && !up
            }
        }
    });
    if hold { LRESULT(1) } else { unsafe { CallNextHookEx(None, n, wp, lp) } }
}

fn report(s: &State) -> String {
    let mut t = format!("usual: {}\r\nother: {}\r\nheld: {}  passed: {}\r\n", s.usual, s.other, s.held, s.passed);
    for (i, c) in s.counts.iter().enumerate() {
        t += &format!(
            "part {i}: events {} | at once {} | waited {} | never {} | late {} | doubtful {} | skipped {} | mean {} us | slowest {} us | {:?}\r\n",
            c.events, c.at_once, c.waited, c.never, c.late, c.doubtful, c.skipped, c.total / c.events.max(1) as u128, c.slowest, c.devices
        );
    }
    t
}

fn words(s: &State) -> String {
    match s.part {
        0 => format!("Paso 1 de 3\n\nCon esta ventana delante, pulsa teclas normales en tu teclado de siempre.\nNo hacen nada: solo se cuentan.\n\n{} de {FIRST}", s.counts[0].events),
        1 => "Paso 2 de 3\n\nConecta el otro teclado, espera unos segundos y pulsa en él una tecla cualquiera.\n\nSi hoy no tienes otro teclado, cierra la ventana: el paso 1 ya sirve.".into(),
        _ => format!(
            "Paso 3 de 3\n\nAbre el Bloc de notas y escribe un rato con los dos teclados, también a la vez.\nEl segundo no debe escribir nada; el tuyo, todo.\nCuando acabes, cierra esta ventana.\n\nFrenadas del segundo: {}\nTeclas que han pasado: {}\nSin saber de qué teclado: {}",
            s.held, s.passed, s.counts[2].never
        ),
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_INPUT => take_raw(lp),
            WM_TIMER => _ = InvalidateRect(Some(h), None, true),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let scale = GetDpiForWindow(h) as i32;
                let font = CreateFontW(-scale * 15 / 72, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
                let old = SelectObject(dc, font.into());
                let mut r = RECT::default();
                _ = GetClientRect(h, &mut r);
                _ = InflateRect(&mut r, -scale / 4, -scale / 4);
                let mut text: Vec<u16> = STATE.with_borrow(words).encode_utf16().collect();
                DrawTextW(dc, &mut text, &mut r, DT_WORDBREAK | DT_NOPREFIX);
                SelectObject(dc, old);
                _ = DeleteObject(font.into());
                _ = EndPaint(h, &p);
                return LRESULT(0);
            }
            WM_DESTROY => {
                let file = std::env::current_exe().unwrap_or_default().with_extension("txt");
                _ = std::fs::write(file, STATE.with_borrow(report));
                PostQuitMessage(0);
            }
            _ => {}
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let me = GetModuleHandleW(None)?;
        let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: w!("ToysRust.TwoKeyboards"), hCursor: LoadCursorW(None, IDC_ARROW)?, hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as _), ..Default::default() };
        RegisterClassW(&class);
        let s = GetDpiForSystem() as i32;
        let h = CreateWindowExW(WS_EX_TOPMOST, class.lpszClassName, w!("Prueba de dos teclados"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, CW_USEDEFAULT, CW_USEDEFAULT, s * 8, s * 5, None, None, Some(me.into()), None)?;
        STATE.with_borrow_mut(|st| st.window = h);
        RegisterRawInputDevices(&[RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: h }], size_of::<RAWINPUTDEVICE>() as u32)?;
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), Some(me.into()), 0)?;
        SetTimer(Some(h), 1, 200, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        UnhookWindowsHookEx(hook)
    }
}
