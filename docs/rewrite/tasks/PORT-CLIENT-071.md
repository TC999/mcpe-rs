---
id: PORT-CLIENT-071
title: 液体纹理选择（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/liquid_texture.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_liquid_texture.rs
  - tests/golden/client/liquid_texture.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-071.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/LiquidTile.h
depends_on: [PORT-CLIENT-070]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-071 · 液体纹理选择

## 1. 目标

移植 LiquidTile::getTexture：顶/底面用静态纹理，侧面用流动纹理。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| face 0/1（顶/底）→ tex | ✅ |
| face 2..5（侧面）→ tex+1 | ✅ |
| 纹理图集 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    face==0 或 face==1 → tex；否则 tex+1

**易错点**：只有**顶面和底面**用静态纹理（face 0/1），四个侧面都用流动纹理 tex+1。

## 4. 映射设计

- `liquid_texture`（tex, face）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：6 个面；
2. 变异测试：≥2 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/liquid_texture.json：6 面纹理全部一致 |
| 变异测试 | 3/3 捕获（face 判据、侧面偏移、顶面纹理） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 纹理图集 | GL 纹理 | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：流动纹理的 UV 滚动动画。
