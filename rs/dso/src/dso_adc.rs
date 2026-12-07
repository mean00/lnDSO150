//! Rust implementation of `capture/dso_adc.cpp` (`lnDSOAdc`).
//!
//! Drives `ADC0` + `DMA0` Channel 0 + `TIMER3` Channel 3 (`T3CH3` compare output)
//! + `TIMER1` (`DelayTimer` post-trigger window) using `esprit` Bluepill HAL crates.

use alloc::boxed::Box;
use core::ffi::c_void;
use core::ptr::{null_mut, read_volatile, write_volatile};
use core::sync::atomic::{AtomicPtr, Ordering};
use rs_adc_bluepill::pin_to_adc_channel;
use rs_adc_bluepill::registers::{
    ADC_CTL0_DISRC, ADC_CTL0_RWDEN, ADC_CTL0_SM, ADC_CTL0_WDCHSEL_MASK, ADC_CTL0_WDEIE,
    ADC_CTL0_WDSC, ADC_CTL1_ADCON, ADC_CTL1_CLB, ADC_CTL1_CTN, ADC_CTL1_DMA, ADC_CTL1_ETERC,
    ADC_CTL1_ETSRC_EXTI11, ADC_CTL1_ETSRC_MASK, ADC_CTL1_ETSRC_SWSTART, ADC_CTL1_ETSRC_T0CH0,
    ADC_CTL1_ETSRC_T0CH1, ADC_CTL1_ETSRC_T0CH2, ADC_CTL1_ETSRC_T1CH1, ADC_CTL1_ETSRC_T2TRGO,
    ADC_CTL1_ETSRC_T3CH3, ADC_CTL1_RSTCLB, ADC_CTL1_SWRCST, ADC_CTL1_TSVREN, ADC_OVSAMPCTL_OVSEN,
    ADC_OVSAMPCTL_OVSR_SHIFT, ADC_OVSAMPCTL_OVSS_SHIFT, ADC_OVSAMPCTL_TOVS, ADC_RDATA_DATA_MASK,
    ADC_SAMPT_239_5, ADC_SAMPT_BITS, ADC_SAMPT_MASK, ADC_SAMPT0_CHANNELS, ADC_STAT_EOC,
    ADC_STAT_WDE, ADC0_DMA_CHANNEL_IDX, ADC0_DMA_ENGINE, AdcRegisters,
};
use rs_dma_bluepill::DmaChannel;
use rs_gpio_bluepill::{Mode, Pin};
use rs_timer_bluepill::registers::{
    TIMER_INSTANCE_0, TIMER_INSTANCE_1, TIMER_INSTANCE_2, TIMER_INSTANCE_3, TIMER_INSTANCE_4,
};
use rs_timer_bluepill::{ChannelMode, DelayTimer, Timer};
use rust_esprit::rs_rcu_bluepill::{
    AdcPrescaler, Peripheral, enable, get_clock, set_adc_prescaler,
};

pub type AdcCb = fn(nb: usize, mid: bool, trigger_location: usize);
pub type CAdcCb = unsafe extern "C" fn(nb: i32, mid: bool, segment: i32);

const POST_TRIGGER_DELAY_TIMER_IDX: u32 = TIMER_INSTANCE_1;
const TIMER_CH_COMPARE_PULSE_TICKS: u32 = 1;
const MIN_TIMER_PERIOD_TICKS: u32 = 2;
const TIMER_MAX_16BIT: u32 = 0xFFFF;
const TIMER_PRESCALER_SHIFT: u32 = 16;

const ADC_CALIB_STAB_NOPS: u32 = 2_000;
const ADC_VREF_STAB_NOPS: u32 = 3_000;
const ADC_EOC_TIMEOUT_LOOPS: u32 = 50_000;
const ADC_VREFINT_CHANNEL: u32 = 17;
const NB_VCC_AVERAGES: u32 = 8;
const VREFINT_MV: f32 = 1200.0;
const ADC_MAX_COUNTS_F32: f32 = 4095.0;
const NOMINAL_VCC_MV: f32 = 3300.0;
const MIN_VALID_VCC_MV: f32 = 2800.0;
const MAX_VALID_VCC_MV: f32 = 3600.0;
const OVS_FIELD_MASK: u32 = 0x7;
const OVS_SHIFT_FIELD_MASK: u32 = 0xF;

const TIMER_COMBO_FACTOR: u32 = 10;
const COMBO_T0_CH0: u32 = 0;
const COMBO_T0_CH1: u32 = 1;
const COMBO_T0_CH2: u32 = 2;
const COMBO_T1_CH1: u32 = 11;
const COMBO_T2_TRGO: u32 = 20;
const COMBO_T3_CH3: u32 = 33;

