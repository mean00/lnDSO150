//! PC UI simulator for lnDSO150 using `ili9341` (`sim` + `hs`) and `macroquad`.

use std::cell::RefCell;
use std::rc::Rc;

use ili9341::access::Ili9341Access;
use ili9341::ili9341::{FontFamily, Ili9341};
use macroquad::prelude::*;

#[allow(non_upper_case_globals, dead_code)]
#[path = "../../rs/dso/src/fonts/arimo_regular14pt7b.rs"]
mod arimo_regular14pt7b;

#[allow(non_upper_case_globals, dead_code)]
#[path = "../../rs/dso/src/fonts/wareeb9.rs"]
mod wareeb9;

const LCD_W: usize = 320;
const LCD_H: usize = 240;

struct SimFb {
    pixels: Vec<u16>,
    win_x: usize,
    win_y: usize,
    win_w: usize,
    win_h: usize,
    cur_x: usize,
    cur_y: usize,
    hi_byte: Option<u8>,
}

impl SimFb {
    fn new() -> Self {
        Self {
            pixels: vec![0; LCD_W * LCD_H],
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

struct SimAccess {
    fb: Rc<RefCell<SimFb>>,
}

impl Ili9341Access for SimAccess {
    fn send_byte(&mut self, b: u8) {
        let mut fb = self.fb.borrow_mut();
        if let Some(hi) = fb.hi_byte.take() {
            let w = ((hi as u16) << 8) | (b as u16);
            fb.push_word(w);
        } else {
            fb.hi_byte = Some(b);
        }
    }

    fn send_word(&mut self, w: u16) {
        self.fb.borrow_mut().push_word(w);
    }

    fn update_hw_rotation(&mut self, _rotation: usize) {}

    fn set_address(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let mut fb = self.fb.borrow_mut();
        fb.win_x = x;
        fb.win_y = y;
        fb.win_w = w.max(1);
        fb.win_h = h.max(1);
        fb.cur_x = 0;
        fb.cur_y = 0;
        fb.hi_byte = None;
    }

    fn data_begin(&mut self) {}
    fn data_end(&mut self) {}
}

fn rgb565_to_rgba(c: u16) -> [u8; 4] {
    let r = (((c >> 11) & 0x1F) * 255 / 31) as u8;
    let g = (((c >> 5) & 0x3F) * 255 / 63) as u8;
    let b = ((c & 0x1F) * 255 / 31) as u8;
    [r, g, b, 255]
}

fn draw_demo_ui(tft: &mut Ili9341<'_>, phase: f32) {
    tft.fill_screen(0x0000);
    // Grid
    for x in (0..240).step_by(24) {
        tft.draw_line(x, 20, x, 220, 0x2104);
    }
    for y in (20..220).step_by(20) {
        tft.draw_line(0, y, 240, y, 0x2104);
    }
    // Simulated sine waveform
    let mut prev_y = 120usize;
    for x in 0..240usize {
        let s = ((x as f32) * 0.08 + phase).sin();
        let y = (120.0 - s * 50.0).clamp(22.0, 218.0) as usize;
        if x > 0 {
            let (y0, y1) = if prev_y < y { (prev_y, y) } else { (y, prev_y) };
            tft.draw_line(x, y0, x, y1.max(y0 + 1), 0xFFE0);
        }
        prev_y = y;
    }
    // Sidebar labels
    tft.set_font_size(FontFamily::SmallFont);
    tft.set_text_color(0x07E0, 0x0000);
    tft.print(246, 30, "1V/div");
    tft.print(246, 55, "1ms/div");
    tft.print(246, 80, "Rise");
    tft.print(246, 105, "AC");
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

#[macroquad::main(window_conf)]
async fn main() {
    let fb = Rc::new(RefCell::new(SimFb::new()));
    let access = SimAccess { fb: fb.clone() };
    let mut tft = Ili9341::new(
        240,
        320,
        Box::new(access),
        &wareeb9::waree_bold9pt7b,
        &arimo_regular14pt7b::Arimo_Bold14pt7b,
        &arimo_regular14pt7b::Arimo_Bold14pt7b,
    );
    tft.set_rotation(1);

    let mut rgba = vec![0u8; LCD_W * LCD_H * 4];
    let tex = Texture2D::from_rgba8(LCD_W as u16, LCD_H as u16, &rgba);
    tex.set_filter(FilterMode::Nearest);

    let mut phase = 0.0f32;
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        phase += 0.05;
        draw_demo_ui(&mut tft, phase);

        {
            let fb_ref = fb.borrow();
            for (i, &c) in fb_ref.pixels.iter().enumerate() {
                let p = rgb565_to_rgba(c);
                rgba[i * 4..i * 4 + 4].copy_from_slice(&p);
            }
        }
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
