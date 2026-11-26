//! Rust helpers for `dso_menuEngine.cpp` (`MenuEngine`).

use crate::dso_gfx::DsoGfxNative;
use crate::ili_8bit::with_rust_tft;

const ILI_BLACK: u16 = 0x0000;
const ILI_BLUE: u16 = 0x001F;
const ILI_GREEN: u16 = 0x07E0;

pub struct MenuEngine;

impl MenuEngine {
    pub fn set_color(onoff: bool) -> (u16, u16) {
        if onoff {
            (ILI_BLACK, ILI_GREEN)
        } else {
            (ILI_GREEN, ILI_BLACK)
        }
    }

    pub fn print_menu_entry(onoff: bool, line: isize, text: &str) {
        let (fg, bg) = Self::set_color(onoff);
        with_rust_tft(|tft| DsoGfxNative::new(tft).print_button(3, 1 + line, 240, text, fg, bg, ILI_BLACK));
    }

    pub fn print_prefix(onoff: bool, line: isize, text: &str) {
        let (fg, bg) = Self::set_color(onoff);
        with_rust_tft(|tft| {
            tft.set_text_color(fg, bg);
            DsoGfxNative::new(tft).printxy(4, 1 + line, text);
        });
    }

    pub fn print_menu_title(text: &str) {
        with_rust_tft(|tft| DsoGfxNative::new(tft).print_menu_title(text));
    }

    pub fn print_back_hint() {
        with_rust_tft(|tft| {
            DsoGfxNative::new(tft).print_button(-6, -1, 80, "Back", ILI_BLACK, ILI_BLUE, ILI_BLACK);
            tft.set_text_color(ILI_GREEN, ILI_BLACK);
        });
    }

    pub fn begin_run() {
        crate::dso_gfx::DsoGfx::clear(ILI_BLACK as i32);
        crate::dso_gfx::DsoGfx::set_big_font(true);
    }

    pub fn blink(current: isize, text: &str) {
        for _ in 0..5 {
            Self::print_menu_entry(false, current, text);
            rust_esprit::delay_ms(80);
            Self::print_menu_entry(true, current, text);
            rust_esprit::delay_ms(80);
        }
    }

    pub fn redraw_list(title: &str, items: &[&str], current: usize) {
        crate::dso_gfx::DsoGfx::clear_body(ILI_BLACK as i32);
        Self::print_menu_title(title);
        for (i, text) in items.iter().enumerate() {
            Self::print_menu_entry(i == current, i as isize, text);
        }
    }
}

fn cstr_to_str<'a>(p: *const u8) -> &'a str {
    if p.is_null() {
        return "";
    }
    unsafe { core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("") }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_entry(onoff: bool, line: i32, text: *const u8) {
    MenuEngine::print_menu_entry(onoff, line as isize, cstr_to_str(text));
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_prefix(onoff: bool, line: i32, text: *const u8) {
    MenuEngine::print_prefix(onoff, line as isize, cstr_to_str(text));
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_title(text: *const u8) {
    MenuEngine::print_menu_title(cstr_to_str(text));
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_back_hint() {
    MenuEngine::print_back_hint();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_blink(current: i32, text: *const u8) {
    MenuEngine::blink(current as isize, cstr_to_str(text));
}
