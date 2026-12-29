---
id: PORT-NET-144
title: "ADR-002 阶段 4c 后续-27：RenderChunk 16³ y 子块网格（8 子块/列、子块上传键与 3D 距离排序）与粒子渲染期尺寸演化"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/particle.rs
  - crates/mc-client/tests/s1_play.rs
  - docs/rewrite/tasks/PORT-NET-144.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-143]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（用户剩余差异：PORT-NET-143 §4 登记的 RenderChunk 16³ y 子块与粒子渲染期尺寸演化）

源 `client/renderer/Chunk` 是 16×16×16 子块（`LevelRenderer::yChunks = 128/16 = 8`）；Rust 之前每列构建一个 16×128 网格。

## 1. 目标

1. `CHUNK_SECTIONS = 8`；`ChunkMeshEntry` 增加 `cy`（0..8 y 子块索引）；
2. `Game::build_chunk_meshes(pcx,pcz)`：每个已加载列构建 8 个 16³ 子块（`rebuild_chunk(&render, (cx*16, cy*16, cz*16), (16,16,16))`）；
3. `build_chunk_mesh(level,cx,cz) -> Option<Vec<ChunkMeshEntry>>`：单个已加载列返回 8 个子块；`build_remote_meshes` 展平子块；
4. `PlayApp::update` 脏列重建：移除该列旧子块并 `extend` 8 个新子块（列级脏标记，`rebuilt_chunks` 仍为 `(cx,cz)`）；
5. 排序：`sort_section_order(sections, px, py, pz)`（源 `DistanceChunkSorter` 16³ 子块：中心 `(cx*16+8, cy*16+8, cz*16+8)`、`SortChunk.y = cy*16`、
   `distance_less` 对 `d>32² && y<64` 子块 ×10；平局保持输入顺序）；`PlayApp::sort_render_meshes` 改用 `sort_section_order((cx,cy,cz))`；
   `sort_chunk_order`/`chunk_distance_sqr` 保留为列级预算/既有测试辅助；
6. 窗口 GPU 上传键扩为 `(cx, cy, cz)`：`WindowApp.uploaded: Vec<(i32,i32,i32,MeshBuffers)>`；
   全量重建按 `app.meshes` 逐个（cx,cy,cz）上传；增量重建按变更列 `(cx,cz)` 重传该列全部 8 个子块，再按 `app.meshes` 顺序重排（缓冲按 `(cx,cy,cz)` 复用/补传）；绘制循环遍历 4 元组；
7. 粒子渲染期尺寸演化（源各子类 render 公式）：`Particle::render` 按 kind 计算：
   - Smoke/RedDust：`size = o_size * clamp((age+a)/lifetime*32, 0, 1)`；
   - Flame：`size = o_size * (1 - s*s*0.5)`（s=(age+a)/lifetime）；
   - Lava：`size = o_size * (1 - s*s)`；其它 kind 沿用 `self.size`；
8. 测试：
   - 更新 `build_remote_meshes_only_includes_loaded_chunks`（1 列 → 8 个子块 `(0,cy,0)`）；`build_chunk_mesh_returns_only_loaded_chunk`（返回 Vec 8 项）；
   - 新增 `chunk_mesh_split_into_16_cubed_sections`（y=70 → cy=4；再加 y=10 → cy=0,4 非空）；
   - 新增 `render_sections_sorted_by_3d_distance_with_low_section_penalty`（cy4 近 vs cy0 远且低 → cy4 先；同列低子块远处 ×10 惩罚）；
   - 更新 `s1_play::mutation_view_distance_bounds_mesh_count`（上限 = 列数 × CHUNK_SECTIONS）；
   - 既有 `mc-client --lib` 粒子 6 项通过（尺寸演化不破坏既有断言）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 已加载列子块数 | 空 level vs 有 chunk(0,0) | `None` / `Some(len=8)`（cy=0..8，buffers=None） | L1 |
| 2 | 子块归属 | 方块 y=70（chunk 0,0） | 仅 cy=4 非空；y=10 后 cy=0 与 cy=4 非空 | L1 |
| 3 | 子块 3D 距离排序 | sections [(0,0,0),(0,4,0)]，player (8,70,8) | [1,0]（cy4 中心 y=72，d=4；cy0 中心 y=8，d=3844→×10） | L1 |
| 4 | 低子块惩罚 | [(3,0,0),(3,7,0)]，player (6,70,8) | [1,0]（cy0 d=6344→×10）；cy7 y=112 无罚 d=5000） | L1 |
| 5 | 视距网格上限 | s1_play | 网格数 ≤ (2*VIEW_CHUNKS+1)² × 8 | L1 |
| 6 | 远程网格展平 | build_remote_meshes(level with chunk 0,0) | 8 项 (0,cy,0) | L1 |

## 3. 源行为笔记

