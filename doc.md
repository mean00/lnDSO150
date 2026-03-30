# DSO150 Firmware Architecture and Flow

This document outlines the architecture, data flow, and UI interaction mechanics for the modular DSO firmware. 

## Architectural Overview

The application is structured into clearly separated domains:
1. **Display & GFX (`dso_display`, `dso_gfx`):** Manages the physical screen (ILI9341 or ST7789 via `/externals/simplerILI9341/`) and draws UI components (traces, grids, values).
2. **Control interface (`dso_control`, `dso_uiFunctions`):** Deals with the hardware inputs (buttons and rotary encoder) and maps physical events to logical UI actions.
3. **Capture system (`dso_capture*`):** Handles the ADC reading, triggering conditions, timebase configuration, and memory scaling.
4. **Events loop (`dso_mainLoop`):** Ties everything together using an RTOS-like event group (`lnFastEventGroup`) to dispatch tasks to appropriate handlers without blocking.

---

## 1. System Initialization and Boot Sequence

The entry point of the application is found in `src/main.cpp`. The `setup()` function boots up all hardware systems in a defined order because some systems depend on others natively.

```mermaid
sequenceDiagram
    participant Main
    participant Display
    participant InputControl
    participant CaptureEngine
    participant NVM

    Main->>Display: Init SPI & Screen (ln8bit9341)
    Main->>Display: Init Fonts
    Main->>Display: Draw Splash Screen
    
    Main->>InputControl: Init Buttons & Rotary (DSOControl)
    Main->>CaptureEngine: Init Test Signal (DSO_testSignal)
    Main->>CaptureEngine: Initialise ADC capture pin
    Main->>NVM: Read flash/config
    
    Note over Main,NVM: Ready for Main Loop
```

---

## 2. Main Executive Loop (`dso_mainLoop.cpp`)

To maintain UI responsiveness while actively sampling data from the ADC, the system uses an event loop structure (`lnFastEventGroup`). The processor goes to sleep yielding to other tasks and wakes up only when an event flag is raised.

```mermaid
flowchart TD
    Start[start mainLoop] --> load[Load Settings & Calibration]
    load --> Redraw[Redraw Screen Grid]
    Redraw --> RunMode[Arm Capture Engine]
    
    RunMode --> loopHook
    
    loopHook[[Wait for Events]]
    
    loopHook -->|Wait| Sleep[xDelay / Idle]
    Sleep --> loopHook
    
    loopHook -->|DSO_EVT_UI| UI[Process UI Event]
    UI --> loopHook
    
    loopHook -->|DSO_EVT_CAPTURE| DSP[Show Capture & Draw Trace]
    DSP --> loopHook
    
    loopHook -->|DSO_EVT_COUPLING| CPL[Set Hardware Coupling]
    CPL --> loopHook
    
    loopHook -->|DSO_EVT_USB| USB[Process USB Comm]
    USB --> loopHook
```

> [!NOTE]
> The capture subsystem runs asynchronously. Whenever a memory buffer of 240 samples is collected and trigger conditions are met, `CaptureCb()` is called, which posts `DSO_EVT_CAPTURE` back to the event loop.

---

## 3. UI Function Map and Interactions

The rotary encoder and context buttons are processed in `dso_uiFunctions.cpp`. The firmware maps each physical UI selection into an active `UI_eventCallbacks` state machine element.

### Menu Node Structure

Each UI contextual state handles three distinct properties:
- `myKey`: What key activates this.
- `redraw`: Function pointer to update the screen for *this* state.
- `incdec`: Rotary behavior (e.g. increase voltage scale) for *this* state.
- `next`: For cascading sub-menus (e.g., clicking Trigger Button flips between Mode and Level).

### UI Interaction State Machine

```mermaid
stateDiagram-v2
    direction LR

    [*] --> Idle

    state Idle {
        IdleState: Waiting for Input
    }
    
    state TopMenus {
        VoltMenu: Voltage Range
        TimeMenu: Time Base
        TriggerMenu: Trigger Type
        ArmMenu: Run/Single
    }
    
    state DeepMenus {
        VoltOffset: V Offset
        TriggerVal: Trigger Level
    }

    Idle --> VoltMenu : Press Volt Button
    VoltMenu --> VoltOffset : Press Volt Button
    VoltOffset --> VoltMenu : Press Volt Button

    Idle --> TriggerMenu : Press Trigger Btn
    TriggerMenu --> TriggerVal : Press Trigger Btn
    TriggerVal --> TriggerMenu : Press Trigger Btn
    
    Idle --> TimeMenu : Press Time Btn
    Idle --> ArmMenu : Press OK Btn

    TimeMenu --> Idle : Action outside menu
```