const LN_IRQ_ADC0_1_NUM: i32 = 18;
const LN_IRQ_DELAY_TIMER_NUM: i32 = 28; // LN_IRQ_TIMER1 + POST_TRIGGER_DELAY_TIMER_IDX - 1
const DELAY_TIMER_IRQ_PRIO: i32 = 2;
const ADC_WATCHDOG_IRQ_PRIO: i32 = 3;
/// Post-trigger samples to capture (`DISPLAY_WAVEFORM_SAMPLES / 2` = `160` displayed samples).
const POST_TRIGGER_TARGET_SAMPLES: usize = crate::dso_capture::DISPLAY_WAVEFORM_SAMPLES / 2;
const US_PER_SEC_U32: u32 = 1_000_000;

static ACTIVE_ADC_PTR: AtomicPtr<RsDsoAdc> = AtomicPtr::new(null_mut());

unsafe extern "C" {
    #[link_name = "\u{1}_Z17lnEnableInterruptRK5LnIRQ"]
    fn ln_enable_interrupt(irq: *const i32);

    #[link_name = "\u{1}_Z18lnDisableInterruptRK5LnIRQ"]
    fn ln_disable_interrupt(irq: *const i32);

    #[link_name = "\u{1}_Z21lnSetInterruptHandlerRK5LnIRQPFvvE"]
    fn ln_set_interrupt_handler(irq: *const i32, handler: Option<unsafe extern "C" fn()>);

    #[link_name = "\u{1}_Z16lnIrqSetPriorityRK5LnIRQi"]
    fn ln_irq_set_priority(irq: *const i32, prio: i32);
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DsoAdcState {
    Idle = 0,
    ArmingRising = 1,
    ArmingFalling = 2,
    ArmedRising = 3,
    ArmedFalling = 4,
    ArmingBoth = 5,
    Triggered = 6,
    PreFill = 8,
}

pub struct RustAdcCallbacks {
    pub init_watchdog: fn(last_sample: u16) -> (DsoAdcState, u16, u16),
    pub arm_watchdog: fn(state: DsoAdcState, prev_sample: u16, last_sample: u16) -> (DsoAdcState, u16, u16),
    pub refine_trigger: fn(state: DsoAdcState, ring: &[u16], cur_idx: usize) -> usize,
}

#[repr(C)]
pub struct CAdcCallbacks {
    pub get_watchdog: Option<unsafe extern "C" fn(DsoAdcState, &mut i32, &mut i32) -> DsoAdcState>,
    pub lookup: Option<unsafe extern "C" fn(DsoAdcState, *mut u16, i32, &mut i32) -> bool>,
    pub get_delay_us: Option<unsafe extern "C" fn(i32, i32, i32) -> i32>,
}

#[inline(always)]
fn read_reg(reg: &u32) -> u32 {
    unsafe { read_volatile(reg) }
}

#[inline(always)]
fn write_reg(reg: &mut u32, val: u32) {
    unsafe { write_volatile(reg, val) }
}

#[inline(always)]
fn spin_nops(count: u32) {
    for _ in 0..count {
        unsafe { core::arch::asm!("nop", options(nomem, nostack, preserves_flags)) };
    }
}

#[inline(always)]
fn adc_regs_mut(instance: u32) -> &'static mut AdcRegisters {
    let ptr = AdcRegisters::ptr(instance);
    unsafe { &mut *ptr }
}

#[inline(always)]
unsafe fn cookie_as_adc_mut(cookie: *mut c_void) -> Option<&'static mut RsDsoAdc> {
    if cookie.is_null() {
        None
    } else {
        Some(unsafe { &mut *cookie.cast::<RsDsoAdc>() })
    }
}

fn etsrc_for(timer: u32, channel: u32) -> u32 {
    match timer * TIMER_COMBO_FACTOR + channel {
        COMBO_T0_CH0 => ADC_CTL1_ETSRC_T0CH0,
        COMBO_T0_CH1 => ADC_CTL1_ETSRC_T0CH1,
        COMBO_T0_CH2 => ADC_CTL1_ETSRC_T0CH2,
        COMBO_T1_CH1 => ADC_CTL1_ETSRC_T1CH1,
        COMBO_T2_TRGO => ADC_CTL1_ETSRC_T2TRGO,
        COMBO_T3_CH3 => ADC_CTL1_ETSRC_T3CH3,
        _ => ADC_CTL1_ETSRC_EXTI11,
    }
}

fn timer_peripheral(timer_idx: u32) -> Option<Peripheral> {
    match timer_idx {
        TIMER_INSTANCE_0 => Some(Peripheral::Timer0),
        TIMER_INSTANCE_1 => Some(Peripheral::Timer1),
        TIMER_INSTANCE_2 => Some(Peripheral::Timer2),
        TIMER_INSTANCE_3 => Some(Peripheral::Timer3),
        TIMER_INSTANCE_4 => Some(Peripheral::Timer4),
        _ => None,
    }
}

fn prescaler_from_c(div: i32) -> AdcPrescaler {
    match div {
        0 => AdcPrescaler::Div2,
        1 => AdcPrescaler::Div4,
        2 => AdcPrescaler::Div6,
        3 => AdcPrescaler::Div8,
        5 => AdcPrescaler::Div12,
        7 => AdcPrescaler::Div16,
        _ => AdcPrescaler::Div2,
    }
}

