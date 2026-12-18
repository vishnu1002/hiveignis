//! Persisted application settings (`%APPDATA%\HiveIgnis\settings.json`).

use crate::color::{hex_to_rgb, mix, Rgb};
use gpui_kit::WindowBackgroundAppearance;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const LED_COUNT: usize = 96;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mouse: MouseSettings,
    pub keyboard: KeyboardSettings,
    pub app: AppSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseSettings {
    pub dpi_stages: Vec<u16>,
    pub active_stage: usize,
    pub stage_hex: Vec<String>,
    pub polling_hz: u16,
    pub lod_mm: u8,
    pub sleep_min: u8,
    pub debounce_ms: u8,
    pub move_to_wake: bool,
    pub move_close_light: bool,
    /// Six [type, code, extra] button slots.
    pub buttons: Vec<[u8; 3]>,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self {
            dpi_stages: vec![400, 800, 1600, 3200, 6400, 12000],
            active_stage: 2,
            stage_hex: vec![
                "#FF0000".into(),
                "#00FF00".into(),
                "#0000FF".into(),
                "#FF00FF".into(),
                "#00FFFF".into(),
                "#FFFF00".into(),
            ],
            polling_hz: 1000,
            lod_mm: 1,
            sleep_min: 30,
            debounce_ms: 8,
            move_to_wake: false,
            move_close_light: false,
            // Factory order reported by the OEM software:
            // Key 1 Left, Key 2 Right, Key 3 Middle, Key 4 Forward,
            // Key 5 Backward, Key 6 DPI Loop.
            buttons: vec![
                [0x10, 0x01, 0x00],
                [0x10, 0x02, 0x00],
                [0x10, 0x04, 0x00],
                [0x10, 0x10, 0x00],
                [0x10, 0x08, 0x00],
                [0x40, 0x01, 0x00],
            ],
        }
    }
}

impl MouseSettings {
    pub fn stage_rgb(&self, i: usize) -> Rgb {
        self.stage_hex
            .get(i)
            .and_then(|s| hex_to_rgb(s))
            .unwrap_or([255, 255, 255])
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardSettings {
    pub colors: Vec<Rgb>,
    pub brightness: f32,
    pub effect: String,
    pub speed: f32,
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        // Brand gradient: Ignis orange into Hive cyan.
        let colors = (0..LED_COUNT)
            .map(|i| {
                let t = i as f32 / (LED_COUNT - 1) as f32;
                mix([255, 122, 40], [40, 200, 220], t)
            })
            .collect();
        Self {
            colors,
            brightness: 0.8,
            effect: "static".into(),
            speed: 1.0,
        }
    }
}

impl KeyboardSettings {
    pub fn color(&self, i: usize) -> Rgb {
        self.colors.get(i).copied().unwrap_or([0, 0, 0])
    }

    pub fn ensure_len(&mut self) {
        if self.colors.len() < LED_COUNT {
            self.colors.resize(LED_COUNT, [0, 0, 0]);
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub start_minimized: bool,
    pub run_at_login: bool,
    pub window_bounds: Option<SavedWindowBounds>,
    pub backdrop: Backdrop,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    #[default]
    Solid,
    Mica,
    MicaAlt,
}

impl Backdrop {
    pub fn label(self) -> &'static str {
        match self {
            Backdrop::Solid => "Solid",
            Backdrop::Mica => "Mica",
            Backdrop::MicaAlt => "Mica Alt",
        }
    }

    pub fn appearance(self) -> WindowBackgroundAppearance {
        match self {
            Backdrop::Solid => WindowBackgroundAppearance::Opaque,
            Backdrop::Mica => WindowBackgroundAppearance::MicaBackdrop,
            Backdrop::MicaAlt => WindowBackgroundAppearance::MicaAltBackdrop,
        }
    }

    pub fn is_translucent(self) -> bool {
        !matches!(self, Backdrop::Solid)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct SavedWindowBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("HiveIgnis")
}

pub fn config_path() -> PathBuf {
    config_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        match fs::read_to_string(config_path()) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("create config dir: {e}"))?;
        let text =
            serde_json::to_string_pretty(self).map_err(|e| format!("serialize settings: {e}"))?;
        fs::write(config_path(), text).map_err(|e| format!("write settings: {e}"))
    }
}
