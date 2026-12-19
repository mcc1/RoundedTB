//! The settings window for the Rust port of RoundedTB, built with Slint.
//!
//! A separate program on purpose: the tray program stays about half a
//! megabyte, and the GUI toolkit is only loaded while this window is open.
//! It edits `rtb.json`; the tray program notices the file change and applies
//! it, so the two never talk to each other directly.

#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use roundedtb::i18n::{Lang, Strings};
use roundedtb::settings::{SegmentSettings, Settings};
use roundedtb::{config, startup};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

slint::include_modules!();

struct State {
    settings: Settings,
    /// The settings as they were when the window opened, for "Undo".
    original: Settings,
    /// What is on disk, to save only when something changed.
    saved: Settings,
    /// Which dynamic-mode segment the shape controls edit (index into `segment_layout`).
    segment: i32,
    startup_applied: bool,
    config_path: PathBuf,
}

/// The dynamic-mode layout behind each segment pill, in pill order.
fn segment_layout(settings: &mut Settings, segment: i32) -> &mut SegmentSettings {
    match segment {
        1 => &mut settings.dynamic_tray_layout,
        2 => &mut settings.dynamic_widgets_layout,
        3 => &mut settings.dynamic_secondary_clock_layout,
        4 => &mut settings.dynamic_guest_layout,
        _ => &mut settings.dynamic_app_list_layout,
    }
}

/// The on/off switch of a segment: the app list (0) cannot be switched off.
fn segment_shown(settings: &mut Settings, segment: i32) -> Option<&mut bool> {
    match segment {
        1 => Some(&mut settings.show_tray),
        2 => Some(&mut settings.show_widgets),
        3 => Some(&mut settings.show_secondary_clock),
        4 => Some(&mut settings.show_guests),
        _ => None,
    }
}

/// The width setting of a segment; only the widgets and the clock have one.
fn segment_width(settings: &mut Settings, segment: i32) -> Option<&mut i32> {
    match segment {
        2 => Some(&mut settings.widgets_width),
        3 => Some(&mut settings.clock_width),
        _ => None,
    }
}

/// The layout the shape controls are showing right now.
fn current_layout(state: &mut State) -> &mut SegmentSettings {
    if state.settings.is_dynamic {
        segment_layout(&mut state.settings, state.segment)
    } else {
        &mut state.settings.simple_taskbar_layout
    }
}

/// Position in the language box: 0 is "same as Windows".
fn language_index(setting: &str) -> i32 {
    Lang::from_code(setting)
        .and_then(|lang| Lang::ALL.iter().position(|l| *l == lang))
        .map_or(0, |i| i as i32 + 1)
}

fn language_setting(index: i32) -> String {
    match index {
        i if i >= 1 => Lang::ALL.get(i as usize - 1).map_or(String::new(), |l| l.code().to_owned()),
        _ => String::new(),
    }
}

fn strings_model(items: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.iter().map(|s| SharedString::from(*s)).collect::<Vec<_>>()))
}

/// Chinese text gets the Chinese UI font, a size up: at 14 px its strokes
/// blur together.
fn push_font(ui: &SettingsWindow, lang: Lang) {
    let typo = ui.global::<Typo>();
    match lang {
        Lang::ZhTw => {
            typo.set_family("Microsoft JhengHei UI".into());
            typo.set_body(15.0);
            typo.set_small(13.0);
        }
        Lang::En => {
            typo.set_family("Segoe UI".into());
            typo.set_body(14.0);
            typo.set_small(12.0);
        }
    }
}

