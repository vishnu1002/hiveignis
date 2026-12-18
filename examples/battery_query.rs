//! Tries candidate read frames against the Ignis vendor collection and prints
//! matching replies. Used to find the battery/device-info query.
//!
//! cargo run --example battery_query

use hidapi::HidApi;
use hiveignis::devices::ignis;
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

    let candidates: Vec<(&str, [u8; 32])> = vec![
        ("group 10 reg 0B empty", ignis::build_frame(0x10, 0x0B, &[])),
        ("group 10 reg 0B zero", {
            let mut f = [0u8; 32];
            f[0] = 0x10;
            f[3] = 0x0B;
            f
        }),
        ("group 20 reg 02 empty", ignis::build_frame(0x20, 0x02, &[])),
        ("group 20 reg 02 zero", {
            let mut f = [0u8; 32];
            f[0] = 0x20;
            f[3] = 0x02;
            f
        }),
        (
            "group 01 page 00",
            ignis::build_frame(0x01, 0x00, &[0x00, 0x00]),
        ),
    ];

    for (label, frame) in candidates {
        println!("--- {label}: {frame:02X?}");
        let mut buf = [0u8; 33];
        buf[1..].copy_from_slice(&frame);
        dev.write(&buf)?;

        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(700) {
            let mut reply = [0u8; 64];
            match dev.read_timeout(&mut reply, 150) {
                Ok(0) => {}
                Ok(n) => println!("    reply: {:02X?}", &reply[..n]),
                Err(e) => {
                    println!("    read error: {e}");
                    break;
                }
            }
        }
    }
    Ok(())
}
