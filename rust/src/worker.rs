//! The 0.1 s poll loop (port of `Background.DoWork`). Runs on its own thread
//! so slow UI Automation calls never freeze the tray menu.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

use roundedtb::backoff::Backoff;

use crate::autohide::{self, Fade};
use crate::geometry::{self, Visible};
use crate::settings::{Settings, AUTOHIDE_SHOW_ON_DESKTOP};
use crate::taskbar::{self, Taskbar};
use crate::{config, info, warn, win};

pub struct Shared {
    pub stop: AtomicBool,
    /// Set by the tray menu: re-read the settings file now.
    pub reload: AtomicBool,
    pub config_path: PathBuf,
    /// The settings in effect, for the exit cleanup on the main thread.
    pub settings: Mutex<Settings>,
    /// We raised the taskbars to topmost for autohide and should repeat that
    /// on exit, like the C# version.
    pub autohide_side_effects: AtomicBool,
    /// We made a monitor's work area the whole monitor ("maximised windows
    /// under the taskbar") and have to give it back on exit.
    pub work_area_extended: AtomicBool,
}

const TICK: Duration = Duration::from_millis(100);
const FADE_STEP: Duration = Duration::from_millis(15);

struct Worker {
    shared: Arc<Shared>,
    settings: Settings,
    taskbars: Vec<Taskbar>,
    started: Instant,
    infrequent: u32,
    heartbeat: u32,
    config_modified: Option<SystemTime>,
    last_any_autohide: Option<bool>,
    /// Per taskbar: backs off when Explorer undoes a correction as fast as
    /// it is made (see `keep_work_areas`).
    fights: Vec<Fights>,
}

#[derive(Default)]
struct Fights {
    work_area: Backoff,
    snapped: Backoff,
    topmost: Backoff,
}

pub fn run(shared: Arc<Shared>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let settings = shared.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut worker = Worker {
        config_modified: config::modified(&shared.config_path),
        shared,
        settings,
        taskbars: Vec::new(),
        started: Instant::now(),
        infrequent: 0,
        heartbeat: 0,
        last_any_autohide: None,
        fights: Vec::new(),
    };
    worker.settings.ttb_running = win::translucenttb_running();
    worker.rediscover();
    worker.apply_autohide_side_effects();
    info!(
        "Worker started: {} taskbar(s), {} mode, TranslucentTB {}",
        worker.taskbars.len(),
        if worker.settings.is_dynamic { "dynamic" } else { "simple" },
        if worker.settings.ttb_running { "running" } else { "not running" }
    );

    while !worker.shared.stop.load(Ordering::Relaxed) {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| worker.tick())) {
            let message = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            warn!("Poll iteration panicked: {message}");
        }
        thread::sleep(TICK);
    }
    // Drop the UI Automation objects on the thread that created them.
    worker.taskbars.clear();
}

impl Worker {
    fn rediscover(&mut self) {
        self.taskbars = taskbar::discover(self.settings.is_windows11, true, &self.settings.guest_window_classes);
        self.fights.clear();
        for tb in &self.taskbars {
            win::ensure_layered(tb.hwnd);
        }
    }

    fn publish_settings(&self) {
        *self.shared.settings.lock().unwrap_or_else(|e| e.into_inner()) = self.settings.clone();
    }

    fn reload_settings(&mut self) {
        match config::load(&self.shared.config_path, self.settings.is_windows11) {
            Ok(mut new) => {
                new.is_windows11 = self.settings.is_windows11;
                new.ttb_running = self.settings.ttb_running;
                self.settings = new;
                self.publish_settings();
                for tb in &mut self.taskbars {
                    tb.ignored = true;
                }
                self.apply_autohide_side_effects();
                info!("Settings reloaded");
            }
            Err(e) => warn!("Settings not reloaded, keeping the previous ones: {e}"),
        }
    }

    /// Once per change of "does anything autohide": keep the taskbar topmost
    /// and tell the shell it is an always-on-top appbar (port of
    /// `MainWindow.AutoHide`).
    fn apply_autohide_side_effects(&mut self) {
        let now = self.settings.any_autohide();
        if self.last_any_autohide == Some(now) {
            return;
        }
        if now {
            for tb in &self.taskbars {
                win::set_topmost(tb.hwnd);
                win::set_appbar_always_on_top(tb.hwnd);
            }
        } else if self.last_any_autohide == Some(true) {
            for tb in &self.taskbars {
                win::set_topmost(tb.hwnd);
            }
        }
        self.last_any_autohide = Some(now);
        self.shared.autohide_side_effects.store(now, Ordering::Relaxed);
    }

