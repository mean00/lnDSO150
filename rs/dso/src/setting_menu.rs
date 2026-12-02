//! Rust implementation of `dso_settingMenu.cpp` & `dso_menuEngine.cpp` (`SettingMenu`).
//!
//! `MENU_WAKEUP` uses `LateSingleton<EventGroup>` backed by `EventGroup::uninit()` +
//! `init_static()` (zero heap) and shared `&EventGroup` access via `.get()`.

use rust_esprit::{EventGroup, LateSingleton, Pin, delay_ms};

use crate::calibrate::DsoCalibrate;
use crate::dso_control::{
    DsoButton, DsoControl, DsoEvent, EVENT_LONG_PRESS, EVENT_SHORT_PRESS, dso_event_q,
};
use crate::dso_gfx::DsoGfx;
use crate::menu_engine::MenuEngine;
use crate::test_signal::TestSignal;

const MENU_EVT_BIT: u32 = 1 << 0;

static MENU_WAKEUP: LateSingleton<EventGroup> = LateSingleton::empty();

fn menu_wakeup() -> &'static EventGroup {
    if !MENU_WAKEUP.is_initialized() {
        let mut g = EventGroup::uninit();
        g.init_static();
        g.take_ownership();
        MENU_WAKEUP.init(g);
    }
    MENU_WAKEUP.get()
}

fn menu_control_cb(evt: DsoEvent) {
    if evt == DsoEvent::Control {
        MENU_WAKEUP.get().set_events(MENU_EVT_BIT);
    }
}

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
}

struct MenuRow {
    label: &'static str,
    action: MenuAction,
}

const TOP_ROWS: [MenuRow; 4] = [
    MenuRow {
        label: "Test signal",
        action: MenuAction::Sub(PageId::TestSignal),
    },
    MenuRow {
        label: "Calibration",
        action: MenuAction::Sub(PageId::Calibration),
    },
    MenuRow {
        label: "Control",
        action: MenuAction::Sub(PageId::Control),
    },
    MenuRow {
        label: "Misc",
        action: MenuAction::Sub(PageId::Misc),
    },
];

const SIGNAL_ROWS: [MenuRow; 2] = [
    MenuRow {
        label: "Amplitude",
        action: MenuAction::Sub(PageId::Amplitude),
    },
    MenuRow {
        label: "Frequency",
        action: MenuAction::Sub(PageId::Frequency),
    },
];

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

const CAL_ROWS: [MenuRow; 3] = [
    MenuRow {
        label: "Basic Calibrate",
        action: MenuAction::Call(DsoCalibrate::zero_calibrate),
    },
    MenuRow {
        label: "5v Calibrate",
        action: MenuAction::Call(DsoCalibrate::five_volt_calibrate),
    },
    MenuRow {
        label: "Wipe Calibr.",
        action: MenuAction::Call(DsoCalibrate::decalibrate),
    },
];

const MISC_ROWS: [MenuRow; 3] = [
    MenuRow {
        label: "Info",
        action: MenuAction::Sub(PageId::Info),
    },
    MenuRow {
        label: "VCC ADC",
        action: MenuAction::Call(DsoCalibrate::vcc_adc_menu),
    },
    MenuRow {
        label: "Format data",
        action: MenuAction::Call(DsoCalibrate::format_nvm),
    },
];

const DSO_VERSION_PREFIX: &[u8] = b"2.4 ";
const DSO_VERSION_SUFFIX: &[u8] = b" rs";

fn push_bytes(dst: &mut [u8], pos: &mut usize, src: &[u8]) {
    for &b in src {
        if *pos < dst.len() {
            dst[*pos] = b;
            *pos += 1;
        }
    }
}

fn push_u32(dst: &mut [u8], pos: &mut usize, mut val: u32) {
    let mut tmp = [0u8; 10];
    let mut n = 0;
    if val == 0 {
        tmp[0] = b'0';
        n = 1;
    } else {
        while val > 0 {
            tmp[n] = b'0' + (val % 10) as u8;
            val /= 10;
            n += 1;
        }
    }
    while n > 0 {
        n -= 1;
        push_bytes(dst, pos, &[tmp[n]]);
    }
}

fn draw_live_info_card() {
    #[cfg(target_arch = "arm")]
    let mcu_str = unsafe {
        core::ffi::CStr::from_ptr(rust_esprit::rs_gd32fx::cpuid::id_as_string())
            .to_str()
            .unwrap_or("????")
    };
    #[cfg(not(target_arch = "arm"))]
    let mcu_str = "????";

    #[cfg(target_arch = "arm")]
    let (mhz, ram_kb) = {
        let hz = rust_esprit::rs_rcu_bluepill::sysclk_gd32fx::SystemCoreClock
            .load(core::sync::atomic::Ordering::Relaxed);
        let ram = rust_esprit::rs_gd32fx::cpuid::ram_size().max(0) as u32;
        (hz / 1_000_000, ram)
    };
    #[cfg(not(target_arch = "arm"))]
    let (mhz, ram_kb) = (0u32, 0u32);

    let mut clk_buf = [0u8; 24];
    let mut clk_len = 0usize;
    push_u32(&mut clk_buf, &mut clk_len, mhz);
    push_bytes(&mut clk_buf, &mut clk_len, b"MHz / ");
    push_u32(&mut clk_buf, &mut clk_len, ram_kb);
    push_bytes(&mut clk_buf, &mut clk_len, b"kB");
    let clk_str = core::str::from_utf8(&clk_buf[..clk_len]).unwrap_or("");

    let mut fw_buf = [0u8; 24];
    let mut fw_len = 0usize;
    push_bytes(&mut fw_buf, &mut fw_len, DSO_VERSION_PREFIX);
    if let Some(rev) = option_env!("LN_GIT_REV") {
        push_bytes(&mut fw_buf, &mut fw_len, rev.as_bytes());
    }
    push_bytes(&mut fw_buf, &mut fw_len, DSO_VERSION_SUFFIX);
    let fw_str = core::str::from_utf8(&fw_buf[..fw_len]).unwrap_or("");

    let pairs = [
        ("MCU", mcu_str),
        ("Clk / RAM", clk_str),
        ("Firmware", fw_str),
        ("Display", crate::ili_8bit::lcd_screen_id()),
    ];
    MenuEngine::draw_info_card(&pairs);
}

