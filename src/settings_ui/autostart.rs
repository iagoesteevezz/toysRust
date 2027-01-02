//! Start with Windows: a value under the user's `Run` key. PowerToys' own `startup` setting is left
//! alone, since it would make PowerToys register itself too.
use crate::{store, sys};
use std::{ffi::c_void, io, path::Path};
use windows::{
    Win32::{Foundation::*, System::Registry::*},
    core::*,
};

const RUN: &str = r"Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and Windows' settings note that the user switched an entry off.
const APPROVED: &str = r"Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: PCWSTR = w!("ToysRust");

/// Nobody asked for a window when Windows starts it.
fn command(exe: &Path) -> String {
    format!("\"{}\" {}", exe.display(), crate::app::BACKGROUND)
}

fn bytes(command: &str) -> Vec<u8> {
    sys::wide(command).iter().flat_map(|c| c.to_le_bytes()).collect()
}

/// The entry up to 0.3.3, without the flag.
fn is_old(run: &[u8], exe: &Path) -> bool {
    run == bytes(&format!("\"{}\"", exe.display()))
}

/// Whether Windows will start this very executable. `run` is our value and `approved` the note about it.
fn starts(run: &[u8], approved: &[u8], exe: &Path) -> bool {
    (run == bytes(&command(exe)) || is_old(run, exe)) && approved.first().is_none_or(|b| b & 1 == 0)
}

fn value(key: &str) -> Vec<u8> {
    let key = sys::wide(key);
    let mut buf = vec![0u8; 2048];
    let mut size = buf.len() as u32;
    let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), NAME, RRF_RT_ANY, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut size)) }.is_ok();
    buf.truncate(if found { size as usize } else { 0 });
    buf
}

fn done(r: WIN32_ERROR) -> io::Result<()> {
    match r {
        ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
        e => Err(io::Error::from_raw_os_error(e.0 as i32)),
    }
}

fn delete(key: &str) -> io::Result<()> {
    let key = sys::wide(key);
    done(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), NAME) })
}

pub fn enabled() -> bool {
    if store::packaged() {
        return store::starts_with_windows();
    }
    std::env::current_exe().is_ok_and(|exe| enabled_at("Software", &exe))
}

pub fn set(on: bool) -> io::Result<()> {
    if store::packaged() {
        return store::start_with_windows(on);
    }
    set_at("Software", &std::env::current_exe()?, on)
}

/// `software` is the key under HKCU that stands for `Software`; tests use their own.
pub fn enabled_at(software: &str, exe: &Path) -> bool {
    starts(&value(&format!("{software}\\{RUN}")), &value(&format!("{software}\\{APPROVED}")), exe)
}

pub fn set_at(software: &str, exe: &Path, on: bool) -> io::Result<()> {
    let run = format!("{software}\\{RUN}");
    if !on {
        return delete(&run);
    }
    delete(&format!("{software}\\{APPROVED}"))?;
    let (run, data) = (sys::wide(&run), sys::wide(&command(exe)));
    done(unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(run.as_ptr()), NAME, REG_SZ.0, Some(data.as_ptr() as *const c_void), (data.len() * 2) as u32) })
}

/// Takes the entry away only if it starts this executable.
pub fn remove_at(software: &str, exe: &Path) -> io::Result<()> {
    match starts(&value(&format!("{software}\\{RUN}")), &[], exe) {
        true => set_at(software, exe, false),
        false => Ok(()),
    }
}

/// There is an entry of ours and it starts some other executable.
pub fn elsewhere() -> bool {
    let run = value(&format!("Software\\{RUN}"));
    !run.is_empty() && std::env::current_exe().is_ok_and(|exe| !starts(&run, &[], &exe))
}

/// Gives the entry of an earlier version its flag.
pub fn renew() -> io::Result<()> {
    if store::packaged() {
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    if enabled_at("Software", &exe) && is_old(&value(&format!("Software\\{RUN}")), &exe) { set(true) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_its_own_entry() {
        let exe = Path::new("C:\\Some Folder\\toysrust.exe");
        assert_eq!(command(exe), "\"C:\\Some Folder\\toysrust.exe\" --background");
        let run = bytes(&command(exe));
        let old = bytes("\"C:\\Some Folder\\toysrust.exe\"");
        assert!(starts(&old, &[], exe) && is_old(&old, exe) && !is_old(&run, exe));
        assert!(starts(&run, &[], exe) && starts(&run, &[2, 0, 0, 0], exe));
        assert!(!starts(&run, &[3, 0, 0, 0], exe), "switched off in Task Manager");
        assert!(!starts(&run, &[], Path::new("C:\\elsewhere\\toysrust.exe")) && !starts(&[], &[], exe));
    }
}
