//! Native Rust `DSODisplay` on top of `ili9341::Ili9341`.
//!
//! Modern low-complexity dark-mode layout (320 x 240 landscape, RGB565):
//! - Waveform & grid: `x = 0..240`, `y = 10..210` (`DSO_WAVEFORM_OFFSET = 10`, `200` px tall)
//! - Right stats panel: `x = 242..320`, `y = 0..219` (`TRIG` pill, `MnMx`, `Freq`, `Trigg`, `Offset`)
//! - Bottom control bar: `x = 0..320`, `y = 220..240` (`Volt`, `Time`, `Trigger`, `Arming`, `Coupling` pills)
//!
//! # Singleton Pattern & Rationale
//!
//! `DSODisplay` owns only its waveform erase history (`prev_pos`, `prev_size`)
//! in a zero-overhead [`ConstSingleton<DisplayState>`] and borrows the shared
//! panel on demand via [`crate::dso_tft::with_tft`]. It deliberately does
//! **not** cache `&'static mut Ili9341` (which would alias `DsoGfx`/`MenuEngine`
//! and require a discarded `DSODisplay::new(...)` call).
//!
//! Core drawing helpers take `tft: &mut Ili9341<'_>` so compound operations
//! never nest `with_tft` borrows, and `pub(crate) *_on` helpers allow
//! multi-step redraws (e.g. `MainLoop::redraw_everything`) to batch inside a
//! single `with_tft` block.

use ili9341::ili9341::{FontFamily, Ili9341};
use rust_esprit::ConstSingleton;

use crate::dso_display_const::*;
use crate::dso_tft::with_tft;

pub struct DSODisplay;

pub const WAVE_Q2_SHIFT: u32 = 2;
pub const WAVE_Q2_SUBPIXELS: i32 = 1 << WAVE_Q2_SHIFT;
pub const WAVE_Q2_CENTER_BIAS: i32 = WAVE_Q2_SUBPIXELS / 2;
pub const WAVE_Q2_MIN: i32 = WAVE_Q2_CENTER_BIAS;
pub const WAVE_Q2_MAX: i32 =
    ((DSO_WAVEFORM_HEIGHT as i32 - 1) * WAVE_Q2_SUBPIXELS) + WAVE_Q2_CENTER_BIAS;

/// `CASET (5B) + RASET (5B) + RAMWR (1B) = 11B`, so merging across <= 5 gap pixels (`10B`) saves bus bytes.
const SPAN_MERGE_MAX_GAP_PX: usize = 5;
/// Sub-pixel noise deadband (`±2` `Q8.2` units = `±0.5 px`) suppressing 1–2 LSB ADC shimmer.
const SUBPIXEL_HYSTERESIS_Q2: i32 = 2;
/// Soft Wu coverage weights (`ov = 0..=4` quarters -> `(0, 3, 6, 7, 8)` out of `8`) so pixel-boundary
/// crossings keep `>= 6/8` peak intensity instead of dipping to `4/8`.
const OV_WEIGHT_LUT: [i32; 5] = [0, 3, 6, 7, 8];

const BG_PALETTE: [u16; 3] = [BG_MAIN, GRID_LINE, GRID_CENTER];

const fn unpack_rgb565_u32(c: u16) -> (u32, u32, u32) {
    let r5 = ((c >> 11) & 0x1F) as u32;
    let g6 = ((c >> 5) & 0x3F) as u32;
    let b5 = (c & 0x1F) as u32;
    let r8 = (r5 << 3) | (r5 >> 2);
    let g8 = (g6 << 2) | (g6 >> 4);
    let b8 = (b5 << 3) | (b5 >> 2);
    (r8, g8, b8)
}

const fn blend_channel_gamma2(bg: u32, fg: u32, level_0_to_8: u32) -> u8 {
    let inv = 8 - level_0_to_8;
    // Scale by 4 (`2^2`) before `isqrt` so `+ 1` rounds to nearest integer.
    let sq_x4 = ((inv * bg * bg + level_0_to_8 * fg * fg) * 4) / 8;
    let v = (sq_x4.isqrt() + 1) / 2;
    if v > 255 { 255 } else { v as u8 }
}

