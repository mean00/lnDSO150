//! Rust implementation of `capture/dso_adc.cpp` (`lnDSOAdc`).
//!
//! Uses `rs_dma_bluepill`, `rs_adc_bluepill`, and `rs_timer_bluepill` to drive
//! ADC0 + DMA0 Channel 0 + timer-paced sampling.

use alloc::boxed::Box;
use core::ffi::c_void;
use core::ptr::{read_volatile, write_volatile};
use rs_adc_bluepill::pin_to_adc_channel;
use rs_dma_bluepill::{DmaChannel, DmaEngine};
use rs_timer_bluepill::Timer;

pub type AdcCb = unsafe extern "C" fn(nb: i32, mid: bool, segment: i32);

const ADC0_BASE: u32 = 0x4001_2400;
const ADC_CTL1_OFFSET: u32 = 0x08;
const ADC_RSQ2_OFFSET: u32 = 0x34;
const ADC_RDATA_OFFSET: u32 = 0x4C;
const ADC_OVRS_OFFSET: u32 = 0x80;

const ADC_CTL1_ADCON: u32 = 1 << 0;
const ADC_CTL1_CTN: u32 = 1 << 1;
const ADC_CTL1_DMA: u32 = 1 << 8;
const ADC_CTL1_ETSRC_MASK: u32 = !(0x7 << 17);
const ADC_CTL1_ETERC: u32 = 1 << 20;

fn etsrc_for(timer: i32, channel: i32) -> u32 {
    match timer * 10 + channel {
        0 => 0,  // T0CH0
        1 => 1,  // T0CH1
        2 => 2,  // T0CH2
        11 => 3, // T1CH1
        20 => 4, // T2TRGO
        33 => 5, // T3CH3
        _ => 5,
    }
}

#[repr(C)]
pub struct DsoAdcCallbacks {
    pub get_watchdog: Option<unsafe extern "C" fn(DsoAdcState, &mut i32, &mut i32) -> DsoAdcState>,
    pub lookup: Option<unsafe extern "C" fn(DsoAdcState, *mut u16, i32, &mut i32) -> bool>,
    pub get_delay_us: Option<unsafe extern "C" fn(i32, i32, i32) -> i32>,
}

#[repr(C)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum DsoAdcState {
    Idle = 0,
    Arming = 1,
    Arming2 = 2,
    Armed = 3,
    Triggered = 4,
    Warmup = 8,
}

pub struct RsDsoAdc {
    _instance: i32,
    _timer: i32,
    _channel: i32,
    _fq: i32,
    _pin: u32,
    _state: DsoAdcState,
    _nb_samples: i32,
    _output: *mut u16,
    dma: DmaChannel,
    adc_timer: Option<Timer>,
    callbacks: *const c_void,
    capture_cb: Option<AdcCb>,
}

impl RsDsoAdc {
    pub fn new(instance: i32, timer: i32, channel: i32) -> Self {
        Self {
            _instance: instance,
            _timer: timer,
            _channel: channel,
            _fq: 0,
            _pin: 0,
            _state: DsoAdcState::Idle,
            _nb_samples: 0,
            _output: core::ptr::null_mut(),
            dma: DmaChannel::new(DmaEngine::Dma0, 0),
            adc_timer: None,
            callbacks: core::ptr::null(),
            capture_cb: None,
        }
    }

    pub fn set_callbacks(&mut self, cb: *const c_void) -> bool {
        self.callbacks = cb;
        true
    }

    pub fn set_cb(&mut self, cb: Option<AdcCb>) {
        self.capture_cb = cb;
    }

