//! The color and the picture behind the dock.
use super::settings::Back;
use crate::{settings::Argb, ui::{gfx::Image, theme::Theme}};
use std::rc::Rc;
use windows::{Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*}, core::*};

/// The chosen color over that of the window, in the shade for a dark or a light bar: its texts stay readable.
pub fn tint(back: &Back, th: &Theme) -> Option<Argb> {
    let color = match back.mode {
        1 => th.accent,
        2 | 3 => back.color,
        _ => return None,
    };
    let strength = back.intensity as f32 / 100.;
    let (shade, much, strength) = if th.dark { (Argb::rgb(0), 0.55, strength) } else { (Argb::rgb(0xFFFFFF), 0.4, strength * 0.6) };
    (color.a > 0 && strength > 0. && !th.contrast).then(|| th.back.mix(color.solid().mix(shade, much), strength))
}

/// The picture as it is seen behind a bar of this size in pixels.
pub fn picture(back: &Back, (w, h): (u32, u32)) -> Result<Image> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromFilename(&HSTRING::from(back.image.as_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(&decoder.GetFrame(0)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let mut source: IWICBitmapSource = converter.cast()?;
        let (mut iw, mut ih) = (0, 0);
        source.GetSize(&mut iw, &mut ih)?;
        if !back.stretch {
            // The middle of it, with the shape of the bar.
            let k = (iw as f64 / w as f64).min(ih as f64 / h as f64);
            let (cw, ch) = (((w as f64 * k) as u32).clamp(1, iw), ((h as f64 * k) as u32).clamp(1, ih));
            let clipper = factory.CreateBitmapClipper()?;
            clipper.Initialize(&source, &WICRect { X: ((iw - cw) / 2) as i32, Y: ((ih - ch) / 2) as i32, Width: cw as i32, Height: ch as i32 })?;
            source = clipper.cast()?;
        }
        let scaled = |source: &IWICBitmapSource, w: u32, h: u32, how| -> Result<IWICBitmapSource> {
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(source, w.max(1), h.max(1), how)?;
            scaler.cast()
        };
        // Made small and large again, its detail is gone.
        if back.blur > 0 {
            let by = 1 + back.blur as u32;
            source = scaled(&source, w / by, h / by, WICBitmapInterpolationModeFant)?;
        }
        source = scaled(&source, w, h, if back.blur > 0 { WICBitmapInterpolationModeCubic } else { WICBitmapInterpolationModeFant })?;
        let mut raw = vec![0u8; w as usize * h as usize * 4];
        source.CopyPixels(std::ptr::null(), w * 4, &mut raw)?;
        let (light, opacity) = (back.brightness as f32 / 100., back.opacity as f32 / 100.);
        let pixels = raw.as_chunks::<4>().0.iter().map(|p| {
            let a = p[3] as f32;
            let c = |v: u8| ((if light < 0. { v as f32 * (1. + light) } else { v as f32 + (a - v as f32) * light }) * opacity).round() as u8;
            u32::from_le_bytes([c(p[0]), c(p[1]), c(p[2]), (a * opacity).round() as u8])
        }).collect();
        Ok(Image { size: (w, h), pixels: Rc::new(pixels) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::Theme;

    #[test]
    fn a_picture_fills_the_bar_as_it_was_asked() {
        // 1 pixel wide and 3 high: red, green and blue, from the bottom.
        let mut bmp = b"BM\x42\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x03\0\0\0\x01\0\x18\0".to_vec();
        bmp.resize(54, 0);
        bmp.extend([0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0]);
        let path = std::env::temp_dir().join(format!("toysrust-back-{}.bmp", std::process::id()));
        std::fs::write(&path, bmp).unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let back = Back { mode: 3, image: path.to_string_lossy().into(), opacity: 100, ..Default::default() };
        let at = |back: &Back, w, h| picture(back, (w, h)).unwrap().pixels.iter().map(|p| format!("{p:08X}")).collect::<Vec<_>>();
        // The middle, or all of it.
        assert_eq!(at(&back, 2, 2), ["FF00FF00"; 4]);
        assert_eq!(at(&Back { stretch: true, ..back.clone() }, 1, 3), ["FF0000FF", "FF00FF00", "FFFF0000"]);
        assert_eq!(at(&Back { brightness: -100, opacity: 0, ..back.clone() }, 1, 1), ["00000000"]);
        assert_eq!(at(&Back { brightness: 100, blur: 50, ..back.clone() }, 1, 1), ["FFFFFFFF"]);
        assert!(picture(&Back { image: "nothing".into(), ..back }, (1, 1)).is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn texts_are_readable_over_any_color() {
        for (dark, c) in [true, false].into_iter().flat_map(|d| [0xFFFF00, 0x00FF00, 0xFFFFFF, 0x0000FF, 0].map(|c| (d, c))) {
            let th = Theme::plain(dark, Argb::rgb(0x4CC2FF));
            let back = tint(&Back { mode: 2, color: Argb::rgb(c), intensity: 100, ..Default::default() }, &th).unwrap();
            let (a, b) = (th.ink.luminance() + 0.05, back.luminance() + 0.05);
            assert!(a.max(b) / a.min(b) > 4.5, "{dark} {c:06X}");
        }
        let th = Theme::plain(true, Argb::rgb(0x4CC2FF));
        assert!(tint(&Back { intensity: 100, ..Default::default() }, &th).is_none() && tint(&Back { mode: 2, intensity: 100, ..Default::default() }, &th).is_none());
    }
}