    /// "Maximised windows under the taskbar": keep every monitor's work area
    /// the whole monitor (Explorer puts its own back now and then), keep the
    /// taskbar above maximised windows, and undo it all when switched off.
    fn keep_work_areas(&mut self) {
        if !self.settings.windows_under_taskbar {
            if self.shared.work_area_extended.swap(false, Ordering::Relaxed) {
                for tb in &self.taskbars {
                    taskbar::restore_work_area(tb.hwnd);
                }
                info!("Work areas given back to Explorer");
            }
            return;
        }
        self.fights.resize_with(self.taskbars.len(), Fights::default);
        let now = Instant::now();
        for (index, (tb, fights)) in self.taskbars.iter().zip(self.fights.iter_mut()).enumerate() {
            if fights.work_area.allowed(now) && taskbar::extend_work_area(tb.hwnd) {
                self.shared.work_area_extended.store(true, Ordering::Relaxed);
                info!("Taskbar {index}: work area set to the whole monitor");
                if fights.work_area.record(now) {
                    warn!("Taskbar {index}: Explorer keeps putting its work area back; leaving it alone for a minute");
                }
            }
            if fights.snapped.allowed(now) && taskbar::stretch_snapped_windows(tb.hwnd) > 0 && fights.snapped.record(now) {
                warn!("Taskbar {index}: snapped windows keep moving back; leaving them alone for a minute");
            }
            // Explorer drops the taskbar below a window that covers the whole
            // monitor, taking it for a full-screen program. A maximised one is not.
            if fights.topmost.allowed(now) && !win::is_topmost(tb.hwnd) && win::foreground_maximised_on_monitor_of(tb.hwnd) {
                win::set_topmost(tb.hwnd);
                info!("Taskbar {index}: raised back above a maximised window");
                if fights.topmost.record(now) {
                    warn!("Taskbar {index}: Explorer keeps dropping the taskbar; leaving it alone for a minute");
                }
            }
        }
    }

    fn tick(&mut self) {
        // Things that only need doing about once a second.
        self.infrequent += 1;
        self.heartbeat += 1;
        if self.heartbeat >= 6000 {
            // Every ~10 minutes, so the log shows until when the loop was alive.
            self.heartbeat = 0;
            info!("Still running");
        }
        if self.infrequent >= 10 {
            self.infrequent = 0;
            for tb in &mut self.taskbars {
                if !(self.settings.is_dynamic && tb.dynamic.visible.app_list) {
                    continue;
                }
                if let Some(xaml) = tb.app_list_xaml.as_mut() {
                    xaml.reload();
                }
            }
            let ttb = win::translucenttb_running();
            if ttb != self.settings.ttb_running {
                self.settings.ttb_running = ttb;
                self.publish_settings();
            }
        }
        // Saving the settings file is how settings are changed (by hand or by
        // the settings window), so pick an edit up right away.
        let modified = config::modified(&self.shared.config_path);
        if modified != self.config_modified {
            self.config_modified = modified;
            self.shared.reload.store(true, Ordering::Relaxed);
        }
        if self.shared.reload.swap(false, Ordering::Relaxed) {
            self.reload_settings();
        }

        self.settings.is_centred = win::taskbar_is_centred();

        let main = self.taskbars.first().map_or(0, |tb| tb.hwnd);
        if self.taskbars.is_empty()
            || taskbar::count_or_handle_changed(self.taskbars.len(), main)
            || self.taskbars.iter().any(|tb| !win::is_window(tb.hwnd))
        {
            if taskbar::main_taskbar() == 0 {
                // Explorer is restarting; try again next tick.
                return;
            }
            info!("Taskbars changed; looking them up again");
            self.rediscover();
        }

        self.keep_work_areas();

        let settings = &self.settings;
        let now_ms = self.started.elapsed().as_millis() as u64;
        for (index, tb) in self.taskbars.iter_mut().enumerate() {
            if taskbar::should_be_filled(tb.hwnd, settings) {
                if !tb.ignored {
                    taskbar::reset(tb.hwnd, settings);
                    tb.ignored = true;
                    tb.region_applied = false;
                }
                continue;
            }

            // Something else (Explorer, a display mode change) can drop the
            // region without moving the taskbar, which the rect comparison
            // below never notices. The whole taskbar rectangle then takes
            // clicks again, including where nothing is drawn. Re-apply it.
            if tb.region_applied && !win::has_region(tb.hwnd) {
                tb.ignored = true;
                tb.region_lost_count += 1;
                let due = tb.region_lost_logged_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(60));
                if due {
                    warn!(
                        "Taskbar {index} (hwnd=0x{:X}) lost its region; re-applying. Seen {} time(s) since the last report.",
                        tb.hwnd, tb.region_lost_count
                    );
                    tb.region_lost_logged_at = Some(Instant::now());
                    tb.region_lost_count = 0;
                }
            }

            // "Show segments on hover" overrides the tray and widgets switches
            // for this taskbar, from where the cursor is right now.
            let hover = (settings.is_dynamic && settings.show_segments_on_hover)
                .then(|| geometry::hover_segments(settings, &tb.m, win::cursor_pos()))
                .flatten();
            if hover != tb.hover {
                tb.hover = hover;
                tb.ignored = true;
            }
            let hovered;
            let settings = match hover {
                Some((show_tray, show_widgets)) => {
                    hovered = Settings { show_tray, show_widgets, ..settings.clone() };
                    &hovered
                }
                None => settings,
            };

            autohide_tick(tb, settings, now_ms);

            // The app list only matters while it is a segment of the region:
            // not in simple mode, and not while autohide has it hidden.
            let new = tb.measure(settings.is_dynamic && tb.dynamic.visible.app_list, &settings.guest_window_classes);

            if geometry::refresh_required(&tb.m, &new, settings.is_dynamic) || tb.ignored {
                // A measurement taken mid-layout is skipped; `ignored` stays
                // set so the region is built as soon as a sane one arrives.
                let usable = geometry::uses_simple_region(settings, &new)
                    || (new.app_list.width() > 0 && geometry::dynamic_update_valid(tb.m.scale, &new));
                if usable {
                    tb.ignored = false;
                    tb.m = new;
                    if taskbar::apply(tb, settings) {
                        tb.region_applied = true;
                    }
                }
            }
        }
    }
}

