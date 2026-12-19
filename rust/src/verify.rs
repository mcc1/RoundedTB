//! `--verify`: a read-only report. Measures the real taskbars, works out the
//! region this program would apply, and compares it rectangle by rectangle
//! with the region the taskbar window has right now (for example the one the
//! running C# version applied). Nothing on the taskbar is changed.

use std::fmt::Write;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW,
    WS_POPUP,
};

use crate::geometry::{self, Measured, Rect, RoundRect, Visible};
use crate::settings::Settings;
use crate::win::{self, wide, Region};
use crate::{config, taskbar};

fn describe(parts: &[RoundRect]) -> String {
    if parts.is_empty() {
        return "(empty)".into();
    }
    parts
        .iter()
        .map(|p| format!("[{},{} {},{} r{}]", p.left, p.top, p.right, p.bottom, p.radius))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn rect_text(r: &Rect) -> String {
    format!("({},{})-({},{})", r.left, r.top, r.right, r.bottom)
}

/// Every region this program could apply for these measurements, with a name.
fn candidates(settings: &Settings, m: &Measured) -> Vec<(String, Vec<RoundRect>)> {
    let mut list = vec![("simple".to_string(), vec![geometry::simple_region(settings, m)])];
    for bits in (0..32u8).rev() {
        let visible = Visible {
            app_list: bits & 8 != 0,
            tray: bits & 4 != 0,
            widgets: bits & 2 != 0,
            clock: bits & 1 != 0,
            guests: bits & 16 != 0,
        };
        let parts = geometry::dynamic_region(settings, m, visible);
        if list.iter().any(|(_, p)| *p == parts) {
            continue;
        }
        // Name only the segments that can contribute with these settings.
        let mut shown = Vec::new();
        if visible.app_list { shown.push("app list") }
        if visible.tray && settings.show_tray { shown.push("tray") }
        let has_guests = m.present_guests().next().is_some();
        if settings.guests_join_tray {
            if visible.tray && settings.show_tray && has_guests { shown.push("plug-ins (part of the tray)") }
        } else if visible.guests && settings.show_guests && has_guests {
            shown.push("plug-ins")
        }
        if visible.widgets && settings.show_widgets { shown.push("widgets") }
        if visible.clock && settings.show_secondary_clock && m.is_secondary { shown.push("clock") }
        let name = if shown.is_empty() { "nothing".to_string() } else { shown.join(" + ") };
        list.push((format!("dynamic, showing {name}"), parts));
    }
    list
}

unsafe extern "system" fn test_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Applies `parts` to a hidden window of our own with the taskbar's size and
/// reads the region back, to prove the real apply path sets what was computed.
fn round_trip(size: &Rect, parts: &[RoundRect]) -> Option<bool> {
    unsafe {
        let class = wide("RoundedTBRustVerify");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(test_wndproc),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            size.width(),
            size.height(),
            None,
            None,
            None,
            None,
        )
        .ok()?;
        let handle = hwnd.0 as isize;
        let applied = win::apply_region(handle, parts);
        let read_back = win::window_region(handle).map(|r| r.rects());
        let _ = DestroyWindow(hwnd);
        Some(applied && read_back == Some(Region::from_parts(parts).rects()))
    }
}

