//! Input gain range and calibration offset tables (ported from `capture/dso_adc_gain.cpp`).

use core::sync::atomic::{AtomicUsize, Ordering};

use crate::dso_capture_const::NB_GAIN_RANGES;
use crate::dso_control::DsoControl;

const G1A: f32 = 10.0 / 11.0;
const G1B: f32 = 10.0 / 1100.0;
const G2: f32 = 2.0;
const G4: f32 = 1.0 + 1000.0 / 130.0;
const G3: [f32; 6] = [1.0, 2.0, 4.0, 10.0, 20.0, 40.0];

const GAIN_MAPPING: [i32; NB_GAIN_RANGES] = [
    1,     // GND          [0]
    8 + 4, // x14   20mv   [1]
    8 + 6, // x7    40mv   [2]
    8 + 7, // x3.5  80mv   [3]
    8,     // x1.4  200mv  [4]
    8 + 5, // x0.7  250mv  [5]
    8 + 3, // x0.35 800mv  [6]
    4,     // /7    2v     [7]
    6,     // /14   4v     [8]
    7,     // /29   8v     [9]
    0,     // /71   20v    [10]
    5,     // /143  40v    [11]
];

static CURRENT_RANGE: AtomicUsize = AtomicUsize::new(0);
static mut CALIBRATION_DC: [u16; NB_GAIN_RANGES + 1] = [0; NB_GAIN_RANGES + 1];
static mut CALIBRATION_AC: [u16; NB_GAIN_RANGES + 1] = [0; NB_GAIN_RANGES + 1];
static mut MULTIPLIERS: [f32; NB_GAIN_RANGES + 1] = [0.0; NB_GAIN_RANGES + 1];

fn compute_multiplier(offset: usize, sta: f32) {
    for (i, &g3) in G3.iter().enumerate() {
        unsafe {
            MULTIPLIERS[i + offset] = g3 / sta;
        }
    }
}

pub fn pre_compute_multiplier() {
    unsafe {
        MULTIPLIERS[0] = 0.0;
    }
    compute_multiplier(1, G1A * G2 * G4);
    compute_multiplier(1 + 6, G1B * G2 * G4);
}

pub fn set_gain_range(range: i32) -> bool {
    let idx = range as usize;
    if idx >= NB_GAIN_RANGES {
        return false;
    }
    CURRENT_RANGE.store(idx, Ordering::Relaxed);
    DsoControl::set_input_gain(GAIN_MAPPING[idx]);
    true
}

pub fn get_offset(dc0_ac1: i32) -> i32 {
    let idx = CURRENT_RANGE.load(Ordering::Relaxed);
    unsafe {
        if dc0_ac1 == 0 {
            CALIBRATION_DC[idx] as i32
        } else {
            CALIBRATION_AC[idx] as i32
        }
    }
}

pub fn get_multiplier() -> f32 {
    let idx = CURRENT_RANGE.load(Ordering::Relaxed);
    unsafe { MULTIPLIERS[idx] }
}

pub fn get_raw_multiplier(range: usize) -> f32 {
    if range <= NB_GAIN_RANGES {
        unsafe { MULTIPLIERS[range] }
    } else {
        0.0
    }
}

pub fn calibration_table_mut(dc0_ac1: i32) -> &'static mut [u16; NB_GAIN_RANGES] {
    unsafe {
        let ptr = if dc0_ac1 == 0 {
            (&raw mut CALIBRATION_DC).cast::<[u16; NB_GAIN_RANGES]>()
        } else {
            (&raw mut CALIBRATION_AC).cast::<[u16; NB_GAIN_RANGES]>()
        };
        &mut *ptr
    }
}
