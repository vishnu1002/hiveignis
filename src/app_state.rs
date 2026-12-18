//! Shared application state. It outlives the settings window so closing the
//! window to the tray and reopening it keeps every control in sync.

use crate::devices::{
    battery::{BatteryEvent, BatteryMonitor},
    hive::{self, HiveConfig, HiveEvent, HiveWorker},
    ignis,
};
use crate::settings::Settings;
use gpui_kit::*;

pub struct AppState {
    pub settings: Settings,
    pub mouse: Option<ignis::IgnisInfo>,
    pub keyboard: Option<hive::HiveInfo>,
    pub status: String,
    pub hive_online: bool,
    pub hive_status: String,
    pub battery: Option<u8>,
    pub battery_charging: bool,
    hive: HiveWorker,
    _hive_events: Task<()>,
    _battery: BatteryMonitor,
    _battery_events: Task<()>,
}

impl AppState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut settings = Settings::load();
        settings.keyboard.ensure_len();

        let mouse = ignis::scan();
        let keyboard = hive::scan();

        let (event_tx, event_rx) = async_channel::unbounded::<HiveEvent>();
        let hive = HiveWorker::start(event_tx, HiveConfig::from_settings(&settings.keyboard));

        let _hive_events = cx.spawn(async move |this, cx| {
            while let Ok(event) = event_rx.recv().await {
                let _ = this.update(cx, |state, cx| {
                    match event {
                        HiveEvent::Status { connected, message } => {
                            state.hive_online = connected;
                            state.hive_status = message;
                        }
                    }
                    cx.notify();
                });
            }
        });

        let (battery_tx, battery_rx) = async_channel::unbounded::<BatteryEvent>();
        let battery = BatteryMonitor::start(battery_tx, |percent| {
            crate::tray::notify(
                "Ignis battery low",
                &format!("The mouse battery is at {percent}%. Charge it soon."),
            );
        });
        let _battery_events = cx.spawn(async move |this, cx| {
            while let Ok(BatteryEvent::Reading(reading)) = battery_rx.recv().await {
                let _ = this.update(cx, |state, cx| {
                    state.battery = Some(reading.percent);
                    state.battery_charging = reading.charging;
                    cx.notify();
                });
            }
        });

        Self {
            settings,
            mouse,
            keyboard,
            status: "Ready".into(),
            hive_online: false,
            hive_status: "Looking for Hive 75...".into(),
            battery: None,
            battery_charging: false,
            hive,
            _hive_events,
            _battery: battery,
            _battery_events,
        }
    }

    pub fn save(&self) {
        if let Err(e) = self.settings.save() {
            eprintln!("settings: {e}");
        }
    }

    pub fn sync_hive(&self) {
        self.hive
            .update(HiveConfig::from_settings(&self.settings.keyboard));
    }

    pub fn refresh_devices(&mut self) {
        self.mouse = ignis::scan();
        self.keyboard = hive::scan();
        self.status = match (&self.mouse, &self.keyboard) {
            (Some(_), Some(_)) => "Both devices connected".into(),
            (Some(_), None) => "Ignis connected; Hive 75 not found".into(),
            (None, Some(_)) => "Hive 75 connected; Ignis not found".into(),
            (None, None) => "No supported devices found".into(),
        };
    }

    pub fn apply_mouse(&mut self) {
        match ignis::apply_settings(&self.settings.mouse) {
            Ok(()) => {
                self.status = "Mouse settings applied".into();
                self.mouse = ignis::scan();
            }
            Err(e) => self.status = e,
        }
        self.save();
    }

    pub fn apply_mouse_buttons(&mut self) {
        match ignis::apply_buttons(&self.settings.mouse) {
            Ok(()) => self.status = "Mouse button mapping applied".into(),
            Err(e) => self.status = e,
        }
        self.save();
    }

    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }
}
