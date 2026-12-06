//! Safe, static Rust implementation of show::showCapture and show::showTriggerState.

use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use rust_esprit::{ConstSingleton, time_ms};

use crate::capture_state::{ArmingMode, DsoCaptureState};
use crate::dso_capture::DSOCapture;
use crate::dso_display::{
    DSODisplay, WAVE_Q2_CENTER_BIAS, WAVE_Q2_MAX, WAVE_Q2_MIN, WAVE_Q2_SHIFT, WAVE_Q2_SUBPIXELS,
};
use crate::dso_display_const::{
    BG_MAIN, DSO_WAVEFORM_HEIGHT, DSO_WAVEFORM_WIDTH, STATUS_AMBER, STATUS_GREEN, STATUS_RED,
    TEXT_PRIMARY, TRIG_LINE_CYAN,
};

static LAST_REFRESH_MS: AtomicU32 = AtomicU32::new(0);
static LAST_CAPTURE_MS16: AtomicU32 = AtomicU32::new(0);
static LAST_STATUS_KIND: AtomicU8 = AtomicU8::new(255);
static VOLTAGE_OFFSET_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_V_MID_BITS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "show_fps")]
static FPS_LAST_MS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "show_fps")]
static FPS_FRAMES: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "show_fps")]
const FPS_WINDOW_MS: u32 = 500;
static WAVE_Q2_BUF: ConstSingleton<[u16; DSO_WAVEFORM_WIDTH]> =
    ConstSingleton::new([0; DSO_WAVEFORM_WIDTH]);

const WAVE_Q2_MIDLINE: f32 =
    ((DSO_WAVEFORM_HEIGHT as i32 / 2) * WAVE_Q2_SUBPIXELS + WAVE_Q2_CENTER_BIAS) as f32;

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

    pub fn get_last_v_mid() -> f32 {
        f32::from_bits(LAST_V_MID_BITS.load(Ordering::Relaxed))
    }

    pub fn redraw_cached() {
        WAVE_Q2_BUF.with(|q2_buf| {
            DSODisplay::draw_wave_form_q2(&q2_buf[..]);
        });
    }

    pub fn invalidate_status_badge() {
        LAST_STATUS_KIND.store(255, Ordering::Relaxed);
    }

    fn convert_and_draw(nb: i32, offset: f32, gain_q2: f32) {
        let n = (nb.max(0) as usize).min(DSO_WAVEFORM_WIDTH);
        WAVE_Q2_BUF.with(|q2_buf| {
            unsafe {
                let cap = core::slice::from_raw_parts(DSOCapture::capture_buffer_ptr(), n);
                let disp_ptr = displayData;
                let mut disp_u8 = if disp_ptr.is_null() {
                    None
                } else {
                    Some(core::slice::from_raw_parts_mut(disp_ptr, n))
                };

                for (i, &src) in cap.iter().enumerate() {
                    let y_q2 = ((WAVE_Q2_MIDLINE - (src + offset) * gain_q2 + 0.5) as i32)
                        .clamp(WAVE_Q2_MIN, WAVE_Q2_MAX);
                    q2_buf[i] = y_q2 as u16;
                    if let Some(d8) = disp_u8.as_deref_mut() {
                        d8[i] = ((y_q2 - WAVE_Q2_CENTER_BIAS) >> WAVE_Q2_SHIFT) as u8;
                    }
                }
            }
            DSODisplay::draw_wave_form_q2(&q2_buf[..n]);
        });
    }

    pub fn show_capture() {
        // 1. Kick off next capture into the alternate ping-pong ADC buffer immediately
        DsoCaptureState::capture_processed();

        let mut now = time_ms();
        let last = LAST_REFRESH_MS.load(Ordering::Relaxed);
        if now < last {
            now = 0;
        }
        let is_single = DsoCaptureState::get_arming_mode() == ArmingMode::Single;
        let refresh_readouts = is_single || now > last.saturating_add(100);

        // 2. Unwrap ready ping-pong ADC buffer & compute frequency in // with active DMA
        let fq_opt = if refresh_readouts {
            LAST_REFRESH_MS.store(now, Ordering::Relaxed);
            Some(DSOCapture::compute_frequency())
        } else {
            None
        };

        let mut v_min: f32 = 500.0;
        let mut v_max: f32 = -500.0;
        let nb = DSOCapture::get_data(&mut v_min, &mut v_max);

        // 3. Render waveform & throttled readouts in parallel with next DMA capture
        let display_gain = DSOCapture::get_volt_to_pix();
        let gain_q2 = display_gain * (WAVE_Q2_SUBPIXELS as f32);
        let offset = Self::get_voltage_offset();
        Self::convert_and_draw(nb, offset, gain_q2);

        if let Some(fq) = fq_opt {
            LAST_V_MID_BITS.store(((v_min + v_max) * 0.5).to_bits(), Ordering::Relaxed);
            DSODisplay::draw_fq(fq);
            DSODisplay::draw_min_max(v_min, v_max);
        }
        crate::ui_functions::UiFunctions::redraw_markers_overlay_after_wave();

        #[cfg(feature = "show_fps")]
        {
            let frames = FPS_FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
            let now_fps = time_ms();
            let start_ms = FPS_LAST_MS.load(Ordering::Relaxed);
            if start_ms == 0 {
                FPS_LAST_MS.store(now_fps.max(1), Ordering::Relaxed);
                FPS_FRAMES.store(0, Ordering::Relaxed);
            } else {
                let elapsed = now_fps.wrapping_sub(start_ms);
                if elapsed >= FPS_WINDOW_MS {
                    let fps = (frames * 1000 + elapsed / 2) / elapsed;
                    FPS_LAST_MS.store(now_fps.max(1), Ordering::Relaxed);
                    FPS_FRAMES.store(0, Ordering::Relaxed);
                    DSODisplay::draw_fps(fps);
                }
            }
        }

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
        let kind: u8 = if !DsoCaptureState::is_capturing() {
            0 // HOLD
        } else if DsoCaptureState::get_arming_mode() == ArmingMode::Single {
            1 // WAIT
        } else if triggered {
            2 // RUN
        } else {
            3 // TRIG (no recent trigger)
        };
        if kind != LAST_STATUS_KIND.load(Ordering::Relaxed) {
            LAST_STATUS_KIND.store(kind, Ordering::Relaxed);
            match kind {
                0 => DSODisplay::draw_status_badge("HOLD", STATUS_AMBER, BG_MAIN),
                1 => DSODisplay::draw_status_badge("WAIT", TRIG_LINE_CYAN, BG_MAIN),
                2 => DSODisplay::draw_status_badge("RUN", STATUS_GREEN, BG_MAIN),
                _ => DSODisplay::draw_status_badge("TRIG", STATUS_RED, TEXT_PRIMARY),
            }
        }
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
