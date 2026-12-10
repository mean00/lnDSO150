//! PC UI simulator for lnDSO150 reusing the firmware `dso` UI/display modules.
//!
//! Keyboard & mouse mapping:
//! - Left / Right       : Rotary encoder (-1 / +1)
//! - Space              : Rotary encoder press (short: Run/Stop, hold >=0.7s: Menu)
//! - 1 / KP1 / F1       : Voltage button (short: V/div <-> Offset, hold >=0.7s: Auto Setup)
//! - 2 / KP2 / F2       : Time button (Timebase)
//! - 3 / KP3 / F3       : Trigger button (Trigger mode <-> Trigger level)
//! - 4 / KP4 / F4       : OK button (short: Multi <-> Single, hold >=0.7s: Markers T/V)
//! - M                  : Toggle Markers (Time / Off)
//! - A                  : Auto Setup
//! - 5 / KP5 / F5 / C   : Toggle Coupling (AC / DC / GND)
//! - Mouse left-click   : Click or hold any bottom-bar button directly
//! - Escape             : Quit

use macroquad::prelude::*;

pub mod auto_setup;
pub mod calibrate;
pub mod capture_state;
pub mod dso_capture;
pub mod dso_control;
pub mod dso_display;
mod dso_display_const;
pub mod dso_gfx;
pub mod dso_tft;
pub mod fonts;
pub mod main_loop;
pub mod menu_engine;
pub mod setting_menu;
pub mod show_capture;
pub mod ui_functions;

use crate::dso_capture::{CaptureState, DSOCapture, TimeBase, TriggerMode, VoltageRange};
use crate::dso_control::{DsoButton, DsoControl, DsoCoupling, EVENT_LONG_PRESS, EVENT_SHORT_PRESS};
use crate::dso_display::DSODisplay;
use crate::dso_tft::{LCD_H, LCD_W, copy_fb_rgba, init_sim_tft};
use crate::main_loop::MainLoop;
use crate::setting_menu::SettingMenu;
use crate::show_capture::ShowCapture;
use crate::ui_functions::UiFunctions;

const LONG_PRESS_SECS: f64 = 0.7;

#[derive(Clone, Copy)]
struct SimButtonState {
    button: DsoButton,
    was_down: bool,
    press_time: f64,
    long_fired: bool,
}

impl SimButtonState {
    const fn new(button: DsoButton) -> Self {
        Self {
            button,
            was_down: false,
            press_time: 0.0,
            long_fired: false,
        }
    }

    fn update(&mut self, is_down: bool, now: f64) -> bool {
        let mut emitted = false;
        if is_down && !self.was_down {
            self.press_time = now;
            self.long_fired = false;
        } else if is_down && !self.long_fired && (now - self.press_time) >= LONG_PRESS_SECS {
            self.long_fired = true;
            DsoControl::push_button_event(self.button, EVENT_LONG_PRESS);
            emitted = true;
        } else if !is_down && self.was_down && !self.long_fired {
            DsoControl::push_button_event(self.button, EVENT_SHORT_PRESS);
            emitted = true;
        }
        self.was_down = is_down;
        emitted
    }
}

struct SimInputTracker {
    rotary: SimButtonState,
    voltage: SimButtonState,
    time: SimButtonState,
    trigger: SimButtonState,
    ok: SimButtonState,
}

impl SimInputTracker {
    const fn new() -> Self {
        Self {
            rotary: SimButtonState::new(DsoButton::Rotary),
            voltage: SimButtonState::new(DsoButton::Voltage),
            time: SimButtonState::new(DsoButton::Time),
            trigger: SimButtonState::new(DsoButton::Trigger),
            ok: SimButtonState::new(DsoButton::Ok),
        }
    }

