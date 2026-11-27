//! PC simulator `DsoControl` shim fed by `macroquad` keyboard events.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

pub const EVENT_LONG_PRESS: i32 = 1;
pub const EVENT_SHORT_PRESS: i32 = 2;

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsoButton {
    Up = 0,
    Down = 1,
    Rotary = 2,
    Voltage = 3,
    Time = 4,
    Trigger = 5,
    Ok = 6,
}

impl DsoButton {
    pub fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Up),
            1 => Some(Self::Down),
            2 => Some(Self::Rotary),
            3 => Some(Self::Voltage),
            4 => Some(Self::Time),
            5 => Some(Self::Trigger),
            6 => Some(Self::Ok),
            _ => None,
        }
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsoCoupling {
    Gnd = 0,
    Dc = 1,
    Ac = 2,
}

impl DsoCoupling {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Gnd,
            1 => Self::Dc,
            _ => Self::Ac,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gnd => "GND",
            Self::Dc => "DC ",
            Self::Ac => "AC ",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Gnd => Self::Dc,
            Self::Dc => Self::Ac,
            Self::Ac => Self::Gnd,
        }
    }
}

static BUTTON_QUEUE: Mutex<VecDeque<i32>> = Mutex::new(VecDeque::new());
static ROTARY_COUNTER: AtomicI32 = AtomicI32::new(0);
static COUPLING_STATE: AtomicI32 = AtomicI32::new(DsoCoupling::Ac as i32);

pub struct DsoControl;

impl DsoControl {
    pub fn push_button_event(button: DsoButton, kind: i32) {
        if let Ok(mut q) = BUTTON_QUEUE.lock() {
            q.push_back((kind << 16) + (button as i32));
        }
    }

    pub fn push_rotary(delta: i32) {
        ROTARY_COUNTER.fetch_add(delta, Ordering::Relaxed);
    }

    pub fn toggle_coupling() {
        let cur = Self::get_coupling_state();
        COUPLING_STATE.store(cur.next() as i32, Ordering::Release);
    }

    pub fn get_q_button_event() -> i32 {
        if let Ok(mut q) = BUTTON_QUEUE.lock() {
            q.pop_front().unwrap_or(0)
        } else {
            0
        }
    }

    pub fn get_rotary_value() -> i32 {
        ROTARY_COUNTER.swap(0, Ordering::AcqRel)
    }

    pub fn get_coupling_state() -> DsoCoupling {
        DsoCoupling::from_i32(COUPLING_STATE.load(Ordering::Acquire))
    }

    pub fn get_coupling_state_as_str() -> &'static str {
        Self::get_coupling_state().as_str()
    }
}
