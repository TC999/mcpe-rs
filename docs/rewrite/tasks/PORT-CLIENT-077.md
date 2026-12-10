---
id: PORT-CLIENT-077
title: 手持物品 ID 重映射与图标 UV（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/held_item_id.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_held_item_id.rs
  - tests/golden/client/held_item_id.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-077.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/ItemInHandRenderer.cpp
  - cpp/handheld/src/world/level/tile/LeafTile.h
depends_on: [PORT-CLIENT-076]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-077 · 手持物品 ID 重映射与图标 UV

## 1. 目标

移植 renderItem 的 spare-slot 重映射（按 aux 区分图形）与 flat 图标 UV。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| cloth→200+aux、treeTrunk→216+aux、sapling→220+aux、slab→224+aux | ✅ |
| leaves→232+(aux & 3) | ✅ |
| 图标 UV：up=icon&15、vp=icon>>4、u/v 用 /256 且 +15.99 | ✅ |
| 3D 判定 `id<256 && tileCanRender` | ✅ |
| Tesselator/渲染 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    布料 200..215、木头 216..219、树苗 220..223、半砖 224..231、树叶 232..235（aux & 3）
    UV：u1 = up·16/256、u0 = u1+15.99/256、v0 = vp·16/256、v1 = v0+15.99/256
    3D：item.id < 256 且方块可渲染

**易错点**：树叶用 `aux & 3` 掩码（其余直接加 aux）；UV 的 +15.99（不是 16）；
`id < 256` 边界（256 走 flat）。

## 4. 映射设计

- `remap_item_id` + `item_icon_uv` + `uses_3d_render`
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：重映射 6 + UV 1 + 3D 5；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/held_item_id.json：重映射/UV/3D 判定全部一致 |
| 变异测试 | **8/8 捕获**（四个基数、leaves 掩码、UV 15.99、vp 移位、3D 边界） |
| 关键发现 | `id<256` 边界需 id=256 用例才可区分 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Tesselator 缓存 | RenderCall 复用 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：flat 物品的后续旋转/缩放（r=1.0 附近）。
