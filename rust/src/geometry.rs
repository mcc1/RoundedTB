//! Pure maths: which rounded rectangles make up the taskbar's window region.
//!
//! Nothing in here touches Win32. Every function is a direct port of the C#
//! version's arithmetic (`Taskbar.UpdateSimpleTaskbar`, `UpdateDynamicTaskbar`,
//! `TaskbarRefreshRequired`, `CheckDynamicUpdateIsValid`,
//! `Background.GetSegmentScreenRect`), including its rounding, so both versions
//! produce the same region for the same measurements.

use crate::settings::{SegmentSettings, Settings};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }
    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
    /// Same rule as Win32 `PtInRect`: left/top inclusive, right/bottom exclusive.
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// The six arguments of `CreateRoundRectRgn`, in taskbar-window coordinates.
/// `right` and `bottom` are the exclusive corner GDI expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub radius: i32,
}

/// What was measured on one taskbar. All rects are screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Measured {
    pub taskbar: Rect,
    pub app_list: Rect,
    pub tray: Rect,
    /// Another program's widget hosted on the taskbar (Argus); zero when absent.
    pub guest: Rect,
    /// DPI / 96.
    pub scale: f64,
    pub is_secondary: bool,
    /// The taskbar has a tray window at all.
    pub has_tray: bool,
}

/// Which dynamic-mode segments are currently shown (autohide state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visible {
    pub app_list: bool,
    pub tray: bool,
    pub widgets: bool,
    pub clock: bool,
}

impl Visible {
    pub const ALL: Visible = Visible { app_list: true, tray: true, widgets: true, clock: true };
}

impl Default for Visible {
    fn default() -> Self {
        Self::ALL
    }
}

/// `Convert.ToInt32(double)`: round to nearest, ties to even.
pub fn to_int(value: f64) -> i32 {
    value.round_ties_even() as i32
}

/// The C# `EffectiveRegion`. `width` and `height` are really the right and
/// bottom edges; the names are kept so the port reads next to the original.
struct Effective {
    radius: i32,
    top: i32,
    left: i32,
    width: i32,
    height: i32,
}

fn effective(layout: &SegmentSettings, taskbar: &Rect, scale: f64) -> Effective {
    Effective {
        radius: to_int(layout.corner_radius as f64 * scale),
        top: to_int(layout.margin_top as f64 * scale),
        left: to_int(layout.margin_left as f64 * scale),
        width: to_int(taskbar.width() as f64 - layout.margin_right as f64 * scale) + 1,
        height: to_int(taskbar.height() as f64 - layout.margin_bottom as f64 * scale) + 1,
    }
}

/// Simple mode: the whole taskbar as one rounded rectangle inside its margins.
pub fn simple_region(settings: &Settings, m: &Measured) -> RoundRect {
    let e = effective(&settings.simple_taskbar_layout, &m.taskbar, m.scale);
    RoundRect { left: e.left, top: e.top, right: e.width, bottom: e.height, radius: e.radius }
}

