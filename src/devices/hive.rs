//! Hive 75 v2 keyboard lighting (SinoWealth 258A:010C).
//!
//! Protocol recovered from OpenRGB's SinoWealth 010C driver:
//! a 520-byte HID feature report, id 6, on the vendor collection
//! `usage page 0xFF00 / usage 0x0001`:
//!
//! ```text
//! [6, 8, 0, 0, 1, 0, 0x7A, 1, R0, G0, B0, R1, G1, B1, ...]
//! ```
//!
//! The firmware leaves direct mode about a second after the last packet, so a
//! keepalive resends the frame while the app is running.

use crate::color::{hsl_to_rgb, scale, Rgb};
use crate::settings::{KeyboardSettings, LED_COUNT};
use hidapi::{HidApi, HidDevice};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const VID: u16 = 0x258A;
pub const PID: u16 = 0x010C;
pub const USAGE_PAGE: u16 = 0xFF00;
pub const USAGE: u16 = 0x0001;
pub const REPORT_ID: u8 = 6;
pub const REPORT_LEN: usize = 520;
pub const MAX_LEDS: usize = (REPORT_LEN - 8) / 3;

#[derive(Clone, Debug)]
pub struct HiveInfo {
    pub vid: u16,
    pub pid: u16,
    pub product: String,
    pub manufacturer: String,
}

pub fn scan() -> Option<HiveInfo> {
    let api = HidApi::new().ok()?;
    let found = api
        .device_list()
        .find(|d| d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == USAGE_PAGE)
        .map(|d| HiveInfo {
            vid: d.vendor_id(),
            pid: d.product_id(),
            product: d.product_string().unwrap_or("Hive 75").to_string(),
            manufacturer: d.manufacturer_string().unwrap_or("SinoWealth").to_string(),
        });
    found
}

fn open(api: &HidApi) -> Result<HidDevice, String> {
    for info in api
        .device_list()
        .filter(|d| d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == USAGE_PAGE)
    {
        if let Ok(dev) = api.open_path(info.path()) {
            // The 520-byte feature channel identifies the lighting collection.
            let mut probe = vec![0u8; REPORT_LEN];
            probe[0] = REPORT_ID;
            if dev.get_feature_report(&mut probe).is_ok() {
                return Ok(dev);
            }
        }
    }
    Err("Hive 75 lighting interface not found".into())
}

pub fn read_frame() -> Result<Vec<u8>, String> {
    let api = HidApi::new().map_err(|e| format!("HID init: {e}"))?;
    let dev = open(&api)?;
    let mut buf = vec![0u8; REPORT_LEN];
    buf[0] = REPORT_ID;
    let n = dev
        .get_feature_report(&mut buf)
        .map_err(|e| format!("Hive read: {e}"))?;
    buf.truncate(n);
    Ok(buf)
}

