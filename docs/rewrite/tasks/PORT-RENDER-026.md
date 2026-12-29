---
id: PORT-RENDER-026
title: 带自定义 tint 的 mob 烘焙（羊皮毛层地基）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_render.rs
  - crates/mc-render/tests/entity_fur.rs
  - docs/rewrite/tasks/PORT-RENDER-026.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/SheepRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/MobRenderer.cpp
  - cpp/handheld/src/world/entity/animal/Sheep.cpp
depends_on: [PORT-RENDER-022, PORT-RENDER-025]
equivalence: L1
estimate: 0.5d
---

# PORT-RENDER-026 · 带自定义 tint 的 mob 烘焙（羊皮毛层地基）

## 1. 目标

`SheepRenderer::prepareArmor`（`SheepRenderer.cpp:15-29`）在 layer 0 且未剪毛时用
`mob/sheep_fur.png` + `SheepFurModel` + `glColor4f(brightness*COLOR[color], …, 1)` 再画一遍。
本卡在 mc-render 侧提供「任意 tint 的 mob 烘焙」入口 `bake_mob_tinted` / `Dispatcher::bake_tinted`，
供 `SheepFurModel` 使用（`SheepFurModel` 已有 `RenderableModel` 实现）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `bake_mob_tinted(e, model, humanoid, x,y,z, a, stack, tint, out)` | ✅ |
| `Dispatcher::bake_tinted`（插值 + 偏移后调用上者） | ✅ |
| 与 `bake_mob` 的等价性（顶点位置完全相同，tint 可定制） | ✅ |
| 羊皮毛层批次接线（`entity_batch`） | ❌ PORT-CLIENT-131 |
| 毛皮层的受伤 overlay 第二遍 | ❌ 差异登记 |

## 3. 行为规格（Spec）

    bake_mob_tinted(e, model, humanoid, x,y,z, a, stack, tint, out):
      render_mob_body(e, model, humanoid, x,y,z, a, stack, overlay=false, pass)
      pass → bake_model_pass(..., tint)
      # 即：与 bake_mob 完全相同的变换序列，只是顶点色调成 tint

**易错点**：
- tint 是 `glColor4f` 的四个分量（RGB 分量已乘 brightness，alpha 1）；
- `bake_model_pass` 内部会再 `modulate_color(tint, vertex.color)`，顶点原色为白时结果即 tint；
- 与 `bake_mob` 的唯一差别是 tint 来源，不得复制变换序列。

## 4. 映射设计

- `entity_render.rs`：`bake_mob` 内部改调 `bake_mob_tinted(..., [br,br,br,1])`；新增 `bake_mob_tinted` 与 `Dispatcher::bake_tinted`；
- 无新依赖/unsafe。

## 5. 验收标准

1. `bake_mob_tinted` 与 `bake_mob` 的顶点位置、UV 完全一致（tint 相同输入时）；
2. 自定义 tint（如 `[br*0.9, br*0.5, br*0.85, 1]`）使顶点色 = `modulate_color(tint, 白)`；
3. `SheepFurModel` 能通过 `bake_mob_tinted` 烘焙（顶点数非零）；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-render/tests/entity_fur.rs` **3/3**：tint=(br,br,br,1) 时与 `bake_mob` 逐顶点一致（位置/UV/色）；自定义 tint 时色 = `modulate_color(tint, 原色)`；`SheepFurModel` 烘焙非空 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（268 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 毛皮 overlay 遍 | 受伤时毛皮也重绘红色 | 不画 | 羊毛 layer overlay 未接（025 差异） |

## 8. 开放问题

- **OPEN-Q-1**：`MobRenderer` 的 `MAX_ARMOR_LAYERS` 循环在源里是通用护甲层机制；本卡只服务羊毛层。
