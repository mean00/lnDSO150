//! Native Rust `DsoGfx` on top of `ili9341::Ili9341`.
//!
//! # Singleton & Composition Pattern
//!
//! `DsoGfx` is stateless: it never caches `&'static mut Ili9341` and never
//! constructs/discards a per-call wrapper struct.
//! - Core helpers (`*_on(tft: &mut Ili9341<'_>, ...)`) operate directly on a
//!   borrowed panel so compound operations (`new_page`, `print_menu_title`)
//!   borrow `TFT` **once** without nesting `with_tft`.
//! - Public `DsoGfx::*` methods provide terse single-call access via
//!   [`crate::dso_tft::with_tft`]; `pub(crate)` `*_on` methods allow multi-step
//!   callers (e.g. `MainLoop::redraw_everything`) to batch inside one `with_tft`.

use ili9341::ili9341::{FontFamily, Ili9341};

use crate::dso_tft::with_tft;

const FONT_SIZE_X: isize = 14;
const FONT_SIZE_Y: isize = 30;
const ILI_BLACK: u16 = 0x0000;
const ILI_WHITE: u16 = 0xFFFF;

fn char_to_pix(x: isize, y: isize) -> (usize, usize) {
    let l = if y < 0 {
        240 + FONT_SIZE_Y * y
    } else {
        FONT_SIZE_Y * y + FONT_SIZE_Y
    };
    let w = if x < 0 {
        320 + FONT_SIZE_X * x
    } else {
        FONT_SIZE_X * x
    };
    (w.max(0) as usize, l.max(0) as usize)
}

fn clear_on(tft: &mut Ili9341<'_>, color: u16) {
    tft.fill_screen(color);
}

fn clear_body_on(tft: &mut Ili9341<'_>, color: u16) {
    tft.square(color, 0, FONT_SIZE_Y as usize, 320, 240 - FONT_SIZE_Y as usize);
}

fn printxy_on(tft: &mut Ili9341<'_>, x: isize, y: isize, text: &str) {
    let (px, py) = char_to_pix(x, y);
    tft.print(px, py, text);
}

fn center_on(tft: &mut Ili9341<'_>, text: &str, y: isize) {
    let colx = ((320 - (text.len() as isize) * FONT_SIZE_X) / 2).max(0) as usize;
    let (_, coly) = char_to_pix(0, y);
    tft.print(colx, coly, text);
}

fn print_button_on(
    tft: &mut Ili9341<'_>,
    x: isize,
    y: isize,
    w: usize,
    text: &str,
    fg: u16,
    bg: u16,
    _r: u16,
) {
    let (px, py) = char_to_pix(x, y);
    tft.square(bg, px, py.saturating_sub(FONT_SIZE_Y as usize), w, FONT_SIZE_Y as usize);
    tft.set_text_color(fg, bg);
    tft.print(px + 4, py, text);
    tft.set_text_color(ILI_WHITE, ILI_BLACK);
}

fn print_menu_title_on(tft: &mut Ili9341<'_>, title: &str) {
    tft.square(0x001F, 0, 0, 320, FONT_SIZE_Y as usize);
    tft.set_text_color(ILI_WHITE, 0x001F);
    center_on(tft, title, 0);
    tft.set_text_color(ILI_WHITE, ILI_BLACK);
}

fn new_page_on(tft: &mut Ili9341<'_>, title: &str) {
    clear_on(tft, ILI_BLACK);
    print_menu_title_on(tft, title);
}

fn subtitle_on(tft: &mut Ili9341<'_>, title: &str) {
    tft.set_text_color(0xFFE0, ILI_BLACK);
    center_on(tft, title, 1);
    tft.set_text_color(ILI_WHITE, ILI_BLACK);
}

fn bottom_line_on(tft: &mut Ili9341<'_>, text: &str) {
    tft.square(ILI_BLACK, 0, 240 - FONT_SIZE_Y as usize, 320, FONT_SIZE_Y as usize);
    tft.set_text_color(ILI_WHITE, ILI_BLACK);
    center_on(tft, text, -1);
}

