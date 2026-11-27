//! Native Rust `DSODisplay` on top of `ili9341::Ili9341`.
//!
//! Modern low-complexity dark-mode layout (320 x 240 landscape, RGB565):
//! - Waveform & grid: `x = 0..240`, `y = 10..210` (`DSO_WAVEFORM_OFFSET = 10`, `200` px tall)
//! - Right stats panel: `x = 242..320`, `y = 0..219` (`TRIG` pill, `MnMx`, `Freq`, `Trigg`, `Offset`)
//! - Bottom control bar: `x = 0..320`, `y = 220..240` (`Volt`, `Time`, `Trigger`, `Arming`, `Coupling` pills)

use ili9341::ili9341::{FontFamily, Ili9341};

pub struct DSODisplay;

#[inline(always)]
fn disp() -> DsoDisplayNative<'static, 'static> {
    DsoDisplayNative::new(unsafe { crate::dso_tft::rust_tft() })
}

impl DSODisplay {
    pub fn draw_auto_setup() {
        disp().draw_auto_setup();
    }

    pub fn draw_auto_setup_step(step: i32) {
        disp().draw_auto_setup_step(step);
    }

    pub fn draw_fq(fq: i32) {
        disp().draw_fq(fq);
    }

    pub fn draw_wave_form(data: &[u8]) {
        disp().draw_wave_form(data.len(), data);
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

const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16) >> 3) << 11) | (((g as u16) >> 2) << 5) | ((b as u16) >> 3)
}

const SCREEN_W: usize = 320;
const SCREEN_H: usize = 240;

const BG_MAIN: u16 = rgb565(0x0D, 0x11, 0x17);
const BG_PANEL: u16 = rgb565(0x13, 0x19, 0x22);
const BG_BAR: u16 = rgb565(0x0F, 0x14, 0x1C);
const BORDER_SUBTLE: u16 = rgb565(0x26, 0x30, 0x40);

const GRID_LINE: u16 = rgb565(0x1E, 0x26, 0x33);
const GRID_CENTER: u16 = rgb565(0x33, 0x41, 0x55);

const TRACE_YELLOW: u16 = rgb565(0xFA, 0xCC, 0x15);
const TRACE_CLIP_RED: u16 = rgb565(0xEF, 0x44, 0x44);
const TRIG_LINE_CYAN: u16 = rgb565(0x38, 0xBD, 0xF8);

const TEXT_PRIMARY: u16 = rgb565(0xF8, 0xFA, 0xFC);
const TEXT_MUTED: u16 = rgb565(0x7C, 0x8B, 0xA1);
const TEXT_BAR_INACTIVE: u16 = rgb565(0xCB, 0xD5, 0xE1);

const PILL_INACTIVE: u16 = rgb565(0x1A, 0x22, 0x30);
const PILL_ACTIVE: u16 = rgb565(0x25, 0x63, 0xEB);
const STATUS_GREEN: u16 = rgb565(0x22, 0xC5, 0x5E);
const STATUS_RED: u16 = rgb565(0xEF, 0x44, 0x44);

const DSO_WAVEFORM_WIDTH: usize = 240;
const DSO_WAVEFORM_HEIGHT: usize = 200;
const DSO_WAVEFORM_OFFSET: usize = (SCREEN_H - DSO_WAVEFORM_HEIGHT) / 4; // 10
const SCALE_STEP: usize = 20;
const C_X: usize = 12;
const C_Y: usize = 10;

const DSO_CHAR_HEIGHT: usize = 20;
const DSO_HEIGHT_OFFSET: usize = 1;
const DSO_INFO_START_COLUMN: usize = 242;
const BAR_HEIGHT: usize = 21;
const BAR_Y: usize = SCREEN_H - BAR_HEIGHT; // 219 (1px divider at 219, pills at 221..239)
const BG_STATS_HEIGHT: usize = BAR_Y;

const PILL_MARGIN_X: usize = 2;
const PILL_STRIDE_X: usize = 64;
const PILL_WIDTH: usize = 60;
const PILL_HEIGHT: usize = 18;
const PILL_Y: usize = BAR_Y + 2;

