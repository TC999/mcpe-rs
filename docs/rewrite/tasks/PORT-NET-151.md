---
id: PORT-NET-151
title: "ADR-002 阶段 4c 后续-34：cullStep 节流（源每 16 帧重算可见 + 不可见每帧）、远脏子块 !visible 提前退出、Slab icon=5"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - docs/rewrite/tasks/PORT-NET-151.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-150]
equivalence: L1
estimate: 0.4d
---

## 0. 范围（PORT-NET-150 §4 登记的剩余差异）

1. 源 `LevelRenderer::cull` 节流：`if (!visible || ((i+cullStep)&15)==0) chunk->cull(culler)`（可见子块每 16 帧重算一次、不可见子块每帧重算；`i = (zz*yChunks+cy)*xChunks+xx`）；
2. 源 `updateDirtyChunks` 远子块 `!chunk->visible && i != count-1` 提前退出；
3. `StoneSlabTileItem::getIcon(0)`：源 `StoneSlabTile::getTexture(2, STONE_SLAB=0)` = 5（Rust 之前 `tile_texture(44)` 近似）；
4. 新建子块 `visible=true` 直到重算（引入 cullStep 后与源一致：新建 visible 子块在其相位被 cull 前保持 true）。

## 1. 目标

1. `pub fn section_linear_index(cx, cy, cz, pcx, pcz) -> u32`：
   - `n = 2*VIEW_CHUNKS+1`；`xx = (cx-(pcx-VIEW_CHUNKS)).rem_euclid(n)`、`zz = (cz-(pcz-VIEW_CHUNKS)).rem_euclid(n)`；
   - `((zz*CHUNK_SECTIONS + cy)*n + xx)`（源 `getLinearCoord`：`(z*yChunks+y)*xChunks+x`）；
2. `pub fn should_cull_subchunk(visible, linear_index, cull_step) -> bool { !visible || ((linear_index+cull_step)&15)==0 }`；
3. `WindowApp.cull_step: u32`（初始 0）：`render_frame` 中若 `mvp` 存在：
   - `pcx = floor(player.x)>>4`、`pcz = floor(player.z)>>4`；
   - 对 `app.meshes` 中非空子块：`i = section_linear_index(...)`；仅当 `should_cull_subchunk(e.visible, i, cull_step)` 时 `e.visible = section_visible(m, ...)`；
   - 每帧 `cull_step = cull_step.wrapping_add(1)`；
4. `PlayApp::update` 远子块重建循环（在时间预算检查之后）：
   - 源 `if (!chunk->visible && i != count-1) { toAdd[i]=NULL; toAdd[0]=NULL; break; }`；
   - Rust：取该子块现有 mesh 的 `visible`（不存在默认 true）；`if !visible && i > 0` → 把 `far[i..]` 放回 `pending_dirty_chunks` 并 break（首个远任务允许不可见，对应源 i=count-1 首轮）；
5. `breaking_item_icon`：`ItemKind::SlabTile` → 返回 5（源 `StoneSlabTileItem::getIcon(0)` → `StoneSlabTile::getTexture(2, 0)`：`data=STONE_SLAB`、face 2 → 5）；
6. 测试：
   - `cull_step_schedule_and_linear_index_match_source`：should_cull_subchunk（visible i=0 step0 → true；step1 → false；step16 → true；!visible → true）；
     `section_linear_index(2,4,0,2,0) == ((4*8+4)*9+4)`；环内坐标均在 9*8*9 内；
   - `breaking_item_icon_resolves_plain_and_tile_items` 追加：Slab 44 → 5；Cloth 35/Sapling 6/Leaf 18 → `tile_texture(对应 id)`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | cull 调度 | visible=true, i=0, step=0/1/16 | true/false/true（`(i+step)&15==0` 才重算） | L1 |
| 2 | 不可见必重算 | visible=false, 任意 i/step | true | L1 |
| 3 | 线性索引 | section (2,4,0), player chunk (2,0) | `((4*8+4)*9+4)`（xChunks=9,yChunks=8） | L1 |
| 4 | 环坐标 | 任意 | `0..9*8*9` | L1 |
| 5 | Slab icon | `breaking_item_icon(44)` | 5 | L1 |
| 6 | 其他 TileItem | 35/6/18 | `tile_texture` | L1 |

## 3. 源行为笔记

