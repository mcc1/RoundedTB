//! The settings window's contents. Only draws and edits `State`; reading and
//! writing files and the registry happens in `main.rs`, so this can be run
//! without a window in tests.
//!
//! Layout follows the Windows 11 Settings app: a section title, then a card
//! of rows, each row a label on the left and its control on the right.

use eframe::egui::{self, Align, Layout, RichText, Sense};
use roundedtb::i18n::{Lang, Strings};
use roundedtb::settings::{SegmentSettings, Settings};

use crate::theme::palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    AppList,
    Tray,
    Widgets,
    Clock,
}

impl Segment {
    pub const ALL: [Segment; 4] = [Segment::AppList, Segment::Tray, Segment::Widgets, Segment::Clock];

    pub fn label(self, t: &Strings) -> &'static str {
        match self {
            Segment::AppList => t.app_list,
            Segment::Tray => t.tray,
            Segment::Widgets => t.widgets,
            Segment::Clock => t.clock,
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

/// What the line at the bottom says about the last save.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Nothing,
    Saved,
    Failed(String),
}

pub struct State {
    pub settings: Settings,
    /// The settings as they were when the window opened, for "Undo".
    pub original: Settings,
    /// Which dynamic-mode segment the shape controls edit.
    pub segment: Segment,
    pub run_at_startup: bool,
    pub status: Status,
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
            status: Status::Nothing,
            config_path,
            action: None,
        }
    }

    pub fn lang(&self) -> Lang {
        Lang::resolve(&self.settings.language)
    }
}

const ROW_HEIGHT: f32 = 34.0;

fn section(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let p = palette(ui.visuals().dark_mode);
    ui.add_space(6.0);
    ui.label(RichText::new(title).heading());
    egui::Frame::new()
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0, p.card_border))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(16, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
}

/// One settings row: label (and optional hint) left, control right.
fn row(ui: &mut egui::Ui, label: &str, hint: Option<&str>, control: impl FnOnce(&mut egui::Ui)) {
    let p = palette(ui.visuals().dark_mode);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), if hint.is_some() { ROW_HEIGHT + 6.0 } else { ROW_HEIGHT }),
        Layout::left_to_right(Align::Center),
        |ui| {
            match hint {
                // A lone label sits on the row's centre line.
                None => {
                    ui.label(label);
                }
                Some(hint) => {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(label);
                        ui.label(RichText::new(hint).small().color(p.muted));
                    });
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), control);
        },
    );
}

fn divider(ui: &mut egui::Ui) {
    let p = palette(ui.visuals().dark_mode);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.divider);
}

/// A Windows 11 style on/off switch.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let p = palette(ui.visuals().dark_mode);
    let size = egui::vec2(40.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, ""));
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let fade = if ui.is_enabled() { 1.0 } else { 0.4 };
        let radius = rect.height() / 2.0;
        let (fill, knob) = if *on { (p.accent, p.on_accent) } else { (p.control, p.muted) };
        ui.painter().rect_filled(rect, radius, fill.gamma_multiply(fade));
        if !*on {
            ui.painter().rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.0, p.muted.gamma_multiply(fade)),
                egui::StrokeKind::Inside,
            );
        }
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let knob_radius = if response.hovered() { 7.0 } else { 6.0 };
        ui.painter().circle_filled(egui::pos2(x, rect.center().y), knob_radius, knob.gamma_multiply(fade));
    }
    response
}

fn toggle_row(ui: &mut egui::Ui, label: &str, hint: Option<&str>, on: &mut bool) {
    row(ui, label, hint, |ui| {
        toggle(ui, on);
    });
}

fn pixels(value: &mut i32, range: std::ops::RangeInclusive<i32>) -> egui::DragValue<'_> {
    egui::DragValue::new(value).range(range).speed(0.2).suffix(" px")
}

fn shape_rows(ui: &mut egui::Ui, t: &Strings, id: &str, layout: &mut SegmentSettings) {
    row(ui, t.corner_radius, None, |ui| {
        ui.add(egui::Slider::new(&mut layout.corner_radius, 0..=48).suffix(" px"));
    });
    divider(ui);
    row(ui, t.margins, None, |ui| {
        // Right-to-left layout: added in reverse so they read top, bottom, left, right.
        for (name, value) in [
            (t.right, &mut layout.margin_right),
            (t.left, &mut layout.margin_left),
            (t.bottom, &mut layout.margin_bottom),
            (t.top, &mut layout.margin_top),
        ] {
            ui.add(egui::DragValue::new(value).range(-100..=500).speed(0.2));
            ui.label(RichText::new(name).small());
            ui.add_space(4.0);
        }
    });
    divider(ui);
    row(ui, t.autohide, None, |ui| {
        let current = t.autohide_modes.get(layout.auto_hide as usize).copied().unwrap_or(t.autohide_modes[0]);
        egui::ComboBox::from_id_salt((id, "autohide")).selected_text(current).show_ui(ui, |ui| {
            for (value, label) in t.autohide_modes.iter().enumerate() {
                ui.selectable_value(&mut layout.auto_hide, value as i32, *label);
            }
        });
    });
}

/// A row of pill-shaped choices; returns nothing, edits `current`.
fn pills<T: PartialEq + Copy>(ui: &mut egui::Ui, current: &mut T, choices: &[(T, &str)]) {
    let p = palette(ui.visuals().dark_mode);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for &(value, label) in choices {
            let selected = *current == value;
            let text = RichText::new(label).color(if selected { p.on_accent } else { p.text });
            let button = egui::Button::new(text)
                .fill(if selected { p.accent } else { p.control })
                .corner_radius(15);
            if ui.add(button).clicked() {
                *current = value;
            }
        }
    });
}

