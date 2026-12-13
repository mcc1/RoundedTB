//! Pure autohide decisions (port of `Background.ProcessAutohideTick` and
//! friends). Time is passed in as milliseconds so this can be tested.

use crate::geometry::{segment_hovered, Measured, Segment, Visible};
use crate::settings::{Settings, AUTOHIDE_ALWAYS, AUTOHIDE_NEVER, AUTOHIDE_SHOW_ON_DESKTOP};

/// Hover dwell state of one segment that hides itself. Each segment reveals
/// and hides on its own: hovering one never brings another back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Group {
    pub revealed: bool,
    started_at: Option<u64>,
    ended_at: Option<u64>,
}

impl Group {
    /// Advances the dwell timers. Reveals after `reveal_ms` of continuous
    /// hover, hides after `hide_ms` of continuous non-hover.
    pub fn update(&mut self, hovered: bool, now: u64, reveal_ms: i32, hide_ms: i32) {
        if hovered {
            self.ended_at = None;
            if self.revealed || reveal_ms <= 0 {
                self.started_at = None;
                self.revealed = true;
                return;
            }
            match self.started_at {
                None => self.started_at = Some(now),
                Some(start) if now.saturating_sub(start) >= reveal_ms as u64 => {
                    self.started_at = None;
                    self.revealed = true;
                }
                Some(_) => {}
            }
        } else {
            self.started_at = None;
            if !self.revealed || hide_ms <= 0 {
                self.ended_at = None;
                self.revealed = false;
                return;
            }
            match self.ended_at {
                None => self.ended_at = Some(now),
                Some(end) if now.saturating_sub(end) >= hide_ms as u64 => {
                    self.ended_at = None;
                    self.revealed = false;
                }
                Some(_) => {}
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Group::default();
    }
}

/// Per-taskbar autohide state for dynamic mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DynamicState {
    pub visible: Visible,
    /// One per segment, in the order of `modes`.
    groups: [Group; 5],
}

fn modes(settings: &Settings) -> [(Segment, i32); 5] {
    [
        (Segment::AppList, settings.dynamic_app_list_layout.auto_hide),
        (Segment::Tray, settings.dynamic_tray_layout.auto_hide),
        (Segment::Widgets, settings.dynamic_widgets_layout.auto_hide),
        (Segment::Clock, settings.dynamic_secondary_clock_layout.auto_hide),
        // Plug-ins that are part of the tray have no mode of their own.
        (Segment::Guests, if settings.guests_join_tray { AUTOHIDE_NEVER } else { settings.dynamic_guest_layout.auto_hide }),
    ]
}

/// True when a dynamic-mode segment is set to "show on desktop", i.e. the
/// caller needs to find out whether the desktop is the foreground window.
pub fn needs_desktop_check(settings: &Settings) -> bool {
    modes(settings).iter().any(|&(_, mode)| mode == AUTOHIDE_SHOW_ON_DESKTOP)
}

fn is_visible(v: &Visible, segment: Segment) -> bool {
    match segment {
        Segment::AppList => v.app_list,
        Segment::Tray => v.tray,
        Segment::Widgets => v.widgets,
        Segment::Clock => v.clock,
        Segment::Guests => v.guests,
    }
}

fn should_show(mode: i32, group: &Group, desktop_foreground: bool) -> bool {
    match mode {
        AUTOHIDE_ALWAYS => group.revealed,
        AUTOHIDE_SHOW_ON_DESKTOP => desktop_foreground || group.revealed,
        _ => true,
    }
}

/// One dynamic-mode tick. Returns true when the set of visible segments
/// changed and the region has to be rebuilt.
pub fn dynamic_tick(
    state: &mut DynamicState,
    settings: &Settings,
    m: &Measured,
    cursor: (i32, i32),
    desktop_foreground: bool,
    now: u64,
) -> bool {
    let modes = modes(settings);
    let (reveal_ms, hide_ms) = (settings.hover_reveal_delay_ms, settings.hover_hide_delay_ms);
    let desktop = desktop_foreground && needs_desktop_check(settings);

    let mut show = [true; 5];
    for (i, &(segment, mode)) in modes.iter().enumerate() {
        if mode == AUTOHIDE_NEVER {
            state.groups[i].reset();
            continue;
        }
        let hidden = !is_visible(&state.visible, segment);
        let hovered = segment_hovered(settings, m, segment, hidden, cursor);
        state.groups[i].update(hovered, now, reveal_ms, hide_ms);
        show[i] = should_show(mode, &state.groups[i], desktop);
    }

    let want = Visible { app_list: show[0], tray: show[1], widgets: show[2], clock: show[3], guests: show[4] };
    let changed = want != state.visible;
    state.visible = want;
    changed
}

/// Hover timers for simple mode's whole-taskbar fade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SimpleState {
    hover_started_at: Option<u64>,
    hover_ended_at: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fade {
    None,
    /// Fade from alpha 1 up to 255 and take clicks again.
    In,
    /// Fade from alpha 255 down to 1 and let clicks through.
    Out,
}

/// One simple-mode tick. `opacity` is the taskbar's current layered alpha
/// (1 = hidden by us, 255 = shown); `hovering` already accounts for the 2px
/// reveal strip when hidden.
pub fn simple_tick(
    state: &mut SimpleState,
    settings: &Settings,
    opacity: u8,
    hovering: bool,
    force_show: bool,
    now: u64,
) -> Fade {
    let reveal_ms = settings.hover_reveal_delay_ms;
    let hide_ms = settings.hover_hide_delay_ms;

    let mut reveal_ready = false;
    let mut hide_ready = false;
    if hovering {
        state.hover_ended_at = None;
        if reveal_ms <= 0 {
            reveal_ready = true;
        } else {
            match state.hover_started_at {
                None => state.hover_started_at = Some(now),
                Some(start) => reveal_ready = now.saturating_sub(start) >= reveal_ms as u64,
            }
        }
    } else {
        state.hover_started_at = None;
        if hide_ms <= 0 {
            hide_ready = true;
        } else {
            match state.hover_ended_at {
                None => state.hover_ended_at = Some(now),
                Some(end) => hide_ready = now.saturating_sub(end) >= hide_ms as u64,
            }
        }
    }

    let should_be_visible = if opacity == 1 {
        reveal_ready || force_show
    } else {
        hovering || force_show || !hide_ready
    };

    if should_be_visible && opacity == 1 {
        Fade::In
    } else if !should_be_visible && opacity == 255 {
        Fade::Out
    } else {
        Fade::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;

    fn measured() -> Measured {
        Measured {
            taskbar: Rect::new(0, 1392, 5120, 1440),
            app_list: Rect::new(2200, 1392, 2920, 1440),
            tray: Rect::new(4800, 1392, 5120, 1440),
            guests: [Rect::default(); crate::geometry::MAX_GUESTS],
            scale: 1.0,
            is_secondary: false,
            has_tray: true,
        }
    }

    /// The user's setup: app list "show on desktop", tray always shown.
    fn settings() -> Settings {
        let mut s = Settings::defaults(true);
        s.is_dynamic = true;
        s.is_centred = true;
        s.show_tray = true;
        s.dynamic_app_list_layout.auto_hide = 2;
        s.hover_reveal_delay_ms = 500;
        s.hover_hide_delay_ms = 300;
        s
    }

    const AWAY: (i32, i32) = (2500, 700);
    const OVER_APPS: (i32, i32) = (2500, 1400);
    const BOTTOM_EDGE: (i32, i32) = (2500, 1439);
    const OVER_TRAY: (i32, i32) = (4900, 1439);

    #[test]
    fn group_reveals_after_the_dwell_and_hides_after_the_delay() {
        let mut g = Group::default();
        g.update(true, 0, 500, 300);
        assert!(!g.revealed);
        g.update(true, 400, 500, 300);
        assert!(!g.revealed);
        g.update(true, 500, 500, 300);
        assert!(g.revealed);
        g.update(false, 600, 500, 300);
        assert!(g.revealed);
        g.update(false, 899, 500, 300);
        assert!(g.revealed);
        g.update(false, 900, 500, 300);
        assert!(!g.revealed);
    }

    #[test]
    fn leaving_early_restarts_the_reveal_dwell() {
        let mut g = Group::default();
        g.update(true, 0, 500, 300);
        g.update(false, 100, 500, 300);
        g.update(true, 200, 500, 300);
        g.update(true, 600, 500, 300);
        assert!(!g.revealed);
        g.update(true, 700, 500, 300);
        assert!(g.revealed);
    }

    #[test]
    fn coming_back_cancels_a_pending_hide() {
        let mut g = Group { revealed: true, ..Default::default() };
        g.update(false, 0, 500, 300);
        g.update(true, 200, 500, 300);
        g.update(false, 250, 500, 300);
        g.update(false, 500, 500, 300);
        assert!(g.revealed);
        g.update(false, 550, 500, 300);
        assert!(!g.revealed);
    }

    #[test]
    fn zero_delays_act_immediately() {
        let mut g = Group::default();
        g.update(true, 0, 0, 0);
        assert!(g.revealed);
        g.update(false, 1, 0, 0);
        assert!(!g.revealed);
    }

    #[test]
    fn app_list_hides_when_a_window_is_in_front_and_shows_on_the_desktop() {
        let (s, m) = (settings(), measured());
        let mut st = DynamicState::default();
        assert!(dynamic_tick(&mut st, &s, &m, AWAY, false, 0));
        assert_eq!(st.visible, Visible { app_list: false, ..Visible::ALL });
        assert!(!dynamic_tick(&mut st, &s, &m, AWAY, false, 100));
        assert!(dynamic_tick(&mut st, &s, &m, AWAY, true, 200));
        assert_eq!(st.visible, Visible::ALL);
    }

    #[test]
    fn a_hidden_app_list_only_answers_at_the_bottom_edge() {
        let (s, m) = (settings(), measured());
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        // Over where the app list would be, but not on the 2px strip.
        dynamic_tick(&mut st, &s, &m, OVER_APPS, false, 100);
        dynamic_tick(&mut st, &s, &m, OVER_APPS, false, 1000);
        assert!(!st.visible.app_list);
        // On the strip: reveals after 500ms.
        assert!(!dynamic_tick(&mut st, &s, &m, BOTTOM_EDGE, false, 1100));
        assert!(dynamic_tick(&mut st, &s, &m, BOTTOM_EDGE, false, 1600));
        assert!(st.visible.app_list);
        // Once shown, the whole height keeps it open.
        assert!(!dynamic_tick(&mut st, &s, &m, OVER_APPS, false, 1700));
        // Leaving hides it 300ms later.
        assert!(!dynamic_tick(&mut st, &s, &m, AWAY, false, 1800));
        assert!(dynamic_tick(&mut st, &s, &m, AWAY, false, 2100));
        assert!(!st.visible.app_list);
    }

    #[test]
    fn hovering_an_always_shown_tray_does_not_reveal_the_app_list() {
        let (s, m) = (settings(), measured());
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        dynamic_tick(&mut st, &s, &m, OVER_TRAY, false, 100);
        dynamic_tick(&mut st, &s, &m, OVER_TRAY, false, 5000);
        assert!(!st.visible.app_list);
        assert!(st.visible.tray);
    }

    #[test]
    fn segments_with_the_same_mode_still_reveal_on_their_own() {
        let (mut s, m) = (settings(), measured());
        s.dynamic_tray_layout.auto_hide = 2;
        s.hover_reveal_delay_ms = 0;
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        assert!(!st.visible.app_list && !st.visible.tray);
        dynamic_tick(&mut st, &s, &m, OVER_TRAY, false, 100);
        assert!(!st.visible.app_list && st.visible.tray);
        dynamic_tick(&mut st, &s, &m, BOTTOM_EDGE, false, 200);
        // The tray waits out its hide delay; the app list is back at once.
        dynamic_tick(&mut st, &s, &m, BOTTOM_EDGE, false, 600);
        assert!(st.visible.app_list && !st.visible.tray);
    }

    #[test]
    fn a_plug_in_and_the_tray_beside_it_hide_and_show_separately() {
        let (mut s, mut m) = (settings(), measured());
        s.dynamic_app_list_layout.auto_hide = 0;
        s.dynamic_guest_layout.auto_hide = 1;
        s.hover_reveal_delay_ms = 0;
        s.hover_hide_delay_ms = 0;
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        assert!(!st.visible.guests && st.visible.tray);
        // Over the tray: the plug-in stays hidden.
        dynamic_tick(&mut st, &s, &m, OVER_TRAY, false, 100);
        assert!(!st.visible.guests && st.visible.tray);
        // The bottom edge under the plug-in brings it back.
        dynamic_tick(&mut st, &s, &m, (4700, 1439), false, 200);
        assert!(st.visible.guests);
    }

    #[test]
    fn different_modes_are_independent() {
        let (mut s, m) = (settings(), measured());
        s.dynamic_tray_layout.auto_hide = 1;
        s.hover_reveal_delay_ms = 0;
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        dynamic_tick(&mut st, &s, &m, OVER_TRAY, false, 100);
        assert!(st.visible.tray && !st.visible.app_list);
        // "Always hide" ignores the desktop; "show on desktop" follows it.
        dynamic_tick(&mut st, &s, &m, AWAY, true, 200);
        dynamic_tick(&mut st, &s, &m, AWAY, true, 600);
        assert!(!st.visible.tray && st.visible.app_list);
    }

    #[test]
    fn turning_autohide_off_brings_everything_back() {
        let (mut s, m) = (settings(), measured());
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        s.dynamic_app_list_layout.auto_hide = 0;
        assert!(dynamic_tick(&mut st, &s, &m, AWAY, false, 100));
        assert_eq!(st.visible, Visible::ALL);
        assert!(!dynamic_tick(&mut st, &s, &m, AWAY, false, 200));
    }

    #[test]
    fn revealing_a_plug_in_leaves_the_app_list_hidden() {
        let (mut s, mut m) = (settings(), measured());
        s.dynamic_guest_layout.auto_hide = 1;
        s.hover_reveal_delay_ms = 0;
        s.hover_hide_delay_ms = 0;
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        assert!(!st.visible.guests && !st.visible.app_list);
        dynamic_tick(&mut st, &s, &m, (4700, 1439), false, 100);
        dynamic_tick(&mut st, &s, &m, (4700, 1400), false, 200);
        assert!(st.visible.guests && !st.visible.app_list && st.visible.tray);
        // And the other way round.
        dynamic_tick(&mut st, &s, &m, BOTTOM_EDGE, false, 300);
        assert!(!st.visible.guests && st.visible.app_list);
    }

    #[test]
    fn plug_ins_that_are_part_of_the_tray_follow_the_tray() {
        let (mut s, mut m) = (settings(), measured());
        s.guests_join_tray = true;
        s.dynamic_app_list_layout.auto_hide = 0;
        s.dynamic_tray_layout.auto_hide = 1;
        // Not used while joined.
        s.dynamic_guest_layout.auto_hide = 2;
        s.hover_reveal_delay_ms = 0;
        s.hover_hide_delay_ms = 0;
        m.guests = Measured::guest_slots(vec![Rect::new(4600, 1392, 4796, 1440)]);
        assert!(!needs_desktop_check(&s));
        let mut st = DynamicState::default();
        dynamic_tick(&mut st, &s, &m, AWAY, false, 0);
        assert!(!st.visible.tray);
        // The bottom edge under the plug-in brings the tray back, and being
        // over the plug-in keeps it.
        dynamic_tick(&mut st, &s, &m, (4700, 1439), false, 100);
        assert!(st.visible.tray);
        dynamic_tick(&mut st, &s, &m, (4700, 1400), false, 200);
        assert!(st.visible.tray);
        dynamic_tick(&mut st, &s, &m, AWAY, false, 300);
        assert!(!st.visible.tray);
    }

    #[test]
    fn simple_mode_fades_out_and_back_in() {
        let mut s = Settings::defaults(true);
        s.simple_taskbar_layout.auto_hide = 1;
        s.hover_reveal_delay_ms = 500;
        s.hover_hide_delay_ms = 300;
        let mut st = SimpleState::default();
        assert_eq!(simple_tick(&mut st, &s, 255, false, false, 0), Fade::None);
        assert_eq!(simple_tick(&mut st, &s, 255, false, false, 300), Fade::Out);
        assert_eq!(simple_tick(&mut st, &s, 1, true, false, 400), Fade::None);
        assert_eq!(simple_tick(&mut st, &s, 1, true, false, 900), Fade::In);
        assert_eq!(simple_tick(&mut st, &s, 255, true, false, 1000), Fade::None);
    }

    #[test]
    fn simple_mode_shows_on_the_desktop() {
        let mut s = Settings::defaults(true);
        s.simple_taskbar_layout.auto_hide = 2;
        s.hover_hide_delay_ms = 0;
        let mut st = SimpleState::default();
        assert_eq!(simple_tick(&mut st, &s, 255, false, true, 0), Fade::None);
        assert_eq!(simple_tick(&mut st, &s, 255, false, false, 100), Fade::Out);
        assert_eq!(simple_tick(&mut st, &s, 1, false, true, 200), Fade::In);
    }

    #[test]
    fn simple_mode_leaves_a_mid_fade_alpha_alone() {
        let mut s = Settings::defaults(true);
        s.hover_hide_delay_ms = 0;
        let mut st = SimpleState::default();
        assert_eq!(simple_tick(&mut st, &s, 127, false, false, 0), Fade::None);
    }
}
