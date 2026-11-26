//! 8-bit parallel Port B `Ili9341Access` implementation for DSO150.

use core::ptr::write_volatile;
use ili9341::access::Ili9341Access;
use ili9341::ili9341_cmds::{
    FAKE_DELAY_COMMAND, ILI9341_MADCTL, ILI9341_MADCTL_BGR, ILI9341_MADCTL_MV, ILI9341_MADCTL_MX,
    ILI9341_MADCTL_MY, ST7735_CASET, ST7735_RAMWR, ST7735_RASET,
};
use ili9341::ili9341_init_sequence::{DSO_RESET, DSO_WAKEUP};
use rust_esprit::{Gpio, Pin, delay_ms};

use crate::port_arbiter::PortArbiter;

pub struct Ili8BitAccess {
    cs: Pin,
    rs: Pin,
    wr: Pin,
    rd: Pin,
    reset: Pin,
    port_b_out: *mut u32,
}

impl Ili8BitAccess {
    pub fn new(cs: Pin, rs: Pin, wr: Pin, rd: Pin, reset: Pin, port_b_out: *mut u32) -> Self {
        let mut s = Self {
            cs,
            rs,
            wr,
            rd,
            reset,
            port_b_out,
        };
        rs_gpio_bluepill::set_mode(s.cs, rs_gpio_bluepill::Mode::Output, 50);
        rs_gpio_bluepill::set_mode(s.rs, rs_gpio_bluepill::Mode::Output, 50);
        rs_gpio_bluepill::set_mode(s.wr, rs_gpio_bluepill::Mode::Output, 50);
        rs_gpio_bluepill::set_mode(s.rd, rs_gpio_bluepill::Mode::Output, 50);
        rs_gpio_bluepill::set_mode(s.reset, rs_gpio_bluepill::Mode::Output, 50);
        let _ = Gpio::write(&mut s.cs, true);
        let _ = Gpio::write(&mut s.rs, true);
        let _ = Gpio::write(&mut s.wr, true);
        let _ = Gpio::write(&mut s.rd, true);
        let _ = Gpio::write(&mut s.reset, false);
        delay_ms(10);
        let _ = Gpio::write(&mut s.reset, true);
        delay_ms(10);
        s.send_init_sequence(DSO_RESET);
        s.send_init_sequence(DSO_WAKEUP);
        s
    }

    fn send_init_sequence(&mut self, seq: &[u8]) {
        let mut i = 0;
        self.data_begin();
        while i < seq.len() {
            let cmd = seq[i];
            i += 1;
            if cmd == 0 {
                break;
            }
            if cmd == FAKE_DELAY_COMMAND {
                if i < seq.len() {
                    delay_ms(seq[i] as u32);
                    i += 1;
                }
                continue;
            }
            self.write_cmd(cmd);
            if i >= seq.len() {
                break;
            }
            let argc = seq[i] as usize;
            i += 1;
            for _ in 0..argc {
                if i < seq.len() {
                    self.write_bus(seq[i]);
                    i += 1;
                }
            }
        }
        self.data_end();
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
            0 => ILI9341_MADCTL_MX | ILI9341_MADCTL_BGR,
            1 => ILI9341_MADCTL_MV | ILI9341_MADCTL_BGR,
            2 => ILI9341_MADCTL_MY | ILI9341_MADCTL_BGR,
            _ => ILI9341_MADCTL_MY | ILI9341_MADCTL_MX | ILI9341_MADCTL_MV | ILI9341_MADCTL_BGR,
        };
        self.data_begin();
        self.write_cmd(ILI9341_MADCTL);
        self.write_bus(madctl);
        self.data_end();
    }

    fn set_address(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let x1 = x + w - 1;
        let y1 = y + h - 1;
        self.write_cmd(ST7735_CASET);
        self.send_word(x as u16);
        self.send_word(x1 as u16);
        self.write_cmd(ST7735_RASET);
        self.send_word(y as u16);
        self.send_word(y1 as u16);
        self.write_cmd(ST7735_RAMWR);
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
    let port_b_out = rs_gpio_bluepill::port_out_register(1);
    let access = Ili8BitAccess::new(Pin::PC13, Pin::PC14, Pin::PC15, Pin::PA6, Pin::PB9, port_b_out);
    let mut tft = Ili9341::new(
        320,
        240,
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

#[unsafe(no_mangle)]
pub extern "C" fn rs_init_rust_tft() {
    init_rust_tft();
}
