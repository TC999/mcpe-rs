# ADR-006 · 音频后端：kira（cpal）+ symphonia AAC/M4A 解码

- 状态：**已接受**（2026-12-21；PORT-PLAT-001；依赖为 02-architecture §12 白名单成员）
- 日期：2026-12-21

## 背景

源 `SoundEngine`（`client/sound/SoundEngine.cpp`）只做「要不要播、播哪个文件、音量/音调」判定；
真正发声由平台后端完成。`PORT-CLIENT-123` 已移植判定逻辑并登记差异「音频后端未接入」。
源音效资产是 **108 个 AAC/MP4（`.m4a`）** 文件（`assets/sound/aac/**`），必须解码后才能播放。

02-architecture §12 白名单已列出音频后端 `kira`（`cpal` 后端）。但 kira 默认 feature 不解码 AAC/M4A，
需要额外开启 `aac` 与 `isomp4`（会引入 `symphonia` 及 `symphonia-codec-aac`、
`symphonia-format-isomp4` 等传递依赖）。按 AGENTS.md §4「新增/替换依赖须请示」，
本轮在用户指令「按顺序推进」下落地并补本 ADR。

## 备选

| 方案 | 优点 | 缺点 |
|---|---|---|
| **kira 0.12.6 + features aac/isomp4** | 白名单内；解码/混音/缓存开箱即用；与 `cpal` 打通 | 引入 symphonia 系列传递依赖；kira 为 edition 2024（MSRV ≥ 1.85） |
| 只开 kira 默认 feature、构建期转码 m4a→wav | 不新增解码 crate | 需外部转码工具；产物与源资产脱节 |
| 自写 AAC 解码器 | 零依赖 | 工程量与正确性风险都不划算 |

## 决定

1. 依赖：`kira = { version = "0.12.6", features = ["aac", "isomp4"] }`（默认 feature 含 `cpal`）。
2. 音效路径：源音效相对 `assets/` 的路径原样使用（`sound/aac/...`）；`AudioBackend` 按路径缓存
   已解码的 `StaticSoundData`，解码失败记住路径不再重试。
3. 参数映射：
   - 音量：源线性 `0..1` → kira `Decibels(20*log10(v))`（`v <= 0` → `Decibels::SILENCE`）；
   - 音调：源 `pitch` → `PlaybackRate(pitch as f64)`（1.0 = 原速）。
4. 失败降级：无音频设备或 `AudioManager::new()` 失败 → `AudioBackend::new()` 返回 `None`，
   游戏静默不出声（源在无设备时同样不出声，不影响逻辑）。
5. `AudioBackend` 放在 `mc-platform`（平台层），由 `mc-client` 的窗口循环调用。

## 后果

- `Cargo.lock` 新增 kira / cpal / symphonia 系列 crate；`assets` 仍不入库（被 `.gitignore` 忽略），
  解码测试在缺少资产时跳过（环境限制）。
- kira 0.12 为 edition 2024，要求 rustc ≥ 1.85 → workspace `rust-version` 由 1.80 提到 **1.85**。
- 音频设备在 CI/无头环境不可用时不影响构建与其余测试。
- 后续若需要 3D 定位/距离衰减，源已把衰减算进 `volume`，直接播即可；kira 的空间音频能力预留。

## 验证

- `cargo test -p mc-platform`：音量/音调映射单测 + 真实 `grass1.m4a` 解码测试通过。
- `cargo clippy --workspace --all-targets -- -D warnings`、`cargo test -p mc-client` 全绿。
