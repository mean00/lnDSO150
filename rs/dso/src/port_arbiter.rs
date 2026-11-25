//! Full Rust implementation of `DSO_portArbitrer` (Port B: LCD vs key inputs).

use core::ffi::c_void;
use core::ptr::{read_volatile, write_volatile};
use rust_esprit::{BinarySemaphore, OnceLock, time_us};

unsafe extern "C" {
    #[link_name = "_Z26lnGetGpioDirectionRegisteri"]
    fn ln_get_gpio_direction_register(port: i32) -> *mut u32;

    #[link_name = "_Z22lnGetGpioValueRegisteri"]
    fn ln_get_gpio_value_register(port: i32) -> *mut u32;

    static mut lcdHasArbiter: bool;
}

static ARBITER_SEM: OnceLock<BinarySemaphore> = OnceLock::new();

fn lock() {
    ARBITER_SEM
        .get_or_init(|| {
            let sem = BinarySemaphore::new();
            sem.give();
            sem
        })
        .take();
}

fn unlock() {
    if let Some(sem) = ARBITER_SEM.get() {
        sem.give();
    }
}

#[inline(always)]
fn wait_a_bit() {
    unsafe {
        core::arch::asm!("nop", "nop", "nop", options(nomem, nostack));
    }
}

struct PortArbiterState {
    direction_port: *mut u32,
    value_port: *mut u32,
    input_direction: u32,
    input_direction2: u32,
    input_value: u32,
    old_direction: u32,
    old_direction2: u32,
    old_input: u32,
    old_time: u32,
    max_lockout: u32,
}

impl PortArbiterState {
    const fn new() -> Self {
        Self {
            direction_port: core::ptr::null_mut(),
            value_port: core::ptr::null_mut(),
            input_direction: 0,
            input_direction2: 0,
            input_value: 0,
            old_direction: 0,
            old_direction2: 0,
            old_input: 0,
            old_time: 0,
            max_lockout: 0,
        }
    }

    fn init(&mut self, port: i32, _tex: *mut c_void) {
        unsafe {
            self.direction_port = ln_get_gpio_direction_register(port);
            self.value_port = ln_get_gpio_value_register(port);
        }
        self.max_lockout = 0;
    }

    fn set_input_direction(&mut self, v: u32, v2: u32) {
        self.input_direction = v;
        self.input_direction2 = v2;
    }

    fn set_input_value(&mut self, v: u32) {
        self.input_value = v;
    }

    fn read_gpio(&self) -> (u32, u32, u32) {
        unsafe {
            (
                read_volatile(self.direction_port),
                read_volatile(self.direction_port.add(1)),
                read_volatile(self.value_port),
            )
        }
    }

    fn write_gpio(&self, dir0: u32, dir1: u32, val: u32) {
        unsafe {
            write_volatile(self.direction_port, dir0);
            write_volatile(self.direction_port.add(1), dir1);
            write_volatile(self.value_port, val);
        }
    }

    fn begin_input(&mut self) {
        lock();
        wait_a_bit();
        (self.old_direction, self.old_direction2, self.old_input) = self.read_gpio();
        self.write_gpio(self.input_direction, self.input_direction2, self.input_value);
        wait_a_bit();
    }

    fn end_input(&mut self) {
        self.write_gpio(self.old_direction, self.old_direction2, self.old_input);
        wait_a_bit();
        unlock();
    }

    fn begin_lcd(&mut self) {
        lock();
        unsafe {
            lcdHasArbiter = true;
        }
        self.old_time = time_us();
    }

    fn end_lcd(&mut self) {
        let nw = time_us();
        unsafe {
            lcdHasArbiter = false;
        }
        unlock();
        let elapsed = nw.wrapping_sub(self.old_time);
        if elapsed < 50_000 && elapsed > self.max_lockout {
            self.max_lockout = elapsed;
        }
    }
}

static mut ARBITER: PortArbiterState = PortArbiterState::new();

pub struct PortArbiter;

impl PortArbiter {
    pub fn init(port: i32, tex: *mut c_void) {
        unsafe { (*(&raw mut ARBITER)).init(port, tex) };
    }

    pub fn set_input_direction(v: u32, v2: u32) {
        unsafe { (*(&raw mut ARBITER)).set_input_direction(v, v2) };
    }

    pub fn set_input_value(v: u32) {
        unsafe { (*(&raw mut ARBITER)).set_input_value(v) };
    }

    pub fn begin_input() {
        unsafe { (*(&raw mut ARBITER)).begin_input() };
    }

    pub fn end_input() {
        unsafe { (*(&raw mut ARBITER)).end_input() };
    }

    pub fn begin_lcd() {
        unsafe { (*(&raw mut ARBITER)).begin_lcd() };
    }

    pub fn end_lcd() {
        unsafe { (*(&raw mut ARBITER)).end_lcd() };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_port_arbiter_init(port: i32, tex: *mut c_void) {
    PortArbiter::init(port, tex);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_port_arbiter_set_input_direction(v: u32, v2: u32) {
    PortArbiter::set_input_direction(v, v2);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_port_arbiter_set_input_value(v: u32) {
    PortArbiter::set_input_value(v);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_port_arbiter_begin_input() {
    PortArbiter::begin_input();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_port_arbiter_end_input() {
    PortArbiter::end_input();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_port_arbiter_begin_lcd() {
    PortArbiter::begin_lcd();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_port_arbiter_end_lcd() {
    PortArbiter::end_lcd();
}
