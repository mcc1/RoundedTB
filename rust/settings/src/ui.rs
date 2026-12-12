//! The settings window's contents. Only draws and edits `State`; reading and
//! writing files and the registry happens in `main.rs`, so this can be run
//! without a window in tests.

use eframe::egui;
use roundedtb::settings::{SegmentSettings, Settings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    AppList,
    Tray,
    Widgets,
    Clock,
}

impl Segment {
    pub const ALL: [Segment; 4] = [Segment::AppList, Segment::Tray, Segment::Widgets, Segment::Clock];

    pub fn label(self) -> &'static str {
        match self {
            Segment::AppList => "App list",
            Segment::Tray => "Tray",
            Segment::Widgets => "Widgets",
            Segment::Clock => "Secondary clock",
        }
    }

    pub fn layout(self, settings: &mut Settings) -> &mut SegmentSettings {
        match self {
            Segment::AppList => &mut settings.dynamic_app_list_layout,
            Segment::Tray => &mut settings.dynamic_tray_layout,
            Segment::Widgets => &mut settings.dynamic_widgets_layout,
            Segment::Clock => &mut settings.dynamic_secondary_clock_layout,
        }
    }
}

/// Things the window asks `main.rs` to do after a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    OpenFile,
}

pub struct State {
    pub settings: Settings,
    /// The settings as they were when the window opened, for "Revert".
    pub original: Settings,
    /// Which dynamic-mode segment the layout controls edit.
    pub segment: Segment,
    pub run_at_startup: bool,
    /// Shown at the bottom: "Saved", or why saving failed.
    pub status: String,
    pub config_path: String,
    pub action: Option<Action>,
}

impl State {
    pub fn new(settings: Settings, config_path: String, run_at_startup: bool) -> Self {
        Self {
            original: settings.clone(),
            settings,
            segment: Segment::AppList,
            run_at_startup,
            status: String::new(),
            config_path,
            action: None,
        }
    }
}

const AUTOHIDE_LABELS: [&str; 3] = ["Always show", "Hide, show on hover", "Show on desktop, else on hover"];

fn layout_controls(ui: &mut egui::Ui, id: &str, layout: &mut SegmentSettings) {
    egui::Grid::new(id).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Corner radius");
        ui.add(egui::Slider::new(&mut layout.corner_radius, 0..=48));
        ui.end_row();

        ui.label("Margins");
        ui.horizontal(|ui| {
            for (name, value) in [
                ("top", &mut layout.margin_top),
                ("bottom", &mut layout.margin_bottom),
                ("left", &mut layout.margin_left),
                ("right", &mut layout.margin_right),
            ] {
                ui.label(name);
                ui.add(egui::DragValue::new(value).range(-100..=500).speed(0.2));
            }
        });
        ui.end_row();

        ui.label("Autohide");
        let current = AUTOHIDE_LABELS.get(layout.auto_hide as usize).copied().unwrap_or("Always show");
        egui::ComboBox::from_id_salt((id, "autohide")).selected_text(current).show_ui(ui, |ui| {
            for (value, label) in AUTOHIDE_LABELS.iter().enumerate() {
                ui.selectable_value(&mut layout.auto_hide, value as i32, *label);
            }
        });
        ui.end_row();
    });
}

