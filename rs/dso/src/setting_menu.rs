//! Rust implementation of `dso_settingMenu.cpp` & `dso_menuEngine.cpp` (`SettingMenu`).

use rust_esprit::{EventGroup, Pin, delay_ms};

use crate::dso_control::{
    DsoButton, DsoControl, DsoEvent, EVENT_LONG_PRESS, EVENT_SHORT_PRESS, dso_event_q,
};
use crate::dso_gfx::{DsoGfx, DsoGfxNative};
use crate::dso_tft::with_rust_tft;
use crate::menu_engine::MenuEngine;
use crate::test_signal::TestSignal;

const ILI_BLACK: i32 = 0x0000;
const ILI_WHITE: u16 = 0xFFFF;
const MENU_EVT_BIT: u32 = 1 << 0;

static mut MENU_WAKEUP: Option<EventGroup> = None;

fn menu_wakeup() -> &'static mut EventGroup {
    unsafe {
        if (*(&raw const MENU_WAKEUP)).is_none() {
            let mut g = EventGroup::new();
            g.take_ownership();
            *(&raw mut MENU_WAKEUP) = Some(g);
        }
        (*(&raw mut MENU_WAKEUP)).as_mut().unwrap_unchecked()
    }
}

fn menu_control_cb(evt: DsoEvent) {
    if evt == DsoEvent::Control {
        menu_wakeup().set_events(MENU_EVT_BIT);
    }
}

#[derive(Clone, Copy)]
enum MenuAction {
    SubAmplitude,
    SubFrequency,
    SubTestSignal,
    SubControl,
    SubInfo,
    SetAmplitude(bool),
    SetFrequency(i32),
    SetInverted(bool),
    InfoLine(&'static str, &'static str),
}

struct MenuRow {
    label: &'static str,
    action: MenuAction,
}

fn is_marked(action: MenuAction) -> bool {
    match action {
        MenuAction::SetAmplitude(large) => TestSignal::get_amplitude() == large,
        MenuAction::SetFrequency(fq) => TestSignal::get_frequency() == fq,
        MenuAction::SetInverted(inv) => DsoControl::inverted() == inv,
        _ => false,
    }
}

fn draw_row(row: &MenuRow, idx: isize, selected: bool) {
    if let MenuAction::InfoLine(prefix, val) = row.action {
        with_rust_tft(|tft| {
            use ili9341::ili9341::FontFamily;
            tft.set_text_color(ILI_WHITE, 0x0000);
            DsoGfxNative::new(tft).printxy(6, 1 + idx, prefix);
            tft.set_font_size(FontFamily::SmallFont);
            DsoGfxNative::new(tft).printxy(12, 1 + idx, val);
            tft.set_font_size(FontFamily::BigFont);
        });
        return;
    }
    MenuEngine::print_menu_entry(selected, idx, row.label);
    if is_marked(row.action) {
        MenuEngine::print_prefix(selected, idx, "v");
    }
}

fn redraw_page(title: &str, rows: &[MenuRow], current: usize) {
    DsoGfx::clear_body(ILI_BLACK);
    MenuEngine::print_menu_title(title);
    for (i, row) in rows.iter().enumerate() {
        draw_row(row, i as isize, i == current);
    }
}

