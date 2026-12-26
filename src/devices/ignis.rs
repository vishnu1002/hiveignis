//! Cosmic Byte Ignis mouse protocol.
//!
//! Wire format: a 32-byte frame written as a 33-byte HID output report
//! (report id 0 + frame) on the vendor collection `usage page 0xFF01 / usage 0x10`:
//!
//! ```text
//! [group, 0x00, 0x01, register, payload..., checksum]
//! checksum = sum(bytes 4..31) & 0xFF
//! ```
//!
//! The command set below was recovered from Cosmic Byte's Orbit drivers and
//! the OEM Ignis application.

use crate::color::Rgb;
use crate::settings::MouseSettings;
use hidapi::{HidApi, HidDevice};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub const VENDOR_IDS: [u16; 2] = [0x248A, 0x249A];
pub const PRODUCT_IDS: [u16; 4] = [0x5C2E, 0x5D2E, 0x5E2E, 0x5C2F];
pub const USAGE_PAGE: u16 = 0xFF01;
pub const USAGE: u16 = 0x0010;

pub const GROUP_POLLING: u8 = 0x02;
pub const GROUP_DPI: u8 = 0x03;
pub const GROUP_COLOR: u8 = 0x04;
pub const GROUP_LOD: u8 = 0x06;
pub const GROUP_SETTINGS: u8 = 0x07;
pub const GROUP_MACRO: u8 = 0x08;
pub const GROUP_BUTTONS: u8 = 0x09;

pub const REG_POLLING: u8 = 0x01;
pub const REG_DPI: u8 = 0x25;
pub const REG_COLOR: u8 = 0x12;
pub const REG_LOD: u8 = 0x05;
pub const REG_SETTINGS: u8 = 0x04;
pub const REG_BUTTONS: u8 = 0x0F;

#[derive(Clone, Debug)]
pub struct IgnisInfo {
    pub vid: u16,
    pub pid: u16,
    pub product: String,
    pub manufacturer: String,
    pub transport: &'static str,
}

pub fn transport_for_pid(pid: u16) -> &'static str {
    if pid == 0x5C2F {
        "2.4 GHz"
    } else {
        "USB"
    }
}

fn is_target(info: &hidapi::DeviceInfo) -> bool {
    VENDOR_IDS.contains(&info.vendor_id())
        && PRODUCT_IDS.contains(&info.product_id())
        && info.usage_page() == USAGE_PAGE
        && info.usage() == USAGE
}

pub fn scan() -> Option<IgnisInfo> {
    let api = HidApi::new().ok()?;
    let found = api.device_list().find(|d| is_target(d)).map(|d| IgnisInfo {
        vid: d.vendor_id(),
        pid: d.product_id(),
        product: d.product_string().unwrap_or("Ignis").to_string(),
        manufacturer: d.manufacturer_string().unwrap_or("Cosmic Byte").to_string(),
        transport: transport_for_pid(d.product_id()),
    });
    found
}

fn open(api: &HidApi) -> Result<HidDevice, String> {
    let info = api
        .device_list()
        .find(|d| is_target(d))
        .ok_or_else(|| "Ignis is not connected".to_string())?;
    api.open_path(info.path())
        .map_err(|e| format!("open Ignis: {e}"))
}

fn write_frame(dev: &HidDevice, frame: &[u8; 32]) -> Result<(), String> {
    let mut buf = [0u8; 33];
    buf[1..].copy_from_slice(frame);
    dev.write(&buf)
        .map(|_| ())
        .map_err(|e| format!("Ignis write: {e}"))
}

pub fn build_frame(group: u8, reg: u8, payload: &[u8]) -> [u8; 32] {
    let mut f = [0u8; 32];
    f[0] = group;
    f[1] = 0x00;
    f[2] = 0x01;
    f[3] = reg;
    for (i, b) in payload.iter().take(27).enumerate() {
        f[4 + i] = *b;
    }
    f[31] = f[4..31].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    f
}

