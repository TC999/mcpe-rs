---
id: PORT-CLIENT-107
title: 云层移动与 UV（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/cloud_plane.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_cloud_plane.rs
  - tests/golden/client/cloud_plane.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-107.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
depends_on: [PORT-CLIENT-106]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-107 · 云层移动与 UV

## 1. 目标

移植 renderClouds 的平面位置（三轴插值 + x 轴时间漂移 + floor 环绕）与格点范围。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| s=32、d=256/s=8、scale=1/2048 | ✅ |
| y 插值与 `y = 128 - yOffs + 0.33` | ✅ |
| `xo = 插值 + (ticks+alpha)·0.03`；**zo 无漂移** | ✅ |
| floor(xo/2048) 环绕 | ✅ |
| 格点范围 -s·d .. +s·d（步长 s） | ✅ |
| 顶点写入与纹理绑定 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    yOffs = old.y + (y - old.y)·alpha
    time = ticks + alpha
    xo = old.x + (x - old.x)·alpha + time·0.03（**z 不加漂移**）
    zo = old.z + (z - old.z)·alpha
    xOffs = floor(xo/2048)；xo -= xOffs·2048（floor 对负数向 -∞）
    y = 128 - yOffs + 0.33；uo = xo/2048；vo = zo/2048

**易错点**：**只有 x 轴有 `time·0.03` 的时间漂移，z 轴没有**（云只沿一个方向移动）；
环绕必须用 `Mth::floor`（对负数向 -∞），用 `as i32` 截断会在负坐标处偏移一格。

## 4. 映射设计

- CLOUD_* 常量 + CloudPlane/cloud_plane + cloud_grid_points
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组平面（含负坐标与跨环绕）+ 1 组格点统计；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/cloud_plane.json：5 组平面/格点全部一致 |
| 变异测试 | **13/13 捕获**（6 常量、yOffs 插值、z 加漂移、xo 漏漂移、floor→截断、环绕漏乘、uo 漏 scale、格点边界） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录 |

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 顶点/纹理 | Tesselator | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：云层高度可配置化（源码中 getCloudHeight 被注释）。
