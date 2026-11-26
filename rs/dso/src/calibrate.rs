//! Rust implementation of `dso_calibrate.cpp` (`DsoCalibrate`).

use crate::dso_gfx::DsoGfx;

pub struct DsoCalibrate;

impl DsoCalibrate {
    pub fn draw_zero_calibrate_prompt() {
        DsoGfx::new_page("Zero Calibration");
        DsoGfx::set_small_font();
        DsoGfx::center("Set coupling to GND", 2);
        DsoGfx::center("and press OK", 3);
    }

    pub fn draw_calibrate_done() {
        DsoGfx::new_page("Calibration");
        DsoGfx::set_small_font();
        DsoGfx::center("Done!", 3);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_calibrate_draw_zero_prompt() {
    DsoCalibrate::draw_zero_calibrate_prompt();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_calibrate_draw_done() {
    DsoCalibrate::draw_calibrate_done();
}
