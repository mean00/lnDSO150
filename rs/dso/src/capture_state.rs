//! Safe Rust implementation of DSOCaptureState.

use crate::dso_capture::{CaptureState, DISPLAY_WAVEFORM_SAMPLES, DSOCapture};
use atomic_enum::atomic_enum;
use core::sync::atomic::{AtomicBool, Ordering};
#[atomic_enum]
#[derive(PartialEq)]
pub enum ArmingMode {
    Single = 0,
    Multi = 1,
    Invalid = 2,
}
//state.store(CatState::Alive, Ordering::Relaxed);

static ARMING_MODE: AtomicArmingMode = AtomicArmingMode::new(ArmingMode::Multi);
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
            DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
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
            ArmingMode::Multi => {
                if Self::is_capturing() {
                    DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
                } else {
                    DSOCapture::stop_capture();
                }
            }
            ArmingMode::Single => {
                CAPTURING.store(false, Ordering::Relaxed);
                DSOCapture::stop_capture();
            }
            ArmingMode::Invalid => {}
        }
    }

    pub fn is_capturing() -> bool {
        CAPTURING.load(Ordering::Relaxed)
    }

    pub fn get_arming_mode() -> ArmingMode {
        ARMING_MODE.load(Ordering::Relaxed)
    }

    pub fn set_arming_mode(mode: ArmingMode) {
        ARMING_MODE.store(mode, Ordering::Relaxed);
    }

    pub fn user_press() {
        match Self::get_arming_mode() {
            ArmingMode::Multi | ArmingMode::Single => Self::toggle_state(),
            ArmingMode::Invalid => {}
        }
    }
}