fn set_channel_sample_time(regs: &mut AdcRegisters, ch: u32, smpt: u32) {
    let code = smpt & ADC_SAMPT_MASK;
    if ch < ADC_SAMPT0_CHANNELS {
        let shift = ch * ADC_SAMPT_BITS;
        let v = (read_reg(&regs.sampt1) & !(ADC_SAMPT_MASK << shift)) | (code << shift);
        write_reg(&mut regs.sampt1, v);
    } else {
        let shift = (ch - ADC_SAMPT0_CHANNELS) * ADC_SAMPT_BITS;
        let v = (read_reg(&regs.sampt0) & !(ADC_SAMPT_MASK << shift)) | (code << shift);
        write_reg(&mut regs.sampt0, v);
    }
}

pub struct RsDsoAdc {
    instance: u32,
    timer_idx: u32,
    timer_channel: u32,
    fq: u32,
    sample_fq: u32,
    pin: u32,
    state: DsoAdcState,
    nb_samples: usize,
    trigger_location: usize,
    buf_addr: usize,
    dma: DmaChannel,
    adc_timer: Option<Timer>,
    delay_timer: Option<DelayTimer>,
    vcc_mv: f32,
    rust_cbs: Option<&'static RustAdcCallbacks>,
    rust_done_cb: Option<AdcCb>,
    c_cbs: Option<&'static CAdcCallbacks>,
    c_done_cb: Option<CAdcCb>,
}

impl RsDsoAdc {
    pub fn new(instance: u32, timer_idx: u32, timer_channel: u32) -> Self {
        enable(Peripheral::Adc0);
        unsafe {
            ln_disable_interrupt(&LN_IRQ_ADC0_1_NUM);
            ln_set_interrupt_handler(&LN_IRQ_ADC0_1_NUM, Some(adc01_watchdog_irq));
            ln_irq_set_priority(&LN_IRQ_ADC0_1_NUM, ADC_WATCHDOG_IRQ_PRIO);
            ln_irq_set_priority(&LN_IRQ_DELAY_TIMER_NUM, DELAY_TIMER_IRQ_PRIO);
        }

        let regs = adc_regs_mut(instance);
        Self::calibrate_hardware(regs);
        let vcc_mv = if instance == 0 {
            Self::measure_vcc_mv(regs)
        } else {
            NOMINAL_VCC_MV
        };

        Self {
            instance,
            timer_idx,
            timer_channel,
            fq: 0,
            sample_fq: 0,
            pin: 0,
            state: DsoAdcState::Idle,
            nb_samples: 0,
            trigger_location: 0,
            buf_addr: 0,
            dma: DmaChannel::new(ADC0_DMA_ENGINE, ADC0_DMA_CHANNEL_IDX),
            adc_timer: Timer::new(timer_idx).ok(),
            delay_timer: DelayTimer::new(POST_TRIGGER_DELAY_TIMER_IDX).ok(),
            vcc_mv,
            rust_cbs: None,
            rust_done_cb: None,
            c_cbs: None,
            c_done_cb: None,
        }
    }

    fn calibrate_hardware(regs: &mut AdcRegisters) {
        write_reg(&mut regs.ctl1, 0);
        write_reg(&mut regs.ctl0, 0);
        write_reg(&mut regs.sampt0, 0);
        write_reg(&mut regs.sampt1, ADC_SAMPT_239_5);
        write_reg(&mut regs.iofr0, 0);
        write_reg(&mut regs.iofr1, 0);
        write_reg(&mut regs.iofr2, 0);
        write_reg(&mut regs.iofr3, 0);
        write_reg(&mut regs.wdht, 0);
        write_reg(&mut regs.wdlt, 0);
        write_reg(&mut regs.rsq0, 0);
        write_reg(&mut regs.rsq1, 0);
        write_reg(&mut regs.rsq2, 0);
        write_reg(&mut regs.isq, 0);
        write_reg(&mut regs.ovsampctl, 0);

        let ctl1_on = ADC_CTL1_ETSRC_SWSTART | ADC_CTL1_ETERC | ADC_CTL1_ADCON;
        write_reg(&mut regs.ctl1, ctl1_on);
        spin_nops(ADC_CALIB_STAB_NOPS);

        write_reg(&mut regs.ctl1, ctl1_on | ADC_CTL1_RSTCLB);
        while (read_reg(&regs.ctl1) & ADC_CTL1_RSTCLB) != 0 {
            spin_nops(1);
        }

        write_reg(&mut regs.ctl1, ctl1_on | ADC_CTL1_CLB);
        while (read_reg(&regs.ctl1) & ADC_CTL1_CLB) != 0 {
            spin_nops(1);
        }
    }

