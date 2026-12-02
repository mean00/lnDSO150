//! Full Rust implementation of `dso_control.cpp`, `dso_singleButton.h`, and `dso_control_internal.h`.
//!
//! Architecture (matching C++ `DSOControl`):
//! - Buttons (`Rotary` = PB3, `Voltage` = PB4, `Time` = PB5, `Trigger` = PB6, `Ok` = PB7)
//!   share Port B with the 8-bit LCD data bus.
//! - During `DsoControl::init()` (called after LCD and TestSignal init), Port B's LCD
//!   direction/value registers are saved, `PB3..PB7` are configured as `InputPullup`,
//!   those registers are memorized in `PortArbiter`, and the LCD registers are restored.
//! - A dedicated 10 ms FreeRTOS `"Control"` task (`DSO_CONTROL_TASK_PRIORITY = 15`)
//!   acquires Port B via `PortArbiter::begin_input()` / `end_input()` inside `snapshot()`,
//!   runs the Kuhn integrator + `SingleButton` state machine on each button, polls the
//!   coupling switch (`PA5` on `ADC1`), and notifies the active callback (`MainLoop` or
//!   `SettingMenu`).
//! - The rotary encoder (`PB14` / `PB15`) is interrupt-driven via `EXTI10_15` (`Edge::Both`)
//!   using Ben Buxton's half-step `TTABLE`.

use core::ffi::c_void;
use core::ptr::write_volatile;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU8, Ordering};
#[cfg(not(feature = "fnirsi_button"))]
use rs_adc_bluepill::SimpleAdc;
use rs_gpio_bluepill::{Mode, Pin};
use rs_rtos::TaskStorage;
use rust_esprit::{delay_ms, rs_exti_bluepill};

use crate::port_arbiter::PortArbiter;

pub const EVENT_LONG_PRESS: i32 = 1;
pub const EVENT_SHORT_PRESS: i32 = 2;

const TICK_MS: u32 = 10;
const LONG_PRESS_THRESHOLD: i32 = (1000 / TICK_MS) as i32; // 100 ticks = 1 s
const SHORT_PRESS_THRESHOLD: i32 = 3; // > 3 ticks = 40 ms
const HOLDOFF_THRESHOLD: i32 = (100 / TICK_MS) as i32; // 10 ticks = 100 ms
const COUNT_MAX: i32 = 4;

const DSO_CONTROL_TASK_PRIORITY: u32 = 15;
const NB_BUTTONS: usize = 8;

const ROTARY_GPIO_PORT: u32 = 1; // Port B
const ROTARY_SHIFT: u32 = 14; // PB14 / PB15

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsoEvent {
    Control = 0,
    Coupling = 1,
}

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

#[inline]
pub const fn dso_event_q(button: DsoButton, event: i32) -> i32 {
    (button as i32) + (event << 16)
}

const DSO_CONTROL_BUTTON_PORT_A: u8 = 32;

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

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsoButtonState {
    Idle = 0,
    Pressed = 1,
    LongPressed = 2,
    HoldOff = 3,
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
}

pub type ControlEventCb = fn(DsoEvent);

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

// --- Ben Buxton rotary state machine (`src/dso_control_internal.h`) ---
const DIR_CW: u8 = 0x10;
const DIR_CCW: u8 = 0x20;
const DIR_MASK: u8 = DIR_CW | DIR_CCW;

#[cfg(feature = "rotary_full_step")]
mod rotary_table {
    use super::{DIR_CCW, DIR_CW};

    pub const R_START: u8 = 0x0;
    const R_CW_FINAL: u8 = 0x1;
    const R_CW_BEGIN: u8 = 0x2;
    const R_CW_NEXT: u8 = 0x3;
    const R_CCW_BEGIN: u8 = 0x4;
    const R_CCW_FINAL: u8 = 0x5;
    const R_CCW_NEXT: u8 = 0x6;

    pub const TTABLE: [[u8; 4]; 7] = [
        // R_START
        [R_START, R_CW_BEGIN, R_CCW_BEGIN, R_START],
        // R_CW_FINAL
        [R_CW_NEXT, R_START, R_CW_FINAL, R_START | DIR_CW],
        // R_CW_BEGIN
        [R_CW_NEXT, R_CW_BEGIN, R_START, R_START],
        // R_CW_NEXT
        [R_CW_NEXT, R_CW_BEGIN, R_CW_FINAL, R_START],
        // R_CCW_BEGIN
        [R_CCW_NEXT, R_START, R_CCW_BEGIN, R_START],
        // R_CCW_FINAL
        [R_CCW_NEXT, R_CCW_FINAL, R_START, R_START | DIR_CCW],
        // R_CCW_NEXT
        [R_CCW_NEXT, R_CCW_FINAL, R_CCW_BEGIN, R_START],
    ];
}

