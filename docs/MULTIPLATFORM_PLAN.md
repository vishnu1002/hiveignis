# HiveIgnis — Multi-platform Plan (Windows + Linux)

Status: draft  
Target: keep Windows working, add Linux (Ubuntu) support  
Scope: app-shell portability refactor (tray/notifications/autostart/config/build) + Linux packaging/CI.  
Non-scope: rewriting device protocols (Ignis/Hive HID protocol code is reusable).

---

## 1. Why this is needed

HiveIgnis is currently Windows-only by implementation (not just config).

Windows-coupled areas (current codebase):
- `Cargo.toml` — unconditional `windows` dependency; unconditional `embed-resource` build dependency
- `build.rs` — embeds Windows `.rc` icon (`app.rc`)
- `src/main.rs` — `windows_subsystem` attribute, Win32 window icon handling (`FindWindowW` / `WM_SETICON`)
- `src/tray.rs` — Win32 tray icon/menu/message loop, balloon notifications, registry theme lookup, named mutex single-instance
- `src/settings.rs` — config path uses `%APPDATA%\HiveIgnis`
- `src/ui/settings.rs` — "Run at login" uses Windows `Run` registry key
- `src/app_state.rs` / `src/devices/battery.rs` — call tray notification path directly

Reusable/cross-platform core (already mostly portable):
- `src/devices/ignis.rs` — Ignis HID protocol (hidapi)
- `src/devices/hive.rs` — Hive 75 HID protocol (hidapi)
- `src/app_state.rs` — shared app state/orchestration (mostly portable)
- `src/color.rs`, `src/ui/*` — UI and color logic (verify GPUI/gpui-kit Linux runtime)

---

## 2. Goals

1. `cargo check/build` succeeds on Windows and Ubuntu.
2. Feature parity MVP on Linux:
   - detect/connect Ignis and Hive 75
   - apply mouse settings (DPI/polling/sensor/buttons where supported)
   - read mouse battery
   - apply keyboard lighting / keepalive
   - tray open/toggle/quit
   - low-battery notification
   - settings persistence in OS-appropriate config dir
   - autostart toggle
3. Windows behavior remains unchanged.
4. CI builds/releases artifacts for both platforms.

## 3. Non-goals (for this port)

- macOS support (can be a later follow-up)
- Rewriting HID protocol logic
- New device features unrelated to portability
- Flatpak-first packaging (optional later; HID permissions are trickier)

---

## 4. Target architecture

Introduce a small platform layer and keep device/UI logic platform-agnostic.

Proposed structure:
```text
src/
  platform/
    mod.rs          # public API + cfg dispatch
    windows.rs      # Win32 tray/notify/autostart/single-instance/icon
    linux.rs        # Linux tray/notify/autostart/single-instance/icon (or no-op)
    config.rs       # config dir/path helpers (optional)
  devices/          # unchanged protocol logic (cross-platform)
  ui/               # unchanged except platform API calls
```

Platform API (minimum):
- `start_tray(tx)`
- `set_tray_battery(percent, charging)`
- `notify(title, body)`
- `acquire_single_instance() -> Option<Guard>`
- `run_at_login_supported() -> bool`
- `set_run_at_login(enabled: bool) -> Result<(), String>`
- `config_dir() -> PathBuf`
- `apply_window_icon()` (Windows only; no-op elsewhere)

Call-site direction:
- `main.rs` -> platform API only
- `app_state.rs` / `devices/battery.rs` -> `platform::notify(...)`
- `settings.rs` -> platform/config-dir API
- `ui/settings.rs` -> platform autostart API

---

## 5. Phases

### Phase 0 — Prep / baseline (before switching OS)
- Commit and push all local work to GitHub (`main` or a branch).
- Tag a Windows baseline (optional): `v0.1.0-windows-baseline`.
- Confirm Windows smoke test still passes on current build.

### Phase 1 — Linux compile unblock (no parity yet)
- Make Windows-only dependencies target-conditional in `Cargo.toml`.
- Make `build.rs` a no-op on non-Windows.
- Gate Win32 code in `main.rs` / tray / settings UI behind `cfg(windows)`.
- Add Linux stubs so the project compiles on Ubuntu.
- Replace `%APPDATA%` path with OS config dir.

