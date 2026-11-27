//! PC simulator stub for `SettingMenu::run()`.

use crate::dso_gfx::DsoGfx;

pub struct SettingMenu;

impl SettingMenu {
    pub fn run() {
        DsoGfx::clear(0x0000);
        DsoGfx::new_page("About (Sim)");
        DsoGfx::set_small_font();
        DsoGfx::center("lnDSO150 PC Simulator", 2);
        DsoGfx::bottom_line("Returning...");
    }
}