    pub fn set_source(
        &mut self,
        fq: i32,
        pin: u32,
        _divider: i32,
        _cycles: i32,
        oversampling_log2: i32,
    ) -> bool {
        self._fq = fq;
        self._pin = pin;

        unsafe {
            let ctl1_ptr = (ADC0_BASE + ADC_CTL1_OFFSET) as *mut u32;
            let mut ctl1 = read_volatile(ctl1_ptr);
            ctl1 &= !ADC_CTL1_ADCON;
            ctl1 = (ctl1 & ADC_CTL1_ETSRC_MASK) | (etsrc_for(self._timer, self._channel) << 17) | ADC_CTL1_ETERC;
            write_volatile(ctl1_ptr, ctl1);

            let ovrs_ptr = (ADC0_BASE + ADC_OVRS_OFFSET) as *mut u32;
            if oversampling_log2 > 0 {
                let ovs = ((oversampling_log2 as u32) & 0x7) << 5
                    | (((oversampling_log2 as u32 - 1) & 0x7) << 2)
                    | (1 << 0);
                write_volatile(ovrs_ptr, ovs);
            } else {
                write_volatile(ovrs_ptr, 0);
            }
        }
        if let Ok(mut t) = Timer::new(self._timer as u32) {
            let _ = t.set_frequency(fq as u32);
            self.adc_timer = Some(t);
        }
        true
    }

    pub fn start_dma_transfer(&mut self, n: i32, output: *mut u16) -> bool {
        self._nb_samples = n;
        self._output = output;
        self._state = DsoAdcState::Idle;

        let ch = pin_to_adc_channel(self._pin);
        unsafe {
            let rsq2_ptr = (ADC0_BASE + ADC_RSQ2_OFFSET) as *mut u32;
            write_volatile(rsq2_ptr, ch & 0x1f);

            let ctl1_ptr = (ADC0_BASE + ADC_CTL1_OFFSET) as *mut u32;
            let mut ctl1 = read_volatile(ctl1_ptr);
            ctl1 |= ADC_CTL1_ADCON | ADC_CTL1_DMA | ADC_CTL1_ETERC;
            write_volatile(ctl1_ptr, ctl1);
        }

        let self_ptr = (self as *mut Self).cast::<c_void>();
        self.dma.attach_callback(dma_trigger_done_cb, self_ptr);
        self.dma.begin_rx_transfer(
            ADC0_BASE + ADC_RDATA_OFFSET,
            output as u32,
            n as u32,
            true,
            true,
        );
        if let Some(t) = self.adc_timer.as_mut() {
            t.enable();
        }
        true
    }

    pub fn start_triggered_dma(&mut self, n: i32, output: *mut u16) -> bool {
        self._nb_samples = n;
        self._output = output;
        self._state = DsoAdcState::Warmup;

        let ch = pin_to_adc_channel(self._pin);
        unsafe {
            let rsq2_ptr = (ADC0_BASE + ADC_RSQ2_OFFSET) as *mut u32;
            write_volatile(rsq2_ptr, ch & 0x1f);

            let ctl1_ptr = (ADC0_BASE + ADC_CTL1_OFFSET) as *mut u32;
            let mut ctl1 = read_volatile(ctl1_ptr);
            ctl1 |= ADC_CTL1_ADCON | ADC_CTL1_DMA | ADC_CTL1_ETERC | ADC_CTL1_CTN;
            write_volatile(ctl1_ptr, ctl1);
        }

        let self_ptr = (self as *mut Self).cast::<c_void>();
        self.dma.attach_callback(dma_trigger_done_cb, self_ptr);
        self.dma.begin_circular_rx_transfer(
            ADC0_BASE + ADC_RDATA_OFFSET,
            output as u32,
            n as u32,
            true,
            true,
        );
        if let Some(t) = self.adc_timer.as_mut() {
            t.enable();
        }
        true
    }

    pub fn stop_capture(&mut self) {
        if let Some(t) = self.adc_timer.as_mut() {
            t.disable();
        }
        unsafe {
            let ctl1_ptr = (ADC0_BASE + ADC_CTL1_OFFSET) as *mut u32;
            let mut ctl1 = read_volatile(ctl1_ptr);
            ctl1 &= !(ADC_CTL1_ADCON | ADC_CTL1_DMA | ADC_CTL1_CTN);
            write_volatile(ctl1_ptr, ctl1);
        }
        self.dma.end_transfer();
        self._state = DsoAdcState::Idle;
    }
}

