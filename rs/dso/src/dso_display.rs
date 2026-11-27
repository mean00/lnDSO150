//! Native Rust `DSODisplay` on top of `ili9341::Ili9341`.

pub struct DSODisplay;

#[inline(always)]
fn disp() -> DsoDisplayNative<'static, 'static> {
    DsoDisplayNative::new(unsafe { crate::dso_tft::rust_tft() })
}

impl DSODisplay {
    fn cstr_to_str<'a>(p: *const u8) -> &'a str {
        if p.is_null() {
            return "";
        }
        unsafe { core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("") }
    }

    pub fn draw_auto_setup() {
        disp().draw_auto_setup();
    }

    pub fn draw_auto_setup_step(step: i32) {
        disp().draw_auto_setup_step(step);
    }

    pub fn draw_fq(fq: i32) {
        disp().draw_fq(fq);
    }

    pub fn draw_wave_form(count: i32, data: *const u8) {
        if data.is_null() || count <= 0 {
            return;
        }
        let slice = unsafe { core::slice::from_raw_parts(data, count as usize) };
        disp().draw_wave_form(count as usize, slice);
    }

    pub fn draw_min_max(mn: f32, mx: f32) {
        disp().draw_min_max(mn, mx);
    }

    pub fn draw_triggered(triggered: bool) {
        disp().draw_triggered(triggered);
    }

    pub fn cleanup() {
        disp().cleanup();
    }

    pub fn draw_grid() {
        disp().draw_grid();
    }

    pub fn draw_stats_background() {
        disp().draw_stats_background();
    }

    pub fn draw_coupling(text: &str, inverted: bool) {
        disp().draw_coupling(text, inverted);
    }

    pub fn draw_trigger(text: &str, inverted: bool) {
        disp().draw_trigger(text, inverted);
    }

    pub fn draw_volt(text: &str, inverted: bool) {
        disp().draw_volt(text, inverted);
    }

    pub fn print_offset_value(v: f32, inverted: bool) {
        disp().print_offset_value(v, inverted);
    }

    pub fn draw_voltage_trigger(draw: bool, line: i32) {
        disp().draw_voltage_trigger(draw, line);
    }

    pub fn print_trigger_value(v: f32, inverted: bool) {
        disp().print_trigger_value(v, inverted);
    }

    pub fn draw_time(text: &str, inverted: bool) {
        disp().draw_time(text, inverted);
    }

    pub fn draw_arming(text: &str, inverted: bool) {
        disp().draw_arming(text, inverted);
    }

    pub fn clear_screen() {
        disp().clear_screen();
    }
    pub fn fill_screen(color: u16) {
        disp().fill_screen(color);
    }

    pub fn print_string(x: i32, y: i32, text: &str) {
        disp().print_string(x.max(0) as usize, y.max(0) as usize, text);
    }
}

use ili9341::access::Ili9341Access;
use ili9341::ili9341::Ili9341;

const ILI_BLACK: u16 = 0x0000;
const ILI_WHITE: u16 = 0xFFFF;
const ILI_GREEN: u16 = 0x07E0;
const ILI_RED: u16 = 0xF800;
const ILI_YELLOW: u16 = 0xFFE0;

static mut PREV_POS: [u8; 256] = [0; 256];
static mut PREV_SIZE: [u8; 256] = [0; 256];

/// Native Rust `DSODisplay` implementation on top of `ili9341::Ili9341`.
pub struct DsoDisplayNative<'a, 'b> {
    pub tft: &'a mut Ili9341<'b>,
}

impl<'a, 'b> DsoDisplayNative<'a, 'b> {
    pub fn new(tft: &'a mut Ili9341<'b>) -> Self {
        Self { tft }
    }

    pub fn clear_screen(&mut self) {
        self.tft.fill_screen(ILI_BLACK);
    }
    pub fn fill_screen(&mut self, color: u16) {
        self.tft.fill_screen(color);
    }

    pub fn cleanup(&mut self) {
        unsafe {
            (*(&raw mut PREV_POS)).fill(0);
            (*(&raw mut PREV_SIZE)).fill(0);
        }
        self.tft.fill_screen(ILI_BLACK);
    }

    pub fn print_string(&mut self, x: usize, y: usize, text: &str) {
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
        self.tft.print(x, y, text);
    }

    pub fn draw_grid(&mut self) {
        let mut x = 0;
        while x < 240 {
            self.tft.square(ILI_GREEN, x, 0, 1, 200);
            x += 20;
        }
        let mut y = 0;
        while y < 200 {
            self.tft.square(ILI_GREEN, 0, y, 240, 1);
            y += 20;
        }
    }

    pub fn draw_triggered(&mut self, triggered: bool) {
        let color = if triggered { ILI_GREEN } else { ILI_RED };
        self.tft.square(color, 252, 4, 58, 12);
    }

