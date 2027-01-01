//! Drawing: a page records a list of commands (`Scene`) and `Renderer` replays it with Direct2D. The list
//! does not depend on the graphics device, so losing the device only means building another one.
use crate::settings::Argb;
use std::{collections::HashMap, rc::Rc};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectComposition::*, DirectWrite::*, Dxgi::{Common::*, *}},
        System::LibraryLoader::*,
    },
    core::*,
};
use windows_numerics::{Matrix3x2, Vector2};

/// In device-independent pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.
    }
    pub fn has(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn inset(&self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, (self.w - 2. * dx).max(0.), (self.h - 2. * dy).max(0.))
    }
    pub fn intersect(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        rect(x, y, (self.right().min(o.right()) - x).max(0.), (self.bottom().min(o.bottom()) - y).max(0.))
    }
    /// The smallest that holds both. An empty one adds nothing.
    pub fn union(&self, o: &Rect) -> Rect {
        if self.is_empty() || o.is_empty() {
            return if self.is_empty() { *o } else { *self };
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        rect(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }
    /// Where it is in a mirror that swaps 0 and `axis`.
    pub fn mirror(&self, axis: f32) -> Rect {
        rect(axis - self.x - self.w, self.y, self.w, self.h)
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0. || self.h <= 0.
    }
}

impl Argb {
    pub const fn rgb(v: u32) -> Self {
        Self { a: 255, r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8 }
    }
    pub fn alpha(self, a: f32) -> Self {
        Self { a: (self.a as f32 * a.clamp(0., 1.)).round() as u8, ..self }
    }
    pub fn solid(self) -> Self {
        Self { a: 255, ..self }
    }
    /// `t` of the way from here to `to`.
    pub fn mix(self, to: Self, t: f32) -> Self {
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0., 1.)).round() as u8;
        Self { a: f(self.a, to.a), r: f(self.r, to.r), g: f(self.g, to.g), b: f(self.b, to.b) }
    }
    /// 0 (black) to 1 (white), as the eye sees it.
    pub fn luminance(self) -> f32 {
        let f = |c: u8| (c as f32 / 255.).powf(2.2);
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub(crate) fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.r as f32 / 255., g: self.g as f32 / 255., b: self.b as f32 / 255., a: self.a as f32 / 255. }
    }
}

// ---- text ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Text,
    Display,
    Mono,
    Icon,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wrap {
    No,
    /// One line, cut with an ellipsis.
    Ellipsis,
    Words,
    /// Also inside words, as an editor does.
    Anywhere,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub font: Font,
    pub size: f32,
    pub weight: i32,
    pub wrap: Wrap,
}

pub const BODY: Style = Style { font: Font::Text, size: 14., weight: 400, wrap: Wrap::Ellipsis };
pub const STRONG: Style = Style { weight: 600, ..BODY };
pub const CAPTION: Style = Style { size: 12., ..BODY };
pub const HEADING: Style = Style { size: 14., weight: 600, ..BODY };
pub const TITLE: Style = Style { font: Font::Display, size: 22., weight: 600, wrap: Wrap::Ellipsis };
pub const MONO: Style = Style { font: Font::Mono, ..BODY };

impl Style {
    pub const fn wrap(self, wrap: Wrap) -> Self {
        Self { wrap, ..self }
    }
    /// The size it is drawn at: text grows with Windows' "Text size", icons do not.
    pub fn px(&self) -> f32 {
        if self.font == Font::Icon { self.size } else { self.size * text_scale() }
    }
    pub fn line(&self) -> f32 {
        if self.font == Font::Icon { self.size } else { (self.px() * 1.4).round() }
    }
}

/// The size chosen in ToysRust or, without one, Windows' "Text size" (Accessibility > Text size), from 1 to 2.25.
/// `TOYSRUST_TEXT_SCALE` overrides the latter, for tests.
pub fn text_scale() -> f32 {
    if let Some(s) = crate::prefs::text_size() {
        return s;
    }
    static SCALE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| {
        if let Some(s) = std::env::var("TOYSRUST_TEXT_SCALE").ok().and_then(|s| s.parse::<f32>().ok()) {
            return s.clamp(1., 2.25);
        }
        use windows::Win32::System::Registry::*;
        let (mut v, mut n) = (100u32, 4u32);
        let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Accessibility"), w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)) };
        (v as f32 / 100.).clamp(1., 2.25)
    })
}