    fn measure_vref_and_vcc(regs: &mut AdcRegisters) -> (u32, f32) {
        write_reg(&mut regs.ctl1, 0);
        set_channel_sample_time(regs, ADC_VREFINT_CHANNEL, ADC_SAMPT_239_5);
        write_reg(&mut regs.rsq0, 0);
        write_reg(&mut regs.rsq2, ADC_VREFINT_CHANNEL);

        let base_ctl1 =
            ADC_CTL1_TSVREN | ADC_CTL1_ETSRC_SWSTART | ADC_CTL1_ETERC | ADC_CTL1_ADCON;
        write_reg(&mut regs.ctl1, base_ctl1);
        spin_nops(ADC_VREF_STAB_NOPS);

        let mut sum = 0u32;
        for i in 0..=NB_VCC_AVERAGES {
            write_reg(&mut regs.stat, 0);
            write_reg(&mut regs.ctl1, base_ctl1 | ADC_CTL1_SWRCST);
            let mut timeout = ADC_EOC_TIMEOUT_LOOPS;
            while (read_reg(&regs.stat) & ADC_STAT_EOC) == 0 && timeout > 0 {
                timeout -= 1;
            }
            let sample = read_reg(&regs.rdata) & ADC_RDATA_DATA_MASK;
            if i > 0 {
                sum += sample;
            }
        }

        write_reg(&mut regs.ctl1, ADC_CTL1_ETSRC_SWSTART | ADC_CTL1_ETERC);

        let raw_avg = sum / NB_VCC_AVERAGES;
        if sum == 0 {
            return (0, NOMINAL_VCC_MV);
        }
        let vcc = (VREFINT_MV * ADC_MAX_COUNTS_F32 * (NB_VCC_AVERAGES as f32)) / (sum as f32);
        let clamped = if (MIN_VALID_VCC_MV..=MAX_VALID_VCC_MV).contains(&vcc) {
            vcc
        } else {
            NOMINAL_VCC_MV
        };
        (raw_avg, clamped)
    }

    fn measure_vcc_mv(regs: &mut AdcRegisters) -> f32 {
        Self::measure_vref_and_vcc(regs).1
    }

    pub fn read_vref_and_vcc_mv(&mut self) -> (u32, f32) {
        self.stop_capture();
        let regs = adc_regs_mut(self.instance);
        let (raw, vcc_mv) = Self::measure_vref_and_vcc(regs);
        self.vcc_mv = vcc_mv;
        (raw, vcc_mv)
    }

    pub fn read_pin_samples(&mut self, pin: u32, out: &mut [u16]) -> bool {
        if out.is_empty() {
            return true;
        }
        self.stop_capture();
        if let Some(p) = Pin::from_number(pin) {
            rs_gpio_bluepill::set_mode(p, Mode::AdcMode, 0);
        }
        let ch = pin_to_adc_channel(pin);
        let regs = adc_regs_mut(self.instance);

        write_reg(&mut regs.ctl1, 0);
        let mut ctl0 = read_reg(&regs.ctl0);
        ctl0 &= !(ADC_CTL0_SM | ADC_CTL0_DISRC | ADC_CTL0_WDSC | ADC_CTL0_WDEIE | ADC_CTL0_RWDEN);
        write_reg(&mut regs.ctl0, ctl0);
        write_reg(&mut regs.ovsampctl, 0);
        write_reg(&mut regs.rsq0, 0);
        write_reg(&mut regs.rsq1, 0);
        write_reg(&mut regs.rsq2, ch);
        set_channel_sample_time(regs, ch, ADC_SAMPT_239_5);

        let base_ctl1 = ADC_CTL1_ETSRC_SWSTART | ADC_CTL1_ETERC | ADC_CTL1_ADCON;
        write_reg(&mut regs.ctl1, base_ctl1);
        spin_nops(ADC_CALIB_STAB_NOPS);

        for slot in out.iter_mut() {
            write_reg(&mut regs.stat, 0);
            write_reg(&mut regs.ctl1, base_ctl1 | ADC_CTL1_SWRCST);
            let mut timeout = ADC_EOC_TIMEOUT_LOOPS;
            while (read_reg(&regs.stat) & ADC_STAT_EOC) == 0 && timeout > 0 {
                timeout -= 1;
            }
            *slot = (read_reg(&regs.rdata) & ADC_RDATA_DATA_MASK) as u16;
        }

        write_reg(&mut regs.ctl1, ADC_CTL1_ETSRC_SWSTART | ADC_CTL1_ETERC);
        true
    }

    pub fn vcc_mv(&self) -> f32 {
        self.vcc_mv
    }

    pub fn set_rust_callbacks(&mut self, cbs: &'static RustAdcCallbacks) {
        self.rust_cbs = Some(cbs);
    }

    pub fn set_rust_done_cb(&mut self, cb: Option<AdcCb>) {
        self.rust_done_cb = cb;
    }

