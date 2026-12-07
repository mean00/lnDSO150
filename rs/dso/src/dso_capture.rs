//! Pure Rust implementation of `DSOCapture` (`capture/dso_capture.cpp`).

use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use rs_timer_bluepill::registers::{TIMER_CHANNEL_3, TIMER_INSTANCE_3};
use rust_esprit::ConstSingleton;
use rust_esprit::rs_rcu_bluepill::{AdcPrescaler, Peripheral, get_clock};

use crate::dso_adc::{DsoAdcState, RsDsoAdc, RustAdcCallbacks};

pub type CaptureCb = unsafe extern "C" fn();

pub const NB_CAPTURE_VOLTAGE: i32 = 11;
pub const NB_TIME_BASES: usize = 12;
pub const NB_GAIN_RANGES: usize = 12;
/// `320` displayed samples (`160` pre + `160` post) + `16` ISR stop-guard slots.
pub const DSO_CAPTURE_INTERNAL_BUFFER_SIZE: usize = 336;
const NUM_PING_PONG_BUFFERS: usize = 2;

pub const DISPLAY_WAVEFORM_SAMPLES: usize = 320;

#[inline]
const fn wrap_ring_idx(idx: usize) -> usize {
    if idx >= DSO_CAPTURE_INTERNAL_BUFFER_SIZE {
        idx - DSO_CAPTURE_INTERNAL_BUFFER_SIZE
    } else {
        idx
    }
}
const PIXELS_PER_DIV: i32 = 20;
const US_PER_SEC_PIXELS: i32 = PIXELS_PER_DIV * 1_000_000;

const ADC0_INSTANCE: u32 = 0;
const TIMER_ADC_ID: u32 = TIMER_INSTANCE_3;
const TIMER_ADC_CHANNEL: u32 = TIMER_CHANNEL_3;
const LN_VENDOR_GD: u32 = 2;

const ADC_MIN_COUNTS: i32 = 0;
const ADC_MAX_COUNTS: i32 = 4095;
const ADC_HYSTERESIS_COUNTS: i32 = 8;
const ADC_LOW_CLAMP_MIN: i32 = 1;
const ADC_LOW_CLAMP_MAX: i32 = 4093;
const ADC_HIGH_CLAMP_MIN: i32 = 2;
const ADC_HIGH_CLAMP_MAX: i32 = 4094;
const MAX_TRIGGER_LOOKBACK: usize = 8;
const ADC_NOMINAL_MID_OFFSET: i32 = 2048;

const MAX_FREQ_EDGES: usize = 15;
const MIN_FREQ_EDGES: usize = 3;
const MIN_FREQ_THIRD_COUNTS: i32 = 10;
const FREQ_SCALE: i32 = 1_000;

const NOMINAL_VCC_MV: f32 = 3300.0;
const MV_TO_ADC_SCALE_DENOM: f32 = 4095.0 * 1000.0;
const MIN_VALID_MULTIPLIER: f32 = 1e-9;

const OVERSAMPLING_PREFER_THRESHOLD: u32 = 84;
const MAX_OVERSAMPLING_LOG2: u32 = 8;
const ADC_TOTAL_CONVERSION_CYCLES: [u32; 8] = [14, 20, 26, 41, 54, 68, 84, 252];

