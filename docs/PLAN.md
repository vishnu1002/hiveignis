# HiveIgnis - Product and Engineering Plan

Status: draft, approved direction
Owner: GHOST
Hardware: Cosmic Byte Ignis mouse (248A/249A, 2.4 GHz dongle) and Kreo Hive 75 v2 keyboard (258A:010C, SinoWealth)
UI stack: GPUI + GPUI Kit
Platform: Windows 10/11

---

## Progress

- 2026-12-18: repository initialized; app renamed **HiveIgnis**; Ignis battery
  query decoded; low-battery policy and tray notification implemented and
  verified end-to-end.
- 2026-12-18: UI task tracker added at [UI_TASKS.md](UI_TASKS.md); target window
  size revised to 440 x 640 after reviewing G-Helper.

---

## 1. Summary

A small, dark, tray-first Windows utility that controls one mouse and one keyboard:
DPI, polling rate, sensor settings and battery for the Ignis; per-key RGB and
effects for the Hive 75 v2. The app should feel like a compact system utility
(G-Helper is the reference for density), not a full-screen dashboard.

## 2. Current state

Working today:

- GPUI window with four pages (Mouse, Keyboard, Diagnostics, Settings).
- Tray icon, close-to-tray, reopen from tray, single-instance guard.
- Ignis HID protocol: DPI stages, stage colours, polling rate, LOD, sleep,
  debounce, wake switches, button remap (experimental).
- Hive lighting: 520-byte feature report 6, per-key colours, host-side effects,
  keepalive thread.
- Settings persisted to `%APPDATA%\HiveIgnis\settings.json`.
- Unit tests for frame builders and DPI conversion.

Known issues / gaps:

- A console window opens with the GUI because the binary uses the console subsystem.
- The window opens at ~1100 x 760; too large for a tray utility.
- Light theme follows the system; the product should be dark only.
- No mouse battery indicator.
- DPI editing is six coloured stages with an Apply button; too heavy.
- Sensor and performance rows need an Apply button.
- Button remap is risky and not calibrated; it once broke left click.
- The Hive LED map is assumed from OpenRGB's Kreo Swarm75 definition.
- Diagnostics and Settings take permanent navigation space.
- No development auto-rebuild loop.

## 3. Goals

1. Compact, dark, keyboard-navigable window with a clear device status header.
2. Mouse controls that apply immediately and show live device state.
3. Mouse battery percentage, with a Windows notification below 20%.
4. Keyboard lighting driven by the real Hive 75 v2 protocol and LED map.
5. Tray-first behavior: closing the window keeps everything running.
6. A repository that is clean, documented and versioned.

Non-goals for this iteration:

- Macros and full button remapping.
- Bluetooth configuration (the dongle/USB is the config path).
- Multi-device / multi-user support.
- Auto-update.

## 4. Product shape

Detailed task tracking lives in [UI_TASKS.md](UI_TASKS.md).

- Single window, roughly 440 x 640 (minimum about 400 x 520), centered.
- Dark theme only, no system light mode.
- Header: app name, mouse and keyboard connection chips, mouse battery chip.
- Two primary tabs: Mouse and Keyboard.
- Gear menu: Settings, Diagnostics, About, Quit.
- Tray icon: left click toggles the window, hover shows the Ignis battery,
  right click opens the menu (Open, battery status, Quit).
- Status line for the last action or error.
- All destructive or experimental actions are clearly marked and reversible.

## 5. Architecture

```
main.rs                     entry, CLI recovery flags, tray event loop
app_state.rs                shared state that survives window close
tray.rs                     Win32 tray icon, menu, notifications
settings.rs                 serde model + %APPDATA% persistence
color.rs                    colour helpers
devices/
  ignis.rs                  Ignis HID frames, DPI, settings, battery
  hive.rs                   SinoWealth lighting worker and effects
  battery.rs                battery monitor + notification policy
ui/
  mod.rs                    shell, navigation, theme
  mouse.rs                  mouse page
  keyboard.rs               keyboard page
  settings.rs               settings + diagnostics
  layout.rs                 75% key map and LED indices
```

Data flow:

- `AppState` is an app-level Entity. It owns settings, device handles and the
  battery monitor. A window can close and reopen without losing state.
- Device writes happen on the UI thread only for short HID frames; the
  keyboard keepalive and battery polling run on background threads.
- UI mutations go through `Workspace::update_state`, which notifies observers.

Threads:

- GPUI foreground thread: rendering and input.
- Tray thread: Win32 message loop and Shell_NotifyIcon.
- Hive lighting thread: keepalive and animation frames.
- Battery thread: periodic read, threshold state machine, notification dispatch.

## 6. Phases

### Phase 1 - Shell and compact UI

- Add `#![windows_subsystem = "windows"]`.
- In CLI mode, call `AttachConsole(ATTACH_PARENT_PROCESS)` before printing so
  `--recover-left` and `--reset-mouse` still show output in a terminal.
- Set window bounds to 440 x 640, minimum 400 x 520, centered.
- Force dark appearance through GPUI Kit's theme API.
- Replace the permanent sidebar with a top tab bar (Mouse / Keyboard) and a gear
  button. Use the GPUI Kit Tabs/Sidebar primitives where they fit.