fn needs_alpha_restore(tb: &Taskbar) -> bool {
    win::alpha(tb.hwnd) != Some(255)
}

/// Back to a normal layered window: alpha 255, taking clicks.
fn restore_full_alpha(tb: &mut Taskbar) {
    win::ensure_layered(tb.hwnd);
    if win::alpha(tb.hwnd) != Some(255) {
        win::set_alpha(tb.hwnd, 255);
    }
    win::set_click_through(tb.hwnd, false);
    tb.hidden = false;
}

fn autohide_tick(tb: &mut Taskbar, settings: &Settings, now_ms: u64) {
    if !settings.is_dynamic {
        tb.dynamic.visible = Visible::ALL;
        let mode = settings.simple_taskbar_layout.auto_hide;
        if mode > 0 {
            simple_autohide(tb, settings, mode, now_ms);
        } else if tb.hidden || needs_alpha_restore(tb) {
            restore_full_alpha(tb);
            tb.ignored = true;
        }
        return;
    }

    // Dynamic mode hides by leaving segments out of the region, never by
    // alpha; undo a fade left over from simple mode.
    if needs_alpha_restore(tb) {
        restore_full_alpha(tb);
    }
    let desktop = autohide::needs_desktop_check(settings) && win::is_foreground_desktop();
    if autohide::dynamic_tick(&mut tb.dynamic, settings, &tb.m, win::cursor_pos(), desktop, now_ms) {
        tb.ignored = true;
    }
}

/// Simple mode's whole-taskbar fade: alpha 255 <-> 1, click-through while hidden.
fn simple_autohide(tb: &mut Taskbar, settings: &Settings, mode: i32, now_ms: u64) {
    let mut hover_rect = tb.m.taskbar;
    if tb.hidden {
        hover_rect.top = hover_rect.bottom - 2;
    }
    let (x, y) = win::cursor_pos();
    let hovering = hover_rect.contains(x, y);
    let force_show = mode == AUTOHIDE_SHOW_ON_DESKTOP && win::is_foreground_desktop();
    let opacity = win::alpha(tb.hwnd).unwrap_or(0);
    let fade = autohide::simple_tick(&mut tb.simple, settings, opacity, hovering, force_show, now_ms);

    if win::ensure_layered(tb.hwnd) {
        // Something stripped the layered style; it is back at full alpha now.
        tb.hidden = false;
        return;
    }

    match fade {
        Fade::In => {
            win::set_click_through(tb.hwnd, false);
            for alpha in [63, 127, 191] {
                win::set_alpha(tb.hwnd, alpha);
                thread::sleep(FADE_STEP);
            }
            win::set_alpha(tb.hwnd, 255);
            tb.ignored = true;
            tb.hidden = false;
        }
        Fade::Out => {
            for alpha in [191, 127, 63] {
                win::set_alpha(tb.hwnd, alpha);
                thread::sleep(FADE_STEP);
            }
            win::set_alpha(tb.hwnd, 1);
            win::set_click_through(tb.hwnd, true);
            tb.ignored = true;
            tb.hidden = true;
        }
        Fade::None => {}
    }
}
