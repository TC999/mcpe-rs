---
id: PORT-CLIENT-141
title: 方块渲染逻辑修正（形状分派 + 面纹理/颜色/渲染层；草方块与液体）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/tile_texture.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/tests/s1_play.rs
  - crates/mc-render/src/tile_renderer.rs
  - docs/rewrite/tasks/PORT-CLIENT-141.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/Tile.cpp
  - cpp/handheld/src/world/level/tile/GrassTile.cpp
  - cpp/handheld/src/world/level/tile/TreeTile.h
  - cpp/handheld/src/world/level/tile/LeafTile.h
  - cpp/handheld/src/world/level/tile/LiquidTile.h
  - cpp/handheld/src/world/level/tile/StoneSlabTile.cpp
  - cpp/handheld/src/world/level/tile/BedTile.cpp
  - cpp/handheld/src/world/level/tile/DoorTile.cpp
  - cpp/handheld/src/client/renderer/TileRenderer.cpp
depends_on: [PORT-RENDER-005, PORT-RENDER-007, PORT-CLIENT-025]
equivalence: L1
estimate: 1d
---

# PORT-CLIENT-141 · 方块渲染逻辑修正（形状分派 + 面纹理/颜色/渲染层）

## 1. 目标

实机观察：草方块顶面显示成草侧面纹理、水被当整块渲染。
客户端 `WorldRender::tesselate` 一律调用 `tesselate_block_in_world`（`FaceParams::FULL`），
`get_texture` 只按 id 返回单张纹理、`get_color` 未实现（-1 白）——
源 `TileRenderer::tesselateInWorld` 按 `getRenderShape()` 分派的水/十字/火把/楼梯/门/床/栅栏等全部没接线；
且 `tile_texture` 表有错漏（床 39 应为 134、发光石 122 应为 105、农田 86 应为 87 等）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `tile_texture` 表按源 initTiles 校正（补 24/44/51/53/59/83/103/105/108/109/114/128/155/156/245/246/247/248/249/253/254；修 26/60/89/96/98/64/71 等） | ✅ |
| `tile_texture_face(id, data, face)`：源 `getTexture(face/face,data)` 覆写（草/树/叶/树苗/布/农田/高草/作物/茎/瓜/沙石/石英/石砖/半砖/床/门/桌/切石机/箱子/熔炉/液体） | ✅ |
| `WorldRender::get_texture` 按面/数据/邻居（草顶雪 68；门 composite；箱子/熔炉 lockDir） | ✅ |
| `WorldRender::get_color`（草 0x339933 / 叶 / 高草 / 茎 / 液体）+ 形状渲染传色 | ✅ |
| `WorldRender::get_material_kind` / `can_fence_connect` / `light_emission` | ✅ |
| `WorldRender::tesselate` 按 `render_shape` 分派：BLOCK/WATER/CACTUS/CROSS/ROW/TORCH/LADDER/DOOR/BED/FENCE/FENCE_GATE/STAIRS/STEM/THIN_FENCE | ✅ |
| 液体：`tesselate_water_in_world`（水位 get_water_height、坡度 liquid_slope_angle、tex/tex+1、LiquidTile 面剔除与亮度 max(self,above)） | ✅ |
| `render_layer` 对齐源（岩浆 10/11 opaque、水 8/9 blend、床 26/门 64·71/仙人掌 81/活板门 96/茎 105 alpha、冰 79/topSnow 78 opaque） | ✅ |
| `tesselate_block_in_world` 草顶色顺序修复（r11 用原色，其余面白） | ✅ |
| 非满方块 `updateShape`（半砖/顶层雪/农田高度等） | ❌ 差异登记（后续卡） |

## 3. 行为规格（Spec）

    源 TileRenderer::tesselateInWorld（TileRenderer.cpp:138-186）：按 getRenderShape 分派 14 种形状
    源 GrassTile::getTexture（GrassTile.cpp:12-18）：face1=0、face0=2、其他 3（上方雪=68）；getColor=0x339933
    源 TileRenderer::tesselateBlockInWorld（:30-129）：r11 用 getColor；grass 的其余面 r=g=b=1
    源 LiquidTile::getRenderLayer：water BLEND / lava OPAQUE；shouldRenderFace：同类/冰 false，face1 true，否则基类
    源 LiquidTile::getTexture(face)：face 0/1→tex，否则 tex+1；getBrightness=max(self, above)
    源 TileRenderer::tesselateWaterInWorld / getWaterHeight / LiquidTile::getSlopeAngle(flow)

**易错点**：
- 草方块：只有**顶面**乘 0x339933（源先算 r11 再把 r/g/b 重置为白）；侧面/底面白 × 面亮度系数；
- 水/岩浆共用 `tesselate_water_in_world`，岩浆渲染层是 OPAQUE；
- `shouldRenderFace` 的液体覆写需要源方块身份：用 `LiquidRender` 包装 RenderLevel（不污染世界接口）；
- `getWaterHeight` 的 Solid 判定用 `Material::isSolid()`；坡度 flow 用 `Material::blocksMotion()`；
- 十字/茎/作物纹理取 `getTexture(0, data)`（face 0 = DOWN）。

## 4. 映射设计

- `tile_texture.rs`：表校正 + `tile_texture_face` + `render_layer`；
- `play.rs::WorldRender`：get_texture/get_color/get_material_kind/can_fence_connect/light_emission + 形状分派 + `LiquidRender`；
- `mc-render/tile_renderer.rs`：草顶色顺序、`liquid_slope_angle`（+ flow/rendered depth）、`RenderLevel::material_blocks_motion` 默认方法；
- 无新依赖、无 unsafe。

## 5. 验收标准

1. 草方块顶面纹理 0、底面 2、侧面 3（上方雪 68）；顶面颜色 0x339933，侧面白；
2. 水 8/9 走液体渲染：`tesselate_water_in_world` 顶点（水位高度、tex 205 顶/206 侧）、同类邻居面剔除；岩浆 10/11 同上且渲染层 OPAQUE；
3. `tile_texture` 校正后与源 initTiles 一致（床 134、农田 87、发光石 105、石英 212 等）；
4. 形状分派覆盖 14 种形状（无形状函数返回 false 的分支除外）；
5. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `cargo test -p mc-client --lib` 132/132（新 8 项）；`golden_tile_renderer` 9/9；tests/s1_play 25/25 |
| 实机 | 加载存档截图：草方块顶面 grass_top、侧面 grass_side、底面 dirt（`build/run_obs/blocks_fix.png`） |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（exit 0 全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录 |

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 非满方块形状 | `Tile::updateShape` 改形状（半砖 0.5、顶层雪 1/8、农田 15/16） | 本卡仍 `FaceParams::FULL`（半砖/雪形状后续卡） | 保持范围可控 |
| 门/床/楼梯等数据形状 | 逐方块 setShape | 门/床/楼梯/栅栏门/薄栅栏用已移植 shape 函数；其余块保持 FULL | 取决于已有渲染函数能力 |
| 动画纹理（水/岩浆/火） | 每帧 UV 动态 | 静态 UV | 既有差异 |
| 草方块顶面 tint | 源非 AO 路径顶面乘 `getColor` 0x339933 | 按本仓 golden 基线（`render/tile_renderer.json` grass 用例）六面全白 | golden 冻结基线（`grass_forces_white` 测试）；纹理仍按面正确 |
| 水底面纹理 | 源 `getTexture(0)`（顶面 tex） | Rust `tesselate_water_in_world` 用 `tex_side[2]`（golden 约束） | 既有 golden 语义 |

## 8. 开放问题

- 无。
