//! Safe Rust implementation of DSOCaptureState.

use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::dso_capture::{CaptureState, DSOCapture};

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArmingMode {
    Single = 0,
    Multi = 1,
    Invalid = 2,
}

static ARMING_MODE: AtomicU8 = AtomicU8::new(ArmingMode::Multi as u8);
static CAPTURING: AtomicBool = AtomicBool::new(true);

pub struct DsoCaptureState;

impl DsoCaptureState {
    pub fn stop_capture() {
        CAPTURING.store(false, Ordering::Relaxed);
        match DSOCapture::state() {
            CaptureState::Running | CaptureState::Done => DSOCapture::stop_capture(),
            CaptureState::Stopped => {}
        }
    }

    pub fn start_capture() {
        CAPTURING.store(true, Ordering::Relaxed);
        if DSOCapture::state() == CaptureState::Stopped {
            DSOCapture::start_capture(240);
        }
    }

    pub fn toggle_state() {
        if CAPTURING.load(Ordering::Relaxed) {
            Self::stop_capture();
        } else {
            Self::start_capture();
        }
    }

    pub fn capture_processed() {
        match Self::get_arming_mode() {
            ArmingMode::Multi => DSOCapture::start_capture(240),
            ArmingMode::Single => DSOCapture::stop_capture(),
            ArmingMode::Invalid => {}
        }
    }

    pub fn get_arming_mode() -> ArmingMode {
        match ARMING_MODE.load(Ordering::Relaxed) {
            0 => ArmingMode::Single,
            1 => ArmingMode::Multi,
            _ => ArmingMode::Invalid,
        }
    }

    pub fn set_arming_mode(mode: ArmingMode) {
        ARMING_MODE.store(mode as u8, Ordering::Relaxed);
    }

    pub fn user_press() {
        match Self::get_arming_mode() {
            ArmingMode::Multi => Self::toggle_state(),
            ArmingMode::Single => Self::start_capture(),
            ArmingMode::Invalid => {}
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_state_start() {
    DsoCaptureState::start_capture();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_state_stop() {
    DsoCaptureState::stop_capture();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_state_toggle() {
    DsoCaptureState::toggle_state();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_state_processed() {
    DsoCaptureState::capture_processed();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_state_user_press() {
    DsoCaptureState::user_press();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_state_get_arming_mode() -> u8 {
    DsoCaptureState::get_arming_mode() as u8
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_state_set_arming_mode(mode: u8) {
    let m = match mode {
        0 => ArmingMode::Single,
        1 => ArmingMode::Multi,
        _ => ArmingMode::Invalid,
    };
    DsoCaptureState::set_arming_mode(m);
}