/// Dynamic mode: one rounded rectangle per visible segment. The window region
/// is their union; an empty list means an empty region (everything hidden).
pub fn dynamic_region(settings: &Settings, m: &Measured, visible: Visible) -> Vec<RoundRect> {
    let s = m.scale;
    let tb = &m.taskbar;
    let tb_width = tb.width();
    let mut parts = Vec::with_capacity(5);

    let app = effective(&settings.dynamic_app_list_layout, tb, s);
    let mut tray = effective(&settings.dynamic_tray_layout, tb, s);
    // The tray gets 3 logical pixels of extra room on its left.
    tray.left = to_int(settings.dynamic_tray_layout.margin_left as f64 * s - 3.0 * s);

    if visible.app_list {
        if settings.is_centred {
            let left_margin = to_int(settings.dynamic_app_list_layout.margin_left as f64 * s);
            let right_margin = to_int(settings.dynamic_app_list_layout.margin_right as f64 * s);
            let app_left = m.app_list.left - tb.left;
            let app_right = m.app_list.right - tb.left;
            parts.push(RoundRect {
                left: (app_left - left_margin).max(0),
                top: app.top,
                right: (app_right + right_margin).min(tb_width),
                // No +1 here, unlike every other segment: the C# "centred" region
                // stores taskbarHeight - marginBottom and uses it as the bottom.
                bottom: to_int(
                    tb.height() as f64 - settings.dynamic_app_list_layout.margin_bottom as f64 * s,
                ),
                radius: app.radius,
            });
        } else {
            let mut distance_from_edge = tb.right - m.app_list.right - to_int(2.0 * s);
            distance_from_edge -= to_int(100.0 * s);
            if !settings.is_windows11 {
                distance_from_edge -= to_int(20.0 * s);
            }
            parts.push(RoundRect {
                left: app.left,
                top: app.top,
                right: app.width - distance_from_edge,
                bottom: app.height,
                radius: app.radius,
            });
        }
    }

    if settings.show_secondary_clock && m.is_secondary && visible.clock {
        let c = &settings.dynamic_secondary_clock_layout;
        // ClockWidth is not scaled in the left edge (it is in the width); the C#
        // version does the same.
        let left = tb_width - settings.clock_width - to_int(c.margin_left as f64 * s);
        let width = to_int(settings.clock_width as f64 * s - c.margin_right as f64 * s) + 1;
        parts.push(RoundRect {
            left,
            top: to_int(c.margin_top as f64 * s),
            right: width + left,
            bottom: to_int(tb.height() as f64 - c.margin_bottom as f64 * s) + 1,
            radius: to_int(c.corner_radius as f64 * s),
        });
    }

    // A guest widget is a child window of the taskbar, so it only shows where
    // the region lets it. Right before the tray it joins the tray's segment;
    // anywhere else (or with no tray segment) it gets its own, shaped like the
    // tray's. Either way it follows the tray's autohide state.
    let has_guest = m.guest.right > m.guest.left && visible.tray;
    let guest_left = m.guest.left - tb.left;
    let guest_right = m.guest.right - tb.left;
    let guest_padding = to_int(6.0 * s);
    let mut tray_region_left = (m.tray.left - tb.left) - tray.left;
    let show_tray = settings.show_tray && m.has_tray && visible.tray;
    let guest_joins_tray = has_guest
        && show_tray
        && guest_left < tray_region_left
        && guest_right + 2 * guest_padding >= tray_region_left;
    if guest_joins_tray {
        tray_region_left = (guest_left - guest_padding).max(0);
    } else if has_guest {
        parts.push(RoundRect {
            left: (guest_left - guest_padding).max(0),
            top: tray.top,
            right: guest_right + guest_padding + 1,
            bottom: tray.height,
            radius: tray.radius,
        });
    }

    if show_tray {
        parts.push(RoundRect {
            left: tray_region_left,
            top: tray.top,
            right: tray.width,
            bottom: tray.height,
            radius: tray.radius,
        });
    }

    if settings.show_widgets && visible.widgets {
        let w = &settings.dynamic_widgets_layout;
        parts.push(RoundRect {
            left: to_int(w.margin_left as f64 * s),
            top: to_int(w.margin_top as f64 * s),
            right: to_int(settings.widgets_width as f64 * s - w.margin_right as f64 * s) + 1,
            bottom: to_int(tb.height() as f64 - w.margin_bottom as f64 * s) + 1,
            radius: to_int(w.corner_radius as f64 * s),
        });
    }

    parts
}

/// In dynamic mode, a taskbar whose app list nearly touches the tray is "full"
/// and is drawn as one simple region instead of separate segments.
pub fn taskbar_is_full(m: &Measured) -> bool {
    let gap = m.tray.left - m.app_list.right;
    (gap as f64) <= m.scale * 25.0 && gap > 0 && m.tray.left != 0
}

/// Which region builder applies to this taskbar right now.
pub fn uses_simple_region(settings: &Settings, m: &Measured) -> bool {
    !settings.is_dynamic || taskbar_is_full(m)
}

/// Whether new measurements differ enough from the applied ones to rebuild.
pub fn refresh_required(current: &Measured, new: &Measured, is_dynamic: bool) -> bool {
    let taskbar_changed = current.taskbar != new.taskbar;
    if !is_dynamic {
        return taskbar_changed;
    }
    let app_list_changed = current.app_list != new.app_list;
    // The tray's left edge jitters by a few pixels; ignore up to 5.
    let tray_changed = !((current.tray.left - new.tray.left).abs() <= 5
        && current.tray.top == new.tray.top
        && current.tray.right == new.tray.right
        && current.tray.bottom == new.tray.bottom);
    let guest_changed = current.guest != new.guest;
    taskbar_changed || app_list_changed || tray_changed || guest_changed
}

