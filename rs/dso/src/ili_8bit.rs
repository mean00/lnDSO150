//! 8-bit parallel Port B `Ili9341Access` implementation for DSO150.
//!
//! This is the Rust transposition of `ili_ln8bits.cpp` (the C++ driver that
//! is known to work on this hardware), and it must obey the same protocol:
//!
//!  * the data byte and its complement go out in **one** store to the port B
//!    `BOP` register (the C++ `WR_DATA8()` macro): bits 7..0 set the bus,
//!    bits 23..16 clear it. No read-modify-write, so the other port B users
//!    (PB9 = LCD reset, PB12/PB13, encoder on PB14/PB15) are never touched,
//!  * every command/data transfer is bracketed by `CS` low/high **and** by the
//!    port B arbiter lock (`DSO_portBArbitrer`), so nothing else can steal the
//!    bus in the middle of a transfer,
//!  * `set_address()` is self contained (it asserts CS around CASET/RASET, like
//!    `ln8bit9341::setAddress()`), while `data_begin()` re-issues
//!    `MEMORYWRITE` (0x2C) like `ln8bit9341::dataBegin()`. The generic
//!    `Ili9341` layer *also* wraps `flood_words()` in a `data_begin()`/
//!    `data_end()` pair (the C++ layer does the same), hence both must be
//!    nestable -- see `bus_begin()`/`bus_end()` below. The arbiter semaphore
//!    is a binary (max count 1) semaphore: a nested `take()` would block the
//!    task forever, which is what used to happen here.

use core::ptr::write_volatile;
use core::sync::atomic::{AtomicU8, Ordering};
use ili9341::access::Ili9341Access;
use ili9341::ili9341_cmds::{
    FAKE_DELAY_COMMAND, ILI9341_MADCTL, ILI9341_MADCTL_BGR, ILI9341_MADCTL_MV,
    ILI9341_MADCTL_MX, ILI9341_MADCTL_MY, ILI9341_MADCTL_RGB, ST7735_CASET, ST7735_RAMWR,
    ST7735_RASET,
};
use ili9341::ili9341_init_sequence::{DSO_RESET, DSO_WAKEUP};
use rust_esprit::{Pin, delay_ms, delay_us};

use crate::port_arbiter::PortArbiter;

const GPIO_CTL0_INPUT_PULL: u32 = 0x8888_8888;
const GPIO_CTL0_OUTPUT_50MHZ: u32 = 0x3333_3333;
const LCD_REG_ID123: u8 = 0x04;
const LCD_REG_ID4: u8 = 0xD3;
const CHIP_ID_ILI9341: u16 = 0x9341;
const CHIP_ID_ST7789_RAW: u16 = 0x8552;
const CHIP_ID_ST7789: u16 = 0x7789;

#[repr(u8)]
#[derive(Copy, Clone, PartialEq, Eq)]
enum LcdChip {
    Unknown = 0,
    Ili9341 = 1,
    St7789 = 2,
}

impl LcdChip {
    const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Ili9341,
            2 => Self::St7789,
            _ => Self::Unknown,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Ili9341 => "ILI9341",
            Self::St7789 => "ST7789",
            Self::Unknown => "?????",
        }
    }

    const fn chip_id(self) -> u16 {
        match self {
            Self::Ili9341 => CHIP_ID_ILI9341,
            Self::St7789 => CHIP_ID_ST7789,
            Self::Unknown => 0,
        }
    }
}

static LCD_CHIP: AtomicU8 = AtomicU8::new(LcdChip::Unknown as u8);

pub fn lcd_screen_id() -> &'static str {
    LcdChip::from_u8(LCD_CHIP.load(Ordering::Relaxed)).as_str()
}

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
    port_b: u32,
    /// Port B bit operate register: one store writes the 8 data lines.
    bop: *mut u32,
    /// `data_begin()`/`data_end()` nesting depth, see module doc.
    depth: u32,
    chip: LcdChip,
}

