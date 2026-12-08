pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16) >> 3) << 11) | (((g as u16) >> 2) << 5) | ((b as u16) >> 3)
}

pub const SCREEN_W: usize = 320;
pub const SCREEN_H: usize = 240;

pub const BG_MAIN: u16 = 0x0000;
pub const BG_PANEL: u16 = rgb565(0x13, 0x19, 0x22);
pub const BG_BAR: u16 = rgb565(0x0F, 0x14, 0x1C);
pub const BORDER_SUBTLE: u16 = rgb565(0x26, 0x30, 0x40);

pub const GRID_LINE: u16 = rgb565(0x1E, 0x26, 0x33);
pub const GRID_CENTER: u16 = rgb565(0x33, 0x41, 0x55);

pub const TRACE_YELLOW: u16 = rgb565(0xFA, 0xCC, 0x15);
pub const TRACE_CLIP_RED: u16 = rgb565(0xEF, 0x44, 0x44);
pub const TRIG_LINE_CYAN: u16 = rgb565(0x38, 0xBD, 0xF8);

pub const TEXT_PRIMARY: u16 = rgb565(0xF8, 0xFA, 0xFC);
pub const TEXT_MUTED: u16 = rgb565(0x7C, 0x8B, 0xA1);
pub const TEXT_BAR_INACTIVE: u16 = rgb565(0xCB, 0xD5, 0xE1);

pub const PILL_INACTIVE: u16 = rgb565(0x1A, 0x22, 0x30);
pub const PILL_ACTIVE: u16 = rgb565(0x25, 0x63, 0xEB);
pub const PILL_CURSOR: u16 = rgb565(0x7C, 0x3A, 0xED);
pub const STATUS_GREEN: u16 = rgb565(0x22, 0xC5, 0x5E);
pub const STATUS_AMBER: u16 = rgb565(0xF5, 0x9E, 0x0B);
pub const STATUS_RED: u16 = rgb565(0xEF, 0x44, 0x44);

pub const CURSOR_1: u16 = rgb565(0x38, 0xBD, 0xF8);
pub const CURSOR_2: u16 = rgb565(0xF4, 0x72, 0xB6);
pub const CURSOR_BG: u16 = rgb565(0x18, 0x20, 0x2C);

pub const WAVE_W_FULL: usize = 320;
pub const WAVE_W_TILE: usize = 240;
pub const WAVE_W_STATS: usize = 240;

pub const DSO_WAVEFORM_WIDTH: usize = WAVE_W_FULL;
pub const DSO_WAVEFORM_HEIGHT: usize = 200;
pub const DSO_WAVEFORM_OFFSET: usize = 8;

pub const WAVE_Q2_SHIFT: u32 = 2;
pub const WAVE_Q2_SUBPIXELS: i32 = 1 << WAVE_Q2_SHIFT;
pub const WAVE_Q2_CENTER_BIAS: i32 = WAVE_Q2_SUBPIXELS / 2;
pub const WAVE_Q2_MIN: i32 = WAVE_Q2_CENTER_BIAS;
pub const WAVE_Q2_MAX: i32 =
    ((DSO_WAVEFORM_HEIGHT as i32 - 1) * WAVE_Q2_SUBPIXELS) + WAVE_Q2_CENTER_BIAS;
pub const SCALE_STEP: usize = 20;
pub const C_Y: usize = 10;

pub const TILE_X: usize = 242;
pub const STATS_TILE_X: usize = 242;
pub const TILE_Y: usize = 6;
pub const TILE_H: usize = 200;
pub const TILE_RADIUS: usize = 6;

pub const DSO_INFO_START_COLUMN: usize = TILE_X;
pub const BAR_HEIGHT: usize = 28;
pub const BAR_Y: usize = SCREEN_H - BAR_HEIGHT; // 212 (1px divider at 210, pills at 214..237)

pub const PILL_HEIGHT: usize = 24;
pub const PILL_Y: usize = BAR_Y;
pub const PILL_X: [usize; 5] = [2, 75, 148, 217, 277];
pub const PILL_W: [usize; 5] = [70, 70, 66, 57, 41];

pub const AUTOCAL_BOX_WIDTH: usize = 200;
pub const AUTOCAL_BOX_HEIGHT: usize = 80;
pub const AUTOCAL_BORDER: usize = 10;

// Bottom-bar column indices (1-based, matching `DSODisplay::MODE_TYPE` in `dso_display.h`)
pub const COL_VOLTAGE: usize = 1;
pub const COL_TIME: usize = 2;
pub const COL_TRIGGER: usize = 3;
pub const COL_ARMING: usize = 4;
pub const COL_STAT_COUPLING: usize = 5;

// Menu UI layout (320 x 240, sharing `BAR_Y`, `PILL_Y`, `PILL_HEIGHT` with main screen)
pub const MENU_HEADER_H: usize = 34;
pub const MENU_ACCENT_X: usize = 12;
pub const MENU_ACCENT_Y: usize = 10;
pub const MENU_ACCENT_W: usize = 3;
pub const MENU_ACCENT_H: usize = 14;
pub const MENU_TITLE_X: usize = 22;
pub const MENU_TITLE_Y: usize = 24;
pub const MENU_BREADCRUMB_Y: usize = 21;
pub const MENU_PAD_X: usize = 14;
pub const MENU_ROW_X: usize = MENU_PAD_X;
pub const MENU_ROW_W: usize = SCREEN_W - MENU_PAD_X * 2;
pub const MENU_ROW_Y0: usize = 46;
pub const MENU_ROW_H: usize = 34;
pub const MENU_ROW_GAP: usize = 8;
pub const MENU_ROW_STRIDE: usize = MENU_ROW_H + MENU_ROW_GAP;
pub const MENU_ROW_RADIUS: usize = 5;
pub const MENU_ROW_TEXT_PAD: usize = 14;
pub const MENU_ROW_LABEL_OFFSET_Y: usize = 23;
pub const MENU_ROW_SMALL_OFFSET_Y: usize = 21;
pub const MENU_ACTIVE_DOT_R: usize = 4;
pub const MENU_BACK_W: usize = 60;
pub const MENU_BACK_X: usize = SCREEN_W - MENU_BACK_W - 2;
pub const MENU_INFO_CARD_Y: usize = 50;
pub const MENU_INFO_CARD_H: usize = 132;
pub const MENU_INFO_CARD_RADIUS: usize = 6;
