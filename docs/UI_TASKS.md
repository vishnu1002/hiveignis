# HiveIgnis UI Task Tracker

Last updated: 2026-12-18
Owner: GHOST
Reference: G-Helper compact panel, supplied screenshot (~430 x 600, dark, single column)

This document is the source of truth for the UI overhaul. Update the status
column in the same commit that changes a task. No UI code should be written
against a task that is still `Todo` without first recording the design decision
here.

## Status legend

| Mark | Meaning |
| --- | --- |
| `[ ]` | Todo |
| `[~]` | In progress |
| `[x]` | Done |
| `[!]` | Blocked / needs hardware or research |
| `[-]` | Dropped / not applicable |

## Target shape

Based on the G-Helper screenshot:

- Window: about **440 x 640** default, minimum **400 x 520**, resizable.
- One column, narrow, tall, scrollable content.
- Dark theme only.
- Title bar: app name + connected device, close button.
- Section headers: small icon + 11-12 px label.
- Content rows: full width, 8-12 px gaps.
- Button grids: 4 equal buttons per row for modes.
- Sliders: full width, current value on the right, min/max labels.
- Footer: version, Quit, and small utility buttons.
- Typography: 12-13 px body, 11 px captions, one accent colour.
- Spacing: 12 px page padding, 8 px section gaps.
- No permanent sidebar.

## Progress log

- 2026-12-18: compact 440 x 640 shell, dark-only theme, two tabs, gear dialog,
  header battery icon, logarithmic DPI slider with debounced auto-apply and a
  reset icon, auto-applying performance rows, button remap hidden from the page.
- 2026-12-18: tray left click now toggles the window; hover tooltip shows the
  Ignis battery percentage (with charging state).
- 2026-12-18: window chrome trimmed to a close button only; app icon embedded
  in the exe and applied to the window/taskbar; window position is restored
  after closing to the tray; keyboard lighting-channel buttons wrap in the
  compact window.
- 2026-12-18: added the Solid / Mica / Mica Alt window backdrop setting; the
  shell becomes translucent when a Mica material is selected and the change
  applies live. Embedded the white icon as the executable icon so the taskbar
  shows the white mark.
- Remaining: Kreo Kontrol BytechDriver + official LED map, and hardware
  verification of the DPI drag path.

## Decisions

| ID | Decision |
| --- | --- |
| D-001 | App name is **HiveIgnis**. |
| D-002 | Window target is **440 x 640**, G-Helper-like. |
| D-003 | Dark mode only, no system light mode. |
| D-004 | Primary navigation is Mouse / Keyboard tabs; Settings and Diagnostics live behind a gear menu. |
| D-005 | Button remapping is deferred; keep the recovery CLI. |
| D-006 | The Ignis has no RGB, and its OEM software exposes no light settings. |
| D-007 | The Hive 75 v2 protocol should come from Kreo Kontrol's public JS (`BytechDriver` + `hive75v2` LED map) instead of the assumed OpenRGB map. |
| D-008 | The app is always a tray app. Left-clicking the tray icon toggles the window: open when closed, focus when in the background, close to tray when already focused. Right-click keeps the menu. |
| D-009 | Hovering the tray icon shows the Ignis battery in the tooltip, e.g. `HiveIgnis - Ignis battery 79%` (with `(charging)` when the status byte says charging, and `--` when unread). |

## Task board

### Shell and layout

| ID | Task | Status | Priority | Acceptance criteria |
| --- | --- | --- | --- | --- |
| UI-001 | Compact window bounds | `[x]` | P0 | Default 440 x 640, minimum 400 x 520, centered, resizable, verified at 100% and 125% scaling. |
| UI-002 | Dark theme only | `[x]` | P0 | Force dark appearance at startup; no light-mode colours anywhere; all pages checked. |
| UI-003 | Two-tab shell | `[x]` | P0 | Mouse and Keyboard as the only primary tabs; no permanent sidebar. |
| UI-004 | Gear menu | `[x]` | P0 | Gear opens Settings, Diagnostics, About and Quit; closing the menu returns focus to the previous tab. |
| UI-005 | Compact header | `[~]` | P1 | App name, mouse/keyboard status, battery chip and gear fit on two lines at 440 px. |
| UI-006 | Footer status bar | `[x]` | P1 | Last action/error on the left, version on the right; fixed to the bottom. |
| UI-007 | Typography and spacing scale | `[~]` | P1 | 12-13 px body, 11 px captions, 12 px page padding, 8 px section gap, documented in code. |
| UI-008 | Scroll behaviour | `[x]` | P1 | Long pages scroll inside the content area with a visible scrollbar; header/footer stay fixed. |

### Mouse tab

| ID | Task | Status | Priority | Acceptance criteria |
| --- | --- | --- | --- | --- |
| MS-001 | Single DPI slider | `[x]` | P0 | One drag slider for the active DPI, step markers at 400/800/1600/3200/6400/12000/24000, live value shown. |
| MS-002 | Auto-apply DPI | `[x]` | P0 | Dragging writes the DPI frame after a ~120 ms debounce; no Apply button. |
| MS-003 | DPI reset icon | `[x]` | P0 | Icon button restores factory stages 400/800/1600/3200/6400/12000 with active stage 1600. |
| MS-004 | Remove stage colours | `[x]` | P0 | No colour dots, no palette, no per-stage colour editing on the mouse page. |
| MS-005 | Remove Apply buttons | `[x]` | P0 | Polling, LOD, sleep, debounce and wake switches write immediately and show a short status. |
| MS-006 | Clean sensor/performance section | `[x]` | P1 | Rows match the G-Helper density: label left, control right, one divider between groups. |
| MS-007 | Remove mouse lighting UI | `[-]` | P0 | Not applicable: the Ignis has no LED and the OEM app has no light settings for it. |
| MS-008 | Hide button remap | `[x]` | P1 | Mouse page has no remap section; `--recover-left` and `--reset-mouse` remain documented. |
| MS-009 | Battery chip | `[x]` | P0 | Header and tray menu show the Ignis percentage; charging hint respected. |
| MS-010 | Low battery notification | `[x]` | P0 | One Windows notification below 20%, re-armed above 25%, works with the window closed. |

