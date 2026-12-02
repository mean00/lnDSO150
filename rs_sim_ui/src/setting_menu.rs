//! PC simulator interactive `SettingMenu` reusing firmware `MenuEngine` and `DsoGfx`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::calibrate::DsoCalibrate;
use crate::dso_capture::DSOCapture;
use crate::dso_control::{DsoButton, DsoControl, EVENT_LONG_PRESS, EVENT_SHORT_PRESS};
use crate::main_loop::MainLoop;
use crate::menu_engine::MenuEngine;
use crate::ui_functions::UiFunctions;

static MENU_ACTIVE: AtomicBool = AtomicBool::new(false);
static SIM_TEST_FQ: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1000);
static SIM_TEST_LARGE: AtomicBool = AtomicBool::new(true);
static SIM_INVERTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq)]
enum PageId {
    Top,
    TestSignal,
    Amplitude,
    Frequency,
    Calibration,
    Control,
    Misc,
    Info,
}

#[derive(Clone, Copy)]
enum MenuAction {
    Sub(PageId),
    SetAmplitude(bool),
    SetFrequency(i32),
    SetInverted(bool),
    Call(fn() -> bool),
    InfoLine(&'static str, &'static str),
}

struct MenuRow {
    label: &'static str,
    action: MenuAction,
}

const TOP_ROWS: [MenuRow; 4] = [
    MenuRow { label: "Test signal", action: MenuAction::Sub(PageId::TestSignal) },
    MenuRow { label: "Calibration", action: MenuAction::Sub(PageId::Calibration) },
    MenuRow { label: "Control", action: MenuAction::Sub(PageId::Control) },
    MenuRow { label: "Misc", action: MenuAction::Sub(PageId::Misc) },
];

const SIGNAL_ROWS: [MenuRow; 2] = [
    MenuRow { label: "Amplitude", action: MenuAction::Sub(PageId::Amplitude) },
    MenuRow { label: "Frequency", action: MenuAction::Sub(PageId::Frequency) },
];

const AMP_ROWS: [MenuRow; 2] = [
    MenuRow { label: "3.3v", action: MenuAction::SetAmplitude(true) },
    MenuRow { label: "100mv", action: MenuAction::SetAmplitude(false) },
];

const FQ_ROWS: [MenuRow; 4] = [
    MenuRow { label: "100 Hz", action: MenuAction::SetFrequency(100) },
    MenuRow { label: "1 kHz", action: MenuAction::SetFrequency(1_000) },
    MenuRow { label: "10 kHz", action: MenuAction::SetFrequency(10_000) },
    MenuRow { label: "50 kHz", action: MenuAction::SetFrequency(50_000) },
];

const CTRL_ROWS: [MenuRow; 2] = [
    MenuRow { label: "Clockwise", action: MenuAction::SetInverted(false) },
    MenuRow { label: "CounterClock", action: MenuAction::SetInverted(true) },
];

const CAL_ROWS: [MenuRow; 3] = [
    MenuRow { label: "Basic Calibrate", action: MenuAction::Call(DsoCalibrate::zero_calibrate) },
    MenuRow { label: "5v Calibrate", action: MenuAction::Call(DsoCalibrate::five_volt_calibrate) },
    MenuRow { label: "Wipe Calibr.", action: MenuAction::Call(DsoCalibrate::decalibrate) },
];

const MISC_ROWS: [MenuRow; 3] = [
    MenuRow { label: "Info", action: MenuAction::Sub(PageId::Info) },
    MenuRow { label: "VCC ADC", action: MenuAction::Call(DsoCalibrate::vcc_adc_menu) },
    MenuRow { label: "Format data", action: MenuAction::Call(DsoCalibrate::format_nvm) },
];

const INFO_ROWS: [MenuRow; 4] = [
    MenuRow { label: "MCU", action: MenuAction::InfoLine("MCU", "PC Sim") },
    MenuRow { label: "Clk / RAM", action: MenuAction::InfoLine("Clk / RAM", "Host / Sim") },
    MenuRow { label: "Firmware", action: MenuAction::InfoLine("Firmware", "2.4 sim rs") },
    MenuRow { label: "Display", action: MenuAction::InfoLine("Display", "ILI9341") },
];

fn page_info(page: PageId) -> (&'static str, &'static str, &'static [MenuRow]) {
    match page {
        PageId::Top => ("Main Menu", "MENU", &TOP_ROWS),
        PageId::TestSignal => ("Test Signal", "Main Menu", &SIGNAL_ROWS),
        PageId::Amplitude => ("Amplitude", "Test Signal", &AMP_ROWS),
        PageId::Frequency => ("Frequency", "Test Signal", &FQ_ROWS),
        PageId::Calibration => ("Calibration", "Main Menu", &CAL_ROWS),
        PageId::Control => ("Control", "Main Menu", &CTRL_ROWS),
        PageId::Misc => ("Misc", "Main Menu", &MISC_ROWS),
        PageId::Info => ("Information", "Misc", &INFO_ROWS),
    }
}

struct MenuNavState {
    stack: Vec<(PageId, usize)>,
}

impl MenuNavState {
    const fn new() -> Self {
        Self { stack: Vec::new() }
    }
}

static NAV: Mutex<MenuNavState> = Mutex::new(MenuNavState::new());

