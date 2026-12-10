---
id: PORT-CLIENT-006
title: 拾取判定：GameRenderer::pick 的射程/实体/边缘面逻辑（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/pick.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_pick.rs
  - tests/golden/client/pick.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-006.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
  - cpp/handheld/src/world/phys/AABB.h
  - cpp/handheld/src/world/phys/Vec3.h
depends_on: [PORT-CLIENT-005, PORT-WORLD-020]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-006 · 拾取判定

## 1. 目标

移植 `GameRenderer::pick`（`GameRenderer.cpp:648-736`）的纯逻辑：射程/距离选择、
实体最近命中（含包含起点优先）、以及无命中时低头命中脚下方块边缘的面重映射。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 创造射程 12 / 生存 `dist` 截断 3 | ✅ |
| `pv = dir*range`、`to = from + pv` | ✅ |
| 实体选择（`contains` 优先、`clip` 最近、不可拾取跳过） | ✅ |
| 低头 `dir.y < -0.7` 的边缘 face（x 轴 4/5、z 轴 2/3） | ✅ |
| `Level::clip` / `getEntities` / `updateFreeformPickDirection` 的 unproject | ❌ 作为输入 / 需 GL 矩阵，后续卡 |

## 3. 行为规格（Spec）

    range0 = pickRange；dist = 命中距离（无命中则 range0）
    creative → range = 12；否则 dist = min(dist,3)，range = dist
    pv = dir * range；to = from + pv
    实体：跳过 !pickable；bb.grow(rr)；
      contains(from) → nearest>=0 时选中并把 nearest 置 0；
      否则 clip(from,to) 命中 → dd < nearest || nearest == 0 时选中
    有选中 → nearest < dist 时采用
    无选中且 isPicking 且无方块命中且 dir.y < -0.7 且脚下命中 → indirect + face

**易错点**：`contains` 分支把 nearest 置 0，会让**后续**裁剪命中覆盖它；
边缘 face 只比较 **|x| 与 |z|**，不看 y。

## 4. 映射设计

- `PickInput`/`PickResult`/`PickEntity`；AABB/Vec3/HitResult 复用 mc-world（PORT-WORLD-016/020）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：14 用例覆盖射程/截断/实体/阈值/面编号；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | `client/pick.json`：14 用例的 range/dist/pv/to/entity/indirect/face/hasHit 全部一致 |
| 变异测试 | **10/10 捕获**（射程、截断阈值、命中距离、pv、contains 优先、最近比较、低头阈值、x/z 面编号、pickable 跳过），`build/mutate_pick.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Level::clip`/`getEntities` | 读 Level | 输入 | Level 未移植 |
| freeform unproject | GLU 反投影 | 未实现 | 需 GL 矩阵栈，后续卡 |

## 8. 开放问题

- **OPEN-Q-1**：`updateFreeformPickDirection` 的 unproject 与相机矩阵。
