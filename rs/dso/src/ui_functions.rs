//! Full Rust implementation of `dso_uiFunctions.cpp` (`UiFunctions` + `ui::initUiEvent` / `ui::processUiEvent`).

use crate::auto_setup::run_auto_setup;
use crate::capture_state::{ArmingMode, DsoCaptureState};
use crate::dso_capture::{DISPLAY_WAVEFORM_SAMPLES, DSOCapture};
use crate::dso_control::{DsoButton, DsoControl, EVENT_LONG_PRESS, EVENT_SHORT_PRESS};
use crate::dso_display::{DSODisplay, fmt_float_02_2};
use crate::dso_display_const::{
    DSO_WAVEFORM_HEIGHT, SCALE_STEP, WAVE_W_FULL, WAVE_W_STATS, WAVE_W_TILE,
};
use crate::main_loop::MainLoop;
use crate::setting_menu::SettingMenu;
use crate::show_capture::ShowCapture;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TileMode {
    None,
    Stats,
    VoltOffset,
    Trigger(usize),
}

impl TileMode {
    fn wave_width(self) -> usize {
        match self {
            Self::None => WAVE_W_FULL,
            Self::Stats => WAVE_W_STATS,
            Self::VoltOffset | Self::Trigger(_) => WAVE_W_TILE,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RotaryTarget {
    VoltRange,
    VoltOffset,
    TimeBase,
    TrigMode,
    TrigLevel,
    TrigArming,
}

impl RotaryTarget {
    fn from_trig_row(row: usize) -> Self {
        match row {
            0 => Self::TrigMode,
            1 => Self::TrigLevel,
            _ => Self::TrigArming,
        }
    }

    fn incdec(self, inc: i32) {
        match self {
            Self::VoltRange => UiFunctions::volt_menu_incdec(inc),
            Self::VoltOffset => UiFunctions::volt_offset_incdec(inc),
            Self::TimeBase => UiFunctions::time_incdec(inc),
            Self::TrigMode => UiFunctions::volt_trigger_incdec(inc),
            Self::TrigLevel => UiFunctions::volt_trigger_value_incdec(inc),
            Self::TrigArming => UiFunctions::arming_incdec(inc),
        }
    }
}

static ACTIVE_TILE: rust_esprit::ConstSingleton<TileMode> =
    rust_esprit::ConstSingleton::new(TileMode::None);
static ROTARY_TARGET: rust_esprit::ConstSingleton<RotaryTarget> =
    rust_esprit::ConstSingleton::new(RotaryTarget::VoltRange);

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
    pub fn is_stats_tile_open() -> bool {
        ACTIVE_TILE.with(|t| *t == TileMode::Stats)
    }

    fn arming_text() -> &'static str {
        match DsoCaptureState::get_arming_mode() {
            ArmingMode::Single => "Sing",
            ArmingMode::Multi => "Mult",
            ArmingMode::Invalid => "???",
        }
    }

    fn redraw_active_tile(redraw_frame: bool) {
        let tile = ACTIVE_TILE.with(|t| *t);
        match tile {
            TileMode::None => {}
            TileMode::Stats => {
                let (mn, mx, fq) = ShowCapture::get_last_stats();
                DSODisplay::draw_stats_tile(mn, mx, fq, redraw_frame);
            }
            TileMode::VoltOffset => {
                DSODisplay::draw_offset_tile(ShowCapture::get_voltage_offset());
            }
            TileMode::Trigger(row) => {
                DSODisplay::draw_trigger_tile(
                    DSOCapture::get_trigger_mode_as_text(),
                    DSOCapture::get_trigger_voltage(),
                    Self::arming_text(),
                    row,
                );
            }
        }
    }

    fn redraw_bottom_pills() {
        let target = ROTARY_TARGET.with(|r| *r);
        let tile = ACTIVE_TILE.with(|t| *t);
        let volt_on = matches!(target, RotaryTarget::VoltRange | RotaryTarget::VoltOffset)
            || tile == TileMode::VoltOffset;
        let time_on = target == RotaryTarget::TimeBase;
        let trig_on = matches!(
            target,
            RotaryTarget::TrigMode | RotaryTarget::TrigLevel | RotaryTarget::TrigArming
        ) || matches!(tile, TileMode::Trigger(_));
        Self::volt_menu_redraw(volt_on);
        Self::time_redraw(time_on);
        Self::volt_trigger_redraw(trig_on);
        DSODisplay::draw_stats_pill(tile == TileMode::Stats);
        Self::draw_marker_pill();
    }

    fn set_tile(next_tile: TileMode) {
        let prev_tile = ACTIVE_TILE.with(|t| {
            let old = *t;
            *t = next_tile;
            old
        });
        let prev_w = prev_tile.wave_width();
        let next_w = next_tile.wave_width();

        if matches!(prev_tile, TileMode::Trigger(1)) && !matches!(next_tile, TileMode::Trigger(1)) {
            Self::volt_trigger_value_redraw(false);
        }

        if prev_w != next_w {
            DSODisplay::set_wave_width(next_w);
            DSODisplay::redraw_full_waveform_bg();
            ShowCapture::invalidate_status_badge();
            ShowCapture::redraw_cached();
        }
        Self::redraw_active_tile(true);
        if matches!(next_tile, TileMode::Trigger(1)) {
            Self::volt_trigger_value_redraw(true);
        }
    }

    pub fn volt_menu_redraw(on: bool) {
        DSODisplay::draw_volt(DSOCapture::get_voltage_range_as_text(), on);
    }

    pub fn volt_menu_incdec(inc: i32) {
        let next = DSOCapture::get_voltage_range().step_capture(inc);
        DSOCapture::set_voltage_range(next);
    }

    pub fn volt_offset_redraw(_on: bool) {
        if ACTIVE_TILE.with(|t| *t == TileMode::VoltOffset) {
            Self::redraw_active_tile(false);
        }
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
        DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
    }

    pub fn volt_trigger_value_redraw(on: bool) {
        let conv = DSOCapture::get_volt_to_pix();
        let v = DSOCapture::get_trigger_voltage();
        let vdisplay = v + ShowCapture::get_voltage_offset();
        DSODisplay::draw_voltage_trigger(on, (vdisplay * conv) as i32);
        if matches!(ACTIVE_TILE.with(|t| *t), TileMode::Trigger(_)) {
            Self::redraw_active_tile(false);
        }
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
            DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
        }
    }

