//! Full Rust implementation of `DSO_portArbitrer` (Port B: LCD vs key inputs).
//!
//! Port B (`PB0..PB7`) is shared between the 8-bit parallel LCD data bus and
//! the push-button inputs (`PB3..PB7`, active low through series resistors).
//! `PortArbiter` serializes access via a static FreeRTOS `BinarySemaphore` so
//! key polling only reconfigures Port B while LCD `CS` is inactive (high), and
//! restores the exact LCD GPIO configuration before releasing the lock.
//!
//! # Singleton Pattern
//! `ARBITER` uses [`ConstSingleton<PortArbiterState>`] (0 bytes overhead). All
//! cross-task accesses (`begin_input`/`end_input`, `begin_lcd`/`end_lcd`) hold
//! `ARBITER_SEM` outside `ARBITER.with(...)`, guaranteeing mutual exclusion
//! without holding a borrow across a blocking semaphore `take()`.

use core::ptr::{read_volatile, write_volatile};
use rs_rtos::sync::{BinarySemaphore, BinarySemaphoreStorage};
use rust_esprit::{ConstSingleton, time_us};

unsafe extern "C" {
    static mut lcdHasArbiter: bool;
}

static ARBITER_SEM_STORAGE: BinarySemaphoreStorage = BinarySemaphoreStorage::new();
static ARBITER_SEM: BinarySemaphore = BinarySemaphore::new_static(&ARBITER_SEM_STORAGE, true);

#[inline(always)]
fn lock() {
    ARBITER_SEM.take();
}

#[inline(always)]
fn unlock() {
    ARBITER_SEM.give();
}

#[inline(always)]
fn wait_a_bit() {
    unsafe {
        core::arch::asm!(
            "nop",
            "nop",
            "nop",
            options(nomem, nostack, preserves_flags)
        );
    }
}

/// Let the ~40 kOhm internal pull-ups charge the multiplexed LCD data lines
/// (`PB3..PB7`) cleanly past V_IH when switching from driven-low LCD output to
/// `InputPullup` (~1.3 us at 96 MHz, called once per 10 ms button scan).
#[inline(never)]
fn wait_input_settle() {
    for _ in 0..128 {
        unsafe {
            core::arch::asm!("nop", options(nomem, nostack, preserves_flags));
        }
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

    fn init(&mut self, port: i32) {
        self.direction_port = rs_gpio_bluepill::port_direction_register(port as u32);
        self.value_port = rs_gpio_bluepill::port_out_register(port as u32);
        self.max_lockout = 0;
        // Configure PB0..PB7 (CTL0) as 50 MHz push-pull outputs for the LCD 8-bit data bus.
        unsafe {
            write_volatile(self.direction_port, 0x3333_3333);
        }
    }

    fn set_input_direction(&mut self, v: u32, v2: u32) {
        self.input_direction = v;
        self.input_direction2 = v2;
    }

    fn set_input_value(&mut self, v: u32) {
        self.input_value = v;
    }

    fn current_direction(&self, offset: usize) -> u32 {
        unsafe { read_volatile(self.direction_port.add(offset)) }
    }

    fn current_value(&self) -> u32 {
        unsafe { read_volatile(self.value_port) }
    }

    fn set_direction(&self, offset: usize, val: u32) {
        unsafe { write_volatile(self.direction_port.add(offset), val) }
    }

    fn set_value(&self, val: u32) {
        unsafe { write_volatile(self.value_port, val) }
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
        wait_a_bit();
        (self.old_direction, self.old_direction2, self.old_input) = self.read_gpio();
        // Keep current upper Port B configuration/output bits (PB9 LCD reset,
        // PB12 test-signal amplitude, PB14/PB15 rotary pull-ups) untouched while
        // applying the memorized input pull-ups on PB0..PB8.
        let in_dir1 = (self.old_direction2 & 0xFFFF_FFF0) | (self.input_direction2 & 0x0000_000F);
        let in_val = (self.old_input & 0xFE00) | (self.input_value & 0x01FF);
        self.write_gpio(self.input_direction, in_dir1, in_val);
        wait_input_settle();
    }

    fn end_input(&mut self) {
        // Restore PB0..PB8 LCD state while leaving PB9..PB15 untouched.
        let cur_dir1_upper = self.current_direction(1) & 0xFFFF_FFF0;
        let out_dir1 = cur_dir1_upper | (self.old_direction2 & 0x0000_000F);
        let cur_val_upper = self.current_value() & 0xFE00;
        let out_val = cur_val_upper | (self.old_input & 0x01FF);
        self.write_gpio(self.old_direction, out_dir1, out_val);
        wait_a_bit();
    }

    fn begin_lcd(&mut self) {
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
        let elapsed = nw.wrapping_sub(self.old_time);
        if elapsed < 50_000 && elapsed > self.max_lockout {
            self.max_lockout = elapsed;
        }
    }
}

static ARBITER: ConstSingleton<PortArbiterState> = ConstSingleton::new(PortArbiterState::new());

pub struct PortArbiter;

impl PortArbiter {
    pub fn init(port: i32) {
        ARBITER.with(|a| a.init(port));
    }

    pub fn set_input_direction(v: u32, v2: u32) {
        ARBITER.with(|a| a.set_input_direction(v, v2));
    }

    pub fn set_input_value(v: u32) {
        ARBITER.with(|a| a.set_input_value(v));
    }

    pub fn current_direction(offset: usize) -> u32 {
        ARBITER.with(|a| a.current_direction(offset))
    }

    pub fn current_value() -> u32 {
        ARBITER.with(|a| a.current_value())
    }

    pub fn set_direction(offset: usize, val: u32) {
        ARBITER.with(|a| a.set_direction(offset, val));
    }

    pub fn set_value(val: u32) {
        ARBITER.with(|a| a.set_value(val));
    }

    pub fn begin_input() {
        lock();
        ARBITER.with(|a| a.begin_input());
    }

    pub fn end_input() {
        ARBITER.with(|a| a.end_input());
        unlock();
    }

    pub fn begin_lcd() {
        lock();
        ARBITER.with(|a| a.begin_lcd());
    }

    pub fn end_lcd() {
        ARBITER.with(|a| a.end_lcd());
        unlock();
    }
}