    pub fn configure_source(
        &mut self,
        sampling_fq: u32,
        pin: u32,
        prescaler: AdcPrescaler,
        smpt_cycles: u32,
        oversampling_log2: u32,
        has_hw_oversampling: bool,
    ) -> bool {
        if sampling_fq == 0 {
            return false;
        }
        if let Some(p) = Pin::from_number(pin) {
            rs_gpio_bluepill::set_mode(p, Mode::AdcMode, 0);
        }

        self.pin = pin;
        let ovs_shift = if has_hw_oversampling {
            oversampling_log2
        } else {
            0
        };
        let timer_fq = sampling_fq << ovs_shift;
        self.sample_fq = sampling_fq;
        self.fq = timer_fq;

        self.stop_adc_timer();

        let regs = adc_regs_mut(self.instance);
        let ch = pin_to_adc_channel(pin);

        // Power down ADCON while reconfiguring ETSRC, oversampling, divider, and SAMPT.
        let mut ctl1 = read_reg(&regs.ctl1) & !(ADC_CTL1_ADCON | ADC_CTL1_DMA | ADC_CTL1_CTN);
        ctl1 = (ctl1 & !ADC_CTL1_ETSRC_MASK) | etsrc_for(self.timer_idx, self.timer_channel) | ADC_CTL1_ETERC;
        write_reg(&mut regs.ctl1, ctl1);

        let mut ctl0 = read_reg(&regs.ctl0);
        ctl0 &= !(ADC_CTL0_SM | ADC_CTL0_DISRC | ADC_CTL0_WDSC | ADC_CTL0_WDEIE | ADC_CTL0_RWDEN);
        write_reg(&mut regs.ctl0, ctl0);

        write_reg(&mut regs.rsq0, 0);
        write_reg(&mut regs.rsq1, 0);
        write_reg(&mut regs.rsq2, ch);

        if has_hw_oversampling {
            if ovs_shift == 0 {
                write_reg(&mut regs.ovsampctl, 0);
            } else {
                let ovs = ((ovs_shift & OVS_SHIFT_FIELD_MASK) << ADC_OVSAMPCTL_OVSS_SHIFT)
                    | (((ovs_shift - 1) & OVS_FIELD_MASK) << ADC_OVSAMPCTL_OVSR_SHIFT)
                    | ADC_OVSAMPCTL_TOVS
                    | ADC_OVSAMPCTL_OVSEN;
                write_reg(&mut regs.ovsampctl, ovs);
            }
        }

        set_adc_prescaler(prescaler);
        set_channel_sample_time(regs, ch, smpt_cycles);

        // Power on SAR once and allow t_STAB to elapse so per-frame captures don't wait.
        write_reg(&mut regs.ctl1, ctl1 | ADC_CTL1_ADCON);
        spin_nops(ADC_CALIB_STAB_NOPS);

        self.configure_adc_timer(timer_fq);
        true
    }

    fn configure_adc_timer(&mut self, target_fq: u32) {
        if self.adc_timer.is_none() {
            self.adc_timer = Timer::new(self.timer_idx).ok();
        }
        let Some(periph) = timer_peripheral(self.timer_idx) else {
            return;
        };
        let clock = get_clock(periph);
        if clock == 0 || target_fq == 0 {
            return;
        }
        let total_ticks = clock.div_ceil(target_fq).max(MIN_TIMER_PERIOD_TICKS);
        let psc = ((total_ticks - 1) >> TIMER_PRESCALER_SHIFT) as u16;
        let presc_div = (psc as u32) + 1;
        let car = ((total_ticks + presc_div / 2) / presc_div)
            .saturating_sub(1)
            .clamp(1, TIMER_MAX_16BIT);

        if let Some(t) = self.adc_timer.as_mut() {
            t.set_channel_output(self.timer_channel, false);
            t.disable();
            t.set_prescaler(psc);
            t.set_auto_reload(car);
            t.set_channel_mode(self.timer_channel, ChannelMode::Pwm0);
            t.set_channel_compare(self.timer_channel, TIMER_CH_COMPARE_PULSE_TICKS);
        }
    }

    fn start_adc_timer(&mut self) {
        let ch = self.timer_channel;
        if let Some(t) = self.adc_timer.as_mut() {
            let car = t.auto_reload().max(1);
            t.disable();
            t.set_channel_mode(ch, ChannelMode::Pwm0);
            t.set_channel_compare(ch, TIMER_CH_COMPARE_PULSE_TICKS);
            t.set_counter(car.saturating_sub(1));
            t.set_channel_output(ch, true);
            t.enable();
        }
    }

    fn stop_adc_timer(&mut self) {
        let ch = self.timer_channel;
        if let Some(t) = self.adc_timer.as_mut() {
            t.set_channel_output(ch, false);
            t.disable();
            t.set_channel_mode(ch, ChannelMode::ForceLow);
        }
    }

    #[inline]
    fn disable_watchdog_irq(&self) {
        let regs = adc_regs_mut(self.instance);
        let ctl0 = read_reg(&regs.ctl0) & !ADC_CTL0_WDEIE;
        write_reg(&mut regs.ctl0, ctl0);
        write_reg(&mut regs.stat, !ADC_STAT_WDE);
        unsafe { ln_disable_interrupt(&LN_IRQ_ADC0_1_NUM) };
    }

