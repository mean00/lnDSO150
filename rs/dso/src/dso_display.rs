//! Native Rust `DSODisplay` on top of `ili9341::Ili9341`.
//!
//! Modern low-complexity dark-mode layout (320 x 240 landscape, RGB565):
//! - Waveform & grid: `x = 0..240`, `y = 10..210` (`DSO_WAVEFORM_OFFSET = 10`, `200` px tall)
//! - Right stats panel: `x = 242..320`, `y = 0..219` (`TRIG` pill, `MnMx`, `Freq`, `Trigg`, `Offset`)
//! - Bottom control bar: `x = 0..320`, `y = 220..240` (`Volt`, `Time`, `Trigger`, `Arming`, `Coupling` pills)
#![allow(static_mut_refs)]
use ili9341::ili9341::{FontFamily, Ili9341};
pub struct DSODisplay;
use crate::dso_display_const::*;

struct LocalData {
    prev_pos: [u8; 256],
    prev_size: [u8; 256],
    inited: bool,
    tft: Option<&'static mut Ili9341<'static>>,
}
static mut LOCAL_DATA: LocalData = LocalData {
    prev_pos: [0; 256],
    prev_size: [0; 256],
    inited: false,
    tft: None,
};

//#[inline]
//fn local_ref() -> &'static mut LocalData {
//unsafe { &mut (*(&raw mut LOCAL_DATA)) }
//}

#[inline]
fn tft() -> &'static mut Ili9341<'static> {
    unsafe {
        let data = &mut *core::ptr::addr_of_mut!(LOCAL_DATA);
        match data.tft.as_mut() {
            Some(t) => t,
            None => panic!("oops"),
        }
    }
}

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
    } else if x.is_multiple_of(SCALE_STEP) || y_rel.is_multiple_of(SCALE_STEP) {
        GRID_LINE
    } else {
        BG_MAIN
    }
}
#[inline]
fn prev_pos() -> &'static mut [u8; 256] {
    unsafe { &mut LOCAL_DATA.prev_pos }
}
#[inline]
fn prev_size() -> &'static mut [u8; 256] {
    unsafe { &mut LOCAL_DATA.prev_size }
}
impl DSODisplay {
    pub fn new(t: &'static mut Ili9341) -> Self {
        unsafe {
            LOCAL_DATA.tft = Some(t);
            LOCAL_DATA.inited = true;
        }
        DSODisplay {}
    }
    pub fn clear_screen() {
        tft().fill_screen(BG_MAIN);
    }

    pub fn fill_screen(color: u16) {
        tft().fill_screen(color);
    }

    pub fn cleanup() {
        prev_pos().fill(120);
        prev_size().fill(1);
        let t = tft();
        t.set_text_color(TEXT_PRIMARY, BG_MAIN);
        t.fill_screen(BG_MAIN);
    }

    pub fn print_string(x: usize, y: usize, text: &str) {
        let t = tft();
        t.set_font_size(FontFamily::MediumFont);
        t.set_text_color(TEXT_PRIMARY, BG_MAIN);
        t.print(x, y, text);
        t.set_font_size(FontFamily::SmallFont);
    }

    pub fn draw_grid() {
        let t = tft();
        for i in 0..=C_Y {
            t.hline(
                0,
                SCALE_STEP * i + DSO_WAVEFORM_OFFSET,
                SCALE_STEP * C_X,
                GRID_LINE,
            );
        }
        for i in 0..=C_X {
            t.vline(
                SCALE_STEP * i,
                DSO_WAVEFORM_OFFSET,
                SCALE_STEP * C_Y,
                GRID_LINE,
            );
        }

        // Border and center cross in brighter slate
        t.hline(0, DSO_WAVEFORM_OFFSET, SCALE_STEP * C_X, GRID_CENTER);
        t.hline(
            0,
            DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT - 1,
            SCALE_STEP * C_X,
            GRID_CENTER,
        );
        t.hline(
            0,
            DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT / 2,
            SCALE_STEP * C_X,
            GRID_CENTER,
        );
        t.vline(0, DSO_WAVEFORM_OFFSET, SCALE_STEP * C_Y, GRID_CENTER);
        t.vline(
            C_X * SCALE_STEP,
            DSO_WAVEFORM_OFFSET,
            SCALE_STEP * C_Y,
            GRID_CENTER,
        );
        t.vline(
            (C_X * SCALE_STEP) / 2,
            DSO_WAVEFORM_OFFSET,
            SCALE_STEP * C_Y,
            GRID_CENTER,
        );
    }

