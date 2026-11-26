//! Rust implementation of `dso_control.cpp` (`DsoControl`).

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsoCoupling {
    Dc = 0,
    Ac = 1,
    Gnd = 2,
}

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
    3, 3, 3,
];

pub struct DsoControl;

impl DsoControl {
    pub fn amp_code(val: usize) -> u8 {
        AMP_MAPPING[val.min(15)]
    }

    pub fn coupling_from_raw(raw: i32) -> DsoCoupling {
        if raw > 2900 {
            DsoCoupling::Gnd
        } else if raw > 1500 {
            DsoCoupling::Ac
        } else {
            DsoCoupling::Dc
        }
    }

    pub fn coupling_as_text(c: DsoCoupling) -> *const u8 {
        match c {
            DsoCoupling::Dc => c"DC".as_ptr().cast::<u8>(),
            DsoCoupling::Ac => c"AC".as_ptr().cast::<u8>(),
            DsoCoupling::Gnd => c"GND".as_ptr().cast::<u8>(),
        }
    }

    pub fn button_name(button: i32) -> *const u8 {
        match button {
            0 => c"VOLTAGE".as_ptr().cast::<u8>(),
            1 => c"TIME".as_ptr().cast::<u8>(),
            2 => c"TRIGGER".as_ptr().cast::<u8>(),
            3 => c"OK".as_ptr().cast::<u8>(),
            4 => c"ROTARY".as_ptr().cast::<u8>(),
            _ => c"???".as_ptr().cast::<u8>(),
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_control_amp_code(val: i32) -> u8 {
    DsoControl::amp_code(val.max(0) as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_control_coupling_from_raw(raw: i32) -> i32 {
    DsoControl::coupling_from_raw(raw) as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_control_coupling_text(c: i32) -> *const u8 {
    let coupling = match c {
        0 => DsoCoupling::Dc,
        1 => DsoCoupling::Ac,
        _ => DsoCoupling::Gnd,
    };
    DsoControl::coupling_as_text(coupling)
}
