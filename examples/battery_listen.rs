//! Listens on the Ignis vendor collection and prints any input reports.
//! Run the OEM software at the same time to see which reports carry battery.
//!
//! cargo run --example battery_listen

use hidapi::HidApi;
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api = HidApi::new()?;
    let info = api
        .device_list()
        .find(|d| {
            matches!(d.vendor_id(), 0x248A | 0x249A)
                && matches!(d.product_id(), 0x5C2E | 0x5D2E | 0x5E2E | 0x5C2F)
                && d.usage_page() == 0xFF01
        })
        .ok_or("Ignis vendor interface not found")?;
    let dev = api.open_path(info.path())?;

    let started = Instant::now();
    let duration = Duration::from_secs(30);
    while started.elapsed() < duration {
        let mut buf = [0u8; 64];
        match dev.read_timeout(&mut buf, 250) {
            Ok(0) => {}
            Ok(n) => println!(
                "{:8.3}s  len={}  {:02X?}",
                started.elapsed().as_secs_f32(),
                n,
                &buf[..n]
            ),
            Err(e) => {
                eprintln!("read error: {e}");
                break;
            }
        }
    }
    Ok(())
}