/// Send one frame, opening the device for it.
pub fn send(frame: &[u8; 32]) -> Result<(), String> {
    let api = HidApi::new().map_err(|e| format!("HID init: {e}"))?;
    let dev = open(&api)?;
    write_frame(&dev, frame)
}

/// Send one frame and wait for an input report (best effort).
pub fn send_and_read(frame: &[u8; 32], timeout_ms: i32) -> Result<Option<Vec<u8>>, String> {
    let api = HidApi::new().map_err(|e| format!("HID init: {e}"))?;
    let dev = open(&api)?;
    write_frame(&dev, frame)?;
    let mut buf = [0u8; 64];
    match dev.read_timeout(&mut buf, timeout_ms) {
        Ok(0) => Ok(None),
        Ok(n) => Ok(Some(buf[..n].to_vec())),
        Err(e) => Err(format!("Ignis read: {e}")),
    }
}

pub fn raw_read_page(page: u8) -> Result<Option<Vec<u8>>, String> {
    send_and_read(&build_frame(0x01, 0x00, &[0x00, page]), 500)
}

/// Charging status byte value in the device-info reply (offset 14).
pub const CHARGING_STATUS: u8 = 0x01;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    /// Vendor status byte at reply offset 14. 0x01 while charging.
    pub status: u8,
}

impl Battery {
    pub fn charging(&self) -> bool {
        self.status == CHARGING_STATUS
    }
}

/// Decode a device-info reply frame.
///
/// Frame layout: `[10 00 01 0B "E031" ...]`, sensor id at offset 10,
/// battery percentage at offset 13 and the charging hint at offset 14.
fn decode_battery_reply(d: &[u8]) -> Result<Battery, String> {
    if d.len() < 15 {
        return Err("battery frame too short".into());
    }
    if d[0] != 0x10 || d[1] != 0x00 || d[2] != 0x01 || d[3] != 0x0B {
        return Err("unexpected battery frame signature".into());
    }
    if &d[4..8] != b"E031" {
        return Err("unexpected device id".into());
    }
    let percent = d[13];
    if percent > 100 {
        return Err(format!("unexpected battery value {percent}"));
    }
    Ok(Battery {
        percent,
        status: d[14],
    })
}

/// Reads the device-info page and decodes the battery field.
///
/// Request: `[10 00 01 0B ...]`
/// Reply:   `[10 00 01 0B "E031" 85 01 11 01 00 4F ...]`
/// The sensor id sits at offset 10 and the battery percentage at offset 13.
pub fn read_battery() -> Result<Battery, String> {
    let api = HidApi::new().map_err(|e| format!("HID init: {e}"))?;
    let dev = open(&api)?;

    let frame = build_frame(0x10, 0x0B, &[]);
    let mut out = [0u8; 33];
    out[1..].copy_from_slice(&frame);
    dev.write(&out).map_err(|e| format!("Ignis write: {e}"))?;

    let deadline = Instant::now() + Duration::from_millis(700);
    let mut reply = [0u8; 64];
    while Instant::now() < deadline {
        match dev.read_timeout(&mut reply, 150) {
            Ok(0) => {}
            Ok(n) => {
                let d = &reply[..n];
                if d.len() > 14 && d[0] == 0x10 && d[3] == 0x0B {
                    return decode_battery_reply(d);
                }
            }
            Err(e) => return Err(format!("Ignis read: {e}")),
        }
    }
    Err("Ignis did not answer the battery query".into())
}

/* ------------------------------- DPI ------------------------------- */

pub fn raw_to_dpi(raw: u16) -> u16 {
    if raw < 200 {
        raw * 50
    } else if raw <= 220 {
        (raw - 100) * 100
    } else {
        (raw - 208) * 1000
    }
}