const MAX_DISPLAY_SATURATION_PIXELS: f32 = 116.0;
const MIN_DISPLAY_SWING_PIXELS: f32 = 44.0;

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

    pub fn next(self) -> Option<Self> {
        Self::from_i32(self as i32 + 1)
    }

    pub fn step(self, inc: i32) -> Self {
        let count = Self::MAX as i32 + 1;
        Self::from_i32((self as i32 + inc).rem_euclid(count)).unwrap_or(self)
    }

    pub fn as_text(self) -> &'static str {
        TIME_NAMES[self as usize]
    }

    pub fn sampling_fq(self) -> i32 {
        TIME_FQ[self as usize]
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
    pub const MAX: Self = Self::V5;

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

    pub fn next(self) -> Option<Self> {
        Self::from_i32(self as i32 + 1)
    }

    pub fn prev(self) -> Option<Self> {
        if self as i32 > 1 {
            Self::from_i32(self as i32 - 1)
        } else {
            None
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

    pub fn gain_range(self) -> i32 {
        VOLTAGE_GAIN_RANGES[self as usize]
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureState {
    Stopped = 0,
    Running = 1,
    Done = 2,
}

#[derive(Clone, Copy)]
struct TimeAdcTiming {
    prescaler: AdcPrescaler,
    smpt_cycles: u32,
    oversampling_log2: u32,
    has_hw_oversampling: bool,
}

impl TimeAdcTiming {
    const fn default_entry() -> Self {
        Self {
            prescaler: AdcPrescaler::Div2,
            smpt_cycles: 7,
            oversampling_log2: 0,
            has_hw_oversampling: false,
        }
    }
}

const VOLTAGE_NAMES: [&str; 11] = [
    "GND", "5mv", "10mv", "20mv", "50mv", "100mv", "200mv", "500mV", "1v", "2v", "5v",
];

// Maps `VoltageRange` -> `DSOInputGain::InputGainRange` (`capture/dso_capture_const.cpp`)
const VOLTAGE_GAIN_RANGES: [i32; 11] = [0, 1, 1, 2, 3, 4, 5, 7, 7, 8, 9];

const DISPLAY_GAINS: [f32; 11] = [
    20000.0, 4000.0, 2000.0, 1000.0, 400.0, 200.0, 100.0, 40.0, 20.0, 10.0, 4.0,
];

const TIME_NAMES: [&str; NB_TIME_BASES] = [
    "10us", "20us", "50us", "100us", "200us", "500us", "1ms", "2ms", "5ms", "10ms", "20ms", "50ms",
];

const TIME_US_PER_DIV: [f32; NB_TIME_BASES] = [
    10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0, 50000.0,
];

const fn fq_us(us: i32) -> i32 {
    US_PER_SEC_PIXELS / us
}

const TIME_FQ: [i32; NB_TIME_BASES] = [
    fq_us(10),
    fq_us(20),
    fq_us(50),
    fq_us(100),
    fq_us(200),
    fq_us(500),
    fq_us(1_000),
    fq_us(2_000),
    fq_us(5_000),
    fq_us(10_000),
    fq_us(20_000),
    fq_us(50_000),
];

unsafe extern "C" {
    #[link_name = "_ZN12DSOInputGain12setGainRangeENS_14InputGainRangeE"]
    fn cpp_set_gain_range(range: i32) -> bool;

    #[link_name = "_ZN12DSOInputGain9getOffsetEi"]
    fn cpp_get_offset(dc0_ac1: i32) -> i32;

    #[link_name = "_ZN12DSOInputGain13getMultiplierEv"]
    fn cpp_get_multiplier() -> f32;

    #[link_name = "_ZN12DSOInputGain20preComputeMultiplierEv"]
    fn cpp_pre_compute_multiplier() -> bool;

    #[link_name = "_ZN12DSOInputGain19getCalibrationTableEi"]
    fn cpp_get_calibration_table(dc0_ac1: i32) -> *mut u16;

    static raw_multipliers: [f32; NB_GAIN_RANGES + 1];

    static mut captureBuffer: *mut f32;
}

static mut INTERNAL_ADC_BUF_STORAGE: [[u16; DSO_CAPTURE_INTERNAL_BUFFER_SIZE]; NUM_PING_PONG_BUFFERS] =
    [[0; DSO_CAPTURE_INTERNAL_BUFFER_SIZE]; NUM_PING_PONG_BUFFERS];

/// Kept exported for C++ link compatibility (`capture/dso_frequency.cpp`).
#[unsafe(no_mangle)]
pub static mut internalAdcBuffer: *mut u16 =
    (&raw mut INTERNAL_ADC_BUF_STORAGE).cast::<u16>();

#[unsafe(export_name = "_ZN10DSOCapture3_nbE")]
pub static mut DSO_CAPTURE_NB: i32 = DISPLAY_WAVEFORM_SAMPLES as i32;

#[unsafe(export_name = "_ZN10DSOCapture15currentTimeBaseE")]
pub static mut DSO_CAPTURE_TIME_BASE: i32 = TimeBase::Ms1 as i32;

#[unsafe(export_name = "_ZN10DSOCapture17_couplingModeIsACE")]
pub static mut DSO_CAPTURE_COUPLING_AC: bool = false;

static CURRENT_VOLTAGE_RANGE: AtomicI32 = AtomicI32::new(VoltageRange::V1 as i32);
static TRIGGER_MODE: AtomicI32 = AtomicI32::new(TriggerMode::Run as i32);
static TRIGGER_VOLT_BITS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static TRIGGER_ADC: AtomicI32 = AtomicI32::new(ADC_NOMINAL_MID_OFFSET);
static DMA_BUF_IDX: AtomicUsize = AtomicUsize::new(0);
static DMA_WAS_TRIGGERED: AtomicBool = AtomicBool::new(false);
static READY_BUF_IDX: AtomicUsize = AtomicUsize::new(0);
static READY_TRIG_LOC: AtomicI32 = AtomicI32::new(0);
static READY_WAS_TRIGGERED: AtomicBool = AtomicBool::new(false);
static READY_TIME_BASE: AtomicI32 = AtomicI32::new(TimeBase::Ms1 as i32);
static CAPTURE_STATE: AtomicI32 = AtomicI32::new(CaptureState::Stopped as i32);
static CAPTURE_CB: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());
static CAPTURE_PIN: AtomicU32 = AtomicU32::new(0);
static VCC_MV_BITS: AtomicU32 = AtomicU32::new(NOMINAL_VCC_MV.to_bits());
static VREF_ADC_MUL_BITS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());

static TIME_ADC_TABLE: ConstSingleton<[TimeAdcTiming; NB_TIME_BASES]> =
    ConstSingleton::new([TimeAdcTiming::default_entry(); NB_TIME_BASES]);
static RUST_ADC: rust_esprit::LateSingleton<RsDsoAdc> = rust_esprit::LateSingleton::empty();

static ADC_CAPTURE_CBS: RustAdcCallbacks = RustAdcCallbacks {
    init_watchdog: adc_init_watchdog,
    arm_watchdog: adc_arm_watchdog,
    refine_trigger: adc_refine_trigger,
};

#[inline(always)]
fn internal_adc_buf_mut(idx: usize) -> &'static mut [u16; DSO_CAPTURE_INTERNAL_BUFFER_SIZE] {
    let slot = idx & (NUM_PING_PONG_BUFFERS - 1);
    unsafe { &mut (&mut *(&raw mut INTERNAL_ADC_BUF_STORAGE))[slot] }
}

#[inline(always)]
fn internal_adc_buf(idx: usize) -> &'static [u16; DSO_CAPTURE_INTERNAL_BUFFER_SIZE] {
    let slot = idx & (NUM_PING_PONG_BUFFERS - 1);
    unsafe { &(&*(&raw const INTERNAL_ADC_BUF_STORAGE))[slot] }
}

