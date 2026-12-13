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

/// How many plug-in windows one taskbar is measured for.
pub const MAX_GUESTS: usize = 4;

/// What was measured on one taskbar. All rects are screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Measured {
    pub taskbar: Rect,
    pub app_list: Rect,
    pub tray: Rect,
    /// Other programs' widgets hosted on the taskbar (plug-ins such as
    /// Argus), left to right; unused slots are zero.
    pub guests: [Rect; MAX_GUESTS],
    /// DPI / 96.
    pub scale: f64,
    pub is_secondary: bool,
    /// The taskbar has a tray window at all.
    pub has_tray: bool,
}

impl Measured {
    /// The plug-in windows that are there.
    pub fn present_guests(&self) -> impl DoubleEndedIterator<Item = &Rect> {
        self.guests.iter().filter(|g| g.right > g.left)
    }

    /// Puts up to `MAX_GUESTS` rects into the slots, left to right.
    pub fn guest_slots(mut found: Vec<Rect>) -> [Rect; MAX_GUESTS] {
        found.sort_by_key(|r| r.left);
        let mut slots = [Rect::default(); MAX_GUESTS];
        for (slot, rect) in slots.iter_mut().zip(found) {
            *slot = rect;
        }
        slots
    }
}

/// Which dynamic-mode segments are currently shown (autohide state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visible {
    pub app_list: bool,
    pub tray: bool,
    pub widgets: bool,
    pub clock: bool,
    pub guests: bool,
}

impl Visible {
    pub const ALL: Visible = Visible { app_list: true, tray: true, widgets: true, clock: true, guests: true };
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
    // How far the tray segment's left edge is cut in from the tray itself.
    // At the default margin of 3 it sits right on it; less reaches outwards.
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

