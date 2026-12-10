---
id: PORT-CLIENT-052
title: 熔炉实体 tick：燃烧/熔炼进度（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/furnace_entity.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_furnace_entity.rs
  - tests/golden/client/furnace_entity.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-052.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/entity/FurnaceTileEntity.cpp
  - cpp/handheld/src/world/level/tile/entity/FurnaceTileEntity.h
depends_on: [PORT-CLIENT-033]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-052 · 熔炉实体 tick
## 1. 目标
移植 FurnaceTileEntity::tick：litTime 递减、点燃、tickCount 间隔熔炼、wasLit 变化。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| litTime 递减、点燃并消耗燃料 | ✅ |
| tickCount 达 BURN_INTERVAL 熔炼 | ✅ |
| wasLit 变化标记 | ✅ |
| canBurn/getBurnDuration/burn、物品操作 | ❌ 依赖 Level/Item 未移植 |
## 3. 行为规格（Spec）
litTime>0 则递减；litTime==0 && canBurn → 点燃（litDuration=litTime=getBurnDuration）、消耗燃料；
isLit && canBurn → tickCount++ 达 200 → 熔炼并重置；否则 tickCount=0；
wasLit != (litTime>0) → changed
**易错点**：点燃发生在 litTime==0 时；tickCount 重置为 0；wasLit 变化独立于熔炼标记。
## 4. 映射设计
- FurnaceEntity（lit_time/lit_duration/tick_count/fuel_count）+ tick
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：3 tick 序列 + 未点燃 + 200 tick 熔炼 + tick 重置；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/furnace_entity.json：燃烧/熔炼序列全部一致 |
| 变异测试 | 5/5 捕获（lit 递减、点燃条件、燃烧间隔、wasLit、tick 重置） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 燃料消耗 | 真实物品操作 | fuel_count 递减 | 物品系统未移植 |
## 8. 开放问题
- OPEN-Q-1：canBurn/getBurnDuration 的配方与燃料表。