    fn poll(&mut self) -> (bool, bool) {
        let now = get_time();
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

        let pill_at_mouse = || -> Option<usize> {
            let (mx, my) = mouse_position();
            let lx = (mx / 2.0) as usize;
            let ly = (my / 2.0) as usize;
            if (dso_display_const::BAR_Y..LCD_H).contains(&ly) && lx < LCD_W {
                (0..5).find(|&i| {
                    lx >= dso_display_const::PILL_X[i]
                        && lx < dso_display_const::PILL_X[i] + dso_display_const::PILL_W[i]
                })
            } else {
                None
            }
        };
        let mouse_col = if is_mouse_button_down(MouseButton::Left) {
            pill_at_mouse()
        } else {
            None
        };

        let rotary_down = is_key_down(KeyCode::Space);
        let volt_down = is_key_down(KeyCode::Key1)
            || is_key_down(KeyCode::Kp1)
            || is_key_down(KeyCode::F1)
            || mouse_col == Some(0);
        let time_down = is_key_down(KeyCode::Key2)
            || is_key_down(KeyCode::Kp2)
            || is_key_down(KeyCode::F2)
            || mouse_col == Some(1);
        let trig_down = is_key_down(KeyCode::Key3)
            || is_key_down(KeyCode::Kp3)
            || is_key_down(KeyCode::F3)
            || mouse_col == Some(2);
        let ok_down = is_key_down(KeyCode::Key4)
            || is_key_down(KeyCode::Kp4)
            || is_key_down(KeyCode::F4)
            || mouse_col == Some(3);

        ui_event |= self.rotary.update(rotary_down, now);
        ui_event |= self.voltage.update(volt_down, now);
        ui_event |= self.time.update(time_down, now);
        ui_event |= self.trigger.update(trig_down, now);
        ui_event |= self.ok.update(ok_down, now);

        if is_key_pressed(KeyCode::A) {
            DsoControl::push_button_event(DsoButton::Voltage, EVENT_LONG_PRESS);
            ui_event = true;
        }
        if is_mouse_button_pressed(MouseButton::Right) && pill_at_mouse() == Some(4) {
            DsoControl::push_button_event(DsoButton::Ok, EVENT_LONG_PRESS);
            ui_event = true;
        }
        if is_key_pressed(KeyCode::Key5)
            || is_key_pressed(KeyCode::Kp5)
            || is_key_pressed(KeyCode::F5)
            || is_key_pressed(KeyCode::C)
            || (is_mouse_button_pressed(MouseButton::Left) && mouse_col == Some(4))
        {
            DsoControl::toggle_coupling();
            coupling_changed = true;
        }

        // Fallback for AZERTY top-row unshifted characters (&, é, ", ', () when KeyCode::KeyN isn't mapped
        while let Some(ch) = get_char_pressed() {
            match ch {
                '&' => {
                    DsoControl::push_button_event(DsoButton::Voltage, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                'é' => {
                    DsoControl::push_button_event(DsoButton::Time, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                '"' => {
                    DsoControl::push_button_event(DsoButton::Trigger, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                '\'' => {
                    DsoControl::push_button_event(DsoButton::Ok, EVENT_SHORT_PRESS);
                    ui_event = true;
                }
                '(' => {
                    DsoControl::toggle_coupling();
                    coupling_changed = true;
                }
                'm' | 'M' => {
                    DsoControl::push_button_event(DsoButton::Ok, EVENT_LONG_PRESS);
                    ui_event = true;
                }
                _ => {}
            }
        }

        (ui_event, coupling_changed)
    }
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

fn save_fb_ppm(dir: &str, name: &str, rgba: &mut [u8]) {
    copy_fb_rgba(rgba);
    let path = std::path::Path::new(dir).join(name);
    let mut rgb = Vec::with_capacity(LCD_W * LCD_H * 3);
    for px in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    let header = format!("P6\n{} {}\n255\n", LCD_W, LCD_H);
    let mut out = header.into_bytes();
    out.extend_from_slice(&rgb);
    std::fs::write(&path, out).expect("failed to write screenshot");
}

fn capture_screens(out_dir: &str, time_base: TimeBase) {
    std::fs::create_dir_all(out_dir).expect("failed to create output dir");
    init_sim_tft();
    DSOCapture::set_voltage_range(VoltageRange::V1);
    DSOCapture::set_time_base(time_base);
    DSOCapture::set_coupling_mode(DsoControl::get_coupling_state() == DsoCoupling::Ac);
    DSOCapture::set_trigger_mode(TriggerMode::Run);
    DSOCapture::set_trigger_voltage(1.0);

    MainLoop::redraw_everything();
    UiFunctions::init_ui_event();
    DSOCapture::start_capture(240);

    let mut rgba = vec![0u8; LCD_W * LCD_H * 4];
    let step_wave = |phase: &mut f32| {
        *phase += 0.12;
        DSOCapture::generate_sim_wave(*phase);
        ShowCapture::show_capture();
        ShowCapture::show_trigger_state();
    };
    let mut phase = 0.0f32;

    // 1. Main waveform screen
    for _ in 0..5 {
        step_wave(&mut phase);
    }
    save_fb_ppm(out_dir, "01_main.ppm", &mut rgba);

    // 2. Stats tile (OK short press)
    DsoControl::push_button_event(DsoButton::Ok, EVENT_SHORT_PRESS);
    UiFunctions::process_ui_event();
    step_wave(&mut phase);
    save_fb_ppm(out_dir, "02_stats.ppm", &mut rgba);

    // 3. Trigger tile (Trigger short press)
    DsoControl::push_button_event(DsoButton::Trigger, EVENT_SHORT_PRESS);
    UiFunctions::process_ui_event();
    step_wave(&mut phase);
    save_fb_ppm(out_dir, "03_trigger.ppm", &mut rgba);

    // 4. Time markers (OK long press)
    DsoControl::push_button_event(DsoButton::Ok, EVENT_LONG_PRESS);
    UiFunctions::process_ui_event();
    step_wave(&mut phase);
    save_fb_ppm(out_dir, "04_markers_time.ppm", &mut rgba);

    // 5. Volt markers (OK short press while in markers)
    DsoControl::push_button_event(DsoButton::Ok, EVENT_SHORT_PRESS);
    UiFunctions::process_ui_event();
    step_wave(&mut phase);
    save_fb_ppm(out_dir, "05_markers_volt.ppm", &mut rgba);

    // 6. Settings menu (Rotary long press)
    DsoControl::push_button_event(DsoButton::Rotary, EVENT_LONG_PRESS);
    UiFunctions::process_ui_event();
    if SettingMenu::is_active() {
        SettingMenu::draw_active();
    }
    save_fb_ppm(out_dir, "06_settings_menu.ppm", &mut rgba);
}

fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--capture") {
        let out_dir = args.next().unwrap_or_else(|| "sim_screens".to_owned());
        let tb = match args.next().as_deref() {
            Some("200us") => TimeBase::Us200,
            _ => TimeBase::Ms1,
        };
        capture_screens(&out_dir, tb);
        return;
    }
    macroquad::Window::from_config(window_conf(), sim_main());
}

async fn sim_main() {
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
    let mut input = SimInputTracker::new();
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        let (ui_event, coupling_changed) = input.poll();
        if SettingMenu::is_active() {
            if ui_event {
                SettingMenu::process_events();
            }
        } else {
            if ui_event {
                UiFunctions::process_ui_event();
                if SettingMenu::is_active() {
                    // `UiFunctions::process_ui_event` calls `MainLoop::redraw_everything`
                    // right after `SettingMenu::run()` returns; redraw the active menu on top.
                    SettingMenu::draw_active();
                }
            }
            if !SettingMenu::is_active() {
                if coupling_changed {
                    DSODisplay::draw_coupling(DsoControl::get_coupling_state_as_str(), false);
                    DSOCapture::set_coupling_mode(
                        DsoControl::get_coupling_state() == DsoCoupling::Ac,
                    );
                }

                if DSOCapture::state() == CaptureState::Running {
                    phase += 0.12;
                    DSOCapture::generate_sim_wave(phase);
                    ShowCapture::show_capture();
                }
                ShowCapture::show_trigger_state();
            }
        }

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