pub struct Layout {
    pub raw: IDWriteTextLayout,
    pub w: f32,
    pub h: f32,
    /// The text did not fit and was cut.
    pub cut: bool,
}

/// Lays out text and remembers the results for as long as they keep being used.
pub struct TextEngine {
    dwrite: IDWriteFactory,
    fonts: [HSTRING; 4],
    cache: HashMap<u64, (Rc<Layout>, u32)>,
    formats: HashMap<u64, IDWriteTextFormat>,
    frame: u32,
}

/// Whether a text has letters that are read from right to left.
pub fn has_rtl(text: &[u16]) -> bool {
    text.iter().any(|c| matches!(c, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFC))
}

fn hash(v: impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// These libraries are loaded by name so that the resident process, which shares this executable but
/// never opens a window of this kind, does not map them.
pub(crate) fn import<F: Copy>(dll: PCWSTR, name: PCSTR) -> Result<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    unsafe {
        let lib = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let f = GetProcAddress(lib, name).ok_or_else(Error::from_thread)?;
        Ok(std::mem::transmute_copy(&f))
    }
}

impl TextEngine {
    pub fn new() -> Result<Self> {
        type Create = unsafe extern "system" fn(DWRITE_FACTORY_TYPE, *const GUID, *mut *mut std::ffi::c_void) -> HRESULT;
        let dwrite: IDWriteFactory = unsafe {
            let mut p = std::ptr::null_mut();
            import::<Create>(w!("dwrite.dll"), s!("DWriteCreateFactory"))?(DWRITE_FACTORY_TYPE_SHARED, &IDWriteFactory::IID, &mut p).ok()?;
            IDWriteFactory::from_raw(p)
        };
        let mut all = None;
        unsafe { dwrite.GetSystemFontCollection(&mut all, false) }?;
        // Windows 10 lacks the newer fonts.
        let first = |names: &[&str]| {
            let found = names.iter().find(|n| {
                let (mut i, mut ok) = (0, BOOL(0));
                all.as_ref().is_some_and(|c| unsafe { c.FindFamilyName(&HSTRING::from(**n), &mut i, &mut ok) }.is_ok()) && ok.as_bool()
            });
            HSTRING::from(*found.unwrap_or(&names[names.len() - 1]))
        };
        let fonts = [
            first(&["Segoe UI Variable Text", "Segoe UI"]),
            first(&["Segoe UI Variable Display", "Segoe UI"]),
            first(&["Cascadia Mono", "Consolas"]),
            first(&[crate::win::icon_font(), "Segoe MDL2 Assets"]),
        ];
        Ok(Self { dwrite, fonts, cache: HashMap::new(), formats: HashMap::new(), frame: 0 })
    }

