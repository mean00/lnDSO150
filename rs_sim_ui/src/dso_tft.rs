//! PC simulator `Ili9341` singleton backed by a 320x240 RGB565 framebuffer.
//!
//! Mirrors the firmware `dso_tft` API (`with_tft` / `try_with_tft`) using
//! `ConstSingleton<SimFb>` and `LateSingleton<Box<Ili9341<'static>>>` so all
//! symlinked UI modules (`dso_display.rs`, `dso_gfx.rs`, `menu_engine.rs`)
//! compile identically on host and target without `unsafe` or `&'static mut`.

use ili9341::access::Ili9341Access;
use ili9341::ili9341::Ili9341;
use rust_esprit::{ConstSingleton, LateSingleton};

pub const LCD_W: usize = 320;
pub const LCD_H: usize = 240;

struct SimFb {
    pixels: [u16; LCD_W * LCD_H],
    win_x: usize,
    win_y: usize,
    win_w: usize,
    win_h: usize,
    cur_x: usize,
    cur_y: usize,
    hi_byte: Option<u8>,
}

impl SimFb {
    const fn new() -> Self {
        Self {
            pixels: [0; LCD_W * LCD_H],
            win_x: 0,
            win_y: 0,
            win_w: LCD_W,
            win_h: LCD_H,
            cur_x: 0,
            cur_y: 0,
            hi_byte: None,
        }
    }

    fn push_word(&mut self, w: u16) {
        let px = self.win_x + self.cur_x;
        let py = self.win_y + self.cur_y;
        if px < LCD_W && py < LCD_H {
            self.pixels[py * LCD_W + px] = w;
        }
        self.cur_x += 1;
        if self.cur_x >= self.win_w {
            self.cur_x = 0;
            self.cur_y += 1;
            if self.cur_y >= self.win_h {
                self.cur_y = 0;
            }
        }
    }
}

static SIM_FB: ConstSingleton<SimFb> = ConstSingleton::new(SimFb::new());

struct SimAccess;

impl Ili9341Access for SimAccess {
    fn send_byte(&mut self, b: u8) {
        SIM_FB.with(|fb| {
            if let Some(hi) = fb.hi_byte.take() {
                let w = ((hi as u16) << 8) | (b as u16);
                fb.push_word(w);
            } else {
                fb.hi_byte = Some(b);
            }
        });
    }

    fn send_word(&mut self, w: u16) {
        SIM_FB.with(|fb| fb.push_word(w));
    }

    fn update_hw_rotation(&mut self, _rotation: usize) {}

    fn set_address(&mut self, x: usize, y: usize, w: usize, h: usize) {
        SIM_FB.with(|fb| {
            fb.win_x = x;
            fb.win_y = y;
            fb.win_w = w.max(1);
            fb.win_h = h.max(1);
            fb.cur_x = 0;
            fb.cur_y = 0;
            fb.hi_byte = None;
        });
    }

    fn data_begin(&mut self) {}
    fn data_end(&mut self) {}
}

static SIM_TFT: LateSingleton<Box<Ili9341<'static>>> = LateSingleton::empty();

pub fn init_sim_tft() {
    let mut tft = Ili9341::new(
        LCD_H,
        LCD_W,
        Box::new(SimAccess),
        &crate::fonts::wareeb9::waree_bold9pt7b,
        &crate::fonts::arimo_regular14pt7b::Arimo_Bold11pt7b,
        &crate::fonts::arimo_regular14pt7b::Arimo_Bold11pt7b,
    );
    tft.set_rotation(1);
    SIM_TFT.init(tft);
}

#[inline(always)]
pub fn with_tft<R>(f: impl FnOnce(&mut Ili9341<'static>) -> R) -> R {
    SIM_TFT.with(|boxed| f(boxed))
}

#[inline(always)]
pub fn try_with_tft<R>(f: impl FnOnce(&mut Ili9341<'static>) -> R) -> Option<R> {
    SIM_TFT.try_with(|boxed| f(boxed))
}

pub fn copy_fb_rgba(out: &mut [u8]) {
    SIM_FB.with(|fb| {
        for (i, &c) in fb.pixels.iter().enumerate() {
            let r = (((c >> 11) & 0x1F) * 255 / 31) as u8;
            let g = (((c >> 5) & 0x3F) * 255 / 63) as u8;
            let b = ((c & 0x1F) * 255 / 31) as u8;
            let base = i * 4;
            out[base] = r;
            out[base + 1] = g;
            out[base + 2] = b;
            out[base + 3] = 255;
        }
    });
}
