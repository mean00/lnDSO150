//! Safe Rust implementation of autoSetup.

use rust_esprit::{BinarySemaphore, OnceLock};

use crate::dso_capture::{
    DSOCapture, NB_CAPTURE_VOLTAGE, TimeBase, TriggerMode, VoltageRange, set_voltage_offset,
};
use crate::dso_display::DSODisplay;

static AUTO_SEM: OnceLock<BinarySemaphore> = OnceLock::new();

fn sem() -> &'static BinarySemaphore {
    AUTO_SEM.get_or_init(BinarySemaphore::new)
}

fn auto_setup_voltage() -> bool {
    let mut voltage = VoltageRange::V5 as i32;
    let v_max = VoltageRange::MAX as i32;
    let mut tries = NB_CAPTURE_VOLTAGE + 2;
    DSOCapture::set_voltage_range(VoltageRange::V5);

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

        if x_max_abs > DSOCapture::get_max_voltage_value() && voltage < v_max {
            voltage += 1;
            if let Some(r) = VoltageRange::from_i32(voltage) {
                DSOCapture::set_voltage_range(r);
            }
            continue;
        }
        if x_max_abs < DSOCapture::get_min_voltage_value() && voltage > 1 {
            voltage -= 1;
            if let Some(r) = VoltageRange::from_i32(voltage) {
                DSOCapture::set_voltage_range(r);
            }
            continue;
        }
        return true;
    }
}

fn auto_setup_frequency() -> bool {
    let mut tb_val = TimeBase::MIN as i32;
    let tb_max = TimeBase::MAX as i32;
    DSOCapture::set_time_base(TimeBase::MIN);

    while tb_val <= tb_max {
        DSOCapture::start_capture(240);
        sem().take();
        let fq = DSOCapture::compute_frequency();
        if fq > 30 {
            if let Some(tb) = TimeBase::from_i32(tb_val) {
                let qfq = DSOCapture::time_base_to_frequency(tb);
                if fq <= qfq * 4 {
                    return true;
                }
            }
        }
        tb_val += 1;
        if let Some(tb) = TimeBase::from_i32(tb_val) {
            DSOCapture::set_time_base(tb);
        } else {
            break;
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