#[inline(always)]
fn capture_output_slice_mut(len: usize) -> Option<&'static mut [f32]> {
    let ptr = unsafe { captureBuffer };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { core::slice::from_raw_parts_mut(ptr, len) })
    }
}

fn is_gd32_vendor() -> bool {
    #[cfg(target_arch = "arm")]
    {
        rust_esprit::rs_gd32fx::cpuid::vendor() == LN_VENDOR_GD
    }
    #[cfg(not(target_arch = "arm"))]
    {
        false
    }
}

fn lin2log2(input: u32) -> u32 {
    let mut out = 0u32;
    while input > (1u32 << (out + 1)) && out < MAX_OVERSAMPLING_LOG2 {
        out += 1;
    }
    out
}

fn compute_time_adc_table() {
    let adc_input_clock = get_clock(Peripheral::Adc0) / 2;
    let max_timer_fq = get_clock(Peripheral::Timer3) / 4;
    let has_hw_oversampling = is_gd32_vendor();

    TIME_ADC_TABLE.with(|table| {
        for (i, entry) in table.iter_mut().enumerate() {
            let sampling_fq = (TIME_FQ[i].max(1)) as u32;
            let mut r = adc_input_clock / sampling_fq;
            let mut over_sampling = 0u32;

            if has_hw_oversampling && r >= 2 * OVERSAMPLING_PREFER_THRESHOLD {
                over_sampling = lin2log2(r / OVERSAMPLING_PREFER_THRESHOLD);
                while (sampling_fq << over_sampling) > max_timer_fq && over_sampling > 0 {
                    over_sampling -= 1;
                }
                r >>= over_sampling;
            }

            let mut smpt_code = 0u32;
            for (c, &cycles) in ADC_TOTAL_CONVERSION_CYCLES.iter().enumerate().rev() {
                if r > cycles {
                    smpt_code = c as u32;
                    break;
                }
            }

            *entry = TimeAdcTiming {
                prescaler: AdcPrescaler::Div2,
                smpt_cycles: smpt_code,
                oversampling_log2: over_sampling,
                has_hw_oversampling,
            };
        }
    });
}

