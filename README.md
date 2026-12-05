<picture>
  <img alt="lnDSO150 — DSO 150 / DSO Shell firmware" src="assets/web/front.jpg" width="100%">
</picture>

<h1 align="center">🔬 lnDSO150 — Modern Firmware for the DSO 150 / DSO Shell</h1>

<p align="center">
  <b>Turn a cheap pocket oscilloscope into a fast, open, hackable instrument.</b>
</p>

<blockquote>
  <strong>TL;DR</strong> — Got a DSO 150 / DSO Shell collecting dust? Flash lnDSO150 and it becomes a much snappier scope with grey-scale UI, USB control, and full source.<br>
  lnDSO150 is a from-scratch <strong>rewrite</strong> of the earlier <code>DSO_STM32Duino</code> firmware on top of the <strong>esprit</strong> runtime (formerly lnArduino). It runs on <strong>STM32F103</strong>, <strong>GD32F303</strong>, <strong>GD32VF103</strong> (RISC-V) and <strong>CH32F103</strong>, with an optional <strong>Rust</strong> core for the display/UI/capture pipeline.
</blockquote>

---

## ✨ Features

| Category             | Details                                                                                                             |
| -------------------- | ------------------------------------------------------------------------------------------------------------------- |
| **🖥️ Display**       | 2.4" 8-bit parallel panel, **ST7789 + ILI9341 auto-detected**                                                       |
| **⚡ Fast Core**     | Optimized for **GD32F303** (`M4 @ 96 MHz`) — roughly **2× faster** than an STM32F103                                |
| **🔌 USB**           | USB **CDC** control interface + **DFU** firmware updates (no programmer needed)                                     |
| **🎛️ Controls**      | Buttons + rotary encoder mod (PB14/PB15), trigger up/down, auto-setup (long press **Volt**)                         |
| **📈 Capture**       | Multi timebase (10 µs → 50 ms), voltage ranges (5 mV → 5 V), DC/AC/GND coupling, oversampling for clean slow traces |
| **🎯 Smart Trigger** | Hysteresis-based rising/falling trigger with noise rejection                                                        |
| **🧮 Measurements**  | On-screen frequency/min/max, live FPS counter, square-wave test signal                                              |
| **💾 Persistence**   | Settings + calibration stored in NVM (zero/5 V calibration menus, format/wipe)                                      |
| **🦀 Rust Core**     | Display, UI/control, capture state & menu engine ported to **`no_std` Rust** (`rs/dso`)                             |
| **🐍 PC Tooling**    | Python **USB** client + **PyQt5** GUI to remote-control and grab waveforms/screenshots                              |

---

## 🧩 Supported Hardware

### Probe Hosts (MCUs that run lnDSO150)

| Platform      | Arch          | Clock  | Status              | Notes                                    |
| ------------- | ------------- | ------ | ------------------- | ---------------------------------------- |
| **STM32F103** | ARM Cortex-M3 | 72 MHz | ✅ Stable           | "normal" preset, ≥128 KB flash           |
| **GD32F303**  | ARM Cortex-M4 | 96 MHz | ✅ Stable / fastest | `gd32f3` preset                          |
| **CH32F103**  | ARM Cortex-M3 | 72 MHz | ⚠️ Limited          | Only 64 KB flash → small-footprint build |

> **Display:** both **ST7789** and **ILI9341** panels are supported and auto-detected at boot.

### Supported Units & Clones

| Unit                             | Notes                                                 |
| -------------------------------- | ----------------------------------------------------- |
| **Original DSO 150 / DSO Shell** | With the rotary-encoder mod (recommended)             |
| **FNIRSI clones**                | `fnirsi` preset: 64 KB / no-USB, FNIRSI button layout |

