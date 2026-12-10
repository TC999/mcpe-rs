---
id: PORT-CLIENT-102
title: 区块排序器（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chunk_sorter.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chunk_sorter.rs
  - tests/golden/client/chunk_sorter.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-102.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/DirtyChunkSorter.h
  - cpp/handheld/src/client/renderer/DistanceChunkSorter.h
depends_on: [PORT-CLIENT-101]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-102 · 区块排序器

## 1. 目标

移植 DirtyChunkSorter 与 DistanceChunkSorter 的比较函数。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| Dirty：可见性优先 → 距离近优先 → id 大优先 | ✅ |
| Distance：`d > 32² ` 且 `y < 64` 时距离乘 10 | ✅ |
| std::sort 调用与容器 | ❌ 由调用方决定 |

## 3. 行为规格（Spec）

    dirty_less(c0,c1)：若 c0.visible && !c1.visible → false；若 c1.visible && !c0.visible → true；
      否则 d0<d1 → false、d0>d1 → true；否则 c0.id > c1.id
    distance_less(c0,c1)：d0/d1 各自若 `>1024 && y<64` 则乘 10，最后返回 d0<d1

**易错点**：dirty 比较的语义与名字相反（注释 `@attn: c0 > c1`）——可见的排在**后面**；
distance 的惩罚条件是 **严格大于 1024** 且 **y 严格小于 64**，两者缺一不可。

## 4. 映射设计

- SortChunk + dirty_less/distance_less
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组 dirty 比较 + 9 组 distance 比较（含阈值/乘数/y 边界）；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/chunk_sorter.json：15 组比较全部一致 |
| 变异测试 | **9/9 捕获**（可见性两处、距离两处、id 兜底、阈值、乘数、y 阈值、比较方向） |
| 关键发现 | 阈值 `>` vs `>=` 与乘数 10 vs 9 都需要**精心构造使比较方向翻转**的用例才能区分 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| std::sort 调用 | operator() | 独立函数 | 便于对拍 |

## 8. 开放问题

- **OPEN-Q-1**：排序稳定性和实际渲染顺序的影响。
