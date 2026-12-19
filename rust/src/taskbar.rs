//! Finding the taskbars, measuring them and applying / removing their region
//! (port of the Win32 side of `Taskbar.cs`).

use std::time::Instant;

use crate::autohide::{DynamicState, SimpleState};
use crate::geometry::{self, Measured, Rect, RoundRect, Visible};
use crate::settings::Settings;
use crate::workarea;
use crate::uia::AppListXaml;
use crate::win;

pub struct Taskbar {
    pub hwnd: isize,
    pub tray_hwnd: isize,
    pub app_list_hwnd: isize,
    pub app_list_xaml: Option<AppListXaml>,
    /// The measurements the applied region was built from.
    pub m: Measured,
    /// Rebuild the region on the next tick even if nothing moved.
    pub ignored: bool,
    /// Simple-mode autohide has faded this taskbar out.
    pub hidden: bool,
    pub dynamic: DynamicState,
    pub simple: SimpleState,
    /// We applied a region and expect the window to still have one.
    pub region_applied: bool,
    pub region_lost_count: u32,
    pub region_lost_logged_at: Option<Instant>,
    /// `ShowSegmentsOnHover`: (tray, widgets) as last applied.
    pub hover: Option<(bool, bool)>,
}

impl Taskbar {
    fn new(hwnd: isize, tray_hwnd: isize, app_list_hwnd: isize, is_secondary: bool, with_uia: bool, guest_classes: &[String]) -> Self {
        let m = Measured {
            taskbar: win::window_rect(hwnd),
            app_list: win::window_rect(app_list_hwnd),
            tray: win::window_rect(tray_hwnd),
            guests: guest_rects(hwnd, guest_classes),
            scale: win::scale_factor(hwnd),
            is_secondary,
            has_tray: tray_hwnd != 0,
        };
        Self {
            hwnd,
            tray_hwnd,
            app_list_hwnd,
            app_list_xaml: if with_uia { AppListXaml::new(hwnd) } else { None },
            m,
            // A freshly found taskbar gets its region on the next tick.
            ignored: true,
            hidden: false,
            dynamic: DynamicState::default(),
            simple: SimpleState::default(),
            region_applied: false,
            region_lost_count: 0,
            region_lost_logged_at: None,
            hover: None,
        }
    }

    /// Fresh rects for this taskbar. The app list comes from the XAML tree
    /// when that answers, else from the legacy window.
    ///
    /// With `with_app_list` false the app list keeps its last measurement.
    /// Measuring it is by far the most expensive thing the poll does, and
    /// while the app list is not part of the region its position is not
    /// needed.
    pub fn measure(&self, with_app_list: bool, guest_classes: &[String]) -> Measured {
        let mut app_list = self.m.app_list;
        if with_app_list {
            app_list = win::window_rect(self.app_list_hwnd);
            if let Some(r) = self.app_list_xaml.as_ref().and_then(|x| x.rect()) {
                if r.width() > 0 {
                    app_list = r;
                }
            }
        }
        Measured {
            taskbar: win::window_rect(self.hwnd),
            app_list,
            tray: win::window_rect(self.tray_hwnd),
            guests: guest_rects(self.hwnd, guest_classes),
            ..self.m
        }
    }
}

/// Rects of the visible plug-in windows on this taskbar: every child window
/// with one of these classes.
pub fn guest_rects(taskbar: isize, classes: &[String]) -> [Rect; geometry::MAX_GUESTS] {
    let mut found = Vec::new();
    for class in classes.iter().filter(|c| !c.trim().is_empty()) {
        let mut guest = win::find_child(taskbar, 0, class);
        // The cap also ends the loop if the window list changes under us.
        while guest != 0 && found.len() < 16 {
            if win::is_visible(guest) {
                let r = win::window_rect(guest);
                if r.right > r.left && r.bottom > r.top {
                    found.push(r);
                }
            }
            guest = win::find_child(taskbar, guest, class);
        }
    }
    Measured::guest_slots(found)
}

pub fn main_taskbar() -> isize {
    win::find_child(0, 0, "Shell_TrayWnd")
}

pub fn secondary_taskbars() -> Vec<isize> {
    let mut list = Vec::new();
    let mut previous = 0;
    loop {
        let current = win::find_child(0, previous, "Shell_SecondaryTrayWnd");
        if current == 0 {
            return list;
        }
        list.push(current);
        previous = current;
    }
}

/// Finds every taskbar and its parts. Read-only: changes nothing on them.
/// Empty when Explorer's main taskbar does not exist right now.
pub fn discover(is_windows11: bool, with_uia: bool, guest_classes: &[String]) -> Vec<Taskbar> {
    let main = main_taskbar();
    if main == 0 {
        return Vec::new();
    }
    let tray = win::find_child(main, 0, "TrayNotifyWnd");
    let rebar = win::find_child(main, 0, "ReBarWindow32");
    let app_list = if rebar != 0 { win::find_child(rebar, 0, "MSTaskSwWClass") } else { 0 };
    let mut taskbars = vec![Taskbar::new(main, tray, app_list, false, with_uia, guest_classes)];

    for secondary in secondary_taskbars() {
        let tray = if is_windows11 {
            // The second XAML island of a secondary taskbar is its tray / clock.
            let bridge = "Windows.UI.Composition.DesktopWindowContentBridge";
            let first = win::find_child(secondary, 0, bridge);
            if first != 0 {
                win::find_child(secondary, first, bridge)
            } else {
                0
            }
        } else {
            win::find_child(secondary, 0, "TrayNotifyWnd")
        };
        // Windows 11 22H2 has several WorkerW children; one holds the app list.
        let mut app_list = 0;
        let mut worker = win::find_child(secondary, 0, "WorkerW");
        while worker != 0 {
            app_list = win::find_child(worker, 0, "MSTaskListWClass");
            if app_list != 0 {
                break;
            }
            worker = win::find_child(secondary, worker, "WorkerW");
        }
        taskbars.push(Taskbar::new(secondary, tray, app_list, true, with_uia, guest_classes));
    }
    taskbars
}

