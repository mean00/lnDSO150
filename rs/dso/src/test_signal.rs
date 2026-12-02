//! Safe Rust implementation of DSO_testSignal.
//!
//! `TEST_TIMER` is stored in a `LateSingleton<PwmTimer>` initialized during
//! startup (`TestSignal::init`) and accessed via scoped `try_with(...)`.

use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use rust_esprit::{Gpio, LateSingleton, Pin, PinMode, PwmTimer};

static TEST_FQ: AtomicI32 = AtomicI32::new(1000);
static TEST_LARGE: AtomicBool = AtomicBool::new(true);
static TEST_TIMER: LateSingleton<PwmTimer> = LateSingleton::empty();

pub struct TestSignal;

impl TestSignal {
    pub fn init(pin_signal_num: u32, pin_amp_num: u32) {
        Self::set_amplitude(pin_amp_num, true);
        if let Some(mut pin) = Pin::from_number(pin_signal_num) {
            let _ = Gpio::set_mode(&mut pin, PinMode::Pwm);
            if let Ok(mut timer) = PwmTimer::from_pin(pin) {
                timer.set_pwm_mode(50);
                timer.enable();
                TEST_TIMER.init(timer);
            }
        }
        TEST_FQ.store(1000, Ordering::Relaxed);
        Self::set_frequency(1000);
    }

    pub fn set_frequency(fq: i32) -> bool {
        TEST_FQ.store(fq, Ordering::Relaxed);
        if fq > 0 {
            TEST_TIMER.try_with(|timer| {
                timer.set_pwm_frequency(fq as u32);
            });
        }
        true
    }

    pub fn get_frequency() -> i32 {
        TEST_FQ.load(Ordering::Relaxed)
    }

    pub fn set_amplitude(pin_amp_num: u32, large: bool) -> bool {
        TEST_LARGE.store(large, Ordering::Relaxed);
        #[cfg(not(feature = "fnirsi_button"))]
        if let Some(mut pin) = Pin::from_number(pin_amp_num) {
            if large {
                let _ = Gpio::set_mode(&mut pin, PinMode::Input);
            } else {
                let _ = Gpio::set_mode(&mut pin, PinMode::OutputOpenDrain);
                let _ = Gpio::write(&mut pin, false);
            }
        }
        #[cfg(feature = "fnirsi_button")]
        let _ = pin_amp_num;
        true
    }

    pub fn get_amplitude() -> bool {
        TEST_LARGE.load(Ordering::Relaxed)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_test_signal_init(pin_signal: u32, pin_amp: u32) {
    TestSignal::init(pin_signal, pin_amp);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_test_signal_set_frequency(fq: i32) -> bool {
    TestSignal::set_frequency(fq)
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_test_signal_get_frequency() -> i32 {
    TestSignal::get_frequency()
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_test_signal_set_amplitude(pin_amp: u32, large: bool) -> bool {
    TestSignal::set_amplitude(pin_amp, large)
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_test_signal_get_amplitude() -> bool {
    TestSignal::get_amplitude()
}