fn apply_time_base_to_adc(tb: TimeBase, pin: u32) {
    let timing = TIME_ADC_TABLE.with(|t| t[tb as usize]);
    RUST_ADC.try_with(|adc| {
        adc.configure_source(
            tb.sampling_fq() as u32,
            pin,
            timing.prescaler,
            timing.smpt_cycles,
            timing.oversampling_log2,
            timing.has_hw_oversampling,
        );
    });
}

fn adc_capture_done_cb(_nb: usize, _mid: bool, seg: usize) {
    let dma_idx = DMA_BUF_IDX.load(Ordering::Relaxed);
    let was_triggered = DMA_WAS_TRIGGERED.load(Ordering::Relaxed);
    let tb_raw = unsafe { DSO_CAPTURE_TIME_BASE };

    READY_BUF_IDX.store(dma_idx, Ordering::Release);
    READY_TRIG_LOC.store(seg as i32, Ordering::Release);
    READY_WAS_TRIGGERED.store(was_triggered, Ordering::Release);
    READY_TIME_BASE.store(tb_raw, Ordering::Release);
    CAPTURE_STATE.store(CaptureState::Done as i32, Ordering::Release);

    let ptr = CAPTURE_CB.load(Ordering::Acquire);
    if !ptr.is_null() {
        let cb: CaptureCb = unsafe { core::mem::transmute::<*mut (), CaptureCb>(ptr) };
        unsafe { cb() };
    }
}

#[inline]
fn trigger_thresholds() -> (u16, u16) {
    let trig_adc = TRIGGER_ADC.load(Ordering::Relaxed);
    let low = (trig_adc - ADC_HYSTERESIS_COUNTS).clamp(ADC_LOW_CLAMP_MIN, ADC_LOW_CLAMP_MAX) as u16;
    let high =
        (trig_adc + ADC_HYSTERESIS_COUNTS).clamp(ADC_HIGH_CLAMP_MIN, ADC_HIGH_CLAMP_MAX) as u16;
    (low, high)
}

fn adc_init_watchdog(last_sample: u16) -> (DsoAdcState, u16, u16) {
    let (low, high) = trigger_thresholds();
    let max_u16 = ADC_MAX_COUNTS as u16;
    match DSOCapture::get_trigger_mode() {
        TriggerMode::Rising | TriggerMode::Run => {
            if last_sample < low {
                (DsoAdcState::ArmedRising, 0, high)
            } else {
                (DsoAdcState::ArmingRising, low, max_u16)
            }
        }
        TriggerMode::Falling => {
            if last_sample > high {
                (DsoAdcState::ArmedFalling, low, max_u16)
            } else {
                (DsoAdcState::ArmingFalling, 0, high)
            }
        }
        TriggerMode::Both => {
            if last_sample < low {
                (DsoAdcState::ArmedRising, 0, high)
            } else if last_sample > high {
                (DsoAdcState::ArmedFalling, low, max_u16)
            } else {
                (DsoAdcState::ArmingBoth, low, high)
            }
        }
    }
}

