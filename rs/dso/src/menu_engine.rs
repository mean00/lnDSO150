//! Modern dark-mode menu renderer matching `DSODisplay` (`320x240`, RGB565).

use ili9341::ili9341::{FontFamily, Ili9341};

use crate::dso_display_const::*;
use crate::dso_tft::with_tft;

pub struct MenuEngine;

fn rendered_width(tft: &mut Ili9341<'_>, text: &str) -> usize {
    let chars = text.len();
    if chars == 0 {
        return 0;
    }
    tft.string_length(text) + chars - 1
}

/// Returns the longest UTF-8 prefix of `text` whose rendered pixel width is `<= max_width`.
fn fit_prefix<'a>(tft: &mut Ili9341<'_>, text: &'a str, max_width: usize) -> &'a str {
    if rendered_width(tft, text) <= max_width {
        return text;
    }
    let mut best_end = 0;
    for end in 1..=text.len() {
        if !text.is_char_boundary(end) {
            continue;
        }
        if rendered_width(tft, &text[..end]) <= max_width {
            best_end = end;
        } else {
            break;
        }
    }
    &text[..best_end]
}

fn print_clamped(tft: &mut Ili9341<'_>, x: usize, y: usize, text: &str, max_width: usize) {
    let clipped = fit_prefix(tft, text, max_width);
    if !clipped.is_empty() {
        tft.print(x, y, clipped);
    }
}

fn print_right_clamped(
    tft: &mut Ili9341<'_>,
    right_x: usize,
    y: usize,
    text: &str,
    max_width: usize,
) -> usize {
    let clipped = fit_prefix(tft, text, max_width);
    let w = rendered_width(tft, clipped);
    let start_x = right_x.saturating_sub(w);
    if !clipped.is_empty() {
        tft.print(start_x, y, clipped);
    }
    start_x
}

#[inline]
fn find_at_byte(text: &str) -> Option<usize> {
    text.as_bytes().iter().position(|&b| b == b'@')
}

pub(crate) fn markup_rendered_width(tft: &mut Ili9341<'_>, mut text: &str) -> usize {
    let mut width = 0usize;
    let mut chars = 0usize;
    while let Some(pos) = find_at_byte(text) {
        if pos > 0 {
            let seg = &text[..pos];
            width += tft.string_length(seg);
            chars += seg.len();
        }
        text = &text[pos + 1..];
    }
    if !text.is_empty() {
        width += tft.string_length(text);
        chars += text.len();
    }
    width + chars.saturating_sub(1)
}

pub(crate) fn print_markup_at(
    tft: &mut Ili9341<'_>,
    mut x: usize,
    y: usize,
    mut text: &str,
    fg: u16,
    bg: u16,
) {
    let mut inverted = false;
    tft.set_text_color(fg, bg);
    while let Some(pos) = find_at_byte(text) {
        if pos > 0 {
            let seg = &text[..pos];
            tft.print(x, y, seg);
            x += tft.string_length(seg) + seg.len();
        }
        text = &text[pos + 1..];
        inverted = !inverted;
        if inverted {
            tft.set_text_color(bg, fg);
        } else {
            tft.set_text_color(fg, bg);
        }
    }
    if !text.is_empty() {
        tft.print(x, y, text);
    }
    tft.set_text_color(fg, bg);
}

fn draw_card_frame_on(tft: &mut Ili9341<'_>) {
    tft.fill_round_rect(
        MENU_ROW_X,
        MENU_INFO_CARD_Y,
        MENU_ROW_W,
        MENU_INFO_CARD_H,
        MENU_INFO_CARD_RADIUS,
        BG_MAIN,
        BORDER_SUBTLE,
    );
    tft.fill_round_rect(
        MENU_ROW_X + 1,
        MENU_INFO_CARD_Y + 1,
        MENU_ROW_W - 2,
        MENU_INFO_CARD_H - 2,
        MENU_INFO_CARD_RADIUS.saturating_sub(1),
        BORDER_SUBTLE,
        BG_PANEL,
    );
}

