//! Rust implementation of `dso_calibrate.cpp` (`DsoCalibrate`).

use core::fmt::Write;
use heapless::String;
use rust_esprit::delay_ms;

use crate::dso_capture::{DSOCapture, NB_GAIN_RANGES};
use crate::dso_control::{DsoButton, DsoControl, DsoCoupling, EVENT_SHORT_PRESS, dso_event_q};
use crate::dso_display_const::{
    BG_MAIN, BG_PANEL, STATUS_GREEN, STATUS_RED, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::menu_engine::MenuEngine;
use rs_nvm::Nvm;

const NVM_CALIBRATION_AC: u16 = 5;
const NVM_CALIBRATION_DC: u16 = 6;
const NVM_CALIBRATION_VERSION: u16 = 11;
const NVM_ADC_VREF_MULTIPLIER: u16 = 33;

const GAIN_RANGE_GND: usize = 0;
const GAIN_RANGE_8V: usize = 9;
const GAIN_RANGE_20V: usize = 10;
const NB_AVG_SAMPLES: usize = 16;

const ADC_MAX_COUNTS_F32: f32 = 4095.0;
const MV_TO_V_DIVISOR: f32 = 1000.0;
const FIVE_V_MIN_VALID: f32 = 3.5;
const FIVE_V_MAX_VALID: f32 = 6.5;
const FIVE_V_TARGET: f32 = 5.0;

const CARD_LINE1_Y: usize = 42;
const CARD_LINE2_Y: usize = 74;
const CARD_LINE3_Y: usize = 108;

const SPINNER_STEPS: [&str; 4] = ["-", "/", "|", "\\"];

fn nvm_read_u16_slice(id: u16, buf: &mut [u16]) -> bool {
    let mut raw = [0u8; (NB_GAIN_RANGES + 1) * 2];
    let len = buf.len() * 2;
    if len > raw.len() || !Nvm::read(id, &mut raw[..len]) {
        return false;
    }
    for (dst, chunk) in buf.iter_mut().zip(raw[..len].chunks_exact(2)) {
        *dst = u16::from_le_bytes([chunk[0], chunk[1]]);
    }
    true
}

fn nvm_write_u16_slice(id: u16, buf: &[u16]) -> bool {
    let mut raw = [0u8; (NB_GAIN_RANGES + 1) * 2];
    let len = buf.len() * 2;
    if len > raw.len() {
        return false;
    }
    for (dst, &val) in raw[..len].chunks_exact_mut(2).zip(buf.iter()) {
        dst.copy_from_slice(&val.to_le_bytes());
    }
    Nvm::write(id, &raw[..len])
}

fn nvm_read_f32(id: u16) -> Option<f32> {
    let mut bytes = [0u8; 4];
    Nvm::read(id, &mut bytes).then(|| f32::from_le_bytes(bytes))
}

fn nvm_write_f32(id: u16, val: f32) -> bool {
    Nvm::write(id, &val.to_le_bytes())
}

fn wait_ok() {
    let target_evt = dso_event_q(DsoButton::Ok, EVENT_SHORT_PRESS);
    loop {
        let evt = DsoControl::get_q_button_event();
        let _ = DsoControl::get_rotary_value();
        if evt == target_evt {
            return;
        }
        delay_ms(10);
    }
}

fn print_calibration_template(breadcrumb: &str, st1: &str, st2: &str) {
    MenuEngine::clear_body();
    MenuEngine::print_header("Calibration", breadcrumb);
    MenuEngine::draw_card_frame();
    if !st1.is_empty() {
        MenuEngine::print_card_line_centered(CARD_LINE1_Y, st1, TEXT_PRIMARY, BG_PANEL, true);
    }
    if !st2.is_empty() {
        MenuEngine::print_card_line_centered(CARD_LINE2_Y, st2, TEXT_PRIMARY, BG_PANEL, true);
    }
    MenuEngine::print_footer_markup("and press @OK@");
}

fn print_coupling(cpl: DsoCoupling, matches: bool) {
    let text = match cpl {
        DsoCoupling::Gnd => "currently : GND",
        DsoCoupling::Dc => "currently : DC",
        DsoCoupling::Ac => "currently : AC",
    };
    let fg = if matches { STATUS_GREEN } else { STATUS_RED };
    MenuEngine::print_card_line_centered(CARD_LINE2_Y, text, fg, BG_PANEL, false);
}

fn wait_for_coupling(target: DsoCoupling) {
    let mut prev: Option<DsoCoupling> = None;
    let prompt = if target == DsoCoupling::Ac {
        "Set input to AC"
    } else {
        "Set input to DC"
    };
    MenuEngine::print_card_line_centered(CARD_LINE1_Y, prompt, TEXT_PRIMARY, BG_PANEL, true);
    MenuEngine::print_footer_markup("and press @OK@");

    let ok_evt = dso_event_q(DsoButton::Ok, EVENT_SHORT_PRESS);
    loop {
        delay_ms(100);
        let current = DsoControl::get_coupling_state();
        if prev != Some(current) {
            print_coupling(current, current == target);
            prev = Some(current);
        }
        let _ = DsoControl::get_rotary_value();
        if current == target && DsoControl::get_q_button_event() == ok_evt {
            return;
        }
    }
}

fn average_adc_read() -> i32 {
    let mut samples = [0u16; NB_AVG_SAMPLES];
    let _ = DSOCapture::read_adc_samples(&mut samples);
    let mut sum = 0i32;
    for &s in &samples {
        sum += s as i32;
    }
    (sum + (NB_AVG_SAMPLES as i32 / 2 - 1)) / (NB_AVG_SAMPLES as i32)
}

fn do_calibrate(dc0_ac1: i32, txt: &str, target: DsoCoupling) {
    let breadcrumb = if target == DsoCoupling::Ac {
        "AC"
    } else {
        "DC"
    };
    print_calibration_template(breadcrumb, txt, "");
    wait_for_coupling(target);
    MenuEngine::print_card_line_centered(
        CARD_LINE3_Y,
        "@- processing -@",
        TEXT_PRIMARY,
        BG_PANEL,
        false,
    );

    let table = DSOCapture::calibration_table_mut(dc0_ac1);
    for (range, slot) in table
        .iter_mut()
        .enumerate()
        .take(GAIN_RANGE_20V + 1)
        .skip(GAIN_RANGE_GND)
    {
        DSOCapture::set_gain_range(range as i32);
        delay_ms(10);
        *slot = average_adc_read() as u16;
    }
}

fn save_calibration_data() -> bool {
    let mut data = [0u16; NB_GAIN_RANGES + 1];
    data[0] = NVM_CALIBRATION_VERSION;

    let ac = DSOCapture::calibration_table_mut(1);
    data[1..].copy_from_slice(ac);
    if !nvm_write_u16_slice(NVM_CALIBRATION_AC, &data) {
        return false;
    }

    let dc = DSOCapture::calibration_table_mut(0);
    data[1..].copy_from_slice(dc);
    nvm_write_u16_slice(NVM_CALIBRATION_DC, &data)
}

fn format_02_2f(val: f32) -> String<16> {
    let mut out: String<16> = String::new();
    let negative = val < 0.0;
    let abs_hundredths = ((if negative { -val } else { val }) * 100.0 + 0.5) as u32;
    let whole = abs_hundredths / 100;
    let frac = abs_hundredths % 100;
    if negative {
        let _ = write!(out, "-{:02}.{:02}", whole, frac);
    } else {
        let _ = write!(out, "{:02}.{:02}", whole, frac);
    }
    out
}

pub struct DsoCalibrate;

impl DsoCalibrate {
    pub fn nvm_init() -> bool {
        Nvm::init()
    }

    pub fn format_nvm() -> bool {
        Nvm::format()
    }

    pub fn load_calibration_data() -> bool {
        let vref_mul = nvm_read_f32(NVM_ADC_VREF_MULTIPLIER).unwrap_or(1.0);
        DSOCapture::set_vref_adc_mul(vref_mul);

        let mut data = [0u16; NB_GAIN_RANGES + 1];

        if !nvm_read_u16_slice(NVM_CALIBRATION_AC, &mut data) || data[0] != NVM_CALIBRATION_VERSION
        {
            return false;
        }
        DSOCapture::calibration_table_mut(1).copy_from_slice(&data[1..]);

        if !nvm_read_u16_slice(NVM_CALIBRATION_DC, &mut data) || data[0] != NVM_CALIBRATION_VERSION
        {
            return false;
        }
        DSOCapture::calibration_table_mut(0).copy_from_slice(&data[1..]);

        true
    }

    pub fn zero_calibrate() -> bool {
        let old_cb = DsoControl::get_cb();
        let ok = Self::zero_calibrate_inner();
        DsoControl::change_cb(old_cb);
        ok
    }

    fn zero_calibrate_inner() -> bool {
        MenuEngine::clear_screen();
        print_calibration_template("Zero", "Connect the probe", "to ground");
        wait_ok();

        do_calibrate(0, "", DsoCoupling::Dc);
        do_calibrate(1, "", DsoCoupling::Ac);

        MenuEngine::print_card_line_centered(
            CARD_LINE3_Y,
            "@- saving -@",
            TEXT_PRIMARY,
            BG_PANEL,
            false,
        );
        let ok = save_calibration_data();
        MenuEngine::clear_body();
        MenuEngine::print_header("Calibration", "Done");
        MenuEngine::draw_card_frame();
        if ok {
            MenuEngine::print_card_line_centered(
                CARD_LINE2_Y,
                "Restart the unit.",
                STATUS_GREEN,
                BG_PANEL,
                true,
            );
        } else {
            MenuEngine::print_card_line_centered(
                CARD_LINE2_Y,
                "Failed to save cal",
                STATUS_RED,
                BG_PANEL,
                true,
            );
        }
        MenuEngine::clear_footer();
        loop {
            delay_ms(100);
        }
    }

    pub fn five_volt_calibrate() -> bool {
        let old_cb = DsoControl::get_cb();
        DsoControl::change_cb(None);
        MenuEngine::clear_screen();
        MenuEngine::print_header("5V Calibration", "Calibration");
        MenuEngine::draw_card_frame();
        wait_for_coupling(DsoCoupling::Dc);
        let ok = Self::five_volt_calibrate_inner();
        DsoControl::change_cb(old_cb);
        ok
    }

    fn five_volt_calibrate_inner() -> bool {
        DSOCapture::set_gain_range(GAIN_RANGE_8V as i32);
        MenuEngine::clear_body();
        MenuEngine::print_header("5V Calibration", "DC");
        MenuEngine::draw_card_frame();
        MenuEngine::print_card_line_centered(
            CARD_LINE1_Y,
            "Connect to 5V",
            TEXT_PRIMARY,
            BG_PANEL,
            true,
        );
        MenuEngine::print_card_line_centered(
            CARD_LINE2_Y,
            "Uncorrected voltage",
            TEXT_MUTED,
            BG_PANEL,
            false,
        );
        MenuEngine::print_footer_markup("@VOLT@=RESET    @OK@=SET");

        let fvcc = DSOCapture::get_vcc_mv();
        let mu = (fvcc / (ADC_MAX_COUNTS_F32 * MV_TO_V_DIVISOR))
            * DSOCapture::get_raw_multiplier(GAIN_RANGE_8V);
        let offset = DSOCapture::get_gain_offset(0);

        let ok_evt = dso_event_q(DsoButton::Ok, EVENT_SHORT_PRESS);
        let volt_evt = dso_event_q(DsoButton::Voltage, EVENT_SHORT_PRESS);

        let vref_mul = loop {
            let raw = average_adc_read() - offset;
            let v = (raw as f32) * mu;
            let text = format_02_2f(v);
            let valid = (FIVE_V_MIN_VALID..=FIVE_V_MAX_VALID).contains(&v);
            let (fg, bg) = if valid {
                (BG_MAIN, STATUS_GREEN)
            } else {
                (TEXT_PRIMARY, STATUS_RED)
            };
            MenuEngine::print_card_line_centered(CARD_LINE3_Y, text.as_str(), fg, bg, true);

            let evt = DsoControl::get_q_button_event();
            if evt == ok_evt && valid {
                break FIVE_V_TARGET / v;
            }
            if evt == volt_evt {
                break 1.0;
            }
            delay_ms(20);
        };

        let _ = nvm_write_f32(NVM_ADC_VREF_MULTIPLIER, vref_mul);
        DSOCapture::set_vref_adc_mul(vref_mul);
        DSOCapture::restore_after_calibration();
        true
    }

    pub fn decalibrate() -> bool {
        let empty = [0xFFFFu16; 1];
        let _ = nvm_write_u16_slice(NVM_CALIBRATION_DC, &empty);
        let _ = nvm_write_u16_slice(NVM_CALIBRATION_AC, &empty);
        let _ = nvm_write_f32(NVM_ADC_VREF_MULTIPLIER, 1.0);
        DSOCapture::set_vref_adc_mul(1.0);
        true
    }

    pub fn vcc_adc_menu() -> bool {
        MenuEngine::clear_screen();
        MenuEngine::print_header("VCC ADC", "Misc");
        MenuEngine::draw_card_frame();
        MenuEngine::print_footer_markup("No exit");

        let mut step: usize = 0;
        let mut val: String<16> = String::new();
        loop {
            let (raw, vcc_mv) = DSOCapture::read_vref_and_vcc_mv();
            let volt = vcc_mv / MV_TO_V_DIVISOR;
            let volt_adj = volt * DSOCapture::get_vref_adc_mul();

            val.clear();
            let _ = write!(val, "{:04}", raw);
            MenuEngine::print_card_kv(0, 4, "RAW", val.as_str());

            val.clear();
            let _ = write!(val, "{:4} mV", (MV_TO_V_DIVISOR * volt) as i32);
            MenuEngine::print_card_kv(1, 4, "VOLT", val.as_str());

            val.clear();
            let _ = write!(val, "{:4} mV", (MV_TO_V_DIVISOR * volt_adj) as i32);
            MenuEngine::print_card_kv(2, 4, "ADJ", val.as_str());

            MenuEngine::print_card_kv(3, 4, "Status", SPINNER_STEPS[step & 3]);
            step = step.wrapping_add(1);
            delay_ms(100);
        }
    }

    pub fn draw_zero_calibrate_prompt() {
        MenuEngine::clear_screen();
        print_calibration_template("Zero", "Set coupling to GND", "");
    }

    pub fn draw_calibrate_done() {
        MenuEngine::clear_screen();
        MenuEngine::print_header("Calibration", "Done");
        MenuEngine::draw_card_frame();
        MenuEngine::print_card_line_centered(CARD_LINE2_Y, "Done!", STATUS_GREEN, BG_PANEL, true);
        MenuEngine::clear_footer();
    }
}
