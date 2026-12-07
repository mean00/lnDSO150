//! PC simulator `MainLoop` shim providing `redraw_everything()` and `displayData`.

use crate::dso_capture::{DISPLAY_WAVEFORM_SAMPLES, DSOCapture};
use crate::dso_control::DsoControl;
use crate::dso_display::DSODisplay;
use crate::dso_gfx::DsoGfx;
use crate::dso_tft::with_tft;

static mut DISPLAY_BUF_STORAGE: [u8; DISPLAY_WAVEFORM_SAMPLES] = [0; DISPLAY_WAVEFORM_SAMPLES];

#[unsafe(no_mangle)]
pub static mut displayData: *mut u8 = (&raw mut DISPLAY_BUF_STORAGE).cast::<u8>();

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
}