#[cfg(not(feature = "rotary_full_step"))]
mod rotary_table {
    use super::{DIR_CCW, DIR_CW};

    pub const R_START: u8 = 0x0;
    const R_CCW_BEGIN: u8 = 0x1;
    const R_CW_BEGIN: u8 = 0x2;
    const R_START_M: u8 = 0x3;
    const R_CW_BEGIN_M: u8 = 0x4;
    const R_CCW_BEGIN_M: u8 = 0x5;

    pub const TTABLE: [[u8; 4]; 6] = [
        // R_START (00)
        [R_START_M, R_CW_BEGIN, R_CCW_BEGIN, R_START],
        // R_CCW_BEGIN
        [R_START_M | DIR_CCW, R_START, R_CCW_BEGIN, R_START],
        // R_CW_BEGIN
        [R_START_M | DIR_CW, R_CW_BEGIN, R_START, R_START],
        // R_START_M (11)
        [R_START_M, R_CCW_BEGIN_M, R_CW_BEGIN_M, R_START],
        // R_CW_BEGIN_M
        [R_START_M, R_START_M, R_CW_BEGIN_M, R_START | DIR_CW],
        // R_CCW_BEGIN_M
        [R_START_M, R_CCW_BEGIN_M, R_START_M, R_START | DIR_CCW],
    ];
}

use rotary_table::{R_START, TTABLE};

// --- Kuhn integrator + button state machine (`src/dso_singleButton.h`) ---
struct SingleButton {
    state: DsoButtonState,
    events: AtomicI32,
    hold_off_counter: i32,
    pin_state: AtomicU8,
    pin_counter: i32,
}

impl SingleButton {
    const fn new() -> Self {
        Self {
            state: DsoButtonState::Idle,
            events: AtomicI32::new(0),
            hold_off_counter: 0,
            pin_state: AtomicU8::new(0),
            pin_counter: 0,
        }
    }

    fn hold_off(&mut self) -> bool {
        if self.state != DsoButtonState::HoldOff {
            return false;
        }
        self.hold_off_counter += 1;
        if self.hold_off_counter > HOLDOFF_THRESHOLD {
            self.state = DsoButtonState::Idle;
            return false;
        }
        true
    }

    fn go_to_hold_off(&mut self) {
        self.state = DsoButtonState::HoldOff;
        self.hold_off_counter = 0;
    }

    fn reset(&mut self) {
        self.pin_counter = 0;
        self.events.store(0, Ordering::Release);
        self.pin_state.store(0, Ordering::Release);
        self.state = DsoButtonState::Idle;
        self.hold_off_counter = 0;
    }

    fn integrate(&mut self, pressed: bool) {
        if pressed {
            self.pin_counter += 1;
        } else if self.pin_counter > 0 {
            if self.pin_counter > COUNT_MAX {
                self.pin_counter = COUNT_MAX;
            } else {
                self.pin_counter -= 1;
            }
        }
    }

    fn run_machine(&mut self, old_count: i32) -> i32 {
        let old_pin = self.pin_state.load(Ordering::Relaxed) as i32;
        let new_pin = i32::from(self.pin_counter > (COUNT_MAX - 1));
        let mut emitted = 0;
        let s = old_pin * 2 + new_pin;
        match s {
            0 => {} // flat
            1 => {
                // Pressed (0 -> 1)
                self.state = DsoButtonState::Pressed;
            }
            2 => {
                // Released (1 -> 0)
                if self.state == DsoButtonState::Pressed && old_count > SHORT_PRESS_THRESHOLD {
                    self.events.fetch_or(EVENT_SHORT_PRESS, Ordering::AcqRel);
                    emitted += 1;
                }
                self.go_to_hold_off();
            }
            3 => {
                // Still pressed (1 -> 1)
                if self.pin_counter > LONG_PRESS_THRESHOLD && self.state == DsoButtonState::Pressed
                {
                    self.state = DsoButtonState::LongPressed;
                    self.events.fetch_or(EVENT_LONG_PRESS, Ordering::AcqRel);
                    emitted += 1;
                }
            }
            _ => {}
        }
        self.pin_state.store(new_pin as u8, Ordering::Release);
        emitted
    }
}

