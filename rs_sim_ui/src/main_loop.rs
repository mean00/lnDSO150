//! PC simulator `MainLoop` shim providing `redraw_everything()` and `displayData`.

use crate::dso_capture::DSOCapture;
use crate::dso_control::DsoControl;
use crate::dso_display::DSODisplay;
use crate::dso_gfx::DsoGfx;

static mut DISPLAY_BUF_STORAGE: [u8; 240] = [0; 240];

#[unsafe(no_mangle)]
pub static mut displayData: *mut u8 = (&raw mut DISPLAY_BUF_STORAGE).cast::<u8>();

pub struct MainLoop;

impl MainLoop {
    pub fn redraw_everything() {
        DSODisplay::cleanup();
        DsoGfx::set_small_font();
        DSODisplay::draw_grid();
        DSODisplay::draw_stats_background();
        DSODisplay::draw_coupling(DsoControl::get_coupling_state_as_str(), false);
        DSODisplay::draw_trigger(DSOCapture::get_trigger_mode_as_text(), false);
    }
}