    fn format(&mut self, st: Style) -> Result<IDWriteTextFormat> {
        // With the language, DirectWrite picks the Chinese, Japanese or Korean shape of a shared character.
        let tag = crate::lang::tag(crate::lang::current());
        let key = hash((st.font, st.px().to_bits(), st.weight, st.wrap, tag));
        if let Some(f) = self.formats.get(&key) {
            return Ok(f.clone());
        }
        let f = unsafe {
            let f = self.dwrite.CreateTextFormat(&self.fonts[st.font as usize], None, DWRITE_FONT_WEIGHT(st.weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, st.px(), &HSTRING::from(tag))?;
            f.SetWordWrapping(match st.wrap {
                Wrap::Words => DWRITE_WORD_WRAPPING_WRAP,
                Wrap::Anywhere => DWRITE_WORD_WRAPPING_EMERGENCY_BREAK,
                _ => DWRITE_WORD_WRAPPING_NO_WRAP,
            })?;
            if st.font != Font::Icon {
                // Puts the middle of the capitals in the middle of the line.
                f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, st.line(), st.line() / 2. + st.px() * 0.35)?;
            }
            if st.wrap == Wrap::Ellipsis {
                let sign = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &sign)?;
            }
            f
        };
        self.formats.insert(key, f.clone());
        Ok(f)
    }

    pub fn factory(&self) -> &IDWriteFactory {
        &self.dwrite
    }

    pub fn layout16(&mut self, text: &[u16], st: Style, max_w: f32) -> Rc<Layout> {
        self.rich(text, &[], st, max_w)
    }
    /// The same with semibold runs, each a (start, length) in UTF-16.
    pub fn rich(&mut self, text: &[u16], bold: &[(u32, u32)], st: Style, max_w: f32) -> Rc<Layout> {
        let max_w = max_w.max(1.);
        let rtl = crate::lang::rtl() && has_rtl(text);
        let key = hash((text, bold, st.font, st.px().to_bits(), st.weight, st.wrap, max_w.to_bits(), crate::lang::tag(crate::lang::current())));
        if let Some((l, used)) = self.cache.get_mut(&key) {
            *used = self.frame;
            return l.clone();
        }
        let build = |me: &mut Self| -> Result<Layout> {
            let format = me.format(st)?;
            unsafe {
                let raw = me.dwrite.CreateTextLayout(text, &format, max_w, 100_000.)?;
                for &(start, length) in bold {
                    raw.SetFontWeight(DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_RANGE { startPosition: start, length })?;
                }
                if rtl {
                    raw.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
                }
                let mut m = DWRITE_TEXT_METRICS::default();
                raw.GetMetrics(&mut m)?;
                let mut cut = false;
                if st.wrap == Wrap::Ellipsis {
                    let (mut n, mut line) = (0, [DWRITE_LINE_METRICS::default(); 1]);
                    let _ = raw.GetLineMetrics(Some(&mut line), &mut n);
                    cut = line[0].isTrimmed.as_bool();
                }
                // Rounded up so that asking again for exactly this width fits.
                let mut w = m.widthIncludingTrailingWhitespace.min(max_w).ceil();
                if rtl {
                    // These lines start at the right end of the layout, so it is made as wide as they are.
                    if cut { w = max_w } else { raw.SetMaxWidth(w)? }
                }
                Ok(Layout { w, h: m.height, raw, cut })
            }
        };
        let l = Rc::new(build(self).expect("DirectWrite lays out any text"));
        self.cache.insert(key, (l.clone(), self.frame));
        l
    }
    pub fn layout(&mut self, text: &str, st: Style, max_w: f32) -> Rc<Layout> {
        self.layout16(&text.encode_utf16().collect::<Vec<_>>(), st, max_w)
    }
    /// Forgets texts that have not been used for a while.
    pub fn next_frame(&mut self) {
        self.frame += 1;
        if self.frame.is_multiple_of(240) {
            let now = self.frame;
            self.cache.retain(|_, (_, used)| now - *used < 240);
        }
    }
}

// ---- scene -----------------------------------------------------------------

#[derive(Clone)]
pub struct Image {
    /// Width and height in pixels.
    pub size: (u32, u32),
    /// Premultiplied ARGB.
    pub pixels: Rc<Vec<u32>>,
}

pub type Draw = Rc<dyn Fn(&ID2D1DeviceContext) -> Result<()>>;

#[derive(Clone)]
pub enum Cmd {
    Fill { r: Rect, radius: f32, c: Argb },
    Stroke { r: Rect, radius: f32, c: Argb, w: f32 },
    Gradient { r: Rect, radius: f32, from: Argb, to: Argb, down: bool },
    Line { a: (f32, f32), b: (f32, f32), c: Argb, w: f32 },
    Text { x: f32, y: f32, l: Rc<Layout>, c: Argb },
    Image { r: Rect, image: Image },
    Clip(Rect),
    Unclip,
    /// Drawing of its own that the toolkit knows nothing about. It stays within `r`, and one with the same `key`
    /// is the same drawing; without a key nothing is known of either.
    Custom { r: Rect, key: Option<u64>, draw: Draw },
}