static BUTTONS: rs_rtos::sync_cell::SyncCell<[SingleButton; NB_BUTTONS]> =
    rs_rtos::sync_cell::SyncCell::new([const { SingleButton::new() }; NB_BUTTONS]);
#[cfg(not(feature = "fnirsi_button"))]
static COUPLING_ADC: rust_esprit::LateSingleton<SimpleAdc> = rust_esprit::LateSingleton::empty();

static ROTARY_STATE: AtomicU8 = AtomicU8::new(R_START);
static ROTARY_COUNTER: AtomicI32 = AtomicI32::new(0);
static INVERTED: AtomicBool = AtomicBool::new(false);
static COUPLING_STATE: AtomicI32 = AtomicI32::new(DsoCoupling::Dc as i32);
static RAW_COUPLING: AtomicI32 = AtomicI32::new(2048);
static CONTROL_CB: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());

static CONTROL_TASK: TaskStorage<512> = TaskStorage::new();

#[inline(always)]
fn button_pin(shift: u8) -> Pin {
    if (shift & DSO_CONTROL_BUTTON_PORT_A) != 0 {
        Pin::from((shift & (DSO_CONTROL_BUTTON_PORT_A - 1)) as u32) // PA0 = 0
    } else {
        Pin::from(16u32 + shift as u32) // PB0 = 16
    }
}

fn prepare_rotary_pin(pin: Pin) {
    rs_gpio_bluepill::set_mode(pin, Mode::Output, 2);
    rs_gpio_bluepill::write(pin, true);
    rs_gpio_bluepill::set_mode(pin, Mode::InputPullup, 0);
}

unsafe extern "C" fn rotary_exti_cb(_pin: Pin, _cookie: *mut c_void) {
    let pinstate = ((rs_gpio_bluepill::read_port(ROTARY_GPIO_PORT) >> ROTARY_SHIFT) & 3) as usize;
    let cur = (ROTARY_STATE.load(Ordering::Relaxed) & 0x0F) as usize;
    let next = if cur < TTABLE.len() {
        TTABLE[cur][pinstate]
    } else {
        R_START
    };
    ROTARY_STATE.store(next, Ordering::Relaxed);

    let inc = if INVERTED.load(Ordering::Relaxed) {
        -1
    } else {
        1
    };
    match next & DIR_MASK {
        DIR_CW => {
            ROTARY_COUNTER.fetch_add(inc, Ordering::Relaxed);
        }
        DIR_CCW => {
            ROTARY_COUNTER.fetch_sub(inc, Ordering::Relaxed);
        }
        _ => {}
    }
}

#[cfg(feature = "fnirsi_button")]
fn read_coupling() -> DsoCoupling {
    let val = i32::from(rs_gpio_bluepill::read(Pin::PA5))
        + i32::from(rs_gpio_bluepill::read(Pin::PB12)) * 2;
    RAW_COUPLING.store(val, Ordering::Relaxed);
    match val {
        2 => DsoCoupling::Dc,
        1 => DsoCoupling::Ac,
        _ => DsoCoupling::Gnd,
    }
}

#[cfg(not(feature = "fnirsi_button"))]
fn read_coupling() -> DsoCoupling {
    let raw = COUPLING_ADC.try_with(|adc| adc.read_raw()).unwrap_or(2048);
    RAW_COUPLING.store(raw, Ordering::Relaxed);
    DsoControl::coupling_from_raw(raw)
}

fn snapshot() -> u32 {
    PortArbiter::begin_input();
    unsafe {
        core::arch::asm!("nop", options(nomem, nostack, preserves_flags));
    }
    let val = 0xFFFF ^ rs_gpio_bluepill::read_port(1);
    PortArbiter::end_input();
    val
}

fn invoke_cb(evt: DsoEvent) {
    let ptr = CONTROL_CB.load(Ordering::Acquire);
    if !ptr.is_null() {
        let cb: ControlEventCb = unsafe { core::mem::transmute(ptr) };
        cb(evt);
    }
}

