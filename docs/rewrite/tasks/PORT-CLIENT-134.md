---
id: PORT-CLIENT-134
title: 特殊实体剔除/排序接线（掉落物 / TNT / 下落方块 → shouldRender + 视锥 + hasChunkAt + rendererId 排序）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-134.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
  - cpp/handheld/src/world/entity/EntityRendererId.h
depends_on: [PORT-CLIENT-128, PORT-CLIENT-129]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-134 · 特殊实体剔除/排序接线

## 1. 目标

`build_special_batches`（掉落物 / 点燃 TNT / 下落方块）目前全量烘焙、无剔除无排序。
本卡按源 `LevelRenderer::renderEntities`（`LevelRenderer.cpp:911-963`）接入：
`shouldRender` + `culler.isVisible` + `hasChunkAt` + `rendererId` 升序（`entityRenderPredicate`）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `shouldRender`（距离-尺寸） | ✅ |
| 视锥 `FrustumCuller::is_visible` | ✅ |
| `hasChunkAt`（实体所在区块已加载） | ✅ |
| `render_sort`（renderer_id 升序：TNT 2 / ITEM 4 / FALLINGTILE 20） | ✅ |
| mob / 玩家批次的排序 | ❌ 不变（各自沿用 128 / 133） |

## 3. 行为规格（Spec）

    build_special_batches(level, a, player_rot_y, cam, culler):
      views = [item(4)...] ++ [tnt(2)...] ++ [falling(20)...]
      sel = select_render_entities(views, cam, visible=true, third_person=true, cam_player=None, chunk_map)
      render_sort(views, sel)
      for i in sel:
        if culler.is_visible(bb) == false: continue
        bake 对应类型（同 129 的烘焙代码）

**易错点**：
- 三种实体的 `entityRendererId`：`ER_TNT_RENDERER=2`、`ER_ITEM_RENDERER=4`、`ER_FALLINGTILE_RENDERER=20`；
- `select_render_entities` 的 `third_person` 传 `true`（非玩家实体不受第一人称跳过逻辑影响）；
- 视锥检查放在 `select_render_entities` 之后（与 `build_mob_batches` 相同结构：先过滤+排序，再逐个 `c.is_visible`）；
- `chunk_map` 用 `chunk_map(level)`（128 已有，绝对坐标位图）。

## 4. 映射设计

- `entity_batch.rs`：新增常量 `RENDERER_TNT/ITEM/FALLING_TILE`、`cull_view_special`、`SpecialKind` 索引；`build_special_batches` 改签名 `(level, a, player_rot_y, cam, culler)`；
- `play.rs`：调用处传 `(cam.x, cam.y, cam.z)` 与 `Some(&culler)`；
- 无新依赖/unsafe。

## 5. 验收标准

1. 远处/未加载区块/视锥外的特殊实体被剔除；
2. 三类型同场景时按 renderer_id 排序（TNT 2 → item 4 → falling 20）；
3. 既有 129 测试在补 cam 后仍绿；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **23/23**（新增 4 项）：远处特殊实体剔除（`shouldRender`）、未加载区块剔除（`hasChunkAt`）、identity 视锥外剔除（`FrustumCuller`）、三类型按 renderer_id 排序（TNT terrain 批在前、item gui/items 批在后）；既有 129 两项在补 cam 后仍绿 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（269 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 与 mob/玩家统一排序 | 全实体按 rendererId 统一排序 | 只对特殊实体内部排序 | mob/玩家批次各自排序（133 差异沿用） |
| 第一人称跳过 | 仅玩家 | 特殊实体恒 `third_person=true` | 无相机玩家在列表 |

## 8. 开放问题

- **OPEN-Q-1**：`ItemEntity` 的 `entityRendererId` 为 `ER_ITEM_RENDERER`（`ItemEntity.cpp` 继承 Entity 默认后客户端赋值），已按 `EntityRendererId.h` 值 4 建模。