fn page_info(page: PageId) -> (&'static str, &'static str, &'static [MenuRow]) {
    match page {
        PageId::Top => ("Main Menu", "MENU", &TOP_ROWS),
        PageId::TestSignal => ("Test Signal", "Main Menu", &SIGNAL_ROWS),
        PageId::Amplitude => ("Amplitude", "Test Signal", &AMP_ROWS),
        PageId::Frequency => ("Frequency", "Test Signal", &FQ_ROWS),
        PageId::Calibration => ("Calibration", "Main Menu", &CAL_ROWS),
        PageId::Control => ("Control", "Main Menu", &CTRL_ROWS),
        PageId::Misc => ("Misc", "Main Menu", &MISC_ROWS),
        PageId::Info => ("Information", "Misc", &[]),
    }
}

fn is_marked(action: MenuAction) -> bool {
    match action {
        MenuAction::SetAmplitude(large) => TestSignal::get_amplitude() == large,
        MenuAction::SetFrequency(fq) => TestSignal::get_frequency() == fq,
        MenuAction::SetInverted(inv) => DsoControl::inverted() == inv,
        _ => false,
    }
}

fn row_right_value(action: MenuAction) -> Option<&'static str> {
    match action {
        MenuAction::Sub(PageId::TestSignal) | MenuAction::Sub(PageId::Frequency) => {
            Some(SettingMenu::test_signal_fq_text())
        }
        MenuAction::Sub(PageId::Amplitude) => Some(SettingMenu::test_signal_amp_text()),
        MenuAction::Sub(PageId::Control) => {
            Some(if DsoControl::inverted() { "CCW" } else { "CW" })
        }
        _ => None,
    }
}

fn draw_row(row: &MenuRow, idx: isize, selected: bool) {
    MenuEngine::print_entry(
        selected,
        idx,
        row.label,
        row_right_value(row.action),
        matches!(row.action, MenuAction::Sub(_)),
        is_marked(row.action),
    );
}

#[inline(never)]
fn redraw_page(page: PageId, current: usize) {
    let (title, breadcrumb, rows) = page_info(page);
    MenuEngine::clear_body();
    MenuEngine::print_header(title, breadcrumb);
    if page == PageId::Info {
        draw_live_info_card();
        return;
    }
    for (i, row) in rows.iter().enumerate() {
        draw_row(row, i as isize, i == current);
    }
}

fn run_menu() {
    let mut stack: [(PageId, usize); 4] = [(PageId::Top, 0); 4];
    let mut depth: usize = 1;
    redraw_page(PageId::Top, 0);

    loop {
        let _ = menu_wakeup().wait_events(MENU_EVT_BIT, 200);
        let (page, current) = stack[depth - 1];
        let (_, _, rows) = page_info(page);
        let mut need_redraw = false;

        loop {
            let event = DsoControl::get_q_button_event();
            if event == 0 {
                break;
            }
            if event == dso_event_q(DsoButton::Ok, EVENT_SHORT_PRESS)
                || event == dso_event_q(DsoButton::Rotary, EVENT_LONG_PRESS)
            {
                depth -= 1;
                if depth == 0 {
                    return;
                }
                need_redraw = true;
                break;
            }
            if event == dso_event_q(DsoButton::Rotary, EVENT_SHORT_PRESS) && !rows.is_empty() {
                let cur = stack[depth - 1].1;
                match rows[cur].action {
                    MenuAction::Sub(next_page) => {
                        if depth < stack.len() {
                            stack[depth] = (next_page, 0);
                            depth += 1;
                            need_redraw = true;
                            break;
                        }
                    }
                    MenuAction::SetAmplitude(large) => {
                        TestSignal::set_amplitude(Pin::PB12 as u32, large);
                        need_redraw = true;
                    }
                    MenuAction::SetFrequency(fq) => {
                        TestSignal::set_frequency(fq);
                        need_redraw = true;
                    }
                    MenuAction::SetInverted(inv) => {
                        DsoControl::set_inverted(inv);
                        need_redraw = true;
                    }
                    MenuAction::Call(func) => {
                        let _ = func();
                        MenuEngine::begin_run();
                        need_redraw = true;
                        break;
                    }
                }
            }
        }

        if need_redraw {
            let (p, c) = stack[depth - 1];
            redraw_page(p, c);
            continue;
        }

        let inc = DsoControl::get_rotary_value();
        if inc != 0 && !rows.is_empty() {
            draw_row(&rows[current], current as isize, false);
            let n = rows.len() as i32;
            let next = (current as i32 + inc).rem_euclid(n) as usize;
            stack[depth - 1].1 = next;
            draw_row(&rows[next], next as isize, true);
        }
    }
}

pub struct SettingMenu;

impl SettingMenu {
    pub fn run() {
        let _ = menu_wakeup();
        MenuEngine::begin_run();

        let old_cb = DsoControl::get_cb();
        while DsoControl::get_button_state(DsoButton::Rotary) {
            delay_ms(50);
        }
        DsoControl::change_cb(Some(menu_control_cb));
        DsoControl::purge_event();

        run_menu();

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
            _ => "50 kHz",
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