### Keyboard tab

| ID | Task | Status | Priority | Acceptance criteria |
| --- | --- | --- | --- | --- |
| KB-001 | Extract Kreo Kontrol driver | `[!]` | P0 | `BytechDriver` report sequences and effect definitions pulled from the public JS. |
| KB-002 | Official Hive 75 v2 LED map | `[!]` | P0 | Replace `src/ui/layout.rs` with the `hive75v2` key map from Kreo's JS. |
| KB-003 | Effect selector | `[ ]` | P1 | Dropdown/list of Kreo effect names; selecting one writes the hardware effect. |
| KB-004 | Brightness and speed | `[ ]` | P1 | Sliders auto-apply and persist. |
| KB-005 | Colour control | `[ ]` | P1 | Palette plus RGB tuning for effects that use a colour. |
| KB-006 | Per-key view | `[ ]` | P2 | Visual keyboard with the official layout; clicking a key selects it. |
| KB-007 | Move debug tools | `[ ]` | P2 | Frame read/probe controls move to Diagnostics. |

### Tray and window behaviour

| ID | Task | Status | Priority | Acceptance criteria |
| --- | --- | --- | --- | --- |
| TR-001 | Tray click toggles the window | `[x]` | P0 | Left click: no window opens it; a background window is focused; a focused window closes to the tray. Right click still opens the menu. |
| TR-002 | Dynamic tray tooltip | `[x]` | P0 | Tooltip shows `HiveIgnis - Ignis battery 79%`, adds `(charging)` when charging, and shows `--` when unread. |
| TR-003 | Tooltip refresh path | `[x]` | P1 | Battery updates from the monitor thread reach the tray thread and call `NIM_MODIFY` with `NIF_TIP`; no busy polling. |
| TR-004 | Tooltip length safety | `[x]` | P2 | Text is truncated to the 128 UTF-16 `szTip` buffer without panicking. |
| TR-005 | Tray remains after window close | `[x]` | P0 | Closing the window keeps the process and tray icon alive; the next click reopens it. |

### Shared / quality

| ID | Task | Status | Priority | Acceptance criteria |
| --- | --- | --- | --- | --- |
| Q-001 | GPUI Kit component adoption | `[~]` | P1 | Button and GroupBox are used today; add Slider, Switch, Tabs, Tooltip, Dialog, StatusBar and Icon where they replace custom widgets. |
| Q-002 | Offline states | `[ ]` | P1 | Each device card shows a clear "not connected" state with a rescan action. |
| Q-003 | Error states | `[ ]` | P1 | HID failures appear as short human-readable messages, not raw errors. |
| Q-004 | Keyboard focus and labels | `[ ]` | P2 | Tab order is sensible; icon-only buttons have accessibility labels and tooltips. |
| Q-005 | Settings persistence | `[x]` | P1 | All controls persist to `%APPDATA%\HiveIgnis\settings.json`. |
| Q-006 | Tray lifecycle | `[x]` | P0 | Close keeps the process; left click toggles the window; hover shows battery; Quit exits; icon follows the taskbar theme. |
| Q-007 | Single instance | `[x]` | P0 | A second launch exits without creating a second tray icon. |
| Q-008 | Start minimized option | `[x]` | P2 | Setting starts the app with no window. |
| Q-009 | Bacon/cargo-watch dev loop | `[~]` | P2 | `bacon.toml` added with check/run/test jobs; install and verify locally. |
| Q-010 | Screenshot review | `[~]` | P1 | Every page checked at 440 x 640 against the reference before release. |

## Component shortlist (GPUI Kit)

| Need | Component |
| --- | --- |
| Primary tabs | `Tabs` / `TabBar` |
| Compact sections | `GroupBox` with `outline`/`fill` |
| DPI, brightness, speed | `Slider` + `SliderState` |
| Toggles | `Switch` |
| Effect / polling choices | `Select` or segmented `Button` groups |
| Icons | `Icon` + `IconName` |
| Help text | `Tooltip` |
| Gear menu actions | `Dialog` / `Menu` |
| Status | `StatusBar` |
| Feedback | `Notification` |

## Verification checklist

- [x] Window is 440 x 640 by default and never smaller than 400 x 520.
- [x] Dark mode only.
- [ ] Mouse DPI drag applies without a button.
- [ ] DPI reset restores the stock ladder.
- [ ] Sensor rows apply on change.
- [x] Battery chip and low-battery notification still work.
- [ ] Keyboard uses the official LED map.
- [x] Tray close/reopen/quit still works.
- [x] Left-click toggles the window; a background window is focused before closing.
- [x] Hovering the tray icon shows the battery percentage and updates after a poll.
- [ ] `cargo fmt`, `cargo clippy --all-targets`, `cargo test`.
- [ ] Screenshots of Mouse, Keyboard, Settings and Diagnostics at target size.