const fn build_gamma2_lut(fg565: u16) -> [[u16; 9]; 3] {
    let (fr, fg, fb) = unpack_rgb565_u32(fg565);
    let mut table = [[0u16; 9]; 3];
    let mut bi = 0;
    while bi < 3 {
        let bg565 = BG_PALETTE[bi];
        let (br, bg_g, bb) = unpack_rgb565_u32(bg565);
        table[bi][0] = bg565;
        let mut lvl = 1u32;
        while lvl < 8 {
            let r = blend_channel_gamma2(br, fr, lvl);
            let g = blend_channel_gamma2(bg_g, fg, lvl);
            let b = blend_channel_gamma2(bb, fb, lvl);
            table[bi][lvl as usize] = rgb565(r, g, b);
            lvl += 1;
        }
        table[bi][8] = fg565;
        bi += 1;
    }
    table
}

const YELLOW_LUT: [[u16; 9]; 3] = build_gamma2_lut(TRACE_YELLOW);
const RED_LUT: [[u16; 9]; 3] = build_gamma2_lut(TRACE_CLIP_RED);

struct DisplayState {
    prev_pos: [u8; DSO_WAVEFORM_WIDTH],
    prev_size: [u8; DSO_WAVEFORM_WIDTH],
    filt_y_q2: [u16; DSO_WAVEFORM_WIDTH],
    col_levels: [u8; DSO_WAVEFORM_HEIGHT],
    prev_valid: bool,
}

impl DisplayState {
    const fn new() -> Self {
        Self {
            prev_pos: [0; DSO_WAVEFORM_WIDTH],
            prev_size: [0; DSO_WAVEFORM_WIDTH],
            filt_y_q2: [0; DSO_WAVEFORM_WIDTH],
            col_levels: [0; DSO_WAVEFORM_HEIGHT],
            prev_valid: false,
        }
    }
}

static DISPLAY: ConstSingleton<DisplayState> = ConstSingleton::new(DisplayState::new());
static LINE_SCRATCH: ConstSingleton<[u16; DSO_WAVEFORM_WIDTH]> =
    ConstSingleton::new([0; DSO_WAVEFORM_WIDTH]);

#[inline]
fn grid_bg_kind(x: usize, y_rel: usize) -> usize {
    if y_rel == 0
        || y_rel == DSO_WAVEFORM_HEIGHT - 1
        || y_rel == DSO_WAVEFORM_HEIGHT / 2
        || x == 0
        || x == DSO_WAVEFORM_WIDTH
        || x == DSO_WAVEFORM_WIDTH / 2
    {
        2
    } else if x.is_multiple_of(SCALE_STEP) || y_rel.is_multiple_of(SCALE_STEP) {
        1
    } else {
        0
    }
}

#[inline]
fn grid_pixel_color(x: usize, y_rel: usize) -> u16 {
    BG_PALETTE[grid_bg_kind(x, y_rel)]
}

#[inline]
fn stem_intensity_level(h_px: usize) -> i32 {
    if h_px <= 2 {
        8
    } else if h_px <= 5 {
        7
    } else if h_px <= 12 {
        6
    } else if h_px <= 32 {
        5
    } else {
        4
    }
}

/// Branch-free `Q8.2` sub-pixel anti-aliased and slew-graded vertical span from `yp_u16` to `yc_u16`,
/// writing intensity levels (`1..=8`) into `out_levels[..len]` and returning `(y_top, len, clipped)`.
fn compute_column_levels(
    yp_u16: u16,
    yc_u16: u16,
    out_levels: &mut [u8; DSO_WAVEFORM_HEIGHT],
) -> (usize, usize, bool) {
    let yp = yp_u16 as i32;
    let yc = yc_u16 as i32;
    let clipped = yc <= WAVE_Q2_MIN || yc >= WAVE_Q2_MAX;

    let raw_top = yp.min(yc);
    let raw_bot = yp.max(yc);
    let max_q2 = (DSO_WAVEFORM_HEIGHT as i32) * WAVE_Q2_SUBPIXELS;

    let t_q2 = (raw_top - WAVE_Q2_CENTER_BIAS).clamp(0, max_q2 - WAVE_Q2_SUBPIXELS);
    let b_q2 = (raw_bot + WAVE_Q2_CENTER_BIAS).clamp(t_q2 + WAVE_Q2_SUBPIXELS, max_q2);

    let y_top = (t_q2 >> WAVE_Q2_SHIFT) as usize;
    let y_bot = (((b_q2 - 1) >> WAVE_Q2_SHIFT) as usize).min(DSO_WAVEFORM_HEIGHT - 1);
    let h = y_bot - y_top + 1;
    let base_lvl = stem_intensity_level(h);

    for (idx, y) in (y_top..=y_bot).enumerate() {
        let p0 = (y as i32) << WAVE_Q2_SHIFT;
        let p1 = p0 + WAVE_Q2_SUBPIXELS;
        let ov = (p1.min(b_q2) - p0.max(t_q2)).clamp(1, 4) as usize;
        let lvl = ((OV_WEIGHT_LUT[ov] * base_lvl + 4) >> 3).clamp(1, 8) as u8;
        out_levels[idx] = lvl;
    }

    (y_top, h, clipped)
}

