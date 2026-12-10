---
id: PORT-CLIENT-094
title: 栅栏顶点分段（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/fence_geom.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_fence_geom.rs
  - tests/golden/client/fence_geom.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-094.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-087]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-094 · 栅栏顶点分段

## 1. 目标

移植 tesselateFenceInWorld 的主柱 + 两组横杆 setShape 参数。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 主柱 `(6/16, 0, 6/16, 10/16, 1, 10/16)` | ✅ |
| vertical = l‖r、horizontal = u‖d；都无 → vertical | ✅ |
| 横杆 a=7/16、b=9/16；高度组 (12..15)/16 与 (6..9)/16 | ✅ |
| x0/x1/z0/z1 按连接取 0 或 1 | ✅ |
| 顶点流写入 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    主柱：(6/16, 0, 6/16, 10/16, 1, 10/16)
    vertical = l||r；horizontal = u||d；若两者皆假则 vertical = true
    x0 = l?0:7/16、x1 = r?1:9/16、z0 = u?0:7/16、z1 = d?1:9/16
    两组高度 [(12/16,15/16), (6/16,9/16)]：vertical → (x0,h0,7/16,x1,h1,9/16)；horizontal → (7/16,h0,z0,9/16,h1,z1)

**易错点**：`vertical`/`horizontal` 是**或**关系；两者都假时默认只画 vertical；
横杆的 a/b 是 7/16..9/16（比主柱窄）。

## 4. 映射设计

- FenceSegments + fence_segments（主柱 + bars 列表）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组连接组合；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/fence_geom.json：6 组分段全部一致 |
| 变异测试 | **15/15 捕获**（主柱 3 处、两判据、默认、横杆 2 处、4 个 x/z 判据、两高度、horizontal 段） |
| 关键发现 | 区分 vertical/horizontal 判据需一真一假的连接组合（默认分支会掩盖） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| connectsTo 查询 | Level | 布尔输入 | 复用 PORT-CLIENT-087 |

## 8. 开放问题

- **OPEN-Q-1**：FenceGate 的顶点分段。