    #[inline]
    fn current_dma_index(&self) -> usize {
        let n = self.nb_samples;
        if n == 0 {
            return 0;
        }
        let rem = (self.dma.remaining_transfers() as usize).min(n);
        if rem == n { 0 } else { n - rem }
    }

    pub fn start_dma_slice(&mut self, output: &mut [u16]) -> bool {
        if output.is_empty() || self.fq == 0 {
            return false;
        }
        self.disable_watchdog_irq();
        self.nb_samples = output.len();
        self.buf_addr = output.as_mut_ptr() as usize;
        self.state = DsoAdcState::Idle;

        let regs = adc_regs_mut(self.instance);
        let ch = pin_to_adc_channel(self.pin);

        let mut ctl0 = read_reg(&regs.ctl0);
        ctl0 &= !(ADC_CTL0_WDSC | ADC_CTL0_WDEIE | ADC_CTL0_RWDEN);
        write_reg(&mut regs.ctl0, ctl0);

        let mut ctl1 = read_reg(&regs.ctl1);
        ctl1 &= !(ADC_CTL1_DMA | ADC_CTL1_CTN);
        ctl1 |= ADC_CTL1_ADCON | ADC_CTL1_ETERC;
        write_reg(&mut regs.ctl1, ctl1);

        write_reg(&mut regs.rsq0, 0);
        write_reg(&mut regs.rsq2, ch);

        // Flush any stale conversion result / flags before enabling DMA requests.
        let _ = read_reg(&regs.rdata);
        write_reg(&mut regs.stat, 0);

        let self_ptr = core::ptr::from_mut(self).cast::<c_void>();
        let rdata_addr = core::ptr::from_ref(&regs.rdata) as u32;
        self.dma.attach_callback(dma_done_cb, self_ptr);
        self.dma.begin_rx_transfer(
            rdata_addr,
            output.as_mut_ptr() as u32,
            output.len() as u32,
            true,
            true,
        );

        write_reg(&mut regs.ctl1, ctl1 | ADC_CTL1_DMA);
        self.start_adc_timer();
        true
    }

    pub fn start_triggered_slice(&mut self, output: &mut [u16]) -> bool {
        if output.len() < 4 || self.fq == 0 {
            return false;
        }
        self.disable_watchdog_irq();
        self.nb_samples = output.len();
        self.buf_addr = output.as_mut_ptr() as usize;
        self.trigger_location = 0;

        let regs = adc_regs_mut(self.instance);
        let ch = pin_to_adc_channel(self.pin);

        let mut ctl1 = read_reg(&regs.ctl1);
        ctl1 &= !(ADC_CTL1_DMA | ADC_CTL1_CTN);
        ctl1 |= ADC_CTL1_ADCON | ADC_CTL1_ETERC;
        write_reg(&mut regs.ctl1, ctl1);

        // Keep WDEIE masked during the 128-sample PreFill phase so pre-trigger history fills first.
        let mut ctl0 = read_reg(&regs.ctl0);
        ctl0 &= !(ADC_CTL0_WDEIE | ADC_CTL0_WDCHSEL_MASK);
        ctl0 |= ADC_CTL0_WDSC | ADC_CTL0_RWDEN | (ch & ADC_CTL0_WDCHSEL_MASK);
        write_reg(&mut regs.ctl0, ctl0);

        write_reg(&mut regs.wdlt, 0);
        write_reg(&mut regs.wdht, ADC_RDATA_DATA_MASK);

        write_reg(&mut regs.rsq0, 0);
        write_reg(&mut regs.rsq2, ch);

        let _ = read_reg(&regs.rdata);
        write_reg(&mut regs.stat, 0);

        let self_ptr = core::ptr::from_mut(self);
        ACTIVE_ADC_PTR.store(self_ptr, Ordering::Release);
        let cookie = self_ptr.cast::<c_void>();
        if let Some(dt) = self.delay_timer.as_mut() {
            dt.set_interrupt(Some(delay_timer_cb), cookie);
        }

        let rdata_addr = core::ptr::from_ref(&regs.rdata) as u32;
        self.dma.attach_callback(dma_prefill_done_cb, cookie);
        self.dma.begin_circular_rx_transfer(
            rdata_addr,
            output.as_mut_ptr() as u32,
            output.len() as u32,
            true,
            true,
        );

        self.state = DsoAdcState::PreFill;
        write_reg(&mut regs.ctl1, ctl1 | ADC_CTL1_DMA);
        self.start_adc_timer();
        true
    }

    pub fn stop_capture(&mut self) {
        self.stop_adc_timer();
        let regs = adc_regs_mut(self.instance);
        let ctl1 = read_reg(&regs.ctl1) & !(ADC_CTL1_DMA | ADC_CTL1_CTN);
        write_reg(&mut regs.ctl1, ctl1);
        self.dma.end_transfer();
        self.disable_watchdog_irq();
        if let Some(dt) = self.delay_timer.as_mut() {
            dt.disable_interrupt();
        }
        self.state = DsoAdcState::Idle;
    }

