//! RoundedTB, Rust port: rounded corners, margins and separate segments for
//! the Windows taskbar, done by giving the taskbar window a region.
//!
//! Settings live in `rtb.json` (same format as the C# version) and are
//! edited by `roundedtb-settings.exe`; this program applies them.

#![windows_subsystem = "windows"]

mod log;
mod taskbar;
mod tray;
mod uia;
mod verify;
mod win;
mod worker;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};

use roundedtb::{autohide, config, geometry, settings, workarea};
use worker::Shared;

const USAGE: &str = "\
RoundedTB (Rust port)

  roundedtb.exe [--config <path>]            run in the tray
  roundedtb.exe --startup                    the same, started at sign-in: exits
                                             without a message when RoundedTB is
                                             already running
  roundedtb.exe --verify [--config <path>]   print a read-only report: what would be
                                             applied, compared with the taskbar's
                                             current region. Changes nothing.
                                             (pipe it, e.g.  | Out-Host)

Default settings file: %LOCALAPPDATA%\\rtb.json
";

fn message_box(text: &str) {
    let (text, title) = (win::wide(text), win::wide("RoundedTB"));
    unsafe {
        MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONWARNING);
    }
}

static SHUT_DOWN: AtomicBool = AtomicBool::new(false);
static WORKER_DONE: AtomicBool = AtomicBool::new(false);

/// Stops the poll loop and puts every taskbar back the way Explorer made it.
/// Safe to call more than once.
pub fn shutdown(shared: &Shared, worker: Option<thread::JoinHandle<()>>) {
    if SHUT_DOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    shared.stop.store(true, Ordering::SeqCst);
    // Give the loop a moment to finish its tick so it cannot re-apply a
    // region after the reset below. Do not wait forever on a stuck call.
    let deadline = Instant::now() + Duration::from_secs(3);
    while !WORKER_DONE.load(Ordering::SeqCst) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    if WORKER_DONE.load(Ordering::SeqCst) {
        if let Some(handle) = worker {
            let _ = handle.join();
        }
    } else {
        warn!("Poll loop did not stop in time; resetting the taskbars anyway");
    }

    let settings = shared.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    taskbar::reset_all(&settings);
    if shared.work_area_extended.load(Ordering::Relaxed) {
        taskbar::restore_all_work_areas();
    }
    if shared.autohide_side_effects.load(Ordering::Relaxed) {
        win::set_topmost(taskbar::main_taskbar());
        for secondary in taskbar::secondary_taskbars() {
            win::set_topmost(secondary);
        }
    }
    info!("Taskbars reset; exiting");
}

fn main() {
    let mut config_path = config::default_path();
    let mut verify = false;
    let mut at_startup = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => match args.next() {
                Some(path) => config_path = PathBuf::from(path),
                None => {
                    print!("{USAGE}");
                    std::process::exit(2);
                }
            },
            "--verify" => verify = true,
            "--startup" => at_startup = true,
            _ => {
                print!("{USAGE}");
                std::process::exit(if arg == "--help" || arg == "-h" { 0 } else { 2 });
            }
        }
    }

    // Physical pixels everywhere, like the C# version's PerMonitorV2 manifest.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    if verify {
        let (report, ok) = verify::report(&config_path);
        print!("{report}");
        std::process::exit(if ok { 0 } else { 1 });
    }

    log::init();
    // A panic must leave a trace: this is a windowless program, so without
    // this it would just vanish. The poll loop catches its own panics; one on
    // the tray thread ends the process, so put the taskbar back first.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        warn!("PANIC on thread {:?}: {info}", thread::current().name().unwrap_or("?"));
        if thread::current().name() == Some("main") {
            taskbar::reset_all(&settings::Settings::defaults(true));
            warn!("Taskbars reset after a panic on the tray thread");
        }
        default_hook(info);
    }));
    let Some(_instance_lock) = win::acquire_instance_lock() else {
        // Two entries can start RoundedTB at sign-in (the package's startup
        // task and a registry entry left by a copy run without installing).
        // Nobody asked for the second one, so it leaves without a message.
        if at_startup || roundedtb::package::launched_by_startup_task() {
            info!("Another RoundedTB is already running; started at sign-in, so leaving quietly");
            std::process::exit(0);
        }
        info!("Another RoundedTB is already running; not starting");
        message_box(roundedtb::i18n::Lang::system().strings().already_running);
        std::process::exit(3);
    };

    let is_windows11 = win::is_windows11();
    let mut settings = match config::load(&config_path, is_windows11) {
        Ok(settings) => settings,
        Err(e) => {
            warn!("Cannot read settings: {e}");
            message_box(&format!("{}\n\n{e}", roundedtb::i18n::Lang::system().strings().cannot_read_settings));
            std::process::exit(4);
        }
    };
    settings.is_windows11 = is_windows11;
    settings.is_centred = win::taskbar_is_centred();
    info!("RoundedTB (Rust) {} starting, settings: {}", env!("CARGO_PKG_VERSION"), config_path.display());

    let shared = Arc::new(Shared {
        stop: AtomicBool::new(false),
        reload: AtomicBool::new(false),
        config_path,
        settings: Mutex::new(settings),
        autohide_side_effects: AtomicBool::new(false),
        work_area_extended: AtomicBool::new(false),
    });

    let worker = {
        let shared = shared.clone();
        thread::Builder::new()
            .name("poll".into())
            .spawn(move || {
                worker::run(shared);
                WORKER_DONE.store(true, Ordering::SeqCst);
            })
            .expect("cannot start the poll thread")
    };

    tray::run(shared.clone());
    shutdown(&shared, Some(worker));
}