/// Snap a requested DPI onto a rung the firmware can actually store.
pub fn snap_dpi(dpi: u16) -> u16 {
    let v = dpi.clamp(50, 24000) as f32;
    if v <= 10000.0 {
        ((v / 50.0).round() * 50.0).clamp(50.0, 10000.0) as u16
    } else if v <= 12000.0 {
        ((v / 100.0).round() * 100.0) as u16
    } else if v < 13000.0 {
        if v - 12000.0 < 13000.0 - v {
            12000
        } else {
            13000
        }
    } else {
        ((v / 1000.0).round() * 1000.0).clamp(13000.0, 24000.0) as u16
    }
}

pub fn dpi_to_raw(dpi: u16) -> u16 {
    let v = snap_dpi(dpi) as f32;
    let raw = if v <= 10000.0 {
        (v / 50.0).round()
    } else if v <= 12000.0 {
        (v / 100.0).round() + 100.0
    } else {
        (v / 1000.0).round() + 208.0
    };
    (raw as u16).clamp(1, 232)
}

pub fn dpi_frame(stages: &[u16], active: usize) -> [u8; 32] {
    let stages = &stages[..stages.len().min(6)];
    let count = stages.len() as u8 & 0x0F;
    let act = active.min(stages.len().saturating_sub(1)) as u8 & 0x0F;
    let mut p = vec![(act << 4) | count];
    for &dpi in stages {
        let raw = dpi_to_raw(dpi) as u8;
        p.extend_from_slice(&[raw, 0, raw, 0]);
    }
    build_frame(GROUP_DPI, REG_DPI, &p)
}

pub fn stage_colors_frame(colors: &[Rgb; 6]) -> [u8; 32] {
    let mut p = Vec::with_capacity(18);
    for c in colors {
        p.extend_from_slice(c);
    }
    build_frame(GROUP_COLOR, REG_COLOR, &p)
}

pub fn polling_frame(hz: u16) -> Option<[u8; 32]> {
    let code = match hz {
        1000 => 0x01,
        500 => 0x02,
        250 => 0x04,
        125 => 0x08,
        _ => return None,
    };
    Some(build_frame(GROUP_POLLING, REG_POLLING, &[code]))
}

pub fn lod_frame(mm: u8) -> [u8; 32] {
    build_frame(GROUP_LOD, REG_LOD, &[mm.clamp(1, 2)])
}

pub fn settings_frame(
    sleep_min: u8,
    move_to_wake: bool,
    move_close_light: bool,
    debounce_ms: u8,
) -> [u8; 32] {
    build_frame(
        GROUP_SETTINGS,
        REG_SETTINGS,
        &[
            sleep_min,
            move_to_wake as u8,
            move_close_light as u8,
            debounce_ms.min(20),
        ],
    )
}

pub fn buttons_frame(slots: &[[u8; 3]]) -> [u8; 32] {
    let mut p = Vec::with_capacity(18);
    for s in slots.iter().take(6) {
        p.extend_from_slice(s);
    }
    while p.len() < 18 {
        p.push(0);
    }
    build_frame(GROUP_BUTTONS, REG_BUTTONS, &p)
}

pub fn macro_chunk(addr: u8, data: &[u8]) -> [u8; 32] {
    let mut f = [0u8; 32];
    f[0] = GROUP_MACRO;
    f[1] = 0x00;
    f[2] = addr;
    f[3] = data.len() as u8;
    for (i, b) in data.iter().take(27).enumerate() {
        f[4 + i] = *b;
    }
    f[31] = f[4..31].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    f
}

fn write_frames(frames: &[[u8; 32]]) -> Result<(), String> {
    let api = HidApi::new().map_err(|e| format!("HID init: {e}"))?;
    let dev = open(&api)?;
    for frame in frames {
        write_frame(&dev, frame)?;
        sleep(Duration::from_millis(8));
    }
    Ok(())
}

/// Push the DPI/colour/polling/sensor settings (does not touch button remap).
pub fn apply_settings(m: &MouseSettings) -> Result<(), String> {
    let mut colors = [([0u8; 3]); 6];
    for (i, c) in colors.iter_mut().enumerate() {
        *c = m.stage_rgb(i);
    }

    let mut frames = vec![dpi_frame(&m.dpi_stages, m.active_stage)];
    frames.push(stage_colors_frame(&colors));
    if let Some(f) = polling_frame(m.polling_hz) {
        frames.push(f);
    }
    frames.push(lod_frame(m.lod_mm));
    frames.push(settings_frame(
        m.sleep_min,
        m.move_to_wake,
        m.move_close_light,
        m.debounce_ms,
    ));
    write_frames(&frames)
}

