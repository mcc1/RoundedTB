//! A small append-only log file: `%LOCALAPPDATA%\RoundedTB\logs\roundedtb-rs.log`.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use windows::Win32::System::SystemInformation::GetLocalTime;

static LOG: Mutex<Option<File>> = Mutex::new(None);

/// Keep the file from growing without bound: past this size it becomes
/// `roundedtb-rs.log.old` (replacing an older one) and a new one starts.
const MAX_BYTES: u64 = 1024 * 1024;

pub fn path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    base.join("RoundedTB").join("logs").join("roundedtb-rs.log")
}

pub fn init() {
    let path = path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = open(&path);
}

/// Opens the log for appending, first moving it to `.log.old` (replacing an
/// older one) when it is past the size limit, rather than wiping it: the old
/// part is what shows what happened before a restart.
fn open(path: &std::path::Path) -> Option<File> {
    if fs::metadata(path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = fs::rename(path, path.with_extension("log.old"));
    }
    OpenOptions::new().create(true).append(true).open(path).ok()
}

pub fn write(level: &str, message: std::fmt::Arguments) {
    let t = unsafe { GetLocalTime() };
    let mut guard = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if guard.as_ref().and_then(|f| f.metadata().ok()).is_some_and(|m| m.len() > MAX_BYTES) {
        *guard = None; // close it so it can be renamed
        *guard = open(&path());
    }
    if let Some(file) = guard.as_mut() {
        let _ = writeln!(
            file,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} [{}] {}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds, level, message
        );
    }
}

#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => { $crate::log::write("INF", format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => { $crate::log::write("WRN", format_args!($($arg)*)) };
}
