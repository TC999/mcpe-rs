---
id: PORT-CLIENT-041
title: 方块交互：破坏/使用游戏模式逻辑（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/gamemode_logic.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_gamemode.rs
  - tests/golden/client/gamemode.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-041.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gamemode/GameMode.cpp
depends_on: [PORT-CLIENT-006]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-041 · 方块交互

## 1. 目标

移植 `GameMode` 的方块破坏与使用逻辑：`startDestroyBlock` 的弓跳过、`destroyBlock` 的
不可破坏世界判定，`useItemOn` 的基岩/方块使用/空手/创意分支。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `startDestroyBlock`：手持弓 → 跳过 | ✅ |
| `destroyBlock`：空方块、不可破坏世界（非树叶非植物）、`setTile` 返回 | ✅ |
| `useItemOn`：隐形基岩、方块 `use`、空手、创意模式还原 | ✅ |
| 粒子/音效/网络包、`Tile::use` 实际调用 | ❌ 依赖 Level/后端 |

## 3. 行为规格（Spec）

    startDestroyBlock：手持弓(id 517) → false（跳过）；否则交给 destroyBlock
    destroyBlock：方块为空 → false；immutableWorld 且 id≠树叶且 material≠plant → false；
      否则返回 setTile 是否变更
    useItemOn：隐形基岩(8) → false；方块 id>0 且 Tile::use 返回真 → true；
      空手 → false；否则返回 item->useOn 结果（创意模式在调用后还原 aux/count）

**易错点**：不可破坏判定是 `且`（`id != leaves && material != plant`），树叶或植物任一满足即可破坏；
隐形基岩优先于方块 use 判定；创意模式还原 aux/count 不影响返回值。

## 4. 映射设计

- `TileView` + `destroy_block` + `start_destroy_block` + `use_item_on`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：start 4 组 + destroy 6 组 + use 6 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/gamemode.json`：弓跳过、破坏判定、使用分支全部一致 |
| 变异测试 | **8/8 捕获**（弓 id、空方块判据、不可破坏 `且`/`或`、破坏返回、基岩判据、方块 use、空手判据、use 返回），`build/mutate_gamemode.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 粒子/音效/网络/振动 | 真实副作用 | 未实现 | 后端未接线 |
| 创意模式还原 | `setAuxValue`/`count` | 返回值不变 | 副作用不影响返回值 |

## 8. 开放问题

- **OPEN-Q-1**：`Item::useOn` 与方块放置的具体逻辑（Tile/Item 未移植）。
