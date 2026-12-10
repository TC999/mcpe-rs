---
id: PORT-CLIENT-104
title: 区块位置环绕与范围（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chunk_resort.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chunk_resort.rs
  - tests/golden/client/chunk_resort.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-104.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
depends_on: [PORT-CLIENT-103]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-104 · 区块位置环绕与范围

## 1. 目标

移植 resortChunks 的区块位置折叠（无限世界环绕）与 min/max 范围统计。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 中心预减 CHUNK_SIZE/2（x/z，y 不减） | ✅ |
| s2 = xChunks·CHUNK_SIZE、s1 = s2/2 | ✅ |
| 折叠：`off = xx+s1-center`；`off<0` 时 `-= (s2-1)`；`off /= s2`；`xx -= off*s2` | ✅ |
| min/max 三轴范围统计 | ✅ |
| chunk->setPos 与脏标记联动 | ❌ 由调用方处理 |

## 3. 行为规格（Spec）

    xc -= 8；zc -= 8（yc 的偏移被源注释掉）
    s2 = xChunks·16；s1 = s2/2
    fold(index, center)：xx = index·16；off = xx+s1-center；若 off<0 → off -= (s2-1)；off /= s2；xx -= off·s2
    范围：x/z 用折叠值，y 直接 y·16

**易错点**：负数修正是 `off -= (s2-1)` 而非 `-= s2`（差 1 在特定 center 下会跨越整数除法边界）；
`off/s2` 是 C 的**向零截断**除法（Rust 整数除法同语义）；y 轴不做折叠。

## 4. 映射设计

- ChunkBounds + fold_axis + resort_positions
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组单轴折叠 + 3 组完整范围（含远端中心）；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/chunk_resort.json：7 组折叠/范围全部一致 |
| 变异测试 | **10/10 捕获**（中心两处、s1/s2、负偏移两处、折叠漏乘、y 未乘、min/max 互换） |
| 关键发现 | `-= s2-1` 与 `-= s2` 的差异只在 off 恰为 -s2 时跨过整数除法边界才可见，需 center=272 的用例 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| setPos/脏标记 | Chunk 方法 | 未实现 | 由调用方处理 |

## 8. 开放问题

- **OPEN-Q-1**：resort 后 dirtyChunks 的重建触发条件。