    pub fn draw_triggered(triggered: bool) {
        let pill_color = if triggered { STATUS_GREEN } else { STATUS_RED };
        let fg = if triggered { BG_MAIN } else { TEXT_PRIMARY };
        let t = tft();
        t.centered_button(
            DSO_INFO_START_COLUMN + LED_X_OFFSET,
            LED_Y_OFFSET,
            LED_WIDTH,
            LED_HEIGHT,
            "TRIG",
            fg,
            pill_color,
            BG_PANEL,
        );
        t.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    fn erase_vertical_span(x: usize, y_rel_start: usize, sz: usize) {
        let mut buf = [0u16; DSO_WAVEFORM_HEIGHT];
        let count = sz.min(DSO_WAVEFORM_HEIGHT.saturating_sub(y_rel_start));
        if count == 0 {
            return;
        }
        for (k, slot) in buf.iter_mut().enumerate().take(count) {
            *slot = grid_pixel_color(x, y_rel_start + k);
        }
        tft().square_with_column(x, y_rel_start + DSO_WAVEFORM_OFFSET, &buf[..count]);
    }

    pub fn draw_wave_form(data: &[u8]) {
        let n = data.len().min(DSO_WAVEFORM_WIDTH);
        if n < 3 {
            return;
        }

        let mut last = (data[0] as usize).min(DSO_WAVEFORM_HEIGHT - 1);
        let prev_pos = prev_pos();
        let prev_size = prev_size();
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

            Self::erase_vertical_span(j, prev_pos[j] as usize, prev_size[j] as usize);
            tft().vline(j, start + DSO_WAVEFORM_OFFSET, sz, color);

            prev_pos[j] = start as u8;
            prev_size[j] = sz as u8;
            last = next;
        }
    }

    fn draw_info_header(row: usize, info: &str) {
        let y_txt = DSO_HEIGHT_OFFSET + HEADER_LINE[row] * DSO_CHAR_HEIGHT - 4;
        let t = tft();
        t.set_text_color(TEXT_MUTED, BG_PANEL);
        t.print(DSO_INFO_START_COLUMN + 6, y_txt, info);
    }

