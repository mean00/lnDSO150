//! Rust implementation of `dso_test.cpp` (`DsoTest`).

use crate::dso_display::DsoDisplayNative;
use crate::ili_8bit::with_rust_tft;

pub struct DsoTest;

impl DsoTest {
    pub fn test_func() {
        with_rust_tft(|tft| {
            let mut d = DsoDisplayNative::new(tft);
            d.clear_screen();
            d.print_string(8, 64, "abcdefghijklmnop rstuvwxyz0123456789");
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_test_func() {
    DsoTest::test_func();
}
