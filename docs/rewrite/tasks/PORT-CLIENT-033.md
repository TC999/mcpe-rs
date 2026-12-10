---
id: PORT-CLIENT-033
title: 熔炉屏：三槽位布局 + 燃料/原料判定 + 选中/取下（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/furnace_screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_furnace.rs
  - tests/golden/gui/furnace.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-033.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/FurnaceScreen.cpp
  - cpp/handheld/src/world/level/tile/entity/FurnaceTileEntity.h
depends_on: [PORT-CLIENT-032]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-033 · 熔炉屏

## 1. 目标

移植 `FurnaceScreen` 的可测逻辑：三槽位（原料/燃料/结果）与关闭按钮布局、
`isAllowed` 的燃料/原料判定、`canMoveToFurnace` 的堆叠规则、`updateItems` 的可搬运物品筛选，
以及 `buttonClicked` 的选中与再次点击取下。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 布局：`maxWidth = width/2 - 2*Bx`、三槽位与描述宽度、关闭按钮 | ✅ |
| `isAllowed`：燃料槽看 burn duration、原料槽看配方结果 | ✅ |
| `canMoveToFurnace`：空槽可放；否则需同 id 且未满 | ✅ |
| `updateItems`：燃料优先、按 id 去重、跳过快捷栏 | ✅ |
| `buttonClicked`：结果槽不可选中；同槽再点触发取下 | ✅ |
| 熔炼进度动画、配方表、NinePatch 绘制 | ❌ 依赖未移植的配方/渲染模块 |

## 3. 行为规格（Spec）

    布局：ITEM_SIZE=32；maxWidth = w/2-20；cx = pane.x+pane.w；space = (w-cx) - (2*slotW+40)；
      margin = space/2；槽位 x = cx+margin（左列）/ w-margin-slotW（结果列）；
      原料 y=36、燃料 y=36+20+slotH、结果 y = 两者中点；descWidth = min(90, w-bx1+24-4)
    isAllowed：selectedSlot==FUEL → 物品可作燃料；==INGREDIENT → 有配方结果；否则 false；索引越界或为空 false
    canMoveToFurnace：先 isAllowed；熔炉槽为空 → true；否则同 id 且 count < maxStack
    updateItems：仅背包 index ≥ 9；先匹配燃料列表、再匹配原料列表，命中即加入且不重复
    buttonClicked：id∈[0,2] 才处理；结果槽不改变选中；选中前后相同 → 取下

**易错点**：`maxWidth` 用的是 `width/2`（与盔甲屏的 `width/1.8` 不同）；
结果槽**不可选中**，但仍会在「同槽再点」判定里参与；燃料优先匹配会决定物品归类。

## 4. 映射设计

- `setup_positions` + `FurnaceState`（物品/槽位/选中/重建）+ `ItemView`（含 is_fuel/has_recipe 输入）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：2 组布局 + 去重筛选（含快捷栏干扰项）+ 6 组 allowed/canMove + 6 步点击；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/furnace.json`：布局串、筛选结果、allowed/canMove 矩阵、点击状态全部一致 |
| 变异测试 | **12/12 捕获**（宽用 width、面板 y、右侧间距、燃料 y、结果 y、描述宽、两种槽位判定、堆叠上限、空槽、结果槽可选中、快捷栏跳过），`build/mutate_furnace.py` |
| 关键发现 | 「燃料优先」在按 id 去重下与「原料优先」输出完全一致（等价变异，已剔除）；快捷栏干扰项才可验证 index≥9 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 配方/燃料表 | `FurnaceRecipes`/`isFuel` | 物品视图上的布尔输入 | 配方系统未移植 |
| 熔炼进度条、NinePatch | GL 绘制 | 未实现 | 后端/贴图未接线 |

## 8. 开放问题

- **OPEN-Q-1**：Chest 屏与 `FillingContainer` 的堆叠合并。
