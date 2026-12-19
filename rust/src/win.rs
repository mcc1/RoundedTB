//! Thin wrappers over the Win32 calls the rest of the program needs. Window
//! handles travel as `isize` so state can cross threads; 0 means "no window".

use std::ffi::c_void;

use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, COLORREF, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError, HANDLE, HWND, LPARAM,
    POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, GetRegionData, GetWindowRgn,
    MonitorFromWindow, SetWindowRgn, HRGN, MONITORINFO, MONITOR_DEFAULTTONEAREST, RGNDATA, RGNDATAHEADER, RGN_ERROR, RGN_OR,
};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_SETSTATE, ABS_ALWAYSONTOP, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
    IsWindow, IsWindowArranged, IsWindowVisible, IsZoomed, RegisterWindowMessageW, SendMessageTimeoutW,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW, WindowFromPoint,
    GWL_EXSTYLE, HWND_TOPMOST, LWA_ALPHA, SMTO_ABORTIFHUNG, SPI_SETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWMAXIMIZED, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WINDOWPLACEMENT, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use crate::geometry::{Rect, RoundRect};

pub fn hwnd(h: isize) -> HWND {
    HWND(h as *mut c_void)
}

fn opt_hwnd(h: isize) -> Option<HWND> {
    (h != 0).then(|| hwnd(h))
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `FindWindowEx(parent, after, class, NULL)`; 0 when not found.
pub fn find_child(parent: isize, after: isize, class: &str) -> isize {
    let class = wide(class);
    unsafe {
        FindWindowExW(opt_hwnd(parent), opt_hwnd(after), PCWSTR(class.as_ptr()), PCWSTR::null())
            .map(|h| h.0 as isize)
            .unwrap_or(0)
    }
}

pub fn find_window(class: &str, title: &str) -> isize {
    let (class, title) = (wide(class), wide(title));
    unsafe {
        FindWindowW(PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()))
            .map(|h| h.0 as isize)
            .unwrap_or(0)
    }
}

/// Screen rect of a window; all zeros when the handle is 0 or stale.
pub fn window_rect(h: isize) -> Rect {
    let mut r = RECT::default();
    if h != 0 {
        unsafe {
            let _ = GetWindowRect(hwnd(h), &mut r);
        }
    }
    Rect::new(r.left, r.top, r.right, r.bottom)
}

pub fn is_window(h: isize) -> bool {
    h != 0 && unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}

pub fn is_visible(h: isize) -> bool {
    h != 0 && unsafe { IsWindowVisible(hwnd(h)).as_bool() }
}

pub fn class_name(h: isize) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd(h), &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

pub fn scale_factor(h: isize) -> f64 {
    let dpi = unsafe { GetDpiForWindow(hwnd(h)) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f64 / 96.0
    }
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// The desktop itself (not a window on it) has the focus.
pub fn is_foreground_desktop() -> bool {
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        return false;
    }
    let class = class_name(fg.0 as isize);
    class == "Progman" || class == "WorkerW"
}

// ---- extended style / layered alpha ---------------------------------------

fn ex_style(h: isize) -> u32 {
    unsafe { GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE) as u32 }
}

fn set_ex_style(h: isize, style: u32) {
    unsafe {
        SetWindowLongPtrW(hwnd(h), GWL_EXSTYLE, style as isize);
    }
}

/// Makes the window layered at full alpha if it is not layered yet.
/// Returns true when the style had to be added.
pub fn ensure_layered(h: isize) -> bool {
    let style = ex_style(h);
    if style & WS_EX_LAYERED.0 != 0 {
        return false;
    }
    set_ex_style(h, style | WS_EX_LAYERED.0);
    set_alpha(h, 255);
    true
}

pub fn remove_ex_style(h: isize, bit: u32) {
    let style = ex_style(h);
    if style & bit != 0 {
        set_ex_style(h, style & !bit);
    }
}

pub fn set_click_through(h: isize, on: bool) {
    let style = ex_style(h);
    let has = style & WS_EX_TRANSPARENT.0 != 0;
    if on && !has {
        set_ex_style(h, style | WS_EX_TRANSPARENT.0);
    } else if !on && has {
        set_ex_style(h, style & !WS_EX_TRANSPARENT.0);
    }
}

pub const LAYERED: u32 = WS_EX_LAYERED.0;
pub const CLICK_THROUGH: u32 = WS_EX_TRANSPARENT.0;

/// Layered alpha of the window, or None when it cannot be read.
pub fn alpha(h: isize) -> Option<u8> {
    let mut a = 0u8;
    unsafe { GetLayeredWindowAttributes(hwnd(h), None, Some(&mut a), None).ok().map(|_| a) }
}

pub fn set_alpha(h: isize, a: u8) {
    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd(h), COLORREF(0), a, LWA_ALPHA);
    }
}