const LED_X_OFFSET: usize = 8;
const LED_Y_OFFSET: usize = 3;
const LED_WIDTH: usize = SCREEN_W - DSO_INFO_START_COLUMN - LED_X_OFFSET * 2;
const LED_HEIGHT: usize = 15;

const AUTOCAL_BOX_WIDTH: usize = 200;
const AUTOCAL_BOX_HEIGHT: usize = 80;
const AUTOCAL_BORDER: usize = 10;

const MIN_ROW: usize = 0;
const MAX_ROW: usize = 1;
const FREQ_ROW: usize = 2;
const TRIGGER_ROW: usize = 3;
const VOLTAGE_OFFSET_ROW: usize = 4;

const RIGHT_HAND_OFFSET: usize = 1;

const DISPLAY_LINE: [usize; 5] = [
    RIGHT_HAND_OFFSET + 2, // MIN_ROW
    RIGHT_HAND_OFFSET + 3, // MAX_ROW
    RIGHT_HAND_OFFSET + 5, // FREQ_ROW
    RIGHT_HAND_OFFSET + 7, // TRIGGER_ROW
    RIGHT_HAND_OFFSET + 9, // VOLTAGE_OFFSET_ROW
];

const HEADER_LINE: [usize; 6] = [
    RIGHT_HAND_OFFSET + 1,  // MIN_ROW ("MnMx")
    RIGHT_HAND_OFFSET + 1,  // MAX_ROW
    RIGHT_HAND_OFFSET + 4,  // FREQ_ROW ("Freq")
    RIGHT_HAND_OFFSET + 6,  // TRIGGER_ROW ("Trigg")
    RIGHT_HAND_OFFSET + 8,  // VOLTAGE_OFFSET_ROW ("Offset")
    RIGHT_HAND_OFFSET + 10, // ARMING_ROW
];

// Bottom-bar column indices (1-based, matching `DSODisplay::MODE_TYPE` in `dso_display.h`)
const COL_VOLTAGE: usize = 1;
const COL_TIME: usize = 2;
const COL_TRIGGER: usize = 3;
const COL_ARMING: usize = 4;
const COL_STAT_COUPLING: usize = 5;

static mut PREV_POS: [u8; 256] = [120; 256];
static mut PREV_SIZE: [u8; 256] = [1; 256];

#[inline]
fn grid_pixel_color(x: usize, y_rel: usize) -> u16 {
    if y_rel == 0
        || y_rel == DSO_WAVEFORM_HEIGHT - 1
        || y_rel == DSO_WAVEFORM_HEIGHT / 2
        || x == 0
        || x == DSO_WAVEFORM_WIDTH
        || x == DSO_WAVEFORM_WIDTH / 2
    {
        GRID_CENTER
    } else if (x % SCALE_STEP) == 0 || (y_rel % SCALE_STEP) == 0 {
        GRID_LINE
    } else {
        BG_MAIN
    }
}

/// Native Rust `DSODisplay` implementation on top of `ili9341::Ili9341`.
pub struct DsoDisplayNative<'a, 'b> {
    pub tft: &'a mut Ili9341<'b>,
}

impl<'a, 'b> DsoDisplayNative<'a, 'b> {
    pub fn new(tft: &'a mut Ili9341<'b>) -> Self {
        Self { tft }
    }

    pub fn clear_screen(&mut self) {
        self.tft.fill_screen(BG_MAIN);
    }

    pub fn fill_screen(&mut self, color: u16) {
        self.tft.fill_screen(color);
    }

    pub fn cleanup(&mut self) {
        unsafe {
            (*(&raw mut PREV_POS)).fill(120);
            (*(&raw mut PREV_SIZE)).fill(1);
        }
        self.tft.set_text_color(TEXT_PRIMARY, BG_MAIN);
        self.tft.fill_screen(BG_MAIN);
    }

