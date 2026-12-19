//! Settings in the same `rtb.json` format the C# version reads and writes.

use serde::{Deserialize, Serialize};

/// Autohide mode of a segment (or of the whole taskbar in simple mode).
pub const AUTOHIDE_NEVER: i32 = 0;
pub const AUTOHIDE_ALWAYS: i32 = 1;
pub const AUTOHIDE_SHOW_ON_DESKTOP: i32 = 2;

/// Argus' taskbar monitor (github.com/Ray-lea/Argus), the plug-in known out
/// of the box.
/// The meaning of the layout numbers this program writes; see `layout_revision`.
pub const LAYOUT_REVISION: i32 = 1;

pub const ARGUS_CLASS: &str = "ArgusTaskbarMonitor";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct SegmentSettings {
    pub corner_radius: i32,
    pub margin_top: i32,
    pub margin_left: i32,
    pub margin_bottom: i32,
    pub margin_right: i32,
    /// 0 = always show, 1 = always hide (hover reveals), 2 = show on desktop.
    pub auto_hide: i32,
}

impl SegmentSettings {
    pub const fn uniform(corner_radius: i32, margin: i32) -> Self {
        Self {
            corner_radius,
            margin_top: margin,
            margin_left: margin,
            margin_bottom: margin,
            margin_right: margin,
            auto_hide: 0,
        }
    }
}

impl Default for SegmentSettings {
    fn default() -> Self {
        Self::uniform(7, 3)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Settings {
    pub version: i32,
    pub simple_taskbar_layout: SegmentSettings,
    pub dynamic_app_list_layout: SegmentSettings,
    pub dynamic_tray_layout: SegmentSettings,
    pub dynamic_widgets_layout: SegmentSettings,
    pub dynamic_secondary_clock_layout: SegmentSettings,
    /// Shape of the plug-in pieces. Not a key the C# version knows. A file
    /// without it gets the tray's layout, which is what plug-ins used before.
    pub dynamic_guest_layout: SegmentSettings,
    pub widgets_width: i32,
    pub clock_width: i32,
    pub is_dynamic: bool,
    /// Overwritten at runtime from the registry (`TaskbarAl`).
    pub is_centred: bool,
    /// Overwritten at runtime from the OS build number.
    pub is_windows11: bool,
    pub show_tray: bool,
    pub show_widgets: bool,
    pub show_secondary_clock: bool,
    /// Dynamic mode: keep plug-ins (see `guest_window_classes`) visible.
    pub show_guests: bool,
    /// Dynamic mode: plug-ins are part of the tray segment. They take its
    /// shape, show and hide with it, and the plug-in layout is not used.
    pub guests_join_tray: bool,
    /// Window classes of widgets other programs host on the taskbar as child
    /// windows. A child is clipped to its parent's region, so in dynamic
    /// mode they vanish unless the region includes them.
    pub guest_window_classes: Vec<String>,
    /// TranslucentTB compatibility: ask it to refresh after every region change.
    pub composition_compat: bool,
    pub is_not_first_launch: bool,
    /// 0: files where a larger left margin made the tray segment wider (the
    /// C# rule). 1: a larger margin cuts in, like every other side.
    pub layout_revision: i32,
    pub fill_on_maximise: bool,
    pub fill_on_task_switch: bool,
    /// Maximised windows fill the whole monitor and the taskbar floats over
    /// them (the work area is the whole monitor). Overrides `FillOnMaximise`.
    pub windows_under_taskbar: bool,
    /// Dynamic mode: the tray and the widgets only show while the cursor is
    /// over them, whatever `ShowTray` / `ShowWidgets` say.
    pub show_segments_on_hover: bool,
    /// Legacy single autohide value, migrated into the segments on load.
    pub auto_hide: i32,
    pub hover_reveal_delay_ms: i32,
    pub hover_hide_delay_ms: i32,
    /// Interface language ("en", "zh-TW"). Empty = same as Windows. Not a
    /// key the C# version knows; it ignores it when reading.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,

    /// Runtime only: TranslucentTB is currently running.
    #[serde(skip)]
    pub ttb_running: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self::defaults(true)
    }
}

impl Settings {
    /// The defaults the C# version writes on first launch.
    pub fn defaults(is_windows11: bool) -> Self {
        let seg = if is_windows11 {
            SegmentSettings::uniform(7, 3)
        } else {
            SegmentSettings::uniform(16, 2)
        };
        Self {
            version: 0,
            simple_taskbar_layout: seg,
            dynamic_app_list_layout: seg,
            dynamic_tray_layout: seg,
            dynamic_widgets_layout: seg,
            dynamic_secondary_clock_layout: seg,
            dynamic_guest_layout: seg,
            widgets_width: 168,
            clock_width: 110,
            is_dynamic: false,
            is_centred: false,
            is_windows11,
            show_tray: false,
            show_widgets: false,
            show_secondary_clock: false,
            show_guests: true,
            guests_join_tray: false,
            guest_window_classes: vec![ARGUS_CLASS.to_string()],
            composition_compat: false,
            is_not_first_launch: false,
            layout_revision: LAYOUT_REVISION,
            fill_on_maximise: true,
            fill_on_task_switch: is_windows11,
            windows_under_taskbar: false,
            show_segments_on_hover: false,
            auto_hide: 0,
            hover_reveal_delay_ms: 1000,
            hover_hide_delay_ms: 0,
            language: String::new(),
            ttb_running: false,
        }
    }

