//! Polls the Ignis config pages and prints the raw replies.
//!
//! cargo run --example mouse_pages

use hiveignis::devices::ignis;

fn main() {
    for page in 0u8..=8 {
        match ignis::raw_read_page(page) {
            Ok(Some(reply)) => println!("page {page:02X}: {reply:02X?}"),
            Ok(None) => println!("page {page:02X}: no reply"),
            Err(e) => println!("page {page:02X}: {e}"),
        }
    }
}