pub fn build_frame(colors: &[Rgb]) -> Vec<u8> {
    let mut buf = vec![0u8; REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = 0x08;
    buf[4] = 0x01;
    buf[6] = 0x7A;
    buf[7] = 0x01;
    for (i, c) in colors.iter().take(MAX_LEDS).enumerate() {
        buf[8 + i * 3] = c[0];
        buf[8 + i * 3 + 1] = c[1];
        buf[8 + i * 3 + 2] = c[2];
    }
    buf
}

pub fn send_frame(colors: &[Rgb]) -> Result<(), String> {
    let api = HidApi::new().map_err(|e| format!("HID init: {e}"))?;
    let dev = open(&api)?;
    dev.send_feature_report(&build_frame(colors))
        .map(|_| ())
        .map_err(|e| format!("Hive write: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_header_and_colors() {
        let colors = [[1u8, 2, 3], [4, 5, 6]];
        let f = build_frame(&colors);
        assert_eq!(f.len(), REPORT_LEN);
        assert_eq!(&f[..8], &[6, 8, 0, 0, 1, 0, 0x7A, 1]);
        assert_eq!(&f[8..14], &[1, 2, 3, 4, 5, 6]);
        assert!(f[14..].iter().all(|b| *b == 0));
    }

    #[test]
    fn static_effect_applies_brightness() {
        let cfg = HiveConfig {
            colors: vec![[200, 100, 50]; LED_COUNT],
            brightness: 0.5,
            effect: Effect::Static,
            speed: 1.0,
        };
        let out = cfg.render(0.0);
        assert_eq!(out[0], [100, 50, 25]);
    }

    #[test]
    fn off_effect_is_black() {
        let cfg = HiveConfig {
            colors: vec![[255, 255, 255]; LED_COUNT],
            brightness: 1.0,
            effect: Effect::Off,
            speed: 1.0,
        };
        assert!(cfg.render(1.0).iter().all(|c| *c == [0, 0, 0]));
    }
}

/* ----------------------------- effects ----------------------------- */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Static,
    Rainbow,
    Breathing,
    Wave,
    Off,
}

impl Effect {
    pub fn all() -> [Effect; 5] {
        [
            Effect::Static,
            Effect::Rainbow,
            Effect::Breathing,
            Effect::Wave,
            Effect::Off,
        ]
    }

    pub fn key(self) -> &'static str {
        match self {
            Effect::Static => "static",
            Effect::Rainbow => "rainbow",
            Effect::Breathing => "breathing",
            Effect::Wave => "wave",
            Effect::Off => "off",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s {
            "rainbow" => Effect::Rainbow,
            "breathing" => Effect::Breathing,
            "wave" => Effect::Wave,
            "off" => Effect::Off,
            _ => Effect::Static,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Effect::Static => "Static",
            Effect::Rainbow => "Rainbow",
            Effect::Breathing => "Breathing",
            Effect::Wave => "Wave",
            Effect::Off => "Off",
        }
    }

    pub fn animated(self) -> bool {
        matches!(self, Effect::Rainbow | Effect::Breathing | Effect::Wave)
    }
}

#[derive(Clone, Debug)]
pub struct HiveConfig {
    pub colors: Vec<Rgb>,
    pub brightness: f32,
    pub effect: Effect,
    pub speed: f32,
}

impl HiveConfig {
    pub fn from_settings(s: &KeyboardSettings) -> Self {
        Self {
            colors: s.colors.clone(),
            brightness: s.brightness,
            effect: Effect::from_key(&s.effect),
            speed: s.speed,
        }
    }

    pub fn default_config() -> Self {
        Self::from_settings(&KeyboardSettings::default())
    }

    pub fn render(&self, phase: f32) -> Vec<Rgb> {
        let n = self.colors.len().max(LED_COUNT);
        let mut out = vec![[0u8; 3]; n];
        match self.effect {
            Effect::Off => {}
            Effect::Static => {
                for (i, c) in out.iter_mut().enumerate() {
                    *c = self.colors.get(i).copied().unwrap_or([0, 0, 0]);
                }
            }
            Effect::Rainbow => {
                for (i, c) in out.iter_mut().enumerate() {
                    *c = hsl_to_rgb(i as f32 / n as f32 + phase * 0.10, 0.9, 0.5);
                }
            }
            Effect::Breathing => {
                let k = 0.25 + 0.75 * ((phase * std::f32::consts::TAU).sin() * 0.5 + 0.5);
                for (i, c) in out.iter_mut().enumerate() {
                    *c = scale(self.colors.get(i).copied().unwrap_or([0, 0, 0]), k);
                }
            }
            Effect::Wave => {
                for (i, c) in out.iter_mut().enumerate() {
                    let h = (i as f32 / n as f32 + phase * 0.08).rem_euclid(1.0);
                    let k = 0.5 + 0.5 * ((i as f32 * 0.25 - phase * 3.0).sin());
                    *c = scale(hsl_to_rgb(h, 0.9, 0.5), 0.35 + 0.65 * k);
                }
            }
        }
        let b = self.brightness.clamp(0.0, 1.0);
        for c in &mut out {
            *c = scale(*c, b);
        }
        out
    }
}

/* ----------------------------- worker ----------------------------- */

#[derive(Clone, Debug)]
pub enum HiveEvent {
    Status { connected: bool, message: String },
}

pub enum HiveCommand {
    Update(HiveConfig),
    Shutdown,
}

pub struct HiveWorker {
    tx: async_channel::Sender<HiveCommand>,
    join: Option<JoinHandle<()>>,
}

impl HiveWorker {
    pub fn start(events: async_channel::Sender<HiveEvent>, initial: HiveConfig) -> Self {
        let (tx, rx) = async_channel::unbounded::<HiveCommand>();
        let join = thread::Builder::new()
            .name("hive-lighting".into())
            .spawn(move || run_worker(rx, events, initial))
            .ok();
        Self { tx, join }
    }

    pub fn update(&self, cfg: HiveConfig) {
        let _ = self.tx.try_send(HiveCommand::Update(cfg));
    }
}

impl Drop for HiveWorker {
    fn drop(&mut self) {
        let _ = self.tx.try_send(HiveCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run_worker(
    rx: async_channel::Receiver<HiveCommand>,
    events: async_channel::Sender<HiveEvent>,
    mut cfg: HiveConfig,
) {
    let mut api: Option<HidApi> = None;
    let mut dev: Option<HidDevice> = None;
    let mut last_send = Instant::now() - Duration::from_secs(10);
    let mut last_attempt = Instant::now() - Duration::from_secs(10);
    let mut last_tick = Instant::now();
    let mut phase = 0.0f32;
    let mut last_connected: Option<bool> = None;
    let mut dirty = true;

    let report_status = |connected: bool, message: String, last: &mut Option<bool>| {
        if *last != Some(connected) {
            *last = Some(connected);
            let _ = events.try_send(HiveEvent::Status { connected, message });
        }
    };

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                HiveCommand::Update(next) => {
                    cfg = next;
                    dirty = true;
                }
                HiveCommand::Shutdown => return,
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32();
        last_tick = now;
        if cfg.effect.animated() {
            phase = (phase + dt * cfg.speed.max(0.05)) % 1000.0;
        }

        let interval = if cfg.effect.animated() {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(800)
        };
        let due = dirty || now.duration_since(last_send) >= interval;
        if due {
            if dev.is_none() && now.duration_since(last_attempt) >= Duration::from_secs(2) {
                last_attempt = now;
                if api.is_none() {
                    match HidApi::new() {
                        Ok(a) => api = Some(a),
                        Err(e) => {
                            report_status(false, format!("HID init: {e}"), &mut last_connected)
                        }
                    }
                }
                if let Some(a) = api.as_ref() {
                    match open(a) {
                        Ok(d) => {
                            dev = Some(d);
                            report_status(
                                true,
                                "Hive 75 lighting connected".into(),
                                &mut last_connected,
                            );
                        }
                        Err(e) => report_status(false, e, &mut last_connected),
                    }
                }
            }

            if let Some(d) = dev.as_ref() {
                let colors = cfg.render(phase);
                match d.send_feature_report(&build_frame(&colors)) {
                    Ok(_) => {
                        last_send = now;
                        dirty = false;
                    }
                    Err(e) => {
                        dev = None;
                        report_status(
                            false,
                            format!("Hive write failed: {e}"),
                            &mut last_connected,
                        );
                    }
                }
            }
        }

        thread::sleep(Duration::from_millis(16));
    }
}