- `LevelRenderer::cull`（LevelRenderer.cpp 约 :1230-1240 区）：`for i<chunksLength: if (!chunks[i]->isEmpty()) { if (!chunks[i]->visible || ((i + cullStep) & 15) == 0) chunks[i]->cull(culler); } cullStep++;`；
- `getLinearCoord`（LevelRenderer.h）：`(z * yChunks + y) * xChunks + x`；`yChunks=8`；`xChunks/zChunks=2*VIEW_CHUNKS+1`（环）；
- `Chunk::isEmpty`：全空 → 不 cull；
- `LevelRenderer::updateDirtyChunks`（LevelRenderer.cpp:695-715）：`ttt = chunkWatch.stopContinue(); if (ttt >= MaxFrameTime) break; if (!chunk->visible && i != count-1) { toAdd[i] = NULL; toAdd[0] = NULL; break; } toAdd[i]->rebuild(); ...`；
- `StoneSlabTileItem::getIcon(int itemAuxValue)`（StoneSlabTileItem.h:26-28）：`Tile::stoneSlabHalf->getTexture(2, itemAuxValue)`；
- `StoneSlabTile::getTexture(face, data)`（StoneSlabTile.cpp）：`data = data & TYPE_MASK; if (data == STONE_SLAB) { if (face <= 1) return 6; return 5; }`（`STONE_SLAB=0`；iconcrack 传 aux=0 → face 2 → 5）；
- `TileItem` 构造（TileItem.h:23-30）：`setIcon(Tile::tiles[id_+256]->getTexture(2))`（默认 `getTexture(2)` = `getTexture(2, 0)`）。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`section_linear_index`、`should_cull_subchunk`；`PlayApp::update` 远块 visible 提前退出；`breaking_item_icon` SlabTile→5；测试；
- `crates/mc-client/src/play_window.rs`：`WindowApp.cull_step` 字段/初始化；`render_frame` 用 `section_linear_index`/`should_cull_subchunk` 条件重算 visible；
- 差异登记：
  1. 源 `updateDirtyChunks` 远子块的 `toAdd` 插入算法（:632-671）与 `toAdd[i]=NULL; toAdd[0]=NULL; break;` 的精确清除范围/顺序未逐行复刻：Rust 以距离排序取最近 3 个、可见性提前退出把剩余全部放回 pending；
  2. 源遮挡查询（`occlusion_visible` / occlusion_querying / occlusionCheck）未建模：Rust 仅视锥剔除（源 options.anaglyph3d 或 occlusionCheck 关闭时近似同）；
  3. 源 cull 在 `LevelRenderer::render` 中调用（含 screen 状态/level null 分支）；Rust 仅 `level_generated`（mvp Some）时执行并 +1；
  4. `visible` 初始 true 与源更新块建立时一致；空子块不参与 cull（源 `!isEmpty()`）；`visible` 在排序中已优先（PORT-NET-150）；
  5. `breaking_item_icon` 仅按 aux=0（iconcrack 传 `getIcon(0)`）；Slab 其他 aux/StoneSlab 其他类型未映射；`TilePlanter` tile_id 等仍走 `tile_texture`（源 tile 纹理表未完整迁移时可能为 0，既有）；
  6. 其余保留：时间预算 `Instant` 近似；`getTimeMs()` 基准（UNIX_EPOCH vs 源）；`animate_tick` 时间种子 / `animate_tick_seeded`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] cullStep 节流（线性环索引 + 条件重算 + 每帧递增）；
- [x] 远脏子块 `!visible` 提前退出（首任务允许不可见）；
- [x] Slab icon=5；Cloth/Sapling/Leaf 验证；
- [x] 测试通过；全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-34：cullStep 节流、远脏子块 visible 提前退出、Slab icon=5 |
| 实现 | `play.rs`：`section_linear_index`、`should_cull_subchunk`、远块 visible 检查、`breaking_item_icon` Slab 分支、测试；`play_window.rs`：`cull_step` 与 `render_frame` cull 条件 |
| 测试 | `mc-client --lib` **98/98**（+1 `cull_step_schedule_and_linear_index_match_source`；`breaking_item_icon_resolves_plain_and_tile_items` 扩展）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | 遮挡查询未建模；`toAdd` 插入/清除算法近似；cull 调用时机仅 level_generated；Slab 其他 aux/TilePlanter 纹理表既有；时间预算 Instant 近似；getTimeMs 基准 |
