//! Rust implementation of `dso_settingMenu.cpp` (`SettingMenu`).

use crate::dso_gfx::DsoGfx;
use crate::test_signal::TestSignal;

pub struct SettingMenu;

impl SettingMenu {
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
    DsoGfx::clear(0x0000);
    SettingMenu::draw_about();
}
