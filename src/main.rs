// Keep a console in debug builds for logs, but ship as a GUI app: no terminal
// window when launched from Explorer or a shortcut.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use hiveignis::app_state::AppState;
use hiveignis::devices::ignis;
use hiveignis::settings::MouseSettings;
use hiveignis::tray::{self, TrayEvent};
use hiveignis::ui::Workspace;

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
            let _ = handle.update(cx, |_, window, _| window.remove_window());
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

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(440.), px(640.)), cx)),
        window_min_size: Some(size(px(400.), px(520.))),
        ..Default::default()
    };

    open_window(options, cx, move |window, cx| {
        window.set_window_title("HiveIgnis");
        cx.new(|cx| Workspace::new(state.clone(), window, cx))
    })
    .detach_and_log_err(cx);
}
