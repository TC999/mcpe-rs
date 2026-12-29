---
id: PORT-CLIENT-129
title: 掉落物 / 点燃 TNT / 下落方块接入实体批次绘制
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/entity_batch.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/tests/entity_batch.rs
  - docs/rewrite/tasks/PORT-CLIENT-129.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/entity/ItemRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/TntRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/FallingTileRenderer.cpp
  - cpp/handheld/src/client/renderer/entity/EntityRenderDispatcher.cpp
depends_on: [PORT-RENDER-024, PORT-CLIENT-127, PORT-CLIENT-128]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-129 · 掉落物 / TNT / 下落方块接入实体批次

## 1. 目标

`build_special_batches`：把 `Level.item_entities` / `primed_tnts` / `falling_tiles`
转成世界空间顶点批次（复用 024 的烘焙函数），并在 `PlayApp::entity_batches` 中与 mob 批次合并。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 物品：平面（`gui/items.png`）与 3D（`terrain.png`）两路径、堆叠 count、bob/spin | ✅ |
| TNT：`terrain.png`，`[10,9,8,8,8,8]` 六面纹理（源 `TntTile::getTexture`：face0=tex+2、face1=tex+1） | ✅ |
| 下落方块：`terrain.png`，六面同纹理；亮度按 `floor(x/y/z)` 世界查询 | ✅ |
| 这些实体的 `shouldRender`/视锥剔除 | ❌ 仅 mob 已接（128）；后续卡 |
| TNT 白闪叠加、GUI 图标 `getAtlasPos` 特例 | ❌ 差异登记 |

## 3. 行为规格（Spec）

    build_special_batches(level, a, playerRotY):
      for item in level.item_entities:
        id=item.item.id; shape=tile_render_shape(id)
        is_3d = id<256 && can_render_shape(shape)
        icon = item_icon(id, aux); tex = [tile_texture(id);6]
        verts = render_item_entity(...)
        texture = terrain.png if is_3d or id<256 else gui/items.png
      for tnt in level.primed_tnts: render_tnt(life, a, x,y,z, brightness, FULL, [10,9,8,8,8,8])
      for ft in level.falling_tiles: render_falling_tile(WorldRender, FULL, [tile_texture(id);6], x,y,z)
      同纹理合并为一批（保持首次出现顺序）

**易错点**：
- `EntityRenderDispatcher::render` 传的是**插值后的实体坐标**（不减 height_offset）；
- TNT 的六面纹理：`face==0 → tex+2`、`face==1 → tex+1`、其余 `tex`（TntTile.h:22-26）；
- 下落方块亮度用 `floor` 坐标查询，但几何平移用实体浮点坐标。

## 4. 映射设计

- `entity_batch.rs` 新增 `item_icon` / `tile_render_shape` / `build_special_batches`；
- `play.rs::entity_batches` 在 mob 批次后追加特殊批次；
- 无新依赖/unsafe。

## 5. 验收标准

1. 物品实体（id≥256）产出 `gui/items.png` 批次，单份 6 顶点；
2. TNT + 下落方块各 36 顶点，合并为 `terrain.png` 一批；
3. 现有 mob 批次测试不回归；
4. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `crates/mc-client/tests/entity_batch.rs` **10/10**（新增 2 项）：物品实体（id=288）产出 `gui/items.png` 批次且单份 6 顶点；TNT + 下落方块合并为 `terrain.png` 批次共 72 顶点 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（266 套全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 特殊实体剔除 | `shouldRender` + 视锥 + `hasChunkAt` | 未接（全量烘焙） | 本卡范围；mob 已接（128） |
| TNT 白闪叠加 | 关纹理 + 混合再画 | 不画 | 需 blend 管线 |
| 纹理/图标查表 | `Tile::getTexture` / `Item::getIcon` | `tile_texture` 单纹理 / `item_table` icon | 多面纹理（草/原木等）与特例未全量建模 |
| 实体排序 | 全局按 `rendererId` 排序 | mob 先、特殊实体后 | 批次按纹理合并（127 差异沿用） |

## 8. 开放问题

- **OPEN-Q-1**：`tile_render_shape` 的 id 表来自各 `getRenderShape` 覆写，若后续有新增方块需同步；
- **OPEN-Q-2**：`GUI_ITEMS` 纹理在 3D 通道的绑定组需确认已在 `world_bind_groups` 中（`texture_name_static` 含 `GUI_ITEMS`）。