- 源 `Chunk`：`xs=16, ys=16, zs=16`；`LevelRenderer` 字段 `xChunks/zChunks/yChunks(8)`、`chunks[(z*yChunks+y)*xChunks+x]`；
- `Chunk::setPos`：`xm = x + xs/2; ym = y + ys/2; zm = z + zs/2`；`Chunk::distanceToSqr(player)`；
- `DistanceChunkSorter`：`d>32² && c->y < 64` → `d *= 10`；`std::sort(sortedChunks, ...)`；
- `Chunk::rebuild()`：`doRenderLayer`/`started`/`rendered` 三层（Rust `rebuild_chunk` 已按源实现）；
- `LevelRenderer::renderChunks`：按 `sortedChunks` 顺序绘制；
- `Chunk::tileChanged`/`LevelRenderer::tileChanged`：标记方块所在 16³ 子块（及边界面相邻子块）为脏（Rust 既有队列为列级 `(cx,cz)`，见差异）；
- 粒子子类 render 尺寸：SmokeParticle.h:36-42、FlameParticle.h:40-45、LavaParticle.h:36-40、RedDustParticle.h:45-51。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`CHUNK_SECTIONS`；`ChunkMeshEntry.cy`；`build_chunk_meshes`/`build_chunk_mesh`/`build_remote_meshes` 子块化；
  `PlayApp::update` 脏列替换 8 子块；`sort_section_order`；`sort_render_meshes`；测试更新/新增；
- `crates/mc-client/src/play_window.rs`：`uploaded` 4 元组 `(cx,cy,cz,buffers)`；`upload_meshes` 全量/增量（列级重传 8 子块 + 排序重排）；绘制循环；
- `crates/mc-client/src/particle.rs`：`Particle::render` 按 kind 计算渲染尺寸；
- `crates/mc-client/tests/s1_play.rs`：视距网格上限 ×CHUNK_SECTIONS；
- 差异登记：
  1. 脏标记仍为列级：`Game.take_dirty_chunks`/`client_tile_changes`/`rebuilt_chunks` 以 `(cx,cz)` 表达 → 一次方块变更重建该列全部 8 个子块（源 `LevelRenderer::tileChanged` 只标脏方块所在 16³ 子块及边界面相邻子块）；`PlayApp.pending_dirty_chunks` 与 `select_dirty_chunk_rebuilds` 预算仍按列距离（`chunk_distance_sqr` 列中心 `(cx*16+8,64,cz*16+8)`）选择，非源 16³ 子块级预算；
  2. 重建预算无源 1/100s 时间预算与 `visible` 提前退出（列模型既有）；
  3. 排序：源 `std::sort` 对平局未定义 → Rust 稳定排序保持 `app.meshes` 输入顺序；子块中心/`SortChunk.y` 已按 16³（cy*16）；
  4. 子块条目包含空子块（8 项/列）；窗口上传空网格（0 顶点绘制跳过）；源 `empty` 标志同样保留但绘制时跳过；
  5. 粒子渲染尺寸演化只实现 Smoke/Flame/Lava/RedDust 四类；Base/Terrain/Bubble/Splash/Crit 沿用 `self.size`（既有）；
  6. 其余 PORT-NET-143 登记差异保留：`animateRandom` 固定种子 0；LavaParticle::tick 内 smoke 生成未建模；客户端 listener 仅支持 animateTick 粒子名（smoke/largesmoke/flame/lava/reddust），bubble/crit/explode/iconcrack/snowballpoof 未实现；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 每列 8 个 16³ 子块网格（`build_chunk_meshes`/`build_chunk_mesh`/`build_remote_meshes`）；
- [x] `ChunkMeshEntry.cy` 与窗口上传键 `(cx,cy,cz)`；增量重建按列重传 8 子块并按排序顺序排列；
- [x] 子块距离排序（3D 中心、低子块远处 ×10、稳定平局）；
- [x] 粒子渲染期尺寸演化（Smoke/Flame/Lava/RedDust）；
- [x] 测试通过 + 全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-27：RenderChunk 16³ y 子块 + 子块上传/排序 + 粒子渲染期尺寸演化 |
| 实现 | `play.rs`：`CHUNK_SECTIONS`、`ChunkMeshEntry.cy`、子块构建/脏列重建、`sort_section_order`；`play_window.rs`：`uploaded` 4 元组与上传逻辑；`particle.rs`：`render` 尺寸演化；`s1_play.rs` 上限更新 |
| 测试 | `mc-client --lib` **88/88**（+2：`chunk_mesh_split_into_16_cubed_sections`、`render_sections_sorted_by_3d_distance_with_low_section_penalty`；2 项既有测试更新为 8 子块）；`s1_play` 25/25；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | 列级脏标记/列级重建预算（源子块级 ±1）；无 1/100s 时间预算与 visible 提前退出；粒子渲染尺寸其余 kind；animateRandom 种子 0；Lava tick smoke；非 animateTick 粒子名未实现 |