impl Cmd {
    /// Moves it to where it is in a mirror that swaps 0 and `axis`. Texts, pictures and drawings are not turned around.
    pub fn mirror(&mut self, axis: f32) {
        match self {
            Cmd::Fill { r, .. } | Cmd::Stroke { r, .. } | Cmd::Image { r, .. } | Cmd::Clip(r) => *r = r.mirror(axis),
            Cmd::Gradient { r, from, to, down, .. } => {
                *r = r.mirror(axis);
                if !*down {
                    std::mem::swap(from, to);
                }
            }
            Cmd::Line { a, b, .. } => (a.0, b.0) = (axis - a.0, axis - b.0),
            Cmd::Text { x, l, .. } => *x = axis - *x - l.w,
            Cmd::Unclip => {}
            Cmd::Custom { r, draw, .. } => {
                let to = r.mirror(axis);
                let (dx, inner) = (to.x - r.x, draw.clone());
                *r = to;
                *draw = Rc::new(move |ctx| unsafe {
                    let mut before = Matrix3x2::default();
                    ctx.GetTransform(&mut before);
                    ctx.SetTransform(&(Matrix3x2::translation(dx, 0.) * before));
                    let done = inner(ctx);
                    ctx.SetTransform(&before);
                    done
                });
            }
        }
    }
    /// Where it may leave paint. None if it is not known.
    fn bounds(&self) -> Option<Rect> {
        match self {
            Cmd::Fill { r, .. } | Cmd::Stroke { r, .. } | Cmd::Gradient { r, .. } | Cmd::Image { r, .. } | Cmd::Custom { r, key: Some(_), .. } => Some(r.inset(-1., -1.)),
            Cmd::Line { a, b, w, .. } => Some(rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()).inset(-w - 1., -w - 1.)),
            // Some letters stick out of their line.
            Cmd::Text { x, y, l, .. } => Some(rect(*x, *y, l.w, l.h).inset(-8., -4.)),
            Cmd::Clip(_) | Cmd::Unclip | Cmd::Custom { .. } => None,
        }
    }
    fn same(&self, other: &Cmd) -> bool {
        match (self, other) {
            (Cmd::Fill { r, radius, c }, Cmd::Fill { r: r2, radius: d2, c: c2 }) => (r, radius, c) == (r2, d2, c2),
            (Cmd::Stroke { r, radius, c, w }, Cmd::Stroke { r: r2, radius: d2, c: c2, w: w2 }) => (r, radius, c, w) == (r2, d2, c2, w2),
            (Cmd::Gradient { r, radius, from, to, down }, Cmd::Gradient { r: r2, radius: d2, from: f2, to: t2, down: n2 }) => (r, radius, from, to, down) == (r2, d2, f2, t2, n2),
            (Cmd::Line { a, b, c, w }, Cmd::Line { a: a2, b: b2, c: c2, w: w2 }) => (a, b, c, w) == (a2, b2, c2, w2),
            (Cmd::Text { x, y, l, c }, Cmd::Text { x: x2, y: y2, l: l2, c: c2 }) => (x, y, c) == (x2, y2, c2) && Rc::ptr_eq(l, l2),
            (Cmd::Image { r, image }, Cmd::Image { r: r2, image: i2 }) => r == r2 && image.size == i2.size && Rc::ptr_eq(&image.pixels, &i2.pixels),
            (Cmd::Clip(r), Cmd::Clip(r2)) => r == r2,
            (Cmd::Unclip, Cmd::Unclip) => true,
            (Cmd::Custom { r, key: Some(k), .. }, Cmd::Custom { r: r2, key: Some(k2), .. }) => (r, k) == (r2, k2),
            _ => false,
        }
    }
}

/// The part of the window where two drawings differ. None if it may be all of it.
fn difference(old: &[Vec<Cmd>], new: &[Vec<Cmd>]) -> Option<Rect> {
    let mut all = Rect::default();
    if old.len() != new.len() {
        return None;
    }
    for (a, b) in old.iter().zip(new) {
        let start = a.iter().zip(b).take_while(|(a, b)| a.same(b)).count();
        let (a, b) = (&a[start..], &b[start..]);
        let end = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a.same(b)).count();
        let (a, b) = (&a[..a.len() - end], &b[..b.len() - end]);
        let alike = a.len() == b.len();
        for (i, cmd) in a.iter().enumerate().chain(b.iter().enumerate()) {
            if !(alike && a[i].same(&b[i])) {
                all = all.union(&cmd.bounds()?);
            }
        }
    }
    Some(all)
}