extern "C" fn control_task_entry(_param: *mut c_void) {
    delay_ms(5);
    rs_exti_bluepill::enable_interrupt(Pin::PB14);
    rs_exti_bluepill::enable_interrupt(Pin::PB15);

    loop {
        delay_ms(TICK_MS);

        // 1. Poll coupling switch
        let new_coupling = read_coupling();
        let prev_coupling = DsoCoupling::from_i32(COUPLING_STATE.load(Ordering::Relaxed));
        if new_coupling != prev_coupling {
            COUPLING_STATE.store(new_coupling as i32, Ordering::Release);
            invoke_cb(DsoEvent::Coupling);
        }

        // 2. Snapshot Port B buttons via PortArbiter without disturbing LCD
        let val = snapshot();

        let mut changed = 0;
        BUTTONS.with(|buttons| {
            for i in (DsoButton::Rotary as usize)..=(DsoButton::Ok as usize) {
                let button = &mut buttons[i];
                if button.hold_off() {
                    continue;
                }
                let shift = BUTTON_MAPPING[i];
                let pressed = if (shift & DSO_CONTROL_BUTTON_PORT_A) != 0 {
                    !rs_gpio_bluepill::read(button_pin(shift))
                } else {
                    (val & (1u32 << shift)) != 0
                };
                let old_count = button.pin_counter;
                button.integrate(pressed);
                changed += button.run_machine(old_count);
            }
        });

        if ROTARY_COUNTER.load(Ordering::Relaxed) != 0 {
            changed += 1;
        }
        if changed != 0 {
            invoke_cb(DsoEvent::Control);
        }
    }
}

pub struct DsoControl;

impl DsoControl {
    /// Initialize rotary pins, SENSEL gain pins, PortArbiter input state, and ADC1 coupling.
    ///
    /// **Must** be called *after* `PortArbiter::init(1)`, `init_rust_tft()`, and
    /// `TestSignal::init()`, matching C++ `DSOControl::DSOControl()`.
    pub fn init(cb: Option<ControlEventCb>) {
        ROTARY_STATE.store(R_START, Ordering::Relaxed);
        ROTARY_COUNTER.store(0, Ordering::Relaxed);
        Self::set_cb_raw(cb);

        // 1. Rotary encoder pins PB14 & PB15
        prepare_rotary_pin(Pin::PB14);
        prepare_rotary_pin(Pin::PB15);

        // 2. SENSEL0..3 gain pins PA1..PA4
        for offset in 0..4u32 {
            rs_gpio_bluepill::set_mode(Pin::from(1 + offset), Mode::Output, 50);
        }

        // 3. Save current Port B LCD GPIO registers, configure button pins as InputPullup,
        //    memorize in PortArbiter, then restore LCD GPIO registers.
        let old_dir0 = PortArbiter::current_direction(0);
        let old_dir1 = PortArbiter::current_direction(1);
        let old_val = PortArbiter::current_value();

        for i in (DsoButton::Rotary as usize)..=(DsoButton::Ok as usize) {
            rs_gpio_bluepill::set_mode(button_pin(BUTTON_MAPPING[i]), Mode::InputPullup, 0);
        }

        PortArbiter::set_input_direction(
            PortArbiter::current_direction(0),
            PortArbiter::current_direction(1),
        );
        PortArbiter::set_input_value(PortArbiter::current_value());

        PortArbiter::set_direction(0, old_dir0);
        PortArbiter::set_direction(1, old_dir1);
        PortArbiter::set_value(old_val);

        // 4. Coupling sense
        #[cfg(feature = "fnirsi_button")]
        {
            rs_gpio_bluepill::set_mode(Pin::PA5, Mode::InputPullup, 0);
            rs_gpio_bluepill::set_mode(Pin::PB12, Mode::InputPullup, 0);
        }
        #[cfg(not(feature = "fnirsi_button"))]
        {
            let adc = SimpleAdc::new(1, Pin::PA5 as u32);
            adc.set_smpt(7);
            COUPLING_ADC.init(adc);
        }
        let initial_coupling = read_coupling();
        COUPLING_STATE.store(initial_coupling as i32, Ordering::Release);
    }

    /// Attach rotary EXTI interrupts (`PB14`, `PB15`) and spawn the 10 ms `"Control"` task.
    pub fn setup() {
        rs_exti_bluepill::attach_interrupt(
            Pin::PB14,
            rs_exti_bluepill::Edge::Both,
            Some(rotary_exti_cb),
            core::ptr::null_mut(),
        );
        rs_exti_bluepill::attach_interrupt(
            Pin::PB15,
            rs_exti_bluepill::Edge::Both,
            Some(rotary_exti_cb),
            core::ptr::null_mut(),
        );
        let _ = CONTROL_TASK.spawn(
            "Control",
            DSO_CONTROL_TASK_PRIORITY,
            control_task_entry,
            core::ptr::null_mut(),
        );
    }