impl Ili8BitAccess {
    pub fn new(cs: Pin, rs: Pin, wr: Pin, rd: Pin, reset: Pin, port_b: u32) -> Self {
        let base = rs_gpio_bluepill::port_direction_register(port_b) as usize;
        let mut s = Self {
            cs: FastPin::new(cs),
            rs: FastPin::new(rs),
            wr: FastPin::new(wr),
            rd: FastPin::new(rd),
            reset: FastPin::new(reset),
            port_b,
            bop: (base + 0x10) as *mut u32,
            depth: 0,
            chip: LcdChip::Unknown,
        };
        s.cs.set_high();
        s.rs.set_high();
        s.wr.set_high();
        s.rd.set_high();
        s.reset.set_low();
        delay_ms(10);
        s.reset.set_high();
        delay_ms(50);
        let chip = s.detect_chip();
        s.chip = chip;
        LCD_CHIP.store(chip as u8, Ordering::Release);
        s.send_init_sequence(DSO_RESET);
        s.send_init_sequence(DSO_WAKEUP);
        s
    }

    fn read8(&self) -> u8 {
        self.rd.set_low();
        delay_us(10);
        let val = (rs_gpio_bluepill::read_port(self.port_b) & 0xFF) as u8;
        delay_us(10);
        self.rd.set_high();
        delay_us(10);
        val
    }

    fn read_register32(&mut self, reg: u8) -> u32 {
        let ctl0 = rs_gpio_bluepill::port_direction_register(self.port_b);
        self.bus_begin();
        unsafe { write_volatile(ctl0, GPIO_CTL0_OUTPUT_50MHZ) };
        self.rs.set_low();
        self.write_bus(0);
        self.write_bus(reg);
        // Switch PB0..PB7 to input pull-down (clear ODR bits 0..7 via BOP[23:16]).
        unsafe {
            write_volatile(self.bop, 0x00FF_0000);
            write_volatile(ctl0, GPIO_CTL0_INPUT_PULL);
        }
        self.rs.set_high();
        delay_us(50);
        let mut v = 0u32;
        for _ in 0..4 {
            v = (v << 8) | (self.read8() as u32);
        }
        unsafe { write_volatile(ctl0, GPIO_CTL0_OUTPUT_50MHZ) };
        self.bus_end();
        v
    }

    fn detect_chip(&mut self) -> LcdChip {
        let d3 = (self.read_register32(LCD_REG_ID4) & 0xFFFF) as u16;
        if d3 == CHIP_ID_ILI9341 {
            return LcdChip::Ili9341;
        }
        let r04 = (self.read_register32(LCD_REG_ID123) & 0xFFFF) as u16;
        if r04 == CHIP_ID_ST7789_RAW {
            return LcdChip::St7789;
        }
        LcdChip::Unknown
    }

    fn send_init_sequence(&mut self, seq: &[u8]) {
        let mut i = 0;
        self.bus_begin();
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
        self.bus_end();
    }

    /// Assert the port B arbiter lock and CS.
    ///
    /// Nestable on purpose: the generic `Ili9341` layer calls `data_begin()`
    /// around `flood_words()`, which itself calls `data_begin()`. The arbiter
    /// semaphore is a binary semaphore, so a second, nested `take()` would
    /// block this task forever - the lock/CS pair is therefore only touched by
    /// the outermost caller.
    #[inline(always)]
    fn bus_begin(&mut self) {
        if self.depth == 0 {
            PortArbiter::begin_lcd();
            self.cs.set_low();
        }
        self.depth += 1;
    }

    /// Release CS and the arbiter lock, for the outermost caller only.
    #[inline(always)]
    fn bus_end(&mut self) {
        if self.depth == 0 {
            return;
        }
        self.depth -= 1;
        if self.depth == 0 {
            self.rs.set_high();
            self.cs.set_high();
            PortArbiter::end_lcd();
        }
    }