    // A plug-in is a child window of the taskbar, so it only shows where the
    // region lets it.
    let mut tray_region_left = (m.tray.left - tb.left) + tray.left;
    let show_tray = settings.show_tray && m.has_tray && visible.tray;
    if settings.guests_join_tray {
        // Part of the tray segment: it starts at the leftmost plug-in of the
        // row that leads up to the tray, with the tray's left margin applied
        // there. One that sits elsewhere gets a piece of the tray's shape.
        if show_tray {
            let six = to_int(6.0 * s);
            let mut row_start = m.tray.left - tb.left;
            for guest in m.present_guests().rev() {
                let (left, right) = (guest.left - tb.left, guest.right - tb.left);
                if left < row_start && right + to_int(12.0 * s) >= row_start {
                    row_start = left;
                    tray_region_left = left + tray.left;
                } else {
                    parts.push(RoundRect {
                        left: (left - six).max(0),
                        top: tray.top,
                        right: right + six + 1,
                        bottom: tray.height,
                        radius: tray.radius,
                    });
                }
            }
        }
    } else if settings.show_guests && visible.guests {
        // Each gets a piece shaped by the plug-in layout. Its sides sit 9
        // logical pixels out from the plug-in, less the margin, so a larger
        // margin cuts in like on every other segment.
        let g = &settings.dynamic_guest_layout;
        let out_left = to_int((9 - g.margin_left) as f64 * s);
        let out_right = to_int((9 - g.margin_right) as f64 * s);
        // The piece to the right of the one being placed starts here; the
        // tray segment to begin with. A plug-in that comes within 6 logical
        // pixels of it reaches under its rounded corners, so the two read as
        // one block with no gap. Right to left, so a row of them chains.
        let mut neighbour = show_tray.then_some((tray_region_left, tray.radius));
        let mut guest_parts = Vec::new();
        for guest in m.present_guests().rev() {
            let left = (guest.left - tb.left - out_left).max(0);
            let mut right = guest.right - tb.left + out_right + 1;
            if let Some((start, radius)) = neighbour {
                if left < start && right + to_int(6.0 * s) >= start {
                    right = start + radius + 1;
                }
            }
            let radius = to_int(g.corner_radius as f64 * s);
            if right > left {
                guest_parts.push(RoundRect {
                    left,
                    top: to_int(g.margin_top as f64 * s),
                    right,
                    bottom: to_int(tb.height() as f64 - g.margin_bottom as f64 * s) + 1,
                    radius,
                });
            }
            neighbour = Some((left, radius));
        }
        parts.extend(guest_parts.into_iter().rev());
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
    let guest_changed = current.guests != new.guests;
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
    Guests,
}

/// Screen rect where a dynamic-mode segment is (or would be) for hover
/// testing, before plug-ins are taken into account (`segment_hovered` does
/// that). A hidden segment answers only on a 2px strip at the bottom edge,
/// which is how the user brings it back.
pub fn segment_hover_rect(settings: &Settings, m: &Measured, segment: Segment, hidden: bool) -> Rect {
    let tb = m.taskbar;
    let widgets_w = to_int(settings.widgets_width as f64 * m.scale);
    let clock_w = to_int(settings.clock_width as f64 * m.scale);
    let rect = match segment {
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
        Segment::Tray => m.tray,
        Segment::Widgets => Rect::new(tb.left, tb.top, tb.left + widgets_w, tb.bottom),
        Segment::Clock => Rect::new(tb.right - clock_w, tb.top, tb.right, tb.bottom),
        // From the first plug-in to the last; nothing when there are none.
        Segment::Guests => match (m.present_guests().next(), m.present_guests().next_back()) {
            (Some(first), Some(last)) => Rect::new(first.left, tb.top, last.right, tb.bottom),
            _ => Rect::default(),
        },
    };
    bottom_strip(rect, hidden)
}

fn bottom_strip(mut rect: Rect, hidden: bool) -> Rect {
    if hidden && rect.bottom > rect.top {
        rect.top = rect.bottom - 2;
    }
    rect
}

/// Whether the cursor is in the column of the taskbar a plug-in occupies.
fn over_guest(m: &Measured, cursor: (i32, i32), hidden: bool) -> bool {
    m.present_guests().any(|g| {
        bottom_strip(Rect::new(g.left, m.taskbar.top, g.right, m.taskbar.bottom), hidden).contains(cursor.0, cursor.1)
    })
}

/// Whether plug-ins have a place of their own on the taskbar with these
/// settings (shown as their own segment, or as part of a tray that is on).
fn guests_claim_their_place(settings: &Settings, m: &Measured) -> bool {
    if settings.guests_join_tray {
        settings.show_tray && m.has_tray
    } else {
        settings.show_guests
    }
}

/// Whether the cursor counts as hovering `segment` for autohide. No point of
/// the taskbar belongs to two segments: where a plug-in sits it is the
/// plug-ins' (or the tray's, when they are part of it) and nobody else's, so
/// hovering one segment never reveals another.
pub fn segment_hovered(settings: &Settings, m: &Measured, segment: Segment, hidden: bool, cursor: (i32, i32)) -> bool {
    let claimed = guests_claim_their_place(settings, m);
    let joined = settings.guests_join_tray;
    match segment {
        Segment::Guests => claimed && !joined && over_guest(m, cursor, hidden),
        Segment::Tray if claimed && joined => {
            over_guest(m, cursor, hidden) || bottom_strip(m.tray, hidden).contains(cursor.0, cursor.1)
        }
        _ => {
            !(claimed && over_guest(m, cursor, false))
                && segment_hover_rect(settings, m, segment, hidden).contains(cursor.0, cursor.1)
        }
    }
}

/// `ShowSegmentsOnHover`: whether the tray and the widgets segment show
/// right now, as (tray, widgets). Each shows only while the cursor is over
/// where it sits: the tray window (and the plug-ins that are part of it), and
/// the first 168 logical pixels of the taskbar for the widgets. `None` while
/// the tray has not been located, as in the C# version, which then leaves
/// the saved switches alone.
pub fn hover_segments(settings: &Settings, m: &Measured, cursor: (i32, i32)) -> Option<(bool, bool)> {
    if m.tray.left == 0 {
        return None;
    }
    let widgets = Rect { right: m.taskbar.left + to_int(168.0 * m.scale), ..m.taskbar };
    let tray = m.tray.contains(cursor.0, cursor.1) || (settings.guests_join_tray && over_guest(m, cursor, false));
    Some((tray, widgets.contains(cursor.0, cursor.1) && !tray))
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
            guests: [Rect::default(); MAX_GUESTS],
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

        let nothing = Visible { app_list: false, tray: false, widgets: false, clock: false, guests: false };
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
    fn guest_next_to_the_tray_reaches_under_the_tray_segment() {
        let mut m = ultrawide();
        // Ends 4px before the tray: close enough to close the gap.
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        let parts = dynamic_region(&dynamic_settings(), &m, Visible::ALL);
        assert_eq!(parts.len(), 3);
        // Past the tray segment's rounded corners (radius 7), so no notch shows.
        assert_eq!(parts[1], RoundRect { left: 4594, top: 3, right: 4808, bottom: 46, radius: 7 });
        assert_eq!(parts[2], RoundRect { left: 4800, top: 3, right: 5118, bottom: 46, radius: 7 });
    }

    #[test]
    fn a_plug_in_beside_the_tray_keeps_its_own_shape() {
        let mut s = dynamic_settings();
        s.dynamic_guest_layout = SegmentSettings { corner_radius: 2, margin_top: 10, margin_left: 9, margin_bottom: 12, margin_right: 3, auto_hide: 0 };
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts[1], RoundRect { left: 4600, top: 10, right: 4808, bottom: 37, radius: 2 });
        // A right margin large enough pulls it away from the tray.
        s.dynamic_guest_layout.margin_right = 20;
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts[1].right, 4796 - 11 + 1);
    }

    #[test]
    fn a_larger_margin_always_cuts_in() {
        let mut s = dynamic_settings();
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(100, 1392, 300, 1440)]);
        let before = dynamic_region(&s, &m, Visible::ALL);
        s.dynamic_tray_layout.margin_left += 10;
        s.dynamic_guest_layout.margin_left += 10;
        s.dynamic_guest_layout.margin_right += 10;
        let after = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(after[1].left, before[1].left + 10);
        assert_eq!(after[1].right, before[1].right - 10);
        assert_eq!(after[2].left, before[2].left + 10);
    }

    #[test]
    fn guest_elsewhere_gets_its_own_segment() {
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(100, 1392, 300, 1440)]);
        let parts = dynamic_region(&dynamic_settings(), &m, Visible::ALL);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[1], RoundRect { left: 94, top: 3, right: 307, bottom: 46, radius: 7 });
        assert_eq!(parts[2].left, 4800);
    }

    #[test]
    fn guest_with_the_tray_segment_off_still_shows() {
        let mut s = dynamic_settings();
        s.show_tray = false;
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1], RoundRect { left: 4594, top: 3, right: 4803, bottom: 46, radius: 7 });

        // It has its own autohide state and its own switch now.
        let tray_hidden = Visible { tray: false, ..Visible::ALL };
        assert_eq!(dynamic_region(&s, &m, tray_hidden).len(), 2);
        let guests_hidden = Visible { guests: false, ..Visible::ALL };
        assert_eq!(dynamic_region(&s, &m, guests_hidden).len(), 1);
        s.show_guests = false;
        assert_eq!(dynamic_region(&s, &m, Visible::ALL).len(), 1);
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
        b.guests = Measured::guest_slots(vec![Rect::new(1, 2, 3, 4)]);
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
    fn hovering_a_plug_in_beside_the_tray_is_not_hovering_the_tray() {
        let s = dynamic_settings();
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4790, 1440)]);
        assert_eq!(segment_hover_rect(&s, &m, Segment::Tray, false).left, 4800);
        assert_eq!(segment_hover_rect(&s, &m, Segment::Guests, false).left, 4600);
        m.guests = Measured::guest_slots(vec![Rect::new(4000, 1392, 4200, 1440)]);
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
        assert_eq!(hover_segments(&Settings::defaults(true), &m, (4900, 1400)), Some((true, false)));
        assert_eq!(hover_segments(&Settings::defaults(true), &m, (100, 1400)), Some((false, true)));
        assert_eq!(hover_segments(&Settings::defaults(true), &m, (168, 1400)), Some((false, false)));
        assert_eq!(hover_segments(&Settings::defaults(true), &m, (2000, 700)), Some((false, false)));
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
        assert_eq!(hover_segments(&Settings::defaults(true), &m, (-1920 + 251, 1040)), Some((false, true)));
        assert_eq!(hover_segments(&Settings::defaults(true), &m, (-1920 + 252, 1040)), Some((false, false)));
    }

    #[test]
    fn hover_does_nothing_until_the_tray_is_found() {
        let m = Measured { taskbar: Rect { left: 0, top: 0, right: 100, bottom: 40 }, scale: 1.0, ..Measured::default() };
        assert_eq!(hover_segments(&Settings::defaults(true), &m, (10, 10)), None);
    }

    #[test]
    fn a_plug_in_on_its_own_takes_the_plug_in_layout() {
        let mut s = dynamic_settings();
        s.dynamic_guest_layout = SegmentSettings { corner_radius: 12, margin_top: 5, margin_left: 9, margin_bottom: 6, margin_right: 0, auto_hide: 0 };
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(100, 1392, 300, 1440)]);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        // Margin 9 on the left: flush with the plug-in. Margin 0 on the right: the full 9 past it.
        assert_eq!(parts[1], RoundRect { left: 100, top: 5, right: 310, bottom: 43, radius: 12 });
    }

    #[test]
    fn every_plug_in_gets_a_piece_and_a_row_before_the_tray_joins_it() {
        let s = dynamic_settings();
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![
            Rect::new(4600, 1392, 4796, 1440),
            Rect::new(100, 1392, 300, 1440),
            Rect::new(4400, 1392, 4590, 1440),
        ]);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        // App list, the lone plug-in, the two beside the tray, the tray.
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[1], RoundRect { left: 94, top: 3, right: 307, bottom: 46, radius: 7 });
        // Each of the two reaches under its right-hand neighbour.
        assert_eq!((parts[2].left, parts[2].right), (4394, 4602));
        assert_eq!((parts[3].left, parts[3].right), (4594, 4808));
        assert_eq!(parts[4].left, 4800);
    }

    #[test]
    fn a_hidden_plug_in_beside_the_tray_leaves_the_tray_as_it_is() {
        let mut s = dynamic_settings();
        s.show_guests = false;
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].left, 4800);
    }

    #[test]
    fn the_plug_in_hover_area_spans_them_all() {
        let s = dynamic_settings();
        let mut m = ultrawide();
        assert_eq!(segment_hover_rect(&s, &m, Segment::Guests, false), Rect::default());
        m.guests = Measured::guest_slots(vec![Rect::new(900, 1392, 1000, 1440), Rect::new(100, 1392, 300, 1440)]);
        assert_eq!(segment_hover_rect(&s, &m, Segment::Guests, false), Rect::new(100, 1392, 1000, 1440));
        assert_eq!(segment_hover_rect(&s, &m, Segment::Guests, true), Rect::new(100, 1438, 1000, 1440));
    }

    #[test]
    fn more_plug_ins_than_slots_keeps_the_leftmost() {
        let found: Vec<Rect> = (0..6).rev().map(|i| Rect::new(i * 100, 0, i * 100 + 50, 40)).collect();
        let slots = Measured::guest_slots(found);
        assert_eq!(slots[0].left, 0);
        assert_eq!(slots[MAX_GUESTS - 1].left, (MAX_GUESTS as i32 - 1) * 100);
    }

    #[test]
    fn plug_ins_that_join_the_tray_are_one_piece_with_it() {
        let mut s = dynamic_settings();
        s.guests_join_tray = true;
        // None of this is used while they are part of the tray.
        s.show_guests = false;
        s.dynamic_guest_layout = SegmentSettings { corner_radius: 2, margin_top: 10, margin_left: 9, margin_bottom: 12, margin_right: 3, auto_hide: 1 };
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(4400, 1392, 4590, 1440), Rect::new(4600, 1392, 4796, 1440)]);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1], RoundRect { left: 4400, top: 3, right: 5118, bottom: 46, radius: 7 });
        // The tray's left margin now moves the edge beside the first plug-in.
        s.dynamic_tray_layout.margin_left = 0;
        assert_eq!(dynamic_region(&s, &m, Visible::ALL)[1].left, 4397);
        // Hidden or switched off with the tray, whatever the plug-in state says.
        assert_eq!(dynamic_region(&s, &m, Visible { tray: false, ..Visible::ALL }).len(), 1);
        assert_eq!(dynamic_region(&s, &m, Visible { guests: false, ..Visible::ALL }).len(), 2);
        s.show_tray = false;
        assert_eq!(dynamic_region(&s, &m, Visible::ALL).len(), 1);
    }

    #[test]
    fn a_joined_plug_in_away_from_the_tray_gets_a_piece_of_the_tray_shape() {
        let mut s = dynamic_settings();
        s.guests_join_tray = true;
        s.dynamic_tray_layout.corner_radius = 11;
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(1000, 1392, 1200, 1440)]);
        let parts = dynamic_region(&s, &m, Visible::ALL);
        assert_eq!(parts[1], RoundRect { left: 994, top: 3, right: 1207, bottom: 46, radius: 11 });
        assert_eq!(parts[2].left, 4800);
    }

    /// Every segment hides itself and the cursor walks the whole bottom edge:
    /// at no point may it count as hovering two segments, or one would bring
    /// another back.
    #[test]
    fn no_point_of_the_taskbar_belongs_to_two_segments() {
        const ALL: [Segment; 5] = [Segment::AppList, Segment::Tray, Segment::Widgets, Segment::Clock, Segment::Guests];
        let layouts: [Vec<Rect>; 4] = [
            vec![],
            vec![Rect::new(4600, 1392, 4796, 1440)],
            vec![Rect::new(40, 1392, 150, 1440), Rect::new(4600, 1392, 4796, 1440)],
            vec![Rect::new(1000, 1392, 1200, 1440), Rect::new(3000, 1392, 3100, 1440), Rect::new(4600, 1392, 4796, 1440)],
        ];
        for guests in layouts {
            for bits in 0..64u8 {
                let mut s = dynamic_settings();
                s.show_tray = bits & 1 != 0;
                s.show_widgets = bits & 2 != 0;
                s.show_secondary_clock = bits & 4 != 0;
                s.show_guests = bits & 8 != 0;
                s.guests_join_tray = bits & 16 != 0;
                let mut m = ultrawide();
                m.is_secondary = bits & 32 != 0;
                m.has_tray = !m.is_secondary;
                if m.is_secondary {
                    m.tray = Rect::default();
                }
                m.guests = Measured::guest_slots(guests.clone());
                // Only segments that are switched on can be revealed.
                let on = |seg: Segment| match seg {
                    Segment::AppList => true,
                    Segment::Tray => s.show_tray && m.has_tray,
                    Segment::Widgets => s.show_widgets,
                    Segment::Clock => s.show_secondary_clock && m.is_secondary,
                    Segment::Guests => s.show_guests && !s.guests_join_tray,
                };
                for hidden in [false, true] {
                    for x in (0..5120).step_by(3) {
                        let over: Vec<Segment> = ALL
                            .into_iter()
                            .filter(|&seg| on(seg) && segment_hovered(&s, &m, seg, hidden, (x, 1439)))
                            .collect();
                        assert!(over.len() <= 1, "x={x} bits={bits:06b} hidden={hidden} guests={guests:?}: {over:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn hovering_a_plug_in_is_hovering_nothing_else() {
        let s = dynamic_settings();
        let mut m = ultrawide();
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        let at = (4700, 1400);
        assert!(segment_hovered(&s, &m, Segment::Guests, false, at));
        assert!(!segment_hovered(&s, &m, Segment::AppList, false, at));
        assert!(!segment_hovered(&s, &m, Segment::Tray, false, at));
        // Just left of it is the app list's again.
        assert!(segment_hovered(&s, &m, Segment::AppList, false, (4599, 1400)));
        // Switched off, the plug-in has no place and the app list takes it.
        let mut off = s.clone();
        off.show_guests = false;
        assert!(segment_hovered(&off, &m, Segment::AppList, false, at));
        assert!(!segment_hovered(&off, &m, Segment::Guests, false, at));
        // Part of the tray: hovering it is hovering the tray.
        let mut joined = s.clone();
        joined.guests_join_tray = true;
        assert!(segment_hovered(&joined, &m, Segment::Tray, false, at));
        assert!(!segment_hovered(&joined, &m, Segment::Guests, false, at));
        assert!(!segment_hovered(&joined, &m, Segment::AppList, false, at));
        assert!(!segment_hovered(&joined, &m, Segment::Tray, true, at));
        assert!(segment_hovered(&joined, &m, Segment::Tray, true, (4700, 1439)));
        assert_eq!(hover_segments(&joined, &m, at), Some((true, false)));
        assert_eq!(hover_segments(&s, &m, at), Some((false, false)));
    }
}
