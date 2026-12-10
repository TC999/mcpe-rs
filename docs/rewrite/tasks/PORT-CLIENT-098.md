---
id: PORT-CLIENT-098
title: 床顶面 UV 旋转（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/bed_geom.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_bed_geom.rs
  - tests/golden/client/bed_geom.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-098.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-097]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-098 · 床顶面 UV 旋转

## 1. 目标

移植 tesselateBedInWorld 的床顶面 UV 按方向旋转。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| UV 基值 u1/v1 用 `+16`（非 15.99） | ✅ |
| 默认 WEST 不旋转 | ✅ |
| SOUTH 顺时针 90 度、NORTH 逆时针 90 度 | ✅ |
| EAST 180 度（NORTH + SOUTH 叠加） | ✅ |
| 床板侧面几何 | ❌ 后续卡 |

## 3. 行为规格（Spec）

    基值：u0=xt/256、u1=(xt+16)/256、v0=yt/256、v1=(yt+16)/256
    SOUTH：tru=u0、tlv=v1、blu=u1、brv=v0
    NORTH：tlu=u1、trv=v1、bru=u0、blv=v0
    EAST：先做 NORTH 的 4 处改动，再做 SOUTH 的 4 处改动（共 8 处）

**易错点**：床的 UV 用 `+16`（不是常见的 `+15.99`/`+16-0.01`）；
EAST 是 **NORTH 与 SOUTH 两组改动的叠加**（8 个变量全部被改写），不是独立一套。

## 4. 映射设计

- BedTopUv + bed_uv_base + bed_top_uv
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 方向 UV + 1 组基值；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/bed_geom.json：4 方向 UV + 基值全部一致 |
| 变异测试 | **11/11 捕获**（两基值、SOUTH 4 处、NORTH 4 处、EAST 缺叠加） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 床板/床垫顶点 | Tesselator | 未实现 | 后续卡 |

## 8. 开放问题

- **OPEN-Q-1**：床板底面与四个侧面的顶点几何。
