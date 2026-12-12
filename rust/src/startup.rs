//! "Run at startup". From the MSIX package this is the package's startup
//! task; otherwise a value under the current user's `Run` key, named
//! differently from the old C# version's so neither touches the other's.

use std::ffi::c_void;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE: &str = "RoundedTBRust";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The command line stored in the registry: the program with `--startup` (so
/// it knows it was started at sign-in), plus `--config` when it is not using
/// the default settings file.
pub fn command_line(exe: &Path, config: &Path, default_config: &Path) -> String {
    if config == default_config {
        format!("\"{}\" --startup", exe.display())
    } else {
        format!("\"{}\" --startup --config \"{}\"", exe.display(), config.display())
    }
}

/// The command currently registered to run at sign-in, if any.
pub fn registered() -> Option<String> {
    let (key, value) = (wide(RUN_KEY), wide(VALUE));
    let mut buf = vec![0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

pub fn enable(command: &str) -> Result<(), String> {
    let (key, value, data) = (wide(RUN_KEY), wide(VALUE), wide(command));
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            REG_SZ.0,
            Some(data.as_ptr() as *const c_void),
            (data.len() * 2) as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("cannot write the startup entry (error {})", status.0))
    }
}

pub fn disable() -> Result<(), String> {
    if registered().is_none() {
        return Ok(());
    }
    let (key, value) = (wide(RUN_KEY), wide(VALUE));
    let status =
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(value.as_ptr())) };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("cannot remove the startup entry (error {})", status.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_settings_file_needs_no_argument() {
        let exe = Path::new(r"C:\Apps\roundedtb.exe");
        let default = Path::new(r"C:\Users\me\AppData\Local\rtb.json");
        assert_eq!(command_line(exe, default, default), r#""C:\Apps\roundedtb.exe" --startup"#);
    }

    #[test]
    fn another_settings_file_is_passed_quoted() {
        let exe = Path::new(r"C:\My Apps\roundedtb.exe");
        let default = Path::new(r"C:\Users\me\AppData\Local\rtb.json");
        let other = Path::new(r"D:\cfg dir\rtb.json");
        assert_eq!(
            command_line(exe, other, default),
            r#""C:\My Apps\roundedtb.exe" --startup --config "D:\cfg dir\rtb.json""#
        );
    }
}

/// Whether the program is set to run at sign-in, whichever way applies.
pub fn is_on() -> bool {
    if crate::package::family_name().is_some() {
        crate::package::startup_enabled()
    } else {
        registered().is_some()
    }
}

/// Sets run-at-sign-in. `command` is what the `Run` key gets when not
/// packaged; `blocked` is the message when Windows refuses to enable the
/// package's startup task.
pub fn set(on: bool, command: &str, blocked: &str) -> Result<(), String> {
    if crate::package::family_name().is_some() {
        crate::package::set_startup(on, blocked)
    } else if on {
        enable(command)
    } else {
        disable()
    }
}
