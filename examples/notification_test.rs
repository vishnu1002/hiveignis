//! End-to-end check of the tray notification path.
//!
//! cargo run --example notification_test

use std::time::Duration;

fn main() {
    let (tx, _rx) = async_channel::unbounded();
    hiveignis::tray::start(tx);
    std::thread::sleep(Duration::from_secs(2));
    hiveignis::tray::notify(
        "HiveIgnis test",
        "If you can see this, tray notifications are working.",
    );
    println!("notification requested");
    std::thread::sleep(Duration::from_secs(8));
}
