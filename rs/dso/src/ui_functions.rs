//! Full Rust implementation of `dso_uiFunctions.cpp` (`UiFunctions` + `ui::initUiEvent` / `ui::processUiEvent`).

use crate::auto_setup::run_auto_setup;
use crate::capture_state::{ArmingMode, DsoCaptureState};
use crate::dso_capture::DSOCapture;
use crate::dso_control::{DsoButton, DsoControl, EVENT_LONG_PRESS, EVENT_SHORT_PRESS};
use crate::dso_display::{DSODisplay, fmt_float_02_2};
use crate::dso_display_const::{DSO_WAVEFORM_HEIGHT, DSO_WAVEFORM_WIDTH, SCALE_STEP};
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

static CURRENT_MENU: rust_esprit::ConstSingleton<Option<ActiveMenu>> =
    rust_esprit::ConstSingleton::new(Some(ActiveMenu::VoltRange));

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkerMode {
    Off,
    Time,
    Volt,
}

struct MarkerState {
    mode: MarkerMode,
    active_idx: usize,
    t_px: [usize; 2],
    v_px: [usize; 2],
}

impl MarkerState {
    const fn new() -> Self {
        Self {
            mode: MarkerMode::Off,
            active_idx: 0,
            t_px: [60, 160],
            v_px: [60, 140],
        }
    }
}

static MARKERS: rust_esprit::ConstSingleton<MarkerState> =
    rust_esprit::ConstSingleton::new(MarkerState::new());

fn push_bytes(dst: &mut [u8], pos: &mut usize, src: &[u8]) {
    for &b in src {
        if *pos < dst.len() {
            dst[*pos] = b;
            *pos += 1;
        }
    }
}

fn fmt_time_delta(dt_us: f32, out: &mut [u8; 32]) -> &str {
    let mut pos = 0usize;
    let mut tmp = [0u8; 24];
    push_bytes(out, &mut pos, b"dT:");
    if dt_us < 0.5 {
        push_bytes(out, &mut pos, b"0us");
        return core::str::from_utf8(&out[..pos]).unwrap_or("");
    }
    if dt_us < 1000.0 {
        let s = fmt_float_02_2(dt_us, 1, "us", &mut tmp);
        push_bytes(out, &mut pos, s.as_bytes());
    } else {
        let s = fmt_float_02_2(dt_us / 1000.0, 2, "ms", &mut tmp);
        push_bytes(out, &mut pos, s.as_bytes());
    }
    let hz = 1_000_000.0 / dt_us;
    push_bytes(out, &mut pos, b"/");
    if hz >= 1000.0 {
        let s = fmt_float_02_2(hz / 1000.0, 2, "kHz", &mut tmp);
        push_bytes(out, &mut pos, s.as_bytes());
    } else {
        let s = fmt_float_02_2(hz, 1, "Hz", &mut tmp);
        push_bytes(out, &mut pos, s.as_bytes());
    }
    core::str::from_utf8(&out[..pos]).unwrap_or("")
}

