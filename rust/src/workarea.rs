//! "Maximised windows go under the taskbar": the monitor's work area is made
//! the whole monitor, so a maximised window fills the screen and the taskbar
//! (always on top) floats over it. Pure arithmetic only; the calls that read
//! and set the work area live in the tray program.

use crate::geometry::Rect;

/// Thinner than this, a taskbar on the monitor edge is Windows' own
/// auto-hidden taskbar, which reserves no room.
const MIN_RESERVING_THICKNESS: i32 = 4;

/// The work area Explorer gives a monitor with this taskbar on it: the
/// monitor minus the strip the taskbar sits in along the edge it touches.
pub fn reserved_work_area(monitor: Rect, taskbar: Rect) -> Rect {
    let mut work = monitor;
    let horizontal = taskbar.width() >= taskbar.height();
    if horizontal {
        let top = taskbar.top.max(monitor.top);
        let bottom = taskbar.bottom.min(monitor.bottom);
        if bottom - top < MIN_RESERVING_THICKNESS {
            return work;
        }
        if taskbar.bottom >= monitor.bottom {
            work.bottom = top;
        } else if taskbar.top <= monitor.top {
            work.top = bottom;
        }
    } else {
        let left = taskbar.left.max(monitor.left);
        let right = taskbar.right.min(monitor.right);
        if right - left < MIN_RESERVING_THICKNESS {
            return work;
        }
        if taskbar.right >= monitor.right {
            work.right = left;
        } else if taskbar.left <= monitor.left {
            work.left = right;
        }
    }
    work
}

/// Where a maximised window goes when the work area changes from `from` to
/// `to`: every edge moves by as much as the work area's edge moved, which
/// keeps the frame overhang Windows gives maximised windows.
pub fn follow_work_area(window: Rect, from: Rect, to: Rect) -> Rect {
    Rect::new(
        window.left + (to.left - from.left),
        window.top + (to.top - from.top),
        window.right + (to.right - from.right),
        window.bottom + (to.bottom - from.bottom),
    )
}

/// How far a snapped window's visible edge may sit from the work area's edge
/// and still count as touching it (Snap leaves it a pixel off at times).
const SNAP_TOLERANCE: i32 = 1;

/// Snap (Win+arrow, Snap layouts, dragging to an edge) sizes windows to the
/// room Explorer reserves, not to the work area. For a snapped window whose
/// visible frame touches an edge of `from` where `from` and `to` differ,
/// returns its window rect with that edge moved by as much as the area
/// edge moves. `None` when it touches no such edge.
pub fn follow_snap(window: Rect, frame: Rect, from: Rect, to: Rect) -> Option<Rect> {
    let touches = |a: i32, b: i32| (a - b).abs() <= SNAP_TOLERANCE;
    let mut moved = window;
    let mut any = false;
    if from.bottom != to.bottom && touches(frame.bottom, from.bottom) {
        moved.bottom += to.bottom - frame.bottom;
        any = true;
    }
    if from.top != to.top && touches(frame.top, from.top) {
        moved.top += to.top - frame.top;
        any = true;
    }
    if from.left != to.left && touches(frame.left, from.left) {
        moved.left += to.left - frame.left;
        any = true;
    }
    if from.right != to.right && touches(frame.right, from.right) {
        moved.right += to.right - frame.right;
        any = true;
    }
    any.then_some(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Rect = Rect::new(0, 0, 5120, 1440);

    #[test]
    fn a_bottom_taskbar_reserves_its_height() {
        let tb = Rect::new(0, 1392, 5120, 1440);
        assert_eq!(reserved_work_area(MONITOR, tb), Rect::new(0, 0, 5120, 1392));
    }

    #[test]
    fn a_secondary_monitor_left_of_the_main_one() {
        let monitor = Rect::new(-1920, 0, 0, 1080);
        let tb = Rect::new(-1920, 1032, 0, 1080);
        assert_eq!(reserved_work_area(monitor, tb), Rect::new(-1920, 0, 0, 1032));
    }

    #[test]
    fn top_left_and_right_taskbars() {
        assert_eq!(reserved_work_area(MONITOR, Rect::new(0, 0, 5120, 48)), Rect::new(0, 48, 5120, 1440));
        assert_eq!(reserved_work_area(MONITOR, Rect::new(0, 0, 60, 1440)), Rect::new(60, 0, 5120, 1440));
        assert_eq!(reserved_work_area(MONITOR, Rect::new(5060, 0, 5120, 1440)), Rect::new(0, 0, 5060, 1440));
    }

    #[test]
    fn windows_own_auto_hidden_taskbar_reserves_nothing() {
        let tb = Rect::new(0, 1438, 5120, 1486);
        assert_eq!(reserved_work_area(MONITOR, tb), MONITOR);
    }

    #[test]
    fn a_maximised_window_grows_and_shrinks_with_the_work_area() {
        let reserved = Rect::new(-1920, 0, 0, 1032);
        let full = Rect::new(-1920, 0, 0, 1080);
        let maximised = Rect::new(-1928, -8, 8, 1040);
        let grown = follow_work_area(maximised, reserved, full);
        assert_eq!(grown, Rect::new(-1928, -8, 8, 1088));
        assert_eq!(follow_work_area(grown, full, reserved), maximised);
    }

    #[test]
    fn a_window_snapped_to_the_bottom_grows_to_the_monitor_edge() {
        let reserved = Rect::new(0, 0, 5120, 1392);
        // Window rect with the invisible resize border around the visible frame.
        let window = Rect::new(-7, 0, 2567, 1399);
        let frame = Rect::new(0, 0, 2560, 1392);
        assert_eq!(follow_snap(window, frame, reserved, MONITOR), Some(Rect::new(-7, 0, 2567, 1447)));
    }

    #[test]
    fn snap_one_pixel_short_still_counts() {
        let reserved = Rect::new(5120, 0, 7040, 1032);
        let monitor = Rect::new(5120, 0, 7040, 1080);
        let frame = Rect::new(5120, 0, 6080, 1033);
        let window = Rect::new(5113, 0, 6087, 1040);
        assert_eq!(follow_snap(window, frame, reserved, monitor), Some(Rect::new(5113, 0, 6087, 1087)));
    }

    #[test]
    fn a_window_snapped_to_the_top_half_is_left_alone() {
        let reserved = Rect::new(0, 0, 5120, 1392);
        let frame = Rect::new(0, 0, 2560, 696);
        assert_eq!(follow_snap(Rect::new(-7, 0, 2567, 703), frame, reserved, MONITOR), None);
    }

    #[test]
    fn turning_it_off_shrinks_the_window_back() {
        let reserved = Rect::new(0, 0, 5120, 1392);
        let window = Rect::new(-7, 0, 2567, 1447);
        let frame = Rect::new(0, 0, 2560, 1440);
        assert_eq!(follow_snap(window, frame, MONITOR, reserved), Some(Rect::new(-7, 0, 2567, 1399)));
    }

    #[test]
    fn nothing_moves_when_explorer_reserves_nothing() {
        let frame = Rect::new(0, 0, 2560, 1440);
        assert_eq!(follow_snap(Rect::new(-7, 0, 2567, 1447), frame, MONITOR, MONITOR), None);
    }
}
