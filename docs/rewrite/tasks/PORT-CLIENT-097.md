---
id: PORT-CLIENT-097
title: 床位解码与休眠判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/bed_tile.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_bed_tile.rs
  - tests/golden/client/bed_tile.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-097.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/BedTile.cpp
depends_on: [PORT-CLIENT-096]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-097 · 床位解码与休眠判定

## 1. 目标

移植 BedTile 的床头标志、方向偏移表、休眠距离校验。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| HEAD_PIECE_DATA=0x8、isHeadPiece | ✅ |
| HEAD_DIRECTION_OFFSETS[4][2] | ✅ |
| 床头坐标（非床头时按方向偏移） | ✅ |
| 休眠判定：≥2 轴相同且最大距离 < 3 | ✅ |
| 床的顶点几何 | ❌ 后续卡 |

## 3. 行为规格（Spec）

    isHeadPiece = (data & 0x8) != 0；direction = data & 3
    HEAD_DIRECTION_OFFSETS = [[0,1],[-1,0],[0,-1],[1,0]]
    床头位置：是床头 → 原坐标；否则 → (x + off[0], y, z + off[1])
    可停止睡眠：dimensionsMatch >= 2 且 maxDistance < 3（三轴绝对差取最大）

**易错点**：偏移表 4 项各不同（`[0,1]`/`[-1,0]`/`[0,-1]`/`[1,0]`）；
休眠要求**至少 2 轴坐标相同**且三轴最大距离**严格小于 3**。

## 4. 映射设计

- HEAD_PIECE_DATA + HEAD_DIRECTION_OFFSETS + is_head_piece/bed_direction/head_position/can_stop_sleeping
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：9 组位解码 + 6 组床头位置 + 5 组休眠判定；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/bed_tile.json：20 组位解码/床头/休眠全部一致 |
| 变异测试 | **12/12 捕获**（HEAD 位、4 个偏移项、isHead、方向掩码、x/y 互换、两阈值、计数、最大距离） |
| 关键发现 | `& 3` vs `& 7` 在 data<8 时等价，需 data=4 才可区分；偏移表第 4 项需 dir=3 用例 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 床顶点几何 | Tesselator | 未实现 | 后续卡 |

## 8. 开放问题

- **OPEN-Q-1**：床的木板与床垫分段几何。
