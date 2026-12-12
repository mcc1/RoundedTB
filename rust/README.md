# RoundedTB, Rust port

A rewrite of RoundedTB's core in Rust. It does the same job as the C# / WPF
version in `../RoundedTB` (rounded corners, margins and separate segments for
the Windows taskbar) as one small exe with no settings window.

Status: first round. Built and unit-tested; not yet tested on a real desktop
by a person. Tracking issue: mcc1/RoundedTB#15.

## Build

```
cd rust
cargo build --release
cargo test
```

The exe is `target\release\roundedtb.exe`. The C# project and `RoundedTB.sln`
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
- Edit the file and save: the change is picked up within about a second.
  A file that does not parse is ignored and the previous settings stay.
- Tray icon menu: Reload settings, Open settings file, Open log, Exit.
  Exit puts the taskbar back the way Explorer made it.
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
| `src/geometry.rs` | Pure maths: measurements + settings -> rounded rectangles. Unit-tested. |
| `src/autohide.rs` | Pure autohide decisions (hover groups, show on desktop, simple-mode fade). Unit-tested. |
| `src/settings.rs` | `rtb.json` format, defaults, migration of the old single autohide value. |
| `src/win.rs` | Thin wrappers over Win32 (windows, regions, registry, TranslucentTB, single instance). |
| `src/uia.rs` | App list position from the Windows 11 taskbar's XAML tree (UI Automation). |
| `src/taskbar.rs` | Finding taskbars, measuring, applying and removing the region. |
| `src/worker.rs` | The 0.1 s poll loop. |
| `src/tray.rs` | Tray icon and menu. |
| `src/verify.rs` | The `--verify` report. |

## Differences from the C# version

- No settings window, no start-with-Windows toggle, no MSIX package, no
  hotkey. `ShowSegmentsOnHover` is read but not acted on (per-segment
  autohide replaced it).
- A newly found taskbar (startup, Explorer restart, monitor added) always gets
  its region on the next poll. The C# version relies on a rect change for
  that in simple mode.
- A measurement rejected as implausible is retried on the next poll instead of
  waiting for the next rect change.
- A taskbar whose legacy app list window is missing is still handled (the C#
  loop stops at it), and dynamic mode skips a taskbar whose app list cannot be
  measured at all rather than building a region from zeros.
- The TranslucentTB refresh message is sent with a 0.5 s timeout so a stuck
  TranslucentTB cannot freeze the loop.
