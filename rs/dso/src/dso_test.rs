//! Rust implementation of `dso_test.cpp` (`DsoTest`).

use crate::dso_display::DSODisplay;
use crate::dso_tft::with_rust_tft;

pub struct DsoTest;

//impl DsoTest {
//pub fn test_func() {
//with_rust_tft(|tft| {
//DSODisplay::new(tft);
//DSODisplay::clear_screen();
//DSODisplay::print_string(8, 64, "abcdefghijklmnop rstuvwxyz0123456789");
//});
//}
//}

//#[unsafe(no_mangle)]
//pub extern "C" fn rs_test_func() {
//DsoTest::test_func();
//}