fn push_text(ui: &SettingsWindow, t: &Strings) {
    // Windows 10 calls dynamic mode "split" and needs a little setup for it.
    let windows11 = roundedtb::os::is_windows11();
    ui.set_t(Tr {
        window_title: t.window_title.into(),
        tab_appearance: t.tab_appearance.into(),
        tab_behaviour: t.tab_behaviour.into(),
        tab_general: t.tab_general.into(),
        mode: t.mode.into(),
        mode_simple: t.mode_simple.into(),
        mode_simple_hint: t.mode_simple_hint.into(),
        mode_dynamic: if windows11 { t.mode_dynamic } else { t.mode_split }.into(),
        mode_dynamic_hint: if windows11 { t.mode_dynamic_hint } else { t.mode_split_hint }.into(),
        segment: t.segment.into(),
        show_segment: t.show_segment.into(),
        clock_hint: t.clock_hint.into(),
        guests_hint: t.guests_hint.into(),
        guests_join_tray: t.guests_join_tray.into(),
        guests_join_tray_hint: t.guests_join_tray_hint.into(),
        guests_joined_note: t.guests_joined_note.into(),
        width: t.width.into(),
        corner_radius: t.corner_radius.into(),
        margins: t.margins.into(),
        top: t.top.into(),
        bottom: t.bottom.into(),
        left: t.left.into(),
        right: t.right.into(),
        autohide: t.autohide.into(),
        timing: t.timing.into(),
        hover_before_showing: t.hover_before_showing.into(),
        wait_before_hiding: t.wait_before_hiding.into(),
        fill_on_maximise: t.fill_on_maximise.into(),
        fill_on_task_switch: t.fill_on_task_switch.into(),
        windows_under_taskbar: t.windows_under_taskbar.into(),
        windows_under_taskbar_hint: t.windows_under_taskbar_hint.into(),
        segments_on_hover: t.segments_on_hover.into(),
        segments_on_hover_hint: t.segments_on_hover_hint.into(),
        translucenttb: t.translucenttb.into(),
        run_at_startup: t.run_at_startup.into(),
        language: t.language.into(),
        revert: t.revert.into(),
        settings_file: t.settings_file.into(),
        open_settings_file: t.open_settings_file.into(),
        autosave_note: t.autosave_note.into(),
        load_error_title: t.load_error_title.into(),
        load_error_hint: t.load_error_hint.into(),
    });
    ui.set_autohide_modes(strings_model(&t.autohide_modes));
    ui.set_segment_names(strings_model(&[t.app_list, t.tray, t.widgets, t.clock, t.guests]));
    let mut languages = vec![t.language_auto];
    languages.extend(Lang::ALL.iter().map(|l| l.name()));
    ui.set_languages(strings_model(&languages));
}

fn push_layout(ui: &SettingsWindow, state: &mut State) {
    let segment = state.segment;
    let shown = segment_shown(&mut state.settings, segment).map(|v| *v);
    let width = segment_width(&mut state.settings, segment).map(|v| *v);
    ui.set_segment_has_switch(shown.is_some());
    ui.set_segment_shown(shown.unwrap_or(true));
    ui.set_segment_has_width(width.is_some());
    ui.set_segment_width(width.unwrap_or(0));
    let layout = current_layout(state).clone();
    ui.set_radius(layout.corner_radius as f32);
    ui.set_margin_top(layout.margin_top);
    ui.set_margin_bottom(layout.margin_bottom);
    ui.set_margin_left(layout.margin_left);
    ui.set_margin_right(layout.margin_right);
    // A value from a hand-edited file may be outside the list.
    ui.set_autohide(layout.auto_hide.clamp(0, 2));
}

/// Shows `state` in the window.
fn push(ui: &SettingsWindow, state: &mut State) {
    let s = &state.settings;
    push_font(ui, Lang::resolve(&s.language));
    push_text(ui, Lang::resolve(&s.language).strings());
    ui.set_is_dynamic(s.is_dynamic);
    ui.set_segment(state.segment);
    ui.set_reveal_ms(s.hover_reveal_delay_ms as f32);
    ui.set_hide_ms(s.hover_hide_delay_ms as f32);
    ui.set_fill_on_maximise(s.fill_on_maximise);
    ui.set_fill_on_task_switch(s.fill_on_task_switch);
    ui.set_windows_under_taskbar(s.windows_under_taskbar);
    ui.set_segments_on_hover(s.show_segments_on_hover);
    ui.set_guests_join_tray(s.guests_join_tray);
    ui.set_translucenttb(s.composition_compat);
    ui.set_language_index(language_index(&s.language));
    ui.set_run_at_startup(state.startup_applied);
    push_layout(ui, state);
    ui.set_can_revert(state.settings != state.original);
}

