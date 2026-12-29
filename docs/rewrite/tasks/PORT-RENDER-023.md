---
id: PORT-RENDER-023
title: TileRenderer::renderTile(SHAPE_BLOCK) + renderBlock（掉落物/TNT/下落方块的地基，L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/tile_renderer.rs
  - crates/mc-render/tests/golden_tile_block.rs
  - tests/golden/render/tile_block.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-023.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
  - cpp/handheld/src/client/renderer/TileRenderer.h
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-RENDER-002]
equivalence: L0
estimate: 0.5d
---

# PORT-RENDER-023 · TileRenderer::renderTile / renderBlock

## 1. 目标

为掉落物/TNT/下落方块渲染提供「按方块中心渲染一个立方体」的两个地基函数：
`render_tile_block`（源 `renderTile` 的 `SHAPE_BLOCK` 分支）与 `render_block`（源 `renderBlock`，世界坐标 + 邻面亮度）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `render_tile_block`：以原点为中心渲染完整方块（6 面） | ✅ |
| `render_block`：世界坐标 `x,y,z` 的方块，按邻面亮度着色（0.5/1.0/0.8/0.6） | ✅ |
| `renderTile` 其它形状（十字/茎/仙人掌/楼梯/栅栏/门/床） | ❌ 后续卡 |
| 纹理索引查询（`tile_texture`/多面纹理） | ❌ 调用方传入 6 面纹理 |

## 3. 行为规格（Spec）

    render_tile_block(t, shape, tex[6], tint):
      addOffset(-0.5, -0.5, -0.5)
      begin_quads; color(tint);
      down/up/north/south/west/east 六面（tex[0..6]）
      end; addOffset(+0.5, +0.5, +0.5)

    render_block(t, level, shape, tex[6], x, y, z):
      begin_quads;
      center = level.get_brightness(x, y, z)
      down : br = max(center, level.get_brightness(x, y-1, z)); color(0.5*br)
      up   : br = max(center, level.get_brightness(x, y+1, z)); color(1.0*br)
      north: br = max(center, level.get_brightness(x, y, z-1)); color(0.8*br)
      south: br = max(center, level.get_brightness(x, y, z+1)); color(0.8*br)
      west : br = max(center, level.get_brightness(x-1, y, z)); color(0.6*br)
      east : br = max(center, level.get_brightness(x+1, y, z)); color(0.6*br)
      end

**易错点**：
- 源的 `renderTile` 在 `begin()` **之前**调用 `t.color(0xff,0xff,0xff)`，而 `begin()` 会重置 `hasColor=false`；
  最终颜色来自 GL 当前颜色（`glColor4f`），本实现以显式 `tint` 参数推导顶点色；
- `render_block` 的六个面偏移是 `-0.5`（以 `x,y,z` 为中心），且每个面传入 `(-0.5,-0.5,-0.5)` 作为基址；
- 亮度取 `max(center, neighbor)`，不是单纯邻居；
- 面顺序必须是 Down → Up → North → South → West → East。

## 4. 映射设计

- `tile_renderer.rs` 新增 `render_tile_block` / `render_block`，复用现有 `render_face_*`；
- 新增 golden `render/tile_block.json`（C++ 侧 `make_tile_block_cases()` 复刻两个函数）；
- 新增依赖：无；unsafe：无。

## 5. 验收标准

1. golden 对拍覆盖：`tile_block`（tint 1/0.5/0）、`render_block`（均匀亮度 / 渐变邻面亮度）共 5 例；
2. 变异测试 ≥6 全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden | `tests/golden/render/tile_block.json` **6 例**：`tile_block_white/half/zero/channels`（tint 1 / 0.5 / 0 / 非对称）、`render_block_uniform`（全 1.0 亮度）、`render_block_gradient`（center 0.5 + 邻面 0.1..0.6）；逐顶点位串一致 |
| 变异 | `python build/mutate_tile_block.py` → **8/8 捕获**（offset 未复原、tint 通道错、DOWN/UP/WEST/EAST 亮度系数、NORTH 不取 max(center)、面顺序调换） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（265 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 顶点色来源 | `begin()` 前 `t.color()` 被重置，实际由 GL 当前颜色着色 | 显式 `tint` 参数（调用方传 glColor 等价物） | 无 GL 固定管线状态 |
| 纹理索引 | 内部 `tile->getTexture(face,data)` | 调用方传入 6 面纹理 | Tile 对象未移植 |
| `updateDefaultShape` | 每个方块自行更新形状 | 调用方传 `FaceParams` | 同上 |

## 8. 开放问题

- **OPEN-Q-1**：`renderTile` 的其它形状（cross/stem/cactus/rows/stairs/fence/fence_gate）按需扩展；
- **OPEN-Q-2**：全屏的 `EntityTileRenderer`（动画方块，如水流/熔岩/传送门）不在本卡。
