---
id: PORT-CLIENT-055
title: 容器空槽计数（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/container_count.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_container_count.rs
  - tests/golden/client/container_count.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-055.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/inventory/FillingContainer.cpp
depends_on: [PORT-CLIENT-054]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-055 · 容器空槽计数
## 1. 目标
移植 FillingContainer 的空槽计数：getNumEmptySlots、getNumLinkedSlots。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| getNumEmptySlots：从 linked 槽到 items.size() 空计数 | ✅ |
| getNumLinkedSlots：返回 numLinkedSlots | ✅ |
| 空槽检测（isNull） | ❌ 依赖 Item 未移植 |
## 3. 行为规格（Spec）
getNumEmptySlots：numLinkedSlots..items.size() 中 items[i] 空或 isNull 计数；
getNumLinkedSlots = numLinkedSlots
**易错点**：计数从 numLinkedSlots 开始（不含链槽）；物品 id 0 是有效物品（非空）。
## 4. 映射设计
- num_empty_slots + num_linked_slots
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：空槽 2 组 + 链槽 1 组；
2. 变异测试：≥2 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/container_count.json：空槽/链槽计数全部一致 |
| 变异测试 | 3/3 捕获（起始槽、空判定、linked 返回） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| isNull | ItemInstance 方法 | Option 空 | Item 未移植 |
## 8. 开放问题
- OPEN-Q-1：getSlotWithRemainingSpace 的剩余空间匹配。
