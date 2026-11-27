//! Rust implementation of `dso_mainLoop.cpp` (`MainLoop`).

use core::ffi::c_void;
use rust_esprit::delay_ms;

use crate::dso_capture::DSOCapture;
use crate::dso_display::DSODisplay;
use crate::dso_gfx::DsoGfx;
use crate::show_capture::ShowCapture;

static mut CAPTURE_BUF_STORAGE: [f32; 240] = [0.0; 240];
static mut DISPLAY_BUF_STORAGE: [u8; 240] = [0; 240];

use rust_esprit::EventGroup;

static mut RUST_EVT_GROUP: Option<EventGroup> = None;

fn get_evt_group() -> &'static mut EventGroup {
    unsafe {
        if (*(&raw const RUST_EVT_GROUP)).is_none() {
            let mut g = EventGroup::new();
            g.take_ownership();
            *(&raw mut RUST_EVT_GROUP) = Some(g);
        }
        (*(&raw mut RUST_EVT_GROUP)).as_mut().unwrap_unchecked()
    }
}

#[unsafe(no_mangle)]
pub static mut captureBuffer: *mut f32 = core::ptr::null_mut();

#[unsafe(no_mangle)]
pub static mut displayData: *mut u8 = core::ptr::null_mut();

const DSO_EVT_UI: u32 = 1 << 0;
const DSO_EVT_CAPTURE: u32 = 1 << 1;
const DSO_EVT_COUPLING: u32 = 1 << 2;
#[cfg(feature = "usb")]
const DSO_EVT_USB: u32 = 1 << 3;

const DSO_EVENT_COUPLING: i32 = 0;
const DSO_EVENT_CONTROL: i32 = 1;
const DSO_COUPLING_AC: i32 = 0;

// External C++ event/control globals no longer needed; EventGroup & coupling use Rust directly.

pub struct MainLoop;

impl MainLoop {
    pub fn redraw_everything() {
        DSODisplay::cleanup();
        DsoGfx::set_small_font();
        DSODisplay::draw_grid();
        DSODisplay::draw_stats_background();
        let coupling_txt = unsafe {
            let p = crate::dso_control::rs_dso_control_coupling_text(DSO_COUPLING_AC);
            if p.is_null() {
                ""
            } else {
                core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("")
            }
        };
        DSODisplay::draw_coupling(coupling_txt, false);
        DSODisplay::draw_trigger(DSOCapture::get_trigger_mode_as_text(), false);
    }

    pub fn control_cb(evt: i32) {
        let flag = match evt {
            DSO_EVENT_COUPLING => DSO_EVT_COUPLING,
            DSO_EVENT_CONTROL => DSO_EVT_UI,
            _ => return,
        };
        get_evt_group().set_events(flag);
    }

    pub fn capture_cb() {
        get_evt_group().set_events(DSO_EVT_CAPTURE);
    }

    pub fn run() -> ! {
        crate::port_arbiter::PortArbiter::init(1);
        crate::dso_tft::init_rust_tft();
        unsafe {
            captureBuffer = (&raw mut CAPTURE_BUF_STORAGE).cast::<f32>();
            displayData = (&raw mut DISPLAY_BUF_STORAGE).cast::<u8>();
        }
        let evt_grp = get_evt_group();
        crate::test_signal::rs_test_signal_init(
            rust_esprit::Pin::PB13 as u32,
            rust_esprit::Pin::PA8 as u32,
        );
        crate::test_signal::rs_test_signal_set_frequency(1000);
        crate::dso_capture::rs_dso_capture_init(rust_esprit::Pin::PA0 as u32);
        //DSODisplay::clear_screen();
        DSODisplay::fill_screen(0xffu16);
        Self::redraw_everything();
        loop {
            delay_ms(1);
            let evt = evt_grp.wait_events(0xff, 100);
            if evt == 0 {
                ShowCapture::show_trigger_state();
                continue;
            }

            if (evt & DSO_EVT_UI) != 0 {
                crate::setting_menu::rs_menu_management(core::ptr::null_mut());
            }
            if (evt & DSO_EVT_CAPTURE) != 0 {
                ShowCapture::show_capture();
            }
            if (evt & DSO_EVT_COUPLING) != 0 {
                let coupling_txt = unsafe {
                    let p = crate::dso_control::rs_dso_control_coupling_text(DSO_COUPLING_AC);
                    if p.is_null() {
                        ""
                    } else {
                        core::ffi::CStr::from_ptr(p.cast()).to_str().unwrap_or("")
                    }
                };
                DSODisplay::draw_coupling(coupling_txt, false);
                DSOCapture::set_coupling_mode(true);
            }
            ShowCapture::show_trigger_state();
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_redraw_everything() {
    MainLoop::redraw_everything();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_control_cb(evt: i32) {
    MainLoop::control_cb(evt);
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_capture_cb() {
    MainLoop::capture_cb();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_main_loop_init() {
    unsafe {
        captureBuffer = (&raw mut CAPTURE_BUF_STORAGE).cast::<f32>();
        displayData = (&raw mut DISPLAY_BUF_STORAGE).cast::<u8>();
    }
    let _ = get_evt_group();
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_main_loop_run() -> ! {
    MainLoop::run()
}
