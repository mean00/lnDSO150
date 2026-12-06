pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16) >> 3) << 11) | (((g as u16) >> 2) << 5) | ((b as u16) >> 3)
}

pub const SCREEN_W: usize = 320;
pub const SCREEN_H: usize = 240;

pub const BG_MAIN: u16 = rgb565(0x0D, 0x11, 0x17);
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

pub const DSO_WAVEFORM_WIDTH: usize = 240;
pub const DSO_WAVEFORM_HEIGHT: usize = 200;
pub const DSO_WAVEFORM_OFFSET: usize = 4;
pub const SCALE_STEP: usize = 20;
pub const C_X: usize = 12;
pub const C_Y: usize = 10;

pub const DSO_CHAR_HEIGHT: usize = 18;
pub const DSO_HEIGHT_OFFSET: usize = 1;
pub const DSO_INFO_START_COLUMN: usize = 242;
pub const BAR_HEIGHT: usize = 28;
pub const BAR_Y: usize = SCREEN_H - BAR_HEIGHT; // 212 (1px divider at 209, pills at 213..237)
pub const BG_STATS_HEIGHT: usize = BAR_Y;

pub const PILL_HEIGHT: usize = 24;
pub const PILL_Y: usize = BAR_Y;
pub const PILL_X: [usize; 5] = [2, 78, 154, 216, 278];
pub const PILL_W: [usize; 5] = [74, 74, 60, 60, 40];

pub const LED_X_OFFSET: usize = 8;
pub const LED_Y_OFFSET: usize = 3;
pub const LED_WIDTH: usize = SCREEN_W - DSO_INFO_START_COLUMN - LED_X_OFFSET * 2;
pub const LED_HEIGHT: usize = 15;

pub const AUTOCAL_BOX_WIDTH: usize = 200;
pub const AUTOCAL_BOX_HEIGHT: usize = 80;
pub const AUTOCAL_BORDER: usize = 10;

pub const MIN_ROW: usize = 0;
pub const MAX_ROW: usize = 1;
pub const FREQ_ROW: usize = 2;
pub const TRIGGER_ROW: usize = 3;
pub const VOLTAGE_OFFSET_ROW: usize = 4;

pub const RIGHT_HAND_OFFSET: usize = 0;

pub const DISPLAY_LINE: [usize; 5] = [
    RIGHT_HAND_OFFSET + 2, // MIN_ROW
    RIGHT_HAND_OFFSET + 3, // MAX_ROW
    RIGHT_HAND_OFFSET + 5, // FREQ_ROW
    RIGHT_HAND_OFFSET + 7, // TRIGGER_ROW
    RIGHT_HAND_OFFSET + 9, // VOLTAGE_OFFSET_ROW
];

pub const HEADER_LINE: [usize; 6] = [
    RIGHT_HAND_OFFSET + 1,  // MIN_ROW ("MnMx")
    RIGHT_HAND_OFFSET + 1,  // MAX_ROW
    RIGHT_HAND_OFFSET + 4,  // FREQ_ROW ("Freq")
    RIGHT_HAND_OFFSET + 6,  // TRIGGER_ROW ("Trigg")
    RIGHT_HAND_OFFSET + 8,  // VOLTAGE_OFFSET_ROW ("Offset")
    RIGHT_HAND_OFFSET + 10, // ARMING_ROW
];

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