fn fmt_volt_delta(v1_rel: usize, v2_rel: usize, out: &mut [u8; 32]) -> &str {
    let conv = DSOCapture::get_volt_to_pix().max(0.001);
    let dv = (v2_rel.abs_diff(v1_rel) as f32) / conv;

    let mut pos = 0usize;
    let mut tmp = [0u8; 24];
    push_bytes(out, &mut pos, b"dV: ");
    push_bytes(out, &mut pos, fmt_float_02_2(dv, 2, "V", &mut tmp).as_bytes());
    core::str::from_utf8(&out[..pos]).unwrap_or("")
}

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
            ArmingMode::Multi => "Mult",
            ArmingMode::Invalid => "???",
        };
        //crate::dso_tft::with_rust_tft(|tft| {
        crate::dso_display::DSODisplay::draw_arming(txt, on);
        //});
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

    pub fn redraw_markers_overlay() {
        Self::redraw_markers_overlay_impl(false);
    }

    pub fn redraw_markers_overlay_after_wave() {
        Self::redraw_markers_overlay_impl(true);
    }

    fn redraw_markers_overlay_impl(after_wave: bool) {
        MARKERS.with(|m| match m.mode {
            MarkerMode::Off => {}
            MarkerMode::Time => {
                let dt_us = (m.t_px[1].abs_diff(m.t_px[0]) as f32)
                    * DSOCapture::get_time_base().us_per_div()
                    / (SCALE_STEP as f32);
                let mut buf = [0u8; 32];
                let txt = fmt_time_delta(dt_us, &mut buf);
                DSODisplay::draw_time_cursors(m.t_px[0], m.t_px[1], m.active_idx, txt, after_wave);
            }
            MarkerMode::Volt => {
                let mut buf = [0u8; 32];
                let txt = fmt_volt_delta(m.v_px[0], m.v_px[1], &mut buf);
                DSODisplay::draw_volt_cursors(m.v_px[0], m.v_px[1], m.active_idx, txt, after_wave);
            }
        });
    }

    fn draw_marker_pill() {
        MARKERS.with(|m| {
            let lbl = match (m.mode, m.active_idx) {
                (MarkerMode::Time, 0) => "T1",
                (MarkerMode::Time, _) => "T2",
                (MarkerMode::Volt, 0) => "V1",
                (MarkerMode::Volt, _) => "V2",
                (MarkerMode::Off, _) => return,
            };
            DSODisplay::draw_cursor_pill(lbl);
        });
    }

    fn redraw_waveform_and_trig() {
        DSODisplay::redraw_full_waveform_bg();
        ShowCapture::redraw_cached();
        let is_trig_v = CURRENT_MENU.with(|m| *m == Some(ActiveMenu::TriggerValue));
        Self::volt_trigger_value_redraw(is_trig_v);
    }

    fn exit_markers_if_active() {
        let prev = MARKERS.with(|m| {
            let old = m.mode;
            m.mode = MarkerMode::Off;
            old
        });
        if prev != MarkerMode::Off {
            DSODisplay::invalidate_marker_cache();
            MainLoop::redraw_everything();
            ShowCapture::invalidate_status_badge();
            ShowCapture::redraw_cached();
            Self::init_ui_event();
        }
    }

    pub fn init_ui_event() {
        let cur = CURRENT_MENU.with(|m| *m);
        Self::volt_menu_redraw(cur == Some(ActiveMenu::VoltRange));
        Self::time_redraw(cur == Some(ActiveMenu::Time));
        Self::volt_trigger_redraw(cur == Some(ActiveMenu::TriggerMode));
        Self::arming_redraw(cur == Some(ActiveMenu::Arming));
        Self::volt_trigger_value_redraw(cur == Some(ActiveMenu::TriggerValue));
        Self::volt_offset_redraw(cur == Some(ActiveMenu::VoltOffset));
        Self::redraw_markers_overlay();
        Self::draw_marker_pill();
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
                    let marker_mode = MARKERS.with(|m| m.mode);
                    if key == DsoButton::Rotary {
                        if marker_mode != MarkerMode::Off {
                            MARKERS.with(|m| m.active_idx = 1 - m.active_idx);
                            Self::redraw_markers_overlay();
                            Self::draw_marker_pill();
                        } else {
                            DsoCaptureState::user_press();
                        }
                        continue;
                    }

                    if key == DsoButton::Ok {
                        match marker_mode {
                            MarkerMode::Time => {
                                MARKERS.with(|m| m.mode = MarkerMode::Volt);
                                Self::redraw_waveform_and_trig();
                                Self::redraw_markers_overlay();
                                Self::draw_marker_pill();
                            }
                            MarkerMode::Volt => {
                                MARKERS.with(|m| m.mode = MarkerMode::Time);
                                Self::redraw_waveform_and_trig();
                                Self::redraw_markers_overlay();
                                Self::draw_marker_pill();
                            }
                            MarkerMode::Off => {
                                // Direct toggle Multi <-> Single
                                Self::arming_incdec(1);
                                let is_arm = CURRENT_MENU.with(|m| *m == Some(ActiveMenu::Arming));
                                Self::arming_redraw(is_arm);
                            }
                        }
                        continue;
                    }

                    if marker_mode != MarkerMode::Off {
                        Self::exit_markers_if_active();
                    }

                    let cur = CURRENT_MENU.with(|m| *m);
                    if let Some(menu) = cur {
                        if menu.my_key() == key {
                            menu.redraw(false);
                            let next = menu.toggle_next().or_else(|| ActiveMenu::top_for_button(key));
                            CURRENT_MENU.with(|m| *m = next);
                            if let Some(m) = next {
                                m.redraw(true);
                            }
                            continue;
                        }
                        menu.redraw(false);
                    }

                    let next = ActiveMenu::top_for_button(key);
                    CURRENT_MENU.with(|m| *m = next);
                    if let Some(m) = next {
                        m.redraw(true);
                    }
                }
                EVENT_LONG_PRESS => match key {
                    DsoButton::Rotary => {
                        Self::exit_markers_if_active();
                        DSOCapture::stop_capture();
                        SettingMenu::run();
                        MainLoop::redraw_everything();
                        CURRENT_MENU.with(|m| *m = Some(ActiveMenu::VoltRange));
                        Self::init_ui_event();
                        DSOCapture::start_capture(240);
                    }
                    DsoButton::Voltage => {
                        Self::exit_markers_if_active();
                        DSOCapture::stop_capture();
                        run_auto_setup();
                        MainLoop::redraw_everything();
                        CURRENT_MENU.with(|m| *m = Some(ActiveMenu::VoltRange));
                        Self::init_ui_event();
                        DSOCapture::start_capture(240);
                    }
                    DsoButton::Time => {
                        Self::volt_trigger_value_redraw(false);
                        ShowCapture::set_voltage_offset(0.0);
                        let is_ofs = CURRENT_MENU.with(|m| *m == Some(ActiveMenu::VoltOffset));
                        Self::volt_offset_redraw(is_ofs);
                        let is_trig_v = CURRENT_MENU.with(|m| *m == Some(ActiveMenu::TriggerValue));
                        Self::volt_trigger_value_redraw(is_trig_v);
                    }
                    DsoButton::Trigger => {
                        let is_trig_v = CURRENT_MENU.with(|m| *m == Some(ActiveMenu::TriggerValue));
                        Self::volt_trigger_value_redraw(false);
                        let mid = ShowCapture::get_last_v_mid();
                        DSOCapture::stop_capture();
                        DSOCapture::set_trigger_voltage(mid);
                        DSOCapture::start_capture(240);
                        Self::volt_trigger_value_redraw(is_trig_v);
                    }
                    DsoButton::Ok => {
                        let mode = MARKERS.with(|m| m.mode);
                        if mode == MarkerMode::Off {
                            MARKERS.with(|m| m.mode = MarkerMode::Time);
                            Self::redraw_markers_overlay();
                            Self::draw_marker_pill();
                        } else {
                            Self::exit_markers_if_active();
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        let incdec = DsoControl::get_rotary_value();
        if incdec != 0 {
            let marker_mode = MARKERS.with(|m| m.mode);
            if marker_mode != MarkerMode::Off {
                let step = if incdec.abs() >= 2 { incdec * 3 } else { incdec };
                MARKERS.with(|m| match m.mode {
                    MarkerMode::Time => {
                        let idx = m.active_idx;
                        let next = (m.t_px[idx] as i32 + step).clamp(4, (DSO_WAVEFORM_WIDTH - 4) as i32);
                        m.t_px[idx] = next as usize;
                    }
                    MarkerMode::Volt => {
                        let idx = m.active_idx;
                        let next = (m.v_px[idx] as i32 - step).clamp(18, (DSO_WAVEFORM_HEIGHT - 22) as i32);
                        m.v_px[idx] = next as usize;
                    }
                    MarkerMode::Off => {}
                });
                Self::redraw_markers_overlay();
            } else if let Some(menu) = CURRENT_MENU.with(|m| *m) {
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
