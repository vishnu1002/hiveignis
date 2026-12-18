//! Battery polling and the low-battery notification policy.
//!
//! The Ignis reports its charge in the device-info reply. Polling runs on its
//! own thread so it keeps working when the window is closed.

use crate::devices::ignis;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const LOW_THRESHOLD: u8 = 20;
pub const REARM_THRESHOLD: u8 = 25;
pub const POLL_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryReading {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug)]
pub enum BatteryEvent {
    Reading(BatteryReading),
}

/// Hysteresis so one low reading produces exactly one notification.
pub struct LowBatteryPolicy {
    armed: bool,
}

impl LowBatteryPolicy {
    pub fn new() -> Self {
        Self { armed: true }
    }

    /// Feed a reading; returns true when a low-battery notification should be shown.
    pub fn observe(&mut self, percent: u8, charging: bool) -> bool {
        if percent >= REARM_THRESHOLD {
            self.armed = true;
        }
        if self.armed && percent < LOW_THRESHOLD && !charging {
            self.armed = false;
            return true;
        }
        false
    }
}

impl Default for LowBatteryPolicy {
    fn default() -> Self {
        Self::new()
    }
}

pub struct BatteryMonitor {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl BatteryMonitor {
    pub fn start(
        events: async_channel::Sender<BatteryEvent>,
        on_low: impl Fn(u8) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let join = thread::Builder::new()
            .name("battery-monitor".into())
            .spawn(move || {
                let mut policy = LowBatteryPolicy::new();
                loop {
                    if stop_thread.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Ok(b) = ignis::read_battery() {
                        let reading = BatteryReading {
                            percent: b.percent,
                            charging: b.charging(),
                        };
                        crate::tray::set_battery(reading.percent, reading.charging);
                        let _ = events.try_send(BatteryEvent::Reading(reading));
                        if policy.observe(reading.percent, reading.charging) {
                            on_low(reading.percent);
                        }
                    }
                    // Sleep in one-second slices so shutdown stays responsive.
                    for _ in 0..POLL_INTERVAL.as_secs() {
                        if stop_thread.load(Ordering::Relaxed) {
                            return;
                        }
                        thread::sleep(Duration::from_secs(1));
                    }
                }
            })
            .ok();
        Self { stop, join }
    }
}

impl Drop for BatteryMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifies_once_then_rearms() {
        let mut p = LowBatteryPolicy::new();
        assert!(!p.observe(50, false));
        assert!(p.observe(19, false));
        assert!(!p.observe(18, false));
        assert!(!p.observe(24, false));
        assert!(!p.observe(26, false)); // re-armed
        assert!(p.observe(15, false));
    }

    #[test]
    fn charging_suppresses_but_keeps_armed() {
        let mut p = LowBatteryPolicy::new();
        assert!(!p.observe(10, true));
        assert!(p.observe(10, false));
    }

    #[test]
    fn threshold_is_strictly_below_twenty() {
        let mut p = LowBatteryPolicy::new();
        assert!(!p.observe(20, false));
        assert!(p.observe(19, false));
    }
}