    pub fn time_redraw(on: bool) {
        DSODisplay::draw_time(DSOCapture::get_time_base_as_text(), on);
    }

    pub fn time_incdec(inc: i32) {
        let tb = DSOCapture::get_time_base().step(inc);
        DSOCapture::stop_capture();
        DSOCapture::set_time_base(tb);
        DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
    }

    pub fn arming_redraw(_on: bool) {
        if matches!(ACTIVE_TILE.with(|t| *t), TileMode::Trigger(_)) {
            Self::redraw_active_tile(false);
        }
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
        let is_trig_v = matches!(ACTIVE_TILE.with(|t| *t), TileMode::Trigger(1));
        if is_trig_v {
            Self::volt_trigger_value_redraw(true);
        }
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
        let tile = ACTIVE_TILE.with(|t| *t);
        DSODisplay::set_wave_width(tile.wave_width());
        Self::redraw_bottom_pills();
        Self::redraw_active_tile(true);
        if matches!(tile, TileMode::Trigger(1)) {
            Self::volt_trigger_value_redraw(true);
        }
        Self::redraw_markers_overlay();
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
                                let tile = ACTIVE_TILE.with(|t| *t);
                                let next_tile = if tile == TileMode::Stats {
                                    TileMode::None
                                } else {
                                    TileMode::Stats
                                };
                                // If returning from Trigger/VoltOffset tile, restore VoltRange on rotary
                                if matches!(tile, TileMode::Trigger(_) | TileMode::VoltOffset) {
                                    ROTARY_TARGET.with(|r| *r = RotaryTarget::VoltRange);
                                }
                                Self::set_tile(next_tile);
                                Self::redraw_bottom_pills();
                            }
                        }
                        continue;
                    }

                    if marker_mode != MarkerMode::Off {
                        Self::exit_markers_if_active();
                    }

                    let tile = ACTIVE_TILE.with(|t| *t);
                    let target = ROTARY_TARGET.with(|r| *r);
                    match key {
                        DsoButton::Voltage => {
                            if tile == TileMode::VoltOffset {
                                ROTARY_TARGET.with(|r| *r = RotaryTarget::VoltRange);
                                Self::set_tile(TileMode::None);
                            } else if tile == TileMode::None && target == RotaryTarget::VoltRange {
                                ROTARY_TARGET.with(|r| *r = RotaryTarget::VoltOffset);
                                Self::set_tile(TileMode::VoltOffset);
                            } else {
                                ROTARY_TARGET.with(|r| *r = RotaryTarget::VoltRange);
                                Self::set_tile(TileMode::None);
                            }
                        }
                        DsoButton::Time => {
                            ROTARY_TARGET.with(|r| *r = RotaryTarget::TimeBase);
                            Self::set_tile(TileMode::None);
                        }
                        DsoButton::Trigger => {
                            if let TileMode::Trigger(row) = tile {
                                if row + 1 < 3 {
                                    let next_row = row + 1;
                                    ROTARY_TARGET
                                        .with(|r| *r = RotaryTarget::from_trig_row(next_row));
                                    Self::set_tile(TileMode::Trigger(next_row));
                                } else {
                                    ROTARY_TARGET.with(|r| *r = RotaryTarget::VoltRange);
                                    Self::set_tile(TileMode::None);
                                }
                            } else {
                                ROTARY_TARGET.with(|r| *r = RotaryTarget::TrigMode);
                                Self::set_tile(TileMode::Trigger(0));
                            }
                        }
                        _ => {}
                    }
                    Self::redraw_bottom_pills();
                }
                EVENT_LONG_PRESS => match key {
                    DsoButton::Rotary => {
                        Self::exit_markers_if_active();
                        DSOCapture::stop_capture();
                        SettingMenu::run();
                        ACTIVE_TILE.with(|t| *t = TileMode::None);
                        ROTARY_TARGET.with(|r| *r = RotaryTarget::VoltRange);
                        DSODisplay::set_wave_width(WAVE_W_FULL);
                        MainLoop::redraw_everything();
                        Self::init_ui_event();
                        DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
                    }
                    DsoButton::Voltage => {
                        Self::exit_markers_if_active();
                        DSOCapture::stop_capture();
                        run_auto_setup();
                        ACTIVE_TILE.with(|t| *t = TileMode::None);
                        ROTARY_TARGET.with(|r| *r = RotaryTarget::VoltRange);
                        DSODisplay::set_wave_width(WAVE_W_FULL);
                        MainLoop::redraw_everything();
                        Self::init_ui_event();
                        DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
                    }
                    DsoButton::Time => {
                        Self::volt_trigger_value_redraw(false);
                        ShowCapture::set_voltage_offset(0.0);
                        Self::redraw_active_tile(false);
                        if matches!(ACTIVE_TILE.with(|t| *t), TileMode::Trigger(1)) {
                            Self::volt_trigger_value_redraw(true);
                        }
                    }
                    DsoButton::Trigger => {
                        let is_trig_v = matches!(ACTIVE_TILE.with(|t| *t), TileMode::Trigger(1));
                        Self::volt_trigger_value_redraw(false);
                        let mid = ShowCapture::get_last_v_mid();
                        DSOCapture::stop_capture();
                        DSOCapture::set_trigger_voltage(mid);
                        DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
                        Self::volt_trigger_value_redraw(is_trig_v);
                    }
                    DsoButton::Ok => {
                        let mode = MARKERS.with(|m| m.mode);
                        if mode == MarkerMode::Off {
                            Self::set_tile(TileMode::None);
                            MARKERS.with(|m| m.mode = MarkerMode::Time);
                            Self::redraw_markers_overlay();
                            Self::redraw_bottom_pills();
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
                        let next = (m.t_px[idx] as i32 + step).clamp(4, (WAVE_W_FULL - 4) as i32);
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
            } else {
                let target = ROTARY_TARGET.with(|r| *r);
                target.incdec(incdec);
                Self::redraw_bottom_pills();
                Self::redraw_active_tile(false);
                if target == RotaryTarget::TrigLevel {
                    Self::volt_trigger_value_redraw(true);
                }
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