    fn notify_done(&self, mid: bool, trigger_loc: usize) {
        if let Some(cb) = self.rust_done_cb {
            cb(self.nb_samples, mid, trigger_loc);
        } else if let Some(c_cb) = self.c_done_cb {
            unsafe { c_cb(self.nb_samples as i32, mid, trigger_loc as i32) };
        }
    }

    fn query_init_watchdog(&self, last_sample: u16) -> (DsoAdcState, u16, u16) {
        if let Some(cbs) = self.rust_cbs {
            (cbs.init_watchdog)(last_sample)
        } else if let Some(c_cbs) = self.c_cbs
            && let Some(get_wd) = c_cbs.get_watchdog
        {
            let mut mn = 0i32;
            let mut mx = 0i32;
            let next = unsafe { get_wd(DsoAdcState::PreFill, &mut mn, &mut mx) };
            (next, mn.clamp(0, 4095) as u16, mx.clamp(0, 4095) as u16)
        } else {
            (DsoAdcState::ArmedRising, 0, 4094)
        }
    }

    fn query_arm_watchdog(
        &self,
        state: DsoAdcState,
        prev_sample: u16,
        last_sample: u16,
    ) -> (DsoAdcState, u16, u16) {
        if let Some(cbs) = self.rust_cbs {
            (cbs.arm_watchdog)(state, prev_sample, last_sample)
        } else if let Some(c_cbs) = self.c_cbs
            && let Some(get_wd) = c_cbs.get_watchdog
        {
            let mut mn = 0i32;
            let mut mx = 0i32;
            let next = unsafe { get_wd(state, &mut mn, &mut mx) };
            (next, mn.clamp(0, 4095) as u16, mx.clamp(0, 4095) as u16)
        } else {
            (DsoAdcState::ArmedRising, 0, 4094)
        }
    }

    fn query_refine_trigger(&self, state: DsoAdcState, ring: &[u16], cur_idx: usize) -> usize {
        if let Some(cbs) = self.rust_cbs {
            (cbs.refine_trigger)(state, ring, cur_idx)
        } else {
            let n = ring.len().max(1);
            (cur_idx + n - 1) % n
        }
    }

    fn finish_triggered_capture(&mut self) {
        let trig_loc = self.trigger_location;
        self.stop_capture();
        self.notify_done(true, trig_loc);
    }

    /// Called once when DMA reaches `N / 2` (`168` samples), ensuring `>= 160` valid pre-trigger
    /// samples are present in the circular buffer before enabling the hardware Analog Watchdog IRQ.
    fn on_dma_prefill_done(&mut self, _half: bool) {
        if self.state != DsoAdcState::PreFill {
            return;
        }
        // Detach DMA interrupts while letting circular DMA keep streaming into the ring buffer.
        self.dma.detach_callback();

        let n = self.nb_samples;
        if n == 0 || self.buf_addr == 0 {
            return;
        }
        let cur = self.current_dma_index();
        let ring = unsafe { core::slice::from_raw_parts(self.buf_addr as *const u16, n) };
        let last_sample = ring[(cur + n - 1) % n];

        let (next_state, wd_low, wd_high) = self.query_init_watchdog(last_sample);
        let regs = adc_regs_mut(self.instance);
        write_reg(&mut regs.wdlt, wd_low as u32);
        write_reg(&mut regs.wdht, wd_high as u32);
        self.state = next_state;

        write_reg(&mut regs.stat, !ADC_STAT_WDE);
        let ctl0 = read_reg(&regs.ctl0) | ADC_CTL0_WDEIE;
        write_reg(&mut regs.ctl0, ctl0);
        unsafe { ln_enable_interrupt(&LN_IRQ_ADC0_1_NUM) };
    }

    fn on_watchdog_irq(&mut self) {
        let regs = adc_regs_mut(self.instance);
        if (read_reg(&regs.stat) & ADC_STAT_WDE) == 0 {
            return;
        }
        let n = self.nb_samples;
        if n == 0 || self.buf_addr == 0 {
            self.disable_watchdog_irq();
            return;
        }

        let cur = self.current_dma_index();
        let ring = unsafe { core::slice::from_raw_parts(self.buf_addr as *const u16, n) };

        match self.state {
            DsoAdcState::ArmingRising | DsoAdcState::ArmingFalling | DsoAdcState::ArmingBoth => {
                let last_sample = ring[(cur + n - 1) % n];
                let prev_sample = ring[(cur + n - 2) % n];
                let (armed_state, wd_low, wd_high) =
                    self.query_arm_watchdog(self.state, prev_sample, last_sample);
                write_reg(&mut regs.wdlt, wd_low as u32);
                write_reg(&mut regs.wdht, wd_high as u32);
                self.state = armed_state;
                write_reg(&mut regs.stat, !ADC_STAT_WDE);
            }
            DsoAdcState::ArmedRising | DsoAdcState::ArmedFalling => {
                self.disable_watchdog_irq();
                let trig_loc = self.query_refine_trigger(self.state, ring, cur);
                self.trigger_location = trig_loc;

                let cur_now = self.current_dma_index();
                let consumed = (cur_now + n - (trig_loc % n)) % n;
                let rem_samples = POST_TRIGGER_TARGET_SAMPLES.saturating_sub(consumed);
                if rem_samples == 0 {
                    self.finish_triggered_capture();
                    return;
                }

                let sample_fq = self.sample_fq.max(1);
                let delay_us = ((rem_samples as u32) * US_PER_SEC_U32)
                    .div_ceil(sample_fq)
                    .max(1);
                self.state = DsoAdcState::Triggered;
                if let Some(dt) = self.delay_timer.as_mut() {
                    dt.arm(delay_us);
                } else {
                    self.finish_triggered_capture();
                }
            }
            DsoAdcState::Idle | DsoAdcState::PreFill | DsoAdcState::Triggered => {
                self.disable_watchdog_irq();
            }
        }
    }
}