/// Draws the whole window into `ui`.
pub fn draw(ui: &mut egui::Ui, state: &mut State) {
    let t = state.lang().strings();
    let p = palette(ui.visuals().dark_mode);
    let s = &mut state.settings;

    section(ui, t.mode, |ui| {
        row(ui, t.mode_simple, Some(t.mode_simple_hint), |ui| {
            ui.radio_value(&mut s.is_dynamic, false, "");
        });
        divider(ui);
        row(ui, t.mode_dynamic, Some(t.mode_dynamic_hint), |ui| {
            ui.radio_value(&mut s.is_dynamic, true, "");
        });
    });

    if s.is_dynamic {
        section(ui, t.segments, |ui| {
            toggle_row(ui, t.segment_tray, None, &mut s.show_tray);
            divider(ui);
            row(ui, t.segment_widgets, None, |ui| {
                toggle(ui, &mut s.show_widgets);
                ui.add_enabled(s.show_widgets, pixels(&mut s.widgets_width, 0..=1000));
                ui.label(RichText::new(t.width).small().color(p.muted));
            });
            divider(ui);
            row(ui, t.segment_clock, None, |ui| {
                toggle(ui, &mut s.show_secondary_clock);
                ui.add_enabled(s.show_secondary_clock, pixels(&mut s.clock_width, 0..=1000));
                ui.label(RichText::new(t.width).small().color(p.muted));
            });
        });

        section(ui, t.shape, |ui| {
            ui.add_space(4.0);
            let choices: Vec<_> = Segment::ALL.iter().map(|&seg| (seg, seg.label(t))).collect();
            pills(ui, &mut state.segment, &choices);
            ui.add_space(2.0);
            divider(ui);
            shape_rows(ui, t, "dynamic", state.segment.layout(s));
        });
    } else {
        section(ui, t.shape, |ui| {
            shape_rows(ui, t, "simple", &mut s.simple_taskbar_layout);
        });
    }

    section(ui, t.timing, |ui| {
        row(ui, t.hover_before_showing, None, |ui| {
            ui.add(egui::Slider::new(&mut s.hover_reveal_delay_ms, 0..=2000).suffix(" ms"));
        });
        divider(ui);
        row(ui, t.wait_before_hiding, None, |ui| {
            ui.add(egui::Slider::new(&mut s.hover_hide_delay_ms, 0..=2000).suffix(" ms"));
        });
    });

    section(ui, t.other, |ui| {
        toggle_row(ui, t.fill_on_maximise, None, &mut s.fill_on_maximise);
        divider(ui);
        ui.add_enabled_ui(s.fill_on_maximise, |ui| {
            toggle_row(ui, t.fill_on_task_switch, None, &mut s.fill_on_task_switch);
        });
        divider(ui);
        toggle_row(ui, t.translucenttb, None, &mut s.composition_compat);
        divider(ui);
        toggle_row(ui, t.run_at_startup, None, &mut state.run_at_startup);
        divider(ui);
        row(ui, t.language, None, |ui| {
            let current = Lang::from_code(&s.language).map_or(t.language_auto, Lang::name);
            egui::ComboBox::from_id_salt("language").selected_text(current).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.language, String::new(), t.language_auto);
                for lang in Lang::ALL {
                    ui.selectable_value(&mut s.language, lang.code().to_owned(), lang.name());
                }
            });
        });
    });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let changed = state.settings != state.original;
        if ui.add_enabled(changed, egui::Button::new(t.revert)).clicked() {
            state.settings = state.original.clone();
        }
        if ui.button(t.open_settings_file).clicked() {
            state.action = Some(Action::OpenFile);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| match &state.status {
            Status::Nothing => {}
            Status::Saved => {
                ui.label(RichText::new(t.saved).small().color(p.muted));
            }
            Status::Failed(why) => {
                ui.label(RichText::new(format!("{}: {why}", t.not_saved)).small().color(egui::Color32::from_rgb(0xE8, 0x4A, 0x4A)));
            }
        });
    });
    ui.label(RichText::new(t.autosave_note).small().color(p.muted));
    ui.label(RichText::new(&state.config_path).small().color(p.muted));
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_frames(state: &mut State, frames: usize) {
        let ctx = egui::Context::default();
        crate::theme::apply_styles_only(&ctx);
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
    fn draws_every_dynamic_segment_in_every_language_without_touching_the_settings() {
        for lang in Lang::ALL {
            let mut settings = Settings::defaults(true);
            settings.is_dynamic = true;
            settings.show_widgets = true;
            settings.dynamic_app_list_layout.auto_hide = 2;
            settings.language = lang.code().into();
            for segment in Segment::ALL {
                let mut state = State::new(settings.clone(), "rtb.json".into(), true);
                state.segment = segment;
                state.status = Status::Failed("disk full".into());
                run_frames(&mut state, 3);
                assert_eq!(state.settings, settings, "{lang:?} {segment:?}");
            }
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

    #[test]
    fn the_language_setting_picks_the_text() {
        let mut settings = Settings::defaults(true);
        settings.language = "zh-TW".into();
        let state = State::new(settings, "rtb.json".into(), false);
        assert_eq!(state.lang(), Lang::ZhTw);
        assert_eq!(state.lang().strings().mode, "模式");
    }
}
