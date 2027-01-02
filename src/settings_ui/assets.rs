//! The icons of the utilities (PowerToys, MIT) and the pictures of their pages, which `art` draws.
//! They are decoded with WIC the first time they are drawn, so only a process with a window does it.
use crate::ui::{Ui, gfx::*};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use windows::{
    Win32::{Graphics::Imaging::*, System::Com::*},
    core::*,
};

macro_rules! files {
    ($dir:literal, $ext:literal, $($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../assets/", $dir, "/", $name, $ext)) as &[u8])),*]
    };
}

const ICONS: &[(&str, &[u8])] = files!(
    "icons", ".png", "PowerToys", "SystemTools", "WindowingAndLayouts", "InputOutput", "FileManagement", "Advanced", "AdvancedPaste", "Awake",
    "ColorPicker", "LightSwitch", "ScreenRuler", "ShortcutGuide", "TextExtractor", "AlwaysOnTop", "CropAndLock", "FancyZones", "GrabAndMove",
    "WindowHopper", "KeyboardManager", "MouseUtils", "MouseWithoutBorders", "QuickAccent", "FindMyMouse", "MouseHighlighter", "MouseCrosshairs", "CursorWrap",
    "MouseJump", "MouseButtonLock", "CursorHide", "FileLocksmith", "ImageResizer", "NewPlus", "Peek", "PowerRename", "CommandNotFound",
    "EnvironmentVariables", "Hosts", "RegistryPreview", "PowerDisplay", "ZoomIt", "Workspaces", "PowerToysRun", "FileExplorerPreview", "CmdPal", "HotCorners", "MicMute", "AudioSwitch", "ActiveWindow", "KeysOnScreen", "ReopenWindow", "DropShelf",
);

// By name and radius.
thread_local!(static DECODED: RefCell<HashMap<(&'static str, u32), Option<Image>>> = RefCell::default());

/// Premultiplied pixels of a PNG or JPEG, with corners rounded to `radius` pixels.
pub(crate) fn decode(bytes: &[u8], radius: f32) -> Result<Image> {
    unsafe {
        // Fails harmlessly if the thread has it already.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(&decoder.GetFrame(0)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        converter.GetSize(&mut w, &mut h)?;
        let mut raw = vec![0u8; (w * h * 4) as usize];
        converter.CopyPixels(std::ptr::null(), w * 4, &mut raw)?;
        let mut pixels: Vec<u32> = raw.as_chunks::<4>().0.iter().map(|p| u32::from_le_bytes(*p)).collect();
        if radius > 0. {
            for (i, p) in pixels.iter_mut().enumerate() {
                let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
                let dx = (radius - x).max(x - (w as f32 - radius)).max(0.);
                let dy = (radius - y).max(y - (h as f32 - radius)).max(0.);
                let cover = (radius + 0.5 - dx.hypot(dy)).clamp(0., 1.);
                if cover < 1. {
                    *p = u32::from_le_bytes(p.to_le_bytes().map(|c| (c as f32 * cover) as u8));
                }
            }
        }
        Ok(Image { size: (w, h), pixels: Rc::new(pixels) })
    }
}

fn load(name: &'static str, files: &[(&str, &[u8])], radius: f32) -> Option<Image> {
    DECODED.with_borrow_mut(|d| {
        d.entry((name, radius as u32))
            .or_insert_with(|| {
                let bytes = files.iter().find(|f| f.0 == name)?.1;
                decode(bytes, radius).map_err(|e| crate::app::log_err("decode a picture", Err::<(), _>(e))).ok()
            })
            .clone()
    })
}

/// A colored icon of `size`, centered at the point.
pub fn icon(ui: &mut Ui, name: &'static str, size: f32, cx: f32, cy: f32) {
    if let Some(image) = load(name, ICONS, 0.) {
        ui.image(rect(cx - size / 2., cy - size / 2., size, size), &image);
    }
}

/// Size of the pictures at the top of the pages.
pub const PICTURE: (f32, f32) = (160., 160. * 2. / 3.);

pub fn picture(ui: &mut Ui, name: &'static str, x: f32, y: f32) {
    super::art::draw(ui, name, rect(x, y, PICTURE.0, PICTURE.1), 8.);
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_icon_decodes_and_stays_small() {
        for (name, bytes) in super::ICONS {
            assert!(super::decode(bytes, 4.).is_ok(), "{name}");
        }
        assert!(super::ICONS.iter().map(|f| f.1.len()).sum::<usize>() < 100_000);
    }
}
