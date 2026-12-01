//! PC simulator stubs for `DsoCalibrate` using `MenuEngine` visual scheme.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::dso_display_const::{BG_PANEL, STATUS_GREEN, TEXT_PRIMARY};
use crate::menu_engine::MenuEngine;

static SIM_VREF_MUL_BITS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());

pub struct DsoCalibrate;

impl DsoCalibrate {
    pub fn nvm_init() -> bool {
        true
    }

    pub fn format_nvm() -> bool {
        true
    }

    pub fn load_calibration_data() -> bool {
        true
    }

    pub fn zero_calibrate() -> bool {
        Self::draw_calibrate_done();
        true
    }

    pub fn five_volt_calibrate() -> bool {
        SIM_VREF_MUL_BITS.store(1.0f32.to_bits(), Ordering::Release);
        Self::draw_calibrate_done();
        true
    }

    pub fn decalibrate() -> bool {
        SIM_VREF_MUL_BITS.store(1.0f32.to_bits(), Ordering::Release);
        true
    }

    pub fn vcc_adc_menu() -> bool {
        let vref_mul = f32::from_bits(SIM_VREF_MUL_BITS.load(Ordering::Acquire));
        let vcc_mv = 3300;
        let adj_mv = (3300.0 * vref_mul) as i32;
        MenuEngine::clear_screen();
        MenuEngine::print_header("VCC ADC", "Sim");
        MenuEngine::draw_card_frame();
        MenuEngine::print_card_kv(0, 3, "RAW", "1490");
        MenuEngine::print_card_kv(1, 3, "VOLT", &format!("{vcc_mv:4} mV"));
        MenuEngine::print_card_kv(2, 3, "ADJ", &format!("{adj_mv:4} mV"));
        MenuEngine::print_footer();
        true
    }

    pub fn draw_zero_calibrate_prompt() {
        MenuEngine::clear_screen();
        MenuEngine::print_header("Calibration", "Zero");
        MenuEngine::draw_card_frame();
        MenuEngine::print_card_line_centered(42, "Set coupling to GND", TEXT_PRIMARY, BG_PANEL, true);
        MenuEngine::print_footer_markup("and press @OK@");
    }

    pub fn draw_calibrate_done() {
        MenuEngine::clear_screen();
        MenuEngine::print_header("Calibration", "Done");
        MenuEngine::draw_card_frame();
        MenuEngine::print_card_line_centered(74, "Done!", STATUS_GREEN, BG_PANEL, true);
        MenuEngine::clear_footer();
    }
}
