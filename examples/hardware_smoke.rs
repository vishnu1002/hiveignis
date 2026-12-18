//! One-shot hardware smoke test. Applies the default mouse profile and sends
//! one keyboard lighting frame, printing every result.
//!
//! cargo run --example hardware_smoke

use hiveignis::devices::{hive, ignis};
use hiveignis::settings::{KeyboardSettings, MouseSettings};

fn main() {
    println!("mouse   : {:?}", ignis::scan());
    println!("keyboard: {:?}", hive::scan());

    match ignis::apply_all(&MouseSettings::default()) {
        Ok(()) => println!("mouse   : default profile written"),
        Err(e) => println!("mouse   : {e}"),
    }

    let kb = KeyboardSettings::default();
    let colors = hive::HiveConfig::from_settings(&kb).render(0.0);
    match hive::send_frame(&colors) {
        Ok(()) => println!("keyboard: lighting frame written ({} LEDs)", colors.len()),
        Err(e) => println!("keyboard: {e}"),
    }

    match hive::read_frame() {
        Ok(frame) => println!(
            "keyboard: read back {} bytes, header {:02X?}",
            frame.len(),
            &frame[..frame.len().min(12)]
        ),
        Err(e) => println!("keyboard: read failed: {e}"),
    }

    match ignis::raw_read_page(2) {
        Ok(Some(reply)) => println!("mouse   : page 2 reply {:02X?}", reply),
        Ok(None) => println!("mouse   : page 2 no reply"),
        Err(e) => println!("mouse   : page 2 {e}"),
    }
}
