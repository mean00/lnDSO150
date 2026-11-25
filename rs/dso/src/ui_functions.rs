//! Rust implementation of `dso_uiFunctions.cpp` callbacks (`UiFunctions`).

use crate::capture_state::{ArmingMode, DsoCaptureState};
use crate::dso_capture::{DSOCapture, NB_CAPTURE_VOLTAGE, TimeBase, TriggerMode, VoltageRange};
use crate::dso_display::DSODisplay;
use crate::show_capture::ShowCapture;

pub struct UiFunctions;

impl UiFunctions {
    pub fn volt_menu_redraw(on: bool) {
        DSODisplay::draw_volt(DSOCapture::get_voltage_range_as_text(), on);
    }

    pub fn volt_menu_incdec(inc: i32) {
        let cur = DSOCapture::get_voltage_range() as i32;
        let next = (cur + NB_CAPTURE_VOLTAGE + inc).rem_euclid(NB_CAPTURE_VOLTAGE);
        if let Some(r) = VoltageRange::from_i32(next) {
            DSOCapture::set_voltage_range(r);
        }
    }

    pub fn volt_offset_redraw(on: bool) {
        DSODisplay::print_offset_value(ShowCapture::get_voltage_offset(), on);
    }

    pub fn volt_offset_incdec(inc: i32) {
        let conv = DSOCapture::get_volt_to_pix();
        let mut v_offset = ShowCapture::get_voltage_offset();
        v_offset += (inc as f32) / conv;
        ShowCapture::set_voltage_offset(v_offset);
    }

    pub fn volt_trigger_redraw(on: bool) {
        DSODisplay::draw_trigger(DSOCapture::get_trigger_mode_as_text(), on);
    }

    pub fn volt_trigger_incdec(inc: i32) {
        let mod_val = 1 + (TriggerMode::Run as i32);
        let cur = DSOCapture::get_trigger_mode() as i32;
        let next = (cur + inc).rem_euclid(mod_val);
        let mode = match next {
            0 => TriggerMode::Rising,
            1 => TriggerMode::Falling,
            2 => TriggerMode::Both,
            _ => TriggerMode::Run,
        };
        DSOCapture::stop_capture();
        DSOCapture::set_trigger_mode(mode);
        DSOCapture::start_capture(240);
    }

    pub fn volt_trigger_value_redraw(on: bool) {
        let conv = DSOCapture::get_volt_to_pix();
        let v = DSOCapture::get_trigger_voltage();
        let vdisplay = v + ShowCapture::get_voltage_offset();
        DSODisplay::draw_voltage_trigger(on, (vdisplay * conv) as i32);
        DSODisplay::print_trigger_value(v, on);
    }

    pub fn volt_trigger_value_incdec(inc: i32) {
        let conv = DSOCapture::get_volt_to_pix();
        let mut v = DSOCapture::get_trigger_voltage();
        v += (inc as f32) / conv;
        DSOCapture::set_trigger_voltage(v);
    }

    pub fn time_redraw(on: bool) {
        DSODisplay::draw_time(DSOCapture::get_time_base_as_text(), on);
    }

    pub fn time_incdec(inc: i32) {
        let mod_val = 1 + (TimeBase::MAX as i32);
        let cur = DSOCapture::get_time_base() as i32;
        let next = (cur + inc).rem_euclid(mod_val);
        if let Some(tb) = TimeBase::from_i32(next) {
            DSOCapture::stop_capture();
            DSOCapture::set_time_base(tb);
            DSOCapture::start_capture(240);
        }
    }

    pub fn arming_redraw(on: bool) {
        let txt = match DsoCaptureState::get_arming_mode() {
            ArmingMode::Single => c"Single".as_ptr().cast::<u8>(),
            ArmingMode::Multi => c"Multi".as_ptr().cast::<u8>(),
            ArmingMode::Invalid => c"???".as_ptr().cast::<u8>(),
        };
        DSODisplay::draw_arming(txt, on);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_menu_redraw(on: bool) {
    UiFunctions::volt_menu_redraw(on);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_menu_incdec(inc: i32) {
    UiFunctions::volt_menu_incdec(inc);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_offset_redraw(on: bool) {
    UiFunctions::volt_offset_redraw(on);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_offset_incdec(inc: i32) {
    UiFunctions::volt_offset_incdec(inc);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_trigger_redraw(on: bool) {
    UiFunctions::volt_trigger_redraw(on);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_trigger_incdec(inc: i32) {
    UiFunctions::volt_trigger_incdec(inc);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_trigger_value_redraw(on: bool) {
    UiFunctions::volt_trigger_value_redraw(on);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_volt_trigger_value_incdec(inc: i32) {
    UiFunctions::volt_trigger_value_incdec(inc);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_time_redraw(on: bool) {
    UiFunctions::time_redraw(on);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_time_incdec(inc: i32) {
    UiFunctions::time_incdec(inc);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_arming_redraw(on: bool) {
    UiFunctions::arming_redraw(on);
}