impl DSODisplay {
    pub fn clear_screen() {
        with_tft(|tft| tft.fill_screen(BG_MAIN));
    }

    pub fn fill_screen(color: u16) {
        with_tft(|tft| tft.fill_screen(color));
    }

    pub(crate) fn cleanup_on(tft: &mut Ili9341<'_>) {
        DISPLAY.with(|st| {
            st.prev_pos.fill(0);
            st.prev_size.fill(0);
            st.prev_valid = false;
        });
        tft.set_text_color(TEXT_PRIMARY, BG_MAIN);
        tft.fill_screen(BG_MAIN);
    }

    pub fn cleanup() {
        with_tft(Self::cleanup_on);
    }

    pub fn print_string(x: usize, y: usize, text: &str) {
        with_tft(|tft| {
            tft.set_font_size(FontFamily::MediumFont);
            tft.set_text_color(TEXT_PRIMARY, BG_MAIN);
            tft.print(x, y, text);
            tft.set_font_size(FontFamily::SmallFont);
        });
    }

    pub(crate) fn draw_grid_on(tft: &mut Ili9341<'_>) {
        for i in 0..=C_Y {
            tft.hline(
                0,
                SCALE_STEP * i + DSO_WAVEFORM_OFFSET,
                SCALE_STEP * C_X,
                GRID_LINE,
            );
        }
        for i in 0..=C_X {
            tft.vline(
                SCALE_STEP * i,
                DSO_WAVEFORM_OFFSET,
                SCALE_STEP * C_Y,
                GRID_LINE,
            );
        }

        // Border and center cross in brighter slate
        tft.hline(0, DSO_WAVEFORM_OFFSET, SCALE_STEP * C_X, GRID_CENTER);
        tft.hline(
            0,
            DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT - 1,
            SCALE_STEP * C_X,
            GRID_CENTER,
        );
        tft.hline(
            0,
            DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT / 2,
            SCALE_STEP * C_X,
            GRID_CENTER,
        );
        tft.vline(0, DSO_WAVEFORM_OFFSET, SCALE_STEP * C_Y, GRID_CENTER);
        tft.vline(
            C_X * SCALE_STEP,
            DSO_WAVEFORM_OFFSET,
            SCALE_STEP * C_Y,
            GRID_CENTER,
        );
        tft.vline(
            (C_X * SCALE_STEP) / 2,
            DSO_WAVEFORM_OFFSET,
            SCALE_STEP * C_Y,
            GRID_CENTER,
        );
    }

    pub fn draw_grid() {
        with_tft(Self::draw_grid_on);
    }

    pub fn draw_status_badge(text: &str, bg: u16, fg: u16) {
        with_tft(|tft| {
            tft.centered_button(
                DSO_INFO_START_COLUMN + LED_X_OFFSET,
                LED_Y_OFFSET,
                LED_WIDTH,
                LED_HEIGHT,
                text,
                fg,
                bg,
                BG_PANEL,
            );
            tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
        });
    }

    pub fn draw_triggered(triggered: bool) {
        let pill_color = if triggered { STATUS_GREEN } else { STATUS_RED };
        let fg = if triggered { BG_MAIN } else { TEXT_PRIMARY };
        Self::draw_status_badge("TRIG", pill_color, fg);
    }

    fn erase_vertical_span_on(tft: &mut Ili9341<'_>, x: usize, y_rel_start: usize, sz: usize) {
        let count = sz.min(DSO_WAVEFORM_HEIGHT.saturating_sub(y_rel_start));
        if count == 0 {
            return;
        }
        LINE_SCRATCH.with(|buf| {
            for (k, slot) in buf.iter_mut().enumerate().take(count) {
                *slot = grid_pixel_color(x, y_rel_start + k);
            }
            tft.send_column(x, y_rel_start + DSO_WAVEFORM_OFFSET, &buf[..count]);
        });
    }

