---
id: PORT-CLIENT-054
title: 容器 getItem 边界与链映射（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/filling_container.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_filling_container.rs
  - tests/golden/client/filling_container.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-054.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/inventory/FillingContainer.cpp
depends_on: [PORT-CLIENT-034]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-054 · 容器 getItem
## 1. 目标
移植 FillingContainer::getItem：越界判定、链/实槽索引、容器大小。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| getContainerSize：返回 numTotalSlots | ✅ |
| getItem：越界 → NULL；链/实槽映射 | ✅ |
| 链表结构、getLinked | ❌ 依赖容器内部 |
## 3. 行为规格（Spec）
getContainerSize = numTotalSlots（固定）
getItem：slot<0 或 slot>=numTotalSlots → NULL；slot>=numLinkedSlots → items[slot]；否则 links[slot] 映射
**易错点**：越界上界与链/实槽边界（=）为等价变异；物品 id 0 是有效物品（非空）。
## 4. 映射设计
- FillingContainer + container_size + get_item
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：大小 1 组 + getItem 8 组；
2. 变异测试：≥1 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/filling_container.json：getItem 各分支全部一致 |
| 变异测试 | 2/2 捕获（越界下界、links 映射） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 链表结构 | 复杂链表 | Vec 简化 | 容器内部未移植 |
## 8. 开放问题
- OPEN-Q-1：链表压缩与释放（compressLinkedSlotList/release）。