// ---- devices ---------------------------------------------------------------

enum Target {
    Window { swap: IDXGISwapChain1, _comp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual) },
    Bitmap(ID2D1Bitmap1),
}

pub struct Renderer {
    ctx: ID2D1DeviceContext,
    target: Target,
    size: (u32, u32),
    /// What is on screen, with its background and scale, and where it differs from what was before.
    /// None when nothing drawn before can be kept.
    shown: Option<(Vec<Vec<Cmd>>, Argb, f32)>,
    changed: Option<Rect>,
}

fn bitmap_props(options: D2D1_BITMAP_OPTIONS, alpha: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha }, dpiX: 96., dpiY: 96., bitmapOptions: options, ..Default::default() }
}

fn create_device(kinds: &[D3D_DRIVER_TYPE]) -> Result<(ID2D1DeviceContext, IDXGIDevice)> {
    type Create = unsafe extern "system" fn(*mut std::ffi::c_void, D3D_DRIVER_TYPE, HMODULE, D3D11_CREATE_DEVICE_FLAG, *const D3D_FEATURE_LEVEL, u32, u32, *mut Option<ID3D11Device>, *mut D3D_FEATURE_LEVEL, *mut Option<ID3D11DeviceContext>) -> HRESULT;
    type CreateD2d = unsafe extern "system" fn(*mut std::ffi::c_void, *const D2D1_CREATION_PROPERTIES, *mut Option<ID2D1Device>) -> HRESULT;
    let create = import::<Create>(w!("d3d11.dll"), s!("D3D11CreateDevice"))?;
    let mut device = None;
    let mut last = Ok(());
    for kind in kinds {
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED;
        last = unsafe { create(std::ptr::null_mut(), *kind, HMODULE::default(), flags, std::ptr::null(), 0, D3D11_SDK_VERSION, &mut device, std::ptr::null_mut(), std::ptr::null_mut()) }.ok();
        if last.is_ok() {
            break;
        }
    }
    last?;
    let dxgi: IDXGIDevice = device.ok_or(E_FAIL)?.cast()?;
    let mut d2d = None;
    unsafe {
        import::<CreateD2d>(w!("d2d1.dll"), s!("D2D1CreateDevice"))?(dxgi.as_raw(), std::ptr::null(), &mut d2d).ok()?;
        let ctx = d2d.ok_or(E_FAIL)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        Ok((ctx, dxgi))
    }
}

impl Renderer {
    /// The Windows backdrop shows where nothing opaque is drawn.
    pub fn for_window(hwnd: HWND, size: (u32, u32)) -> Result<Self> {
        // Software first: these windows draw little and rarely, and a GPU driver costs tens of megabytes.
        Self::with(hwnd, size, &[D3D_DRIVER_TYPE_WARP, D3D_DRIVER_TYPE_HARDWARE])
    }

    /// The same for pictures of a whole screen that move: the graphics card first.
    pub fn for_screen(hwnd: HWND, size: (u32, u32)) -> Result<Self> {
        Self::with(hwnd, size, &[D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP])
    }

    fn with(hwnd: HWND, size: (u32, u32), kinds: &[D3D_DRIVER_TYPE]) -> Result<Self> {
        let (ctx, dxgi) = create_device(kinds)?;
        type Create = unsafe extern "system" fn(*mut std::ffi::c_void, *const GUID, *mut *mut std::ffi::c_void) -> HRESULT;
        unsafe {
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0.max(1),
                Height: size.1.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = factory.CreateSwapChainForComposition(&dxgi, &desc, None)?;
            let mut p = std::ptr::null_mut();
            import::<Create>(w!("dcomp.dll"), s!("DCompositionCreateDevice"))?(dxgi.as_raw(), &IDCompositionDevice::IID, &mut p).ok()?;
            let comp = IDCompositionDevice::from_raw(p);
            let target = comp.CreateTargetForHwnd(hwnd, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            comp.Commit()?;
            let mut me = Self { ctx, target: Target::Window { swap, _comp: (comp, target, visual) }, size, shown: None, changed: None };
            me.bind()?;
            Ok(me)
        }
    }

    /// Draws to memory, to look at a page without showing it.
    pub fn offscreen(size: (u32, u32)) -> Result<Self> {
        let (ctx, _) = create_device(&[D3D_DRIVER_TYPE_WARP])?;
        let bitmap = unsafe { ctx.CreateBitmap(D2D_SIZE_U { width: size.0, height: size.1 }, None, 0, &bitmap_props(D2D1_BITMAP_OPTIONS_TARGET, D2D1_ALPHA_MODE_PREMULTIPLIED)) }?;
        unsafe { ctx.SetTarget(&bitmap) };
        Ok(Self { ctx, target: Target::Bitmap(bitmap), size, shown: None, changed: None })
    }

    fn bind(&mut self) -> Result<()> {
        let Target::Window { swap, .. } = &self.target else { return Ok(()) };
        unsafe {
            let surface: IDXGISurface = swap.GetBuffer(0)?;
            let bitmap = self.ctx.CreateBitmapFromDxgiSurface(&surface, Some(&bitmap_props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_ALPHA_MODE_PREMULTIPLIED)))?;
            self.ctx.SetTarget(&bitmap);
        }
        Ok(())
    }

