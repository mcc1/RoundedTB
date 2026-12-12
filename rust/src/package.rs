//! What changes when the program runs from its MSIX package.
//!
//! A packaged program has its file writes under `%LOCALAPPDATA%` redirected
//! and its `HKCU` writes kept private, so the settings file and the
//! run-at-sign-in entry both need the package's own ways.

use std::path::PathBuf;

use windows::core::{HSTRING, PWSTR};
use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;

/// The id of the startup task declared in `Package.appxmanifest`.
const STARTUP_TASK: &str = "RTB";

/// The package family name, or `None` when not running from a package.
pub fn family_name() -> Option<String> {
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    let status = unsafe { GetCurrentPackageFamilyName(&mut len, Some(PWSTR(buf.as_mut_ptr()))) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

/// Where a package with this family name keeps its roaming files. The C#
/// version kept `rtb.json` there, so an update keeps the user's settings.
pub fn roaming_dir(local_app_data: &std::path::Path, family: &str) -> PathBuf {
    local_app_data.join("Packages").join(family).join("RoamingState")
}

/// True when Windows started this packaged program through its startup
/// task (at sign-in), as opposed to the user opening it.
pub fn launched_by_startup_task() -> bool {
    family_name().is_some()
        && AppInstance::GetActivatedEventArgs()
            .and_then(|args| args.Kind())
            .is_ok_and(|kind| kind == ActivationKind::StartupTask)
}

fn startup_task() -> Result<StartupTask, String> {
    StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK))
        .and_then(|op| op.join())
        .map_err(|e| format!("cannot reach the startup task ({e})"))
}

/// Whether Windows will start the packaged program at sign-in.
pub fn startup_enabled() -> bool {
    startup_task()
        .and_then(|task| task.State().map_err(|e| e.to_string()))
        .map(|state| state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy)
        .unwrap_or(false)
}

/// Turns the packaged program's start at sign-in on or off. `blocked` is the
/// message for when the user or a policy has switched it off in Windows,
/// which only they can undo.
pub fn set_startup(on: bool, blocked: &str) -> Result<(), String> {
    let task = startup_task()?;
    if !on {
        return task.Disable().map_err(|e| e.to_string());
    }
    let state = task.RequestEnableAsync().and_then(|op| op.join()).map_err(|e| e.to_string())?;
    if state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy {
        Ok(())
    } else {
        Err(blocked.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_do_not_run_from_a_package() {
        assert_eq!(family_name(), None);
    }

    #[test]
    fn the_roaming_folder_is_inside_the_package_folder() {
        let dir = roaming_dir(std::path::Path::new(r"C:\Users\me\AppData\Local"), "Some.App_abc");
        assert_eq!(dir, PathBuf::from(r"C:\Users\me\AppData\Local\Packages\Some.App_abc\RoamingState"));
    }
}