/// Reads what the controls say back into `state`.
fn pull(ui: &SettingsWindow, state: &mut State) {
    let s = &mut state.settings;
    s.hover_reveal_delay_ms = ui.get_reveal_ms().round() as i32;
    s.hover_hide_delay_ms = ui.get_hide_ms().round() as i32;
    s.fill_on_maximise = ui.get_fill_on_maximise();
    s.fill_on_task_switch = ui.get_fill_on_task_switch();
    s.windows_under_taskbar = ui.get_windows_under_taskbar();
    s.show_segments_on_hover = ui.get_segments_on_hover();
    s.guests_join_tray = ui.get_guests_join_tray();
    s.composition_compat = ui.get_translucenttb();
    let index = ui.get_language_index();
    if index != language_index(&s.language) {
        s.language = language_setting(index);
    }
    if state.settings.is_dynamic {
        let segment = state.segment;
        if let Some(shown) = segment_shown(&mut state.settings, segment) {
            *shown = ui.get_segment_shown();
        }
        if let Some(width) = segment_width(&mut state.settings, segment) {
            *width = ui.get_segment_width();
        }
    }
    let layout = current_layout(state);
    layout.corner_radius = ui.get_radius().round() as i32;
    layout.margin_top = ui.get_margin_top();
    layout.margin_bottom = ui.get_margin_bottom();
    layout.margin_left = ui.get_margin_left();
    layout.margin_right = ui.get_margin_right();
    // Leave an out-of-range value from the file alone unless it was changed.
    let shown = layout.auto_hide.clamp(0, 2);
    if ui.get_autohide() != shown {
        layout.auto_hide = ui.get_autohide();
    }
}

fn core_exe() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("roundedtb.exe"))
}

/// Saves the file and the startup entry if they differ from what is applied.
fn apply(ui: &SettingsWindow, state: &mut State) {
    let t = Lang::resolve(&state.settings.language).strings();
    let mut failure = None;

    if state.settings != state.saved {
        match config::save(&state.config_path, &state.settings) {
            Ok(()) => state.saved = state.settings.clone(),
            Err(e) => failure = Some(e),
        }
    }

    let wanted = ui.get_run_at_startup();
    if wanted != state.startup_applied {
        let command = core_exe()
            .filter(|p| p.exists())
            .map(|exe| startup::command_line(&exe, &state.config_path, &config::default_path()));
        let result = match command {
            Some(command) => startup::set(wanted, &command, t.startup_blocked),
            None => Err(t.core_exe_missing.into()),
        };
        match result {
            Ok(()) => state.startup_applied = wanted,
            Err(e) => {
                failure = Some(e);
                ui.set_run_at_startup(state.startup_applied);
            }
        }
    }

    match failure {
        Some(why) => {
            ui.set_status(format!("{}: {why}", t.not_saved).into());
            ui.set_status_is_error(true);
        }
        None => {
            ui.set_status(t.saved.into());
            ui.set_status_is_error(false);
        }
    }
    ui.set_can_revert(state.settings != state.original);
}

/// The settings on disk when they are not what this window last wrote.
fn read_external_change(path: &std::path::Path, saved: &Settings) -> Option<Settings> {
    let text = std::fs::read_to_string(path).ok()?;
    let disk = Settings::from_json(text.trim_start_matches('\u{feff}')).ok()?;
    (disk != *saved).then_some(disk)
}

fn open_in_notepad(path: &std::path::Path) {
    let _ = std::process::Command::new("notepad.exe").arg(path).spawn();
}

