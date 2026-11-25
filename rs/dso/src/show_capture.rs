//! Safe, static Rust implementation of show::showCapture and show::showTriggerState.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use rust_esprit::time_ms;

use crate::dso_capture::DSOCapture;
use crate::dso_display::DSODisplay;

static LAST_REFRESH_MS: AtomicU32 = AtomicU32::new(0);
static LAST_CAPTURE_MS16: AtomicU32 = AtomicU32::new(0);
static LAST_TRIGGERED: AtomicBool = AtomicBool::new(false);
static VOLTAGE_OFFSET_BITS: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" {
    static mut displayData: *mut u8;
}

pub struct ShowCapture;

impl ShowCapture {
    pub fn get_voltage_offset() -> f32 {
        f32::from_bits(VOLTAGE_OFFSET_BITS.load(Ordering::Relaxed))
    }

    pub fn set_voltage_offset(v: f32) {
        VOLTAGE_OFFSET_BITS.store(v.to_bits(), Ordering::Relaxed);
    }

    fn convert_and_draw(nb: i32, offset: f32, gain2: f32, v_min: f32, v_max: f32) {
        unsafe {
            let cap = DSOCapture::capture_buffer_ptr();
            let disp = displayData;
            for i in 0..nb as isize {
                let f = (*cap.offset(i) + offset) * gain2;
                let mut d = f as i32;
                d = 200 - d;
                if d > 398 {
                    d = 398;
                }
                if d < 0 {
                    d = 0;
                }
                *disp.offset(i) = (d >> 1) as u8;
            }
            DSODisplay::draw_wave_form(nb, disp);
        }
        DSODisplay::draw_min_max(v_min, v_max);
    }

    pub fn show_capture() {
        let mut now = time_ms();
        let last = LAST_REFRESH_MS.load(Ordering::Relaxed);
        if now < last {
            now = 0;
        }
        if now > last.saturating_add(100) {
            LAST_REFRESH_MS.store(now, Ordering::Relaxed);
            let fq = DSOCapture::compute_frequency();
            DSODisplay::draw_fq(fq);
        }

        let mut v_min: f32 = 500.0;
        let mut v_max: f32 = -500.0;
        let nb = DSOCapture::get_data(&mut v_min, &mut v_max);
        let display_gain = DSOCapture::get_volt_to_pix();

        crate::capture_state::DsoCaptureState::capture_processed();

        let gain2 = display_gain * 2.0;
        let offset = Self::get_voltage_offset();
        Self::convert_and_draw(nb, offset, gain2, v_min, v_max);

        LAST_CAPTURE_MS16.store(time_ms() & 0xffff, Ordering::Relaxed);
    }

    pub fn show_trigger_state() {
        let now = time_ms() & 0xffff;
        let last = LAST_CAPTURE_MS16.load(Ordering::Relaxed);
        let elapsed = if now < last {
            0xffff + now - last
        } else {
            now - last
        };
        let triggered = elapsed < 50;
        if triggered != LAST_TRIGGERED.load(Ordering::Relaxed) {
            DSODisplay::draw_triggered(triggered);
        }
        LAST_TRIGGERED.store(triggered, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_get_voltage_offset() -> f32 {
    ShowCapture::get_voltage_offset()
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_set_voltage_offset(v: f32) {
    ShowCapture::set_voltage_offset(v);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_show_capture() {
    ShowCapture::show_capture();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_show_trigger_state() {
    ShowCapture::show_trigger_state();
}
