#![allow(non_upper_case_globals)]

#[cfg(feature = "font_2bpp")]
pub mod arimo_regular14pt7b;
#[cfg(feature = "font_2bpp")]
pub mod wareeb9;

#[cfg(not(feature = "font_2bpp"))]
#[path = "arimo_regular14pt7b_1bpp.rs"]
pub mod arimo_regular14pt7b;
#[cfg(not(feature = "font_2bpp"))]
#[path = "wareeb9_1bpp.rs"]
pub mod wareeb9;
