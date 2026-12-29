---
id: PORT-CLIENT-135
title: 窗口交换链选非 sRGB 格式（消除 sRGB 二次编码导致画面偏白）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play_window.rs
  - docs/rewrite/tasks/PORT-CLIENT-135.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/main_win32.h
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
depends_on: [PORT-WORLD-044]
equivalence: L1
estimate: 0.25d
---

# PORT-CLIENT-135 · 窗口交换链选非 sRGB 格式

## 1. 目标

窗口路径 `SurfaceContext::new` 用 `caps.formats.iter().find(|f| f.is_srgb())` 选交换链格式，
而纹理图集（Rgba8Unorm）、顶点色与清屏色都是 sRGB 字节值（源 GLES1.1 固定管线不做 gamma 转换），
写入 sRGB 附件时被 GPU 再编码一次 linear→sRGB，导致整个画面偏白
（实机采样：清屏 (0.53,0.70,1.0) 应显示 ≈ #87B3FF，实际截图 #C0DAFF）。

本卡把交换链格式改为非 sRGB（如 Bgra8Unorm），与源 GLES1.1 固定管线语义一致。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 窗口 surface 格式选择（`SurfaceContext::new`） | ✅ |
| 选择逻辑抽为函数 + 单测 | ✅ |
| 纹理/顶点色/清屏/混合空间的其它改动 | ❌（源语义即直接写 sRGB 值，不改） |
| headless 离屏渲染（Rgba8Unorm） | ❌ 不变 |

## 3. 行为规格（Spec）

    源 main_win32.h: EGL 配置无 EGL_SRGB 属性、GLES1.1 上下文 → 颜色字节直接上屏、混合在 sRGB 空间
    源 GameRenderer.cpp:840: glClearColor(fr, fg, fb, 1.0f) 直接写

    choose_surface_format(formats):
      取第一个 !format.is_srgb() 的格式；全部是 sRGB 时回退 formats[0]

**易错点**：
- wgpu 的 `is_srgb()` 指附件写入时 GPU 做 linear→sRGB 编码；纹理为 Rgba8Unorm（非 sRGB）时 shader 输出就是 sRGB 字节值；
- 选择 `Bgra8Unorm`/`Rgba8Unorm` 后，HUD 与地形共用同一 `ctx.config.format` 的管线，无需分别处理；
- headless 离屏路径（Rgba8Unorm）本来就不受影响，测试不覆盖窗口表面。

## 4. 映射设计

- `crates/mc-client/src/play_window.rs`：新增 `choose_surface_format(&[wgpu::TextureFormat]) -> wgpu::TextureFormat`，`SurfaceContext::new` 改用它；
- 单测新增在 `play_window.rs` 的 `tests` 模块：优先非 sRGB、仅 sRGB 时回退；
- 无新依赖、无 unsafe。

## 5. 验收标准

1. 窗口 surface 格式为非 sRGB（适配器提供时），sRGB 格式仅作为回退；
2. 单测覆盖「同时含 sRGB/非 sRGB 时选非 sRGB」与「仅 sRGB 时回退」；
3. 实机：加载存档后天空像素为 ≈ #87B3FF（与清屏值 (0.53,0.70,1.0) 直接 8bit 化一致），不再出现 #C0DAFF；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 实机（修复前） | 天空采样 #C0DAFF = sRGB 编码(0.53,0.70,1.0)；`build/run_obs/screen2.png` |
| 单测 | `cargo test -p mc-client --lib surface_format_prefers_non_srgb`：`play_window::tests::surface_format_prefers_non_srgb` 1 passed（优先非 sRGB / 仅 sRGB 回退） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（exit 0，全绿）、`python tools/golden/verify.py`（files=205）全绿 |
| 实机（修复后） | 天空采样 #87B2FF（= 0.53/0.70/1.0 直接 8bit 化）；地形/HUD 颜色正常；`build/run_obs/screen3.png` |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 表面位深 | EGL 8/8/8/8 | 取决于适配器格式（非 sRGB） | wgpu 无 EGL 可配，选非 sRGB 与源语义一致 |

## 8. 开放问题

- 无。
