//! Rust implementation of `dso_mainLoop.cpp` (`MainLoop`).

use core::ffi::c_void;
use rust_esprit::delay_ms;

use crate::dso_capture::DSOCapture;
use crate::dso_display::DSODisplay;
use crate::show_capture::ShowCapture;

const DSO_EVT_UI: u32 = 1 << 0;
const DSO_EVT_CAPTURE: u32 = 1 << 1;
const DSO_EVT_COUPLING: u32 = 1 << 2;
#[cfg(feature = "usb")]
const DSO_EVT_USB: u32 = 1 << 3;

const DSO_EVENT_COUPLING: i32 = 0;
const DSO_EVENT_CONTROL: i32 = 1;
const DSO_COUPLING_AC: i32 = 0;

unsafe extern "C" {
    static evtGroup: *mut c_void;
    static control: *mut c_void;

    #[link_name = "_ZN16lnFastEventGroup9setEventsEj"]
    fn evt_group_set_events(grp: *mut c_void, evts: u32);

    #[link_name = "_ZN16lnFastEventGroup10waitEventsEji"]
    fn evt_group_wait_events(grp: *mut c_void, mask: u32, timeout_ms: i32) -> u32;

    #[link_name = "_ZN10DSOControl21geCouplingStateAsTextEv"]
    fn control_coupling_text(ctrl: *mut c_void) -> *const u8;

    #[link_name = "_ZN10DSOControl16getCouplingStateEv"]
    fn control_coupling_state(ctrl: *mut c_void) -> i32;

    #[link_name = "_ZN7DSO_GFX12setSmallFontEv"]
    fn gfx_set_small_font();

    #[link_name = "_ZN2ui14processUiEventEv"]
    fn ui_process_event();
}

pub struct MainLoop;

impl MainLoop {
    pub fn redraw_everything() {
        DSODisplay::cleanup();
        unsafe { gfx_set_small_font() };
        DSODisplay::draw_grid();
        DSODisplay::draw_stats_background();
        let coupling_txt = unsafe { control_coupling_text(control) };
        DSODisplay::draw_coupling(coupling_txt, false);
        DSODisplay::draw_trigger(DSOCapture::get_trigger_mode_as_text(), false);
    }

    pub fn control_cb(evt: i32) {
        let flag = match evt {
            DSO_EVENT_COUPLING => DSO_EVT_COUPLING,
            DSO_EVENT_CONTROL => DSO_EVT_UI,
            _ => return,
        };
        unsafe { evt_group_set_events(evtGroup, flag) };
    }

    pub fn capture_cb() {
        unsafe { evt_group_set_events(evtGroup, DSO_EVT_CAPTURE) };
    }

    pub fn run() -> ! {
        loop {
            delay_ms(1);
            let evt = unsafe { evt_group_wait_events(evtGroup, 0xff, 100) };
            if evt == 0 {
                ShowCapture::show_trigger_state();
                continue;
            }

            if (evt & DSO_EVT_UI) != 0 {
                unsafe { ui_process_event() };
            }
            if (evt & DSO_EVT_CAPTURE) != 0 {
                ShowCapture::show_capture();
            }
            if (evt & DSO_EVT_COUPLING) != 0 {
                let coupling_txt = unsafe { control_coupling_text(control) };
                DSODisplay::draw_coupling(coupling_txt, false);
                let is_ac = unsafe { control_coupling_state(control) } == DSO_COUPLING_AC;
                DSOCapture::set_coupling_mode(is_ac);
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
pub extern "C" fn rs_main_loop_run() -> ! {
    MainLoop::run()
}