    fn set_cb_raw(cb: Option<ControlEventCb>) {
        let ptr = cb.map_or(core::ptr::null_mut(), |f| f as *mut ());
        CONTROL_CB.store(ptr, Ordering::Release);
    }

    pub fn get_cb() -> Option<ControlEventCb> {
        let ptr = CONTROL_CB.load(Ordering::Acquire);
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { core::mem::transmute::<*mut (), ControlEventCb>(ptr) })
        }
    }

    pub fn change_cb(new_cb: Option<ControlEventCb>) {
        BUTTONS.with(|buttons| {
            Self::set_cb_raw(new_cb);
            for b in buttons.iter_mut() {
                b.reset();
            }
            ROTARY_COUNTER.store(0, Ordering::Release);
        });
    }

    pub fn get_button_state(button: DsoButton) -> bool {
        BUTTONS.with(|buttons| buttons[button as usize].pin_state.load(Ordering::Acquire) != 0)
    }

    pub fn purge_event() {
        BUTTONS.with(|buttons| {
            for b in buttons.iter().take((DsoButton::Ok as usize) + 1) {
                b.events.store(0, Ordering::Release);
            }
        });
    }

    /// Return `0` if no button event is queued, otherwise `(event << 16) + button_idx`.
    pub fn get_q_button_event() -> i32 {
        BUTTONS.with(|buttons| {
            for (i, b) in buttons.iter().enumerate().take((DsoButton::Ok as usize) + 1) {
                let evt = b.events.swap(0, Ordering::AcqRel);
                if evt != 0 {
                    return (evt << 16) + (i as i32);
                }
            }
            0
        })
    }

    pub fn get_rotary_value() -> i32 {
        ROTARY_COUNTER.swap(0, Ordering::AcqRel)
    }

    pub fn inverted() -> bool {
        INVERTED.load(Ordering::Relaxed)
    }

    pub fn set_inverted(inv: bool) {
        INVERTED.store(inv, Ordering::Relaxed);
    }

    /// Drive `SENSEL0..3` (`PA1..PA4`) atomically via `GPIOA_BOP`.
    pub fn set_input_gain(val: i32) {
        let set = (val as u32) & 0x0F;
        let unset = (!set) & 0x0F;
        let bop_port_a = (rs_gpio_bluepill::port_direction_register(0) as usize + 0x10) as *mut u32;
        let v = (set | (unset << 16)) << 1;
        unsafe {
            write_volatile(bop_port_a, v);
        }
    }

    pub fn get_coupling_state() -> DsoCoupling {
        DsoCoupling::from_i32(COUPLING_STATE.load(Ordering::Acquire))
    }

    pub fn get_coupling_state_as_str() -> &'static str {
        Self::get_coupling_state().as_str()
    }

    pub fn get_raw_coupling() -> i32 {
        RAW_COUPLING.load(Ordering::Relaxed)
    }

    pub fn amp_code(val: usize) -> u8 {
        AMP_MAPPING[val.min(15)]
    }

    pub fn coupling_from_raw(raw: i32) -> DsoCoupling {
        if raw > 3200 {
            DsoCoupling::Ac
        } else if raw < 1000 {
            DsoCoupling::Gnd
        } else {
            DsoCoupling::Dc
        }
    }

    pub fn coupling_as_text(c: DsoCoupling) -> &'static str {
        c.as_str()
    }

    pub fn button_name(button: i32) -> &'static str {
        match button {
            0 => "UP",
            1 => "DOWN",
            2 => "ROTARY",
            3 => "VOLTAGE",
            4 => "TIME",
            5 => "TRIGGER",
            6 => "OK",
            _ => "???",
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_control_set_input_gain(val: i32) {
    DsoControl::set_input_gain(val);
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
    match DsoCoupling::from_i32(c) {
        DsoCoupling::Gnd => c"GND".as_ptr().cast::<u8>(),
        DsoCoupling::Dc => c"DC ".as_ptr().cast::<u8>(),
        DsoCoupling::Ac => c"AC ".as_ptr().cast::<u8>(),
    }
}