    /// Renders a `Q8.2` quarter-pixel waveform (`u16` in `WAVE_Q2_MIN..=WAVE_Q2_MAX`)
    /// using gamma-2.0 sub-pixel anti-aliasing, CRT slew-rate intensity grading,
    /// unchanged-column skipping, and single-window `erase + draw` span fusion.
    pub fn draw_wave_form_q2(data_q2: &[u16]) {
        let n = data_q2.len().min(DSO_WAVEFORM_WIDTH);
        if n < 3 {
            return;
        }

        const ARBITER_CHUNK_MASK: usize = 31;

        DISPLAY.with(|st| {
            let mut old_prev = st.filt_y_q2[0];
            let raw0 = data_q2[0];
            let mut new_prev = if st.prev_valid
                && (raw0 as i32 - old_prev as i32).abs() <= SUBPIXEL_HYSTERESIS_Q2
            {
                old_prev
            } else {
                raw0
            };
            st.filt_y_q2[0] = new_prev;

            LINE_SCRATCH.with(|scratch| {
                with_tft(|tft| {
                    let mut in_session = false;
                    for j in 1..(n - 1) {
                        if in_session && (j & ARBITER_CHUNK_MASK) == 0 {
                            tft.bus_session_end();
                            in_session = false;
                        }

                        let old_cur = st.filt_y_q2[j];
                        let raw_cur = data_q2[j];
                        let new_cur = if st.prev_valid
                            && (raw_cur as i32 - old_cur as i32).abs() <= SUBPIXEL_HYSTERESIS_Q2
                        {
                            old_cur
                        } else {
                            raw_cur
                        };
                        st.filt_y_q2[j] = new_cur;

                        let yp = new_prev;
                        let yc = new_cur;
                        let unchanged =
                            st.prev_valid && (yp == old_prev) && (yc == old_cur);
                        old_prev = old_cur;
                        new_prev = new_cur;

                        if unchanged {
                            continue;
                        }

                        if !in_session {
                            tft.bus_session_begin();
                            in_session = true;
                        }

                        let (y_top, new_len, clipped) =
                            compute_column_levels(yp, yc, &mut st.col_levels);
                        let lut = if clipped { &RED_LUT } else { &YELLOW_LUT };

                        let p_top = st.prev_pos[j] as usize;
                        let p_len = (st.prev_size[j] as usize)
                            .min(DSO_WAVEFORM_HEIGHT.saturating_sub(p_top));
                        let p_bot = p_top + p_len;
                        let n_bot = y_top + new_len;

                        if p_len == 0 {
                            for (k, slot) in scratch.iter_mut().enumerate().take(new_len) {
                                let bg = grid_bg_kind(j, y_top + k);
                                *slot = lut[bg][st.col_levels[k] as usize];
                            }
                            tft.send_column(j, y_top + DSO_WAVEFORM_OFFSET, &scratch[..new_len]);
                        } else {
                            let gap = if p_bot < y_top {
                                y_top - p_bot
                            } else {
                                p_top.saturating_sub(n_bot)
                            };

                            if gap <= SPAN_MERGE_MAX_GAP_PX {
                                let u_top = p_top.min(y_top);
                                let u_bot = p_bot.max(n_bot);
                                let u_len = u_bot - u_top;
                                for (k, slot) in scratch.iter_mut().enumerate().take(u_len) {
                                    *slot = grid_pixel_color(j, u_top + k);
                                }
                                let rel_off = y_top - u_top;
                                for k in 0..new_len {
                                    let bg = grid_bg_kind(j, y_top + k);
                                    scratch[rel_off + k] = lut[bg][st.col_levels[k] as usize];
                                }
                                tft.send_column(j, u_top + DSO_WAVEFORM_OFFSET, &scratch[..u_len]);
                            } else {
                                for (k, slot) in scratch.iter_mut().enumerate().take(p_len) {
                                    *slot = grid_pixel_color(j, p_top + k);
                                }
                                tft.send_column(j, p_top + DSO_WAVEFORM_OFFSET, &scratch[..p_len]);

                                for (k, slot) in scratch.iter_mut().enumerate().take(new_len) {
                                    let bg = grid_bg_kind(j, y_top + k);
                                    *slot = lut[bg][st.col_levels[k] as usize];
                                }
                                tft.send_column(
                                    j,
                                    y_top + DSO_WAVEFORM_OFFSET,
                                    &scratch[..new_len],
                                );
                            }
                        }

                        st.prev_pos[j] = y_top as u8;
                        st.prev_size[j] = new_len as u8;
                    }
                    if in_session {
                        tft.bus_session_end();
                    }
                });
            });
            let last_idx = n - 1;
            let old_last = st.filt_y_q2[last_idx];
            let raw_last = data_q2[last_idx];
            st.filt_y_q2[last_idx] = if st.prev_valid
                && (raw_last as i32 - old_last as i32).abs() <= SUBPIXEL_HYSTERESIS_Q2
            {
                old_last
            } else {
                raw_last
            };
            st.prev_valid = true;
        });
    }

