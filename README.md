# HiveIgnis

A Windows tray utility for the **Cosmic Byte Ignis** mouse and the **Kreo Hive 75 v2** keyboard, built with [GPUI](https://gpui.rs) and [GPUI Kit](https://gpui-kit.com).

The app starts in the notification area. Closing its window leaves it running in the tray; click the tray icon (or use its menu) to bring the window back.

## Features

- **Ignis mouse**
  - Battery percentage in the header and tray menu, with a Windows notification below 20%
  - Six DPI stages with individual stage colours and an active-stage selector
  - Polling rate (125 / 250 / 500 / 1000 Hz), lift-off distance, sleep timer, debounce
  - Move-to-wake and turn-light-off-on-move switches
  - Six-slot button remap (mouse buttons, DPI functions, disabled, ...)
  - One-click apply and factory reset
- **Hive 75 v2 keyboard**
  - Per-key RGB painting on a visual 75% key map
  - Colour palette plus RGB fine tuning
  - Host-driven effects: static, rainbow, breathing, wave, off
  - Brightness and speed
  - Background keepalive so the firmware stays in direct mode
  - Read the lighting frame, light a single LED, or turn everything off
- **Diagnostics** page with HID inventory and raw device probes
- Settings persist to `%APPDATA%\HiveIgnis\settings.json`
- Optional launch at Windows login (user `Run` key, no admin rights) and start-minimized-to-tray mode

## Supported hardware

| Device | USB IDs | Config channel |
| --- | --- | --- |
| Cosmic Byte Ignis | `248A:5C2E` / `5D2E` / `5E2E` (USB), `248A:5C2F` or `249A:5C2F` (2.4 GHz) | HID usage page `0xFF01`, usage `0x10` |
| Kreo Hive 75 v2 | `258A:010C` (SinoWealth) | HID usage page `0xFF00`, feature report 6 (520 B) |

The 2.4 GHz dongle exposes the same configuration channel as the USB cable. Bluetooth is play-only.

The detailed product and engineering plan is in [`docs/PLAN.md`](docs/PLAN.md).

## Building

GPUI's supported Windows toolchain is **MSVC**:

1. Install Visual Studio Build Tools with the *Desktop development with C++* workload (MSVC + Windows SDK).
2. Install Rust (stable) and CMake.
3. Build:

```powershell
cargo build --release
```

The executable is `target\release\hiveignis.exe`.

> This workspace was also built successfully with the GNU toolchain and a portable MinGW because the machine had no MSVC or Windows SDK installed. That setup is kept outside the project (`.tools/`). If you use MSVC, delete `.cargo/config.toml` so Cargo picks the default MSVC target.

Run it in development with:

```powershell
cargo run
```

## Development loop

Rust has no React-style hot reload for compiled UI code. Use
[bacon](https://dystroy.org/bacon/) to rebuild on save:

```powershell
cargo install bacon
bacon          # cargo check
bacon run      # rebuild and restart the app
bacon test     # unit tests
```

## Configuration and data

- Settings: `%APPDATA%\HiveIgnis\settings.json`
- The app stores no telemetry and talks only to local HID devices.

## Device protocols

### Ignis mouse

32-byte frames are written as a 33-byte HID output report (report ID 0 + frame):

```text
[group, 0x00, 0x01, register, payload..., checksum]
checksum = sum(bytes 4..31) & 0xFF
```

Groups/registers used: polling `02/01`, DPI `03/25`, stage colours `04/12`, LOD `06/05`, settings `07/04`, macro `08`, buttons `09/0F`. The DPI ladder is piecewise: 50-10000 in steps of 50, 10000-12000 in steps of 100, and 13000-24000 in steps of 1000.

### Hive 75 v2 keyboard

Per-key direct mode is a 520-byte feature report (ID 6):

```text
[6, 8, 0, 0, 1, 0, 0x7A, 1, R0, G0, B0, R1, G1, B1, ...]
```

The firmware leaves direct mode about a second after the last packet, so the app streams the frame every 800 ms for static colours and every 100 ms for animations. LED indices are 1-based in the frame payload (index 0 starts at byte 8).

## Project layout

```text
src/
  main.rs          tray app entry point
  app_state.rs     shared state that survives window close
  tray.rs          Win32 tray icon + menu on its own thread
  settings.rs      persisted settings model
  color.rs         colour helpers
  devices/
    ignis.rs       mouse protocol
    hive.rs        keyboard lighting worker + effects
  ui/
    mod.rs         window shell, navigation
    mouse.rs       mouse page
    keyboard.rs    keyboard page
    settings.rs    settings + diagnostics pages
    layout.rs      75% key map and LED indices
assets/icons/      tray icon variants (.ico) and their SVG sources
examples/          hardware probes and smoke tests
```

## Recovery commands

The mouse button remap is experimental. If a mapping makes a mouse button
unusable, run one of these from the project folder:

```powershell
cargo run -- --recover-left   # every button becomes left click
cargo run -- --reset-mouse   # restore DPI/sensor defaults
```

The OEM Cosmic Byte software also has **Restore Factory Setting** in its
settings page and **Reset All Keys** on the Mouse Key page.

## Hardware notes

- The Hive 75 v2 LED map uses the Kreo Swarm75 definition from OpenRGB (same SinoWealth 010C platform). If a key lights the wrong LED on your unit, use **Light selected LED** on the Keyboard page to identify the mismatch, then adjust `src/ui/layout.rs`.
- The Ignis read-page replies are acknowledgements (`01 02 FF 00 00 <page> ...`), not documented configuration data, so reads are exposed only in Diagnostics.
- Closing the window does not stop the keyboard keepalive; quitting from the tray menu does.

## Credits

- [GPUI](https://github.com/zed-industries/gpui) and [GPUI Kit](https://github.com/longbridge/gpui-kit)
- Cosmic Byte Orbit web configurator (Ignis command set)
- [OpenRGB](https://openrgb.org) SinoWealth Keyboard 010C driver (Hive lighting protocol and LED map)

The project is licensed GPL-2.0-or-later because the SinoWealth device definition was ported from OpenRGB.