    /// Push one byte on the 8 bit data bus and strobe WR.
    ///
    /// The byte and its complement are written in a single store to `BOP` (set
    /// in bits 7..0, reset in bits 23..16), exactly like the C++ `WR_DATA8()`
    /// macro. This makes all 8 data lines change at once and leaves the other
    /// port B pins alone.
    #[inline(always)]
    fn write_bus(&mut self, b: u8) {
        let set = b as u32;
        let clear = (!set & 0xFF) << 16;
        unsafe { write_volatile(self.bop, set | clear) };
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
    fn get_chip_id(&mut self) -> u16 {
        self.chip.chip_id()
    }

    fn send_byte(&mut self, b: u8) {
        self.write_bus(b);
    }

    fn send_word(&mut self, w: u16) {
        self.write_bus((w >> 8) as u8);
        self.write_bus((w & 0xFF) as u8);
    }

    fn update_hw_rotation(&mut self, rotation: usize) {
        // Orientation matches `ln8bit9341::updateHwRotation()` for both 0x9341
        // and 0x7789. For colour order, Rust uses standard RGB565 constants
        // everywhere (`0xF800` = red):
        // - DSO150 ILI9341 panels are wired BGR -> set `MADCTL_BGR` so the
        //   controller swaps R/B in hardware.
        // - DSO150 ST7789 panels are wired RGB (C++ swapped R/B in software
        //   via `colorMap()` while sending `MADCTL_RGB`) -> set `MADCTL_RGB`
        //   so standard RGB565 colours (including `send_column` waveforms) need
        //   no software swap.
        let madctl = match self.chip {
            LcdChip::St7789 => {
                let orient = match rotation & 3 {
                    1 => ILI9341_MADCTL_MY | ILI9341_MADCTL_MV,
                    2 => 0,
                    3 => ILI9341_MADCTL_MX | ILI9341_MADCTL_MV,
                    _ => ILI9341_MADCTL_MX | ILI9341_MADCTL_MY,
                };
                orient | ILI9341_MADCTL_RGB
            }
            LcdChip::Ili9341 | LcdChip::Unknown => {
                let orient = match rotation & 3 {
                    1 => ILI9341_MADCTL_MX | ILI9341_MADCTL_MY | ILI9341_MADCTL_MV,
                    2 => ILI9341_MADCTL_MX,
                    3 => ILI9341_MADCTL_MV,
                    _ => ILI9341_MADCTL_MY,
                };
                orient | ILI9341_MADCTL_BGR
            }
        };
        self.bus_begin();
        self.write_cmd(ILI9341_MADCTL);
        self.write_bus(madctl);
        self.bus_end();
    }

    /// Send CASET/RASET. Self contained (CS asserted) like the C++
    /// `ln8bit9341::setAddress()`; RAMWR is *not* sent here, `data_begin()`
    /// does it, exactly like the C++ driver.
    fn set_address(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let x1 = x + w - 1;
        let y1 = y + h - 1;
        self.bus_begin();
        self.write_cmd(ST7735_CASET);
        self.send_word(x as u16);
        self.send_word(x1 as u16);
        self.write_cmd(ST7735_RASET);
        self.send_word(y as u16);
        self.send_word(y1 as u16);
        self.bus_end();
    }

    fn data_begin(&mut self) {
        let first = self.depth == 0;
        self.bus_begin();
        if first {
            // ln8bit9341::dataBegin(): issue MEMORYWRITE (0x2C) only on the
            // outermost begin so nested flood_words() calls do not reset the
            // ILI9341 GRAM write cursor back to (x0, y0).
            self.write_cmd(ST7735_RAMWR);
        }
    }

    fn data_end(&mut self) {
        self.bus_end();
    }

    fn bus_session_begin(&mut self) {
        self.bus_begin();
    }

    fn bus_session_end(&mut self) {
        self.bus_end();
    }

    fn send_column(&mut self, x: usize, y: usize, colors: &[u16]) {
        if colors.is_empty() {
            return;
        }
        let x0 = x as u16;
        let y0 = y as u16;
        let y1 = (y + colors.len() - 1) as u16;
        self.bus_begin();
        self.write_cmd(ST7735_CASET);
        self.send_word(x0);
        self.send_word(x0);
        self.write_cmd(ST7735_RASET);
        self.send_word(y0);
        self.send_word(y1);
        self.write_cmd(ST7735_RAMWR);
        for &w in colors {
            self.send_word(w);
        }
        self.bus_end();
    }
}

// End of generic Ili8BitAccess driver.