fn draw_row_box(tft: &mut Ili9341<'_>, line: isize, selected: bool) -> Option<(usize, u16)> {
    if line < 0 {
        return None;
    }
    let y = MENU_ROW_Y0 + (line as usize) * MENU_ROW_STRIDE;
    if y + MENU_ROW_H > BAR_Y {
        return None;
    }
    let bg = if selected {
        tft.fill_round_rect(
            MENU_ROW_X,
            y,
            MENU_ROW_W,
            MENU_ROW_H,
            MENU_ROW_RADIUS,
            BG_MAIN,
            PILL_ACTIVE,
        );
        PILL_ACTIVE
    } else {
        tft.fill_round_rect(
            MENU_ROW_X,
            y,
            MENU_ROW_W,
            MENU_ROW_H,
            MENU_ROW_RADIUS,
            BG_MAIN,
            BORDER_SUBTLE,
        );
        tft.fill_round_rect(
            MENU_ROW_X + 1,
            y + 1,
            MENU_ROW_W - 2,
            MENU_ROW_H - 2,
            MENU_ROW_RADIUS.saturating_sub(1),
            BORDER_SUBTLE,
            PILL_INACTIVE,
        );
        PILL_INACTIVE
    };
    Some((y, bg))
}

impl MenuEngine {
    pub fn set_color(onoff: bool) -> (u16, u16) {
        if onoff {
            (TEXT_PRIMARY, PILL_ACTIVE)
        } else {
            (TEXT_BAR_INACTIVE, PILL_INACTIVE)
        }
    }

    pub fn clear_screen() {
        with_tft(|tft| tft.fill_screen(BG_MAIN));
    }

    pub fn clear_body() {
        with_tft(|tft| {
            tft.square(
                BG_MAIN,
                0,
                MENU_HEADER_H + 1,
                SCREEN_W,
                (BAR_Y - 3).saturating_sub(MENU_HEADER_H + 1),
            );
        });
    }

    pub fn print_header(title: &str, breadcrumb: &str) {
        with_tft(|tft| {
            tft.square(BG_BAR, 0, 0, SCREEN_W, MENU_HEADER_H);
            tft.hline(0, MENU_HEADER_H, SCREEN_W, BORDER_SUBTLE);
            tft.square(
                TRIG_LINE_CYAN,
                MENU_ACCENT_X,
                MENU_ACCENT_Y,
                MENU_ACCENT_W,
                MENU_ACCENT_H,
            );

            let mut title_right_limit = SCREEN_W - MENU_PAD_X;
            if !breadcrumb.is_empty() {
                tft.set_font_size(FontFamily::SmallFont);
                tft.set_text_color(TEXT_MUTED, BG_BAR);
                title_right_limit =
                    print_right_clamped(tft, SCREEN_W - MENU_PAD_X, MENU_BREADCRUMB_Y, breadcrumb, 110)
                        .saturating_sub(8);
            }

            tft.set_font_size(FontFamily::MediumFont);
            tft.set_text_color(TEXT_PRIMARY, BG_BAR);
            let max_title_w = title_right_limit.saturating_sub(MENU_TITLE_X);
            print_clamped(tft, MENU_TITLE_X, MENU_TITLE_Y, title, max_title_w);
        });
    }

    pub fn print_menu_title(text: &str) {
        Self::print_header(text, "");
    }

    pub fn print_footer() {
        with_tft(|tft| {
            let footer_y = BAR_Y - 3;
            tft.square(BG_BAR, 0, footer_y, SCREEN_W, SCREEN_H - footer_y);
            tft.hline(0, footer_y, SCREEN_W, BORDER_SUBTLE);
            tft.set_font_size(FontFamily::SmallFont);
            tft.centered_button(
                MENU_BACK_X,
                PILL_Y,
                MENU_BACK_W,
                PILL_HEIGHT,
                "Back",
                TEXT_BAR_INACTIVE,
                PILL_INACTIVE,
                BG_BAR,
            );
        });
    }

    pub fn print_back_hint() {
        Self::print_footer();
    }

    pub fn clear_footer() {
        with_tft(|tft| {
            let footer_y = BAR_Y - 3;
            tft.square(BG_BAR, 0, footer_y, SCREEN_W, SCREEN_H - footer_y);
            tft.hline(0, footer_y, SCREEN_W, BORDER_SUBTLE);
        });
    }

    pub fn print_footer_markup(text: &str) {
        with_tft(|tft| {
            let footer_y = BAR_Y - 3;
            tft.square(BG_BAR, 0, footer_y, SCREEN_W, SCREEN_H - footer_y);
            tft.hline(0, footer_y, SCREEN_W, BORDER_SUBTLE);
            tft.set_font_size(FontFamily::SmallFont);
            let w = markup_rendered_width(tft, text);
            let x = SCREEN_W.saturating_sub(w) / 2;
            print_markup_at(tft, x, PILL_Y + 15, text, TEXT_MUTED, BG_BAR);
        });
    }

