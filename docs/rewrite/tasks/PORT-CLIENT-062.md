---
id: PORT-CLIENT-062
title: 液体方块属性（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/liquid_tile.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_liquid_tile.rs
  - tests/golden/client/liquid_tile.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-062.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-049]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-062 · 液体方块属性
## 1. 目标
移植 LiquidTile 的 mayPick/getTickDelay/getResource。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| mayPick：liquid && data==0 | ✅ |
| getTickDelay：水 5、岩浆 30、其他 0 | ✅ |
| getResource 恒 0 | ✅ |
| 流动/蔓延 | ❌ 依赖 Level 未移植 |
## 3. 行为规格（Spec）
mayPick = liquid && data==0；getTickDelay：水 5、岩浆 30、其他 0；getResource = 0
**易错点**：data 为 0 才可拾取；材料三态区分。
## 4. 映射设计
- liquid_may_pick + liquid_tick_delay + liquid_resource
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：mayPick 4 组 + tick 3 组 + 资源 1 组；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/liquid_tile.json：拾取/间隔/资源全部一致 |
| 变异测试 | 4/4 捕获（mayPick 两种判据、水/岩浆间隔） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 流动逻辑 | Level 调用 | 未实现 | 未移植 |
## 8. 开放问题
- OPEN-Q-1：液体流动与蔓延。
