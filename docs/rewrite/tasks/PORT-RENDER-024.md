---
id: PORT-RENDER-024
title: ItemRenderer / TntRenderer / FallingTileRenderer 几何烘焙（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/entity_special_render.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/entity_special_render.rs
  - docs/rewrite/tasks/PORT-RENDER-024.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/ItemRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/TntRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/FallingTileRenderer.cpp
  - cpp/handheld/src/world/level/tile/TntTile.h
depends_on: [PORT-RENDER-023]
equivalence: L1
estimate: 0.5d
---

# PORT-RENDER-024 · ItemRenderer / TntRenderer / FallingTileRenderer 几何烘焙

## 1. 目标

为掉落物、点燃 TNT、下落方块提供顶点烘焙入口：
`render_item_entity`（源 `ItemRenderer::render` 的平面图标 + 3D 方块两路径）、
`render_tnt`（源 `TntRenderer::render` 主通道）、`render_falling_tile`（源 `FallingTileRenderer::render`）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 掉落物：3D 方块路径（`id<256 && canRender`）与平面图标路径；count 1~4；`random.setSeed(187)` 偏移 | ✅ |
| TNT：引信 <10 的放大（`g^4`）、亮度 tint | ✅ |
| 下落方块：`render_block` + 平移 | ✅ |
| TNT 白闪叠加（`GL_TEXTURE_2D` 关 + `SRC_ALPHA/DST_ALPHA` 混合） | ❌ 后续卡（差异登记） |
| 物品图标索引（`Item::getIcon` / `getAtlasPos`） | ❌ 调用方传入 icon 与纹理名 |

## 3. 行为规格（Spec）

    render_item_entity(in):
      rnd = MersenneTwister(seed=187)
      bob = sin((age+a)/10 + bobOffs)*0.1 + 0.1; spin = ((age+a)/20 + bobOffs)*RADDEG
      count = 4 if count>20 else 3 if >5 else 2 if >1 else 1
      translate(x, y+bob, z)
      if is_block_3d:
        rotate(spin, 0,1,0); tint = brightness (sand/sandstone *0.8)
        s = 0.25 (cross/torch 0.5); scale(s,s,s)
        for i in 0..count: (i>0: push + random offset (±0.2/s)); render_tile_block; pop
      else:
        scale(0.5,0.5,0.5); quad UV from icon; for i in 0..count:
          (i>0: random offset ±0.3); rotate(180 - playerRotY, 0,1,0); 4 顶点 quad

    render_tnt(life, a, x,y,z, brightness):
      translate(x,y,z)
      if life - a + 1 < 10: g = clamp(1 - (life-a+1)/10, 0, 1); g=g*g; g=g*g; s=1+g*0.3; scale(s,s,s)
      render_tile_block(tnt 形状, tnt 纹理, tint=brightness)

    render_falling_tile(level, shape, tex, ex,ey,ez):
      render_block(level, shape, tex, floor(ex), floor(ey), floor(ez)) 的顶点整体平移 (ex,ey,ez)

## 4. 映射设计

- 新模块 `mc-render/src/entity_special_render.rs`：三个纯函数 + `ItemRenderInput`；
- 复用 `model_bake::transform_vertex`（列主序 MV 变换）；`TileRenderer::render_tile_block` / `render_block`（023）；
- 无新依赖；无 unsafe。

## 5. 验收标准

1. 掉落物平面路径：count 1→6 顶点、count 2→12、count 3→18、count 4→24，UV 与图标格一致；
2. 掉落物 3D 路径：count 1 为 36 顶点（6 面 × 6）；
3. TNT：`life-a+1 >= 10` 不缩放、`<10` 按 `g^4` 缩放；顶点数 36；
4. 下落方块：36 顶点，整体平移 `(ex,ey,ez)`；
5. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-render/tests/entity_special_render.rs` **6/6**：平面图标 count 1/2/6/21 → 6/12/18/24 顶点；图标 UV 对应图集格；3D 方块单份 36 顶点；TNT `life-a+1>=10` 不缩放、`<10` 按 `g^4` 缩放（s=1.00768）；下落方块整体平移；bob = 0.1 → y=64.225 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（266 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| TNT 白闪叠加 | 关纹理 + 混合再画一遍 | 不实现 | 需 GPU 混合状态；主通道已烘焙 |
| 图标/纹理查表 | `Item::getIcon` / `Tile::getTexture` | 调用方传入 | Item/Tile 运行时对象未移植 |
| 掉落物的 `random` | 全局 `Random` 实例 `setSeed(187)` | 每次调用新建 MT19937(187) | 无全局状态；序列等价 |

## 8. 开放问题

- **OPEN-Q-1**：`ItemRenderer` 的 `playerRotY` 来自 `EntityRenderDispatcher::prepare`；窗口侧传相机 yaw。
- **OPEN-Q-2**：掉落物 3D 路径的 `renderItem` → `ItemInHandRenderer::renderItem` 本卡直接复用 `render_tile_block`（等价 `renderTile` 的 SHAPE_BLOCK）。
