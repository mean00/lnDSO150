//! PC simulator stubs for `auto_setup` and `setting_menu`.

use crate::dso_capture::{DSOCapture, TimeBase, TriggerMode, VoltageRange};
use crate::show_capture::ShowCapture;

pub fn run_auto_setup() {
    DSOCapture::set_voltage_range(VoltageRange::V1);
    DSOCapture::set_time_base(TimeBase::Ms1);
    DSOCapture::set_trigger_mode(TriggerMode::Rising);
    DSOCapture::set_trigger_voltage(0.0);
    ShowCapture::set_voltage_offset(0.0);
}
