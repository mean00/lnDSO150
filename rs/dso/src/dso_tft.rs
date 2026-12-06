//! DSO150-specific `Ili9341` singleton using `Ili8BitAccess` on Port B/C/A.
//!
//! # Singleton Pattern & Rationale
//!
//! `Ili9341` is owned exclusively by [`TFT`] (`LateSingleton<Box<Ili9341<'static>>>`)
//! rather than exposed as a raw `&'static mut` reference:
//! - **Zero extra RAM**: `Option<Box<Ili9341>>` uses `Box`'s null-pointer niche
//!   (4 bytes in `.bss`, no 80-byte FreeRTOS `StaticQueue_t`).
//! - **Explicit boot order**: [`init_rust_tft`] is called after `PortArbiter::init(1)`
//!   and before `DsoControl::init(...)` (see `coding_rules.md` §4).
//! - **No aliasing UB**: callers borrow the panel only for the duration of a
//!   [`with_tft`] closure (`&mut Ili9341`), so `DSODisplay`, `DsoGfx`, and
//!   `MenuEngine` never hold competing `&'static mut` references.
//! - **Composability**: multi-step drawing routines should acquire `with_tft`
//!   once and pass `tft: &mut Ili9341<'_>` to internal `*_on` helpers instead of
//!   nesting `with_tft` calls.

use alloc::boxed::Box;
use ili9341::ili9341::Ili9341;
use rust_esprit::{LateSingleton, Pin};

use crate::ili_8bit::Ili8BitAccess;

static TFT: LateSingleton<Box<Ili9341<'static>>> = LateSingleton::empty();

pub fn init_rust_tft() {
    // The panel is a 240x320 portrait part, used in landscape => rotation 1
    // gives the 320x240 logical screen the DSO UI draws on (same as the C++
    // `ln8bit9341(240, 320, ...)` + `setRotation(1)`).
    const PORT_B: u32 = 1;
    let access = Ili8BitAccess::new(Pin::PC13, Pin::PC14, Pin::PC15, Pin::PA6, Pin::PB9, PORT_B);
    let mut tft = Ili9341::new(
        240,
        320,
        Box::new(access),
        &crate::fonts::wareeb9::waree_bold9pt7b,
        &crate::fonts::arimo_regular14pt7b::Arimo_Bold11pt7b,
        &crate::fonts::arimo_regular14pt7b::Arimo_Bold11pt7b,
    );
    tft.set_rotation(1);
    TFT.init(tft);
}

/// Borrows the initialized `Ili9341` panel for the duration of `f`.
///
/// Panics if called before [`init_rust_tft`] or re-entrantly (in debug builds).
#[inline(always)]
pub fn with_tft<R>(f: impl FnOnce(&mut Ili9341<'static>) -> R) -> R {
    TFT.with(|boxed| f(boxed))
}

/// Borrows the `Ili9341` panel if initialized, or returns `None`.
#[inline(always)]
pub fn try_with_tft<R>(f: impl FnOnce(&mut Ili9341<'static>) -> R) -> Option<R> {
    TFT.try_with(|boxed| f(boxed))
}
