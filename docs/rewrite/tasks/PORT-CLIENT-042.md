---
id: PORT-CLIENT-042
title: 门的方向计算与放置判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/door_item.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_door.rs
  - tests/golden/client/door.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-042.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/DoorItem.h
depends_on: [PORT-CLIENT-041]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-042 · 门的方向计算与放置判定

## 1. 目标

移植 `DoorItem` 的门方向计算与放置判定：`dir = floor(((yRot+180)*4/360-0.5))&3`、`useOn` 的 UP 面/可放置判定、
`place` 的翻门判定与门两半的 tile 数据。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `door_dir`：按玩家 yRot 计算门朝向 | ✅ |
| `door_axis`：dir → xra/zra 偏移 | ✅ |
| `place_door`：翻门判定（门存在/石头侧） | ✅ |
| `door_data`：门两半 tile 数据 | ✅ |
| `door_use_on`：UP 面、可放置、木铁选择 | ✅ |
| `setTileAndData`/`isSolidBlockingTile`、邻居更新 | ❌ 依赖 Level 后端 |

## 3. 行为规格（Spec）

    dir = floor(((yRot+180)*4/360-0.5)) & 3
    door_axis：0→(0,+1)、1→(-1,0)、2→(0,-1)、3→(+1,0)
    place_door：doorLeft && !doorRight → flip；否则 solidRight > solidLeft → flip
    door_data：下 = dir；上 = 8 | (flip?1:0)
    door_use_on：face != UP → 不放置；mayPlace 失败 → 不放置；木→64、铁→71

**易错点**：dir 掩码是 `&3`（不是 `&7`）；翻门判定先看门再比石头侧；
门上半数据 `8 | flip`（bit3 表门上半）。

## 4. 映射设计

- `door_dir`/`door_axis`/`place_door`/`door_data`/`door_use_on`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：dir 6 组 + axis 4 组 + flip 4 组 + data 4 组 + useon 5 组；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/door.json`：方向、轴向、翻门、门数据、使用判定全部一致 |
| 变异测试 | **9/9 捕获**（dir 公式/掩码、两个轴向、翻门条件、石头优先、门上半 8、木铁错位、UP 判据），`build/mutate_door.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 邻居更新/方块放置 | 真实世界副作用 | 未实现 | Level 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：`Item::useOn` 各物品子类的完整放置（Tile/Item 未移植）。
