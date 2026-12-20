//! The parts of RoundedTB shared between the tray program (`roundedtb.exe`)
//! and the settings window (`roundedtb-settings.exe`): the settings file and
//! the pure region / autohide maths.

pub mod autohide;
pub mod backoff;
pub mod config;
pub mod geometry;
pub mod i18n;
pub mod os;
pub mod package;
pub mod settings;
pub mod startup;
pub mod workarea;