    pub fn resize(&mut self, size: (u32, u32)) -> Result<()> {
        if self.size == size || size.0 == 0 || size.1 == 0 {
            return Ok(());
        }
        self.size = size;
        self.shown = None;
        if let Target::Window { swap, .. } = &self.target {
            unsafe {
                self.ctx.SetTarget(None::<&ID2D1Image>);
                swap.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            }
        }
        self.bind()
    }

    /// Draws with Direct2D directly, one unit per pixel, and shows the result.
    pub fn paint(&mut self, draw: impl FnOnce(&ID2D1DeviceContext) -> Result<()>) -> Result<()> {
        self.shown = None;
        unsafe {
            self.ctx.SetDpi(96., 96.);
            self.ctx.BeginDraw();
            let drawn = draw(&self.ctx);
            self.ctx.EndDraw(None, None)?;
            drawn?;
            match &self.target {
                Target::Window { swap, .. } => swap.Present(1, DXGI_PRESENT(0)).ok(),
                Target::Bitmap(_) => Ok(()),
            }
        }
    }

    /// Draws every layer from back to front and shows the result. Only what changed is painted: the work is done
    /// by the processor, and it is as much as the pixels.
    pub fn draw(&mut self, layers: &[Vec<Cmd>], back: Argb, scale: f32) -> Result<()> {
        let changed = self.shown.take().filter(|s| (s.1, s.2) == (back, scale)).and_then(|s| difference(&s.0, layers));
        // The buffer at hand is the one of two pictures ago.
        let part = match (changed, self.changed) {
            (Some(a), Some(b)) => Some(a.union(&b)),
            _ => None,
        };
        self.changed = changed;
        let ctx = &self.ctx;
        unsafe {
            ctx.SetDpi(96. * scale, 96. * scale);
            ctx.BeginDraw();
            if let Some(r) = part {
                let (out, back) = (|v: f32| (v * scale).floor() / scale, |v: f32| (v * scale).ceil() / scale);
                ctx.PushAxisAlignedClip(&D2D_RECT_F { left: out(r.x), top: out(r.y), right: back(r.right()), bottom: back(r.bottom()) }, D2D1_ANTIALIAS_MODE_ALIASED);
            }
            if part.is_none_or(|r| !r.is_empty()) {
                ctx.Clear(Some(&back.d2d()));
                let brush = ctx.CreateSolidColorBrush(&Argb::rgb(0).d2d(), None)?;
                for cmd in layers.iter().flatten() {
                    // A pixel more, for the edges that are rounded to whole ones.
                    if let (Some(r), Some(b)) = (part, cmd.bounds())
                        && r.inset(-1., -1.).intersect(&b).is_empty()
                    {
                        continue;
                    }
                    self.replay(cmd, &brush, scale)?;
                }
            }
            if part.is_some() {
                ctx.PopAxisAlignedClip();
            }
            ctx.EndDraw(None, None)?;
            self.shown = Some((layers.to_vec(), back, scale));
            match &self.target {
                Target::Window { swap, .. } => swap.Present(1, DXGI_PRESENT(0)).ok(),
                Target::Bitmap(_) => Ok(()),
            }
        }
    }