/// True when the set of taskbars is no longer the one we discovered.
pub fn count_or_handle_changed(count: usize, main: isize) -> bool {
    let current_main = main_taskbar();
    if current_main == 0 {
        return false;
    }
    current_main != main || 1 + secondary_taskbars().len() != count
}

/// The rounded rectangles that make up this taskbar's region for the given
/// measurements, plus whether the simple builder was used.
pub fn region_parts(settings: &Settings, m: &Measured, visible: Visible) -> (Vec<RoundRect>, bool) {
    if geometry::uses_simple_region(settings, m) {
        (vec![geometry::simple_region(settings, m)], true)
    } else {
        (geometry::dynamic_region(settings, m, visible), false)
    }
}

fn after_region_change(hwnd: isize, settings: &Settings) {
    if settings.composition_compat && settings.ttb_running {
        win::notify_translucenttb(hwnd);
    }
}

/// Applies the region for `tb.m` to the taskbar window.
pub fn apply(tb: &Taskbar, settings: &Settings) -> bool {
    let (parts, _) = region_parts(settings, &tb.m, tb.dynamic.visible);
    let ok = win::apply_region(tb.hwnd, &parts);
    after_region_change(tb.hwnd, settings);
    ok
}

/// Puts a taskbar window back the way Explorer made it: no region, full
/// alpha, not layered, taking clicks.
pub fn reset(hwnd: isize, settings: &Settings) {
    win::clear_region(hwnd);
    win::set_alpha(hwnd, 255);
    win::remove_ex_style(hwnd, win::LAYERED);
    win::remove_ex_style(hwnd, win::CLICK_THROUGH);
    after_region_change(hwnd, settings);
}

/// Resets every taskbar that exists right now, without relying on earlier
/// discovery. Used on exit.
pub fn reset_all(settings: &Settings) {
    let main = main_taskbar();
    if main != 0 {
        reset(main, settings);
    }
    for secondary in secondary_taskbars() {
        reset(secondary, settings);
    }
}

/// "Fill on maximise": drop the region while a maximised window (or the task
/// switcher, if enabled) is on this taskbar's monitor.
pub fn should_be_filled(hwnd: isize, settings: &Settings) -> bool {
    // With windows under the taskbar a maximised window is the normal case,
    // and the point is to keep the segments floating over it.
    if !settings.fill_on_maximise || settings.windows_under_taskbar {
        return false;
    }
    if settings.fill_on_task_switch && win::task_switcher_open() {
        return true;
    }
    win::monitor_has_maximised_window(hwnd)
}

// ---- maximised windows under the taskbar ------------------------------------

/// Makes the work area of this taskbar's monitor the whole monitor. True
/// when it had to be changed (at the start, or after Explorer put its own
/// work area back).
pub fn extend_work_area(hwnd: isize) -> bool {
    let Some((monitor, work)) = win::monitor_and_work_area(hwnd) else {
        return false;
    };
    work != monitor && move_work_area(hwnd, work, monitor)
}

/// Snap sizes windows to the room Explorer reserves for the taskbar, which
/// the work area does not change. Stretches windows snapped against the
/// taskbar to the monitor edge, as a maximised window is. Returns how many.
pub fn stretch_snapped_windows(hwnd: isize) -> usize {
    let Some((monitor, _)) = win::monitor_and_work_area(hwnd) else {
        return 0;
    };
    let reserved = workarea::reserved_work_area(monitor, win::window_rect(hwnd));
    snap_follow(hwnd, reserved, monitor)
}

fn snap_follow(hwnd: isize, from: Rect, to: Rect) -> usize {
    if from == to {
        return 0;
    }
    let mut moved = 0;
    for (w, window, frame) in win::snapped_windows_on_monitor_of(hwnd) {
        if let Some(target) = workarea::follow_snap(window, frame, from, to) {
            win::move_window(w, target);
            moved += 1;
        }
    }
    moved
}

/// Gives this taskbar's monitor back the work area Explorer would give it.
/// Leaves it alone unless it is still the whole monitor, as we left it.
pub fn restore_work_area(hwnd: isize) -> bool {
    let Some((monitor, work)) = win::monitor_and_work_area(hwnd) else {
        return false;
    };
    let reserved = workarea::reserved_work_area(monitor, win::window_rect(hwnd));
    if work != monitor || reserved == monitor {
        return false;
    }
    snap_follow(hwnd, monitor, reserved);
    move_work_area(hwnd, work, reserved)
}

/// Every taskbar that exists right now, without relying on discovery. Used on exit.
pub fn restore_all_work_areas() {
    let main = main_taskbar();
    if main != 0 {
        restore_work_area(main);
    }
    for secondary in secondary_taskbars() {
        restore_work_area(secondary);
    }
}

/// Sets the work area and takes the windows already maximised there along:
/// Windows only sizes a window to the work area when it is maximised.
fn move_work_area(hwnd: isize, from: Rect, to: Rect) -> bool {
    let maximised = win::maximised_windows_on_monitor_of(hwnd);
    if !win::set_work_area(to) {
        return false;
    }
    for w in maximised {
        win::move_window(w, workarea::follow_work_area(win::window_rect(w), from, to));
    }
    true
}
