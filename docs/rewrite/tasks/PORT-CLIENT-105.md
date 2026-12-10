---
id: PORT-CLIENT-105
title: 实体渲染筛选与插值（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_collect.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_entity_collect.rs
  - tests/golden/client/entity_collect.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-105.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
depends_on: [PORT-CLIENT-104]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-105 · 实体渲染筛选与插值

## 1. 目标

移植 renderEntities 的帧抑制、三轴插值偏移、实体筛选链。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| noEntityRenderFrames 抑制（>0 递减并跳过） | ✅ |
| 插值 `old + (new-old)·a` | ✅ |
| 筛选：可渲染 && 可见 → 相机目标分支 → 有区块 | ✅ |
| 按 renderer_id 排序、实际渲染调用 | ❌ 依赖渲染器 |

## 3. 行为规格（Spec）

    skip_this_frame：frames>0 → frames-- 并返回 true
    interpolate(old,new,a) = old + (new-old)·a
    should_collect：
      !(shouldRender && cullerVisible) → false
      cameraTarget && tpv==0 && isPlayer && !isSleeping → false
      cameraTarget && tpv==0 → false
      !hasChunk → false
      否则 true

**易错点**：第一条与第二条**语义重叠**——第一条是第二条的严格子集，
因此「睡眠/玩家」两个条件的取值**不影响最终结果**（源中第一条为冗余代码）；
第三人称（tpv≠0）时相机目标**会**被渲染。

## 4. 映射设计

- interpolate + EntityFrameSuppress + EntityView/should_collect
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组插值 + 1 组帧抑制 + 8 组筛选；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/entity_collect.json：12 组插值/抑制/筛选全部一致 |
| 变异测试 | **8/8 捕获**（插值两处、抑制两处、渲染判据、tpv 两处、区块判据） |
| 等价变异 | 「睡眠」「玩家」两个条件：第一条 if 是第二条的严格子集，改它们不影响结果（源中冗余） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 实体排序/渲染 | std::sort + dispatcher | 未实现 | 依赖渲染器 |

## 8. 开放问题

- **OPEN-Q-1**：entityRenderPredicate 的 rendererId 稳定性。