unsafe extern "C" fn adc01_watchdog_irq() {
    let ptr = ACTIVE_ADC_PTR.load(Ordering::Acquire);
    if !ptr.is_null() {
        let adc = unsafe { &mut *ptr };
        adc.on_watchdog_irq();
    }
}

unsafe extern "C" fn dma_done_cb(half: bool, cookie: *mut c_void) {
    let Some(adc) = (unsafe { cookie_as_adc_mut(cookie) }) else {
        return;
    };
    adc.stop_adc_timer();
    let regs = adc_regs_mut(adc.instance);
    let ctl1 = read_reg(&regs.ctl1) & !(ADC_CTL1_DMA | ADC_CTL1_CTN);
    write_reg(&mut regs.ctl1, ctl1);
    adc.dma.end_transfer();
    adc.notify_done(half, 0);
}

unsafe extern "C" fn dma_prefill_done_cb(half: bool, cookie: *mut c_void) {
    if let Some(adc) = unsafe { cookie_as_adc_mut(cookie) } {
        adc.on_dma_prefill_done(half);
    }
}

unsafe extern "C" fn delay_timer_cb(cookie: *mut c_void) {
    if let Some(adc) = unsafe { cookie_as_adc_mut(cookie) } {
        adc.finish_triggered_capture();
    }
}

// --- C FFI compatibility shims (`capture/dso_adc_rust.cpp`) ---

#[inline]
unsafe fn ptr_as_adc_mut(ptr: *mut c_void) -> Option<&'static mut RsDsoAdc> {
    unsafe { cookie_as_adc_mut(ptr) }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_dso_adc_create(instance: i32, timer: i32, channel: i32) -> *mut c_void {
    Box::into_raw(Box::new(RsDsoAdc::new(
        instance.max(0) as u32,
        timer.max(0) as u32,
        channel.max(0) as u32,
    )))
    .cast::<c_void>()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_destroy(ptr: *mut c_void) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr.cast::<RsDsoAdc>())) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_set_callbacks(ptr: *mut c_void, cb: *const c_void) -> bool {
    let Some(adc) = (unsafe { ptr_as_adc_mut(ptr) }) else {
        return false;
    };
    adc.c_cbs = if cb.is_null() {
        None
    } else {
        Some(unsafe { &*cb.cast::<CAdcCallbacks>() })
    };
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_set_cb(ptr: *mut c_void, cb: Option<CAdcCb>) {
    if let Some(adc) = unsafe { ptr_as_adc_mut(ptr) } {
        adc.c_done_cb = cb;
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
    let Some(adc) = (unsafe { ptr_as_adc_mut(ptr) }) else {
        return false;
    };
    adc.configure_source(
        fq.max(0) as u32,
        pin,
        prescaler_from_c(divider),
        cycles.max(0) as u32,
        oversampling_log2.max(0) as u32,
        oversampling_log2 > 0,
    )
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_start_dma_transfer(
    ptr: *mut c_void,
    n: i32,
    output: *mut u16,
) -> bool {
    if output.is_null() || n <= 0 {
        return false;
    }
    let Some(adc) = (unsafe { ptr_as_adc_mut(ptr) }) else {
        return false;
    };
    let slice = unsafe { core::slice::from_raw_parts_mut(output, n as usize) };
    adc.start_dma_slice(slice)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_start_triggered_dma(
    ptr: *mut c_void,
    n: i32,
    output: *mut u16,
) -> bool {
    if output.is_null() || n <= 0 {
        return false;
    }
    let Some(adc) = (unsafe { ptr_as_adc_mut(ptr) }) else {
        return false;
    };
    let slice = unsafe { core::slice::from_raw_parts_mut(output, n as usize) };
    adc.start_triggered_slice(slice)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_dso_adc_stop_capture(ptr: *mut c_void) {
    if let Some(adc) = unsafe { ptr_as_adc_mut(ptr) } {
        adc.stop_capture();
    }
}
