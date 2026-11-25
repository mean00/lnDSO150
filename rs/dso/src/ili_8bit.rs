//! 8-bit parallel Port B `Ili9341Access` implementation for DSO150.

use core::ptr::write_volatile;
use ili9341::access::Ili9341Access;
use rust_esprit::{Gpio, Pin};

use crate::port_arbiter::PortArbiter;

const ILI9341_CASET: u8 = 0x2A;
const ILI9341_PASET: u8 = 0x2B;
const ILI9341_RAMWR: u8 = 0x2C;
const ILI9341_MADCTL: u8 = 0x36;

pub struct Ili8BitAccess {
    cs: Pin,
    rs: Pin,
    wr: Pin,
    port_b_out: *mut u32,
}

impl Ili8BitAccess {
    pub fn new(cs: Pin, rs: Pin, wr: Pin, port_b_out: *mut u32) -> Self {
        Self {
            cs,
            rs,
            wr,
            port_b_out,
        }
    }

    #[inline(always)]
    fn write_bus(&mut self, b: u8) {
        unsafe {
            let cur = core::ptr::read_volatile(self.port_b_out);
            write_volatile(self.port_b_out, (cur & !0xFF) | (b as u32));
        }
        let _ = Gpio::write(&mut self.wr, false);
        let _ = Gpio::write(&mut self.wr, true);
    }

    #[inline(always)]
    fn write_cmd(&mut self, cmd: u8) {
        let _ = Gpio::write(&mut self.rs, false);
        self.write_bus(cmd);
        let _ = Gpio::write(&mut self.rs, true);
    }
}

impl Ili9341Access for Ili8BitAccess {
    fn send_byte(&mut self, b: u8) {
        self.write_bus(b);
    }

    fn send_word(&mut self, w: u16) {
        self.write_bus((w >> 8) as u8);
        self.write_bus((w & 0xFF) as u8);
    }

    fn update_hw_rotation(&mut self, rotation: usize) {
        let madctl = match rotation & 3 {
            0 => 0x48,
            1 => 0x28,
            2 => 0x88,
            _ => 0xE8,
        };
        self.data_begin();
        self.write_cmd(ILI9341_MADCTL);
        self.write_bus(madctl);
        self.data_end();
    }

    fn set_address(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let x1 = x + w - 1;
        let y1 = y + h - 1;
        self.write_cmd(ILI9341_CASET);
        self.send_word(x as u16);
        self.send_word(x1 as u16);
        self.write_cmd(ILI9341_PASET);
        self.send_word(y as u16);
        self.send_word(y1 as u16);
        self.write_cmd(ILI9341_RAMWR);
    }

    fn data_begin(&mut self) {
        PortArbiter::begin_lcd();
        let _ = Gpio::write(&mut self.cs, false);
    }

    fn data_end(&mut self) {
        let _ = Gpio::write(&mut self.cs, true);
        PortArbiter::end_lcd();
    }
}

use ili9341::ili9341::Ili9341;

unsafe extern "C" {
    #[link_name = "_Z22lnGetGpioValueRegisteri"]
    fn ln_get_gpio_value_register(port: i32) -> *mut u32;
}

static mut RUST_TFT: Option<Ili9341<Ili8BitAccess>> = None;

pub fn init_rust_tft() {
    let port_b_out = unsafe { ln_get_gpio_value_register(1) };
    let access = Ili8BitAccess::new(Pin::PC13, Pin::PC14, Pin::PC15, port_b_out);
    let mut tft = Ili9341::new(access, 320, 240);
    tft.set_rotation(1);
    unsafe {
        *(&raw mut RUST_TFT) = Some(tft);
    }
}

pub fn with_rust_tft<R>(f: impl FnOnce(&mut Ili9341<Ili8BitAccess>) -> R) -> Option<R> {
    unsafe { (*(&raw mut RUST_TFT)).as_mut().map(f) }
}

#[unsafe(no_mangle)]
pub extern "C" fn rs_init_rust_tft() {
    init_rust_tft();
}