/// Rejects measurements taken mid-animation or mid-layout that would produce
/// a nonsense region (app list overlapping the tray, a sliver, the full width).
pub fn dynamic_update_valid(current_scale: f64, new: &Measured) -> bool {
    let app_width = new.app_list.width();
    let has_tray_rect = new.tray.left != 0;
    if new.app_list.right >= new.tray.left && has_tray_rect {
        return false;
    }
    if app_width == new.tray.left && has_tray_rect {
        return false;
    }
    if (app_width as f64) <= 20.0 * current_scale && app_width != 0 {
        return false;
    }
    if app_width >= new.taskbar.width() && app_width != 0 {
        return false;
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    AppList,
    Tray,
    Widgets,
    Clock,
}

/// Screen rect where a dynamic-mode segment is (or would be) for hover
/// testing. A hidden segment answers only on a 2px strip at the bottom edge,
/// which is how the user brings it back.
pub fn segment_hover_rect(settings: &Settings, m: &Measured, segment: Segment, hidden: bool) -> Rect {
    let tb = m.taskbar;
    let widgets_w = to_int(settings.widgets_width as f64 * m.scale);
    let clock_w = to_int(settings.clock_width as f64 * m.scale);
    let mut rect = match segment {
        Segment::AppList => {
            // The middle of the taskbar, minus what widgets / tray / clock occupy.
            let mut left = tb.left;
            let mut right = tb.right;
            if settings.show_widgets {
                left = tb.left + widgets_w;
            }
            if settings.show_tray && m.has_tray && m.tray.left > 0 {
                right = m.tray.left;
            }
            if settings.show_secondary_clock && m.is_secondary {
                right = right.min(tb.right - clock_w);
            }
            Rect::new(left, tb.top, right, tb.bottom)
        }
        Segment::Tray => {
            let mut rect = m.tray;
            // A guest widget right before the tray shares the tray's segment.
            if m.guest.right > m.guest.left
                && m.guest.left < rect.left
                && ((rect.left - m.guest.right) as f64) <= 16.0 * m.scale
            {
                rect.left = m.guest.left;
            }
            rect
        }
        Segment::Widgets => Rect::new(tb.left, tb.top, tb.left + widgets_w, tb.bottom),
        Segment::Clock => Rect::new(tb.right - clock_w, tb.top, tb.right, tb.bottom),
    };
    if hidden && rect.bottom > rect.top {
        rect.top = rect.bottom - 2;
    }
    rect
}

/// `ShowSegmentsOnHover`: whether the tray and the widgets segment show
/// right now, as (tray, widgets). Each shows only while the cursor is over
/// where it sits: the tray window, and the first 168 logical pixels of the
/// taskbar for the widgets. `None` while the tray has not been located, as
/// in the C# version, which then leaves the saved switches alone.
pub fn hover_segments(m: &Measured, cursor: (i32, i32)) -> Option<(bool, bool)> {
    if m.tray.left == 0 {
        return None;
    }
    let widgets = Rect { right: m.taskbar.left + to_int(168.0 * m.scale), ..m.taskbar };
    Some((m.tray.contains(cursor.0, cursor.1), widgets.contains(cursor.0, cursor.1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user's setup: 5120x1440, taskbar 48px high at the bottom, 100% scale.
    fn ultrawide() -> Measured {
        Measured {
            taskbar: Rect::new(0, 1392, 5120, 1440),
            app_list: Rect::new(2200, 1392, 2920, 1440),
            tray: Rect::new(4800, 1392, 5120, 1440),
            guest: Rect::default(),
            scale: 1.0,
            is_secondary: false,
            has_tray: true,
        }
    }

    fn dynamic_settings() -> Settings {
        let mut s = Settings::defaults(true);
        s.is_dynamic = true;
        s.is_centred = true;
        s.show_tray = true;
        s.dynamic_app_list_layout.corner_radius = 5;
        s
    }

    #[test]
    fn to_int_rounds_half_to_even_like_convert_toint32() {
        assert_eq!(to_int(4.5), 4);
        assert_eq!(to_int(5.5), 6);
        assert_eq!(to_int(3.75), 4);
        assert_eq!(to_int(-0.5), 0);
        assert_eq!(to_int(8.75), 9);
    }

    #[test]
    fn simple_region_at_100_percent() {
        let s = Settings::defaults(true);
        // left 3, top 3, right 5120-3+1, bottom 48-3+1, radius 7
        assert_eq!(
            simple_region(&s, &ultrawide()),
            RoundRect { left: 3, top: 3, right: 5118, bottom: 46, radius: 7 }
        );
    }

    #[test]
    fn simple_region_scales_with_dpi() {
        let s = Settings::defaults(true);
        let m = Measured {
            taskbar: Rect::new(0, 2088, 3840, 2160),
            scale: 1.5,
            ..Default::default()
        };
        // 3*1.5 = 4.5 -> 4 (ties to even); 7*1.5 = 10.5 -> 10;
        // right = round(3840-4.5)+1 = 3836 (3835.5 -> 3836) + 1 = 3837
        // bottom = round(72-4.5)+1 = 68 (67.5 -> 68) + 1 = 69
        assert_eq!(
            simple_region(&s, &m),
            RoundRect { left: 4, top: 4, right: 3837, bottom: 69, radius: 10 }
        );
    }

    #[test]
    fn simple_region_is_relative_to_the_taskbar_not_the_screen() {
        let s = Settings::defaults(true);
        let mut m = ultrawide();
        m.taskbar = Rect::new(-1920, 1032, 0, 1080);
        assert_eq!(
            simple_region(&s, &m),
            RoundRect { left: 3, top: 3, right: 1918, bottom: 46, radius: 7 }
        );
    }

    #[test]
    fn dynamic_centred_app_list_and_tray() {
        let parts = dynamic_region(&dynamic_settings(), &ultrawide(), Visible::ALL);
        assert_eq!(
            parts,
            vec![
                // app list: measured rect grown by the margins, bottom = 48-3 (no +1)
                RoundRect { left: 2197, top: 3, right: 2923, bottom: 45, radius: 5 },
                // tray: left = 4800 - (3 - 3) = 4800, right 5118, bottom 46
                RoundRect { left: 4800, top: 3, right: 5118, bottom: 46, radius: 7 },
            ]
        );
    }

    #[test]
    fn dynamic_centred_app_list_is_clamped_to_the_taskbar() {
        let mut m = ultrawide();
        m.app_list = Rect::new(1, 1392, 5119, 1440);
        m.tray = Rect::default();
        m.has_tray = false;
        let parts = dynamic_region(&dynamic_settings(), &m, Visible::ALL);
        assert_eq!(parts, vec![RoundRect { left: 0, top: 3, right: 5120, bottom: 45, radius: 5 }]);
    }

    #[test]
    fn dynamic_left_aligned_app_list() {
        let mut s = dynamic_settings();
        s.is_centred = false;
        let mut m = ultrawide();
        m.app_list = Rect::new(0, 1392, 900, 1440);
        // distance = 5120 - 900 - 2 - 100 = 4118; right = 5118 - 4118 = 1000
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts[0], RoundRect { left: 3, top: 3, right: 1000, bottom: 46, radius: 5 });
    }

    #[test]
    fn dynamic_left_aligned_on_windows_10_leaves_room_for_the_grab_handle() {
        let mut s = dynamic_settings();
        s.is_centred = false;
        s.is_windows11 = false;
        let mut m = ultrawide();
        m.app_list = Rect::new(0, 1392, 900, 1440);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts[0].right, 1020);
    }

    #[test]
    fn hidden_segments_are_left_out() {
        let s = dynamic_settings();
        let only_tray = Visible { app_list: false, ..Visible::ALL };
        let parts = dynamic_region(&s, &ultrawide(), only_tray);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].left, 4800);

        let nothing = Visible { app_list: false, tray: false, widgets: false, clock: false };
        assert!(dynamic_region(&s, &ultrawide(), nothing).is_empty());
    }

    #[test]
    fn tray_segment_needs_the_setting_and_a_tray_window() {
        let mut s = dynamic_settings();
        s.show_tray = false;
        assert_eq!(dynamic_region(&s, &ultrawide(), Visible::ALL).len(), 1);
        let s = dynamic_settings();
        let mut m = ultrawide();
        m.has_tray = false;
        assert_eq!(dynamic_region(&s, &m, Visible::ALL).len(), 1);
    }

    #[test]
    fn widgets_segment() {
        let mut s = dynamic_settings();
        s.show_widgets = true;
        let parts = dynamic_region(&s, &ultrawide(), Visible::ALL);
        // 168 - 3 + 1 = 166
        assert_eq!(*parts.last().unwrap(), RoundRect { left: 3, top: 3, right: 166, bottom: 46, radius: 7 });
        let hidden = Visible { widgets: false, ..Visible::ALL };
        assert_eq!(dynamic_region(&s, &ultrawide(), hidden).len(), 2);
    }

    #[test]
    fn secondary_clock_only_on_secondary_taskbars() {
        let mut s = dynamic_settings();
        s.show_secondary_clock = true;
        s.show_tray = false;
        let mut m = ultrawide();
        assert_eq!(dynamic_region(&s, &m, Visible::ALL).len(), 1);
        m.is_secondary = true;
        let parts = dynamic_region(&s, &m, Visible::ALL);
        // left = 5120 - 110 - 3 = 5007; width = 110 - 3 + 1 = 108; right = 5115
        assert_eq!(parts[1], RoundRect { left: 5007, top: 3, right: 5115, bottom: 46, radius: 7 });
    }

    #[test]
    fn guest_next_to_the_tray_joins_the_tray_segment() {
        let mut m = ultrawide();
        // Ends 4px before the tray; 2*6 padding reaches it.
        m.guest = Rect::new(4600, 1392, 4796, 1440);
        let parts = dynamic_region(&dynamic_settings(), &m, Visible::ALL);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1], RoundRect { left: 4594, top: 3, right: 5118, bottom: 46, radius: 7 });
    }

    #[test]
    fn guest_elsewhere_gets_its_own_segment() {
        let mut m = ultrawide();
        m.guest = Rect::new(100, 1392, 300, 1440);
        let parts = dynamic_region(&dynamic_settings(), &m, Visible::ALL);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[1], RoundRect { left: 94, top: 3, right: 307, bottom: 46, radius: 7 });
        assert_eq!(parts[2].left, 4800);
    }

    #[test]
    fn guest_with_the_tray_segment_off_still_shows_but_follows_tray_autohide() {
        let mut s = dynamic_settings();
        s.show_tray = false;
        let mut m = ultrawide();
        m.guest = Rect::new(4600, 1392, 4796, 1440);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1], RoundRect { left: 4594, top: 3, right: 4803, bottom: 46, radius: 7 });

        let tray_hidden = Visible { tray: false, ..Visible::ALL };
        assert_eq!(dynamic_region(&s, &m, tray_hidden).len(), 1);
    }

    #[test]
    fn full_taskbar_falls_back_to_the_simple_region() {
        let s = dynamic_settings();
        let mut m = ultrawide();
        assert!(!uses_simple_region(&s, &m));
        m.app_list.right = 4780; // 20px gap
        assert!(taskbar_is_full(&m));
        assert!(uses_simple_region(&s, &m));
        m.app_list.right = 4774; // 26px gap
        assert!(!taskbar_is_full(&m));
        m.app_list.right = 4800; // touching: gap 0 is not "full"
        assert!(!taskbar_is_full(&m));
        let mut simple = s.clone();
        simple.is_dynamic = false;
        assert!(uses_simple_region(&simple, &ultrawide()));
    }

    #[test]
    fn refresh_in_simple_mode_only_watches_the_taskbar_rect() {
        let a = ultrawide();
        let mut b = a;
        b.app_list.right += 50;
        assert!(!refresh_required(&a, &b, false));
        assert!(refresh_required(&a, &b, true));
        b = a;
        b.taskbar.top -= 1;
        assert!(refresh_required(&a, &b, false));
    }

    #[test]
    fn refresh_tolerates_small_tray_jitter() {
        let a = ultrawide();
        let mut b = a;
        b.tray.left += 5;
        assert!(!refresh_required(&a, &b, true));
        b.tray.left += 1;
        assert!(refresh_required(&a, &b, true));
        b = a;
        b.guest = Rect::new(1, 2, 3, 4);
        assert!(refresh_required(&a, &b, true));
    }

    #[test]
    fn implausible_measurements_are_rejected() {
        let ok = ultrawide();
        assert!(dynamic_update_valid(1.0, &ok));

        let mut overlapping = ok;
        overlapping.app_list.right = 4800;
        assert!(!dynamic_update_valid(1.0, &overlapping));

        let mut sliver = ok;
        sliver.app_list = Rect::new(2500, 1392, 2520, 1440);
        assert!(!dynamic_update_valid(1.0, &sliver));

        let mut whole = ok;
        whole.app_list = Rect::new(0, 1392, 5120, 1440);
        whole.tray = Rect::default();
        assert!(!dynamic_update_valid(1.0, &whole));

        // No app list measurement at all (width 0) passes, as in the C# version.
        let mut none = ok;
        none.app_list = Rect::default();
        assert!(dynamic_update_valid(1.0, &none));
    }

    #[test]
    fn hover_rects() {
        let mut s = dynamic_settings();
        let m = ultrawide();
        assert_eq!(
            segment_hover_rect(&s, &m, Segment::AppList, false),
            Rect::new(0, 1392, 4800, 1440)
        );
        s.show_widgets = true;
        assert_eq!(
            segment_hover_rect(&s, &m, Segment::AppList, true),
            Rect::new(168, 1438, 4800, 1440)
        );
        assert_eq!(segment_hover_rect(&s, &m, Segment::Tray, false), m.tray);
        assert_eq!(
            segment_hover_rect(&s, &m, Segment::Widgets, false),
            Rect::new(0, 1392, 168, 1440)
        );
        assert_eq!(
            segment_hover_rect(&s, &m, Segment::Clock, true),
            Rect::new(5010, 1438, 5120, 1440)
        );
    }

    #[test]
    fn hovering_a_guest_beside_the_tray_counts_as_the_tray() {
        let s = dynamic_settings();
        let mut m = ultrawide();
        m.guest = Rect::new(4600, 1392, 4790, 1440);
        assert_eq!(segment_hover_rect(&s, &m, Segment::Tray, false).left, 4600);
        m.guest = Rect::new(4000, 1392, 4200, 1440);
        assert_eq!(segment_hover_rect(&s, &m, Segment::Tray, false).left, 4800);
    }

    #[test]
    fn rect_contains_matches_ptinrect() {
        let r = Rect::new(10, 10, 20, 20);
        assert!(r.contains(10, 10));
        assert!(r.contains(19, 19));
        assert!(!r.contains(20, 19));
        assert!(!r.contains(19, 20));
    }

    #[test]
    fn hover_shows_only_the_segment_under_the_cursor() {
        let m = Measured {
            taskbar: Rect { left: 0, top: 1392, right: 5120, bottom: 1440 },
            tray: Rect { left: 4800, top: 1392, right: 5120, bottom: 1440 },
            scale: 1.0,
            has_tray: true,
            ..Measured::default()
        };
        assert_eq!(hover_segments(&m, (4900, 1400)), Some((true, false)));
        assert_eq!(hover_segments(&m, (100, 1400)), Some((false, true)));
        assert_eq!(hover_segments(&m, (168, 1400)), Some((false, false)));
        assert_eq!(hover_segments(&m, (2000, 700)), Some((false, false)));
    }

    #[test]
    fn hover_widgets_area_scales_and_follows_the_taskbar() {
        let m = Measured {
            taskbar: Rect { left: -1920, top: 1032, right: 0, bottom: 1080 },
            tray: Rect { left: -300, top: 1032, right: 0, bottom: 1080 },
            scale: 1.5,
            has_tray: true,
            ..Measured::default()
        };
        assert_eq!(hover_segments(&m, (-1920 + 251, 1040)), Some((false, true)));
        assert_eq!(hover_segments(&m, (-1920 + 252, 1040)), Some((false, false)));
    }

    #[test]
    fn hover_does_nothing_until_the_tray_is_found() {
        let m = Measured { taskbar: Rect { left: 0, top: 0, right: 100, bottom: 40 }, scale: 1.0, ..Measured::default() };
        assert_eq!(hover_segments(&m, (10, 10)), None);
    }
}
