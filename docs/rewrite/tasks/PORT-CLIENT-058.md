---
id: PORT-CLIENT-058
title: 快捷栏选中槽（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/selection_slot.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_selection_slot.rs
  - tests/golden/client/selection_slot.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-058.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/player/Inventory.cpp
depends_on: [PORT-CLIENT-055]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-058 · 快捷栏选中槽

## 1. 目标

移植 Inventory 的选中槽：selectSlot 越界检查、getSelectionSize。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| selectSlot：0<=slot<9 才更新选中 | ✅ |
| getSelectionSize：恒 9 | ✅ |
| moveToSelectedSlot 链映射 | ❌ 已由 FillingContainer 覆盖 |

## 3. 行为规格（Spec）

    slot 合法（0<=slot<9）→ 更新选中；否则保留原选中；getSelectionSize = 9

**易错点**：上界是 `<` 9（slot 9 越界）；下界是 `>=` 0。

## 4. 映射设计

- `select_slot` + `get_selection_size`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 组选中 + 大小 1 组；
2. 变异测试：≥2 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/selection_slot.json：选中槽越界与大小全部一致 |
| 变异测试 | 3/3 捕获（上界、下界、大小返回） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| moveToSelectedSlot | 链映射 | 简化 | 已由容器覆盖 |

## 8. 开放问题

- **OPEN-Q-1**：Player 的 isSleeping/isAlive 等实体判定。
