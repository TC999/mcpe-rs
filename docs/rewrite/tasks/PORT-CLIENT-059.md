---
id: PORT-CLIENT-059
title: 实体状态判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_flags.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_entity_flags.rs
  - tests/golden/client/entity_flags.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-059.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/Entity.cpp
depends_on: [PORT-CLIENT-038]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-059 · 实体状态判定
## 1. 目标
移植 Entity 的 isAlive/isPlayer 判定。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| isAlive：!removed | ✅ |
| isPlayer：玩家类型 | ✅ |
| isAttackable 等 | ❌ 依赖实体状态 |
## 3. 行为规格（Spec）
isAlive = !removed；isPlayer = 类型判定
**易错点**：removed 表示已移除；isPlayer 是类型非状态。
## 4. 映射设计
- EntityFlags + is_alive + is_player_entity
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：4 组状态组合；
2. 变异测试：≥1 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/entity_flags.json：存活/玩家判定全部一致 |
| 变异测试 | 2/2 捕获（isAlive、isPlayer） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 玩家类型 | 虚函数 | 布尔字段 | 简化 |
## 8. 开放问题
- OPEN-Q-1：Player 的睡眠/状态效果等扩展判定。