#[cfg(feature = "screenshot")]
fn screenshot_then_quit(ui: &SettingsWindow) {
    let Ok(path) = std::env::var("RTB_SCREENSHOT_TO") else { return };
    // Which page and segment to show in the picture.
    if let Some(tab) = std::env::var("RTB_SCREENSHOT_TAB").ok().and_then(|v| v.parse().ok()) {
        ui.set_current_tab(tab);
    }
    if std::env::var_os("RTB_SCREENSHOT_LIGHT").is_some() {
        ui.invoke_use_light_scheme();
    }
    if let Some(segment) = std::env::var("RTB_SCREENSHOT_SEGMENT").ok().and_then(|v| v.parse().ok()) {
        ui.invoke_segment_picked(segment);
    }
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(800), move || {
        if let Some(ui) = weak.upgrade() {
            if let Ok(shot) = ui.window().take_snapshot() {
                let _ = image::save_buffer(
                    &path,
                    shot.as_bytes(),
                    shot.width(),
                    shot.height(),
                    image::ColorType::Rgba8,
                );
            }
        }
        let _ = slint::quit_event_loop();
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let mut config_path = config::default_path();
    let mut owner = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            if let Some(path) = args.next() {
                config_path = PathBuf::from(path);
            }
        } else if arg == "--owner" {
            // The tray program that opened this window: close with it.
            owner = args.next().and_then(|pid| pid.parse().ok()).and_then(roundedtb::os::Watched::open);
        }
    }
    let owner_watch = slint::Timer::default();
    if let Some(owner) = owner {
        owner_watch.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(500), move || {
            if owner.has_exited() {
                let _ = slint::quit_event_loop();
            }
        });
    }

    let ui = SettingsWindow::new()?;
    ui.set_config_path(config_path.display().to_string().into());

    let startup_on = startup::is_on();
    let settings = match config::load(&config_path, roundedtb::os::is_windows11()) {
        Ok(settings) => settings,
        Err(e) => {
            // Show why and edit nothing, so a file with a typo in it is
            // never overwritten.
            push_font(&ui, Lang::system());
            push_text(&ui, Lang::system().strings());
            ui.set_load_error(e.into());
            let path = config_path.clone();
            ui.on_open_file(move || open_in_notepad(&path));
            return ui.run();
        }
    };

    let state = Rc::new(RefCell::new(State {
        original: settings.clone(),
        saved: settings.clone(),
        settings,
        segment: 0,
        startup_applied: startup_on,
        config_path: config_path.clone(),
    }));
    push(&ui, &mut state.borrow_mut());

    let (weak, shared) = (ui.as_weak(), state.clone());
    ui.on_edited(move || {
        let Some(ui) = weak.upgrade() else { return };
        let state = &mut shared.borrow_mut();
        let before = Lang::resolve(&state.settings.language);
        pull(&ui, state);
        let after = Lang::resolve(&state.settings.language);
        if after != before {
            push_font(&ui, after);
            push_text(&ui, after.strings());
            // The lists were replaced; show the same choices again.
            ui.set_language_index(language_index(&state.settings.language));
            push_layout(&ui, state);
        }
        apply(&ui, state);
    });

    let (weak, shared) = (ui.as_weak(), state.clone());
    ui.on_mode_picked(move |dynamic| {
        let Some(ui) = weak.upgrade() else { return };
        let state = &mut shared.borrow_mut();
        state.settings.is_dynamic = dynamic;
        ui.set_is_dynamic(dynamic);
        push_layout(&ui, state);
        apply(&ui, state);
    });

    let (weak, shared) = (ui.as_weak(), state.clone());
    ui.on_segment_picked(move |segment| {
        let Some(ui) = weak.upgrade() else { return };
        let state = &mut shared.borrow_mut();
        state.segment = segment;
        ui.set_segment(segment);
        push_layout(&ui, state);
    });

    let (weak, shared) = (ui.as_weak(), state.clone());
    ui.on_revert(move || {
        let Some(ui) = weak.upgrade() else { return };
        let state = &mut shared.borrow_mut();
        state.settings = state.original.clone();
        push(&ui, state);
        apply(&ui, state);
    });

    // The file can change under the window: Win+F2 in the tray program, or
    // an edit by hand. Show the new values instead of overwriting them with
    // stale ones on the next change made here.
    let (weak, shared) = (ui.as_weak(), state.clone());
    let mut seen = config::modified(&config_path);
    let watch = slint::Timer::default();
    watch.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(500), move || {
        let Some(ui) = weak.upgrade() else { return };
        let state = &mut shared.borrow_mut();
        let modified = config::modified(&state.config_path);
        if modified == seen {
            return;
        }
        seen = modified;
        // A file that does not parse (half-typed by hand) is left alone.
        if let Some(disk) = read_external_change(&state.config_path, &state.saved) {
            state.settings = disk.clone();
            state.saved = disk;
            push(&ui, state);
        }
    });

    ui.on_open_file(move || open_in_notepad(&config_path));

    #[cfg(feature = "screenshot")]
    screenshot_then_quit(&ui);

    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_box_round_trips() {
        assert_eq!(language_index(""), 0);
        assert_eq!(language_index("nonsense"), 0);
        assert_eq!(language_setting(0), "");
        for lang in Lang::ALL {
            let index = language_index(lang.code());
            assert!(index >= 1);
            assert_eq!(language_setting(index), lang.code());
        }
        assert_eq!(language_setting(99), "");
    }

    #[test]
    fn an_outside_change_to_the_file_is_noticed_and_our_own_save_is_not() {
        let dir = std::env::temp_dir().join(format!("roundedtb-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rtb.json");

        let ours = Settings::defaults(true);
        config::save(&path, &ours).unwrap();
        assert_eq!(read_external_change(&path, &ours), None);

        // What Win+F2 does in the tray program.
        let mut theirs = ours.clone();
        theirs.show_tray = !theirs.show_tray;
        config::save(&path, &theirs).unwrap();
        assert_eq!(read_external_change(&path, &ours), Some(theirs));

        // A half-typed file is ignored rather than loaded as defaults.
        std::fs::write(&path, "{ \"IsDynamic\": tr").unwrap();
        assert_eq!(read_external_change(&path, &ours), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_pill_edits_its_own_layout() {
        let mut settings = Settings::defaults(true);
        segment_layout(&mut settings, 1).margin_top = 9;
        segment_layout(&mut settings, 3).corner_radius = 1;
        segment_layout(&mut settings, 0).margin_left = 4;
        assert_eq!(settings.dynamic_tray_layout.margin_top, 9);
        assert_eq!(settings.dynamic_secondary_clock_layout.corner_radius, 1);
        assert_eq!(settings.dynamic_app_list_layout.margin_left, 4);
        assert_eq!(settings.dynamic_widgets_layout, SegmentSettings::uniform(7, 3));
    }

    #[test]
    fn only_some_segments_have_a_switch_or_a_width() {
        let mut settings = Settings::defaults(true);
        assert!(segment_shown(&mut settings, 0).is_none());
        assert!(segment_width(&mut settings, 0).is_none());
        assert!(segment_width(&mut settings, 1).is_none());
        *segment_shown(&mut settings, 1).unwrap() = false;
        *segment_width(&mut settings, 3).unwrap() = 222;
        assert!(!settings.show_tray);
        assert_eq!(settings.clock_width, 222);
    }

    #[test]
    fn simple_mode_edits_the_simple_layout() {
        let settings = Settings::defaults(true);
        let mut state = State {
            original: settings.clone(),
            saved: settings.clone(),
            settings,
            segment: 2,
            startup_applied: false,
            config_path: PathBuf::from("rtb.json"),
        };
        state.settings.is_dynamic = false;
        current_layout(&mut state).corner_radius = 20;
        assert_eq!(state.settings.simple_taskbar_layout.corner_radius, 20);
        state.settings.is_dynamic = true;
        current_layout(&mut state).corner_radius = 30;
        assert_eq!(state.settings.dynamic_widgets_layout.corner_radius, 30);
    }
}
