//! Rust helpers for `dso_menuEngine.cpp` (`MenuEngine`).

use crate::dso_gfx::DsoGfx;

const ILI_BLACK: i32 = 0x0000;
const ILI_BLUE: i32 = 0x001F;
const ILI_GREEN: i32 = 0x07E0;

pub struct MenuEngine;

impl MenuEngine {
    pub fn set_color(onoff: bool) -> (i32, i32) {
        if onoff {
            (ILI_BLACK, ILI_GREEN)
        } else {
            (ILI_GREEN, ILI_BLACK)
        }
    }

    pub fn print_menu_entry(onoff: bool, line: i32, text: *const u8) {
        let (fg, bg) = Self::set_color(onoff);
        DsoGfx::print_button(3, 1 + line, 240, text, fg, bg, ILI_BLACK);
    }

    pub fn print_prefix(onoff: bool, line: i32, text: *const u8) {
        let (fg, bg) = Self::set_color(onoff);
        DsoGfx::set_text_color(fg, bg);
        DsoGfx::printxy(4, 1 + line, text);
    }

    pub fn print_menu_title(text: *const u8) {
        DsoGfx::print_menu_title(text);
    }

    pub fn print_back_hint() {
        DsoGfx::print_button(-6, -1, 80, c"Back".as_ptr().cast::<u8>(), ILI_BLACK, ILI_BLUE, ILI_BLACK);
        DsoGfx::set_text_color(ILI_GREEN, ILI_BLACK);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_entry(onoff: bool, line: i32, text: *const u8) {
    MenuEngine::print_menu_entry(onoff, line, text);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_prefix(onoff: bool, line: i32, text: *const u8) {
    MenuEngine::print_prefix(onoff, line, text);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_title(text: *const u8) {
    MenuEngine::print_menu_title(text);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_back_hint() {
    MenuEngine::print_back_hint();
}