    pub fn draw_stats_background() {
        // Right sidebar background + 1px divider
        let t = tft();
        t.square(
            BG_PANEL,
            DSO_INFO_START_COLUMN,
            0,
            SCREEN_W - DSO_INFO_START_COLUMN,
            BG_STATS_HEIGHT,
        );
        t.vline(DSO_INFO_START_COLUMN, 0, BG_STATS_HEIGHT, BORDER_SUBTLE);

        // Bottom control bar background + 1px top divider
        t.square(BG_BAR, 0, BAR_Y - 3, SCREEN_W, SCREEN_H - (BAR_Y - 3));
        t.hline(0, BAR_Y - 3, SCREEN_W, BORDER_SUBTLE);

        Self::draw_info_header(MIN_ROW, "MnMx");
        Self::draw_info_header(FREQ_ROW, "Freq");
        Self::draw_info_header(TRIGGER_ROW, "Trigg");
        Self::draw_info_header(VOLTAGE_OFFSET_ROW, "Offset");
        t.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn draw_voltage_trigger(draw: bool, line: i32) {
        let y = ((DSO_WAVEFORM_HEIGHT / 2 + DSO_WAVEFORM_OFFSET) as i32 - line)
            .clamp(1, (DSO_WAVEFORM_HEIGHT - 1) as i32) as usize;
        if draw {
            tft().hline(1, 1 + y, DSO_WAVEFORM_WIDTH - 2, TRIG_LINE_CYAN);
        } else {
            let y_rel = (1 + y).saturating_sub(DSO_WAVEFORM_OFFSET);
            let mut row_pixels = [0u16; DSO_WAVEFORM_WIDTH];
            for (x, slot) in row_pixels.iter_mut().enumerate() {
                *slot = grid_pixel_color(x, y_rel);
            }
            tft().send_data(0, 1 + y, &row_pixels);
        }
    }

    pub fn draw_vertical_trigger(draw: bool, column: i32) {
        let x = column.clamp(0, (DSO_WAVEFORM_WIDTH - 1) as i32) as usize;
        if draw {
            tft().vline(
                x,
                DSO_WAVEFORM_OFFSET + 1,
                DSO_WAVEFORM_HEIGHT - 1,
                TRACE_CLIP_RED,
            );
        } else {
            Self::erase_vertical_span(x, 1, DSO_WAVEFORM_HEIGHT - 1);
        }
    }

    pub fn draw_auto_setup() {
        tft().fill_round_rect(
            SCREEN_W / 2 - AUTOCAL_BOX_WIDTH / 2,
            SCREEN_H / 2 - AUTOCAL_BOX_HEIGHT / 2,
            AUTOCAL_BOX_WIDTH,
            AUTOCAL_BOX_HEIGHT,
            4,
            BORDER_SUBTLE,
            BG_PANEL,
        );
    }

    pub fn draw_auto_setup_step(step: i32) {
        let pg = ((AUTOCAL_BOX_WIDTH - AUTOCAL_BORDER * 2) * (step.clamp(0, 3) as usize)) / 3;
        if pg < 8 {
            return;
        }
        tft().fill_round_rect(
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
    fn generic_bottom_draw(column: usize, text: &str, highlight: bool, accent_fg: u16) {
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
        tft().centered_button(x, PILL_Y, w, PILL_HEIGHT, text, fg, button_color, BG_BAR);
        tft().set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn draw_volt(text: &str, highlight: bool) {
        Self::generic_bottom_draw(COL_VOLTAGE, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_time(text: &str, highlight: bool) {
        Self::generic_bottom_draw(COL_TIME, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_trigger(text: &str, highlight: bool) {
        Self::generic_bottom_draw(COL_TRIGGER, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_arming(text: &str, highlight: bool) {
        Self::generic_bottom_draw(COL_ARMING, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_coupling(text: &str, highlight: bool) {
        Self::generic_bottom_draw(COL_STAT_COUPLING, text, highlight, STATUS_GREEN);
    }

    // --- Right-hand measurement values (`x = 248..319`) ---
    fn print_measurement(row: usize, val: f32) {
        let mut buf = [0u8; 24];
        let s = fmt_pretty_volt(val, &mut buf);
        let y = DSO_HEIGHT_OFFSET + DISPLAY_LINE[row] * DSO_CHAR_HEIGHT - 5;
        let x = DSO_INFO_START_COLUMN + 6;
        tft().set_cursor(x, y);
        tft().print_up_to(s, SCREEN_W - 2 - x);
    }

    pub fn draw_fq(fq: i32) {
        let t = tft();
        let y_cursor = DSO_HEIGHT_OFFSET + DISPLAY_LINE[FREQ_ROW] * DSO_CHAR_HEIGHT - 5;
        let x = DSO_INFO_START_COLUMN + 6;
        if fq == 0 {
            let y_box = DSO_HEIGHT_OFFSET + (DISPLAY_LINE[FREQ_ROW] - 1) * DSO_CHAR_HEIGHT;
            t.square(BG_PANEL, x, y_box, SCREEN_W - 2 - x, DSO_CHAR_HEIGHT);
            t.set_text_color(TEXT_PRIMARY, BG_PANEL);
            t.print(x, y_cursor, "-");
            return;
        }
        let mut buf = [0u8; 24];
        let s = fmt_fq(fq, &mut buf);
        t.set_text_color(TEXT_PRIMARY, BG_PANEL);
        t.set_cursor(x, y_cursor);
        t.print_up_to(s, SCREEN_W - 2 - x);
    }

    pub fn draw_min_max(mn: f32, mx: f32) {
        tft().set_text_color(TEXT_PRIMARY, BG_PANEL);
        Self::print_measurement(MIN_ROW, mn);
        Self::print_measurement(MAX_ROW, mx);
    }

    pub fn print_trigger_value(volt: f32, hilight: bool) {
        let (fg, bg) = if hilight {
            (TEXT_PRIMARY, PILL_ACTIVE)
        } else {
            (TEXT_PRIMARY, BG_PANEL)
        };
        tft().set_text_color(fg, bg);
        Self::print_measurement(TRIGGER_ROW, volt);
        tft().set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn print_offset_value(volt: f32, hilight: bool) {
        let (fg, bg) = if hilight {
            (TEXT_PRIMARY, PILL_ACTIVE)
        } else {
            (TEXT_PRIMARY, BG_PANEL)
        };
        tft().set_text_color(fg, bg);
        Self::print_measurement(VOLTAGE_OFFSET_ROW, volt);
        tft().set_text_color(TEXT_PRIMARY, BG_PANEL);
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

fn fmt_signed_3digits(mut val: i32, suffix: u8, buf: &mut [u8; 24]) -> &str {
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

fn fmt_pretty_volt(x: f32, buf: &mut [u8; 24]) -> &str {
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

fn fmt_fq(fq: i32, buf: &mut [u8; 24]) -> &str {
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
