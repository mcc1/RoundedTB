# RoundedTB, Rust version

RoundedTB written in Rust: rounded corners, margins and separate segments for
the Windows taskbar, as a small tray program plus a settings window. It
replaced the C# / WPF version, which is kept on the `csharp-backup` branch.

Status: the tray program has run on a real desktop (main taskbar, dynamic
mode). The settings window (Slint) was chosen by the owner over an egui version;
its behaviour has not been tested systematically. Tracking issue: mcc1/RoundedTB#15.

## Build

```
cd rust
cargo build --release --workspace
cargo test --workspace
```

This builds `target\release\roundedtb.exe` (the tray program, about 0.5 MB)
and `target\release\roundedtb-settings.exe` (the settings window, about 11 MB).
Keep the two next to each other. `.github\scripts\Build-Package.ps1` packs
them into the MSIX bundle (see `../packaging`).

## Use

```
roundedtb.exe [--config <path>]            run in the tray
roundedtb.exe --verify [--config <path>]   read-only report, changes nothing
```

- Settings are read from `%LOCALAPPDATA%\rtb.json`, or, when installed from
  the MSIX package, from
  `%LOCALAPPDATA%\Packages\<package>\RoamingState\rtb.json`. Both are where
  the C# version kept the file, in the same format, so settings carry over.
  `--config` overrides the location.
- Tray icon menu: Settings..., Reload settings, Open settings file, Open
  log, Exit. Exit puts the taskbar back the way Explorer made it.
- "Settings..." opens `roundedtb-settings.exe`, a separate program so the
  tray program stays small. It writes the settings file as you change
  things, and the tray program applies the new file within 0.1 s. It also
  has "Run when I sign in": the package's startup task when installed from
  the MSIX package, otherwise a `RoundedTBRust` value under the current
  user's `Run` registry key.
- The tray menu and the settings window come in English and Traditional
  Chinese. They follow the Windows display language unless the settings
  window's Language box (the `Language` key: `en`, `zh-TW`, or absent) says
  otherwise. All text lives in `src/i18n.rs`; a new language is one more
  `Strings` value there.
- The settings window is built with Slint in its Fluent (Windows 11) style
  and follows the system's light / dark setting. An egui version was tried
  first and dropped; it is in the history at commit 2c6d1bb.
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
| `src/tray.rs` | Tray icon, menu and the Win+F2 hotkey. |
| `src/os.rs` | Windows 10 or 11. |
| `build.rs` | Puts the icon and version details into the exe. |
| `src/verify.rs` | The `--verify` report. |
| `src/i18n.rs` | Every user-visible string, per language. |
| `src/startup.rs` | The run-at-sign-in registry entry. |
| `settings/ui/settings.slint` | The settings window's layout (Slint, Fluent style). No logic. |
| `settings/src/main.rs` | The settings window's logic: load, show, save on change, startup entry. |

## Plug-ins

Some programs put a widget of their own on the taskbar as a child window
(Argus' taskbar monitor is one). In dynamic mode such a window is only visible
where the taskbar's region lets it, so RoundedTB gives each one a piece of the
region. They are the "Plug-ins" segment in the settings window: one switch,
shape and autohide setting shared by all of them.

- The piece's sides sit 9 pixels out from the plug-in, less the left / right
  margin, so a larger margin cuts in as it does on every other segment.
- A plug-in that comes within 6 pixels of the tray segment (or of the next
  plug-in) reaches under that neighbour's rounded corners, so the two read as
  one block with no gap. It keeps its own shape, switch and autohide; a larger
  right margin pulls it apart again.
- "Make them part of the tray" (`GuestsJoinTray`) draws the plug-ins that
  lead up to the tray as one piece with it. They then take everything from
  the tray segment: its switch, shape, margins and autohide, and hovering a
  plug-in counts as hovering the tray. The plug-in controls are greyed out.
- Where a plug-in sits, the cursor is over the plug-ins (or the tray, when
  they are part of it) and no other segment, so revealing one hidden segment
  never brings another one back.
- Which windows count is the `GuestWindowClasses` list in `rtb.json`
  (`["ArgusTaskbarMonitor"]` to start with). To add another widget, find its
  window class with a tool such as Spy++ or WinSpy (it must be a child of
  `Shell_TrayWnd`) and add the class name to the list. Widgets drawn as a
  separate window on top of the taskbar need nothing and are not affected.
- A settings file from before this existed keeps plug-ins looking as they
  did: the tray's corner radius, top and bottom margins and autohide, and
  6 pixels of room on each side.

## Differences from the C# version

- Segments that hide themselves each come back on their own when hovered.
  The C# version brought back every segment with the same autohide setting
  together.
- A larger left margin on the tray segment cuts in, like every other margin.
  In the C# version it made the segment wider. Files written before this
  (no `LayoutRevision` key) are converted on load so nothing moves.

- The settings window is a separate program and saves as you go (no Apply
  button). It follows changes made to the file while it is open (Win+F2, an
  edit by hand).
- Windows 10 (split mode) uses the same code paths as the C# version, but
  nobody has run this port on Windows 10 yet.
- With "show the tray and widgets only on hover" on, each taskbar shows them
  for its own cursor position. The C# version changed the switches for every
  taskbar at once.
- Started at sign-in while RoundedTB is already running, it exits without a
  message (the package's startup task, or `--startup` in the registry entry).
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