/// Write only the six button slots.
pub fn apply_buttons(m: &MouseSettings) -> Result<(), String> {
    send(&buttons_frame(&m.buttons))
}

/// Push everything, including the button remap.
pub fn apply_all(m: &MouseSettings) -> Result<(), String> {
    apply_settings(m)?;
    apply_buttons(m)
}

/// Emergency recovery: make every physical button act as left click, so the
/// mouse is usable again even if the slot order is unknown.
pub fn recover_left_click() -> Result<(), String> {
    send(&buttons_frame(&[[0x10, 0x01, 0x00]; 6]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_ladder_roundtrips() {
        for dpi in [
            50u16, 400, 800, 1600, 3200, 6400, 10000, 12000, 13000, 24000,
        ] {
            let raw = dpi_to_raw(dpi);
            assert_eq!(raw_to_dpi(raw), snap_dpi(dpi), "dpi {dpi} raw {raw}");
        }
    }

    #[test]
    fn dpi_snap_handles_the_gap() {
        assert_eq!(snap_dpi(12050), 12000);
        assert_eq!(snap_dpi(12600), 13000);
        assert_eq!(snap_dpi(12400), 12000);
        assert_eq!(snap_dpi(12500), 13000);
    }

    #[test]
    fn frame_checksum_covers_payload() {
        let f = build_frame(GROUP_DPI, REG_DPI, &[0x26, 8, 0, 8, 0]);
        let sum: u8 = f[4..31].iter().fold(0u8, |a, b| a.wrapping_add(*b));
        assert_eq!(f[31], sum);
        assert_eq!(&f[..4], &[0x03, 0x00, 0x01, 0x25]);
    }

    #[test]
    fn dpi_frame_encodes_active_stage_and_count() {
        let f = dpi_frame(&[400, 800, 1600], 2);
        assert_eq!(f[4], 0x23);
        let raw = dpi_to_raw(1600) as u8;
        assert_eq!(&f[13..17], &[raw, 0, raw, 0]);
    }

    fn battery_frame(percent: u8, status: u8) -> [u8; 32] {
        let mut d = [0u8; 32];
        d[0] = 0x10;
        d[1] = 0x00;
        d[2] = 0x01;
        d[3] = 0x0B;
        d[4..8].copy_from_slice(b"E031");
        d[13] = percent;
        d[14] = status;
        d
    }

    #[test]
    fn battery_frame_decodes_percent_and_status() {
        let b = decode_battery_reply(&battery_frame(0x4F, 0x01)).unwrap();
        assert_eq!(b.percent, 0x4F);
        assert!(b.charging());
    }

    #[test]
    fn battery_frame_rejects_wrong_signature() {
        let mut d = battery_frame(0x4F, 0x01);
        d[3] = 0x0C;
        assert!(decode_battery_reply(&d).is_err());
    }

    #[test]
    fn battery_frame_rejects_wrong_device_id() {
        let mut d = battery_frame(0x4F, 0x01);
        d[4] = b'X';
        assert!(decode_battery_reply(&d).is_err());
    }

    #[test]
    fn battery_frame_rejects_percent_over_100() {
        assert!(decode_battery_reply(&battery_frame(0xFF, 0x01)).is_err());
    }

    #[test]
    fn charging_follows_status_byte() {
        let charging = Battery {
            percent: 50,
            status: CHARGING_STATUS,
        };
        assert!(charging.charging());

        let not_charging = Battery {
            percent: 50,
            status: 0x00,
        };
        assert!(!not_charging.charging());

        let other = Battery {
            percent: 50,
            status: 0x02,
        };
        assert!(!other.charging());
    }
}
