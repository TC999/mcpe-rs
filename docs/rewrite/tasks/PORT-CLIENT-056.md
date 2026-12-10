---
id: PORT-CLIENT-056
title: 容器剩余空间匹配（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/slot_remaining.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_slot_remaining.rs
  - tests/golden/client/slot_remaining.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-056.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/inventory/FillingContainer.cpp
depends_on: [PORT-CLIENT-055]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-056 · 容器剩余空间匹配
## 1. 目标
移植 getSlotWithRemainingSpace：找第一个可合并的同 id 槽位。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| id 相同、可堆叠、未满、容器上限、aux 匹配 | ✅ |
| 空槽跳过、返回第一个命中 | ✅ |
| isStackable 语义 | ❌ 已由 PORT-CLIENT-045 覆盖 |
## 3. 行为规格（Spec）
找 items 中第一个满足：id 相同 && isStackable() && count < maxStack && count < 容器 maxStack && (!stackedByData || aux 相同) 的槽；否则 -1
**易错点**：满槽判据与容器上限在 count==max==container 时联合被挡；需 max_stack < container 的满槽才可单独区分满槽判据。
## 4. 映射设计
- SlotItem + slot_with_remaining_space
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：3 组基准 + 3 组判据专项；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/slot_remaining.json：基准与判据专项全部一致 |
| 变异测试 | 6/6 捕获（id、空槽、isStackable、满槽、容器上限、aux） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| isStackable | Item 方法 | 字段输入 | 已由 045 覆盖 |
## 8. 开放问题
- OPEN-Q-1：getFreeSlot 的空槽分配。
