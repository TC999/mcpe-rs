---
id: PORT-CLIENT-050
title: 合成按钮悬停判定（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/craft_button.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_craft_button.rs
  - tests/golden/client/craft_button.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-050.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/crafting/PaneCraftingScreen.cpp
depends_on: [PORT-CLIENT-049]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-050 · 合成按钮悬停判定

## 1. 目标

移植 `CraftButton::renderBg` 的触摸屏悬停判定：坐标边界检查。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `craft_button_hovered`：active/触摸屏/按下/坐标边界 | ✅ |
| 按钮绘制、NinePatch | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    !active → false；非触摸屏 → false；触摸屏则 down && xm∈[x,x+w) && ym∈[y,y+h)

**易错点**：仅触摸屏才有悬停判定（鼠标不用 hovered）；边界是 `>=` 左闭、`<` 右开。

## 4. 映射设计

- `craft_button_hovered`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：8 组悬停（含边界）；
2. 变异测试：≥4 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/craft_button.json`：悬停判定含边界全部一致 |
| 变异测试 | **5/5 捕获**（active、触摸屏、down、x 边界、y 边界），`build/mutate_craft_button.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| NinePatch 绘制 | GL 调用 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：`ItemPane` 的物品图标渲染与选中高亮。