    pub fn draw_card_frame() {
        with_tft(draw_card_frame_on);
    }

    pub fn print_card_line_centered(y_offset: usize, text: &str, fg: u16, bg: u16, medium: bool) {
        with_tft(|tft| {
            let font = if medium {
                FontFamily::MediumFont
            } else {
                FontFamily::SmallFont
            };
            tft.set_font_size(font);
            let band_h = if medium { 24 } else { 18 };
            let baseline_y = MENU_INFO_CARD_Y + y_offset;
            let clear_y = baseline_y.saturating_sub(band_h - 4);
            tft.square(BG_PANEL, MENU_ROW_X + 6, clear_y, MENU_ROW_W - 12, band_h);

            let w = markup_rendered_width(tft, text);
            let x = MENU_ROW_X + MENU_ROW_W.saturating_sub(w) / 2;
            if bg != BG_PANEL {
                let pad_x = 6usize;
                let pill_x = x.saturating_sub(pad_x);
                let pill_w = (w + pad_x * 2).min(MENU_ROW_W - 16);
                tft.fill_round_rect(pill_x, clear_y, pill_w, band_h, 4, BG_PANEL, bg);
            }
            print_markup_at(tft, x, baseline_y, text, fg, bg);
        });
    }

    pub fn print_card_kv(row_idx: usize, total_rows: usize, key: &str, val: &str) {
        if total_rows == 0 || row_idx >= total_rows {
            return;
        }
        with_tft(|tft| {
            let row_h = MENU_INFO_CARD_H / total_rows;
            let ry = MENU_INFO_CARD_Y + row_idx * row_h;
            if row_idx > 0 {
                tft.hline(MENU_ROW_X + 12, ry, MENU_ROW_W - 24, BORDER_SUBTLE);
            }
            let text_y = ry + row_h / 2 + 5;
            let key_x = MENU_ROW_X + 16;
            let val_right = MENU_ROW_X + MENU_ROW_W - 16;

            tft.square(
                BG_PANEL,
                MENU_ROW_X + 8,
                ry + 2,
                MENU_ROW_W - 16,
                row_h.saturating_sub(4),
            );
            tft.set_font_size(FontFamily::SmallFont);
            tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
            let val_x = print_right_clamped(tft, val_right, text_y, val, 195);

            tft.set_text_color(TEXT_MUTED, BG_PANEL);
            let max_key_w = val_x.saturating_sub(key_x + 10);
            print_clamped(tft, key_x, text_y, key, max_key_w);
        });
    }

    pub fn print_entry(
        selected: bool,
        line: isize,
        label: &str,
        right_value: Option<&str>,
        chevron: bool,
        active: bool,
    ) {
        with_tft(|tft| {
            let Some((y, bg)) = draw_row_box(tft, line, selected) else {
                return;
            };
            let mut right_bound = MENU_ROW_X + MENU_ROW_W - MENU_ROW_TEXT_PAD;
            let small_y = y + MENU_ROW_SMALL_OFFSET_Y;

            if chevron {
                tft.set_font_size(FontFamily::SmallFont);
                tft.set_text_color(if selected { TEXT_PRIMARY } else { TEXT_MUTED }, bg);
                right_bound = print_right_clamped(tft, right_bound, small_y, ">", 16).saturating_sub(8);
            }

            if let Some(val) = right_value {
                tft.set_font_size(FontFamily::SmallFont);
                tft.set_text_color(if selected { TEXT_PRIMARY } else { TEXT_MUTED }, bg);
                right_bound = print_right_clamped(tft, right_bound, small_y, val, 110).saturating_sub(8);
            }

            if active {
                let dot_d = MENU_ACTIVE_DOT_R * 2;
                let dot_x = right_bound.saturating_sub(dot_d);
                let dot_y = y + (MENU_ROW_H - dot_d) / 2;
                tft.fill_round_rect(
                    dot_x,
                    dot_y,
                    dot_d,
                    dot_d,
                    MENU_ACTIVE_DOT_R,
                    bg,
                    STATUS_GREEN,
                );
                tft.set_font_size(FontFamily::SmallFont);
                tft.set_text_color(STATUS_GREEN, bg);
                right_bound = print_right_clamped(
                    tft,
                    dot_x.saturating_sub(6),
                    small_y,
                    "Active",
                    64,
                )
                .saturating_sub(8);
            }

            let label_x = MENU_ROW_X + MENU_ROW_TEXT_PAD;
            let max_label_w = right_bound.saturating_sub(label_x + 4);
            tft.set_font_size(FontFamily::MediumFont);
            tft.set_text_color(if selected { TEXT_PRIMARY } else { TEXT_BAR_INACTIVE }, bg);
            print_clamped(tft, label_x, y + MENU_ROW_LABEL_OFFSET_Y, label, max_label_w);
        });
    }

