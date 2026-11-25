//! Direct FFI bindings to C++ `DSODisplay` static methods via Itanium mangled symbols.

unsafe extern "C" {
    #[link_name = "_ZN10DSODisplay13drawAutoSetupEv"]
    fn cpp_draw_auto_setup();

    #[link_name = "_ZN10DSODisplay17drawAutoSetupStepEi"]
    fn cpp_draw_auto_setup_step(step: i32);

    #[link_name = "_ZN10DSODisplay6drawFqEi"]
    fn cpp_draw_fq(fq: i32);

    #[link_name = "_ZN10DSODisplay12drawWaveFormEiPKh"]
    fn cpp_draw_wave_form(count: i32, data: *const u8);

    #[link_name = "_ZN10DSODisplay10drawMinMaxEff"]
    fn cpp_draw_min_max(mn: f32, mx: f32);

    #[link_name = "_ZN10DSODisplay13drawTriggeredEb"]
    fn cpp_draw_triggered(triggered: bool);

    #[link_name = "_ZN10DSODisplay7cleanupEv"]
    fn cpp_cleanup();

    #[link_name = "_ZN10DSODisplay8drawGridEv"]
    fn cpp_draw_grid();

    #[link_name = "_ZN10DSODisplay19drawStatsBackGroundEv"]
    fn cpp_draw_stats_background();

    #[link_name = "_ZN10DSODisplay12drawCouplingEPKcb"]
    fn cpp_draw_coupling(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay11drawTriggerEPKcb"]
    fn cpp_draw_trigger(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay8drawVoltEPKcb"]
    fn cpp_draw_volt(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay16printOffsetValueEfb"]
    fn cpp_print_offset_value(v: f32, inverted: bool);

    #[link_name = "_ZN10DSODisplay18drawVoltageTriggerEbi"]
    fn cpp_draw_voltage_trigger(draw: bool, line: i32);

    #[link_name = "_ZN10DSODisplay17printTriggerValueEfb"]
    fn cpp_print_trigger_value(v: f32, inverted: bool);

    #[link_name = "_ZN10DSODisplay8drawTimeEPKcb"]
    fn cpp_draw_time(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay10drawArmingEPKcb"]
    fn cpp_draw_arming(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay11clearScreenEv"]
    fn cpp_clear_screen();

    #[link_name = "_ZN10DSODisplay11printStringEiiPKc"]
    fn cpp_print_string(x: i32, y: i32, text: *const u8);
}

pub struct DSODisplay;

impl DSODisplay {
    fn cstr_to_str<'a>(p: *const u8) -> &'a str {
        if p.is_null() {
            return "";
        }
        unsafe { core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("") }
    }

    pub fn draw_auto_setup() {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_auto_setup());
    }

    pub fn draw_auto_setup_step(step: i32) {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_auto_setup_step(step));
    }

    pub fn draw_fq(fq: i32) {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_fq(fq));
    }

    pub fn draw_wave_form(count: i32, data: *const u8) {
        if data.is_null() || count <= 0 {
            return;
        }
        let slice = unsafe { core::slice::from_raw_parts(data, count as usize) };
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_wave_form(count as usize, slice));
    }

    pub fn draw_min_max(mn: f32, mx: f32) {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_min_max(mn, mx));
    }

    pub fn draw_triggered(triggered: bool) {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_triggered(triggered));
    }

    pub fn cleanup() {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).cleanup());
    }

    pub fn draw_grid() {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_grid());
    }

    pub fn draw_stats_background() {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_stats_background());
    }

    pub fn draw_coupling(text: *const u8, inverted: bool) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_coupling(s, inverted));
    }

    pub fn draw_trigger(text: *const u8, inverted: bool) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_trigger(s, inverted));
    }

    pub fn draw_volt(text: *const u8, inverted: bool) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_volt(s, inverted));
    }

    pub fn print_offset_value(v: f32, inverted: bool) {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).print_offset_value(v, inverted));
    }

    pub fn draw_voltage_trigger(draw: bool, line: i32) {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_voltage_trigger(draw, line));
    }

    pub fn print_trigger_value(v: f32, inverted: bool) {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).print_trigger_value(v, inverted));
    }

    pub fn draw_time(text: *const u8, inverted: bool) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_time(s, inverted));
    }

    pub fn draw_arming(text: *const u8, inverted: bool) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).draw_arming(s, inverted));
    }

    pub fn clear_screen() {
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).clear_screen());
    }

    pub fn print_string(x: i32, y: i32, text: *const u8) {
        let s = Self::cstr_to_str(text);
        crate::ili_8bit::with_rust_tft(|tft| DsoDisplayNative::new(tft).print_string(x.max(0) as usize, y.max(0) as usize, s));
    }
}

use ili9341::access::Ili9341Access;
use ili9341::ili9341::Ili9341;

const ILI_BLACK: u16 = 0x0000;
const ILI_WHITE: u16 = 0xFFFF;
const ILI_GREEN: u16 = 0x07E0;
const ILI_RED: u16 = 0xF800;
const ILI_YELLOW: u16 = 0xFFE0;

/// Native Rust `DSODisplay` implementation on top of `ili9341::Ili9341`.
pub struct DsoDisplayNative<'a, A: Ili9341Access> {
    pub tft: &'a mut Ili9341<A>,
    prev_pos: [u8; 256],
    prev_size: [u8; 256],
}

impl<'a, A: Ili9341Access> DsoDisplayNative<'a, A> {
    pub fn new(tft: &'a mut Ili9341<A>) -> Self {
        Self {
            tft,
            prev_pos: [0; 256],
            prev_size: [0; 256],
        }
    }

    pub fn clear_screen(&mut self) {
        self.tft.fill_screen(ILI_BLACK);
    }

    pub fn cleanup(&mut self) {
        self.prev_pos.fill(0);
        self.prev_size.fill(0);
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
        for i in 0..n {
            let old_p = self.prev_pos[i] as usize;
            let old_s = self.prev_size[i] as usize;
            if old_s > 0 {
                self.tft.square(ILI_BLACK, i, old_p, 1, old_s);
            }
            let y = (data[i] as usize).min(199);
            self.tft.square(ILI_YELLOW, i, y, 1, 2);
            self.prev_pos[i] = y as u8;
            self.prev_size[i] = 2;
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

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_clear_screen() {
    DSODisplay::clear_screen();
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_cleanup() {
    DSODisplay::cleanup();
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_grid() {
    DSODisplay::draw_grid();
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_stats_bg() {
    DSODisplay::draw_stats_background();
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_volt(text: *const u8, inv: bool) {
    DSODisplay::draw_volt(text, inv);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_time(text: *const u8, inv: bool) {
    DSODisplay::draw_time(text, inv);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_trigger(text: *const u8, inv: bool) {
    DSODisplay::draw_trigger(text, inv);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_arming(text: *const u8, inv: bool) {
    DSODisplay::draw_arming(text, inv);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_coupling(text: *const u8, inv: bool) {
    DSODisplay::draw_coupling(text, inv);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_fq(fq: i32) {
    DSODisplay::draw_fq(fq);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_minmax(mn: f32, mx: f32) {
    DSODisplay::draw_min_max(mn, mx);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_waveform(count: i32, data: *const u8) {
    DSODisplay::draw_wave_form(count, data);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_draw_triggered(t: bool) {
    DSODisplay::draw_triggered(t);
}
#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_display_print_string(x: i32, y: i32, text: *const u8) {
    DSODisplay::print_string(x, y, text);
}
