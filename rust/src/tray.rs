//! The notification-area icon, its right-click menu and the Win+F2 hotkey.

use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, MOD_WIN, VK_F2,
};
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics,
    LoadIconW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    TrackPopupMenu, TranslateMessage, HICON, IDI_APPLICATION, LR_DEFAULTCOLOR, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, MSG, SM_CXSMICON, SW_SHOWNORMAL, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_ENDSESSION,
    WM_HOTKEY, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};

use crate::win::wide;
use crate::worker::Shared;

const WM_TRAY: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
/// Win+F2 shows or hides the tray segment, like the C# version (same id).
const HOTKEY_TRAY: i32 = 9000;

const CMD_RELOAD: usize = 1;
const CMD_OPEN_SETTINGS: usize = 2;
const CMD_OPEN_LOG: usize = 3;
const CMD_EXIT: usize = 4;
const CMD_SETTINGS: usize = 5;

const SETTINGS_EXE: &str = "roundedtb-settings.exe";

static ICON_FILE: &[u8] = include_bytes!("../assets/RoundedTB.ico");

struct Tray {
    shared: Arc<Shared>,
    /// Explorer broadcasts this when the taskbar is recreated and the icon
    /// has to be added again.
    taskbar_created: u32,
    icon: HICON,
}

// The window procedure runs on the thread that pumps messages, which is the
// only thread that touches the icon handle.
unsafe impl Send for Tray {}
unsafe impl Sync for Tray {}

static TRAY: OnceLock<Tray> = OnceLock::new();

/// Picks the image closest to `size` pixels out of an .ico file.
pub fn pick_icon_image(file: &[u8], size: u32) -> Option<&[u8]> {
    let count = u16::from_le_bytes(file.get(4..6)?.try_into().ok()?) as usize;
    let mut best: Option<(u32, &[u8])> = None;
    for i in 0..count {
        let entry = file.get(6 + i * 16..22 + i * 16)?;
        let width = if entry[0] == 0 { 256 } else { entry[0] as u32 };
        let bytes = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        let image = file.get(offset..offset.checked_add(bytes)?)?;
        let distance = width.abs_diff(size);
        // On a tie the later entry wins: .ico files list higher colour depths last.
        if best.is_none_or(|(d, _)| distance <= d) {
            best = Some((distance, image));
        }
    }
    best.map(|(_, image)| image)
}

fn load_icon() -> HICON {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON);
        pick_icon_image(ICON_FILE, size as u32)
            .and_then(|image| {
                CreateIconFromResourceEx(image, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR).ok()
            })
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default()
    }
}

fn icon_data(hwnd: HWND, tray: &Tray) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: tray.icon,
        ..Default::default()
    };
    let tip = wide("RoundedTB (Rust)");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    data
}

fn add_icon(hwnd: HWND, tray: &Tray) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &icon_data(hwnd, tray));
    }
}

fn remove_icon(hwnd: HWND, tray: &Tray) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd, tray));
    }
}

fn open_in_notepad(path: &std::path::Path) {
    let (verb, app, file) = (wide("open"), wide("notepad.exe"), wide(&format!("\"{}\"", path.display())));
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(app.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Opens the settings window, a separate program next to this one, so its
/// GUI toolkit is only in memory while the window is open.
fn open_settings_window(config: &std::path::Path) {
    let exe = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(SETTINGS_EXE)));
    let Some(exe) = exe.filter(|p| p.exists()) else {
        crate::warn!("{SETTINGS_EXE} not found next to this program; opening the file instead");
        open_in_notepad(config);
        return;
    };
    // `--owner`: the window closes when this program exits, so nothing of
    // the package keeps running after "Exit" (an update cannot install then).
    let started = std::process::Command::new(&exe)
        .arg("--config")
        .arg(config)
        .arg("--owner")
        .arg(std::process::id().to_string())
        .spawn();
    if let Err(e) = started {
        crate::warn!("Could not start {}: {e}", exe.display());
        open_in_notepad(config);
    }
}