    pub fn print_menu_entry(onoff: bool, line: isize, text: &str) {
        Self::print_entry(onoff, line, text, None, false, false);
    }

    pub fn print_prefix(onoff: bool, line: isize, _text: &str) {
        with_tft(|tft| {
            if line < 0 {
                return;
            }
            let y = MENU_ROW_Y0 + (line as usize) * MENU_ROW_STRIDE;
            if y + MENU_ROW_H > BAR_Y {
                return;
            }
            let bg = if onoff { PILL_ACTIVE } else { PILL_INACTIVE };
            let right_bound = MENU_ROW_X + MENU_ROW_W - MENU_ROW_TEXT_PAD;
            let dot_d = MENU_ACTIVE_DOT_R * 2;
            let dot_x = right_bound.saturating_sub(dot_d);
            let dot_y = y + (MENU_ROW_H - dot_d) / 2;
            tft.fill_round_rect(
                dot_x,
                dot_y,
                dot_d,
                dot_d,
                MENU_ACTIVE_DOT_R,
                bg,
                STATUS_GREEN,
            );
            tft.set_font_size(FontFamily::SmallFont);
            tft.set_text_color(STATUS_GREEN, bg);
            print_right_clamped(
                tft,
                dot_x.saturating_sub(6),
                y + MENU_ROW_SMALL_OFFSET_Y,
                "Active",
                64,
            );
        });
    }

    pub fn draw_info_card(rows: &[(&str, &str)]) {
        if rows.is_empty() {
            return;
        }
        with_tft(|tft| {
            draw_card_frame_on(tft);

            let row_h = MENU_INFO_CARD_H / rows.len();
            let key_x = MENU_ROW_X + 16;
            let val_right = MENU_ROW_X + MENU_ROW_W - 16;
            for (i, (key, val)) in rows.iter().enumerate() {
                let ry = MENU_INFO_CARD_Y + i * row_h;
                if i > 0 {
                    tft.hline(MENU_ROW_X + 12, ry, MENU_ROW_W - 24, BORDER_SUBTLE);
                }
                let text_y = ry + row_h / 2 + 5;
                tft.set_font_size(FontFamily::SmallFont);
                tft.set_text_color(TEXT_PRIMARY, BG_PANEL);
                let val_x = print_right_clamped(tft, val_right, text_y, val, 145);

                tft.set_text_color(TEXT_MUTED, BG_PANEL);
                let max_key_w = val_x.saturating_sub(key_x + 10);
                print_clamped(tft, key_x, text_y, key, max_key_w);
            }
        });
    }

    pub fn begin_run() {
        Self::clear_screen();
        Self::print_footer();
    }

    pub fn blink(current: isize, text: &str) {
        for _ in 0..5 {
            Self::print_menu_entry(false, current, text);
            rust_esprit::delay_ms(80);
            Self::print_menu_entry(true, current, text);
            rust_esprit::delay_ms(80);
        }
    }

    pub fn redraw_list(title: &str, items: &[&str], current: usize) {
        Self::clear_body();
        Self::print_header(title, "");
        for (i, text) in items.iter().enumerate() {
            Self::print_menu_entry(i == current, i as isize, text);
        }
    }
}

fn cstr_to_str<'a>(p: *const u8) -> &'a str {
    if p.is_null() {
        return "";
    }
    unsafe { core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("") }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_entry(onoff: bool, line: i32, text: *const u8) {
    MenuEngine::print_menu_entry(onoff, line as isize, cstr_to_str(text));
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_prefix(onoff: bool, line: i32, text: *const u8) {
    MenuEngine::print_prefix(onoff, line as isize, cstr_to_str(text));
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_title(text: *const u8) {
    MenuEngine::print_menu_title(cstr_to_str(text));
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_print_back_hint() {
    MenuEngine::print_back_hint();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_menu_blink(current: i32, text: *const u8) {
    MenuEngine::blink(current as isize, cstr_to_str(text));
}
