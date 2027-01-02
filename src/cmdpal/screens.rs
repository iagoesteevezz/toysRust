//! The screens the dock can be on, told apart as Command Palette does.
use super::settings::Screen;
use crate::{power_display::hw, sys::{self, Monitor}};
use windows::{Win32::System::Registry::*, core::*};

/// What Windows adds to the path of a monitor: the class of the monitors' devices.
const CLASS: &str = "#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";

#[derive(Clone)]
pub struct Found {
    pub monitor: Monitor,
    pub key: Screen,
    pub name: String,
}

/// The screens in use, from left to right.
pub fn all() -> Vec<Found> {
    let targets = hw::targets();
    let mut all: Vec<Found> = Monitor::all().into_iter().map(|monitor| {
        let gdi = String::from_utf16_lossy(&monitor.device).trim_end_matches('\0').to_string();
        let target = targets.iter().find(|t| t.gdi == gdi);
        let id = target.map_or_else(|| gdi.clone(), |t| format!("{}{CLASS}", t.id));
        let name = target.map(|t| t.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| gdi.trim_start_matches(r"\\.\").into());
        Found { monitor, key: Screen { id, gdi, hardware: target.and_then(|t| hardware(&edid(&t.id)?)), primary: monitor.primary }, name }
    }).collect();
    all.sort_by_key(|f| (f.monitor.area.left, f.monitor.area.top));
    all
}

/// What the monitor says of itself. `id` is `\\?\DISPLAY#MODEL#INSTANCE`.
fn edid(id: &str) -> Option<Vec<u8>> {
    let device = id.strip_prefix(r"\\?\")?.replace('#', r"\");
    let key = sys::wide(&format!(r"SYSTEM\CurrentControlSet\Enum\{device}\Device Parameters"));
    let mut bytes = vec![0u8; 1024];
    let mut size = bytes.len() as u32;
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), w!("EDID"), RRF_RT_REG_BINARY, None, Some(bytes.as_mut_ptr() as *mut _), Some(&mut size)) }.ok().ok()?;
    bytes.truncate(size as usize);
    Some(bytes)
}

/// `DEL-41A3-ABC123`: maker, model and serial number. Nothing without a serial number, or twins would be the same one.
fn hardware(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 || edid[..8] != [0, 255, 255, 255, 255, 255, 255, 0] {
        return None;
    }
    let maker = (edid[8] as u16) << 8 | edid[9] as u16;
    let letters: Vec<u8> = [10, 5, 0].iter().map(|by| (maker >> by & 31) as u8).collect();
    if letters.iter().any(|l| !(1..=26).contains(l)) {
        return None;
    }
    let maker: String = letters.iter().map(|l| (b'A' + l - 1) as char).collect();
    // A text among the descriptors, or else the number, which many leave at a value that means nothing.
    let text = [54, 72, 90, 108].iter().map(|at| &edid[*at..at + 18]).find(|d| d[..3] == [0, 0, 0] && d[3] == 0xFF).map(|d| {
        d[5..].iter().take_while(|c| **c != b'\n' && **c != 0).filter(|c| (b' '..=b'~').contains(c)).map(|c| *c as char).collect::<String>().trim().to_string()
    });
    let number = u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]);
    let serial = text.filter(|t| !t.is_empty()).or_else(|| (!matches!(number, 0 | 0x0101_0101 | u32::MAX)).then(|| number.to_string()))?;
    Some(format!("{maker}-{:04X}-{serial}", edid[10] as u16 | (edid[11] as u16) << 8))
}

#[cfg(test)]
#[test]
fn a_monitor_is_known_by_its_serial_number() {
    let mut edid = vec![0u8; 128];
    edid[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
    // DEL: 4, 5, 12.
    edid[8..12].copy_from_slice(&[0x10, 0xAC, 0xA3, 0x41]);
    assert_eq!(hardware(&edid), None);
    edid[12] = 7;
    assert_eq!(hardware(&edid).as_deref(), Some("DEL-41A3-7"));
    edid[72..84].copy_from_slice(b"\0\0\0\xFF\0ABC123\n");
    assert_eq!(hardware(&edid).as_deref(), Some("DEL-41A3-ABC123"));
    assert_eq!(hardware(&edid[..100]), None);
}
