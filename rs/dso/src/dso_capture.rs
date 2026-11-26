//! Direct FFI bindings to C++ `DSOCapture` static methods via Itanium mangled symbols.

pub type CaptureCb = unsafe extern "C" fn();

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerMode {
    Rising = 0,
    Falling = 1,
    Both = 2,
    Run = 3,
}

impl TriggerMode {
    pub fn step(self, inc: i32) -> Self {
        let count = 4;
        match (self as i32 + inc).rem_euclid(count) {
            0 => Self::Rising,
            1 => Self::Falling,
            2 => Self::Both,
            _ => Self::Run,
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
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureState {
    Stopped = 0,
    Running = 1,
    Done = 2,
}

pub const NB_CAPTURE_VOLTAGE: i32 = 10;

unsafe extern "C" {
    #[link_name = "_ZN10DSOCapture11setTimeBaseENS_13DSO_TIME_BASEE"]
    fn cpp_set_time_base(tb: TimeBase);

    #[link_name = "_ZN10DSOCapture14setTriggerModeENS_11TriggerModeE"]
    fn cpp_set_trigger_mode(mode: TriggerMode);

    #[link_name = "_ZN10DSOCapture15setVoltageRangeENS_17DSO_VOLTAGE_RANGEE"]
    fn cpp_set_voltage_range(range: VoltageRange) -> bool;

    #[link_name = "_ZN10DSOCapture18getMaxVoltageValueEv"]
    fn cpp_get_max_voltage_value() -> f32;

    #[link_name = "_ZN10DSOCapture18getMinVoltageValueEv"]
    fn cpp_get_min_voltage_value() -> f32;

    #[link_name = "_ZN10DSOCapture16computeFrequencyEv"]
    fn cpp_compute_frequency() -> i32;

    #[link_name = "_ZN10DSOCapture19timeBaseToFrequencyENS_13DSO_TIME_BASEE"]
    fn cpp_time_base_to_frequency(tb: TimeBase) -> i32;

    #[link_name = "_ZN10DSOCapture17setTriggerVoltageERKf"]
    fn cpp_set_trigger_voltage(v: &f32);

    #[link_name = "_ZN10DSOCapture5setCbEPFvvE"]
    fn cpp_set_cb(cb: Option<CaptureCb>);

    #[link_name = "_ZN10DSOCapture3_cbE"]
    static mut cpp_cb: Option<CaptureCb>;

    #[link_name = "_ZN10DSOCapture6_stateE"]
    static cpp_state: i32;

    #[link_name = "_ZN10DSOCapture17_couplingModeIsACE"]
    static mut cpp_coupling_mode_is_ac: i32;

    #[link_name = "_ZN10DSOCapture20getTriggerModeAsTextEv"]
    fn cpp_get_trigger_mode_as_text() -> *const u8;

    #[link_name = "_ZN10DSOCapture15getVoltageRangeEv"]
    fn cpp_get_voltage_range() -> VoltageRange;

    #[link_name = "_ZN10DSOCapture21getVoltageRangeAsTextEv"]
    fn cpp_get_voltage_range_as_text() -> *const u8;

    #[link_name = "_ZN10DSOCapture14getTriggerModeEv"]
    fn cpp_get_trigger_mode() -> TriggerMode;

    #[link_name = "_ZN10DSOCapture17getTriggerVoltageEv"]
    fn cpp_get_trigger_voltage() -> f32;

    #[link_name = "_ZN10DSOCapture11getTimeBaseEv"]
    fn cpp_get_time_base() -> TimeBase;

    #[link_name = "_ZN10DSOCapture17getTimeBaseAsTextEv"]
    fn cpp_get_time_base_as_text() -> *const u8;

    static mut captureBuffer: *mut f32;

    #[link_name = "_Z16setVoltageOffsetf"]
    fn cpp_set_voltage_offset(v: f32);
}

#[unsafe(no_mangle)]
pub static mut internalAdcBuffer: [u16; 1024] = [0; 1024];

#[unsafe(export_name = "_ZN10DSOCapture3_nbE")]
pub static mut DSO_CAPTURE_NB: i32 = 240;

#[unsafe(export_name = "_ZN10DSOCapture15currentTimeBaseE")]
pub static mut DSO_CAPTURE_TIME_BASE: i32 = 0;

#[unsafe(export_name = "_ZN10DSOCapture17_couplingModeIsACE")]
pub static mut DSO_CAPTURE_COUPLING_AC: bool = true;

static mut RUST_ADC: Option<crate::dso_adc::RsDsoAdc> = None;

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_capture_init(pin: u32) {
    rs_dso_capture_initialize(pin);
}

#[unsafe(export_name = "_ZN10DSOCapture10initializeE5lnPin")]
pub extern "C" fn rs_dso_capture_initialize(pin: u32) {
    let mut adc = crate::dso_adc::RsDsoAdc::new(0, 3, 3);
    adc.set_source(100_000, pin, 0, 0, 0);
    unsafe {
        *(&raw mut RUST_ADC) = Some(adc);
    }
}

pub struct DSOCapture;

impl DSOCapture {
    pub fn start_capture(samples: i32) {
        unsafe {
            DSO_CAPTURE_NB = samples;
            if let Some(adc) = (*(&raw mut RUST_ADC)).as_mut() {
                let buf = (&raw mut internalAdcBuffer).cast::<u16>();
                adc.start_dma_transfer(samples, buf);
            }
        }
    }

    pub fn stop_capture() {
        unsafe {
            if let Some(adc) = (*(&raw mut RUST_ADC)).as_mut() {
                adc.stop_capture();
            }
        }
    }

    pub fn set_time_base(tb: TimeBase) {
        unsafe { cpp_set_time_base(tb) };
    }

    pub fn set_trigger_mode(mode: TriggerMode) {
        unsafe { cpp_set_trigger_mode(mode) };
    }

    pub fn set_voltage_range(range: VoltageRange) -> bool {
        unsafe { cpp_set_voltage_range(range) }
    }

    pub fn get_data_minmax() -> (f32, f32) {
        let mut mn: f32 = 0.0;
        let mut mx: f32 = 0.0;
        let _ = Self::get_data(&mut mn, &mut mx);
        (mn, mx)
    }

    pub fn get_data(out_min: &mut f32, out_max: &mut f32) -> i32 {
        unsafe {
            let nb = DSO_CAPTURE_NB.min(240).max(0);
            let mut mn = f32::MAX;
            let mut mx = f32::MIN;
            for i in 0..(nb as usize) {
                let v = (internalAdcBuffer[i] as f32) * (3.3 / 4096.0);
                if !captureBuffer.is_null() {
                    *captureBuffer.add(i) = v;
                }
                if v < mn { mn = v; }
                if v > mx { mx = v; }
            }
            if nb > 0 {
                *out_min = mn;
                *out_max = mx;
            } else {
                *out_min = 0.0;
                *out_max = 0.0;
            }
            nb
        }
    }

    pub fn capture_buffer_ptr() -> *const f32 {
        unsafe { captureBuffer }
    }

    pub fn get_volt_to_pix() -> f32 {
        1.0
    }

    pub fn get_max_voltage_value() -> f32 {
        unsafe { cpp_get_max_voltage_value() }
    }

    pub fn get_min_voltage_value() -> f32 {
        unsafe { cpp_get_min_voltage_value() }
    }

    pub fn compute_frequency() -> i32 {
        unsafe { cpp_compute_frequency() }
    }

    pub fn time_base_to_frequency(tb: TimeBase) -> i32 {
        unsafe { cpp_time_base_to_frequency(tb) }
    }

    pub fn set_trigger_voltage(v: f32) {
        unsafe { cpp_set_trigger_voltage(&v) };
    }

    pub fn get_cb() -> Option<CaptureCb> {
        unsafe { cpp_cb }
    }

    pub fn set_cb(cb: Option<CaptureCb>) {
        unsafe { cpp_set_cb(cb) };
    }

    pub fn state() -> CaptureState {
        match unsafe { cpp_state } {
            1 => CaptureState::Running,
            2 => CaptureState::Done,
            _ => CaptureState::Stopped,
        }
    }

    pub fn set_coupling_mode(is_ac: bool) {
        unsafe { cpp_coupling_mode_is_ac = if is_ac { 1 } else { 0 } };
    }

    fn cstr_static(p: *const u8) -> &'static str {
        if p.is_null() {
            return "";
        }
        unsafe { core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("") }
    }

    pub fn get_trigger_mode_as_text() -> &'static str {
        Self::cstr_static(unsafe { cpp_get_trigger_mode_as_text() })
    }

    pub fn get_voltage_range() -> VoltageRange {
        unsafe { cpp_get_voltage_range() }
    }

    pub fn get_voltage_range_as_text() -> &'static str {
        Self::cstr_static(unsafe { cpp_get_voltage_range_as_text() })
    }

    pub fn get_trigger_mode() -> TriggerMode {
        unsafe { cpp_get_trigger_mode() }
    }

    pub fn get_trigger_voltage() -> f32 {
        unsafe { cpp_get_trigger_voltage() }
    }

    pub fn get_time_base() -> TimeBase {
        unsafe { cpp_get_time_base() }
    }

    pub fn get_time_base_as_text() -> &'static str {
        Self::cstr_static(unsafe { cpp_get_time_base_as_text() })
    }
}

pub fn set_voltage_offset(v: f32) {
    unsafe { cpp_set_voltage_offset(v) };
}
