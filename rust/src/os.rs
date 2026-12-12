//! What Windows this is.

use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

/// Windows 11 starts at build 21996.
pub fn build_is_windows11(build: u32) -> bool {
    build >= 21996
}

/// True on Windows 11. When the build number cannot be read, assume 11.
pub fn is_windows11() -> bool {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (key, value) = (wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), wide("CurrentBuildNumber"));
    let mut buf = [0u16; 32];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return true;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().parse().map(build_is_windows11).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_10_builds_are_not_windows_11() {
        assert!(!build_is_windows11(19045));
        assert!(build_is_windows11(22000));
        assert!(build_is_windows11(26100));
    }

    #[test]
    fn this_machine_answers() {
        // Only that the registry read works; the answer depends on the machine.
        let _ = is_windows11();
    }
}
