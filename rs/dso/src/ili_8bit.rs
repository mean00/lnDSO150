//! 8-bit parallel Port B `Ili9341Access` implementation for DSO150.

use core::ptr::write_volatile;
use ili9341::access::Ili9341Access;
use ili9341::ili9341_cmds::{
    FAKE_DELAY_COMMAND, ILI9341_MADCTL, ILI9341_MADCTL_BGR, ILI9341_MADCTL_MV, ILI9341_MADCTL_MX,
    ILI9341_MADCTL_MY, ST7735_CASET, ST7735_RAMWR, ST7735_RASET,
};
use ili9341::ili9341_init_sequence::{DSO_RESET, DSO_WAKEUP};
use rust_esprit::{Pin, delay_ms};

use crate::port_arbiter::PortArbiter;

#[derive(Copy, Clone)]
struct FastPin {
    bop_reg: *mut u32,
    bc_reg: *mut u32,
    mask: u32,
}

impl FastPin {
    fn new(pin: Pin) -> Self {
        rs_gpio_bluepill::set_mode(pin, rs_gpio_bluepill::Mode::Output, 50);
        let raw = pin as u32;
        let port = raw >> 4;
        let bit = raw & 0x0F;
        let base = rs_gpio_bluepill::port_direction_register(port) as usize;
        Self {
            bop_reg: (base + 0x10) as *mut u32,
            bc_reg: (base + 0x14) as *mut u32,
            mask: 1u32 << bit,
        }
    }

    #[inline(always)]
    fn set_high(&self) {
        unsafe { write_volatile(self.bop_reg, self.mask) };
    }

    #[inline(always)]
    fn set_low(&self) {
        unsafe { write_volatile(self.bc_reg, self.mask) };
    }
}

pub struct Ili8BitAccess {
    cs: FastPin,
    rs: FastPin,
    wr: FastPin,
    rd: FastPin,
    reset: FastPin,
    port_b_out: *mut u32,
}

impl Ili8BitAccess {
    pub fn new(cs: Pin, rs: Pin, wr: Pin, rd: Pin, reset: Pin, port_b_out: *mut u32) -> Self {
        let mut s = Self {
            cs: FastPin::new(cs),
            rs: FastPin::new(rs),
            wr: FastPin::new(wr),
            rd: FastPin::new(rd),
            reset: FastPin::new(reset),
            port_b_out,
        };
        s.cs.set_high();
        s.rs.set_high();
        s.wr.set_high();
        s.rd.set_high();
        s.reset.set_low();
        delay_ms(10);
        s.reset.set_high();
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
        self.wr.set_low();
        self.wr.set_high();
    }

    #[inline(always)]
    fn write_cmd(&mut self, cmd: u8) {
        self.rs.set_low();
        self.write_bus(cmd);
        self.rs.set_high();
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
        self.cs.set_low();
    }

    fn data_end(&mut self) {
        self.cs.set_high();
        PortArbiter::end_lcd();
    }
}

// End of generic Ili8BitAccess driver.