fn adc_arm_watchdog(
    state: DsoAdcState,
    prev_sample: u16,
    last_sample: u16,
) -> (DsoAdcState, u16, u16) {
    let (low, high) = trigger_thresholds();
    let max_u16 = ADC_MAX_COUNTS as u16;
    match state {
        DsoAdcState::ArmingRising => (DsoAdcState::ArmedRising, 0, high),
        DsoAdcState::ArmingFalling => (DsoAdcState::ArmedFalling, low, max_u16),
        DsoAdcState::ArmingBoth => {
            if last_sample < low {
                (DsoAdcState::ArmedRising, 0, high)
            } else if last_sample > high {
                (DsoAdcState::ArmedFalling, low, max_u16)
            } else if last_sample >= prev_sample {
                (DsoAdcState::ArmedFalling, low, max_u16)
            } else {
                (DsoAdcState::ArmedRising, 0, high)
            }
        }
        _ => (DsoAdcState::ArmedRising, 0, high),
    }
}

fn adc_refine_trigger(state: DsoAdcState, ring: &[u16], cur_idx: usize) -> usize {
    let n = ring.len();
    if n == 0 {
        return 0;
    }
    let trig_adc = TRIGGER_ADC
        .load(Ordering::Relaxed)
        .clamp(ADC_MIN_COUNTS, ADC_MAX_COUNTS) as u16;
    let is_rising = state != DsoAdcState::ArmedFalling;

    let newest_idx = (cur_idx + n - 1) % n;
    let newest = ring[newest_idx];

    if is_rising {
        if newest < trig_adc {
            return cur_idx % n;
        }
        let mut best = newest_idx;
        for k in 1..=MAX_TRIGGER_LOOKBACK.min(n - 1) {
            let idx = (cur_idx + n - k) % n;
            let prev = ring[(idx + n - 1) % n];
            if ring[idx] >= trig_adc {
                best = idx;
                if prev < trig_adc {
                    return idx;
                }
            } else {
                break;
            }
        }
        best
    } else {
        if newest > trig_adc {
            return cur_idx % n;
        }
        let mut best = newest_idx;
        for k in 1..=MAX_TRIGGER_LOOKBACK.min(n - 1) {
            let idx = (cur_idx + n - k) % n;
            let prev = ring[(idx + n - 1) % n];
            if ring[idx] <= trig_adc {
                best = idx;
                if prev > trig_adc {
                    return idx;
                }
            } else {
                break;
            }
        }
        best
    }
}

#[inline]
fn ready_ring_start(nb: usize, was_triggered: bool, trig_loc: i32) -> usize {
    if was_triggered {
        ((trig_loc - (nb as i32) / 2).rem_euclid(DSO_CAPTURE_INTERNAL_BUFFER_SIZE as i32)) as usize
    } else {
        0
    }
}

#[inline]
fn current_adc_offset() -> i32 {
    let is_ac = i32::from(unsafe { DSO_CAPTURE_COUPLING_AC });
    let offset = unsafe { cpp_get_offset(is_ac) };
    if offset == 0 {
        ADC_NOMINAL_MID_OFFSET
    } else {
        offset
    }
}

#[inline]
fn effective_multiplier() -> f32 {
    let raw_mul = unsafe { cpp_get_multiplier() };
    let vcc_mv = f32::from_bits(VCC_MV_BITS.load(Ordering::Relaxed));
    let vref_mul = f32::from_bits(VREF_ADC_MUL_BITS.load(Ordering::Relaxed));
    raw_mul * (vcc_mv * vref_mul / MV_TO_ADC_SCALE_DENOM)
}

fn volt_to_adc_value(v: f32) -> i32 {
    let mul = effective_multiplier();
    let offset = current_adc_offset();
    if mul.abs() < MIN_VALID_MULTIPLIER {
        return offset;
    }
    ((v / mul) as i32 + offset).clamp(ADC_MIN_COUNTS, ADC_MAX_COUNTS)
}