// ---- regions ---------------------------------------------------------------

/// An owned GDI region.
pub struct Region(HRGN);

impl Region {
    pub fn empty() -> Self {
        Region(unsafe { CreateRectRgn(0, 0, 0, 0) })
    }

    /// The union of the given rounded rectangles (empty list = empty region).
    pub fn from_parts(parts: &[RoundRect]) -> Self {
        let region = Region::empty();
        for p in parts {
            unsafe {
                let part = CreateRoundRectRgn(p.left, p.top, p.right, p.bottom, p.radius, p.radius);
                CombineRgn(Some(region.0), Some(part), Some(region.0), RGN_OR);
                let _ = DeleteObject(part.into());
            }
        }
        region
    }

    /// The rectangles GDI decomposes the region into.
    pub fn rects(&self) -> Vec<Rect> {
        unsafe {
            let size = GetRegionData(self.0, 0, None);
            if size == 0 {
                return Vec::new();
            }
            // u32 buffer keeps RGNDATA's alignment.
            let mut buf = vec![0u32; (size as usize).div_ceil(4)];
            if GetRegionData(self.0, size, Some(buf.as_mut_ptr() as *mut RGNDATA)) == 0 {
                return Vec::new();
            }
            let header = &*(buf.as_ptr() as *const RGNDATAHEADER);
            let first = (buf.as_ptr() as *const u8).add(header.dwSize as usize) as *const RECT;
            (0..header.nCount as usize)
                .map(|i| {
                    let r = *first.add(i);
                    Rect::new(r.left, r.top, r.right, r.bottom)
                })
                .collect()
        }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

/// Sets the window's region to the union of `parts`. Returns false on failure.
pub fn apply_region(h: isize, parts: &[RoundRect]) -> bool {
    let region = Region::from_parts(parts);
    let ok = unsafe { SetWindowRgn(hwnd(h), Some(region.0), true) } != 0;
    if ok {
        // The system owns the region once SetWindowRgn succeeds.
        std::mem::forget(region);
    }
    ok
}

pub fn clear_region(h: isize) {
    unsafe {
        SetWindowRgn(hwnd(h), None, true);
    }
}

/// A copy of the window's current region, or None when it has none.
pub fn window_region(h: isize) -> Option<Region> {
    let copy = Region::empty();
    let kind = unsafe { GetWindowRgn(hwnd(h), copy.0) };
    (kind != RGN_ERROR).then_some(copy)
}

pub fn has_region(h: isize) -> bool {
    window_region(h).is_some()
}

// ---- fill on maximise -------------------------------------------------------

unsafe extern "system" fn collect_window(h: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<isize>);
    list.push(h.0 as isize);
    true.into()
}

fn top_level_windows() -> Vec<isize> {
    let mut list: Vec<isize> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(collect_window), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

/// The task switcher (Alt+Tab / Task View on Windows 11) is on screen.
pub fn task_switcher_open() -> bool {
    let top = unsafe { WindowFromPoint(POINT { x: 0, y: 0 }) };
    !top.0.is_null() && class_name(top.0 as isize) == "XamlExplorerHostIslandWindow"
}

/// Visible, uncloaked, maximised top-level windows on the same monitor as `taskbar`.
pub fn maximised_windows_on_monitor_of(taskbar: isize) -> Vec<isize> {
    let monitor = unsafe { MonitorFromWindow(hwnd(taskbar), MONITOR_DEFAULTTONEAREST) };
    top_level_windows()
        .into_iter()
        .filter(|&w| unsafe {
            if !IsWindowVisible(hwnd(w)).as_bool() {
                return false;
            }
            if MonitorFromWindow(hwnd(w), MONITOR_DEFAULTTONEAREST) != monitor {
                return false;
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(
                hwnd(w),
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut c_void,
                4,
            );
            if cloaked != 0 {
                return false;
            }
            let mut placement =
                WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(hwnd(w), &mut placement);
            placement.showCmd == SW_SHOWMAXIMIZED.0 as u32
        })
        .collect()
}

/// Visible, uncloaked windows on the same monitor as `taskbar` that Snap
/// arranged (and are not maximised), with their window rect and the
/// visible frame inside it.
pub fn snapped_windows_on_monitor_of(taskbar: isize) -> Vec<(isize, Rect, Rect)> {
    let monitor = unsafe { MonitorFromWindow(hwnd(taskbar), MONITOR_DEFAULTTONEAREST) };
    top_level_windows()
        .into_iter()
        .filter_map(|w| unsafe {
            let h = hwnd(w);
            if !IsWindowVisible(h).as_bool() || IsZoomed(h).as_bool() || !IsWindowArranged(h).as_bool() {
                return None;
            }
            if MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) != monitor {
                return None;
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4);
            if cloaked != 0 {
                return None;
            }
            let mut frame = RECT::default();
            DwmGetWindowAttribute(
                h,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut frame as *mut RECT as *mut c_void,
                size_of::<RECT>() as u32,
            )
            .ok()?;
            let frame = Rect::new(frame.left, frame.top, frame.right, frame.bottom);
            Some((w, window_rect(w), frame))
        })
        .collect()
}

/// A visible, uncloaked, maximised window sits on the same monitor as `taskbar`.
pub fn monitor_has_maximised_window(taskbar: isize) -> bool {
    !maximised_windows_on_monitor_of(taskbar).is_empty()
}

// ---- work area ----------------------------------------------------------------

/// The whole monitor and its work area, for the monitor `h` is on.
pub fn monitor_and_work_area(h: isize) -> Option<(Rect, Rect)> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let ok = unsafe {
        let monitor = MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).as_bool()
    };
    let r = |r: RECT| Rect::new(r.left, r.top, r.right, r.bottom);
    ok.then(|| (r(info.rcMonitor), r(info.rcWork)))
}

