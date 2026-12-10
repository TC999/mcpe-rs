---
id: PORT-CLIENT-051
title: 物品面板文本颜色（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/item_text_color.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_item_text_color.rs
  - tests/golden/client/item_text_color.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-051.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/components/ItemPane.cpp
depends_on: [PORT-CLIENT-037, PORT-CLIENT-012]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-051 · 物品面板文本颜色

## 1. 目标

移植 `ItemPane::renderBatch` 的文本颜色决策：canCraft 时的 active 色，否则 inactive 双色。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `item_text_color`：canCraft → active；否则 inactive+shadow | ✅ |
| 三个 rgb 常量 | ✅ |
| 文本绘制、阴影、缩放 | ❌ 依赖 Font/Tesselator 已覆盖 |

## 3. 行为规格（Spec）

    canCraft：主色=shadow=RGB_ACTIVE(0xfff0f0f0)
    否则：主色=RGB_INACTIVE(0xc0635558)、shadow=RGB_INACTIVE_SHADOW(0xc0aaaaaa)

**易错点**：canCraft 时主色与阴影同色；inactive 时主色与阴影不同；
rgb 常量超过 i32 需用 u32。

## 4. 映射设计

- `item_text_color` + 三个 rgb 常量
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：canCraft/inactive 两组颜色；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/item_text_color.json`：两种颜色决策全部一致 |
| 变异测试 | **5/5 捕获**（canCraft 判据、active/inactive 色、两种阴影），`build/mutate_item_text_color.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 文本绘制/缩放 | Font/Tesselator | 未实现 | 已由 PORT-CLIENT-005/011 覆盖 |

## 8. 开放问题

- **OPEN-Q-1**：`ItemPane` 的物品图标渲染（renderGuiItem 调用链）。
