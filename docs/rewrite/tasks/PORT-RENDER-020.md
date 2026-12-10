---
id: PORT-RENDER-020
title: 手持物渲染变换：HumanoidMobRenderer::additionalRendering 四分支（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_render.rs
  - crates/mc-render/src/transform.rs
  - crates/mc-render/tests/golden_held_item.rs
  - tests/golden/render/held_item.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-020.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/HumanoidMobRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/HumanoidMobRenderer.h
depends_on: [PORT-RENDER-017, PORT-RENDER-018]
equivalence: L0
estimate: 0.5d
---

# PORT-RENDER-020 · 手持物渲染变换

## 1. 目标

移植 `HumanoidMobRenderer::additionalRendering`（`HumanoidMobRenderer.cpp:33-71`）的四个物品分支：
以右臂 `translateTo(1/16)` 为基准，按物品类型施加平移/旋转/缩放，最后调用 `renderItem`。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 四分支（方块 / 弓 / 手持装备 / 其他）变换序列 | ✅ |
| 无手持物直接返回 | ✅ |
| `ItemKind` 分类（id<256 && canRender / bow / isHandEquipped） | 作为输入枚举（Item/Tile 未移植） |
| `ItemInHandRenderer::renderItem` 实际绘制 | ❌ 记 `renderItem` 标记，后续卡 |

## 3. 行为规格（Spec）

    additionalRendering:
      push；arm0.translateTo(1/16)；translate(-1/16, 7/16, 1/16)
      Block：s=8/16；translate(0, 3/16, -5/16)；s*=0.75；rotate(20,1,0,0)；rotate(45,0,1,0)；scale(s,-s,s)
      Bow：s=10/16；translate(0, 2/16, 5/16)；rotate(-20,0,1,0)；scale(s,-s,s)；rotate(-100,1,0,0)；rotate(45,0,1,0)
      HandEquipped：s=10/16；translate(0, 3/16, 0)；scale(s,-s,s)；rotate(-100,1,0,0)；rotate(45,0,1,0)
      Other：s=6/16；translate(4/16, 3/16, -3/16)；scale(s,s,s)；rotate(60,0,0,1)；rotate(-90,1,0,0)；rotate(20,0,0,1)
      renderItem；pop

**易错点**：Bow 分支 **先 scale 再两次 rotate**；HandEquipped 同样先 scale；Other 的 scale 是三轴同号。

## 4. 映射设计

- `HeldItemKind { Block, Bow, HandEquipped, Other }` + `Option` 表示无手持物
- `render_held_item(arm0: &ModelPart, kind, stack)`；新增 `Op::RenderItem` 标记
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 分支 + 无物品（空轨迹）；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | `render/held_item.json`：4 分支逐操作一致（含 arm0.translateTo 的 z/y/x 旋转）+ 无物品空轨迹 |
| 变异测试 | **8/8 捕获**（方块缩放/位移、弓首旋转/角、默认缩放、基准平移、默认旋转、renderItem 标记），`build/mutate_held_item.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 物品分类 | 读 `Item`/`Tile` 静态表 | 调用方传 Kind | Item/Tile 未移植 |
| `renderItem` | 绘制物品模型 | 仅标记 | `ItemInHandRenderer` 未移植 |

## 8. 开放问题

- **OPEN-Q-1**：`ItemInHandRenderer`（第一人称手部与物品模型）另行成卡。