/// Win+F2: flips "show the tray segment" in the settings file. The poll
/// loop sees the file change and applies it, the same way as an edit made in
/// the settings window.
fn toggle_tray_segment(tray: &Tray) {
    let is_windows11 = tray.shared.settings.lock().unwrap_or_else(|e| e.into_inner()).is_windows11;
    let saved = roundedtb::config::toggle_show_tray(&tray.shared.config_path, is_windows11);
    match saved {
        Ok(shown) => crate::info!("Win+F2: tray segment {}", if shown { "shown" } else { "hidden" }),
        Err(e) => crate::warn!("Win+F2: could not change the settings file: {e}"),
    }
}

fn show_menu(hwnd: HWND, tray: &Tray) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let add = |flags, id, text: &str| {
            let text = wide(text);
            let _ = AppendMenuW(menu, flags, id, PCWSTR(text.as_ptr()));
        };
        let (t, mode) = {
            let settings = tray.shared.settings.lock().unwrap_or_else(|e| e.into_inner());
            let t = roundedtb::i18n::Lang::resolve(&settings.language).strings();
            (t, if settings.is_dynamic { t.tray_dynamic_mode } else { t.tray_simple_mode })
        };
        add(MF_STRING | MF_GRAYED, 0, &format!("RoundedTB (Rust) - {mode}"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        add(MF_STRING, CMD_SETTINGS, t.tray_settings);
        add(MF_STRING, CMD_RELOAD, t.tray_reload);
        add(MF_STRING, CMD_OPEN_SETTINGS, t.open_settings_file);
        add(MF_STRING, CMD_OPEN_LOG, t.tray_open_log);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        add(MF_STRING, CMD_EXIT, t.tray_exit);

        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        // Needed so the menu closes when the user clicks elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            cursor.x,
            cursor.y,
            None,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);

        match command.0 as usize {
            CMD_SETTINGS => open_settings_window(&tray.shared.config_path),
            CMD_RELOAD => tray.shared.reload.store(true, Ordering::Relaxed),
            CMD_OPEN_SETTINGS => open_in_notepad(&tray.shared.config_path),
            CMD_OPEN_LOG => open_in_notepad(&crate::log::path()),
            CMD_EXIT => {
                let _ = DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(tray) = TRAY.get() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_TRAY => {
            let event = lparam.0 as u32;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
                show_menu(hwnd, tray);
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_TRAY {
                toggle_tray_segment(tray);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_ENDSESSION => {
            // Logging off or shutting down: put the taskbar back first.
            if wparam.0 != 0 {
                crate::shutdown(&tray.shared, None);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_TRAY);
            remove_icon(hwnd, tray);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ if msg == tray.taskbar_created => {
            add_icon(hwnd, tray);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Shows the tray icon and pumps messages until the user picks Exit.
pub fn run(shared: Arc<Shared>) {
    unsafe {
        let class = wide("RoundedTBRustTray");
        let created = wide("TaskbarCreated");
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let tray = TRAY.get_or_init(|| Tray {
            shared,
            taskbar_created: RegisterWindowMessageW(PCWSTR(created.as_ptr())),
            icon: load_icon(),
        });

        // A real (never shown) top-level window: message-only windows do not
        // receive the TaskbarCreated broadcast.
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class.as_ptr()),
            PCWSTR(class.as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        ) else {
            crate::warn!("Could not create the tray window");
            return;
        };
        add_icon(hwnd, tray);
        if let Err(e) = RegisterHotKey(Some(hwnd), HOTKEY_TRAY, MOD_WIN | MOD_NOREPEAT, VK_F2.0 as u32) {
            // Another program has it; everything else still works.
            crate::warn!("Win+F2 is not available as a hotkey: {e}");
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_icon_has_a_small_image() {
        let image = pick_icon_image(ICON_FILE, 16).expect("icon parses");
        assert!(!image.is_empty());
    }

    #[test]
    fn a_truncated_icon_file_is_rejected() {
        assert!(pick_icon_image(&ICON_FILE[..10], 16).is_none());
        assert!(pick_icon_image(&[], 16).is_none());
    }
}
