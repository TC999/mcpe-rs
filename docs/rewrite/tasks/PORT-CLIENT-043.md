---
id: PORT-CLIENT-043
title: 锄头耕地转换（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/hoe_item.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_hoe.rs
  - tests/golden/client/hoe.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-043.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/item/HoeItem.cpp
depends_on: [PORT-CLIENT-042]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-043 · 锄头耕地转换

## 1. 目标

移植 `HoeItem::useOn` 的耕地转换：耕地条件（`face != 0 && 上方空 && (草|泥土)`）、客户端短路、
种子掉落分支（草地 1/8）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 耕地条件：`face != 0`、`above == 0`、目标为草或泥土 | ✅ |
| 客户端短路（返回 true 无种子） | ✅ |
| 种子掉落：草 + 随机 1/8 | ✅ |
| 音效/伤害/`setTile`/实体生成 | ❌ 依赖 Level 后端 |

## 3. 行为规格（Spec）

    face != 0 || above != 0 → 失败；目标非草非土 → 失败；
    客户端 → 成功无种子；否则草 + 随机命中 → 种子

**易错点**：耕地判定是 `face == 0 && above == 0 && (草 || 土)`（face 与 above 都要满足）；
客户端短路在服务端**不**生成种子；种子条件是草（泥土不种）。

## 4. 映射设计

- `hoe_use_on`（含 TILE_GRASS/DIRT/FARMLAND/SEEDS_WHEAT 常量）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：7 组耕地/种子用例；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/hoe.json`：耕地判定、客户端短路、种子掉落全部一致 |
| 变异测试 | **6/6 捕获**（face 判据、上方判据、目标类型 `且`/`或`、客户端返回、种子草/泥土、随机取反），`build/mutate_hoe.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 随机种子掉落坐标 | `nextFloat` 散布 | 布尔随机命中 | 随机坐标无法对拍，只保留 1/8 分支 |
| 音效/伤害/实体 | 真实副作用 | 未实现 | Level 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：其余物品子类（FlintAndSteel、HangingEntity 等）的 useOn。