fn is_marked(action: MenuAction) -> bool {
    match action {
        MenuAction::SetAmplitude(large) => SIM_TEST_LARGE.load(Ordering::Relaxed) == large,
        MenuAction::SetFrequency(fq) => SIM_TEST_FQ.load(Ordering::Relaxed) == fq,
        MenuAction::SetInverted(inv) => SIM_INVERTED.load(Ordering::Relaxed) == inv,
        _ => false,
    }
}

fn row_right_value(action: MenuAction) -> Option<&'static str> {
    match action {
        MenuAction::Sub(PageId::TestSignal) | MenuAction::Sub(PageId::Frequency) => {
            Some(match SIM_TEST_FQ.load(Ordering::Relaxed) {
                100 => "100 Hz",
                1_000 => "1 kHz",
                10_000 => "10 kHz",
                _ => "50 kHz",
            })
        }
        MenuAction::Sub(PageId::Amplitude) => {
            Some(if SIM_TEST_LARGE.load(Ordering::Relaxed) { "3.3V" } else { "0.1V" })
        }
        MenuAction::Sub(PageId::Control) => {
            Some(if SIM_INVERTED.load(Ordering::Relaxed) { "CCW" } else { "CW" })
        }
        _ => None,
    }
}

fn draw_row(row: &MenuRow, idx: isize, selected: bool) {
    if matches!(row.action, MenuAction::InfoLine(_, _)) {
        return;
    }
    MenuEngine::print_entry(
        selected,
        idx,
        row.label,
        row_right_value(row.action),
        matches!(row.action, MenuAction::Sub(_)),
        is_marked(row.action),
    );
}

fn draw_current_page() {
    let (page, current) = {
        let nav = NAV.lock().unwrap();
        *nav.stack.last().unwrap_or(&(PageId::Top, 0))
    };
    let (title, breadcrumb, rows) = page_info(page);
    MenuEngine::begin_run();
    MenuEngine::clear_body();
    MenuEngine::print_header(title, breadcrumb);
    if page == PageId::Info {
        let mut pairs = [("", ""); 4];
        let count = rows.len().min(pairs.len());
        for (i, row) in rows.iter().take(count).enumerate() {
            if let MenuAction::InfoLine(k, v) = row.action {
                pairs[i] = (k, v);
            }
        }
        MenuEngine::draw_info_card(&pairs[..count]);
        return;
    }
    for (i, row) in rows.iter().enumerate() {
        draw_row(row, i as isize, i == current);
    }
}

pub struct SettingMenu;

impl SettingMenu {
    pub fn is_active() -> bool {
        MENU_ACTIVE.load(Ordering::Acquire)
    }

    pub fn run() {
        if let Ok(mut nav) = NAV.lock() {
            nav.stack.clear();
            nav.stack.push((PageId::Top, 0));
        }
        MENU_ACTIVE.store(true, Ordering::Release);
        let _ = DsoControl::get_rotary_value();
        while DsoControl::get_q_button_event() != 0 {}
        draw_current_page();
    }

    pub fn draw_active() {
        if Self::is_active() {
            draw_current_page();
        }
    }

    pub fn process_events() {
        if !Self::is_active() {
            return;
        }

        let mut exit_menu = false;
        let mut need_redraw = false;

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

            if (key == DsoButton::Ok && kind == EVENT_SHORT_PRESS)
                || (key == DsoButton::Rotary && kind == EVENT_LONG_PRESS)
            {
                let mut nav = NAV.lock().unwrap();
                nav.stack.pop();
                if nav.stack.is_empty() {
                    exit_menu = true;
                    break;
                }
                need_redraw = true;
            } else if key == DsoButton::Rotary && kind == EVENT_SHORT_PRESS {
                let mut nav = NAV.lock().unwrap();
                if let Some(&(page, cur)) = nav.stack.last() {
                    let (_, _, rows) = page_info(page);
                    match rows[cur].action {
                        MenuAction::Sub(sub) => {
                            nav.stack.push((sub, 0));
                            need_redraw = true;
                        }
                        MenuAction::SetAmplitude(large) => {
                            SIM_TEST_LARGE.store(large, Ordering::Relaxed);
                            need_redraw = true;
                        }
                        MenuAction::SetFrequency(fq) => {
                            SIM_TEST_FQ.store(fq, Ordering::Relaxed);
                            need_redraw = true;
                        }
                        MenuAction::SetInverted(inv) => {
                            SIM_INVERTED.store(inv, Ordering::Relaxed);
                            need_redraw = true;
                        }
                        MenuAction::Call(func) => {
                            let _ = func();
                            need_redraw = true;
                        }
                        MenuAction::InfoLine(_, _) => {}
                    }
                }
            }
        }

        if exit_menu {
            MENU_ACTIVE.store(false, Ordering::Release);
            MainLoop::redraw_everything();
            UiFunctions::init_ui_event();
            DSOCapture::start_capture(240);
            return;
        }

        let inc = DsoControl::get_rotary_value();
        if inc != 0 {
            let mut nav = NAV.lock().unwrap();
            if let Some((page, cur)) = nav.stack.last_mut() {
                let (_, _, rows) = page_info(*page);
                let n = rows.len() as i32;
                let step = if SIM_INVERTED.load(Ordering::Relaxed) { -inc } else { inc };
                *cur = ((*cur as i32) + step).rem_euclid(n) as usize;
                need_redraw = true;
            }
        }

        if need_redraw {
            draw_current_page();
        }
    }
}