fn refresh_trigger_adc() {
    let v = DSOCapture::get_trigger_voltage();
    TRIGGER_ADC.store(volt_to_adc_value(v), Ordering::Release);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_capture_init(pin: u32) {
    rs_dso_capture_initialize(pin);
}

#[unsafe(export_name = "_ZN10DSOCapture10initializeE5lnPin")]
pub extern "C" fn rs_dso_capture_initialize(pin: u32) {
    CAPTURE_PIN.store(pin, Ordering::Relaxed);
    unsafe {
        internalAdcBuffer = (&raw mut INTERNAL_ADC_BUF_STORAGE).cast::<u16>();
        let _ = cpp_pre_compute_multiplier();
    }
    compute_time_adc_table();

    let adc = RsDsoAdc::new(ADC0_INSTANCE, TIMER_ADC_ID, TIMER_ADC_CHANNEL);
    VCC_MV_BITS.store(adc.vcc_mv().to_bits(), Ordering::Relaxed);
    RUST_ADC.init(adc);

    RUST_ADC.try_with(|adc| {
        adc.set_rust_callbacks(&ADC_CAPTURE_CBS);
        adc.set_rust_done_cb(Some(adc_capture_done_cb));
    });
    apply_time_base_to_adc(TimeBase::Ms1, pin);
    refresh_trigger_adc();
}

pub struct DSOCapture;

impl DSOCapture {
    /// Precompute input gain multipliers from `DSOInputGain` resistor dividers.
    pub fn init_default_gain_multipliers() {
        unsafe {
            let _ = cpp_pre_compute_multiplier();
        }
        refresh_trigger_adc();
    }

    pub fn start_capture(samples: i32) {
        let nb = samples.clamp(1, DISPLAY_WAVEFORM_SAMPLES as i32) as usize;
        unsafe {
            DSO_CAPTURE_NB = nb as i32;
        }
        RUST_ADC.try_with(|adc| {
            match Self::state() {
                CaptureState::Running | CaptureState::Done => adc.stop_capture(),
                CaptureState::Stopped => {}
            }
            adc.set_rust_done_cb(Some(adc_capture_done_cb));

            let next_idx = (READY_BUF_IDX.load(Ordering::Acquire) ^ 1) & (NUM_PING_PONG_BUFFERS - 1);
            let mode = Self::get_trigger_mode();
            DMA_BUF_IDX.store(next_idx, Ordering::Release);
            DMA_WAS_TRIGGERED.store(mode != TriggerMode::Run, Ordering::Release);
            CAPTURE_STATE.store(CaptureState::Running as i32, Ordering::Release);

            let buf = internal_adc_buf_mut(next_idx);
            match mode {
                TriggerMode::Run => {
                    adc.start_dma_slice(&mut buf[..nb]);
                }
                TriggerMode::Rising | TriggerMode::Falling | TriggerMode::Both => {
                    adc.start_triggered_slice(buf);
                }
            }
        });
    }

    pub fn stop_capture() {
        RUST_ADC.try_with(|adc| adc.stop_capture());
        CAPTURE_STATE.store(CaptureState::Stopped as i32, Ordering::Release);
    }

    pub fn set_time_base(tb: TimeBase) {
        unsafe {
            DSO_CAPTURE_TIME_BASE = tb as i32;
        }
        let pin = CAPTURE_PIN.load(Ordering::Relaxed);
        apply_time_base_to_adc(tb, pin);
    }

    pub fn get_time_base() -> TimeBase {
        let raw = unsafe { DSO_CAPTURE_TIME_BASE };
        TimeBase::from_i32(raw).unwrap_or(TimeBase::Ms1)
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
        let ok = unsafe { cpp_set_gain_range(range.gain_range()) };
        refresh_trigger_adc();
        ok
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

    pub fn get_data_minmax() -> (f32, f32) {
        let mut mn: f32 = 0.0;
        let mut mx: f32 = 0.0;
        let _ = Self::get_data(&mut mn, &mut mx);
        (mn, mx)
    }

    pub fn get_data(out_min: &mut f32, out_max: &mut f32) -> i32 {
        let nb = (unsafe { DSO_CAPTURE_NB }).clamp(0, DISPLAY_WAVEFORM_SAMPLES as i32) as usize;
        if nb == 0 {
            *out_min = 0.0;
            *out_max = 0.0;
            return 0;
        }

        let offset = current_adc_offset();
        let multiplier = effective_multiplier();

        let ready_idx = READY_BUF_IDX.load(Ordering::Acquire);
        let was_triggered = READY_WAS_TRIGGERED.load(Ordering::Acquire);
        let trig = READY_TRIG_LOC.load(Ordering::Acquire);
        let start = ready_ring_start(nb, was_triggered, trig);

        let adc_buf = internal_adc_buf(ready_idx);
        let mut out_buf = capture_output_slice_mut(nb);
        let mut mmin = ADC_MAX_COUNTS;
        let mut mmax = ADC_MIN_COUNTS;

        for i in 0..nb {
            let idx = wrap_ring_idx(start + i);
            let adc = adc_buf[idx] as i32;
            if adc < mmin {
                mmin = adc;
            }
            if adc > mmax {
                mmax = adc;
            }
            let v = ((adc - offset) as f32) * multiplier;
            if let Some(dst) = out_buf.as_deref_mut() {
                dst[i] = v;
            }
        }

        *out_min = ((mmin - offset) as f32) * multiplier;
        *out_max = ((mmax - offset) as f32) * multiplier;
        nb as i32
    }

    pub fn capture_buffer_ptr() -> *const f32 {
        unsafe { captureBuffer }
    }

    pub fn get_max_voltage_value() -> f32 {
        MAX_DISPLAY_SATURATION_PIXELS / Self::get_volt_to_pix()
    }

    pub fn get_min_voltage_value() -> f32 {
        MIN_DISPLAY_SWING_PIXELS / Self::get_volt_to_pix()
    }

    pub fn compute_frequency() -> i32 {
        let nb = (unsafe { DSO_CAPTURE_NB }).clamp(0, DISPLAY_WAVEFORM_SAMPLES as i32) as usize;
        if nb < 2 {
            return 0;
        }
        let ready_idx = READY_BUF_IDX.load(Ordering::Acquire);
        let was_triggered = READY_WAS_TRIGGERED.load(Ordering::Acquire);
        let trig = READY_TRIG_LOC.load(Ordering::Acquire);
        let tb = TimeBase::from_i32(READY_TIME_BASE.load(Ordering::Acquire)).unwrap_or(TimeBase::Ms1);

        let start = ready_ring_start(nb, was_triggered, trig);
        let ring = internal_adc_buf(ready_idx);

        let mut xmin = ADC_MAX_COUNTS + 1;
        let mut xmax = ADC_MIN_COUNTS;
        for i in 0..nb {
            let v = ring[wrap_ring_idx(start + i)] as i32;
            if v > xmax {
                xmax = v;
            }
            if v < xmin {
                xmin = v;
            }
        }
        let third = (xmax - xmin) / 3;
        if third < MIN_FREQ_THIRD_COUNTS {
            return 0;
        }
        let low_threshold = xmin + third;
        let high_threshold = xmax - third;

        let mut fdelta = [0usize; MAX_FREQ_EDGES];
        let mut nb_edges = 0usize;
        let mut looking_for_max = false;

        for i in 0..(nb - 1) {
            if nb_edges >= MAX_FREQ_EDGES {
                break;
            }
            let s0 = ring[wrap_ring_idx(start + i)] as i32;
            let s1 = ring[wrap_ring_idx(start + i + 1)] as i32;
            if !looking_for_max {
                if s0 > low_threshold && s1 <= low_threshold {
                    looking_for_max = true;
                }
            } else if s0 <= high_threshold && s1 > high_threshold {
                fdelta[nb_edges] = i;
                nb_edges += 1;
                looking_for_max = false;
            }
        }

        if nb_edges < MIN_FREQ_EDGES {
            return 0;
        }
        let total_span = (fdelta[nb_edges - 1] - fdelta[0]) as i32;
        let avg_period_x1000 = (FREQ_SCALE * total_span) / ((nb_edges - 1) as i32);
        if avg_period_x1000 <= 0 {
            return 0;
        }
        let sampling_fq = tb.sampling_fq() as f32;
        ((sampling_fq * (FREQ_SCALE as f32)) / (avg_period_x1000 as f32)) as i32
    }

    pub fn time_base_to_frequency(tb: TimeBase) -> i32 {
        match tb {
            TimeBase::Us10 => 100_000,
            TimeBase::Us20 => 40_000,
            TimeBase::Us50 => 20_000,
            TimeBase::Us100 => 10_000,
            TimeBase::Us200 => 5_000,
            TimeBase::Us500 => 2_000,
            TimeBase::Ms1 => 1_000,
            TimeBase::Ms2 => 500,
            TimeBase::Ms5 => 200,
            TimeBase::Ms10 => 100,
            TimeBase::Ms20 => 50,
            TimeBase::Ms50 => 20,
        }
    }

    pub fn set_trigger_voltage(v: f32) {
        TRIGGER_VOLT_BITS.store(v.to_bits(), Ordering::Release);
        TRIGGER_ADC.store(volt_to_adc_value(v), Ordering::Release);
    }

    pub fn get_trigger_voltage() -> f32 {
        f32::from_bits(TRIGGER_VOLT_BITS.load(Ordering::Acquire))
    }

    pub fn last_capture_triggered() -> bool {
        READY_WAS_TRIGGERED.load(Ordering::Acquire)
    }

    pub fn get_cb() -> Option<CaptureCb> {
        let ptr = CAPTURE_CB.load(Ordering::Acquire);
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { core::mem::transmute::<*mut (), CaptureCb>(ptr) })
        }
    }

    pub fn set_cb(cb: Option<CaptureCb>) {
        let ptr = cb.map_or(core::ptr::null_mut(), |f| f as *mut ());
        CAPTURE_CB.store(ptr, Ordering::Release);
    }

    pub fn state() -> CaptureState {
        match CAPTURE_STATE.load(Ordering::Acquire) {
            1 => CaptureState::Running,
            2 => CaptureState::Done,
            _ => CaptureState::Stopped,
        }
    }

    pub fn set_coupling_mode(is_ac: bool) {
        unsafe {
            DSO_CAPTURE_COUPLING_AC = is_ac;
        }
        refresh_trigger_adc();
    }

    pub fn set_vref_adc_mul(mul: f32) {
        VREF_ADC_MUL_BITS.store(mul.to_bits(), Ordering::Release);
        refresh_trigger_adc();
    }

    pub fn get_vref_adc_mul() -> f32 {
        f32::from_bits(VREF_ADC_MUL_BITS.load(Ordering::Acquire))
    }

    pub fn get_vcc_mv() -> f32 {
        f32::from_bits(VCC_MV_BITS.load(Ordering::Acquire))
    }

    pub fn set_gain_range(range: i32) -> bool {
        unsafe { cpp_set_gain_range(range) }
    }

    pub fn get_gain_offset(dc0_ac1: i32) -> i32 {
        unsafe { cpp_get_offset(dc0_ac1) }
    }

    pub fn get_raw_multiplier(range: usize) -> f32 {
        if range <= NB_GAIN_RANGES {
            unsafe { raw_multipliers[range] }
        } else {
            0.0
        }
    }

    /// Returns a mutable reference to the C++ `DSOInputGain` calibration table (`0` = DC, `1` = AC).
    pub fn calibration_table_mut(dc0_ac1: i32) -> &'static mut [u16; NB_GAIN_RANGES] {
        let ptr = unsafe { cpp_get_calibration_table(dc0_ac1) };
        unsafe { &mut *ptr.cast::<[u16; NB_GAIN_RANGES]>() }
    }

    /// Reads `out.len()` polling ADC samples from the configured capture pin.
    pub fn read_adc_samples(out: &mut [u16]) -> bool {
        let pin = CAPTURE_PIN.load(Ordering::Acquire);
        let mut ok = false;
        RUST_ADC.try_with(|adc| {
            ok = adc.read_pin_samples(pin, out);
        });
        ok
    }

    /// Measures internal Vref and updates cached `VCC_MV_BITS`.
    pub fn read_vref_and_vcc_mv() -> (u32, f32) {
        let mut res = (0, NOMINAL_VCC_MV);
        RUST_ADC.try_with(|adc| {
            res = adc.read_vref_and_vcc_mv();
            VCC_MV_BITS.store(res.1.to_bits(), Ordering::Release);
        });
        res
    }

    /// Restores ADC timer/channel configuration after polling calibration reads.
    pub fn restore_after_calibration() {
        Self::set_time_base(Self::get_time_base());
        Self::set_voltage_range(Self::get_voltage_range());
        refresh_trigger_adc();
    }
}

pub fn set_voltage_offset(v: f32) {
    crate::show_capture::ShowCapture::set_voltage_offset(v);
}
