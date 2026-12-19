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

/// A process this one follows: the settings window closes when the tray
/// program that opened it is gone, whether it exited or crashed.
pub struct Watched(windows::Win32::Foundation::HANDLE);

impl Watched {
    /// `None` when there is no such process (already gone) or it cannot be opened.
    pub fn open(pid: u32) -> Option<Self> {
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok().map(Watched)
    }

    pub fn has_exited(&self) -> bool {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        use windows::Win32::System::Threading::WaitForSingleObject;
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod watched_tests {
    use super::Watched;

    #[test]
    fn a_running_process_has_not_exited_and_a_finished_one_has() {
        let me = Watched::open(std::process::id()).unwrap();
        assert!(!me.has_exited());
        let mut child = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().unwrap();
        let watched = Watched::open(child.id()).unwrap();
        child.wait().unwrap();
        assert!(watched.has_exited());
    }
}
