---
id: PORT-CLIENT-034
title: 箱子屏：双面板布局 + 堆叠合并 + 按住比例搬运（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/chest_screen.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_chest.rs
  - tests/golden/gui/chest.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-034.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gui/screens/ChestScreen.cpp
  - cpp/handheld/src/client/gui/screens/ChestScreen.h
depends_on: [PORT-CLIENT-033]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-034 · 箱子屏

## 1. 目标

移植 `ChestScreen` 的可测逻辑：双面板（背包/箱子）布局、`FillingContainer::add` 的
「先并入同类栈、再填空槽」合并、`handleAddItem` 的按住比例取物与部分消耗。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 头部双标签与关闭按钮布局 | ✅ |
| `setupPane` 的背包/箱子面板矩形与包围盒 | ✅ |
| `add` 合并（先并入未满栈，再填空槽，超上限返回剩余） | ✅ |
| `handleAddItem`（`percent`/`heldMs` 规则、部分放入、`added` 判据、剩余量） | ✅ |
| 飞行物品动画、网络包、NinePatch 绘制 | ❌ 依赖未移植模块 |

## 3. 行为规格（Spec）

    面板：maxWidth = w/2 - Bx/2；列数 = /32；realBx = (w/2 - realWidth)/2；
      背包面板 y = 24+By、高 = h-6-6-24；箱子面板 x = 背包x + w/2；包围盒宽 = 两面板跨度
    合并：先对同 id 且未满的栈补满；再把剩余放入空槽（每槽至多 maxStack）；返回未放入数
    搬运：wanted = count*percent/100；若 wanted==0 或 heldMs < 200 则取 1；
      放入目标容器后 added = (moved != 0)；源槽剩余 = count - moved

**易错点**：`percent/100` 是整数除法（100 件 × 99% = 99 件）；
`heldMs < 200` 会把「按比例」降级为「取 1」；目标已满时 `added=false` 但源槽不变。

## 4. 映射设计

- `setup_layout` + `add_to_container` + `handle_add_item` + `ItemView`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：3 组布局 + 3 组合并 + 8 组搬运；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `gui/chest.json`：布局串、合并结果、搬运（含满槽/短按/比例边界）全部一致 |
| 变异测试 | **12/12 捕获**（列数基准、面板 y/高、箱子面板平移、包围盒、头部宽、合并补满、空槽上限、比例除、短按阈值、added、消耗量），`build/mutate_chest.py` |
| 关键发现 | 需要 **w=330** 的布局尺寸才能区分 `Bx/2` 与 `Bx`；比例除变异需「容量足够吃下 wanted」的用例才可观测 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录（Differences）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 网络同步/飞行物品 | 包与动画 | 未实现 | 网络与后端未接线 |
| 目标容器 | `FillingContainer` | `&mut [Option<ItemView>]` | 容器抽象简化 |

## 8. 开放问题

- **OPEN-Q-1**：`PaneCraftingScreen` 与合成网格。
