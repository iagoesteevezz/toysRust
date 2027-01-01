//! The package of the Microsoft Store: the same program, which the Store installs, updates and starts with Windows.
//! Its folder cannot be written and changes its name with each version.
use crate::app::tr;
use std::{io, path::PathBuf, sync::OnceLock};
use windows::{
    ApplicationModel::{Activation::ActivationKind, AppInstance, StartupTask, StartupTaskState},
    Win32::{Foundation::APPMODEL_ERROR_NO_PACKAGE, Storage::Packaging::Appx::GetCurrentPackageFullName},
    core::*,
};

/// Its page there.
pub const PAGE: &str = "ms-windows-store://pdp/?ProductId=9N9DSPKDZGZV";
/// As in `store/AppxManifest.xml`.
const TASK: PCWSTR = w!("ToysRust");

/// Whether this program came in the package.
pub fn packaged() -> bool {
    static IS: OnceLock<bool> = OnceLock::new();
    *IS.get_or_init(|| unsafe { GetCurrentPackageFullName(&mut 0, None) } != APPMODEL_ERROR_NO_PACKAGE)
}

/// How others start this program: for the package, the alias of its manifest, which stays with each version.
pub fn lasting_exe() -> io::Result<PathBuf> {
    if packaged() { Ok(local().join(r"Microsoft\WindowsApps\toysrust.exe")) } else { std::env::current_exe() }
}

/// A folder of the user for what cannot be beside the program.
pub fn folder() -> PathBuf {
    local().join("ToysRust")
}

fn local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").unwrap_or_default().into()
}

/// Windows started it, so nobody asked for a window.
pub fn started_by_windows() -> bool {
    packaged() && AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind()).is_ok_and(|k| k == ActivationKind::StartupTask)
}

fn task() -> Result<StartupTask> {
    StartupTask::GetAsync(&HSTRING::from(unsafe { TASK.to_string() }.unwrap_or_default()))?.join()
}

fn is_on(state: StartupTaskState) -> bool {
    matches!(state, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy)
}

pub fn starts_with_windows() -> bool {
    task().and_then(|t| t.State()).is_ok_and(is_on)
}

pub fn start_with_windows(on: bool) -> io::Result<()> {
    let task = task()?;
    if !on {
        return Ok(task.Disable()?);
    }
    // What the user turned off in Windows, only the user can turn on, and there.
    if is_on(task.RequestEnableAsync()?.join()?) {
        return Ok(());
    }
    Err(io::Error::other(tr("It is turned off in Windows. Turn it on in Windows startup apps.", "Está desactivado en Windows. Actívalo en las aplicaciones de inicio de Windows.")))
}

#[cfg(test)]
#[test]
fn outside_the_package_nothing_changes() {
    assert!(!packaged() && !started_by_windows());
    assert_eq!(lasting_exe().unwrap(), std::env::current_exe().unwrap());
}
