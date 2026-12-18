//! Windows system-tray icon with a small popup menu.
//!
//! A hidden window and its Win32 message loop live on a dedicated thread. The
//! menu sends [`TrayEvent`]s to the GPUI side over an async channel.

use std::thread;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, LPARAM, LRESULT, WPARAM, ERROR_ALREADY_EXISTS, HANDLE, HWND, POINT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW, LoadIconW, LoadImageW,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    SetWindowLongPtrW, TrackPopupMenu, TranslateMessage, GWLP_USERDATA, HICON, IDI_APPLICATION,
    IMAGE_ICON, LR_LOADFROMFILE, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN,
    TPM_RETURNCMD, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP,
    WM_NULL, WM_RBUTTONUP, WNDCLASSW,
};
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicI32, AtomicIsize, Ordering};

static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static BATTERY_PERCENT: AtomicI32 = AtomicI32::new(-1);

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

/// Last known mouse battery, shown in the tray menu.
pub fn set_battery(percent: u8) {
    BATTERY_PERCENT.store(percent as i32, Ordering::Relaxed);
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
    let tip: Vec<u16> = "HiveIgnis\0".encode_utf16().collect();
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

/// The tray uses a generated ICO so the app has its own mark instead of the
/// generic Windows application icon.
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
    let path = std::env::temp_dir().join("hive-ignis-tray.ico");
    std::fs::write(&path, make_ico()).ok()?;
    Some(path)
}

/// Builds a 32x32 32-bit ICO entirely in memory.
fn make_ico() -> Vec<u8> {
    const S: usize = 32;
    let mut canvas = vec![[0u8; 4]; S * S];

    let mut put = |x: i32, y: i32, c: [u8; 4]| {
        if (0..S as i32).contains(&x) && (0..S as i32).contains(&y) {
            canvas[y as usize * S + x as usize] = c;
        }
    };

    let bg = [24u8, 24, 34, 255];
    let orange = [255u8, 122, 40, 255];
    let cyan = [40u8, 200, 220, 255];
    let dark = [16u8, 16, 22, 255];

    // Rounded background.
    for y in 0..S as i32 {
        for x in 0..S as i32 {
            let dx = (x - 16).abs();
            let dy = (y - 16).abs();
            if dx <= 13 && dy <= 13 {
                let corner = (dx > 9 && dy > 9) && ((dx - 9) * (dx - 9) + (dy - 9) * (dy - 9) > 16);
                if !corner {
                    put(x, y, bg);
                }
            }
        }
    }

    // Mouse silhouette.
    for y in 7..26 {
        for x in 6..16 {
            let dx = (x - 11) as f32;
            let dy = if y < 16 { (y - 11) as f32 } else { (y - 21) as f32 };
            if dx * dx + dy * dy <= 20.0 || ((11..=21).contains(&y) && dx.abs() <= 4.0) {
                put(x, y, orange);
            }
        }
    }
    for y in 11..16 {
        put(11, y, dark);
    }

    // Keyboard silhouette with key dots.
    for y in 13..26 {
        for x in 18..28 {
            put(x, y, cyan);
        }
    }
    for ky in 0..2 {
        for kx in 0..3 {
            for dy in 0..2 {
                for dx in 0..2 {
                    put(19 + kx * 3 + dx, 16 + ky * 4 + dy, dark);
                }
            }
        }
    }

    let xor_size = S * S * 4;
    let and_size = S * 4;
    let image_size = 40 + xor_size + and_size;
    let mut out = Vec::with_capacity(22 + image_size);

    // ICONDIR + ICONDIRENTRY
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend([S as u8, S as u8, 0, 0]);
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend((image_size as u32).to_le_bytes());
    out.extend(22u32.to_le_bytes());

    // BITMAPINFOHEADER (height doubled: XOR + AND mask)
    out.extend(40u32.to_le_bytes());
    out.extend((S as i32).to_le_bytes());
    out.extend(((S * 2) as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend((xor_size as u32).to_le_bytes());
    out.extend([0u8; 16]);

    // XOR pixels, BGRA, bottom-up.
    for y in (0..S).rev() {
        for x in 0..S {
            let p = canvas[y * S + x];
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    // AND mask: all opaque, alpha handles transparency.
    out.extend(vec![0u8; and_size]);
    out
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
