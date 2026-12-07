//! 噪声生成（源 `world/level/levelgen/synth/`）。

pub mod improved_noise;
pub mod perlin_noise;

pub use improved_noise::{ImprovedNoise, Synth};
pub use perlin_noise::PerlinNoise;