    pub fn draw_wave_form(&mut self, count: usize, data: &[u8]) {
        let n = count.min(240).min(data.len());
        let prev_pos = unsafe { &mut *(&raw mut PREV_POS) };
        let prev_size = unsafe { &mut *(&raw mut PREV_SIZE) };
        for i in 0..n {
            let old_p = prev_pos[i] as usize;
            let old_s = prev_size[i] as usize;
            if old_s > 0 {
                self.tft.square(ILI_BLACK, i, old_p, 1, old_s);
            }
            let y = (data[i] as usize).min(199);
            self.tft.square(ILI_YELLOW, i, y, 1, 2);
            prev_pos[i] = y as u8;
            prev_size[i] = 2;
        }
    }

    pub fn draw_stats_background(&mut self) {
        self.tft.square(ILI_BLACK, 242, 0, 320 - 242, 220);
    }

    pub fn draw_voltage_trigger(&mut self, draw: bool, line: i32) {
        let y = (100 - line).clamp(0, 199) as usize;
        let color = if draw { ILI_WHITE } else { ILI_BLACK };
        self.tft.square(color, 0, y, 240, 1);
    }

    pub fn draw_vertical_trigger(&mut self, draw: bool, column: i32) {
        let x = column.clamp(0, 239) as usize;
        let color = if draw { ILI_WHITE } else { ILI_BLACK };
        self.tft.square(color, x, 0, 1, 200);
    }

    pub fn draw_auto_setup(&mut self) {
        self.tft.square(ILI_BLACK, 60, 80, 200, 80);
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
        self.tft.print(100, 110, "Auto Setup");
    }

    pub fn draw_auto_setup_step(&mut self, step: i32) {
        let w = ((step.clamp(0, 3) as usize) * 180) / 3;
        self.tft.square(ILI_GREEN, 70, 130, w, 12);
    }

    fn draw_label_box(&mut self, x: usize, y: usize, w: usize, text: &str, inverted: bool) {
        let (fg, bg) = if inverted {
            (ILI_BLACK, ILI_WHITE)
        } else {
            (ILI_WHITE, ILI_BLACK)
        };
        self.tft.square(bg, x, y, w, 20);
        self.tft.set_text_color(fg, bg);
        self.tft.print(x + 2, y + 16, text);
        self.tft.set_text_color(ILI_WHITE, ILI_BLACK);
    }

    pub fn draw_volt(&mut self, text: &str, inverted: bool) {
        self.draw_label_box(242, 20, 78, text, inverted);
    }

    pub fn draw_time(&mut self, text: &str, inverted: bool) {
        self.draw_label_box(242, 40, 78, text, inverted);
    }

    pub fn draw_trigger(&mut self, text: &str, inverted: bool) {
        self.draw_label_box(242, 140, 78, text, inverted);
    }

    pub fn draw_arming(&mut self, text: &str, inverted: bool) {
        self.draw_label_box(242, 200, 78, text, inverted);
    }

    pub fn draw_coupling(&mut self, text: &str, inverted: bool) {
        self.draw_label_box(242, 160, 78, text, inverted);
    }

    pub fn draw_fq(&mut self, fq: i32) {
        let mut buf = [0u8; 24];
        let s = fmt_i32(fq, "Hz", &mut buf);
        self.draw_label_box(242, 120, 78, s, false);
    }

    pub fn draw_min_max(&mut self, mn: f32, mx: f32) {
        let mut buf = [0u8; 24];
        let s_min = fmt_f32_mv(mn, &mut buf);
        self.draw_label_box(242, 60, 78, s_min, false);
        let s_max = fmt_f32_mv(mx, &mut buf);
        self.draw_label_box(242, 80, 78, s_max, false);
    }

    pub fn print_offset_value(&mut self, v: f32, inverted: bool) {
        let mut buf = [0u8; 24];
        let s = fmt_f32_mv(v, &mut buf);
        self.draw_label_box(242, 180, 78, s, inverted);
    }

    pub fn print_trigger_value(&mut self, v: f32, inverted: bool) {
        let mut buf = [0u8; 24];
        let s = fmt_f32_mv(v, &mut buf);
        self.draw_label_box(242, 120, 78, s, inverted);
    }
}

fn fmt_i32<'a>(mut v: i32, suffix: &str, buf: &'a mut [u8; 24]) -> &'a str {
    let mut pos = buf.len();
    for &b in suffix.as_bytes().iter().rev() {
        pos -= 1;
        buf[pos] = b;
    }
    let neg = v < 0;
    if neg {
        v = -v;
    }
    if v == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while v > 0 && pos > 1 {
            pos -= 1;
            buf[pos] = b'0' + (v % 10) as u8;
            v /= 10;
        }
    }
    if neg && pos > 0 {
        pos -= 1;
        buf[pos] = b'-';
    }
    core::str::from_utf8(&buf[pos..]).unwrap_or("")
}

fn fmt_f32_mv<'a>(v: f32, buf: &'a mut [u8; 24]) -> &'a str {
    let mv = (v * 1000.0) as i32;
    fmt_i32(mv, "mV", buf)
}
