# RoundedTB, Rust port

A rewrite of RoundedTB's core in Rust. It does the same job as the C# / WPF
version in `../RoundedTB` (rounded corners, margins and separate segments for
the Windows taskbar) as one small exe with no settings window.

Status: the tray program has run on a real desktop (main taskbar, dynamic
mode). The settings window has been opened and used once; its current look has
only been checked from screenshots. Tracking issue: mcc1/RoundedTB#15.

## Build

```
cd rust
cargo build --release --workspace
cargo test --workspace
```

This builds `target\release\roundedtb.exe` (the tray program, about 0.5 MB)
and `target\release\roundedtb-settings.exe` (the settings window, about 5 MB).
Keep the two next to each other. The C# project and `RoundedTB.sln`
are untouched; both build side by side.

## Use

```
roundedtb.exe [--config <path>]            run in the tray
roundedtb.exe --verify [--config <path>]   read-only report, changes nothing
```

- Settings are read from `%LOCALAPPDATA%\rtb.json`, the same file and format
  the unpackaged C# version uses. The MSIX-installed C# version keeps its own
  copy under `%LOCALAPPDATA%\Packages\<package>\RoamingState\rtb.json`; point
  `--config` at it to use those settings.
- Tray icon menu: Settings..., Reload settings, Open settings file, Open
  log, Exit. Exit puts the taskbar back the way Explorer made it.
- "Settings..." opens `roundedtb-settings.exe`, a separate program so the
  tray program stays small. It writes the settings file as you change
  things, and the tray program applies the new file within 0.1 s. It also
  has "Run RoundedTB when I sign in" (a `RoundedTBRust` value under the
  current user's `Run` registry key).
- The tray menu and the settings window come in English and Traditional
  Chinese. They follow the Windows display language unless the settings
  window's Language box (the `Language` key: `en`, `zh-TW`, or absent) says
  otherwise. All text lives in `src/i18n.rs`; a new language is one more
  `Strings` value there.
- The settings window follows the system's light / dark setting and uses
  Segoe UI and Microsoft JhengHei from the Windows fonts folder.
- Editing the file by hand works the same way. A file that does not parse
  is ignored and the previous settings stay.
- Start it from Explorer or a shortcut, not from a terminal you are going to
  close: closing the terminal kills it before it can restore the taskbar.
- Only one RoundedTB runs at a time. The Rust and C# versions share the same
  lock, so exit one before starting the other.
- Log: `%LOCALAPPDATA%\RoundedTB\logs\roundedtb-rs.log`.

`--verify` measures the taskbars, works out the region this program would
apply and compares it, rectangle by rectangle, with the region the taskbar has
right now. Run it while the C# version is running to check both agree:

```
.\target\release\roundedtb.exe --verify | Out-Host
```

## Layout

| File | What it holds |
|---|---|
| `src/lib.rs` | What both programs share: settings, config, geometry, autohide, startup. |
| `src/geometry.rs` | Pure maths: measurements + settings -> rounded rectangles. Unit-tested. |
| `src/autohide.rs` | Pure autohide decisions (hover groups, show on desktop, simple-mode fade). Unit-tested. |
| `src/settings.rs` | `rtb.json` format, defaults, migration of the old single autohide value. |
| `src/win.rs` | Thin wrappers over Win32 (windows, regions, registry, TranslucentTB, single instance). |
| `src/uia.rs` | App list position from the Windows 11 taskbar's XAML tree (UI Automation). |
| `src/taskbar.rs` | Finding taskbars, measuring, applying and removing the region. |
| `src/worker.rs` | The 0.1 s poll loop. |
| `src/tray.rs` | Tray icon and menu. |
| `src/verify.rs` | The `--verify` report. |
| `src/i18n.rs` | Every user-visible string, per language. |
| `settings/src/theme.rs` | Fonts, colours and spacing of the settings window. |
| `settings-slint/` | The same settings window built with Slint (Fluent style), as a trial next to the egui one: `roundedtb-settings-slint.exe`. The tray menu still opens the egui one. |
| `src/startup.rs` | The run-at-sign-in registry entry. |
| `settings/src/ui.rs` | The settings window's contents (egui); drawn without a window in tests. |
| `settings/src/main.rs` | The settings window: load, save on change, startup entry. |

## Differences from the C# version

- The settings window is a separate program and saves as you go (no Apply
  button). No MSIX package, no hotkey. `ShowSegmentsOnHover` is read but not acted on (per-segment
  autohide replaced it).
- A newly found taskbar (startup, Explorer restart, monitor added) always gets
  its region on the next poll. The C# version relies on a rect change for
  that in simple mode.
- A measurement rejected as implausible is retried on the next poll instead of
  waiting for the next rect change.
- A taskbar whose legacy app list window is missing is still handled (the C#
  loop stops at it), and dynamic mode skips a taskbar whose app list cannot be
  measured at all rather than building a region from zeros.
- The app list is only measured while it is part of the region (dynamic mode
  and not hidden by autohide). That measurement is the expensive part of
  the poll, about 10 ms each.
- The TranslucentTB refresh message is sent with a 0.5 s timeout so a stuck
  TranslucentTB cannot freeze the loop.
