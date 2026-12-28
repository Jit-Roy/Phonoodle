#![forbid(unsafe_code)]

pub mod drift;
pub mod eq;
pub mod nodes;
pub mod resampler;
pub mod ring_buffer;

pub use drift::DriftController;
pub use eq::FiveBandEq;
pub use nodes::{
    MeterSnapshot, apply_channel_map, apply_mono_to_stereo, apply_soft_limiter,
    apply_stereo_to_mono, apply_volume_ramped, compute_meters, compute_meters_with_decay,
    db_to_linear, mix_accumulate,
};
pub use resampler::{StereoConverterResampler, resample_stereo, resample_stereo_with_state};
pub use ring_buffer::StereoRingBuffer;
