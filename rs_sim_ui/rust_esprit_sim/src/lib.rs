//! Minimal host `rust_esprit` shim for `rs_sim_ui`.

use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

pub fn time_ms() -> u32 {
    let s = START.get_or_init(Instant::now);
    s.elapsed().as_millis() as u32
}

pub fn delay_ms(_ms: u32) {}