/// Builds the report. The bool is true when every taskbar that has a region
/// right now has exactly one this program would also produce.
pub fn report(config_path: &Path) -> (String, bool) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut out = String::new();
    let is_windows11 = win::is_windows11();
    let mut settings = match config::load(config_path, is_windows11) {
        Ok(s) => s,
        Err(e) => return (format!("Cannot read settings: {e}\n"), false),
    };
    settings.is_windows11 = is_windows11;
    settings.is_centred = win::taskbar_is_centred();

    let _ = writeln!(out, "settings file : {}", config_path.display());
    let _ = writeln!(
        out,
        "mode          : {}, {}, tray segment {}, widgets segment {}, secondary clock {}",
        if settings.is_dynamic { "dynamic" } else { "simple" },
        if settings.is_centred { "centred" } else { "left-aligned" },
        if settings.show_tray { "on" } else { "off" },
        if settings.show_widgets { "on" } else { "off" },
        if settings.show_secondary_clock { "on" } else { "off" },
    );
    let _ = writeln!(out, "Windows 11    : {is_windows11}");
    let _ = writeln!(out, "other RoundedTB instance running : {}", win::another_instance_running());
    let _ = writeln!(out, "TranslucentTB running            : {}", win::translucenttb_running());

    let taskbars = taskbar::discover(is_windows11, true, &settings.guest_window_classes);
    if taskbars.is_empty() {
        let _ = writeln!(out, "No taskbar found.");
        return (out, false);
    }

    let mut all_match = true;
    for (index, tb) in taskbars.iter().enumerate() {
        let m = tb.measure(true, &settings.guest_window_classes);
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "taskbar {index} ({}) hwnd=0x{:X} scale={}",
            if m.is_secondary { "secondary" } else { "main" },
            tb.hwnd,
            m.scale
        );
        let _ = writeln!(out, "  taskbar  {}", rect_text(&m.taskbar));
        if let Some((monitor, work)) = win::monitor_and_work_area(tb.hwnd) {
            let reserved = roundedtb::workarea::reserved_work_area(monitor, m.taskbar);
            let state = if work == monitor && reserved != monitor {
                "whole monitor: maximised windows go under the taskbar"
            } else if work == reserved {
                "what Explorer reserves"
            } else {
                "set by something else"
            };
            let _ = writeln!(
                out,
                "  work area {}  ({state}; option {} in the settings)",
                rect_text(&work),
                if settings.windows_under_taskbar { "on" } else { "off" }
            );
        }
        let _ = writeln!(
            out,
            "  app list {}  (source: {})",
            rect_text(&m.app_list),
            if tb.app_list_xaml.as_ref().and_then(|x| x.rect()).is_some() { "UI Automation" } else { "legacy window" }
        );
        if let Some(xaml) = tb.app_list_xaml.as_ref() {
            // The poll does this up to 10x a second while the app list is shown.
            let time = |f: &dyn Fn() -> Option<Rect>| {
                let start = std::time::Instant::now();
                let mut answer = None;
                for _ in 0..50 {
                    answer = f();
                }
                (answer, start.elapsed().as_secs_f64() * 1000.0 / 50.0)
            };
            let (_, ms) = time(&|| xaml.rect());
            let _ = writeln!(out, "           one UI Automation measurement takes {ms:.1} ms");
        }
        let _ = writeln!(out, "  tray     {}", rect_text(&m.tray));
        let _ = writeln!(
            out,
            "  plug-in classes looked for: {}{}",
            settings.guest_window_classes.join(", "),
            if settings.guests_join_tray { " (shown as part of the tray)" } else { "" }
        );
        for guest in m.present_guests() {
            let _ = writeln!(out, "  plug-in  {}", rect_text(guest));
        }
        // "Show segments on hover": what the cursor position means right now.
        let cursor = win::cursor_pos();
        let hover = match geometry::hover_segments(&settings, &m, cursor) {
            Some((tray, widgets)) => format!("tray {}, widgets {}", if tray { "shown" } else { "hidden" }, if widgets { "shown" } else { "hidden" }),
            None => "tray not located, switches left alone".to_string(),
        };
        let _ = writeln!(
            out,
            "  on hover ({}): cursor at {},{} -> {hover}",
            if settings.is_dynamic && settings.show_segments_on_hover { "on" } else { "off in the settings" },
            cursor.0,
            cursor.1
        );

        let (now_parts, simple) = taskbar::region_parts(&settings, &m, Visible::ALL);
        let _ = writeln!(
            out,
            "  would apply ({}, everything shown): {}",
            if simple { "simple" } else { "dynamic" },
            describe(&now_parts)
        );

        let list = candidates(&settings, &m);
        match win::window_region(tb.hwnd) {
            None => {
                let _ = writeln!(out, "  live region: none (nothing has shaped this taskbar)");
            }
            Some(live) => {
                let live = live.rects();
                let _ = writeln!(out, "  live region: {} rectangle(s)", live.len());
                match list.iter().find(|(_, parts)| Region::from_parts(parts).rects() == live) {
                    Some((name, parts)) => {
                        let _ = writeln!(out, "  MATCH: identical to this program's \"{name}\" region");
                        let _ = writeln!(out, "         {}", describe(parts));
                    }
                    None => {
                        all_match = false;
                        let _ = writeln!(out, "  NO MATCH with any region this program would build");
                        let bounds = live.iter().fold(None, |acc: Option<Rect>, r| {
                            Some(match acc {
                                None => *r,
                                Some(a) => Rect::new(
                                    a.left.min(r.left),
                                    a.top.min(r.top),
                                    a.right.max(r.right),
                                    a.bottom.max(r.bottom),
                                ),
                            })
                        });
                        if let Some(b) = bounds {
                            let _ = writeln!(out, "         live bounds {}", rect_text(&b));
                        }
                        for r in live.iter().take(12) {
                            let _ = writeln!(out, "         live {}", rect_text(r));
                        }
                    }
                }
            }
        }

        for (name, parts) in [
            ("simple", vec![geometry::simple_region(&settings, &m)]),
            ("dynamic", geometry::dynamic_region(&settings, &m, Visible::ALL)),
        ] {
            let result = match round_trip(&m.taskbar, &parts) {
                Some(true) => "OK (read back identical)",
                Some(false) => "DIFFERENT",
                None => "could not create the test window",
            };
            if result != "OK (read back identical)" {
                all_match = false;
            }
            let _ = writeln!(out, "  apply/read-back on a hidden test window, {name}: {result}");
        }
    }
    (out, all_match)
}
