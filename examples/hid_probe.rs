// Diagnostic probe: lists HID interfaces and exercises the Ignis read-page
// command plus the Hive feature-report channel.
use hidapi::{HidApi, HidDevice};
use std::thread::sleep;
use std::time::Duration;

fn hive_device(api: &HidApi) -> Option<HidDevice> {
    for info in api
        .device_list()
        .filter(|d| d.vendor_id() == 0x258A && d.product_id() == 0x010C && d.usage_page() == 0xFF00)
    {
        if let Ok(dev) = api.open_path(info.path()) {
            let mut buf = vec![0u8; 520];
            buf[0] = 6;
            if dev.get_feature_report(&mut buf).is_ok() {
                return Some(dev);
            }
        }
    }
    None
}

fn read_frame(dev: &HidDevice) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; 520];
    buf[0] = 6;
    match dev.get_feature_report(&mut buf) {
        Ok(n) => Some(buf[..n].to_vec()),
        Err(e) => {
            println!("read frame error: {e}");
            None
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api = HidApi::new()?;

    // Ignis: send a read-page poll (page 2) and print the reply.
    if let Some(info) = api
        .device_list()
        .find(|d| d.vendor_id() == 0x249A && d.product_id() == 0x5C2F && d.usage_page() == 0xFF01)
    {
        let dev = api.open_path(info.path())?;
        let mut frame = [0u8; 33];
        frame[1] = 0x01; // group
        frame[2] = 0x00;
        frame[3] = 0x00;
        frame[4] = 0x02; // page
        dev.write(&frame)?;
        let mut buf = [0u8; 64];
        match dev.read_timeout(&mut buf, 800) {
            Ok(n) if n > 0 => println!("ignis reply ({}): {:02X?}", n, &buf[..n]),
            Ok(_) => println!("ignis: no reply"),
            Err(e) => println!("ignis read error: {e}"),
        }
    }

    // Hive: read the current per-key buffer, write a probe frame, read back.
    let Some(dev) = hive_device(&api) else {
        println!("hive: not found");
        return Ok(());
    };
    let before = read_frame(&dev);
    println!(
        "hive before: {:02X?}",
        before.as_ref().map(|b| &b[..24.min(b.len())])
    );

    let mut buf = vec![0u8; 520];
    buf[0] = 0x06;
    buf[1] = 0x08;
    buf[4] = 0x01;
    buf[6] = 0x7A;
    buf[7] = 0x01;
    buf[8] = 0xFF; // LED 0 red
    buf[9] = 0x00;
    buf[10] = 0x00;
    dev.send_feature_report(&buf)?;
    sleep(Duration::from_millis(200));

    let after = read_frame(&dev);
    println!(
        "hive after:  {:02X?}",
        after.as_ref().map(|b| &b[..24.min(b.len())])
    );
    let nonzero = after
        .as_ref()
        .map(|b| b.iter().skip(8).filter(|v| **v != 0).count())
        .unwrap_or(0);
    println!("hive nonzero color bytes after write: {nonzero}");

    sleep(Duration::from_secs(2));
    let later = read_frame(&dev);
    println!(
        "hive later:  {:02X?}",
        later.as_ref().map(|b| &b[..24.min(b.len())])
    );
    Ok(())
}
