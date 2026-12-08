//! PC simulator `DSOCapture` shim generating a live synthetic waveform.
#![allow(clippy::mut_from_ref)]
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

pub const NB_CAPTURE_VOLTAGE: i32 = 11;
pub const DISPLAY_WAVEFORM_SAMPLES: usize = 320;
const SIM_SAMPLES: usize = DISPLAY_WAVEFORM_SAMPLES;

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerMode {
    Rising = 0,
    Falling = 1,
    Both = 2,
    Run = 3,
}

impl TriggerMode {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Rising,
            1 => Self::Falling,
            2 => Self::Both,
            _ => Self::Run,
        }
    }

    pub fn step(self, inc: i32) -> Self {
        Self::from_i32((self as i32 + inc).rem_euclid(4))
    }

    pub fn as_text(self) -> &'static str {
        match self {
            Self::Rising => "Up",
            Self::Falling => "Down",
            Self::Both => "Both",
            Self::Run => "None",
        }
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimeBase {
    Us10 = 0,
    Us20 = 1,
    Us50 = 2,
    Us100 = 3,
    Us200 = 4,
    Us500 = 5,
    Ms1 = 6,
    Ms2 = 7,
    Ms5 = 8,
    Ms10 = 9,
    Ms20 = 10,
    Ms50 = 11,
}