    pub fn print_string(&mut self, x: usize, y: usize, text: &str) {
        self.tft.set_font_size(FontFamily::MediumFont);
        self.tft.set_text_color(TEXT_PRIMARY, BG_MAIN);
        self.tft.print(x, y, text);
        self.tft.set_font_size(FontFamily::SmallFont);
    }

    pub fn draw_grid(&mut self) {
        for i in 0..=C_Y {
            self.tft.hline(
                0,
                SCALE_STEP * i + DSO_WAVEFORM_OFFSET,
                SCALE_STEP * C_X,
                GRID_LINE,
            );
        }
        for i in 0..=C_X {
            self.tft.vline(
                SCALE_STEP * i,
                DSO_WAVEFORM_OFFSET,
                SCALE_STEP * C_Y,
                GRID_LINE,
            );
        }

        // Border and center cross in brighter slate
        self.tft
            .hline(0, DSO_WAVEFORM_OFFSET, SCALE_STEP * C_X, GRID_CENTER);
        self.tft.hline(
            0,
            DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT - 1,
            SCALE_STEP * C_X,
            GRID_CENTER,
        );
        self.tft.hline(
            0,
            DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT / 2,
            SCALE_STEP * C_X,
            GRID_CENTER,
        );
        self.tft
            .vline(0, DSO_WAVEFORM_OFFSET, SCALE_STEP * C_Y, GRID_CENTER);
        self.tft.vline(
            C_X * SCALE_STEP,
            DSO_WAVEFORM_OFFSET,
            SCALE_STEP * C_Y,
            GRID_CENTER,
        );
        self.tft.vline(
            (C_X * SCALE_STEP) / 2,
            DSO_WAVEFORM_OFFSET,
            SCALE_STEP * C_Y,
            GRID_CENTER,
        );
    }

