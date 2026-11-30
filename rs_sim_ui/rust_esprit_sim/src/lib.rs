//! Minimal host `rust_esprit` shim for `rs_sim_ui`.

#[path = "../../../esprit/rust/rs_rtos/src/singleton.rs"]
pub mod singleton;
pub use singleton::{ConstSingleton, LateSingleton};

use std::sync::OnceLock;
use std::thread;
use std::time::Duration;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

pub fn time_ms() -> u32 {
    let s = START.get_or_init(Instant::now);
    s.elapsed().as_millis() as u32
}

pub fn delay_ms(ms: u32) {
    thread::sleep(Duration::from_millis(ms as u64));
}
