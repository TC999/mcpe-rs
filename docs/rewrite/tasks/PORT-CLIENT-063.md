---
id: PORT-CLIENT-063
title: 物品攻击/破坏基类（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/item_base.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_item_base.rs
  - tests/golden/client/item_base.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-063.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/Item.h
depends_on: [PORT-CLIENT-046]
equivalence: L0
estimate: 0.5d
---
# PORT-CLIENT-063 · 物品攻击/破坏基类
## 1. 目标
移植 Item 的 getAttackDamage/canDestroySpecial 基类默认值。
## 2. 范围边界
| 项 | 本卡 |
|---|---|
| getAttackDamage：默认值返回 | ✅ |
| canDestroySpecial：默认 false | ✅ |
| 各子类覆盖 | ❌ 依赖 Item 未移植 |
## 3. 行为规格（Spec）
getAttackDamage 返回字段值；canDestroySpecial 返回布尔
**易错点**：子类覆盖 base 返回值，基类只是默认。
## 4. 映射设计
- ItemBase + get_attack_damage + can_destroy_special
- 新增依赖：无；unsafe：无
## 5. 验收标准
1. golden 对拍：3 组基类值；
2. 变异测试：≥1 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。
## 6. 证据
| 项 | 结果 |
|---|---|
| 对拍 | client/item_base.json：攻击/破坏基类默认值全部一致 |
| 变异测试 | 2/2 捕获（攻击返回、破坏特殊判据） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |
## 7. 差异记录
| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 子类覆盖 | 各物品类 | 未实现 | 未移植 |
## 8. 开放问题
- OPEN-Q-1：武器/工具的攻击伤害计算。
