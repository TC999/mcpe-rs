---
id: PORT-CLIENT-083
title: 茎秆与火把几何（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/stem_torch.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_stem_torch.rs
  - tests/golden/client/stem_torch.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-083.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-CLIENT-082]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-083 · 茎秆与火把几何

## 1. 目标

移植 tesselateStemInWorld 的连接分支与 tesselateTorch 的 UV 参数。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 茎秆：dir<0 单段（yy1）；dir>=0 两段（0.5 + 方向段） | ✅ |
| 茎秆 y 偏移 -1/16 | ✅ |
| 火把 UV：xt=(tex&0xf)<<4、yc=tex&0xf0、u/v `/256`、`+15.99` | ✅ |
| 火把小十字 UV 偏移：uc0 +7/256、vc0 +6/256、uc1 +9/256、vc1 +8/256 | ✅ |
| 火把 r=1/16、h=10/16 | ✅ |
| 顶点生成 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    茎秆：connectDir<0 → [yy1 段]；否则 → [0.5 段, yy1 方向段]
    火把：u0=xt/256、u1=(xt+15.99)/256；小十字 uc0=u0+7/256、vc0=v0+6/256、uc1=u0+9/256、vc1=v0+8/256
    常量：TORCH_RADIUS=1/16、TORCH_HEIGHT=10/16

**易错点**：火把小十字的 4 个偏移各不相同（7/6/9/8），不是对称的；
茎秆 y 是 `y - 1/16`（下沉）。

## 4. 映射设计

- `StemPart` + `stem_parts` + `stem_y_offset` + `TorchUv`/`torch_uv` + 常量
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：茎秆 2 + y 偏移 1 + 火把 UV 1 + 常量 1；
2. 变异测试：≥8 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/stem_torch.json：茎秆分支/火把 UV/常量全部一致 |
| 变异测试 | **12/12 捕获**（分支、三段高度、方向标志、y 偏移、4 个 UV 偏移、2 常量、15.99） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 顶点生成 | Tesselator | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：Ladder/Door/Stairs/Fence 的几何。
