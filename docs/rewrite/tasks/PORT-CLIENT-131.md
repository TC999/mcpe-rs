---
id: PORT-CLIENT-131
title: 羊皮毛层接入实体批次（SheepFurModel + SHEEP_COLORS + mob/sheep_fur.png）
status: complete
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-131.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/SheepRenderer.cpp
  - cpp/handheld/src/world/entity/animal/Sheep.cpp
depends_on: [PORT-RENDER-026, PORT-CLIENT-127]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-131 · 羊皮毛层接入实体批次

## 1. 目标

对非剪毛的 Sheep，在正常 sheep 批次之后追加 `mob/sheep_fur.png` 批次：
`SheepFurModel` + tint = `brightness × SHEEP_COLORS[color]`（alpha 1）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| SHEEP 非剪毛 → 追加毛皮批次（`mob/sheep_fur.png`，`SheepFurModel`，颜色 tint） | ✅ |
| 已剪毛 → 无毛皮批次 | ✅ |
| 毛皮层的受伤 overlay 第二遍 | ❌ 差异登记（沿用 025） |

## 3. 行为规格（Spec）

    if entity_type == SHEEP && !mob.sheep_is_sheared():
      c = SHEEP_COLORS[mob.sheep_color() clamp 0..15]
      tint = [br*c[0], br*c[1], br*c[2], 1.0]
      verts = Dispatcher::bake_tinted(view, a, humanoid=false, SheepFurModel::new(), tint)
      push_batch(mob/sheep_fur.png, verts, overlay=false)

**易错点**：
- 毛皮层的 tint 是 `brightness × 毛色`（源 `SheepRenderer.cpp:21-25`），alpha=1；
- 只对未剪毛的羊绘制；
- 毛皮模型与主模型用同一 `EntityView`（同一变换序列）。

## 4. 映射设计

- `entity_batch.rs`：`build_mob_batches` 循环内追加 SHEEP 分支；
- 无新依赖/unsafe。

## 5. 验收标准

1. 非剪毛羊产出 `mob/sheep.png` 与 `mob/sheep_fur.png` 两批；
2. 剪毛羊只产出 `mob/sheep.png`；
3. 毛皮批次顶点数非空且颜色为 `modulate_color(tint, 白)`；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **14/14**（新增 2 项）：未剪毛羊产出 `mob/sheep.png` + `mob/sheep_fur.png`（非空）；`sheep_set_sheared(true)` 后无毛皮批次 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（268 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 毛皮 overlay 遍 | 受伤时毛皮也画红色 | 不画 | 025 差异 |
| 毛皮批次顺序 | 源在每个羊之后立即画 | 批次末尾追加（按纹理分组） | 127 差异沿用 |

## 8. 开放问题

- **OPEN-Q-1**：`Sheep::getColor` 用 `entity_data`（`DATA_WOOL_ID & 0x0f`），范围 0..15，已 clamp。