### Flow of a Rotary Event (e.g. adjust Time Base)

1. User rotates the encoder.
2. Main loop awakens from `DSO_EVT_UI`.
3. Calls `ui::processUiEvent()`.
4. Checks `control->getRotaryValue()` giving `+1` or `-1`.
5. Redirects to `currentMenu->incdec(1)`.
6. (`time_incdec` is executed): Modifies Capture timebase mode natively (`DSOCapture::setTimeBase`).
7. `currentMenu->redraw(true)` is fired to repaint the active green highlight on screen with the new setting text.

---

## 4. Render Flow for Traces 

When the `DSO_EVT_CAPTURE` event arrives, the processor performs rendering inside `dso_show_capture.cpp`.

```mermaid
flowchart TD
    evt[DSO_EVT_CAPTURE Raised] --> clean[Clean previous trace area]
    clean --> fetch[Fetch ADC buffer]
    fetch --> math[Calculate Screen Y coordinates]
    math --> draw[Draw new Polyline]
    draw --> trigger[Update trigger pointer icon]
    trigger --> done[Wait for next capture]
```

> [!TIP]
> The application uses an aggressive erase strategy to eliminate flicker. Parts of the grid are rewritten *only where necessary* by calculating the differences between successive captures.

---

## 5. Capture Subsystem

The capture engine is the absolute core of the oscilloscope processing. Located in `capture/dso_capture.cpp`, it interfaces directly with the hardware ADC and hardware-timers via `lnDSOAdc`, employing Direct Memory Access (DMA) to stream raw samples into a ring buffer.

### Component Roles
- **`dso_capture.cpp/h`**: The low-level operational logic bridging between logical features (Timebase, Volt/Div) and hardware metrics (ADC Sample Rates, Mults/Offsets). This file sets up the `internalAdcBuffer` (1024 array map) and processes voltage scaling equations.
- **`dso_captureState.cpp/h`**: High-level system-state logic. Manages actions like `toggleState()` (Play/Pause capture) and routes the Arming constraints (Multiple Continuous Mode vs Single Capture Mode).
- **`lnDSOAdc`**: Hardware peripheral abstraction. Handles configuring the GD32/STM32 Timer 3 / ADC channels and starting DMA triggers to collect datasets passively without stalling the CPU.

### Timebase Hardware and ADC Oversampling

Depending on the chosen user `DSO_TIME_BASE` configuration (e.g. `20ms`, `5us`), the code maps a given setting to actual hardware timer speeds natively (`timerBases[]`). 
For slower time scales, wait time is excessive. The software uses **Oversampling**—rather than slowing the sampling process linearly—speeding up the sampling and averaging values down to achieve superior noise rejection while conforming strictly to the chip's maximum clock margins.

### Smart Triggering Workflow

Triggering logic sits in software acting directly against the DMA streams (`lookup()` logic). 

```mermaid
flowchart TD
    Arming[State: IDLE] --> Watchdog
    Watchdog -->|Calc upper/lower limit safety buffers| StateArming[State: ARMING]
    StateArming --> Check[Poll Buffer for Voltage Intersection]
    Check -->|Trigger crossed| Armed[State: ARMED]
    
    Armed --> CaptureFull[Complete post-trigger DMA window]
    CaptureFull --> Done[Halt DMA & Post DSO_EVT_CAPTURE]
    Done --> ReadMath[Convert raw Int values to Offset Floats]
```

#### The Noise-Resistant `lookup()`
Raw hardware ADC readings fluctuate inherently due to electromagnetic noise. `DSOCapture` negates erroneous triggers by mandating an intersection verification.
Instead of checking `if (CurrentValue > Trigger)`, it enforces **two consecutive checks against a margin hysteresis:**
- **Trigger Rising:** Requires *two* sequential data points natively below the threshold margin, confirming a "low" state, before firing on a sequential cross upwards.
- **Trigger Falling:** Requires *two* sequential points natively above the threshold, declaring a "high" state, before registering an execution dip.

Once the system validates an event, the buffer's offset pointer is noted (`_triggerLocation`). Because DMA constantly records in a circular array, the application employs a neat rewind buffer slice centering `_triggerLocation` identically in the final 240-width UI graph view via `% DSO_CAPTURE_INTERNAL_BUFFER_SIZE` wrap-arithmetics.
