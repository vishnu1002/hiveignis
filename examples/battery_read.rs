//! Reads the Ignis battery once.
//!
//! cargo run --example battery_read

fn main() {
    match hiveignis::devices::ignis::read_battery() {
        Ok(b) => println!(
            "battery {}%  status 0x{:02X}  charging={}",
            b.percent,
            b.status,
            b.charging()
        ),
        Err(e) => println!("battery read failed: {e}"),
    }
}
