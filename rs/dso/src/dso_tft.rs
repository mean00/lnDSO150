//! DSO150-specific `Ili9341` instance using `Ili8BitAccess` on Port B/C/A.

use ili9341::ili9341::Ili9341;
use rust_esprit::Pin;

use crate::ili_8bit::Ili8BitAccess;

struct TftCell(core::cell::UnsafeCell<Option<alloc::boxed::Box<Ili9341<'static>>>>);
unsafe impl Sync for TftCell {}

impl TftCell {
    const fn new() -> Self {
        Self(core::cell::UnsafeCell::new(None))
    }

    #[inline(always)]
    fn get_mut(&self) -> &mut Option<alloc::boxed::Box<Ili9341<'static>>> {
        unsafe { &mut *self.0.get() }
    }
}

static RUST_TFT: TftCell = TftCell::new();

pub fn init_rust_tft() {
    // The panel is a 240x320 portrait part, used in landscape => rotation 1
    // gives the 320x240 logical screen the DSO UI draws on (same as the C++
    // `ln8bit9341(240, 320, ...)` + `setRotation(1)`).
    const PORT_B: u32 = 1;
    let access = Ili8BitAccess::new(Pin::PC13, Pin::PC14, Pin::PC15, Pin::PA6, Pin::PB9, PORT_B);
    let mut tft = Ili9341::new(
        240,
        320,
        alloc::boxed::Box::new(access),
        &crate::fonts::wareeb9::waree_bold9pt7b,
        &crate::fonts::arimo_regular14pt7b::Arimo_Bold14pt7b,
        &crate::fonts::arimo_regular14pt7b::Arimo_Bold14pt7b,
    );
    tft.set_rotation(1);
    *RUST_TFT.get_mut() = Some(tft);
}

pub fn with_rust_tft<R>(f: impl FnOnce(&mut Ili9341<'static>) -> R) -> Option<R> {
    RUST_TFT.get_mut().as_deref_mut().map(f)
}

/// # Safety
/// Must be called after `init_rust_tft()`.
#[inline(always)]
pub unsafe fn rust_tft() -> &'static mut Ili9341<'static> {
    unsafe { RUST_TFT.get_mut().as_deref_mut().unwrap_unchecked() }
}