> [!IMPORTANT]
> lnDSO150 targets **modified units** where the rotary encoder is re-wired to **PB14/PB15** (see the [wiki](https://github.com/mean00/lnDSO150/wiki)). On an **unmodified** DSO the encoder will not behave correctly unless you build with `-DUSE_VANILLA_HW=ON`.

---

## 🚀 Getting Started

### 1. Flash the firmware

Build (see [Building](#-building)) or grab a pre-built image for your board.

_Firmware artifacts_ are produced as:

```
lnDSO_<MCU>_<hw>_<step>_<speed>M[_USB]_<toolchain>.elf      # ELF (debug / DFU)
lnDSO_<...>.elf.bin                                         # raw binary
lnDSO_<...>.elf.ck_bin                                      # checksummed image
```

> **Flashing via DFU (USB):** put the scope in DFU mode, then use `dfu_update.sh` as a template:
>
> ```bash
> sudo dfu-util -d 1d50:6021 -s <base>:leave -D <image>.elf
> ```
>
> The USB IDs are **`1d50:6021`** (CDC + DFU composite). The `<base>` offset depends on the bootloader: **`0x08002000`** for the 8 KB-bootloader STM32F1 "big" build, or **`0x08000000`** for builds without a bootloader (e.g. GD32F303).

### 2. Wire up / mod the unit

To get the best experience, add the **rotary-encoder mod** (encoder → PB14/PB15). See the [wiki](https://github.com/mean00/lnDSO150/wiki) for the exact wiring and SWD hookup.

### 3. Use it

Power on, then drive it with the buttons/encoder:

- **Volt** — voltage range (long press = **auto-setup**)
- **Time** — timebase
- **Trigger** — trigger level / edge
- Coupling (**DC / AC / GND**), run/stop, calibration via the settings menu

### 4. Control it from a PC (optional)

The `python_usb_control/` folder contains a **USB CDC** client with a protobuf (nanopb) protocol:

```bash
cd python_usb_control
./runme.sh                         # regenerate protobuf bindings (protoc + nanopb)
python3 py/demo.py                 # headless: handshake, set ranges, read a capture

cd graphical_py_app                # run the GUI from its own folder (relative ui/ + ../py paths)
python3 pyDSO.py                   # PyQt5 GUI: live waveform + menus (needs PyQt5, numpy, opencv)
```

---

## 🔨 Building

This project uses **CMake** with presets for each target platform, and a
devpod/docker **devcontainer** (`.devcontainer/`) for a turnkey toolchain.

### Prerequisites

- CMake ≥ 3.21
- **ARM GCC** toolchain (`arm-none-eabi-gcc`) or **LLVM/Clang**
- **Rust** toolchain + [Corrosion](https://github.com/corrosion-rs/corrosion) (for the Rust core, enabled by default)
- `sccache` (optional, speeds up Rust/C++ rebuilds — see `env.sh`)

### Configure & Build

```bash
# Configure a preset into a per-preset build folder
cmake --preset gd32f3  -S . -B buildgd32f3
cmake --preset normal  -S . -B buildnormal
cmake --preset fnirsi  -S . -B buildfnirsi

# Build
cd buildgd32f3 && make -j$(nproc)
```

> The CI driver does exactly this — `python3 ci_run.py` builds **normal**, **gd32f3** and **fnirsi** and reports firmware sizes.

### Presets

| Preset   | Target                 | Description                                          |
| -------- | ---------------------- | ---------------------------------------------------- |
| `normal` | STM32F103 (M3, 72 MHz) | "Big" flash, USB, full-step rotary                   |
| `gd32f3` | GD32F303 (M4, 96 MHz)  | USB, half-step rotary, fastest build                 |
| `fnirsi` | STM32F103 (M3, 72 MHz) | FNIRSI clones, 64 KB **small footprint**, **no USB** |

> Variants add suffixes to the output name, e.g. `mod`/`vanilla`, `fstep`/`hstep`, `small`, `fnirsi`, `USB`, `CLANG`.
> See `CMakePresets.json`, `mcuSelect.cmake` and the end of `CMakeLists.txt` for the full option set (`USE_GD32F3`, `USE_RP2040`, `USE_RP2350`, `USE_CH32V3x`, `USE_VANILLA_HW`, `USE_RUST`, ...).

---

## 📘 Documentation

Full documentation lives in the **[lnDSO150 Wiki](https://github.com/mean00/lnDSO150/wiki)**:

- 🔧 Hardware setup, rotary/encoder mod & SWD wiring
- 🖥️ Using the USB control interface and Python tools
- 🧪 Calibration, NVM layout and troubleshooting

In-repo design notes:

- [`doc.md`](doc.md) — architecture, boot sequence, main loop, UI state machine, capture & triggering (with Mermaid diagrams)
- [`switch_to_rust.md`](switch_to_rust.md) — Rust migration feasibility, flash/RAM budgets and strategy
- [`coding_rules.md`](coding_rules.md) — coding conventions

---

## 🏗️ Project Architecture

lnDSO150 is organized into cleanly separated domains, running on **FreeRTOS** via **esprit**, with an event-group main loop that sleeps until work arrives.

```mermaid
flowchart TD
    classDef rust fill:#bbdefb,stroke:#0d47a1,stroke-width:2px,color:#0d1b2a
    classDef cpp fill:#e1f5fe,stroke:#0288d1,stroke-width:1.5px,color:#0d1b2a
    classDef hw fill:#eceff1,stroke:#455a64,stroke-width:1.5px,color:#212121
    classDef grp fill:#f8fbff,stroke:#90caf9,stroke-width:1px

    subgraph App ["Application"]
        Loop["Main event loop (dso_mainLoop)"]
        UI["UI / control + menu engine"]
        Disp["Display & GFX (ST7789 / ILI9341)"]
    end

    subgraph Capture ["Capture subsystem"]
        ADC["ADC + DMA (lnDSOAdc)"]
        Trig["Smart trigger (hysteresis)"]
        Freq["Frequency / min-max"]
    end

    subgraph Core ["Runtime & HAL (esprit, FreeRTOS)"]
        HAL["GPIO · ADC · Timers · DMA"]
    end

    Target[["DSO 150 / DSO Shell analog front-end"]]

    Loop --> UI
    Loop --> Disp
    Loop --> Capture
    ADC --> Trig --> Freq
    Capture --> HAL
    Disp --> HAL
    UI --> Disp
    HAL <-->|"ADC · gain · coupling"| Target

    class Loop,UI,Disp,ADC,Trig,Freq rust
    class HAL cpp
    class Target hw
    class App,Capture,Core grp
```

**Legend:** blue = ported to `no_std` Rust (`rs/dso`), light blue = C/C++ (`src/`, `capture/`, esprit HAL), grey = analog front-end hardware.

### Key points

- **Capture pipeline** (`capture/`): configures Timer3/ADC + DMA to stream samples into a ring buffer; a software **hysteresis trigger** rejects noise, then centers the buffer on the trigger point for drawing.
- **Display & GFX** (`src/dso_display.cpp`, `src/ui/dso_gfx.cpp`): draws traces/grid/values with an incremental "erase-only-where-needed" strategy to avoid flicker.
- **Control** (`src/dso_control.cpp`, `src/dso_uiFunctions.cpp`): buttons + rotary encoder → a menu-node state machine (`key` / `redraw` / `incdec` / `next`).
- **Rust core** (`rs/dso` + `rs/dso_wrapper`): `no_std` ports of display, control, capture state, menu engine, etc., wired in through **Corrosion** behind `USE_RUST` (on by default). Rust is used where type-safety pays off; tight DMA/timer ISR code stays in C/C++.
- **Cross-arch HAL**: the same esprit API spans ARM (M3/M4) and RISC-V (GD32VF103), with a shared FreeRTOS port.

---

## 🖼️ Gallery

### Front panel

<p align="center">
  <img src="assets/web/ui.png" alt="DSO 150 ui " width="360">
</p>
<p align="center">
  <img src="assets/web/front.jpg" alt="DSO 150 front panel" width="360">
</p>

### Rotary Mod

<p align="center">
  <img src="assets/web/vf103_pcb.jpg" alt="GD32VF103 PCB" width="360">
</p>

---

## 🤝 Contributing

Contributions, issues, and feature requests are welcome! Please check the
[issues page](https://github.com/mean00/lnDSO150/issues) and follow
[`coding_rules.md`](coding_rules.md).

> [!TIP]
> If you hit flaky behavior, the most likely cause is an **unknown / not-so-compatible STM32F1 clone** — the analog front-end and chip variants differ. Please report the MCU ID from the scope's **Information** menu when filing a bug.

---

## 📄 License

The code written for this project is **MIT** licensed. Some subcomponents carry other licenses — check the individual folders:

- `qfp` (quinapalus) — **GPL v2**
- `rvfp` (RVfplib) — **GPL v3**
- `esprit` / lnArduino and other vendored libraries — see their own license files