#[allow(dead_code)]
unsafe extern "C" fn dma_done_cb(half: bool, cookie: *mut c_void) {
    if cookie.is_null() {
        return;
    }
    let adc = unsafe { &mut *cookie.cast::<RsDsoAdc>() };
    if let Some(t) = adc.adc_timer.as_mut() {
        t.disable();
    }
    if let Some(cb) = adc.capture_cb {
        unsafe { cb(adc._nb_samples, half, 0) };
    }
}

unsafe extern "C" fn dma_trigger_done_cb(half: bool, cookie: *mut c_void) {
    if cookie.is_null() {
        return;
    }
    let adc = unsafe { &mut *cookie.cast::<RsDsoAdc>() };
    if adc.callbacks.is_null() {
        return;
    }
    let cbs = unsafe { &*adc.callbacks.cast::<DsoAdcCallbacks>() };
    let half_nb = adc._nb_samples / 2;
    let offset = if half { 0 } else { half_nb as usize };
    let buf_ptr = unsafe { adc._output.add(offset) };

    let mut trigger_loc: i32 = 0;
    if let Some(lookup) = cbs.lookup {
        if unsafe { lookup(adc._state, buf_ptr, half_nb, &mut trigger_loc) } {
            adc._state = DsoAdcState::Triggered;
            let cur = adc.dma.remaining_transfers() as i32;
            let _delay_us = cbs
                .get_delay_us
                .map(|f| unsafe { f(cur, trigger_loc, adc._nb_samples) })
                .unwrap_or(0);
            adc.stop_capture();
            if let Some(cb) = adc.capture_cb {
                unsafe { cb(adc._nb_samples, half, trigger_loc) };
            }
            return;
        }
    }

    if let Some(get_wd) = cbs.get_watchdog {
        let mut mn: i32 = 0;
        let mut mx: i32 = 0;
        adc._state = unsafe { get_wd(adc._state, &mut mn, &mut mx) };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_adc_create(instance: i32, timer: i32, channel: i32) -> *mut c_void {
    Box::into_raw(Box::new(RsDsoAdc::new(instance, timer, channel))).cast::<c_void>()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_destroy(ptr: *mut c_void) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr.cast::<RsDsoAdc>())) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_set_callbacks(ptr: *mut c_void, cb: *const c_void) -> bool {
    if ptr.is_null() {
        return false;
    }
    unsafe { (*ptr.cast::<RsDsoAdc>()).set_callbacks(cb) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_set_cb(ptr: *mut c_void, cb: Option<AdcCb>) {
    if !ptr.is_null() {
        unsafe { (*ptr.cast::<RsDsoAdc>()).set_cb(cb) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_set_source(
    ptr: *mut c_void,
    fq: i32,
    pin: u32,
    divider: i32,
    cycles: i32,
    oversampling_log2: i32,
) -> bool {
    if ptr.is_null() {
        return false;
    }
    unsafe { (*ptr.cast::<RsDsoAdc>()).set_source(fq, pin, divider, cycles, oversampling_log2) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_start_dma_transfer(
    ptr: *mut c_void,
    n: i32,
    output: *mut u16,
) -> bool {
    if ptr.is_null() {
        return false;
    }
    unsafe { (*ptr.cast::<RsDsoAdc>()).start_dma_transfer(n, output) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_start_triggered_dma(
    ptr: *mut c_void,
    n: i32,
    output: *mut u16,
) -> bool {
    if ptr.is_null() {
        return false;
    }
    unsafe { (*ptr.cast::<RsDsoAdc>()).start_triggered_dma(n, output) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_stop_capture(ptr: *mut c_void) {
    if !ptr.is_null() {
        unsafe { (*ptr.cast::<RsDsoAdc>()).stop_capture() };
    }
}