    /// Parses `rtb.json`. Missing keys take the Windows 11 defaults; `null`
    /// layouts (old files) are treated as missing.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        // Old files can carry `"DynamicSecondaryClockLayout": null`.
        let mut value: serde_json::Value = serde_json::from_str(text)?;
        if let Some(map) = value.as_object_mut() {
            map.retain(|_, v| !v.is_null());
        }
        let has_guest_layout = value.get("DynamicGuestLayout").is_some();
        // A file that does not say is an old one (the struct default is the new revision).
        let revision = value.get("LayoutRevision").and_then(|v| v.as_i64()).unwrap_or(0);
        let mut settings: Settings = serde_json::from_value(value)?;
        settings.migrate_legacy_autohide();
        if revision < 1 {
            // The tray's left edge was "3 - margin" pixels out from the tray;
            // it is now "margin - 3" pixels in. 6 - margin looks the same.
            settings.dynamic_tray_layout.margin_left = 6 - settings.dynamic_tray_layout.margin_left;
        }
        settings.layout_revision = LAYOUT_REVISION;
        if !has_guest_layout {
            // Until this key existed, plug-ins were shaped like the tray, hid
            // with it, and their piece reached a fixed 6 pixels past them
            // (margin 3 here). Keep that for a file written before then.
            settings.dynamic_guest_layout =
                SegmentSettings { margin_left: 3, margin_right: 3, ..settings.dynamic_tray_layout };
        }
        Ok(settings)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings always serialise")
    }

    /// Older files had one autohide value for the whole taskbar. When every
    /// segment is still 0 and the old value is set, copy it into each segment.
    fn migrate_legacy_autohide(&mut self) {
        let all_unset = self.simple_taskbar_layout.auto_hide == 0
            && self.dynamic_app_list_layout.auto_hide == 0
            && self.dynamic_tray_layout.auto_hide == 0
            && self.dynamic_widgets_layout.auto_hide == 0
            && self.dynamic_secondary_clock_layout.auto_hide == 0;
        if self.auto_hide > 0 && all_unset {
            let legacy = self.auto_hide;
            self.simple_taskbar_layout.auto_hide = legacy;
            self.dynamic_app_list_layout.auto_hide = legacy;
            self.dynamic_tray_layout.auto_hide = legacy;
            self.dynamic_widgets_layout.auto_hide = legacy;
            self.dynamic_secondary_clock_layout.auto_hide = legacy;
            self.auto_hide = 0;
        }
    }

