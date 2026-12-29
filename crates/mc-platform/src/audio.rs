//! 音频播放后端（02-architecture §12 白名单 `kira`；ADR-006；PORT-PLAT-001）。
//!
//! 源 `SoundEngine::play/playUI` 的「要不要播、播哪个文件、多大声、什么音调」
//! 在 `mc-client::sound` 移植（纯逻辑，可对拍）。本模块只负责**真正发声**：
//!
//! - 音量：源线性音量 `0..1` → kira 分贝（`20 * log10(v)`；0 → `Decibels::SILENCE`）；
//! - 音调：源 `pitch` 直接作为播放速率（`PlaybackRate(pitch as f64)`）；
//! - 资源：源音效为 AAC（`.m4a`），由 kira 的 `aac` + `isomp4` feature 解码并缓存。
//!
//! 设备不可用 / 初始化失败时 `AudioBackend::new()` 返回 `None`：调用方静默降级
//! （源在没有音频设备时同样「不出声」，不影响游戏逻辑）。

use kira::sound::static_sound::StaticSoundData;
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, PlaybackRate};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 线性音量（源 `SoundEngine::play` 的 `volume` 0..1）→ kira 分贝。
///
/// `kira` 以分贝表示音量且以线性幅度混合：`Decibels(20*log10(v))` 的幅度正好是 `v`。
pub fn volume_to_decibels(volume: f32) -> Decibels {
    if volume <= 0.0 {
        return Decibels::SILENCE;
    }
    Decibels(20.0 * volume.log10())
}

/// 源 `pitch` → kira 播放速率（1.0 = 原速）。
pub fn pitch_to_playback_rate(pitch: f32) -> PlaybackRate {
    PlaybackRate(pitch as f64)
}

/// 解码一个音效文件（不依赖音频设备；失败返回 `None`）。
pub fn decode_sound_file(path: &Path) -> Option<StaticSoundData> {
    StaticSoundData::from_file(path).ok()
}

/// kira 音频管理器包装（缓存已解码的音效数据）。
pub struct AudioBackend {
    manager: AudioManager<DefaultBackend>,
    cache: HashMap<PathBuf, StaticSoundData>,
    failed: Vec<PathBuf>,
}

impl AudioBackend {
    /// 初始化音频设备；无设备/初始化失败返回 `None`。
    pub fn new() -> Option<Self> {
        let manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()).ok()?;
        Some(AudioBackend {
            manager,
            cache: HashMap::new(),
            failed: Vec::new(),
        })
    }

    /// 播放一个音效文件（`path` 已解析为实际文件路径）。
    ///
    /// 返回是否成功提交播放。解码失败的路径会被记住，避免每帧重试。
    pub fn play_file(&mut self, path: &Path, volume: f32, pitch: f32) -> bool {
        if volume <= 0.0 || pitch <= 0.0 {
            return false;
        }
        if !self.cache.contains_key(path) {
            if self.failed.iter().any(|p| p == path) {
                return false;
            }
            match decode_sound_file(path) {
                Some(data) => {
                    self.cache.insert(path.to_path_buf(), data);
                }
                None => {
                    self.failed.push(path.to_path_buf());
                    return false;
                }
            }
        }
        let Some(data) = self.cache.get(path) else {
            return false;
        };
        let data = data
            .volume(volume_to_decibels(volume))
            .playback_rate(pitch_to_playback_rate(pitch));
        self.manager.play(data).is_ok()
    }

    /// 已缓存的音效数量。
    pub fn cached_count(&self) -> usize {
        self.cache.len()
    }

    /// 解码失败而被拉黑的路径数量。
    pub fn failed_count(&self) -> usize {
        self.failed.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_mapping_is_linear_amplitude() {
        assert_eq!(volume_to_decibels(1.0), Decibels::IDENTITY);
        assert_eq!(volume_to_decibels(0.0), Decibels::SILENCE);
        // 0.5 线性幅度 = -6.02 dB（kira 的 as_amplitude 还原为 0.5）
        let db = volume_to_decibels(0.5);
        assert!((db.as_amplitude() - 0.5).abs() < 1e-6, "{:?}", db);
        // 0.1 线性幅度
        let db = volume_to_decibels(0.1);
        assert!((db.as_amplitude() - 0.1).abs() < 1e-5, "{:?}", db);
    }

    #[test]
    fn pitch_mapping_is_playback_rate() {
        assert_eq!(pitch_to_playback_rate(1.0), PlaybackRate(1.0));
        assert_eq!(pitch_to_playback_rate(0.5), PlaybackRate(0.5));
        assert_eq!(pitch_to_playback_rate(1.5), PlaybackRate(1.5));
    }

    #[test]
    fn decode_real_aac_asset() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets/sound/aac/step/grass1.m4a");
        if !path.is_file() {
            // assets 被 .gitignore 忽略；没有资产时跳过解码检查（环境限制）。
            return;
        }
        let data = decode_sound_file(&path).expect("AAC/M4A 音效应可解码");
        assert!(data.num_frames() > 0, "解码后应有音频帧");
        assert!(data.sample_rate > 0, "应有采样率");
    }
}
