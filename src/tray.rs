//! Windows system-tray icon with a small popup menu.
//!
//! A hidden window and its Win32 message loop live on a dedicated thread. The
//! menu sends [`TrayEvent`]s to the GPUI side over an async channel.

use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
use std::thread;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, GetWindowLongPtrW, LoadIconW, LoadImageW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    SetWindowLongPtrW, TrackPopupMenu, TranslateMessage, GWLP_USERDATA, HICON, IDI_APPLICATION,
    IMAGE_ICON, LR_LOADFROMFILE, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY,
    WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
};

static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static BATTERY_PERCENT: AtomicI32 = AtomicI32::new(-1);
static BATTERY_CHARGING: AtomicBool = AtomicBool::new(false);

struct NotificationPayload {
    title: [u16; 64],
    body: [u16; 256],
}

fn copy_wide(text: &str, dst: &mut [u16]) {
    let limit = dst.len().saturating_sub(1);
    for (slot, ch) in dst.iter_mut().take(limit).zip(text.encode_utf16()) {
        *slot = ch;
    }
}

/// Last known mouse battery, shown in the tray menu and hover tooltip.
pub fn set_battery(percent: u8, charging: bool) {
    BATTERY_PERCENT.store(percent as i32, Ordering::Relaxed);
    BATTERY_CHARGING.store(charging, Ordering::Relaxed);
    let hwnd = TRAY_HWND.load(Ordering::Relaxed);
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd as *mut std::ffi::c_void)),
                WM_APP + 3,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

fn battery_tooltip() -> String {
    let percent = BATTERY_PERCENT.load(Ordering::Relaxed);
    if percent < 0 {
        return "HiveIgnis".into();
    }
    if BATTERY_CHARGING.load(Ordering::Relaxed) {
        format!("HiveIgnis - Ignis battery {percent}% (charging)")
    } else {
        format!("HiveIgnis - Ignis battery {percent}%")
    }
}

/// The taskbar-appropriate application icon.
pub fn app_icon() -> HICON {
    unsafe { load_tray_icon() }
}

/// Shows a native tray notification. Safe to call from any thread.
pub fn notify(title: &str, body: &str) {
    let hwnd = TRAY_HWND.load(Ordering::Relaxed);
    if hwnd == 0 {
        return;
    }

    let mut payload = Box::new(NotificationPayload {
        title: [0; 64],
        body: [0; 256],
    });
    copy_wide(title, &mut payload.title);
    copy_wide(body, &mut payload.body);

    let ptr = Box::into_raw(payload);
    let result = unsafe {
        PostMessageW(
            Some(HWND(hwnd as *mut std::ffi::c_void)),
            WM_APP + 2,
            WPARAM(0),
            LPARAM(ptr as isize),
        )
    };
    if result.is_err() {
        unsafe { drop(Box::from_raw(ptr)) };
    }
}

#[derive(Clone, Copy, Debug)]
pub enum TrayEvent {
    Show,
    Quit,
}

const MENU_OPEN: usize = 1;
const MENU_QUIT: usize = 2;

struct TrayState {
    nid: NOTIFYICONDATAW,
    taskbar_created: u32,
    tx: async_channel::Sender<TrayEvent>,
}

/// Keeps the single-instance mutex alive for the process lifetime.
pub struct InstanceGuard(#[allow(dead_code)] HANDLE);

pub fn acquire_single_instance() -> Option<InstanceGuard> {
    unsafe {
        match CreateMutexW(None, true, w!("Local\\HiveIgnis")) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    None
                } else {
                    Some(InstanceGuard(handle))
                }
            }
            Err(_) => None,
        }
    }
}

pub fn start(tx: async_channel::Sender<TrayEvent>) {
    let _ = thread::Builder::new()
        .name("tray-icon".into())
        .spawn(move || unsafe {
            if let Err(e) = run(tx) {
                eprintln!("tray: {e}");
            }
        });
}

