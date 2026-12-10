---
id: PORT-CLIENT-057
title: 容器空槽分配（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/free_slot.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_free_slot.rs
  - tests/golden/client/free_slot.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-057.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/inventory/FillingContainer.cpp
depends_on: [PORT-CLIENT-056]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-057 · 容器空槽分配
## 1. 目标
移植 FillingContainer::getFreeSlot 与 add：找第一个空槽、放入并清空 count。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| getFreeSlot：从 linked 槽到 items.size() 找空槽 | ✅ |
| add：空槽 clone 物品、count=0、linkEmptySlot | ✅ |
| 无空槽返回 -1 并保留 count | ✅ |
| 物品克隆、linkEmptySlot | ❌ 依赖 Item 未移植 |
## 3. 行为规格（Spec）
getFreeSlot：linked..size 中第一个 items[i] 空 → 返回 i；否则 -1
add：空槽 → clone 物品、count=0、linkEmptySlot、返回 true；无空槽 → 返回 false（count 保留）
**易错点**：起始槽是 numLinkedSlots（linked 前不找）；空槽需 linked 前有空槽才可区分起始槽判据。
## 4. 映射设计
- get_free_slot + add_to_free_slot + FreeSlotResult
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：3 组空槽 + 2 组 add（含无空槽）；
2. 变异测试：≥3 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/free_slot.json：空槽定位与 add 分支全部一致 |
| 变异测试 | 4/4 捕获（起始槽、空判定、add count、add 无槽返回） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品克隆/linkEmptySlot | 真实操作 | 简化 | Item 未移植 |
## 8. 开放问题
- OPEN-Q-1：FillingContainer 的链表压缩与释放。
