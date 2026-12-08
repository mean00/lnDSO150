pub const NB_CAPTURE_VOLTAGE: i32 = 11;
pub const NB_TIME_BASES: usize = 12;
pub const NB_GAIN_RANGES: usize = 12;

/// `320` displayed samples (`160` pre + `160` post) + `16` ISR stop-guard slots.
pub const DSO_CAPTURE_INTERNAL_BUFFER_SIZE: usize = 336;
pub const DISPLAY_WAVEFORM_SAMPLES: usize = 320;
