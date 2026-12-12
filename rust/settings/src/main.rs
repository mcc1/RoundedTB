//! The settings window for the Rust port of RoundedTB.
//!
//! A separate program on purpose: the tray program stays a couple of
//! megabytes, and this window's GUI toolkit is only loaded while it is open.
//! It edits `rtb.json`; the tray program notices the file change and applies
//! it, so the two never talk to each other directly.

#![windows_subsystem = "windows"]

mod theme;
mod ui;

use std::path::PathBuf;

use eframe::egui;
use roundedtb::i18n::Lang;
use roundedtb::settings::Settings;
use roundedtb::{config, startup};

struct App {
    state: ui::State,
    config_path: PathBuf,
    /// What is on disk, to save only when something changed.
    saved: Settings,
    startup_applied: bool,
    /// The settings file could not be read; show why and edit nothing, so a
    /// file with a typo in it is never overwritten.
    load_error: Option<String>,
    /// The language the window title was last set in.
    title_lang: Lang,
}

impl App {
    fn new(config_path: PathBuf) -> Self {
        let startup_on = startup::registered().is_some();
        let (settings, load_error) = match config::load(&config_path, true) {
            Ok(settings) => (settings, None),
            Err(e) => (Settings::defaults(true), Some(e)),
        };
        Self {
            title_lang: Lang::resolve(&settings.language),
            state: ui::State::new(settings.clone(), config_path.display().to_string(), startup_on),
            config_path,
            saved: settings,
            startup_applied: startup_on,
            load_error,
        }
    }

    fn core_exe() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.join("roundedtb.exe"))
    }

    fn apply_changes(&mut self) {
        if self.state.settings != self.saved {
            match config::save(&self.config_path, &self.state.settings) {
                Ok(()) => {
                    self.saved = self.state.settings.clone();
                    self.state.status = ui::Status::Saved;
                }
                Err(e) => self.state.status = ui::Status::Failed(e),
            }
        }

        if self.state.run_at_startup != self.startup_applied {
            let result = if self.state.run_at_startup {
                match Self::core_exe().filter(|p| p.exists()) {
                    Some(exe) => startup::enable(&startup::command_line(
                        &exe,
                        &self.config_path,
                        &config::default_path(),
                    )),
                    None => Err(self.state.lang().strings().core_exe_missing.into()),
                }
            } else {
                startup::disable()
            };
            match result {
                Ok(()) => self.startup_applied = self.state.run_at_startup,
                Err(e) => {
                    self.state.status = ui::Status::Failed(e);
                    self.state.run_at_startup = self.startup_applied;
                }
            }
        }

        if let Some(ui::Action::OpenFile) = self.state.action.take() {
            let _ = std::process::Command::new("notepad.exe").arg(&self.config_path).spawn();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let lang = self.state.lang();
        if lang != self.title_lang {
            self.title_lang = lang;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(lang.strings().window_title.into()));
        }
        let panel = egui::Frame::new()
            .fill(theme::palette(ui.visuals().dark_mode).window)
            .inner_margin(egui::Margin::symmetric(20, 12));
        egui::CentralPanel::default().frame(panel).show(ui, |ui| {
            if let Some(error) = &self.load_error {
                let t = lang.strings();
                ui.heading(t.load_error_title);
                ui.label(error);
                ui.label(t.load_error_hint);
                if ui.button(t.open_settings_file).clicked() {
                    let _ = std::process::Command::new("notepad.exe").arg(&self.config_path).spawn();
                }
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| ui::draw(ui, &mut self.state));
        });
        if self.load_error.is_none() {
            self.apply_changes();
        }
    }
}

fn main() -> eframe::Result {
    let mut config_path = config::default_path();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            if let Some(path) = args.next() {
                config_path = PathBuf::from(path);
            }
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 860.0])
            .with_min_inner_size([520.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "RoundedTB settings",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let app = App::new(config_path);
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Title(app.title_lang.strings().window_title.into()));
            Ok(Box::new(app))
        }),
    )
}