### Phase 2 — Platform abstraction cleanup
- Move Windows logic into `src/platform/windows.rs`.
- Create `src/platform/linux.rs` and `src/platform/mod.rs`.
- Remove direct `crate::tray` / registry / Win32 assumptions from app logic.

### Phase 3 — Linux feature parity
- Implement Linux single-instance (lock file/socket in XDG runtime dir).
- Implement Linux tray/menu integration (StatusNotifier/AppIndicator path) with the same `TrayEvent` model.
- Implement Linux desktop notifications.
- Implement Linux autostart (`~/.config/autostart/hiveignis.desktop`).
- Keep CLI recovery commands working (`--recover-left`, `--reset-mouse`, `--buttons-default`).

### Phase 4 — Linux device access + packaging
- Add udev rule for supported HID devices (non-root access).
- Add `.desktop` entry and icon install layout.
- Document Ubuntu build/runtime prerequisites.
- Package release artifacts (tarball first, then deb/appimage as needed).

### Phase 5 — CI / release automation
- Add GitHub Actions matrix (`windows-latest`, `ubuntu-latest`).
- Run fmt/clippy/test/build checks.
- Publish release artifacts per platform on tags.

---

## 6. Linux implementation notes (practical)

### Config path
- Windows: `%APPDATA%\HiveIgnis\settings.json` (existing behavior)
- Linux: `$XDG_CONFIG_HOME/HiveIgnis/settings.json` (fallback `~/.config/HiveIgnis/settings.json`)

Recommended: use `directories` crate for correct platform paths.

### HID permissions (important)
On Linux, HID access commonly fails without permissions and looks like "device not found".

Add a udev rule (packaging artifact) for the known devices:
- `258A:010C` (Kreo Hive 75 v2 / SinoWealth)
- `248A:5C2E`, `248A:5D2E`, `248A:5E2E`, `248A:5C2F` (Cosmic Byte Ignis)
- confirm `249A:5C2F` (2.4 GHz variant noted in docs)

Example rule target:
- `/etc/udev/rules.d/99-hiveignis.rules`
- use `TAG+="uaccess"` (or distro-appropriate group rule)

### Tray on Linux
Current app model (background thread -> channel -> UI event) is good; keep it.

Options to evaluate on Ubuntu:
- `ksni` (StatusNotifierItem / D-Bus) — common for Linux tray
- `tray-icon` (cross-platform) — only if compatible with GPUI event loop/threading

GNOME caveat: tray support may require an extension (AppIndicator/StatusNotifier). This must be documented; app should still run without tray if possible.

### Autostart on Linux
- Write/remove `~/.config/autostart/hiveignis.desktop`
- Exec should point to installed binary path (or a stable wrapper path)
- Keep implementation simple and explicit

### Build/runtime deps (Ubuntu)
Expected packages (verify on target Ubuntu version):
- Rust stable toolchain (`rustup`)
- `build-essential`, `pkg-config`, `cmake`
- `libudev-dev` (hidapi)
- GPUI Linux deps (commonly includes xkbcommon/wayland/x11/fontconfig dev packages; verify against `gpui-kit`/GPUI requirements)

---

## 7. Risks / unknowns

- **GPUI / gpui-kit Linux support**: version/runtime deps must be validated on Ubuntu (Wayland/X11).
- **Tray behavior on GNOME**: may depend on extensions/session type.
- **Wayland differences**: window icon/position semantics differ from Win32.
- **hidapi backend differences**: feature report behavior should match, but must be tested on real hardware.
- **Single-instance implementation**: must avoid stale lock issues.
- **DPI/scale + font rendering**: verify on Linux desktop environments.

---

## 8. Verification checklist (MVP)

### Windows (no regression)
- [ ] App launches (no console in release build)
- [ ] Tray icon appears; open/toggle/quit works
- [ ] Ignis detected (USB/2.4 GHz)
- [ ] DPI/polling/sensor settings apply
- [ ] Battery percent shown; low-battery notification works
- [ ] Hive 75 detected; lighting applies; keepalive works
- [ ] Settings persist across relaunch
- [ ] Run-at-login toggle works