fn run_page(title: &str, rows: &[MenuRow]) {
    if rows.is_empty() {
        return;
    }
    let mut current: usize = 0;
    redraw_page(title, rows, current);

    loop {
        let _ = menu_wakeup().wait_events(MENU_EVT_BIT, 200);

        loop {
            let event = DsoControl::get_q_button_event();
            if event == 0 {
                break;
            }
            if event == dso_event_q(DsoButton::Ok, EVENT_SHORT_PRESS)
                || event == dso_event_q(DsoButton::Rotary, EVENT_LONG_PRESS)
            {
                return;
            }
            if event == dso_event_q(DsoButton::Rotary, EVENT_SHORT_PRESS) {
                match rows[current].action {
                    MenuAction::SubTestSignal => {
                        const SIGNAL_ROWS: [MenuRow; 2] = [
                            MenuRow {
                                label: "Amplitude",
                                action: MenuAction::SubAmplitude,
                            },
                            MenuRow {
                                label: "Frequency",
                                action: MenuAction::SubFrequency,
                            },
                        ];
                        run_page("Test Signal", &SIGNAL_ROWS);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::SubAmplitude => {
                        const AMP_ROWS: [MenuRow; 2] = [
                            MenuRow {
                                label: "3.3v",
                                action: MenuAction::SetAmplitude(true),
                            },
                            MenuRow {
                                label: "100mv",
                                action: MenuAction::SetAmplitude(false),
                            },
                        ];
                        run_page("Amplitude", &AMP_ROWS);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::SubFrequency => {
                        const FQ_ROWS: [MenuRow; 4] = [
                            MenuRow {
                                label: "100 Hz",
                                action: MenuAction::SetFrequency(100),
                            },
                            MenuRow {
                                label: "1 kHz",
                                action: MenuAction::SetFrequency(1_000),
                            },
                            MenuRow {
                                label: "10 kHz",
                                action: MenuAction::SetFrequency(10_000),
                            },
                            MenuRow {
                                label: "50 kHz",
                                action: MenuAction::SetFrequency(50_000),
                            },
                        ];
                        run_page("Frequency", &FQ_ROWS);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::SubControl => {
                        const CTRL_ROWS: [MenuRow; 2] = [
                            MenuRow {
                                label: "Clockwise",
                                action: MenuAction::SetInverted(false),
                            },
                            MenuRow {
                                label: "CounterClock",
                                action: MenuAction::SetInverted(true),
                            },
                        ];
                        run_page("Control", &CTRL_ROWS);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::SubInfo => {
                        const INFO_ROWS: [MenuRow; 3] = [
                            MenuRow {
                                label: "MC",
                                action: MenuAction::InfoLine("MC", "GD32F303 (Rust)"),
                            },
                            MenuRow {
                                label: "SW",
                                action: MenuAction::InfoLine("SW", "0.6 rs"),
                            },
                            MenuRow {
                                label: "SC",
                                action: MenuAction::InfoLine("SC", "ILI9341"),
                            },
                        ];
                        run_page("Information", &INFO_ROWS);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::SetAmplitude(large) => {
                        TestSignal::set_amplitude(Pin::PB12 as u32, large);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::SetFrequency(fq) => {
                        TestSignal::set_frequency(fq);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::SetInverted(inv) => {
                        DsoControl::set_inverted(inv);
                        redraw_page(title, rows, current);
                    }
                    MenuAction::InfoLine(_, _) => {}
                }
            }
        }

        let inc = DsoControl::get_rotary_value();
        if inc != 0 {
            draw_row(&rows[current], current as isize, false);
            let n = rows.len() as i32;
            current = (current as i32 + inc).rem_euclid(n) as usize;
            draw_row(&rows[current], current as isize, true);
        }
    }
}

pub struct SettingMenu;

impl SettingMenu {
    pub fn run() {
        let _ = menu_wakeup();
        DsoGfx::clear(ILI_BLACK);
        DsoGfx::set_big_font(true);
        MenuEngine::print_back_hint();

        let old_cb = DsoControl::get_cb();
        while DsoControl::get_button_state(DsoButton::Rotary) {
            delay_ms(50);
        }
        DsoControl::change_cb(Some(menu_control_cb));
        DsoControl::purge_event();

        const TOP_ROWS: [MenuRow; 3] = [
            MenuRow {
                label: "Test signal",
                action: MenuAction::SubTestSignal,
            },
            MenuRow {
                label: "Control",
                action: MenuAction::SubControl,
            },
            MenuRow {
                label: "Info",
                action: MenuAction::SubInfo,
            },
        ];
        run_page("Main Menu", &TOP_ROWS);

        DsoControl::change_cb(old_cb);
    }

    pub fn draw_about() {
        DsoGfx::new_page("About");
        DsoGfx::set_small_font();
        DsoGfx::center("lnDSO150", 2);
        DsoGfx::center("mean00", 3);
        DsoGfx::bottom_line("Press OK");
    }

    pub fn test_signal_fq_text() -> &'static str {
        match TestSignal::get_frequency() {
            100 => "100 Hz",
            1000 => "1 kHz",
            10000 => "10 kHz",
            _ => "100 kHz",
        }
    }

    pub fn test_signal_amp_text() -> &'static str {
        if TestSignal::get_amplitude() {
            "3.3V"
        } else {
            "0.1V"
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_setting_menu_about() {
    SettingMenu::draw_about();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_setting_menu_fq_text() -> *const u8 {
    match TestSignal::get_frequency() {
        100 => c"100 Hz".as_ptr().cast::<u8>(),
        1000 => c"1 kHz".as_ptr().cast::<u8>(),
        10000 => c"10 kHz".as_ptr().cast::<u8>(),
        _ => c"100 kHz".as_ptr().cast::<u8>(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_setting_menu_amp_text() -> *const u8 {
    if TestSignal::get_amplitude() {
        c"3.3v".as_ptr().cast::<u8>()
    } else {
        c"100mv".as_ptr().cast::<u8>()
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_management(ctrl: *mut core::ffi::c_void) {
    let _ = ctrl;
    SettingMenu::run();
}