    pub fn draw_wave_form(data: &[u8]) {
        let n = data.len().min(DSO_WAVEFORM_WIDTH);
        let mut q2 = [0u16; DSO_WAVEFORM_WIDTH];
        for (src, dst) in data.iter().take(n).zip(q2.iter_mut()) {
            let y = (*src as i32).clamp(0, DSO_WAVEFORM_HEIGHT as i32 - 1);
            *dst = ((y << WAVE_Q2_SHIFT) + WAVE_Q2_CENTER_BIAS) as u16;
        }
        Self::draw_wave_form_q2(&q2[..n]);
    }

    fn draw_info_header_on(tft: &mut Ili9341<'_>, row: usize, info: &str) {
        let y_txt = DSO_HEIGHT_OFFSET + HEADER_LINE[row] * DSO_CHAR_HEIGHT - 4;
        tft.set_text_color(TEXT_MUTED, BG_PANEL);
        tft.print(DSO_INFO_START_COLUMN + 6, y_txt, info);
    }

    pub(crate) fn draw_stats_background_on(tft: &mut Ili9341<'_>) {
        // Right sidebar background + 1px divider
        tft.square(
            BG_PANEL,
            DSO_INFO_START_COLUMN,
            0,
            SCREEN_W - DSO_INFO_START_COLUMN,
            BG_STATS_HEIGHT,
        );
        tft.vline(DSO_INFO_START_COLUMN, 0, BG_STATS_HEIGHT, BORDER_SUBTLE);

        // Bottom control bar background + 1px top divider
        tft.square(BG_BAR, 0, BAR_Y - 3, SCREEN_W, SCREEN_H - (BAR_Y - 3));
        tft.hline(0, BAR_Y - 3, SCREEN_W, BORDER_SUBTLE);

        Self::draw_info_header_on(tft, MIN_ROW, "MnMx");
        Self::draw_info_header_on(tft, FREQ_ROW, "Freq");
        Self::draw_info_header_on(tft, TRIGGER_ROW, "Trigg");
        Self::draw_info_header_on(tft, VOLTAGE_OFFSET_ROW, "Offset");
        tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn draw_stats_background() {
        with_tft(Self::draw_stats_background_on);
    }

    pub fn draw_voltage_trigger(draw: bool, line: i32) {
        let y = ((DSO_WAVEFORM_HEIGHT / 2 + DSO_WAVEFORM_OFFSET) as i32 - line)
            .clamp(1, (DSO_WAVEFORM_HEIGHT - 1) as i32) as usize;
        with_tft(|tft| {
            if draw {
                tft.hline(1, 1 + y, DSO_WAVEFORM_WIDTH - 2, TRIG_LINE_CYAN);
            } else {
                let y_rel = (1 + y).saturating_sub(DSO_WAVEFORM_OFFSET);
                LINE_SCRATCH.with(|row_pixels| {
                    for (x, slot) in row_pixels.iter_mut().enumerate() {
                        *slot = grid_pixel_color(x, y_rel);
                    }
                    tft.send_data(0, 1 + y, row_pixels);
                });
                DISPLAY.with(|st| st.prev_valid = false);
            }
        });
    }

    pub fn draw_vertical_trigger(draw: bool, column: i32) {
        let x = column.clamp(0, (DSO_WAVEFORM_WIDTH - 1) as i32) as usize;
        with_tft(|tft| {
            if draw {
                tft.vline(
                    x,
                    DSO_WAVEFORM_OFFSET + 1,
                    DSO_WAVEFORM_HEIGHT - 1,
                    TRACE_CLIP_RED,
                );
            } else {
                Self::erase_vertical_span_on(tft, x, 1, DSO_WAVEFORM_HEIGHT - 1);
                DISPLAY.with(|st| st.prev_valid = false);
            }
        });
    }

    pub fn draw_auto_setup() {
        with_tft(|tft| {
            tft.fill_round_rect(
                SCREEN_W / 2 - AUTOCAL_BOX_WIDTH / 2,
                SCREEN_H / 2 - AUTOCAL_BOX_HEIGHT / 2,
                AUTOCAL_BOX_WIDTH,
                AUTOCAL_BOX_HEIGHT,
                4,
                BORDER_SUBTLE,
                BG_PANEL,
            );
        });
    }

    pub fn draw_auto_setup_step(step: i32) {
        let pg = ((AUTOCAL_BOX_WIDTH - AUTOCAL_BORDER * 2) * (step.clamp(0, 3) as usize)) / 3;
        if pg < 8 {
            return;
        }
        with_tft(|tft| {
            tft.fill_round_rect(
                SCREEN_W / 2 - AUTOCAL_BOX_WIDTH / 2 + AUTOCAL_BORDER,
                SCREEN_H / 2 - AUTOCAL_BOX_HEIGHT / 2 + AUTOCAL_BORDER,
                pg,
                AUTOCAL_BOX_HEIGHT - AUTOCAL_BORDER * 2,
                4,
                PILL_ACTIVE,
                PILL_ACTIVE,
            );
        });
    }

    fn draw_pill_on(tft: &mut Ili9341<'_>, x: usize, w: usize, text: &str, fg: u16, bg: u16) {
        let radius = (PILL_HEIGHT / 4).max(2);
        tft.fill_round_rect(x, PILL_Y, w, PILL_HEIGHT, radius, BG_BAR, bg);
        tft.set_font_size(FontFamily::MediumFont);
        let max_w = w.saturating_sub(4);
        let mut fit_end = 0;
        let mut tw = 0;
        for end in 1..=text.len() {
            if !text.is_char_boundary(end) {
                continue;
            }
            let slice = &text[..end];
            let cw = tft.string_length(slice) + slice.len().saturating_sub(1);
            if cw <= max_w {
                fit_end = end;
                tw = cw;
            } else {
                break;
            }
        }
        let clipped = &text[..fit_end];
        let left = w.saturating_sub(tw) / 2;
        tft.set_text_color(fg, bg);
        tft.print(x + left, PILL_Y + (PILL_HEIGHT * 3) / 4 + 2, clipped);
        tft.set_font_size(FontFamily::SmallFont);
        tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    // --- Bottom bar (`y = 212..236`): 5 flat rounded pills using 11pt MediumFont ---
    fn generic_bottom_draw_on(
        tft: &mut Ili9341<'_>,
        column: usize,
        text: &str,
        highlight: bool,
        accent_fg: u16,
    ) {
        let idx = column.saturating_sub(1);
        if idx >= PILL_X.len() {
            return;
        }
        let x = PILL_X[idx];
        let w = PILL_W[idx].min(SCREEN_W - x);
        let fg = if highlight { TEXT_PRIMARY } else { accent_fg };
        let button_color = if highlight {
            PILL_ACTIVE
        } else {
            PILL_INACTIVE
        };
        Self::draw_pill_on(tft, x, w, text, fg, button_color);
    }

    pub fn draw_cursor_pill(text: &str) {
        with_tft(|tft| {
            let idx = COL_STAT_COUPLING - 1;
            let x = PILL_X[idx];
            let w = PILL_W[idx].min(SCREEN_W - x);
            Self::draw_pill_on(tft, x, w, text, TEXT_PRIMARY, PILL_CURSOR);
        });
    }

    pub fn draw_volt(text: &str, highlight: bool) {
        with_tft(|tft| {
            Self::generic_bottom_draw_on(tft, COL_VOLTAGE, text, highlight, TEXT_BAR_INACTIVE);
        });
    }

    pub fn draw_time(text: &str, highlight: bool) {
        with_tft(|tft| {
            Self::generic_bottom_draw_on(tft, COL_TIME, text, highlight, TEXT_BAR_INACTIVE);
        });
    }

    pub(crate) fn draw_trigger_on(tft: &mut Ili9341<'_>, text: &str, highlight: bool) {
        Self::generic_bottom_draw_on(tft, COL_TRIGGER, text, highlight, TEXT_BAR_INACTIVE);
    }

    pub fn draw_trigger(text: &str, highlight: bool) {
        with_tft(|tft| Self::draw_trigger_on(tft, text, highlight));
    }

    pub fn draw_arming(text: &str, highlight: bool) {
        with_tft(|tft| {
            Self::generic_bottom_draw_on(tft, COL_ARMING, text, highlight, TEXT_BAR_INACTIVE);
        });
    }

    pub(crate) fn draw_coupling_on(tft: &mut Ili9341<'_>, text: &str, highlight: bool) {
        Self::generic_bottom_draw_on(tft, COL_STAT_COUPLING, text, highlight, STATUS_GREEN);
    }

    pub fn draw_coupling(text: &str, highlight: bool) {
        with_tft(|tft| Self::draw_coupling_on(tft, text, highlight));
    }

    // --- Right-hand measurement values (`x = 248..319`) ---
    fn print_measurement_on(tft: &mut Ili9341<'_>, row: usize, val: f32) {
        let mut buf = [0u8; 24];
        let s = fmt_pretty_volt(val, &mut buf);
        let y = DSO_HEIGHT_OFFSET + DISPLAY_LINE[row] * DSO_CHAR_HEIGHT - 5;
        let x = DSO_INFO_START_COLUMN + 6;
        tft.set_cursor(x, y);
        tft.print_up_to(s, SCREEN_W - 2 - x);
    }

    pub fn draw_fq(fq: i32) {
        with_tft(|tft| {
            let y_cursor = DSO_HEIGHT_OFFSET + DISPLAY_LINE[FREQ_ROW] * DSO_CHAR_HEIGHT - 5;
            let x = DSO_INFO_START_COLUMN + 6;
            if fq == 0 {
                let y_box = DSO_HEIGHT_OFFSET + (DISPLAY_LINE[FREQ_ROW] - 1) * DSO_CHAR_HEIGHT;
                tft.square(BG_PANEL, x, y_box, SCREEN_W - 2 - x, DSO_CHAR_HEIGHT);
                tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
                tft.print(x, y_cursor, "-");
                return;
            }
            let mut buf = [0u8; 24];
            let s = fmt_fq(fq, &mut buf);
            tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
            tft.set_cursor(x, y_cursor);
            tft.print_up_to(s, SCREEN_W - 2 - x);
        });
    }

    pub fn draw_min_max(mn: f32, mx: f32) {
        with_tft(|tft| {
            tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
            Self::print_measurement_on(tft, MIN_ROW, mn);
            Self::print_measurement_on(tft, MAX_ROW, mx);
        });
    }

    pub fn print_trigger_value(volt: f32, hilight: bool) {
        let (fg, bg) = if hilight {
            (TEXT_PRIMARY, PILL_ACTIVE)
        } else {
            (TEXT_PRIMARY, BG_PANEL)
        };
        with_tft(|tft| {
            tft.set_text_color(fg, bg);
            Self::print_measurement_on(tft, TRIGGER_ROW, volt);
            tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
        });
    }

    pub fn print_offset_value(volt: f32, hilight: bool) {
        let (fg, bg) = if hilight {
            (TEXT_PRIMARY, PILL_ACTIVE)
        } else {
            (TEXT_PRIMARY, BG_PANEL)
        };
        with_tft(|tft| {
            tft.set_text_color(fg, bg);
            Self::print_measurement_on(tft, VOLTAGE_OFFSET_ROW, volt);
            tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
        });
    }

    fn draw_dashed_vline_on(tft: &mut Ili9341<'_>, x: usize, y_rel_start: usize, y_rel_end: usize, color: u16) {
        let mut y = y_rel_start;
        while y < y_rel_end {
            let len = 3.min(y_rel_end - y);
            tft.vline(x, y + DSO_WAVEFORM_OFFSET, len, color);
            y += 6;
        }
    }

    fn draw_dashed_hline_on(tft: &mut Ili9341<'_>, y_rel: usize, x_start: usize, x_end: usize, color: u16) {
        let y = y_rel + DSO_WAVEFORM_OFFSET;
        let mut x = x_start;
        while x < x_end {
            let len = 3.min(x_end - x);
            tft.hline(x, y, len, color);
            x += 6;
        }
    }

    fn draw_delta_banner_on(tft: &mut Ili9341<'_>, text: &str) {
        let bx = 4usize;
        let by = DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT - 19;
        let bw = DSO_WAVEFORM_WIDTH - 8;
        let bh = 18usize;
        tft.square(CURSOR_BG, bx, by, bw, bh);
        tft.hline(bx, by, bw, PILL_CURSOR);
        tft.hline(bx, by + bh - 1, bw, PILL_CURSOR);
        tft.vline(bx, by, bh, PILL_CURSOR);
        tft.vline(bx + bw - 1, by, bh, PILL_CURSOR);
        tft.set_font_size(FontFamily::SmallFont);
        tft.set_text_color(TEXT_PRIMARY, CURSOR_BG);
        let tw = tft.string_length(text) + text.len().saturating_sub(1);
        let tx = bx + bw.saturating_sub(tw) / 2;
        tft.print(tx, by + 13, text);
        tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
    }

    pub fn redraw_full_waveform_bg() {
        with_tft(|tft| {
            tft.square(BG_MAIN, 0, 0, DSO_INFO_START_COLUMN, BAR_Y - 3);
            Self::draw_grid_on(tft);
        });
        DISPLAY.with(|st| st.prev_valid = false);
    }

    pub fn draw_time_cursors(t1: usize, t2: usize, active_idx: usize, delta_text: &str) {
        with_tft(|tft| {
            let y_top = 18usize;
            let y_bot = DSO_WAVEFORM_HEIGHT - 21;
            Self::draw_dashed_vline_on(tft, t1, y_top, y_bot, CURSOR_1);
            Self::draw_dashed_vline_on(tft, t2, y_top, y_bot, CURSOR_2);

            let badge_w = 26usize;
            let badge_h = 15usize;
            for (idx, (tx, col, lbl)) in [(t1, CURSOR_1, "T1"), (t2, CURSOR_2, "T2")].iter().enumerate() {
                let bx = tx.saturating_sub(badge_w / 2).min(DSO_WAVEFORM_WIDTH - badge_w);
                let by = DSO_WAVEFORM_OFFSET + 2;
                let fg = if idx == active_idx { TEXT_PRIMARY } else { BG_MAIN };
                tft.square(*col, bx, by, badge_w, badge_h);
                tft.set_font_size(FontFamily::SmallFont);
                tft.set_text_color(fg, *col);
                let tw = tft.string_length(lbl) + lbl.len().saturating_sub(1);
                let lx = bx + badge_w.saturating_sub(tw) / 2;
                tft.print(lx, by + 12, lbl);
            }
            Self::draw_delta_banner_on(tft, delta_text);
        });
    }

    pub fn draw_volt_cursors(v1_rel: usize, v2_rel: usize, active_idx: usize, delta_text: &str) {
        with_tft(|tft| {
            let x_start = 28usize;
            let x_end = DSO_WAVEFORM_WIDTH - 2;
            Self::draw_dashed_hline_on(tft, v1_rel, x_start, x_end, CURSOR_1);
            Self::draw_dashed_hline_on(tft, v2_rel, x_start, x_end, CURSOR_2);

            let badge_w = 26usize;
            let badge_h = 15usize;
            for (idx, (vy, col, lbl)) in [(v1_rel, CURSOR_1, "V1"), (v2_rel, CURSOR_2, "V2")].iter().enumerate() {
                let by = (vy + DSO_WAVEFORM_OFFSET)
                    .saturating_sub(badge_h / 2)
                    .clamp(DSO_WAVEFORM_OFFSET + 1, DSO_WAVEFORM_OFFSET + DSO_WAVEFORM_HEIGHT - 21 - badge_h);
                let fg = if idx == active_idx { TEXT_PRIMARY } else { BG_MAIN };
                tft.square(*col, 2, by, badge_w, badge_h);
                tft.set_font_size(FontFamily::SmallFont);
                tft.set_text_color(fg, *col);
                let tw = tft.string_length(lbl) + lbl.len().saturating_sub(1);
                let lx = 2 + badge_w.saturating_sub(tw) / 2;
                tft.print(lx, by + 12, lbl);
            }
            Self::draw_delta_banner_on(tft, delta_text);
        });
    }

    #[cfg(feature = "show_fps")]
    pub fn draw_fps(fps: u32) {
        const FPS_CLEAR_X: usize = DSO_INFO_START_COLUMN + 2;
        const FPS_CLEAR_Y: usize = 191;
        const FPS_CLEAR_H: usize = 17;
        const FPS_BASELINE_Y: usize = 204;
        const FPS_RIGHT_X: usize = SCREEN_W - 4;

        let clamped = fps.min(999);
        let mut buf = [0u8; 8];
        let mut pos = 0;
        if clamped >= 100 {
            buf[pos] = b'0' + ((clamped / 100) % 10) as u8;
            pos += 1;
        }
        if clamped >= 10 {
            buf[pos] = b'0' + ((clamped / 10) % 10) as u8;
            pos += 1;
        }
        buf[pos] = b'0' + (clamped % 10) as u8;
        buf[pos + 1] = b'f';
        buf[pos + 2] = b'p';
        buf[pos + 3] = b's';
        pos += 4;
        let s = core::str::from_utf8(&buf[..pos]).unwrap_or("");

        with_tft(|tft| {
            tft.set_font_size(FontFamily::SmallFont);
            tft.square(
                BG_PANEL,
                FPS_CLEAR_X,
                FPS_CLEAR_Y,
                SCREEN_W - FPS_CLEAR_X,
                FPS_CLEAR_H,
            );
            let w = tft.string_length(s) + s.len().saturating_sub(1);
            let x = FPS_RIGHT_X.saturating_sub(w).max(FPS_CLEAR_X);
            tft.set_text_color(TRIG_LINE_CYAN, BG_PANEL);
            tft.print(x, FPS_BASELINE_Y, s);
            tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
        });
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

pub(crate) fn fmt_float_02_2<'a>(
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