/// Draws the whole window into `ui`.
pub fn draw(ui: &mut egui::Ui, state: &mut State) {
    let s = &mut state.settings;

    ui.heading("Mode");
    ui.horizontal(|ui| {
        ui.radio_value(&mut s.is_dynamic, false, "Simple: the whole taskbar as one piece");
    });
    ui.horizontal(|ui| {
        ui.radio_value(&mut s.is_dynamic, true, "Dynamic: separate segments");
    });
    ui.add_space(8.0);

    if s.is_dynamic {
        ui.heading("Segments");
        ui.checkbox(&mut s.show_tray, "Tray segment");
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.show_widgets, "Widgets segment");
            ui.add_enabled(s.show_widgets, egui::DragValue::new(&mut s.widgets_width).range(0..=1000).suffix(" px wide"));
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.show_secondary_clock, "Clock segment on secondary taskbars");
            ui.add_enabled(s.show_secondary_clock, egui::DragValue::new(&mut s.clock_width).range(0..=1000).suffix(" px wide"));
        });
        ui.add_space(8.0);

        ui.heading("Shape");
        ui.horizontal(|ui| {
            for segment in Segment::ALL {
                ui.selectable_value(&mut state.segment, segment, segment.label());
            }
        });
        ui.add_space(4.0);
        layout_controls(ui, "dynamic-layout", state.segment.layout(s));
    } else {
        ui.heading("Shape");
        layout_controls(ui, "simple-layout", &mut s.simple_taskbar_layout);
    }
    ui.add_space(8.0);

    ui.heading("Autohide timing");
    egui::Grid::new("delays").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Hover before showing");
        ui.add(egui::Slider::new(&mut s.hover_reveal_delay_ms, 0..=2000).suffix(" ms"));
        ui.end_row();
        ui.label("Wait before hiding");
        ui.add(egui::Slider::new(&mut s.hover_hide_delay_ms, 0..=2000).suffix(" ms"));
        ui.end_row();
    });
    ui.add_space(8.0);

    ui.heading("Other");
    ui.checkbox(&mut s.fill_on_maximise, "Restore the full taskbar while a window is maximised");
    ui.add_enabled_ui(s.fill_on_maximise, |ui| {
        ui.checkbox(&mut s.fill_on_task_switch, "Also while Alt+Tab / Win+Tab is open");
    });
    ui.checkbox(&mut s.composition_compat, "TranslucentTB integration");
    ui.checkbox(&mut state.run_at_startup, "Run RoundedTB when I sign in");
    ui.add_space(12.0);

    ui.separator();
    ui.horizontal(|ui| {
        let changed = state.settings != state.original;
        if ui.add_enabled(changed, egui::Button::new("Revert to how it was")).clicked() {
            state.settings = state.original.clone();
        }
        if ui.button("Open settings file").clicked() {
            state.action = Some(Action::OpenFile);
        }
    });
    ui.add_space(4.0);
    ui.small("Changes are saved and applied as you make them.");
    if !state.status.is_empty() {
        ui.small(&state.status);
    }
    ui.small(&state.config_path);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_frames(state: &mut State, frames: usize) {
        let ctx = egui::Context::default();
        for _ in 0..frames {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| draw(ui, state));
            // No renderer here to hand the font texture to.
            output.textures_delta.clear();
        }
    }

    #[test]
    fn draws_in_simple_mode_without_touching_the_settings() {
        let settings = Settings::defaults(true);
        let mut state = State::new(settings.clone(), "rtb.json".into(), false);
        run_frames(&mut state, 3);
        assert_eq!(state.settings, settings);
        assert_eq!(state.action, None);
    }

    #[test]
    fn draws_every_dynamic_segment_without_touching_the_settings() {
        let mut settings = Settings::defaults(true);
        settings.is_dynamic = true;
        settings.show_widgets = true;
        settings.dynamic_app_list_layout.auto_hide = 2;
        for segment in Segment::ALL {
            let mut state = State::new(settings.clone(), "rtb.json".into(), true);
            state.segment = segment;
            state.status = "Saved".into();
            run_frames(&mut state, 3);
            assert_eq!(state.settings, settings, "{segment:?}");
        }
    }

    #[test]
    fn an_out_of_range_autohide_value_does_not_break_drawing() {
        let mut settings = Settings::defaults(true);
        settings.simple_taskbar_layout.auto_hide = 7;
        let mut state = State::new(settings.clone(), "rtb.json".into(), false);
        run_frames(&mut state, 2);
        assert_eq!(state.settings, settings);
    }

    #[test]
    fn each_segment_edits_its_own_layout() {
        let mut settings = Settings::defaults(true);
        Segment::Tray.layout(&mut settings).margin_top = 9;
        Segment::Clock.layout(&mut settings).corner_radius = 1;
        assert_eq!(settings.dynamic_tray_layout.margin_top, 9);
        assert_eq!(settings.dynamic_secondary_clock_layout.corner_radius, 1);
        assert_eq!(settings.dynamic_app_list_layout, SegmentSettings::uniform(7, 3));
    }
}