impl TimeBase {
    pub const MIN: Self = Self::Us10;
    pub const MAX: Self = Self::Ms50;

    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Us10),
            1 => Some(Self::Us20),
            2 => Some(Self::Us50),
            3 => Some(Self::Us100),
            4 => Some(Self::Us200),
            5 => Some(Self::Us500),
            6 => Some(Self::Ms1),
            7 => Some(Self::Ms2),
            8 => Some(Self::Ms5),
            9 => Some(Self::Ms10),
            10 => Some(Self::Ms20),
            11 => Some(Self::Ms50),
            _ => None,
        }
    }

    pub fn step(self, inc: i32) -> Self {
        let count = Self::MAX as i32 + 1;
        Self::from_i32((self as i32 + inc).rem_euclid(count)).unwrap_or(self)
    }

    pub fn as_text(self) -> &'static str {
        TIME_NAMES[self as usize]
    }

    pub fn us_per_div(self) -> f32 {
        TIME_US_PER_DIV[self as usize]
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoltageRange {
    Gnd = 0,
    Mv5 = 1,
    Mv10 = 2,
    Mv20 = 3,
    Mv50 = 4,
    Mv100 = 5,
    Mv200 = 6,
    Mv500 = 7,
    V1 = 8,
    V2 = 9,
    V5 = 10,
}

impl VoltageRange {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Gnd),
            1 => Some(Self::Mv5),
            2 => Some(Self::Mv10),
            3 => Some(Self::Mv20),
            4 => Some(Self::Mv50),
            5 => Some(Self::Mv100),
            6 => Some(Self::Mv200),
            7 => Some(Self::Mv500),
            8 => Some(Self::V1),
            9 => Some(Self::V2),
            10 => Some(Self::V5),
            _ => None,
        }
    }

    pub fn step_capture(self, inc: i32) -> Self {
        Self::from_i32((self as i32 + inc).rem_euclid(NB_CAPTURE_VOLTAGE)).unwrap_or(self)
    }

    pub fn as_text(self) -> &'static str {
        VOLTAGE_NAMES[self as usize]
    }

    pub fn display_gain(self) -> f32 {
        DISPLAY_GAINS[self as usize]
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureState {
    Stopped = 0,
    Running = 1,
    Done = 2,
}

const VOLTAGE_NAMES: [&str; 11] = [
    "GND", "5mv", "10mv", "20mv", "50mv", "100mv", "200mv", "500mV", "1v", "2v", "5v",
];

const DISPLAY_GAINS: [f32; 11] = [
    20000.0, 4000.0, 2000.0, 1000.0, 400.0, 200.0, 100.0, 40.0, 20.0, 10.0, 4.0,
];

const TIME_NAMES: [&str; 12] = [
    "10us", "20us", "50us", "100us", "200us", "500us", "1ms", "2ms", "5ms", "10ms", "20ms", "50ms",
];

const TIME_US_PER_DIV: [f32; 12] = [
    10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0, 50000.0,
];

struct CaptureBufCell(std::cell::UnsafeCell<[f32; SIM_SAMPLES]>);
unsafe impl Sync for CaptureBufCell {}

impl CaptureBufCell {
    const fn new() -> Self {
        Self(std::cell::UnsafeCell::new([0.0; SIM_SAMPLES]))
    }

    #[inline(always)]
    fn as_mut(&self) -> &mut [f32; SIM_SAMPLES] {
        unsafe { &mut *self.0.get() }
    }

    #[inline(always)]
    fn as_slice(&self) -> &[f32; SIM_SAMPLES] {
        unsafe { &*self.0.get() }
    }
}

static SIM_CAPTURE_BUF: CaptureBufCell = CaptureBufCell::new();
static CURRENT_VOLTAGE_RANGE: AtomicI32 = AtomicI32::new(VoltageRange::V1 as i32);
static CURRENT_TIME_BASE: AtomicI32 = AtomicI32::new(TimeBase::Ms1 as i32);
static TRIGGER_MODE: AtomicI32 = AtomicI32::new(TriggerMode::Run as i32);
static TRIGGER_VOLT_BITS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static CAPTURE_STATE: AtomicI32 = AtomicI32::new(CaptureState::Running as i32);
static COUPLING_AC: AtomicBool = AtomicBool::new(true);
static SIM_WAS_TRIGGERED: AtomicBool = AtomicBool::new(false);

pub struct DSOCapture;

impl DSOCapture {
    pub fn time_base_to_frequency(_tb: TimeBase) -> i32 {
        1
    }
    pub fn get_data_minmax() -> (f32, f32) {
        (0.3, 5.0)
    }
    pub fn get_min_voltage_value() -> f32 {
        0.3
    }
    pub fn generate_sim_wave(phase: f32) {
        let tb = Self::get_time_base() as usize;
        let us_per_px = TIME_US_PER_DIV[tb] / 20.0;
        let is_gnd = crate::dso_control::DsoControl::get_coupling_state()
            == crate::dso_control::DsoCoupling::Gnd;
        let is_dc = crate::dso_control::DsoControl::get_coupling_state()
            == crate::dso_control::DsoCoupling::Dc;
        let dc_offset = if is_dc { 1.65 } else { 0.0 };
        let amp = 1.65f32;
        let mode = Self::get_trigger_mode();
        let trig_v = Self::get_trigger_voltage();
        let can_trig = !is_gnd
            && mode != TriggerMode::Run
            && trig_v >= (dc_offset - amp)
            && trig_v <= (dc_offset + amp);
        SIM_WAS_TRIGGERED.store(can_trig, Ordering::Release);

        let mid_t_sec = ((SIM_SAMPLES / 2) as f32) * us_per_px * 1e-6;
        let mid_arg = 2.0 * std::f32::consts::PI * 1000.0 * mid_t_sec;
        let phase_shift = if can_trig {
            let norm = ((trig_v - dc_offset) / amp).clamp(-1.0, 1.0);
            let target_arg = match mode {
                TriggerMode::Falling => std::f32::consts::PI - norm.asin(),
                _ => norm.asin(),
            };
            target_arg - mid_arg
        } else {
            phase
        };
        let buf = SIM_CAPTURE_BUF.as_mut();
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = if is_gnd {
                0.0
            } else {
                let t_sec = (i as f32) * us_per_px * 1e-6;
                let arg = 2.0 * std::f32::consts::PI * 1000.0 * t_sec + phase_shift;
                dc_offset + 1.65 * arg.sin()
            };
        }
    }

    pub fn start_capture(_samples: i32) {
        CAPTURE_STATE.store(CaptureState::Running as i32, Ordering::Release);
    }

    pub fn stop_capture() {
        CAPTURE_STATE.store(CaptureState::Stopped as i32, Ordering::Release);
    }

    pub fn state() -> CaptureState {
        match CAPTURE_STATE.load(Ordering::Acquire) {
            1 => CaptureState::Running,
            2 => CaptureState::Done,
            _ => CaptureState::Stopped,
        }
    }

    pub fn set_time_base(tb: TimeBase) {
        CURRENT_TIME_BASE.store(tb as i32, Ordering::Release);
    }

    pub fn get_time_base() -> TimeBase {
        TimeBase::from_i32(CURRENT_TIME_BASE.load(Ordering::Acquire)).unwrap_or(TimeBase::Ms1)
    }

    pub fn get_time_base_as_text() -> &'static str {
        Self::get_time_base().as_text()
    }

    pub fn set_trigger_mode(mode: TriggerMode) {
        TRIGGER_MODE.store(mode as i32, Ordering::Release);
    }

    pub fn get_trigger_mode() -> TriggerMode {
        TriggerMode::from_i32(TRIGGER_MODE.load(Ordering::Acquire))
    }

    pub fn get_trigger_mode_as_text() -> &'static str {
        Self::get_trigger_mode().as_text()
    }

    pub fn set_voltage_range(range: VoltageRange) -> bool {
        CURRENT_VOLTAGE_RANGE.store(range as i32, Ordering::Release);
        true
    }

    pub fn get_voltage_range() -> VoltageRange {
        VoltageRange::from_i32(CURRENT_VOLTAGE_RANGE.load(Ordering::Acquire))
            .unwrap_or(VoltageRange::V1)
    }

    pub fn get_voltage_range_as_text() -> &'static str {
        Self::get_voltage_range().as_text()
    }

    pub fn get_volt_to_pix() -> f32 {
        Self::get_voltage_range().display_gain()
    }

    pub fn set_trigger_voltage(v: f32) {
        TRIGGER_VOLT_BITS.store(v.to_bits(), Ordering::Release);
    }

    pub fn get_trigger_voltage() -> f32 {
        f32::from_bits(TRIGGER_VOLT_BITS.load(Ordering::Acquire))
    }

    pub fn last_capture_triggered() -> bool {
        SIM_WAS_TRIGGERED.load(Ordering::Acquire)
    }

    pub fn set_coupling_mode(is_ac: bool) {
        COUPLING_AC.store(is_ac, Ordering::Release);
    }

    pub fn compute_frequency() -> i32 {
        if crate::dso_control::DsoControl::get_coupling_state()
            == crate::dso_control::DsoCoupling::Gnd
        {
            0
        } else {
            1000
        }
    }

    pub fn with_capture_buf<R>(n: usize, f: impl FnOnce(&[f32]) -> R) -> R {
        let len = n.min(SIM_SAMPLES);
        f(&SIM_CAPTURE_BUF.as_slice()[..len])
    }

    pub fn get_data(out_min: &mut f32, out_max: &mut f32) -> i32 {
        let mut mn = f32::MAX;
        let mut mx = f32::MIN;
        for &v in SIM_CAPTURE_BUF.as_slice().iter() {
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
        *out_min = mn;
        *out_max = mx;
        SIM_SAMPLES as i32
    }
}
