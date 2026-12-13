![RoundedTB Community Edition](https://raw.githubusercontent.com/PeterMaZep/RoundedTB-Community-edition/713291f011e8343af14a6960c5c4974d9fdd387d/RoundedTB%20Community%20Edition.png)

# RoundedTB

#### Add margins, rounded corners and segments to your taskbars!

![image](https://user-images.githubusercontent.com/31840547/134795141-76349eaf-12da-40f8-b2a0-d7b7c268d152.png)

## Current status

RoundedTB is now written in Rust. The earlier C# / WPF version is kept on the
[`csharp-backup`](https://github.com/mcc1/RoundedTB/tree/csharp-backup) branch.

The Rust version does the same job with a small tray program
(`roundedtb.exe`, about 0.5 MB) and a separate settings window
(`roundedtb-settings.exe`) that is only loaded while it is open. It reads the
same `rtb.json` as before, so settings carry over. Win+F2 switches the tray
segment on or off, as before. Split mode on Windows 10 is carried over but has
not been tried on a Windows 10 machine. Details are in
[rust/README.md](rust/README.md).

## How do I get it?

Grab the latest build from the [Releases](https://github.com/mcc1/RoundedTB/releases) tab. Two options are attached to each release:

- **`RoundedTB-vX.Y.Z.zip`** – portable build. Unzip it and run `roundedtb.exe`.
- **`RoundedTB.Package_X.Y.Z.0_x64.msixbundle`** + **`RoundedTB.cer`** – MSIX install. The bundle is signed with a self-signed certificate, so import `RoundedTB.cer` into `Local Machine \ Trusted People` before double-clicking the bundle. Full steps are in `INSTALL.txt` on the release.

If you'd rather live on the edge, you can compile it yourself using the instructions below.

## How do I build it?

You need the Rust toolchain (stable, MSVC).

```
cd rust
cargo build --release --workspace
cargo test --workspace
```

The two programs end up in `rust\target\release\`. Keep them next to each other.

To make the MSIX bundle as well, with the Windows SDK installed:

```
pwsh .github\scripts\Build-Package.ps1 -OutDir out
```

## To use

RoundedTB sits in the tray. Right-click its icon for the menu; "Settings..."
opens the settings window. Changes are saved and applied as you make them.

- **Mode** - *Simple* rounds the whole taskbar as one piece. *Dynamic* (Windows 11) splits it into rounded segments that follow the app icons, a bit like macOS' Dock.
- **Segments** - in dynamic mode, whether the tray, the widgets button and the clock on secondary taskbars get their own segment. On the main taskbar the clock is part of the tray.
- **Plug-ins** - widgets other programs put on the taskbar (Argus' taskbar monitor, for one) are a segment too, with their own switch, shape and autohide. More in [rust/README.md](rust/README.md#plug-ins).
- **Corner radius** and **Margins** - how round the corners are and how many pixels to cut from each side. Each dynamic segment has its own. Negative margins hide the corners on that side, so the taskbar can "attach" to a screen edge.
- **Autohide** - per segment: always shown, hidden until you hover, or shown only while the desktop is in front. The two timing sliders set how long to hover before it shows and how long before it hides again.
- **Full taskbar while a window is maximised** - drops the shaping while a window is maximised on that monitor.
- **TranslucentTB integration** - apps that alter the composition of the taskbar don't let RoundedTB's changes show up automatically. With this on, RoundedTB asks [TranslucentTB](https://github.com/TranslucentTB/TranslucentTB) to refresh. It may flicker slightly.
- **Run when I sign in** and **Language** (English, Traditional Chinese).

## Known issues

- Auto-hiding is still incredibly experimental and may lead to a lot of flickering, especially with TranslucentTB compatibility or dynamic mode enabled. ([#36](https://github.com/torchgm/RoundedTB/issues/36))
- Rounded corners are not antialiased due to a Windows limitation. ([#4](https://github.com/torchgm/RoundedTB/issues/4))
- Dynamic mode won't hide the left side of the taskbar if the taskbar alignment has never been changed. This can be worked around by changing the alignment to Left and back to Center. ([#98](https://github.com/torchgm/RoundedTB/issues/98))
- Dynamic mode only works correctly when the taskbar is horizontal at the top/bottom of the screen.
- When using dynamic mode, the taskbar may occasionally become too large, too small or not update. This can usually be fixed by moving a window to or from that monitor or briefly changing the taskbar alignment. These issues will be reduced in upcoming updates, don't worry! I just need to refactor a lot of code first.
- Compatibility with taskbar mods outside of TranslucentTB version 2021.5 is not currently guaranteed.

## Other info

RoundedTB is just a hobby of mine, and I'm certainly not an expert in this field, so I'm really sorry if you encounter a bug! If anything breaks catastrophically, press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Esc</kbd> to open Task Manager, end RoundedTB and then restart Explorer. At worst, just reboot your PC. RoundedTB makes no permanent changes (though it will run on startup if you enable it in the settings window), so restarting should clear any issues.

Feel free to let me know about any bugs by filing an issue so I can look into it. Alternatively if you want to discuss RoundedTB, get some insider sneak-peeks, need some assistance or just want to see what I'm up to, then feel free to join the [Discord server](https://discord.gg/wYQJd8VGSB).
