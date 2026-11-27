//! Full Rust implementation of `dso_uiFunctions.cpp` (`UiFunctions` + `ui::initUiEvent` / `ui::processUiEvent`).

use crate::auto_setup::run_auto_setup;
use crate::capture_state::{ArmingMode, DsoCaptureState};
use crate::dso_capture::DSOCapture;
use crate::dso_control::{
    DsoButton, DsoControl, EVENT_LONG_PRESS, EVENT_SHORT_PRESS,
};
use crate::dso_display::DSODisplay;
use crate::main_loop::MainLoop;
use crate::setting_menu::SettingMenu;
use crate::show_capture::ShowCapture;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveMenu {
    VoltRange,
    VoltOffset,
    Time,
    TriggerMode,
    TriggerValue,
    Arming,
}

impl ActiveMenu {
    fn my_key(self) -> DsoButton {
        match self {
            Self::VoltRange | Self::VoltOffset => DsoButton::Voltage,
            Self::Time => DsoButton::Time,
            Self::TriggerMode | Self::TriggerValue => DsoButton::Trigger,
            Self::Arming => DsoButton::Ok,
        }
    }

    fn toggle_next(self) -> Option<Self> {
        match self {
            Self::VoltRange => Some(Self::VoltOffset),
            Self::VoltOffset => Some(Self::VoltRange),
            Self::TriggerMode => Some(Self::TriggerValue),
            Self::TriggerValue => Some(Self::TriggerMode),
            Self::Time | Self::Arming => None,
        }
    }

    fn top_for_button(btn: DsoButton) -> Option<Self> {
        match btn {
            DsoButton::Voltage => Some(Self::VoltRange),
            DsoButton::Time => Some(Self::Time),
            DsoButton::Trigger => Some(Self::TriggerMode),
            DsoButton::Ok => Some(Self::Arming),
            DsoButton::Up | DsoButton::Down | DsoButton::Rotary => None,
        }
    }

    fn redraw(self, on: bool) {
        match self {
            Self::VoltRange => UiFunctions::volt_menu_redraw(on),
            Self::VoltOffset => UiFunctions::volt_offset_redraw(on),
            Self::Time => UiFunctions::time_redraw(on),
            Self::TriggerMode => UiFunctions::volt_trigger_redraw(on),
            Self::TriggerValue => UiFunctions::volt_trigger_value_redraw(on),
            Self::Arming => UiFunctions::arming_redraw(on),
        }
    }

    fn incdec(self, inc: i32) {
        match self {
            Self::VoltRange => UiFunctions::volt_menu_incdec(inc),
            Self::VoltOffset => UiFunctions::volt_offset_incdec(inc),
            Self::Time => UiFunctions::time_incdec(inc),
            Self::TriggerMode => UiFunctions::volt_trigger_incdec(inc),
            Self::TriggerValue => UiFunctions::volt_trigger_value_incdec(inc),
            Self::Arming => UiFunctions::arming_incdec(inc),
        }
    }
}

static mut CURRENT_MENU: Option<ActiveMenu> = None;

pub struct UiFunctions;

impl UiFunctions {
    pub fn volt_menu_redraw(on: bool) {
        DSODisplay::draw_volt(DSOCapture::get_voltage_range_as_text(), on);
    }

    pub fn volt_menu_incdec(inc: i32) {
        let next = DSOCapture::get_voltage_range().step_capture(inc);
        DSOCapture::set_voltage_range(next);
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
        let mode = DSOCapture::get_trigger_mode().step(inc);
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
        if inc != 0 {
            let conv = DSOCapture::get_volt_to_pix();
            let mut v = DSOCapture::get_trigger_voltage();
            let vdisplay = v + ShowCapture::get_voltage_offset();
            DSODisplay::draw_voltage_trigger(false, (vdisplay * conv) as i32);
            v += (inc as f32) / conv;

            DSOCapture::stop_capture();
            DSOCapture::set_trigger_voltage(v);
            DSOCapture::start_capture(240);
        }
    }

    pub fn time_redraw(on: bool) {
        DSODisplay::draw_time(DSOCapture::get_time_base_as_text(), on);
    }

    pub fn time_incdec(inc: i32) {
        let tb = DSOCapture::get_time_base().step(inc);
        DSOCapture::stop_capture();
        DSOCapture::set_time_base(tb);
        DSOCapture::start_capture(240);
    }

    pub fn arming_redraw(on: bool) {
        let txt = match DsoCaptureState::get_arming_mode() {
            ArmingMode::Single => "Sing",
            ArmingMode::Multi => "Multi",
            ArmingMode::Invalid => "???",
        };
        crate::dso_tft::with_rust_tft(|tft| {
            crate::dso_display::DsoDisplayNative::new(tft).draw_arming(txt, on);
        });
    }

    pub fn arming_incdec(inc: i32) {
        DsoCaptureState::stop_capture();
        let cur = DsoCaptureState::get_arming_mode() as i32;
        let next = match (cur + inc).rem_euclid(2) {
            0 => ArmingMode::Single,
            _ => ArmingMode::Multi,
        };
        DsoCaptureState::set_arming_mode(next);
        DsoCaptureState::start_capture();
    }

    pub fn init_ui_event() {
        Self::volt_menu_redraw(false);
        Self::time_redraw(false);
        Self::volt_trigger_redraw(false);
        Self::arming_redraw(false);
        Self::volt_trigger_value_redraw(false);
        Self::volt_offset_redraw(false);
    }

    pub fn process_ui_event() {
        loop {
            let ev = DsoControl::get_q_button_event();
            if ev == 0 {
                break;
            }
            let kind = ev >> 16;
            let key_idx = (ev & 0xFFFF) as usize;
            let Some(key) = DsoButton::from_index(key_idx) else {
                continue;
            };

            match kind {
                EVENT_SHORT_PRESS => {
                    if key == DsoButton::Rotary {
                        DsoCaptureState::user_press();
                        return;
                    }

                    let cur = unsafe { *(&raw const CURRENT_MENU) };
                    if let Some(menu) = cur {
                        if menu.my_key() == key {
                            menu.redraw(false);
                            let next = menu.toggle_next();
                            unsafe {
                                *(&raw mut CURRENT_MENU) = next;
                            }
                            if let Some(m) = next {
                                m.redraw(true);
                            }
                            continue;
                        }
                        menu.redraw(false);
                    }

                    let next = ActiveMenu::top_for_button(key);
                    unsafe {
                        *(&raw mut CURRENT_MENU) = next;
                    }
                    if let Some(m) = next {
                        m.redraw(true);
                    }
                }
                EVENT_LONG_PRESS => match key {
                    DsoButton::Rotary => {
                        DSOCapture::stop_capture();
                        SettingMenu::run();
                        MainLoop::redraw_everything();
                        unsafe {
                            *(&raw mut CURRENT_MENU) = None;
                        }
                        Self::init_ui_event();
                        DSOCapture::start_capture(240);
                    }
                    DsoButton::Voltage => {
                        DSOCapture::stop_capture();
                        run_auto_setup();
                        MainLoop::redraw_everything();
                        unsafe {
                            *(&raw mut CURRENT_MENU) = None;
                        }
                        Self::init_ui_event();
                        DSOCapture::start_capture(240);
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        let incdec = DsoControl::get_rotary_value();
        if incdec != 0 {
            if let Some(menu) = unsafe { *(&raw const CURRENT_MENU) } {
                menu.incdec(incdec);
                menu.redraw(true);
            }
        }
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
