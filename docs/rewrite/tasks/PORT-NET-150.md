---
id: PORT-NET-150
title: "ADR-002 阶段 4c 后续-33：子块视锥剔除（Chunk::visible）+ 可见性优先排序；移除 ParticleEngine::tick 兼容入口"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/particle_engine.rs
  - docs/rewrite/tasks/PORT-NET-150.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-149]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-149 §4 登记的剩余差异）

1. `visible`（遮挡/视锥剔除）未建模；
2. `ParticleEngine::tick(&level)` 兼容入口固定种子 0（无调用者）；
3. Cloth/Slab/Sapling/Leaf 的 def.id 作为 tile id 核对（本轮确认）。

## 1. 目标

1. `ChunkMeshEntry` 增加 `pub visible: bool`（默认 true；源 `Chunk::visible`；PORT-NET-150）；
2. `pub fn section_visible(mvp: &Mat4, cx, cy, cz) -> bool`：源 `Culler::isVisible(AABB)` / `Chunk::cull` 的视锥剔除：
   - 从 `mvp`（列主序，GL 裁剪空间 `-w..w`）提取 6 个裁剪平面：
     `left=row3+row0`、`right=row3-row0`、`bottom=row3+row1`、`top=row3-row1`、`near=row3+row2`、`far=row3-row2`；
   - 对子块 AABB `[cx*16..+16, cy*16..+16, cz*16..+16]` 做 p-vertex 测试（`p = if a>=0 {x1} else {x0}` 等）；任一平面 `a*x+b*y+c*z+d < 0` → 不可见；
3. `WindowApp::render_frame`：在 `mvp` 计算后、借用 ctx 前，对 `self.app.meshes` 每个子块设置 `visible = all_empty || section_visible(mvp, cx,cy,cz)`；
   构造与 `uploaded` 对齐的 `chunk_visible: Vec<bool>`（非空子块按 `app.meshes` 顺序）；3D 绘制循环跳过不可见子块；
4. `sort_section_order_visible(sections: &[(i32,i32,i32,bool)], px,py,pz)`（源 `DirtyChunkSorter`：visible 优先 → `distance_less` 距离 → 平局保持输入顺序）；
   `sort_section_order` 改为全 visible 包装（既有测试保持）；`PlayApp::sort_render_meshes` 使用 `sort_section_order_visible((cx,cy,cz,mesh.visible))`；
5. 移除无调用者的 `ParticleEngine::tick(&level)` 兼容入口（固定种子 0）；`Game` 继续使用 `tick_with_randoms`（注入 shared/mth）；
6. 核对 Cloth/Slab/Sapling/Leaf：源 `Tile.cpp:279-284` 均 `new XxxTileItem(tile->id - 256)` → `ItemDef.id == tile id`（35/44/6/18）与 Rust item_table 一致；
   `StoneSlabTileItem::getIcon(aux)` 覆写按 aux 取 slab 纹理，但 `iconcrack` 传 `getIcon(0)` → 默认 slab 纹理；`breaking_item_icon` 用 `tile_texture(44)` 近似（差异登记）；
7. 测试：
   - `frustum_visibility_culls_sections_behind_camera`：裁剪体缩放矩阵（0.05）下子块 0..16 可见；x=40..56 超右侧平面不可见；
   - `sort_section_order_visible_prioritizes_visible`：visible 项优先，其余按距离顺序 `[1,0,2]`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 视锥内子块 | mvp=scale(0.05)（clip [-1,1]），section (0,0,0) | `section_visible == true` | L1 |
| 2 | 视锥外子块 | 同上，section (40,0,0)（x 2..2.8） | `section_visible == false` | L1 |
| 3 | visible 排序优先 | [(0,0,0,false),(3,0,0,true),(1,0,0,false)]，player (8,8,8) | 顺序 `[1,0,2]` | L1 |
| 4 | 既有子块排序 | `sort_section_order`（全 visible） | 既有测试不变 | L1 |
| 5 | tick 兼容入口 | 全仓搜索 | 已无 `ParticleEngine::tick`，仅 `tick_with_randoms` | L1 |

## 3. 源行为笔记