    unsafe fn replay(&self, cmd: &Cmd, brush: &ID2D1SolidColorBrush, scale: f32) -> Result<()> {
        let ctx = &self.ctx;
        // Edges fall on whole pixels, so thin lines stay sharp at any scale.
        let px = |v: f32| (v * scale).round() / scale;
        let snap = |r: &Rect| D2D_RECT_F { left: px(r.x), top: px(r.y), right: px(r.right()), bottom: px(r.bottom()) };
        let round = |rect: D2D_RECT_F, radius: f32| D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };
        unsafe {
            match cmd {
                Cmd::Fill { r, radius, c } => {
                    brush.SetColor(&c.d2d());
                    if *radius > 0. { ctx.FillRoundedRectangle(&round(snap(r), *radius), brush) } else { ctx.FillRectangle(&snap(r), brush) }
                }
                Cmd::Stroke { r, radius, c, w } => {
                    brush.SetColor(&c.d2d());
                    let w = (w * scale).round().max(1.) / scale;
                    let (s, h) = (snap(r), w / 2.);
                    let inner = D2D_RECT_F { left: s.left + h, top: s.top + h, right: s.right - h, bottom: s.bottom - h };
                    ctx.DrawRoundedRectangle(&round(inner, (radius - h).max(0.)), brush, w, None::<&ID2D1StrokeStyle>);
                }
                Cmd::Gradient { r, radius, from, to, down } => {
                    let s = snap(r);
                    let stops = [D2D1_GRADIENT_STOP { position: 0., color: from.d2d() }, D2D1_GRADIENT_STOP { position: 1., color: to.d2d() }];
                    let stops = ctx.cast::<ID2D1RenderTarget>()?.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                    let end = if *down { Vector2 { x: s.left, y: s.bottom } } else { Vector2 { x: s.right, y: s.top } };
                    let b = ctx.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { x: s.left, y: s.top }, endPoint: end }, None, &stops)?;
                    ctx.FillRoundedRectangle(&round(s, *radius), &b);
                }
                Cmd::Line { a, b, c, w } => {
                    brush.SetColor(&c.d2d());
                    ctx.DrawLine(Vector2 { x: a.0, y: a.1 }, Vector2 { x: b.0, y: b.1 }, brush, *w, None::<&ID2D1StrokeStyle>);
                }
                Cmd::Text { x, y, l, c } => {
                    brush.SetColor(&c.d2d());
                    ctx.DrawTextLayout(Vector2 { x: px(*x), y: px(*y) }, &l.raw, brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                }
                Cmd::Image { r, image } => {
                    let size = D2D_SIZE_U { width: image.size.0, height: image.size.1 };
                    let bitmap = ctx.CreateBitmap(size, Some(image.pixels.as_ptr() as *const _), image.size.0 * 4, &bitmap_props(D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_PREMULTIPLIED))?;
                    ctx.DrawBitmap(&bitmap, Some(&snap(r)), 1., D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
                }
                Cmd::Clip(r) => ctx.PushAxisAlignedClip(&snap(r), D2D1_ANTIALIAS_MODE_ALIASED),
                Cmd::Unclip => ctx.PopAxisAlignedClip(),
                Cmd::Custom { draw, .. } => draw(ctx)?,
            }
        }
        Ok(())
    }

    /// Whether the last drawing kept something of the ones before, for tests.
    #[cfg(test)]
    pub fn partial(&self) -> bool {
        self.changed.is_some()
    }

    /// The pixels of an off-screen drawing as RGBA rows, for tests.
    pub fn pixels(&self) -> Result<Vec<u8>> {
        let Target::Bitmap(source) = &self.target else { return Err(E_NOTIMPL.into()) };
        let (w, h) = self.size;
        unsafe {
            let copy = self.ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &bitmap_props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_ALPHA_MODE_PREMULTIPLIED))?;
            copy.CopyFromBitmap(None, source, None)?;
            let map = copy.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                let row = std::slice::from_raw_parts(map.bits.add((y * map.pitch) as usize), (w * 4) as usize);
                out.extend(row.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]));
            }
            let _ = copy.Unmap();
            Ok(out)
        }
    }
}