unsafe fn run(tx: async_channel::Sender<TrayEvent>) -> windows::core::Result<()> {
    let instance = GetModuleHandleW(None)?;
    let hinstance = windows::Win32::Foundation::HINSTANCE(instance.0);
    let class_name = w!("HiveIgnisTrayWindow");

    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: hinstance,
        lpszClassName: class_name,
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 {
        return Err(windows::core::Error::from_thread());
    }

    let hwnd = CreateWindowExW(
        Default::default(),
        class_name,
        w!("HiveIgnis"),
        Default::default(),
        0,
        0,
        0,
        0,
        None,
        None,
        Some(hinstance),
        None,
    )?;

    TRAY_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
    let hicon = load_tray_icon();
    let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP + 1,
        hIcon: hicon,
        ..Default::default()
    };
    let tip_text = battery_tooltip();
    let tip: Vec<u16> = tip_text.encode_utf16().chain(Some(0)).collect();
    let tip_len = tip.len().min(nid.szTip.len());
    nid.szTip[..tip_len].copy_from_slice(&tip[..tip_len]);

    if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
        eprintln!("tray: Shell_NotifyIcon failed; will retry when Explorer restarts");
    }

    let state = Box::new(TrayState {
        nid,
        taskbar_created,
        tx,
    });
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;

    if msg == WM_DESTROY {
        TRAY_HWND.store(0, Ordering::Relaxed);
        if !state_ptr.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let state = Box::from_raw(state_ptr);
            let _ = Shell_NotifyIconW(NIM_DELETE, &state.nid);
        }
        PostQuitMessage(0);
        return LRESULT(0);
    }

    if let Some(state) = state_ptr.as_ref() {
        if msg == state.taskbar_created {
            let _ = Shell_NotifyIconW(NIM_ADD, &state.nid);
            return LRESULT(0);
        }
        if msg == WM_APP + 3 {
            if let Some(state) = state_ptr.as_mut() {
                let text = battery_tooltip();
                copy_wide(&text, &mut state.nid.szTip);
                let mut nid = state.nid;
                nid.uFlags = NIF_TIP;
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
            return LRESULT(0);
        }
        if msg == WM_APP + 2 {
            let payload = Box::from_raw(lparam.0 as *mut NotificationPayload);
            let mut nid = state.nid;
            nid.uFlags = NIF_INFO;
            nid.dwInfoFlags = NIIF_WARNING;
            nid.szInfoTitle = payload.title;
            nid.szInfo = payload.body;
            nid.Anonymous.uTimeout = 10_000;
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            return LRESULT(0);
        }
        if msg == WM_APP + 1 {
            match lparam.0 as u32 {
                WM_LBUTTONUP => {
                    let _ = state.tx.try_send(TrayEvent::Show);
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd, state),
                _ => {}
            }
            return LRESULT(0);
        }
        if msg == WM_COMMAND {
            match wparam.0 & 0xFFFF {
                MENU_OPEN => {
                    let _ = state.tx.try_send(TrayEvent::Show);
                }
                MENU_QUIT => {
                    let _ = state.tx.try_send(TrayEvent::Quit);
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                _ => {}
            }
            return LRESULT(0);
        }
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

const TRAY_ICON_WHITE: &[u8] = include_bytes!("../assets/icons/tray-white.ico");
const TRAY_ICON_BLACK: &[u8] = include_bytes!("../assets/icons/tray-black.ico");

/// The taskbar follows the system light/dark setting; pick the contrasting icon.
fn taskbar_uses_light_theme() -> bool {
    unsafe {
        let mut value = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut _ as *mut std::ffi::c_void),
            Some(&mut size),
        );
        status == ERROR_SUCCESS && value != 0
    }
}

unsafe fn load_tray_icon() -> HICON {
    if let Some(path) = write_icon_file() {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if let Ok(handle) = LoadImageW(
            None,
            PCWSTR(wide.as_ptr()),
            IMAGE_ICON,
            0,
            0,
            LR_LOADFROMFILE,
        ) {
            return HICON(handle.0);
        }
    }
    LoadIconW(None, IDI_APPLICATION).unwrap_or(HICON(std::ptr::null_mut()))
}

fn write_icon_file() -> Option<std::path::PathBuf> {
    let bytes = if taskbar_uses_light_theme() {
        TRAY_ICON_BLACK
    } else {
        TRAY_ICON_WHITE
    };
    let path = std::env::temp_dir().join("hiveignis-tray.ico");
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

unsafe fn show_menu(hwnd: HWND, state: &TrayState) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, w!("Open HiveIgnis"));
    let battery = BATTERY_PERCENT.load(Ordering::Relaxed);
    if battery >= 0 {
        let text: Vec<u16> = format!("Battery: {battery}%")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, PCWSTR(text.as_ptr()));
    }
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Quit"));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        None,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));

    match cmd.0 as usize {
        MENU_OPEN => {
            let _ = state.tx.try_send(TrayEvent::Show);
        }
        MENU_QUIT => {
            let _ = state.tx.try_send(TrayEvent::Quit);
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_reflects_battery_state() {
        BATTERY_PERCENT.store(-1, Ordering::Relaxed);
        BATTERY_CHARGING.store(false, Ordering::Relaxed);
        assert_eq!(battery_tooltip(), "HiveIgnis");

        BATTERY_PERCENT.store(79, Ordering::Relaxed);
        assert_eq!(battery_tooltip(), "HiveIgnis - Ignis battery 79%");

        BATTERY_CHARGING.store(true, Ordering::Relaxed);
        assert_eq!(
            battery_tooltip(),
            "HiveIgnis - Ignis battery 79% (charging)"
        );

        BATTERY_PERCENT.store(-1, Ordering::Relaxed);
        BATTERY_CHARGING.store(false, Ordering::Relaxed);
    }
}
