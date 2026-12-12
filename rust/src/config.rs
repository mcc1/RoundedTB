//! Locating and loading `rtb.json`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::settings::Settings;

/// `%LOCALAPPDATA%\rtb.json`, the file the unpackaged C# version uses.
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    base.join("rtb.json")
}

/// Loads the settings file. A missing or empty file is created with the
/// defaults, as the C# version does on first launch.
pub fn load(path: &Path, is_windows11: bool) -> Result<Settings, String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    // Newtonsoft writes no BOM, but editors may add one.
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        let settings = Settings::defaults(is_windows11);
        fs::write(path, settings.to_json()).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
        return Ok(settings);
    }
    Settings::from_json(text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}