- 源 `LevelRenderer::cull(Culler*, float)`：`for chunks: if (!isEmpty()) if (!visible || ((i+cullStep)&15)==0) chunk->cull(culler); cullStep++;`；
- 源 `Chunk::cull(Culler*)`：`visible = culler->isVisible(bb)`（frustum AABB 测试；bb 为子块 16³ 世界 AABB）；
- 源 `LevelRenderer::renderChunks`：`if (!empty[layer] && visible && occlusion_visible) {...}`；
- 源 `DirtyChunkSorter`（DirtyChunkSorter.h）：可见优先 → 距离升序（`d0<d1 return false; d0>d1 return true`）→ `c0->id > c1->id`；
- 源 `updateDirtyChunks`（LevelRenderer.cpp:635-661）：`!force && distanceSqr > 1024` 的远脏子块进 `toAdd`；`!visible && i != count-1` 提前退出；
- 源 `Tile.cpp:279-284`：Cloth/Slab/Sapling/Leaf 的 `new XxxTileItem(tile->id - 256)`（ItemDef.id == tile id）；`StoneSlabTileItem::getIcon(aux)`（StoneSlabTileItem.h:26-28）按 aux 取纹理。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`ChunkMeshEntry.visible`；`section_visible`；`sort_section_order_visible`；`sort_section_order` 包装；`sort_render_meshes` 用 visible；测试；
- `crates/mc-client/src/play_window.rs`：`render_frame` 计算 `chunk_visible` 并更新 `app.meshes[].visible`，3D 绘制循环跳过不可见子块；
- `crates/mc-client/src/particle_engine.rs`：删除 `tick` 兼容入口；
- 差异登记：
  1. 源 `LevelRenderer::cull` 按 `!visible || ((i+cullStep)&15)==0` 的节流（仅每 16 帧重算可见子块；不可见子块每帧重算）→ Rust 窗口每帧对所有子块重算视锥可见性（更准确但多算）；
  2. 源 `visible` 还受遮挡查询（`occlusion_visible` / occlusion queries）影响 → Rust 无遮挡查询（仅视锥剔除；源 occlusionCheck 可关闭，关闭时等价）；
  3. 源 `updateDirtyChunks` 远子块的 `!visible && i != count-1` 提前退出未接入 `select_dirty_chunk_rebuilds`（Rust 远子块选择仅按距离取 3 个；脏子块在重建前无 visible 状态；差异登记）；
  4. 新建子块 `visible=true` 直到下一次 `render_frame` 更新（窗口渲染前 PlayApp.update 排序可能用旧 visible；源同帧先 cull 后 render/sort；Rust 帧顺序 update→upload→render）；
  5. 源 `DirtyChunkSorter` 的 id 平局项以稳定输入顺序近似（既有）；
  6. `StoneSlabTileItem::getIcon(aux)` 的 aux 纹理未区分（`breaking_item_icon` 固定 `tile_texture(44)`，iconcrack 传 aux0）；
  7. 其余保留：时间预算 Instant 近似；`getTimeMs()` 基准（UNIX_EPOCH vs 源）；`animate_tick` 时间种子/`animate_tick_seeded`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 子块 `visible` 视锥剔除（section_visible）与窗口绘制跳过不可见子块；
- [x] `sort_section_order_visible`（visible 优先）接入 `sort_render_meshes`；
- [x] 移除 `ParticleEngine::tick` 兼容入口（固定种子 0）；
- [x] 测试通过；全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-33：子块视锥剔除（Chunk::visible）+ 可见性优先排序；移除 ParticleEngine::tick 兼容入口 |
| 实现 | `play.rs`：`ChunkMeshEntry.visible`、`section_visible`、`sort_section_order_visible`、`sort_section_order` 包装、`sort_render_meshes`；`play_window.rs`：render_frame 计算 chunk_visible 并跳过不可见子块；`particle_engine.rs`：删除 `tick` |
| 测试 | `mc-client --lib` **97/97**（+2 `frustum_visibility_culls_sections_behind_camera`、`sort_section_order_visible_prioritizes_visible`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | cull 节流每 16 帧/遮挡查询未建模（Rust 每帧视锥）；`updateDirtyChunks` 远块 `!visible` 提前退出未接；新建子块 visible 需下一帧更新；Slab aux 纹理未区分；时间预算 Instant 近似；getTimeMs 基准 |