- Header with connection chips and a battery chip.
- Gear opens Settings/Diagnostics/About as a dialog or sheet.
- Add empty, offline and error states for both devices.

Acceptance: no console; window fits a small utility footprint; dark only;
close keeps the tray alive; reopen restores the same state.

### Phase 2 - Mouse page

- Remove the six coloured DPI stages.
- One DPI slider for the active stage, with labelled steps at
  400 / 800 / 1600 / 3200 / 6400 / 12000 / 24000. Show the live value.
- Auto-apply DPI on change, debounced about 120 ms.
- Reset icon restores the factory DPI and active stage.
- Sensor/performance: polling rate, LOD, sleep, debounce, wake switches.
  Every change auto-applies; no Apply button.
- Remove all mouse lighting controls. The Ignis has no LED and the OEM app
  exposes no light settings for it.
- Hide button remapping behind an "Advanced (experimental)" disclosure or
  remove it from the page for this iteration. Keep `--recover-left`.
- Battery chip in the header and tray tooltip.

Acceptance: dragging the DPI slider changes the mouse immediately; reset returns
to stock; no Apply buttons; no colour clutter.

### Phase 3 - Keyboard page

- Extract the public Kreo Kontrol JavaScript:
  - `BytechDriver` implementation.
  - `hive75v2` LED map (`keys` array, logical id to slot index).
  - Effect/mode definitions and report sequences.
- Replace the assumed layout in `ui/layout.rs` with the official map.
- Prefer the keyboard's hardware effects; keep host-driven effects as fallback.
- Compact UI: effect selector, brightness, speed, colour, paint tools.
- Move frame read/probe tools to Diagnostics.

Acceptance: per-key painting targets the correct physical keys; effects match
Kreo's names; brightness and speed work.

### Phase 4 - Polish and components

Adopt GPUI Kit components consistently: Sidebar/Tabs, Slider, Switch, Select,
Button, Icon, Tooltip, StatusBar, Dialog/Sheet, Notification.

- Consistent dark palette and spacing.
- Disabled controls when a device is offline.
- Keyboard focus order and visible focus rings.
- Tooltips on icon-only buttons.
- Short, friendly error messages instead of raw HID errors.

### Phase 5 - Dev workflow and shipping

- `bacon` (or `cargo-watch`) for auto rebuild/restart on save.
- `cargo fmt`, `cargo clippy`, `cargo test`.
- Screenshot-based UI review during development.
- Tray lifecycle test: close, reopen, quit.
- Hardware smoke tests for mouse and keyboard.
- Release build and desktop shortcut update.

## 7. Battery monitor and low-battery notification

Requirements:

- Read the Ignis battery percentage periodically (every 60 s while connected).
- Show the value in the header and tray tooltip.
- Notify once when the level drops below 20%.
- Do not notify again until the battery recovers above 25% (hysteresis),
  or the user dismisses/re-arms it.
- Notification must work with the window closed.

Implementation:

1. Battery command (decoded):
   - Request: `[10 00 01 0B ...]` on the vendor collection.
   - Reply: `[10 00 01 0B "E031" 85 01 11 01 00 4F ...]`.
   - Offset 10 is the sensor id (`0x11`), offset 13 is the battery percentage,
     offset 14 is a charging/USB hint (`0x01` while charging).
2. `devices/battery.rs` with a `BatteryMonitor` thread:
   - Owns its own HID handle.
   - Sends `BatteryEvent` through an async channel to `AppState`.
   - State machine: Unknown -> Normal -> LowNotified -> Charging/Recovered.
3. Notification:
   - First choice: tray balloon through `Shell_NotifyIconW` with `NIF_INFO`
     (works without an installed app identity).
   - If we want modern toast notifications later, add a Start-menu shortcut with
     an AppUserModelID and use Windows toast APIs.
4. Tray menu shows "Battery: 18%" and a "Re-arm low battery alert" item.
5. Tray tooltip shows the battery while hovering, e.g.
   "HiveIgnis - Ignis battery 79%" (with "(charging)" when charging).
6. Left-clicking the tray icon toggles the window: open when closed, focus
   when in the background, close to tray when already focused.

Acceptance: unplugging/charging updates the chip; crossing 20% shows exactly one
notification; recovering above 25% re-arms it.

## 8. Naming

Decided: **HiveIgnis** (crate, binary, window title and config folder).
It is device-specific, short and already used throughout the UI.

## 9. Risks and unknowns

- Battery command may not be exposed on the Ignis vendor channel; fallback is to
  hide the indicator rather than show a fake value.
- The Hive LED map may differ by PCB revision; keep a calibration path.
- Button remap slot semantics are not fully verified; keep it experimental.
- The GNU toolchain setup is machine-local (`.tools/`); document the MSVC path.

## 10. Verification matrix

| Area | Check |
| --- | --- |
| Launch | No console window; tray icon appears |
| Window | 440 x 640, dark, centered, resizable to minimum |
| Tray | Close keeps process; click toggles window; hover shows battery; Quit exits |
| Mouse DPI | Drag applies; reset restores stock |
| Mouse settings | Each row applies without a button |
| Battery | Chip updates; one notification under 20%; re-arm above 25% |
| Keyboard | Correct key mapping; effects; brightness; speed |
| Persistence | Relaunch restores settings |
| Build | fmt, clippy, tests, release |