fn markup_on(tft: &mut Ili9341<'_>, mut text: &str) {
    let mut inverted = false;
    while let Some(pos) = text.find('@') {
        if pos > 0 {
            for c in text[..pos].chars() {
                tft.write_char(c);
            }
        }
        text = &text[pos + 1..];
        inverted = !inverted;
        if inverted {
            tft.set_text_color(ILI_BLACK, ILI_WHITE);
        } else {
            tft.set_text_color(ILI_WHITE, ILI_BLACK);
        }
    }
    for c in text.chars() {
        tft.write_char(c);
    }
    tft.set_text_color(ILI_WHITE, ILI_BLACK);
}

pub struct DsoGfx;

impl DsoGfx {
    fn cstr_to_str<'a>(p: *const u8) -> &'a str {
        if p.is_null() {
            return "";
        }
        unsafe { core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("") }
    }

    pub(crate) fn set_small_font_on(tft: &mut Ili9341<'_>) {
        tft.set_font_size(FontFamily::SmallFont);
    }

    pub fn set_small_font() {
        with_tft(|tft| Self::set_small_font_on(tft));
    }

    pub fn set_big_font(big: bool) {
        with_tft(|tft| {
            tft.set_font_size(if big {
                FontFamily::BigFont
            } else {
                FontFamily::MediumFont
            });
        });
    }

    pub fn set_text_color(fg: i32, bg: i32) {
        with_tft(|tft| tft.set_text_color(fg as u16, bg as u16));
    }

    pub fn clear(color: i32) {
        with_tft(|tft| clear_on(tft, color as u16));
    }

    pub fn clear_body(color: i32) {
        with_tft(|tft| clear_body_on(tft, color as u16));
    }

    pub fn new_page(title: &str) {
        with_tft(|tft| new_page_on(tft, title));
    }

    pub fn print_menu_title(title: &str) {
        with_tft(|tft| print_menu_title_on(tft, title));
    }

    pub fn subtitle(title: &str) {
        with_tft(|tft| subtitle_on(tft, title));
    }

    pub fn bottom_line(text: &str) {
        with_tft(|tft| bottom_line_on(tft, text));
    }

    pub fn center(text: &str, y: i32) {
        with_tft(|tft| center_on(tft, text, y as isize));
    }

    pub fn markup(text: &str) {
        with_tft(|tft| markup_on(tft, text));
    }

    pub fn printxy(x: i32, y: i32, text: &str) {
        with_tft(|tft| printxy_on(tft, x as isize, y as isize, text));
    }

    pub fn print_button(x: i32, y: i32, w: i32, text: &str, fg: i32, bg: i32, r: i32) {
        with_tft(|tft| {
            print_button_on(
                tft,
                x as isize,
                y as isize,
                w.max(0) as usize,
                text,
                fg as u16,
                bg as u16,
                r as u16,
            );
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_set_text_color(fg: i32, bg: i32) {
    DsoGfx::set_text_color(fg, bg);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_clear(color: i32) {
    DsoGfx::clear(color);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_clear_body(color: i32) {
    DsoGfx::clear_body(color);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_new_page(title: *const u8) {
    DsoGfx::new_page(DsoGfx::cstr_to_str(title));
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_print_menu_title(title: *const u8) {
    DsoGfx::print_menu_title(DsoGfx::cstr_to_str(title));
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_subtitle(title: *const u8) {
    DsoGfx::subtitle(DsoGfx::cstr_to_str(title));
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_bottom_line(text: *const u8) {
    DsoGfx::bottom_line(DsoGfx::cstr_to_str(text));
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_center(text: *const u8, y: i32) {
    DsoGfx::center(DsoGfx::cstr_to_str(text), y);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_markup(text: *const u8) {
    DsoGfx::markup(DsoGfx::cstr_to_str(text));
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_printxy(x: i32, y: i32, text: *const u8) {
    DsoGfx::printxy(x, y, DsoGfx::cstr_to_str(text));
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_print_button(
    x: i32,
    y: i32,
    w: i32,
    text: *const u8,
    fg: i32,
    bg: i32,
    r: i32,
) {
    DsoGfx::print_button(x, y, w, DsoGfx::cstr_to_str(text), fg, bg, r);
}