/// Sets the work area of the monitor `area` is on. No WM_SETTINGCHANGE is
/// sent: Explorer answers that message by putting its own work area back.
pub fn set_work_area(area: Rect) -> bool {
    let mut r = RECT { left: area.left, top: area.top, right: area.right, bottom: area.bottom };
    unsafe {
        SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some(&mut r as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    }
}

/// Moves and sizes a window without activating it or changing its z-order.
pub fn move_window(h: isize, r: Rect) {
    unsafe {
        let _ = SetWindowPos(
            hwnd(h),
            None,
            r.left,
            r.top,
            r.width(),
            r.height(),
            SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn is_topmost(h: isize) -> bool {
    let style = unsafe { GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE) } as u32;
    style & WS_EX_TOPMOST.0 != 0
}

/// The foreground window is maximised and on the same monitor as `taskbar`.
pub fn foreground_maximised_on_monitor_of(taskbar: isize) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        !fg.0.is_null()
            && IsZoomed(fg).as_bool()
            && MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST)
                == MonitorFromWindow(hwnd(taskbar), MONITOR_DEFAULTTONEAREST)
    }
}

// ---- appbar / z-order -------------------------------------------------------

pub fn set_topmost(h: isize) {
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    }
}

/// Sets the taskbar's appbar state to "always on top" (and not Windows' own
/// auto-hide), as the C# version does when any autohide option is on.
pub fn set_appbar_always_on_top(h: isize) {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd(h),
        lParam: LPARAM(ABS_ALWAYSONTOP as isize),
        ..Default::default()
    };
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
}

// ---- TranslucentTB ----------------------------------------------------------

const TTB_MUTEX: &str = "344635E9-9AE4-4E60-B128-D53E25AB70A7";

fn mutex_exists(name: &str) -> bool {
    let name = wide(name);
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(name.as_ptr())) {
            Ok(handle) => {
                let _ = CloseHandle(handle);
                true
            }
            Err(_) => false,
        }
    }
}

pub fn translucenttb_running() -> bool {
    mutex_exists(TTB_MUTEX)
}

/// Asks TranslucentTB to repaint the taskbar after its region changed.
pub fn notify_translucenttb(taskbar: isize) {
    let worker = find_window("TTB_WorkerWindow", "TTB_WorkerWindow");
    if worker == 0 {
        return;
    }
    let name = wide("TTB_ForceRefreshTaskbar");
    unsafe {
        let msg = RegisterWindowMessageW(PCWSTR(name.as_ptr()));
        // Timeout so a stuck TranslucentTB cannot freeze the poll loop.
        SendMessageTimeoutW(hwnd(worker), msg, WPARAM(0), LPARAM(taskbar), SMTO_ABORTIFHUNG, 500, None);
    }
}

// ---- single instance --------------------------------------------------------

/// Same name as the C# version, so only one of the two runs at a time.
pub const INSTANCE_MUTEX: &str = "RoundedTB_SingleInstance_Mutex";

pub fn another_instance_running() -> bool {
    mutex_exists(INSTANCE_MUTEX)
}

/// Takes the single-instance lock. None when another instance holds it.
pub fn acquire_instance_lock() -> Option<HANDLE> {
    let name = wide(INSTANCE_MUTEX);
    unsafe {
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(handle)
    }
}

// ---- registry ---------------------------------------------------------------

fn reg_dword(root: HKEY, key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then_some(data)
}

/// Taskbar alignment from Explorer's settings: `TaskbarAl` == 1 is centred.
/// A missing value counts as not centred, like the C# version.
pub fn taskbar_is_centred() -> bool {
    reg_dword(
        HKEY_CURRENT_USER,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
        "TaskbarAl",
    ) == Some(1)
}

pub fn is_windows11() -> bool {
    roundedtb::os::is_windows11()
}
