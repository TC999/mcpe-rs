---
id: PORT-PLAT-001
title: "音频后端接入：kira（cpal）+ AAC/M4A 解码（S1 收尾）"
status: review
owner: ai
owned_paths:
  - crates/mc-platform/src/audio.rs
  - crates/mc-platform/src/lib.rs
  - crates/mc-platform/Cargo.toml
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/sound.rs
  - Cargo.toml
  - Cargo.lock
  - docs/rewrite/adr/ADR-006-audio-backend.md
  - docs/rewrite/02-architecture.md
depends_on: [PORT-CLIENT-123, PORT-CLIENT-119]
equivalence: L3
estimate: 1d
---

## 1. 目标

把 `PORT-CLIENT-123` 登记的差异「音频后端未接入（只产出播放指令、不出声）」接上：
窗口循环把 `Game::drain_sounds()` 产出的播放请求交给 kira + cpal 真正发声，
支持源资产的 AAC/M4A 音效文件。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 音量映射 | - | 线性音量 `1.0` | `Decibels::IDENTITY`（0 dB） | L1 |
| 音量映射 | - | 线性音量 `0.5` | `-6.02 dB`，`as_amplitude() ≈ 0.5` | L1 |
| 音量映射 | - | 线性音量 `0.0` | `Decibels::SILENCE` | L1 |
| 音调映射 | - | `pitch` | `PlaybackRate(pitch as f64)`（1.0 = 原速） | L1 |
| 解码 | 资产存在 | `assets/sound/aac/step/grass1.m4a` | 解码出非空音频帧且采样率 > 0 | L3 |
| 播放接线 | 窗口循环 | `drain_sounds()` 有请求 | 解析 `assets_root()/sound.path` 调 `AudioBackend::play_file` | L3 |
| 设备缺失 | 无音频设备或初始化失败 | `AudioBackend::new()` | 返回 `None`，游戏静默不出声、不 panic | L3 |
| 资源缓存 | 重复播放同一文件 | 多次 `play_file` | 只解码一次（按路径缓存），解码失败路径不重试 | L3 |

## 3. 源行为笔记

- 源 `SoundEngine::play/playUI`（SoundEngine.cpp:230-253）只计算「播放哪个变体文件、音量
  （线性 0..1）、pitch」；实际发声走平台相关后端（Windows 的 `SoundSystem`）。
- 源音效资产为 AAC/MP4（`assets/sound/aac/**/*.m4a`，108 个文件，共 670,496 字节）。
- 距离衰减已由 `mc-client::sound::SoundEngine` 按源公式算进 `volume`，后端只做线性音量→分贝转换。
- 源没有音频设备时不发声、不影响游戏逻辑。

## 4. 映射设计

- `mc-platform::audio`（新增）：
  - `volume_to_decibels(volume: f32) -> Decibels`：`20*log10(v)`，`v<=0` → `SILENCE`；
  - `pitch_to_playback_rate(pitch: f32) -> PlaybackRate`；
  - `decode_sound_file(path) -> Option<StaticSoundData>`（不依赖设备，便于测试）；
  - `AudioBackend { manager: AudioManager<DefaultBackend>, cache: HashMap<PathBuf, StaticSoundData>, failed: Vec<PathBuf> }`；
    `new() -> Option<Self>`、`play_file(&mut self, path, volume, pitch) -> bool`。
- `mc-client::play_window::WindowApp`：新增 `audio: Option<AudioBackend>`（构造时初始化）；
  `render_frame` 把 `drain_sounds()` 的结果按 `assets_root()/sound.path` 交给 `play_file`；
  无资产/无设备时静默跳过。
- 依赖：`kira = { version = "0.12.6", features = ["aac", "isomp4"] }`（默认 feature 含 cpal）；
  workspace `rust-version` 1.80 → 1.85（kira 0.12 为 edition 2024）。ADR-006 已写。
- unsafe：无（kira/cpal 内部实现不属本仓库 unsafe）。新依赖：kira + symphonia 系列（见 ADR-006）。

## 5. 验收标准

- [x] 音量/音调映射单测与 kira 语义一致
- [x] 真实 AAC/M4A 资产可解码（资产缺失时跳过并注明环境限制）
- [x] 窗口循环接线：`drain_sounds` → `AudioBackend::play_file`
- [x] 无设备/无资产时静默降级
- [x] ADR-006 + 02-architecture §12 注记 + workspace MSRV 更新
- [x] fmt / clippy / test 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 音频设备 API | 平台相关（DirectSound/OpenSL/OpenAL） | kira + cpal | 02 §12 白名单；跨平台 |
| 音量表示 | 线性 `0..1` 传给平台 | 转成 kira 的 `Decibels(20*log10(v))` | kira 以分贝表示；换算后线性幅度一致 |
| 3D 定位 | 源把衰减算进 volume 后按 2D 播放 | 同（衰减已在 `SoundEngine` 计算） | 行为等价 |
| 解码失败/缺设备 | 源同样不出声 | 静默跳过（记住失败路径） | 不影响游戏逻辑 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-platform`：**5/5 通过**（audio 3 项：音量映射/音调映射/真实 AAC 解码） |
| 依赖编译 | `cargo check -p mc-platform` / `cargo check -p mc-client --all-targets` 通过 |
| 解码验证 | `assets/sound/aac/step/grass1.m4a` 解码出 >0 帧且采样率 > 0（symphonia AAC 0.6.1） |
| 回归 | `cargo test -p mc-client` / fmt / clippy / verify.py 全绿 |
| 已知未覆盖 | 实机出声验收（需有声卡设备；逻辑路径已接线）、音效循环/流式、3D 空间化（源未用） |