### Linux (Ubuntu)
- [ ] `cargo build --release` succeeds
- [ ] App launches on Wayland/X11 session (document tested session)
- [ ] HID devices accessible with udev rule installed (no root)
- [ ] Ignis detected and settings apply
- [ ] Battery percent shown; low-battery notification works
- [ ] Hive 75 detected and lighting applies
- [ ] Settings persist in XDG config dir
- [ ] Autostart toggle creates/removes `.desktop` entry
- [ ] Tray works, or fallback behavior is documented when tray extension is unavailable

---

## 9. Task tracker

Use this section as the execution tracker. Update status as work lands.

### Phase 0 — Prep
- [ ] P0.1 Commit current local changes
- [ ] P0.2 Push `main` to `git@github.com:vishnu1002/hiveignis.git`
- [ ] P0.3 (Optional) Tag Windows baseline
- [ ] P0.4 Record Windows smoke-test baseline results

### Phase 1 — Linux compile unblock
- [ ] P1.1 Make `windows` dependency target-specific (`cfg(windows)`) in `Cargo.toml`
- [ ] P1.2 Make `embed-resource` build dependency target-specific
- [ ] P1.3 Gate `build.rs` resource embedding to Windows only
- [ ] P1.4 Gate Win32 window icon / `windows_subsystem` in `src/main.rs`
- [ ] P1.5 Add temporary Linux tray stub (compile-only)
- [ ] P1.6 Gate Windows autostart UI/logic (temporary)
- [ ] P1.7 Replace `%APPDATA%` config path with cross-platform config dir
- [ ] P1.8 `cargo check` passes on Ubuntu

### Phase 2 — Platform abstraction
- [ ] P2.1 Create `src/platform/mod.rs` API
- [ ] P2.2 Move Windows tray/notify/instance/autostart/icon code to `src/platform/windows.rs`
- [ ] P2.3 Add `src/platform/linux.rs` implementation/stubs behind same API
- [ ] P2.4 Refactor `main.rs` to use platform API
- [ ] P2.5 Refactor `app_state.rs` / `battery.rs` to use platform notify API
- [ ] P2.6 Refactor `settings.rs` / `ui/settings.rs` to use platform config/autostart API
- [ ] P2.7 Windows regression smoke test passes

### Phase 3 — Linux feature parity
- [ ] P3.1 Linux single-instance (lockfile/socket)
- [ ] P3.2 Linux tray open/toggle/quit
- [ ] P3.3 Linux tray battery status/tooltip equivalent
- [ ] P3.4 Linux low-battery desktop notification
- [ ] P3.5 Linux autostart (`~/.config/autostart` desktop entry)
- [ ] P3.6 CLI recovery commands verified on Linux
- [ ] P3.7 HID mouse/keyboard functionality verified on Linux hardware

### Phase 4 — Linux packaging & docs
- [ ] P4.1 Add `packaging/linux/99-hiveignis.rules` (udev)
- [ ] P4.2 Add Linux `.desktop` file
- [ ] P4.3 Add icon install/package assets for Linux
- [ ] P4.4 Update `README.md` with Windows + Linux setup instructions
- [ ] P4.5 Add Linux troubleshooting notes (udev, tray extension, Wayland/X11)
- [ ] P4.6 Create basic release packaging script/layout (tarball)

### Phase 5 — CI / release
- [ ] P5.1 Add CI workflow for Windows + Ubuntu (`fmt`, `clippy`, `test`, `build`)
- [ ] P5.2 Add release workflow for tagged builds
- [ ] P5.3 Produce Windows release artifact
- [ ] P5.4 Produce Linux release artifact
- [ ] P5.5 Validate release artifacts on clean machines/VMs

---

## 10. Suggested first Linux session (after OS switch)

1. Clone repo and install Rust + system deps.
2. Complete Phase 1 until `cargo check` passes on Ubuntu.
3. Install udev rule (Phase 4.1) early so device testing works.
4. Verify HID detection and CLI recovery commands.
5. Implement Linux tray/notification/autostart (Phase 3).
6. Finish docs + CI.

## 11. Definition of done (MVP)

- Windows and Ubuntu both build from the same branch.
- Ignis + Hive core controls work on Ubuntu with documented setup.
- Tray/notification/autostart work on Linux (or tray limitation is explicitly documented with a usable fallback).
- Config persists in the correct OS location.
- CI produces builds for both platforms.
