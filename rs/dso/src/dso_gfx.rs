//! Direct FFI bindings to C++ `DSO_GFX` static methods via Itanium mangled symbols.

unsafe extern "C" {
    #[link_name = "_ZN7DSO_GFX12setSmallFontEv"]
    fn cpp_set_small_font();

    #[link_name = "_ZN7DSO_GFX10setBigFontEb"]
    fn cpp_set_big_font(big: bool);

    #[link_name = "_ZN7DSO_GFX12setTextColorEii"]
    fn cpp_set_text_color(fg: i32, bg: i32);

    #[link_name = "_ZN7DSO_GFX5clearEi"]
    fn cpp_clear(color: i32);

    #[link_name = "_ZN7DSO_GFX9clearBodyEi"]
    fn cpp_clear_body(color: i32);

    #[link_name = "_ZN7DSO_GFX7newPageEPKc"]
    fn cpp_new_page(title: *const u8);

    #[link_name = "_ZN7DSO_GFX14printMenuTitleEPKc"]
    fn cpp_print_menu_title(title: *const u8);

    #[link_name = "_ZN7DSO_GFX8subtitleEPKc"]
    fn cpp_subtitle(title: *const u8);

    #[link_name = "_ZN7DSO_GFX10bottomLineEPKc"]
    fn cpp_bottom_line(text: *const u8);

    #[link_name = "_ZN7DSO_GFX6centerEPKci"]
    fn cpp_center(text: *const u8, y: i32);

    #[link_name = "_ZN7DSO_GFX6markupEPKc"]
    fn cpp_markup(text: *const u8);

    #[link_name = "_ZN7DSO_GFX7printxyEiiPKc"]
    fn cpp_printxy(x: i32, y: i32, text: *const u8);

    #[link_name = "_ZN7DSO_GFX11printButtonEiiiPKciii"]
    fn cpp_print_button(x: i32, y: i32, w: i32, text: *const u8, fg: i32, bg: i32, r: i32);
}

pub struct DsoGfx;

impl DsoGfx {
    fn cstr_to_str<'a>(p: *const u8) -> &'a str {
        if p.is_null() {
            return "";
        }
        unsafe { core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("") }
    }

    pub fn set_small_font() {
        unsafe { cpp_set_small_font() };
    }

    pub fn set_big_font(big: bool) {
        unsafe { cpp_set_big_font(big) };
    }

    pub fn set_text_color(fg: i32, bg: i32) {
        crate::ili_8bit::with_rust_tft(|tft| tft.set_text_color(fg as u16, bg as u16));
    }

    pub fn clear(color: i32) {
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).clear(color as u16));
    }

    pub fn clear_body(color: i32) {
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).clear_body(color as u16));
    }

    pub fn new_page(title: *const u8) {
        let s = Self::cstr_to_str(title);
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).new_page(s));
    }

    pub fn print_menu_title(title: *const u8) {
        let s = Self::cstr_to_str(title);
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).print_menu_title(s));
    }

    pub fn subtitle(title: *const u8) {
        let s = Self::cstr_to_str(title);
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).subtitle(s));
    }

    pub fn bottom_line(text: *const u8) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).bottom_line(s));
    }

    pub fn center(text: *const u8, y: i32) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).center(s, y as isize));
    }

    pub fn markup(text: *const u8) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).markup(s));
    }

    pub fn printxy(x: i32, y: i32, text: *const u8) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoGfxNative::new(tft).printxy(x as isize, y as isize, s));
    }

    pub fn print_button(x: i32, y: i32, w: i32, text: *const u8, fg: i32, bg: i32, r: i32) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| {
            DsoGfxNative::new(tft).print_button(x as isize, y as isize, w.max(0) as usize, s, fg as u16, bg as u16, r as u16)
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
    DsoGfx::new_page(title);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_print_menu_title(title: *const u8) {
    DsoGfx::print_menu_title(title);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_subtitle(title: *const u8) {
    DsoGfx::subtitle(title);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_bottom_line(text: *const u8) {
    DsoGfx::bottom_line(text);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_center(text: *const u8, y: i32) {
    DsoGfx::center(text, y);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_markup(text: *const u8) {
    DsoGfx::markup(text);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_printxy(x: i32, y: i32, text: *const u8) {
    DsoGfx::printxy(x, y, text);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_gfx_print_button(x: i32, y: i32, w: i32, text: *const u8, fg: i32, bg: i32, r: i32) {
    DsoGfx::print_button(x, y, w, text, fg, bg, r);
}

use ili9341::ili9341::Ili9341;

const FONT_SIZE_X: isize = 14;
const FONT_SIZE_Y: isize = 30;
const ILI_BLACK: u16 = 0x0000;
const ILI_WHITE: u16 = 0xFFFF;

/// Native Rust `DSO_GFX` implementation on top of `ili9341::Ili9341`.
pub struct DsoGfxNative<'a, A: ili9341::access::Ili9341Access> {
    pub tft: &'a mut Ili9341<A>,
}

impl<'a, A: ili9341::access::Ili9341Access> DsoGfxNative<'a, A> {
    pub fn new(tft: &'a mut Ili9341<A>) -> Self {
        Self { tft }
    }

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

    pub fn clear(&mut self, color: u16) {
        self.tft.fill_screen(color);
    }

    pub fn clear_body(&mut self, color: u16) {
        self.tft.square(color, 0, FONT_SIZE_Y as usize, 320, 240 - FONT_SIZE_Y as usize);
    }

    pub fn printxy(&mut self, x: isize, y: isize, text: &str) {
        let (px, py) = Self::char_to_pix(x, y);
        self.tft.print(px, py, text);
    }

    pub fn center(&mut self, text: &str, y: isize) {
        let colx = ((320 - (text.len() as isize) * FONT_SIZE_X) / 2).max(0) as usize;
        let (_, coly) = Self::char_to_pix(0, y);
        self.tft.print(colx, coly, text);
    }

    pub fn print_button(&mut self, x: isize, y: isize, w: usize, text: &str, fg: u16, bg: u16, _r: u16) {
        let (px, py) = Self::char_to_pix(x, y);
        self.tft.square(bg, px, py.saturating_sub(FONT_SIZE_Y as usize), w, FONT_SIZE_Y as usize);
        self.tft.set_text_color(fg, bg);
        self.tft.print(px + 4, py, text);
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
    }

    pub fn print_menu_title(&mut self, title: &str) {
        self.tft.square(0x001F, 0, 0, 320, FONT_SIZE_Y as usize);
        self.tft.set_text_color(ILI_WHITE, 0x001F);
        self.center(title, 0);
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
    }

    pub fn new_page(&mut self, title: &str) {
        self.clear(ILI_BLACK);
        self.print_menu_title(title);
    }

    pub fn subtitle(&mut self, title: &str) {
        self.tft.set_text_color(0xFFE0, ILI_BLACK);
        self.center(title, 1);
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
    }

    pub fn bottom_line(&mut self, text: &str) {
        self.tft.square(ILI_BLACK, 0, 240 - FONT_SIZE_Y as usize, 320, FONT_SIZE_Y as usize);
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
        self.center(text, -1);
    }

    pub fn markup(&mut self, mut text: &str) {
        let mut inverted = false;
        while let Some(pos) = text.find('@') {
            if pos > 0 {
                for c in text[..pos].chars() {
                    self.tft.write_char(c);
                }
            }
            text = &text[pos + 1..];
            inverted = !inverted;
            if inverted {
                self.tft.set_text_color(ILI_BLACK, ILI_WHITE);
            } else {
                self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
            }
        }
        for c in text.chars() {
            self.tft.write_char(c);
        }
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
    }
}
