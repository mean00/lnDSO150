//! Direct FFI bindings to C++ `DSODisplay` static methods via Itanium mangled symbols.

unsafe extern "C" {
    #[link_name = "_ZN10DSODisplay13drawAutoSetupEv"]
    fn cpp_draw_auto_setup();

    #[link_name = "_ZN10DSODisplay17drawAutoSetupStepEi"]
    fn cpp_draw_auto_setup_step(step: i32);

    #[link_name = "_ZN10DSODisplay6drawFqEi"]
    fn cpp_draw_fq(fq: i32);

    #[link_name = "_ZN10DSODisplay12drawWaveFormEiPKh"]
    fn cpp_draw_wave_form(count: i32, data: *const u8);

    #[link_name = "_ZN10DSODisplay10drawMinMaxEff"]
    fn cpp_draw_min_max(mn: f32, mx: f32);

    #[link_name = "_ZN10DSODisplay13drawTriggeredEb"]
    fn cpp_draw_triggered(triggered: bool);

    #[link_name = "_ZN10DSODisplay7cleanupEv"]
    fn cpp_cleanup();

    #[link_name = "_ZN10DSODisplay8drawGridEv"]
    fn cpp_draw_grid();

    #[link_name = "_ZN10DSODisplay19drawStatsBackGroundEv"]
    fn cpp_draw_stats_background();

    #[link_name = "_ZN10DSODisplay12drawCouplingEPKcb"]
    fn cpp_draw_coupling(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay11drawTriggerEPKcb"]
    fn cpp_draw_trigger(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay8drawVoltEPKcb"]
    fn cpp_draw_volt(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay16printOffsetValueEfb"]
    fn cpp_print_offset_value(v: f32, inverted: bool);

    #[link_name = "_ZN10DSODisplay18drawVoltageTriggerEbi"]
    fn cpp_draw_voltage_trigger(draw: bool, line: i32);

    #[link_name = "_ZN10DSODisplay17printTriggerValueEfb"]
    fn cpp_print_trigger_value(v: f32, inverted: bool);

    #[link_name = "_ZN10DSODisplay8drawTimeEPKcb"]
    fn cpp_draw_time(text: *const u8, inverted: bool);

    #[link_name = "_ZN10DSODisplay10drawArmingEPKcb"]
    fn cpp_draw_arming(text: *const u8, inverted: bool);
}

pub struct DSODisplay;

impl DSODisplay {
    pub fn draw_auto_setup() {
        unsafe { cpp_draw_auto_setup() };
    }

    pub fn draw_auto_setup_step(step: i32) {
        unsafe { cpp_draw_auto_setup_step(step) };
    }

    pub fn draw_fq(fq: i32) {
        unsafe { cpp_draw_fq(fq) };
    }

    pub fn draw_wave_form(count: i32, data: *const u8) {
        unsafe { cpp_draw_wave_form(count, data) };
    }

    pub fn draw_min_max(mn: f32, mx: f32) {
        unsafe { cpp_draw_min_max(mn, mx) };
    }

    pub fn draw_triggered(triggered: bool) {
        unsafe { cpp_draw_triggered(triggered) };
    }

    pub fn cleanup() {
        unsafe { cpp_cleanup() };
    }

    pub fn draw_grid() {
        unsafe { cpp_draw_grid() };
    }

    pub fn draw_stats_background() {
        unsafe { cpp_draw_stats_background() };
    }

    pub fn draw_coupling(text: *const u8, inverted: bool) {
        unsafe { cpp_draw_coupling(text, inverted) };
    }

    pub fn draw_trigger(text: *const u8, inverted: bool) {
        unsafe { cpp_draw_trigger(text, inverted) };
    }

    pub fn draw_volt(text: *const u8, inverted: bool) {
        unsafe { cpp_draw_volt(text, inverted) };
    }

    pub fn print_offset_value(v: f32, inverted: bool) {
        unsafe { cpp_print_offset_value(v, inverted) };
    }

    pub fn draw_voltage_trigger(draw: bool, line: i32) {
        unsafe { cpp_draw_voltage_trigger(draw, line) };
    }

    pub fn print_trigger_value(v: f32, inverted: bool) {
        unsafe { cpp_print_trigger_value(v, inverted) };
    }

    pub fn draw_time(text: *const u8, inverted: bool) {
        unsafe { cpp_draw_time(text, inverted) };
    }

    pub fn draw_arming(text: *const u8, inverted: bool) {
        unsafe { cpp_draw_arming(text, inverted) };
    }
}
