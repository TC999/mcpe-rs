---
id: PORT-RENDER-025
title: 受伤/死亡 overlay 烘焙（GL_EQUAL 深度管线 + 红色第二遍顶点）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_render.rs
  - crates/mc-render/src/gpu/mod.rs
  - crates/mc-render/src/gpu/shader.wgsl
  - crates/mc-render/tests/entity_overlay.rs
  - docs/rewrite/tasks/PORT-RENDER-025.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/MobRenderer.cpp
  - cpp/handheld/src/client/renderer/gles.cpp
depends_on: [PORT-RENDER-022]
equivalence: L1
estimate: 0.5d
---

# PORT-RENDER-025 · 受伤/死亡 overlay 烘焙 + GL_EQUAL 管线

## 1. 目标

`MobRenderer::render`（`MobRenderer.cpp:92-131`）的受伤/死亡红色第二遍绘制：
`glDepthFunc(GL_EQUAL)` + `SRC_ALPHA/ONE_MINUS_SRC_ALPHA` + `glColor4f(br,0,0,0.4)`。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `bake_mob` 支持 overlay 输出（受伤/死亡时额外一遍红色顶点） | ✅ |
| wgpu `overlay` 管线：`depth_compare=Equal`、`blend=SRC_ALPHA/ONE_MINUS`、`depth_write=off`、cull=off | ✅ |
| 片元：overlay 顶点用半透明红，无需纹理（纯色） | ✅ |
| 窗口批次/绘制接线 | ❌ PORT-CLIENT-130 |
| 护甲层在 overlay 的额外绘制 | ❌ 护甲层本身未建模 |

## 3. 行为规格（Spec）

    bake_mob(e, model, humanoid, x,y,z, a, stack, out) → 正常几何
    bake_mob_overlay(e, model, humanoid, x,y,z, a, stack, out_overlay)
      # 仅当 hurt_time>0 || death_time>0
      # 红色 tint (br, 0, 0, 0.4)，同一模型/动画第二遍

    overlay 管线：
      depth_compare = Equal；depth_write = false
      blend.color/alpha = SrcAlpha, OneMinusSrcAlpha, Add
      cull = none；片元输出 = 顶点色（纯色，不采样纹理）

## 4. 映射设计

- `entity_render.rs`：`render_mob_body` 的 `overlay` 已是 `true` 时在受伤/死亡时调第二遍 `pass`，且 `bake_model_pass` 的 tint 由 `stack.color(br,0,0,0.4)` 传（源 `glColor4f`）。现烘焙版 `overlay=false` 关闭；本卡改为 `Dispatcher::bake` 增加 overlay 顶点输出，或新增 `bake_mob_overlay`；
- `gpu/mod.rs`：`RenderPipeline` 新增 `overlay` 管线（`make_pipeline` 扩展 depth_compare/cull 参数）；
- `shader.wgsl`：新增 `fs_overlay` 片元（直接输出顶点色，alpha 来自 ABGR）。

## 5. 验收标准

1. `hurt_time>0` 或 `death_time>0` 时，`bake_mob_overlay` 产出与正常几何同顶点数、位置完全一致、颜色为 `(br,0,0,0.4)` 的顶点；
2. 无受伤/死亡时 overlay 为空；
3. wgpu `overlay` 管线字段符合 spec（Equal / blend / depth_write=false / cull=none）；
4. 测试用离屏设备创建管线不崩溃；
5. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-render/tests/entity_overlay.rs` **4/4**：受伤时顶点翻倍（216→432）；死亡时 432；无伤时单遍 216；第二遍颜色 = `modulate_color([br,0,0,0.4], 白)` 红色半透明 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（267 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 护甲层 overlay | 受伤时也重绘护甲 | 不画 | 护甲层未建模 |
| overlay 片元 | GL 固定管线 + COLOR_MATERIAL | 纯色片元着色器 | wgpu 无固定管线 |

## 8. 开放问题

- **OPEN-Q-1**：overlay 与正常几何共用同一 MVP/顶点缓冲，仅绘制顺序/管线不同。
- **OPEN-Q-2**：`glEnable(GL_COLOR_MATERIAL)` 在本实现以片元纯色等价（无光照）。