    /// True when the active mode has at least one part that hides itself.
    pub fn any_autohide(&self) -> bool {
        if self.is_dynamic {
            self.dynamic_app_list_layout.auto_hide > 0
                || self.dynamic_tray_layout.auto_hide > 0
                || self.dynamic_widgets_layout.auto_hide > 0
                || self.dynamic_secondary_clock_layout.auto_hide > 0
                || (!self.guests_join_tray && self.dynamic_guest_layout.auto_hide > 0)
        } else {
            self.simple_taskbar_layout.auto_hide > 0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER_FILE: &str = r#"{
      "Version": -1,
      "SimpleTaskbarLayout": {"CornerRadius": 7, "MarginTop": 3, "MarginLeft": 3, "MarginBottom": 3, "MarginRight": 3, "AutoHide": 2},
      "DynamicAppListLayout": {"CornerRadius": 5, "MarginTop": 3, "MarginLeft": 3, "MarginBottom": 3, "MarginRight": 3, "AutoHide": 2},
      "DynamicTrayLayout": {"CornerRadius": 7, "MarginTop": 3, "MarginLeft": 3, "MarginBottom": 3, "MarginRight": 3, "AutoHide": 0},
      "DynamicWidgetsLayout": {"CornerRadius": 7, "MarginTop": 3, "MarginLeft": 3, "MarginBottom": 3, "MarginRight": 3, "AutoHide": 2},
      "DynamicSecondaryClockLayout": {"CornerRadius": 7, "MarginTop": 3, "MarginLeft": 3, "MarginBottom": 3, "MarginRight": 3, "AutoHide": 0},
      "WidgetsWidth": 168, "ClockWidth": 110,
      "IsDynamic": true, "IsCentred": true, "IsWindows11": true,
      "ShowTray": true, "ShowWidgets": false, "ShowSecondaryClock": false,
      "CompositionCompat": true, "IsNotFirstLaunch": true,
      "FillOnMaximise": false, "FillOnTaskSwitch": false, "ShowSegmentsOnHover": false,
      "AutoHide": 0, "HoverRevealDelayMs": 500, "HoverHideDelayMs": 300
    }"#;

    #[test]
    fn reads_a_file_written_by_the_csharp_version() {
        let s = Settings::from_json(USER_FILE).unwrap();
        assert!(s.is_dynamic && s.is_centred && s.show_tray && s.composition_compat);
        assert!(!s.fill_on_maximise);
        assert_eq!(s.dynamic_app_list_layout.corner_radius, 5);
        assert_eq!(s.dynamic_app_list_layout.auto_hide, AUTOHIDE_SHOW_ON_DESKTOP);
        assert_eq!(s.dynamic_tray_layout.auto_hide, AUTOHIDE_NEVER);
        assert_eq!((s.hover_reveal_delay_ms, s.hover_hide_delay_ms), (500, 300));
        assert!(s.any_autohide());
    }

    #[test]
    fn round_trips_through_the_same_key_names() {
        let s = Settings::from_json(USER_FILE).unwrap();
        let again = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(s, again);
        assert!(s.to_json().contains("\"DynamicSecondaryClockLayout\""));
        assert!(!s.to_json().contains("ttb"));
    }

    #[test]
    fn missing_or_null_clock_layout_gets_the_default() {
        let s = Settings::from_json(r#"{"IsDynamic": true, "DynamicSecondaryClockLayout": null}"#).unwrap();
        assert_eq!(s.dynamic_secondary_clock_layout, SegmentSettings::uniform(7, 3));
        assert!(s.is_dynamic);
    }

    #[test]
    fn legacy_autohide_moves_into_every_segment() {
        let s = Settings::from_json(r#"{"AutoHide": 2}"#).unwrap();
        assert_eq!(s.auto_hide, 0);
        assert_eq!(s.simple_taskbar_layout.auto_hide, 2);
        assert_eq!(s.dynamic_secondary_clock_layout.auto_hide, 2);
    }

    #[test]
    fn legacy_autohide_does_not_override_per_segment_values() {
        let s = Settings::from_json(r#"{"AutoHide": 2, "DynamicTrayLayout": {"AutoHide": 1}}"#).unwrap();
        assert_eq!(s.auto_hide, 2);
        assert_eq!(s.dynamic_tray_layout.auto_hide, 1);
        assert_eq!(s.simple_taskbar_layout.auto_hide, 0);
    }

    #[test]
    fn any_autohide_follows_the_active_mode() {
        let mut s = Settings::defaults(true);
        s.simple_taskbar_layout.auto_hide = 1;
        assert!(s.any_autohide());
        s.is_dynamic = true;
        assert!(!s.any_autohide());
        s.dynamic_widgets_layout.auto_hide = 2;
        assert!(s.any_autohide());
    }

    #[test]
    fn language_is_only_written_when_chosen() {
        let mut s = Settings::defaults(true);
        assert!(!s.to_json().contains("Language"));
        s.language = "zh-TW".into();
        assert!(s.to_json().contains("\"Language\": \"zh-TW\""));
        assert_eq!(Settings::from_json(&s.to_json()).unwrap().language, "zh-TW");
    }

    #[test]
    fn rejects_broken_json() {
        assert!(Settings::from_json("{ not json").is_err());
    }

    #[test]
    fn a_file_from_before_plug_ins_shapes_them_like_the_tray() {
        let s = Settings::from_json(
            r#"{"DynamicTrayLayout": {"CornerRadius": 11, "MarginTop": 4, "MarginLeft": 5, "MarginBottom": 6, "MarginRight": 7, "AutoHide": 2}}"#,
        )
        .unwrap();
        assert_eq!(
            s.dynamic_guest_layout,
            SegmentSettings { corner_radius: 11, margin_top: 4, margin_left: 3, margin_bottom: 6, margin_right: 3, auto_hide: 2 }
        );
        assert!(s.show_guests);
        assert_eq!(s.guest_window_classes, vec![ARGUS_CLASS.to_string()]);
    }

    #[test]
    fn plug_in_settings_survive_a_save_and_load() {
        let mut s = Settings::defaults(true);
        s.dynamic_tray_layout.corner_radius = 20;
        s.dynamic_guest_layout.corner_radius = 2;
        s.show_guests = false;
        s.guest_window_classes = vec!["A".into(), "B".into()];
        assert_eq!(Settings::from_json(&s.to_json()).unwrap(), s);
    }

    #[test]
    fn an_old_file_keeps_the_tray_where_it_was_under_the_new_margin_rule() {
        let old = Settings::from_json(r#"{"DynamicTrayLayout": {"MarginLeft": 5}}"#).unwrap();
        assert_eq!(old.dynamic_tray_layout.margin_left, 1);
        assert_eq!(old.layout_revision, LAYOUT_REVISION);
        // Saved and read again, it is not converted a second time.
        let again = Settings::from_json(&old.to_json()).unwrap();
        assert_eq!(again.dynamic_tray_layout.margin_left, 1);
    }
}
