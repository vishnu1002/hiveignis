// Keep a console in debug builds for logs, but ship as a GUI app: no terminal
// window when launched from Explorer or a shortcut.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use hiveignis::app_state::AppState;
use hiveignis::devices::ignis;
use hiveignis::settings::{MouseSettings, SavedWindowBounds};
use hiveignis::tray::{self, TrayEvent};
use hiveignis::ui::Workspace;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SendMessageW, ICON_BIG, ICON_SMALL, WM_SETICON,
};

fn main() {
    if run_cli() {
        return;
    }

    let _instance = match tray::acquire_single_instance() {
        Some(guard) => guard,
        None => {
            eprintln!("HiveIgnis is already running (look for its tray icon).");
            return;
        }
    };

    let (tray_tx, tray_rx) = async_channel::unbounded::<TrayEvent>();

    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);
        // The product is dark-only, independent of the Windows theme.
        Theme::change(ThemeMode::Dark, None, cx);
        // Closing the settings window must leave the tray app running.
        cx.set_quit_mode(QuitMode::Explicit);
        tray::start(tray_tx.clone());

        let state = cx.new(AppState::new);
        if !state.read(cx).settings.app.start_minimized {
            open_main_window(state.clone(), cx);
        }

        cx.spawn(async move |cx| {
            while let Ok(event) = tray_rx.recv().await {
                match event {
                    TrayEvent::Show => cx.update(|cx| toggle_main_window(state.clone(), cx)),
                    TrayEvent::Quit => cx.update(|cx| cx.quit()),
                }
            }
        })
        .detach();
    });
}

/// Small headless commands for recovery and scripting.
fn run_cli() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        return false;
    };

    let result = match cmd {
        "--version" => {
            println!("HiveIgnis {}", env!("CARGO_PKG_VERSION"));
            return true;
        }
        "--help" => {
            println!("HiveIgnis - Ignis mouse and Hive 75 keyboard control");
            println!("  --recover-left    map every mouse button to left click");
            println!("  --reset-mouse     restore DPI/sensor defaults");
            println!("  --buttons-default send the OEM-calibrated button mapping");
            return true;
        }
        "--recover-left" => ignis::recover_left_click()
            .map(|_| println!("Recovery mapping sent: every mouse button now acts as left click.")),
        "--reset-mouse" => ignis::apply_settings(&MouseSettings::default())
            .map(|_| println!("Mouse DPI/sensor settings restored to defaults.")),
        "--buttons-default" => ignis::apply_buttons(&MouseSettings::default())
            .map(|_| println!("Default button mapping sent.")),
        _ => return false,
    };

    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
    true
}

/// Tray click behavior: open when closed, focus when in the background,
/// close back to the tray when the window is already focused.
fn toggle_main_window(state: Entity<AppState>, cx: &mut App) {
    if let Some(handle) = cx.windows().first().cloned() {
        let focused = cx
            .active_window()
            .map(|active| active.window_id() == handle.window_id())
            .unwrap_or(false);
        if focused {
            let state_for_bounds = state.clone();
            let _ = handle.update(cx, |_, window, cx| {
                save_window_bounds(&state_for_bounds, window, cx);
                window.remove_window();
            });
        } else {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
        }
        return;
    }
    open_main_window(state, cx);
}

fn open_main_window(state: Entity<AppState>, cx: &mut App) {
    if let Some(handle) = cx.windows().first().cloned() {
        let _ = handle.update(cx, |_, window, _| window.activate_window());
        return;
    }

    let (bounds, backdrop) = {
        let app_state = state.read(cx);
        (
            main_window_bounds(app_state, cx),
            app_state.settings.app.backdrop,
        )
    };
    let options = WindowOptions {
        window_bounds: Some(bounds),
        window_min_size: Some(size(px(400.), px(520.))),
        is_resizable: false,
        is_minimizable: false,
        window_background: backdrop.appearance(),
        ..Default::default()
    };

    open_window(options, cx, move |window, cx| {
        window.set_window_title("HiveIgnis");

        let state_for_close = state.clone();
        window.on_window_should_close(cx, move |window, cx| {
            save_window_bounds(&state_for_close, window, cx);
            true
        });

        set_window_icon();

        cx.new(|cx| Workspace::new(state.clone(), window, cx))
    })
    .detach_and_log_err(cx);
}

/// Restores the last window position, clamped to the primary display.
fn main_window_bounds(state: &AppState, cx: &App) -> WindowBounds {
    if let Some(b) = state.settings.app.window_bounds {
        if b.width >= 400.0 && b.height >= 520.0 {
            let (mut x, mut y) = (b.x, b.y);
            if let Some(display) = cx.primary_display() {
                let area = display.visible_bounds();
                let ax = area.origin.x.as_f32();
                let ay = area.origin.y.as_f32();
                let aw = area.size.width.as_f32();
                let ah = area.size.height.as_f32();
                x = x.clamp(ax, (ax + aw - b.width).max(ax));
                y = y.clamp(ay, (ay + ah - b.height).max(ay));
            }
            return WindowBounds::Windowed(Bounds {
                origin: point(px(x), px(y)),
                size: size(px(b.width), px(b.height)),
            });
        }
    }
    WindowBounds::centered(None, size(px(440.), px(640.)), cx)
}

fn save_window_bounds(state: &Entity<AppState>, window: &Window, cx: &mut App) {
    let b = window.bounds();
    let saved = SavedWindowBounds {
        x: b.origin.x.as_f32(),
        y: b.origin.y.as_f32(),
        width: b.size.width.as_f32(),
        height: b.size.height.as_f32(),
    };
    state.update(cx, |s, cx| {
        s.settings.app.window_bounds = Some(saved);
        s.save();
        cx.notify();
    });
}

/// Gives the GPUI window the same icon as the tray.
fn set_window_icon() {
    unsafe {
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), w!("HiveIgnis")) else {
            return;
        };
        let icon = tray::app_icon();
        if icon.0.is_null() {
            return;
        }
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(ICON_SMALL as usize)),
            Some(LPARAM(icon.0 as isize)),
        );
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(ICON_BIG as usize)),
            Some(LPARAM(icon.0 as isize)),
        );
    }
}
