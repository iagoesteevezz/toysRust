//! ToysRust's File Explorer add-ons: the DLL that Windows loads for preview handlers and thumbnail
//! providers. It is registered per user by ToysRust while each switch is on.
mod formats;
#[path = "../../src/explorer_ids.rs"]
#[allow(dead_code)] // The names and file types are for who registers them.
mod ids;
#[path = "../../src/portable.rs"]
#[allow(dead_code)] // Turning it on is the program's.
mod portable;
mod preview;
mod settings;
mod thumbnail;
mod view;
/// What it shares with Peek.
#[path = "../../src/peek"]
mod peek {
    #![allow(dead_code)]
    pub mod highlight;
    pub mod kind;
    pub mod markdown;
    pub mod raster;
}

use ids::{HANDLERS, Handler};
use settings::Settings;
use std::{cell::RefCell, ffi::c_void, io::Read, sync::atomic::{AtomicUsize, Ordering}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Com::*,
        UI::Shell::{IThumbnailProvider, IThumbnailProvider_Impl, PropertiesSystem::*, WTS_ALPHATYPE, WTSAT_ARGB},
    },
    core::*,
};

/// Objects alive; the DLL stays loaded while there are any.
static LIVE: AtomicUsize = AtomicUsize::new(0);

/// Counted in every object of the DLL.
struct Alive;

impl Alive {
    fn new() -> Alive {
        LIVE.fetch_add(1, Ordering::SeqCst);
        Alive
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A COM stream read as any other.
struct Stream(IStream);

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let mut got = 0;
        let asked = buffer.len().min(1 << 20) as u32;
        unsafe { self.0.Read(buffer.as_mut_ptr() as *mut c_void, asked, Some(&mut got)) }.ok().map_err(std::io::Error::other)?;
        Ok(got.min(asked) as usize)
    }
}

#[implement(IThumbnailProvider, IInitializeWithStream, Agile = false)]
struct Thumbnail {
    handler: &'static Handler,
    stream: RefCell<Option<IStream>>,
    _alive: Alive,
}

// Registered as "Apartment" and not agile: COM brings every call to the thread that made the object.
unsafe impl Send for Thumbnail {}
unsafe impl Sync for Thumbnail {}

impl IInitializeWithStream_Impl for Thumbnail_Impl {
    fn Initialize(&self, stream: Ref<IStream>, _: u32) -> Result<()> {
        *self.stream.borrow_mut() = Some(stream.ok()?.clone());
        Ok(())
    }
}

/// A bitmap Explorer can keep: 32 bits with premultiplied alpha, top down.
fn bitmap(picture: &peek::raster::Pixels) -> Result<HBITMAP> {
    let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: picture.width as i32, biHeight: -(picture.height as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
    let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let made = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }?;
    unsafe { std::ptr::copy_nonoverlapping(picture.data.as_ptr(), bits as *mut u8, picture.data.len()) };
    Ok(made)
}

impl IThumbnailProvider_Impl for Thumbnail_Impl {
    fn GetThumbnail(&self, cx: u32, out: *mut HBITMAP, alpha: *mut WTS_ALPHATYPE) -> Result<()> {
        if out.is_null() || alpha.is_null() {
            return Err(E_POINTER.into());
        }
        let stream = self.stream.borrow().clone().ok_or_else(|| Error::from(E_UNEXPECTED))?;
        // It may have been read already.
        let _ = unsafe { stream.Seek(0, STREAM_SEEK_SET, None) };
        let picture = thumbnail::make(self.handler.what, Stream(stream), cx, &Settings::load())?;
        unsafe {
            *out = bitmap(&picture)?;
            *alpha = WTSAT_ARGB;
        }
        Ok(())
    }
}

#[implement(IClassFactory)]
struct Factory {
    handler: &'static Handler,
    _alive: Alive,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, iid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let object: IUnknown = if self.handler.thumbnail {
            Thumbnail { handler: self.handler, stream: RefCell::new(None), _alive: Alive::new() }.into()
        } else {
            preview::Preview::new(self.handler.what).into()
        };
        unsafe { object.query(iid, out) }.ok()
    }

    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            LIVE.fetch_add(1, Ordering::SeqCst);
        } else {
            LIVE.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

/// # Safety
/// The pointers are as COM passes them.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    unsafe {
        if clsid.is_null() || iid.is_null() || out.is_null() {
            return E_POINTER;
        }
        *out = std::ptr::null_mut();
        let Some(handler) = HANDLERS.iter().find(|h| GUID::from_u128(h.clsid) == *clsid) else { return CLASS_E_CLASSNOTAVAILABLE };
        let factory: IClassFactory = Factory { handler, _alive: Alive::new() }.into();
        factory.query(iid, out)
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    // A registered window class points into the DLL, so it stays once it has shown a preview.
    if LIVE.load(Ordering::SeqCst) == 0 && !preview::registered() { S_OK } else { S_FALSE }
}

#[cfg(test)]
mod tests;
