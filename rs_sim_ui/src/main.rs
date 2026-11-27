//! PC UI simulator for lnDSO150 reusing the firmware `dso` UI/display modules.
//!
//! Keyboard & mouse mapping:
//! - Left / Right       : Rotary encoder (-1 / +1)
//! - Space              : Rotary encoder press (Run/Stop or Single re-arm)
//! - 1 / KP1 / F1       : Voltage button (V/div <-> Offset)
//! - 2 / KP2 / F2       : Time button (Timebase)
//! - 3 / KP3 / F3       : Trigger button (Trigger mode <-> Trigger level)
//! - 4 / KP4 / F4       : OK button (Single / Multi arming)
//! - 5 / KP5 / F5 / C   : Toggle Coupling (AC / DC / GND)
//! - Mouse left-click   : Click any bottom-bar button directly
//! - A                  : Long-press Voltage (Auto Setup)
//! - Escape             : Quit

use macroquad::prelude::*;

pub mod auto_setup;
pub mod capture_state;
pub mod dso_capture;
pub mod dso_control;
pub mod dso_display;
pub mod dso_gfx;
pub mod dso_tft;
pub mod fonts;
pub mod main_loop;
pub mod setting_menu;
pub mod show_capture;
pub mod ui_functions;

use crate::dso_capture::{CaptureState, DSOCapture, TimeBase, TriggerMode, VoltageRange};
use crate::dso_control::{
    DsoButton, DsoControl, DsoCoupling, EVENT_LONG_PRESS, EVENT_SHORT_PRESS,
};
use crate::dso_display::DSODisplay;
use crate::dso_tft::{LCD_H, LCD_W, copy_fb_rgba, init_sim_tft};
use crate::main_loop::MainLoop;
use crate::show_capture::ShowCapture;
use crate::ui_functions::UiFunctions;

fn poll_pc_keys() -> (bool, bool) {
    let mut ui_event = false;
    let mut coupling_changed = false;

    if is_key_pressed(KeyCode::Left) {
        DsoControl::push_rotary(-1);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::Right) {
        DsoControl::push_rotary(1);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::Space) {
        DsoControl::push_button_event(DsoButton::Rotary, EVENT_SHORT_PRESS);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::Key1)
        || is_key_pressed(KeyCode::Kp1)
        || is_key_pressed(KeyCode::F1)
    {
        DsoControl::push_button_event(DsoButton::Voltage, EVENT_SHORT_PRESS);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::Key2)
        || is_key_pressed(KeyCode::Kp2)
        || is_key_pressed(KeyCode::F2)
    {
        DsoControl::push_button_event(DsoButton::Time, EVENT_SHORT_PRESS);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::Key3)
        || is_key_pressed(KeyCode::Kp3)
        || is_key_pressed(KeyCode::F3)
    {
        DsoControl::push_button_event(DsoButton::Trigger, EVENT_SHORT_PRESS);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::Key4)
        || is_key_pressed(KeyCode::Kp4)
        || is_key_pressed(KeyCode::F4)
    {
        DsoControl::push_button_event(DsoButton::Ok, EVENT_SHORT_PRESS);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::A) {
        DsoControl::push_button_event(DsoButton::Voltage, EVENT_LONG_PRESS);
        ui_event = true;
    }
    if is_key_pressed(KeyCode::Key5)
        || is_key_pressed(KeyCode::Kp5)
        || is_key_pressed(KeyCode::F5)
        || is_key_pressed(KeyCode::C)
    {
        DsoControl::toggle_coupling();
        coupling_changed = true;
    }

    // Also handle layout-independent character input (e.g. shifted/unshifted '1'..'5' or AZERTY top row)
    while let Some(ch) = get_char_pressed() {
        match ch {
            '1' | '&' => {
                DsoControl::push_button_event(DsoButton::Voltage, EVENT_SHORT_PRESS);
                ui_event = true;
            }
            '2' | 'é' => {
                DsoControl::push_button_event(DsoButton::Time, EVENT_SHORT_PRESS);
                ui_event = true;
            }
            '3' | '"' => {
                DsoControl::push_button_event(DsoButton::Trigger, EVENT_SHORT_PRESS);
                ui_event = true;
            }
            '4' | '\'' => {
                DsoControl::push_button_event(DsoButton::Ok, EVENT_SHORT_PRESS);
                ui_event = true;
            }
            '5' | '(' => {
                DsoControl::toggle_coupling();
                coupling_changed = true;
            }
            _ => {}
        }
    }

    // Mouse click on bottom-bar buttons (y = 220..240 in 320x240 logical coords, scaled 2x)
    if is_mouse_button_pressed(MouseButton::Left) {
        let (mx, my) = mouse_position();
        let lx = (mx / 2.0) as usize;
        let ly = (my / 2.0) as usize;
        if ly >= 220 && ly < LCD_H && lx < LCD_W {
            match lx / 68 {
                0 => {
                    DsoControl::push_button_event(DsoButton::Voltage, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                1 => {
                    DsoControl::push_button_event(DsoButton::Time, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                2 => {
                    DsoControl::push_button_event(DsoButton::Trigger, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                3 => {
                    DsoControl::push_button_event(DsoButton::Ok, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                _ => {
                    DsoControl::toggle_coupling();
                    coupling_changed = true;
                }
            }
        }
    }

    (ui_event, coupling_changed)
}

fn window_conf() -> Conf {
    Conf {
        window_title: "lnDSO150 Simulator (Rust)".to_owned(),
        window_width: (LCD_W * 2) as i32,
        window_height: (LCD_H * 2) as i32,
        window_resizable: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    init_sim_tft();

    DSOCapture::set_voltage_range(VoltageRange::V1);
    DSOCapture::set_time_base(TimeBase::Ms1);
    DSOCapture::set_coupling_mode(DsoControl::get_coupling_state() == DsoCoupling::Ac);
    DSOCapture::set_trigger_mode(TriggerMode::Run);
    DSOCapture::set_trigger_voltage(1.0);

    MainLoop::redraw_everything();
    UiFunctions::init_ui_event();
    DSOCapture::start_capture(240);

    let mut rgba = vec![0u8; LCD_W * LCD_H * 4];
    let tex = Texture2D::from_rgba8(LCD_W as u16, LCD_H as u16, &rgba);
    tex.set_filter(FilterMode::Nearest);

    let mut phase = 0.0f32;
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        let (ui_event, coupling_changed) = poll_pc_keys();
        if ui_event {
            UiFunctions::process_ui_event();
        }
        if coupling_changed {
            DSODisplay::draw_coupling(DsoControl::get_coupling_state_as_str(), false);
            DSOCapture::set_coupling_mode(DsoControl::get_coupling_state() == DsoCoupling::Ac);
        }

        if DSOCapture::state() == CaptureState::Running {
            phase += 0.12;
            DSOCapture::generate_sim_wave(phase);
            ShowCapture::show_capture();
        }
        ShowCapture::show_trigger_state();

        copy_fb_rgba(&mut rgba);
        tex.update_from_bytes(LCD_W as u32, LCD_H as u32, &rgba);

        clear_background(BLACK);
        draw_texture_ex(
            &tex,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2((LCD_W * 2) as f32, (LCD_H * 2) as f32)),
                ..Default::default()
            },
        );
        next_frame().await;
    }
}
