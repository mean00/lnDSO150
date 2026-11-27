//! Safe Rust implementation of autoSetup.

use rs_rtos::sync::{BinarySemaphore, BinarySemaphoreStorage};

use crate::dso_capture::{
    DSOCapture, NB_CAPTURE_VOLTAGE, TimeBase, TriggerMode, VoltageRange, set_voltage_offset,
};
use crate::dso_display::DSODisplay;

static AUTO_SEM_STORAGE: BinarySemaphoreStorage = BinarySemaphoreStorage::new();
static AUTO_SEM: BinarySemaphore = BinarySemaphore::new_static(&AUTO_SEM_STORAGE, false);

#[inline(always)]
fn sem() -> &'static BinarySemaphore {
    &AUTO_SEM
}

fn auto_setup_voltage() -> bool {
    let mut voltage = VoltageRange::V5;
    let mut tries = NB_CAPTURE_VOLTAGE + 2;
    DSOCapture::set_voltage_range(voltage);

    loop {
        let _ = sem().try_take();
        DSOCapture::start_capture(240);
        sem().take();

        let (_x_min, x_max) = DSOCapture::get_data_minmax();
        let x_max_abs = x_max.abs();

        if tries < 0 {
            return true;
        }
        tries -= 1;

        if x_max_abs > DSOCapture::get_max_voltage_value() {
            if let Some(next_v) = voltage.next() {
                voltage = next_v;
                DSOCapture::set_voltage_range(voltage);
                continue;
            }
        }
        if x_max_abs < DSOCapture::get_min_voltage_value() {
            if let Some(prev_v) = voltage.prev() {
                voltage = prev_v;
                DSOCapture::set_voltage_range(voltage);
                continue;
            }
        }
        return true;
    }
}

fn auto_setup_frequency() -> bool {
    let mut tb = TimeBase::MIN;
    DSOCapture::set_time_base(tb);

    loop {
        DSOCapture::start_capture(240);
        sem().take();
        let fq = DSOCapture::compute_frequency();
        if fq > 30 {
            let qfq = DSOCapture::time_base_to_frequency(tb);
            if fq <= qfq * 4 {
                return true;
            }
        }
        match tb.next() {
            Some(next_tb) => {
                tb = next_tb;
                DSOCapture::set_time_base(tb);
            }
            None => break,
        }
    }

    DSOCapture::set_time_base(TimeBase::Ms1);
    false
}

fn auto_trigger() {
    let _ = sem().try_take();
    DSOCapture::start_capture(240);
    sem().take();

    let (x_min, x_max) = DSOCapture::get_data_minmax();

    let trigger = (x_max + x_min) * 0.5;
    DSOCapture::set_trigger_voltage(trigger);

    let mode = if (x_max - x_min) > 0.1 {
        TriggerMode::Rising
    } else {
        TriggerMode::Run
    };
    DSOCapture::set_trigger_mode(mode);
}

pub fn run_auto_setup() {
    DSOCapture::stop_capture();
    DSODisplay::draw_auto_setup();
    let old_cb = DSOCapture::get_cb();
    DSOCapture::set_cb(Some(rs_auto_setup_cb));

    DSOCapture::set_time_base(TimeBase::Ms1);
    set_voltage_offset(0.0);
    DSOCapture::set_trigger_mode(TriggerMode::Run);

    if auto_setup_voltage() {
        DSODisplay::draw_auto_setup_step(1);
        if auto_setup_frequency() {
            DSODisplay::draw_auto_setup_step(2);
            if auto_setup_voltage() {
                DSODisplay::draw_auto_setup_step(3);
                auto_trigger();
            }
        }
    }

    DSOCapture::stop_capture();
    DSOCapture::set_cb(old_cb);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_auto_setup_cb() {
    sem().give();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_auto_setup() {
    run_auto_setup();
}