    pub fn draw_triggered(&mut self, triggered: bool) {
        let pill_color = if triggered { STATUS_GREEN } else { STATUS_RED };
        let fg = if triggered { BG_MAIN } else { TEXT_PRIMARY };
        self.tft.centered_button(
            DSO_INFO_START_COLUMN + LED_X_OFFSET,
            LED_Y_OFFSET,
            LED_WIDTH,
            LED_HEIGHT,
            "TRIG",
            fg,
            pill_color,
            BG_PANEL,
        );
        self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    fn erase_vertical_span(&mut self, x: usize, y_rel_start: usize, sz: usize) {
        let mut buf = [0u16; DSO_WAVEFORM_HEIGHT];
        let count = sz.min(DSO_WAVEFORM_HEIGHT.saturating_sub(y_rel_start));
        if count == 0 {
            return;
        }
        for (k, slot) in buf.iter_mut().enumerate().take(count) {
            *slot = grid_pixel_color(x, y_rel_start + k);
        }
        self.tft
            .square_with_column(x, y_rel_start + DSO_WAVEFORM_OFFSET, &buf[..count]);
    }

    pub fn draw_wave_form(&mut self, count: usize, data: &[u8]) {
        let n = count.min(DSO_WAVEFORM_WIDTH).min(data.len());
        if n < 3 {
            return;
        }
        let prev_pos = unsafe { &mut *(&raw mut PREV_POS) };
        let prev_size = unsafe { &mut *(&raw mut PREV_SIZE) };

        let mut last = (data[0] as usize).min(DSO_WAVEFORM_HEIGHT - 1);

        for j in 1..(n - 1) {
            let mut color = TRACE_YELLOW;
            let mut next = data[j] as usize;
            if next == 0 {
                next = 1;
                color = TRACE_CLIP_RED;
            }
            if next >= DSO_WAVEFORM_HEIGHT {
                next = DSO_WAVEFORM_HEIGHT - 1;
                color = TRACE_CLIP_RED;
            }

            let start = last.min(next);
            let sz = last.abs_diff(next).max(1);

            self.erase_vertical_span(j, prev_pos[j] as usize, prev_size[j] as usize);
            self.tft.vline(j, start + DSO_WAVEFORM_OFFSET, sz, color);

            prev_pos[j] = start as u8;
            prev_size[j] = sz as u8;
            last = next;
        }
    }

    fn draw_info_header(&mut self, row: usize, info: &str) {
        let y_txt = DSO_HEIGHT_OFFSET + HEADER_LINE[row] * DSO_CHAR_HEIGHT - 4;
        self.tft.set_text_color(TEXT_MUTED, BG_PANEL);
        self.tft.print(DSO_INFO_START_COLUMN + 6, y_txt, info);
    }

    pub fn draw_stats_background(&mut self) {
        // Right sidebar background + 1px divider
        self.tft.square(
            BG_PANEL,
            DSO_INFO_START_COLUMN,
            0,
            SCREEN_W - DSO_INFO_START_COLUMN,
            BG_STATS_HEIGHT,
        );
        self.tft
            .vline(DSO_INFO_START_COLUMN, 0, BG_STATS_HEIGHT, BORDER_SUBTLE);

        // Bottom control bar background + 1px top divider
        self.tft.square(BG_BAR, 0, BAR_Y, SCREEN_W, BAR_HEIGHT);
        self.tft.hline(0, BAR_Y, SCREEN_W, BORDER_SUBTLE);

        self.draw_info_header(MIN_ROW, "MnMx");
        self.draw_info_header(FREQ_ROW, "Freq");
        self.draw_info_header(TRIGGER_ROW, "Trigg");
        self.draw_info_header(VOLTAGE_OFFSET_ROW, "Offset");
        self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn draw_voltage_trigger(&mut self, draw: bool, line: i32) {
        let y = ((DSO_WAVEFORM_HEIGHT / 2 + DSO_WAVEFORM_OFFSET) as i32 - line)
            .clamp(1, (DSO_WAVEFORM_HEIGHT - 1) as i32) as usize;
        if draw {
            self.tft
                .hline(1, 1 + y, DSO_WAVEFORM_WIDTH - 2, TRIG_LINE_CYAN);
        } else {
            let y_rel = (1 + y).saturating_sub(DSO_WAVEFORM_OFFSET);
            let mut row_pixels = [0u16; DSO_WAVEFORM_WIDTH];
            for (x, slot) in row_pixels.iter_mut().enumerate() {
                *slot = grid_pixel_color(x, y_rel);
            }
            self.tft.send_data(0, 1 + y, &row_pixels);
        }
    }

    pub fn draw_vertical_trigger(&mut self, draw: bool, column: i32) {
        let x = column.clamp(0, (DSO_WAVEFORM_WIDTH - 1) as i32) as usize;
        if draw {
            self.tft.vline(
                x,
                DSO_WAVEFORM_OFFSET + 1,
                DSO_WAVEFORM_HEIGHT - 1,
                TRACE_CLIP_RED,
            );
        } else {
            self.erase_vertical_span(x, 1, DSO_WAVEFORM_HEIGHT - 1);
        }
    }

    pub fn draw_auto_setup(&mut self) {
        self.tft.fill_round_rect(
            SCREEN_W / 2 - AUTOCAL_BOX_WIDTH / 2,
            SCREEN_H / 2 - AUTOCAL_BOX_HEIGHT / 2,
            AUTOCAL_BOX_WIDTH,
            AUTOCAL_BOX_HEIGHT,
            4,
            BORDER_SUBTLE,
            BG_PANEL,
        );
    }

    pub fn draw_auto_setup_step(&mut self, step: i32) {
        let pg = ((AUTOCAL_BOX_WIDTH - AUTOCAL_BORDER * 2) * (step.clamp(0, 3) as usize)) / 3;
        if pg < 8 {
            return;
        }
        self.tft.fill_round_rect(
            SCREEN_W / 2 - AUTOCAL_BOX_WIDTH / 2 + AUTOCAL_BORDER,
            SCREEN_H / 2 - AUTOCAL_BOX_HEIGHT / 2 + AUTOCAL_BORDER,
            pg,
            AUTOCAL_BOX_HEIGHT - AUTOCAL_BORDER * 2,
            4,
            PILL_ACTIVE,
            PILL_ACTIVE,
        );
    }

    // --- Bottom bar (`y = 221..239`): 5 flat rounded pills ---
    fn generic_bottom_draw(&mut self, column: usize, text: &str, highlight: bool, accent_fg: u16) {
        let x = PILL_MARGIN_X + (column - 1) * PILL_STRIDE_X;
        if x >= SCREEN_W {
            return;
        }
        let w = PILL_WIDTH.min(SCREEN_W - x);
        let fg = if highlight { TEXT_PRIMARY } else { accent_fg };
        let button_color = if highlight {
            PILL_ACTIVE
        } else {
            PILL_INACTIVE
        };
        self.tft
            .centered_button(x, PILL_Y, w, PILL_HEIGHT, text, fg, button_color, BG_BAR);
        self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn draw_volt(&mut self, text: &str, highlight: bool) {
        self.generic_bottom_draw(COL_VOLTAGE, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_time(&mut self, text: &str, highlight: bool) {
        self.generic_bottom_draw(COL_TIME, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_trigger(&mut self, text: &str, highlight: bool) {
        self.generic_bottom_draw(COL_TRIGGER, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_arming(&mut self, text: &str, highlight: bool) {
        self.generic_bottom_draw(COL_ARMING, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_coupling(&mut self, text: &str, highlight: bool) {
        self.generic_bottom_draw(COL_STAT_COUPLING, text, highlight, STATUS_GREEN);
    }

    // --- Right-hand measurement values (`x = 248..319`) ---
    fn print_measurement(&mut self, row: usize, val: f32) {
        let mut buf = [0u8; 24];
        let s = fmt_pretty_volt(val, &mut buf);
        let y = DSO_HEIGHT_OFFSET + DISPLAY_LINE[row] * DSO_CHAR_HEIGHT - 5;
        let x = DSO_INFO_START_COLUMN + 6;
        self.tft.set_cursor(x, y);
        self.tft.print_up_to(s, SCREEN_W - 2 - x);
    }

    pub fn draw_fq(&mut self, fq: i32) {
        let y_cursor = DSO_HEIGHT_OFFSET + DISPLAY_LINE[FREQ_ROW] * DSO_CHAR_HEIGHT - 5;
        let x = DSO_INFO_START_COLUMN + 6;
        if fq == 0 {
            let y_box = DSO_HEIGHT_OFFSET + (DISPLAY_LINE[FREQ_ROW] - 1) * DSO_CHAR_HEIGHT;
            self.tft
                .square(BG_PANEL, x, y_box, SCREEN_W - 2 - x, DSO_CHAR_HEIGHT);
            self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
            self.tft.print(x, y_cursor, "-");
            return;
        }
        let mut buf = [0u8; 24];
        let s = fmt_fq(fq, &mut buf);
        self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
        self.tft.set_cursor(x, y_cursor);
        self.tft.print_up_to(s, SCREEN_W - 2 - x);
    }

    pub fn draw_min_max(&mut self, mn: f32, mx: f32) {
        self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
        self.print_measurement(MIN_ROW, mn);
        self.print_measurement(MAX_ROW, mx);
    }

    pub fn print_trigger_value(&mut self, volt: f32, hilight: bool) {
        let (fg, bg) = if hilight {
            (TEXT_PRIMARY, PILL_ACTIVE)
        } else {
            (TEXT_PRIMARY, BG_PANEL)
        };
        self.tft.set_text_color(fg, bg);
        self.print_measurement(TRIGGER_ROW, volt);
        self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn print_offset_value(&mut self, volt: f32, hilight: bool) {
        let (fg, bg) = if hilight {
            (TEXT_PRIMARY, PILL_ACTIVE)
        } else {
            (TEXT_PRIMARY, BG_PANEL)
        };
        self.tft.set_text_color(fg, bg);
        self.print_measurement(VOLTAGE_OFFSET_ROW, volt);
        self.tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }
}

trait IliColumnExt {
    fn square_with_column(&mut self, x: usize, y: usize, colors: &[u16]);
}

impl<'b> IliColumnExt for Ili9341<'b> {
    fn square_with_column(&mut self, x: usize, y: usize, colors: &[u16]) {
        if colors.is_empty() {
            return;
        }
        let first = colors[0];
        if colors.iter().all(|&c| c == first) {
            self.vline(x, y, colors.len(), first);
        } else {
            for (dy, &c) in colors.iter().enumerate() {
                self.vline(x, y + dy, 1, c);
            }
        }
    }
}

fn fmt_signed_3digits<'a>(mut val: i32, suffix: u8, buf: &'a mut [u8; 24]) -> &'a str {
    let mut idx = 0;
    if val < 0 {
        buf[idx] = b'-';
        idx += 1;
        val = -val;
    }
    let hundreds = ((val / 100) % 10) as u8;
    let tens = ((val / 10) % 10) as u8;
    let ones = (val % 10) as u8;
    if val >= 1000 {
        let thousands = ((val / 1000) % 10) as u8;
        buf[idx] = b'0' + thousands;
        idx += 1;
    }
    buf[idx] = b'0' + hundreds;
    buf[idx + 1] = b'0' + tens;
    buf[idx + 2] = b'0' + ones;
    buf[idx + 3] = suffix;
    idx += 4;
    core::str::from_utf8(&buf[..idx]).unwrap_or("")
}

fn fmt_float_02_2<'a>(
    mut value: f32,
    post_digit: usize,
    suffix: &str,
    buf: &'a mut [u8; 24],
) -> &'a str {
    let mut idx = 0;
    if value < 0.0 {
        buf[idx] = b'-';
        idx += 1;
        value = -value;
    }
    value += 0.005;
    let mut int_part = value as i32;
    let mut frac_part = ((value - (int_part as f32)) * 100.0) as i32;
    if frac_part >= 100 {
        frac_part = 0;
        int_part += 1;
    }
    if int_part == 0 {
        buf[idx] = b'0';
        buf[idx + 1] = b'0';
        idx += 2;
    } else {
        let mut started = false;
        for &div in &[1000, 100, 10] {
            if int_part >= div {
                started = true;
            }
            if started {
                let d = (int_part / div) as u8;
                buf[idx] = b'0' + d;
                idx += 1;
                int_part -= (d as i32) * div;
            }
        }
        buf[idx] = b'0' + (int_part as u8);
        idx += 1;
    }
    buf[idx] = b'.';
    idx += 1;
    buf[idx] = b'0' + ((frac_part / 10) as u8);
    idx += 1;
    if post_digit >= 2 {
        buf[idx] = b'0' + ((frac_part % 10) as u8);
        idx += 1;
    }
    for &b in suffix.as_bytes() {
        if idx < buf.len() {
            buf[idx] = b;
            idx += 1;
        }
    }
    core::str::from_utf8(&buf[..idx]).unwrap_or("")
}

fn fmt_pretty_volt<'a>(x: f32, buf: &'a mut [u8; 24]) -> &'a str {
    let a = x.abs();
    if a < 0.8 {
        if a < 0.000_001 {
            "0"
        } else if a < 0.001 {
            fmt_signed_3digits((x * 1_000_000.0) as i32, b'u', buf)
        } else {
            fmt_signed_3digits((x * 1_000.0) as i32, b'm', buf)
        }
    } else {
        fmt_float_02_2(x, 2, "", buf)
    }
}

fn fmt_fq<'a>(fq: i32, buf: &'a mut [u8; 24]) -> &'a str {
    if fq > 1_100_000 {
        fmt_float_02_2((fq as f32) / 1_000_000.0, 1, "M", buf)
    } else if fq > 1_100 {
        fmt_float_02_2((fq as f32) / 1_000.0, 1, "K", buf)
    } else {
        let mut v = fq.max(0);
        let mut pos = buf.len();
        if v == 0 {
            return "0";
        }
        while v > 0 && pos > 0 {
            pos -= 1;
            buf[pos] = b'0' + (v % 10) as u8;
            v /= 10;
        }
        core::str::from_utf8(&buf[pos..]).unwrap_or("")
    }
}
