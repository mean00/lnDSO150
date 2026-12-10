//! Full Rust implementation of `main.cpp::setup()` + `dso_mainLoop.cpp` (`MainLoop`).
//!
//! # Singleton Pattern
//! - `EVT_GROUP` uses `LateSingleton<EventGroup>` backed by `EventGroup::uninit()` +
//!   `init_static()` (zero heap) and shared `&EventGroup` access via `.get()`.
//! - `redraw_everything()` batches all initial screen draws under one `with_tft` borrow.

use rust_esprit::{EventGroup, LateSingleton, Pin};

use crate::calibrate::DsoCalibrate;
use crate::dso_capture::{
    DISPLAY_WAVEFORM_SAMPLES, DSOCapture, TimeBase, TriggerMode, VoltageRange,
};
use crate::dso_control::{DsoControl, DsoCoupling, DsoEvent};
use crate::dso_display::DSODisplay;
use crate::dso_gfx::DsoGfx;
use crate::dso_tft::with_tft;
use crate::port_arbiter::PortArbiter;
use crate::show_capture::ShowCapture;
use crate::test_signal::TestSignal;
use crate::ui_functions::UiFunctions;

static mut DISPLAY_BUF_STORAGE: [u8; DISPLAY_WAVEFORM_SAMPLES] = [0; DISPLAY_WAVEFORM_SAMPLES];

static EVT_GROUP: LateSingleton<EventGroup> = LateSingleton::empty();

fn init_evt_group() -> &'static EventGroup {
    if !EVT_GROUP.is_initialized() {
        let mut g = EventGroup::uninit();
        g.init_static();
        g.take_ownership();
        EVT_GROUP.init(g);
    }
    EVT_GROUP.get()
}

#[unsafe(no_mangle)]
pub static mut displayData: *mut u8 = core::ptr::null_mut();

const DSO_EVT_UI: u32 = 1 << 0;
const DSO_EVT_CAPTURE: u32 = 1 << 1;
const DSO_EVT_COUPLING: u32 = 1 << 2;
#[cfg(feature = "usb")]
const DSO_EVT_USB: u32 = 1 << 3;
#[cfg(feature = "usb")]
const DSO_EVT_ALL: u32 = DSO_EVT_UI | DSO_EVT_CAPTURE | DSO_EVT_COUPLING | DSO_EVT_USB;
#[cfg(not(feature = "usb"))]
const DSO_EVT_ALL: u32 = DSO_EVT_UI | DSO_EVT_CAPTURE | DSO_EVT_COUPLING;
const POLL_TIMEOUT_MS: i32 = 100;

pub struct MainLoop;

impl MainLoop {
    pub fn redraw_everything() {
        let coupling = DsoControl::get_coupling_state_as_str();
        let trigger = DSOCapture::get_trigger_mode_as_text();
        with_tft(|tft| {
            DSODisplay::cleanup_on(tft);
            DsoGfx::set_small_font_on(tft);
            DSODisplay::draw_grid_on(tft);
            DSODisplay::draw_stats_background_on(tft);
            DSODisplay::draw_coupling_on(tft, coupling, false);
            DSODisplay::draw_trigger_on(tft, trigger, false);
        });
    }

    pub fn on_control_event(evt: DsoEvent) {
        let flag = match evt {
            DsoEvent::Coupling => DSO_EVT_COUPLING,
            DsoEvent::Control => DSO_EVT_UI,
        };
        EVT_GROUP.get().set_events(flag);
    }

    pub fn capture_cb() {
        EVT_GROUP.get().set_events(DSO_EVT_CAPTURE);
    }

    #[inline(never)]
    fn init() -> &'static EventGroup {
        // 1. Initialize Port B arbiter & LCD first (matching C++ `setup()`)
        PortArbiter::init(1);
        crate::dso_tft::init_rust_tft();

        DSODisplay::clear_screen();

        unsafe {
            displayData = (&raw mut DISPLAY_BUF_STORAGE).cast::<u8>();
        }
        let evt_grp = init_evt_group();

        // 2. Initialize Test Signal (`PIN_TEST_SIGNAL = PA7`, `PIN_TEST_SIGNAL_AMP = PB12`)
        TestSignal::init(Pin::PA7 as u32, Pin::PB12 as u32);
        TestSignal::set_frequency(1000);

        // 3. Initialize DsoControl after LCD & TestSignal so PortArbiter records exact Port B state
        DsoControl::init(Some(Self::on_control_event));
        DsoControl::setup();

        // 4. Initialize ADC0 capture on `PA0`, NVM calibration, and default settings (`mainLoop()`)
        let _ = DsoCalibrate::nvm_init();
        DSOCapture::init(Pin::PA0 as u32);
        DSOCapture::init_default_gain_multipliers();
        if !DsoCalibrate::load_calibration_data() {
            let _ = DsoCalibrate::format_nvm();
            let _ = DsoCalibrate::zero_calibrate();
        }
        DSOCapture::set_voltage_range(VoltageRange::V1);
        DSOCapture::set_time_base(TimeBase::Ms1);
        DSOCapture::set_coupling_mode(DsoControl::get_coupling_state() == DsoCoupling::Ac);
        DSOCapture::set_trigger_mode(TriggerMode::Run);
        DSOCapture::set_trigger_voltage(1.0);

        Self::redraw_everything();
        UiFunctions::init_ui_event();
        DSOCapture::set_cb(Some(Self::capture_cb));
        DSOCapture::start_capture(DISPLAY_WAVEFORM_SAMPLES as i32);
        evt_grp
    }

    pub fn run() -> ! {
        let evt_grp = Self::init();

        loop {
            let evt = evt_grp.wait_events(DSO_EVT_ALL, POLL_TIMEOUT_MS);
            if evt != 0 {
                if (evt & DSO_EVT_UI) != 0 {
                    UiFunctions::process_ui_event();
                }
                if (evt & DSO_EVT_CAPTURE) != 0 {
                    ShowCapture::show_capture();
                }
                if (evt & DSO_EVT_COUPLING) != 0 {
                    DSODisplay::draw_coupling(DsoControl::get_coupling_state_as_str(), false);
                    DSOCapture::set_coupling_mode(
                        DsoControl::get_coupling_state() == DsoCoupling::Ac,
                    );
                }
            }
            ShowCapture::show_trigger_state();
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_main_loop_run() -> ! {
    MainLoop::run()
}
