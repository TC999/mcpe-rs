---
id: PORT-CLIENT-064
title: 实体液体判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_env.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_entity_env.rs
  - tests/golden/client/entity_env.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-064.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/Entity.cpp
depends_on: [PORT-CLIENT-062]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-064 · 实体液体判定
## 1. 目标
移植 Entity 的 isInWater/isUnderLiquid 判定。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| isInWater：checkAndHandleWater 结果 | ✅ |
| isUnderLiquid：containsMaterial 结果 | ✅ |
| 材质检测 | ❌ 依赖 Level 未移植 |
## 3. 行为规格（Spec）
isInWater = checkAndHandleWater(bb, water, this)；isUnderLiquid = containsMaterial(bb, material)
**易错点**：包围盒 grow 偏移（水中 -0.4、岩浆 -0.1）；判定是材质包含而非精确碰撞。
## 4. 映射设计
- EntityEnv + is_in_water + is_under_liquid
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：4 组液体组合；
2. 变异测试：≥1 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/entity_env.json：水中/液体内判定全部一致 |
| 变异测试 | 2/2 捕获（isInWater、isUnderLiquid） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 材质检测 | Level 查询 | 布尔输入 | Level 未移植 |
## 8. 开放问题
- OPEN-Q-1：液体中移动/浮力物理。
