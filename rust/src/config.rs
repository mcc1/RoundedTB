//! Locating and loading `rtb.json`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::settings::Settings;

/// Where the settings file is when `--config` does not say: in the package's
/// roaming folder when running from the MSIX package, otherwise
/// `%LOCALAPPDATA%\rtb.json`. Both are where the C# version kept it.
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    match crate::package::family_name() {
        Some(family) => crate::package::roaming_dir(&base, &family).join("rtb.json"),
        None => base.join("rtb.json"),
    }
}

/// Loads the settings file. A missing or empty file is created with the
/// defaults, as the C# version does on first launch.
pub fn load(path: &Path, is_windows11: bool) -> Result<Settings, String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    // Newtonsoft writes no BOM, but editors may add one.
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        let settings = Settings::defaults(is_windows11);
        save(path, &settings)?;
        return Ok(settings);
    }
    Settings::from_json(text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes the settings file in one step (temp file + rename), so a reader
/// never sees half a file.
pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    fs::write(&temp, settings.to_json()).map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
    fs::rename(&temp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

pub fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("roundedtb-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("rtb.json")
    }

    #[test]
    fn a_missing_file_is_created_with_the_defaults() {
        let path = scratch("missing");
        let loaded = load(&path, true).unwrap();
        assert_eq!(loaded, Settings::defaults(true));
        assert!(path.exists());
        assert_eq!(load(&path, true).unwrap(), loaded);
    }

    #[test]
    fn save_replaces_the_file_and_leaves_no_temp_file() {
        let path = scratch("save");
        let mut s = Settings::defaults(true);
        save(&path, &s).unwrap();
        s.is_dynamic = true;
        s.dynamic_tray_layout.margin_top = 2;
        save(&path, &s).unwrap();
        assert_eq!(load(&path, true).unwrap(), s);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_file_with_a_byte_order_mark_still_loads() {
        let path = scratch("bom");
        fs::write(&path, format!("\u{feff}{}", Settings::defaults(false).to_json())).unwrap();
        assert_eq!(load(&path, true).unwrap(), Settings::defaults(false));
    }

    #[test]
    fn a_broken_file_is_an_error_and_is_left_alone() {
        let path = scratch("broken");
        fs::write(&path, "{ nope").unwrap();
        assert!(load(&path, true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ nope");
    }
}
