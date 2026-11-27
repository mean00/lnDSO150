# Rust Coding Rules for `lnDSO150`

Rules for all Rust code in `rs/dso`, `rs/dso_wrapper`, `rs_sim_ui`, and supporting `esprit` / `ili9341` Rust crates.

## 1. Idiomatic Rust APIs (No C-isms Inside Rust)

- **Strings**: Use `&str` / `&'static str` across all Rust modules. Never pass or return `*const u8` or `c"..."` literals in internal Rust APIs (e.g., `button_name`, `coupling_as_text`). Keep `*const u8` and `CStr::from_ptr` strictly at `extern "C"` FFI boundaries.
- **Buffers**: Use slices (`&[u8]`, `&mut [u16]`, `&[f32]`) instead of `(count, *const T)` pointer-and-length pairs.
- **Types & Enums**: Use strongly typed `enum`s (`DsoButton`, `DsoCoupling`, `TimeBase`, `VoltageRange`, `TriggerMode`) and `Option<T>` / `Result<T, E>` instead of sentinel integers or null pointers.

## 2. Fix Root Causes — Never Paper Over Bugs

- **No ad-hoc synchronization workarounds**: Never replace FreeRTOS primitives (`BinarySemaphore`, `EventGroup`, `Mutex`) with `AtomicBool` spinlocks or `AtomicU32` bitmasks to hide an initialization or address-stability bug.
- **No bypassed invariants**: Never comment out or bypass checks (such as `Ili9341::check_font()`) to mask ABI or data-layout mismatches—fix the generator or struct layout instead.
- **No hardcoded board pins in generic drivers**: Keep generic drivers (e.g. `ili_8bit.rs`) parameterized over `Pin` / port arguments; bind DSO150-specific pins (`PC13..PC15`, `PA6`, `PB9`, `PA7`, `PB12`, `PA5`, `PB3..PB7`, `PB14..PB15`) only in board/app modules (`dso_tft.rs`, `dso_control.rs`, `main_loop.rs`).

## 3. RTOS Primitives & Static Storage (`rs_rtos` / `rust_esprit`)

- **Pinned static storage**: FreeRTOS `StaticSemaphore_t` and `StaticTask_t` store self-referential pointers; moving them by value (e.g. inside `Option::Some(...)` or `OnceLock`) invalidates their address and panics on `take()`. Always use `BinarySemaphoreStorage` + `BinarySemaphore::new_static(&STORAGE, ...)` and `TaskStorage<N>::spawn(...)` for static RTOS objects.
- **EventGroup ownership**: Call `EventGroup::take_ownership()` on the task that waits on the event group.
- **ISR-to-task communication**: Keep ISRs minimal (`rotary_exti_cb`, DMA callbacks); communicate with tasks via `Atomic*` or FreeRTOS `*FromISR` / `EventGroup` primitives.
- **EXTI NVIC enable**: `rs_exti_bluepill::sys_init()` intentionally leaves EXTI NVIC vectors disabled; `rs_exti_bluepill::enable_interrupt(pin)` owns enabling both the EXTI line mask and its NVIC/PFIC IRQ.

## 4. Hardware Driver & Port B Arbitration Rules

- **Reuse `esprit` HAL crates**: Prefer `rs_gpio_bluepill`, `rs_adc_bluepill`, `rs_dma_bluepill`, `rs_timer_bluepill`, `rs_exti_bluepill`, and `rust_esprit` over raw MMIO register pokes whenever a HAL driver exists.
- **Initialization order**:
  1. `PortArbiter::init(1)` (Port B)
  2. `init_rust_tft()` (configures LCD control/reset pins `PC13..15`, `PA6`, `PB9` and panel)
  3. `TestSignal::init(Pin::PA7, Pin::PB12)`
  4. `DsoControl::init(...)` (saves LCD Port B `CTL0/CTL1/OCTL`, sets `PB3..PB7` to `InputPullup`, records them in `PortArbiter`, restores LCD Port B state)
  5. `DsoControl::setup()` (attaches `PB14`/`PB15` EXTI and spawns the 10 ms `"Control"` task)
- **Port B bus sharing (`PortArbiter` & `Ili8BitAccess`)**:
  - LCD writes to `PB0..PB7` must use a **single store** to `GPIOB_BOP` (`set | (!set & 0xFF) << 16`)—never read-modify-write `OCTL`, so `PB9` (`LCD_RESET`), `PB12` (`AMPSEL`), and `PB14/PB15` (rotary) are never disturbed.
  - `Ili8BitAccess` tracks `bus_begin()` / `bus_end()` nesting `depth` because `PortArbiter`'s `BinarySemaphore` is non-recursive and `RAMWR` (`0x2C`) must only be issued on the outermost `data_begin()`.
  - `PortArbiter::begin_input()` / `end_input()` must preserve `PB9..PB15` (`CTL1` upper nibbles and `OCTL` bits `9..15`) and allow internal pull-ups on `PB3..PB7` to settle before reading `ISTAT`.

## 5. Assets & Fonts

- **Native Rust fonts**: Generate `PFXfont` assets with `flatconvert-rs -r` (`assets/Fonts/updateFont_rs.sh` and `updateFont_small_rs.sh`). Do not cast C++ `GFXfont` pointers into Rust `PFXfont` references.

## 6. `no_std`, Memory, and Concurrency

- Target crates (`dso`, `dso_wrapper`) are `#![no_std]` with `alloc` backed by FreeRTOS heap; avoid heap allocations inside ISRs and tight rendering/polling loops (use stack buffers `[u8; 24]` / `[u16; N]` or static buffers).
- Prefer `Atomic*` types over `static mut` for shared flags, counters, and state machines accessed across tasks or ISRs.

## 7. Build & Workflow Discipline

- Verify firmware changes by building `buildgd32f3` (`make -C buildgd32f3 -j$(nproc)`) with **zero warnings** in `dso`.
- Verify simulator changes with `cargo check --manifest-path rs_sim_ui/Cargo.toml --offline`.
- Never run `git commit` without explicit user confirmation.

## 8. Avoid magic number

Check if it already exists in esprit or elsewhere, create them if not

## 9. Avoid unsafe *

Create wrapper if needed that returns &mut from *mut
