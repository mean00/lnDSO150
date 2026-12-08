pub const EVENT_LONG_PRESS: i32 = 1;
pub const EVENT_SHORT_PRESS: i32 = 2;

pub const DSO_CONTROL_BUTTON_PORT_A: u8 = 32;

#[cfg(feature = "fnirsi_button")]
pub const BUTTON_MAPPING: [u8; 7] = [
    0,
    1,
    3,
    4,
    5,
    DSO_CONTROL_BUTTON_PORT_A + 12, // PA12 = Trigger
    DSO_CONTROL_BUTTON_PORT_A + 11, // PA11 = OK
];
#[cfg(all(not(feature = "fnirsi_button"), target_arch = "riscv32"))]
pub const BUTTON_MAPPING: [u8; 7] = [0, 1, 8, 4, 5, 6, 7];
#[cfg(all(not(feature = "fnirsi_button"), not(target_arch = "riscv32")))]
pub const BUTTON_MAPPING: [u8; 7] = [0, 1, 3, 4, 5, 6, 7];

pub const AMP_MAPPING: [u8; 16] = [
    1,     // GND   [0]
    8 + 4, // x14   [1]
    8 + 6, // x7    [2]
    8 + 7, // x3.5  [3]
    8 + 0, // x1.4  [4]
    8 + 5, // x0.7  [5]
    8 + 3, // x0.35 [6]
    4,     // /7    [7]
    6,     // /14   [8]
    7,     // /29   [9]
    0,     // /71   [10]
    5,     // /143  [11]
    3,     // /286  [12]
    3,
    3,
    3,
];
