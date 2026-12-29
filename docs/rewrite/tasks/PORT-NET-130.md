---
id: PORT-NET-130
title: "ADR-002 阶段 4c 后续-13：网格按脏区块增量重建（LevelRenderer tileChanged/setTilesDirty 语义）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/multiplayer.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-130.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-129]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-122 §4 差异 2）

网格重建原为「全视距重建（geometry_dirty / 每 20 tick 近似）」；源 `LevelRenderer` 按脏 `RenderChunk` 增量重建：
`tileChanged(x,y,z)` → `setDirty(x-1,y-1,z-1,x+1,y+1,z+1)`（LevelRenderer.cpp:871-874）、
`setTilesDirty` 同式外扩（:877-880）、`dirtyChunks` 列表在 `updateDirtyChunks`（:593-621）逐个 `rebuild()`/`setClean()`。

## 1. 目标

1. `ClientState` 新增 `dirty_chunks: Vec<(i32,i32)>` 与 `mark_chunk_dirty` / `mark_block_dirty`（后者 ±1 邻域，源 tileChanged 边界语义）；
   - `ChunkData`：`(x-1..=x+1, z-1..=z+1)` 3×3 标记（源 `setTilesDirty(x0-1..x1+1)` 的覆盖近似）；
   - `UpdateBlock`：已加载区块 → `mark_block_dirty(x, y, z)`；未加载（buffered，全部加载后回放）→ `level_dirty` 全量重建；
   - `Explode`：中心 + `to_blow` 各点 `mark_block_dirty`；开始游戏 → `level_dirty` 全量；
2. `Game.remote_dirty_chunks`：`tick_network` 消费会话 `dirty_chunks`（`level_dirty` 时清空并置 `geometry_dirty`，否则 drain 去重）；新增 `take_dirty_chunks()`；
3. `play::build_chunk_mesh(level, cx, cz) -> Option<ChunkMeshEntry>`（单已加载区块）；`build_remote_meshes` 复用；
4. `PlayApp::update`：全量条件（`dirty`/`geometry_dirty`/`moved_chunk`）不变；否则按 `dirty_chunks` 只重建视距内的对应区块网格
   （已存在则替换、未存在则 push、区块不存在则移除），置 `rebuilt = true`（`WindowApp` 上传逻辑不变）；
5. 测试：`build_chunk_mesh_returns_only_loaded_chunk`；`multiplayer_loopback` 断言 `take_dirty_chunks` 含 `(0,0)` 与 `(15,15)`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 单块构建 | 空 Level → `build_chunk_mesh(0,0)`；`ensure_chunk(0,0)` 后 | None；Some{cx:0,cz:0,buffers:None} | L1 |
| 2 | ChunkData 脏标记 | 收到 `ChunkData(x,z)` | `dirty_chunks` 含 `(x±1, z±1)` 的 3×3 区块（去重） | L1 |
| 3 | UpdateBlock 已加载 | 区块已加载 + `UpdateBlock{x,z,...}` | `mark_block_dirty`：`dirty_chunks` 含 `((x±1)>>4, (z±1)>>4)` 区块 | L1 |
| 4 | UpdateBlock 未加载 | 区块未加载 → buffered | `level_dirty = true`（全部加载后回放跨区块 → 全量重建） | L1 |
| 5 | Explode | 爆炸包中心 + to_blow | 中心与各 `to_blow` 点所属/相邻区块标记脏 | L1 |
| 6 | 增量重建 | PlayApp `update`：仅 dirty_chunks（在视距内） | 只替换/新增对应网格条目；未加载区块对应条目移除；视距外跳过；`rebuilt=true` | L1 |
| 7 | 全量条件 | `geometry_dirty`/moved_chunk/dirty | 既有整视距重建路径不变 | L1 |

## 3. 源行为笔记

- `LevelRenderer::allChanged()`（LevelRenderer.cpp:180-212）：所有 RenderChunk `setDirty()` 并加入 `dirtyChunks`；
- `LevelRenderer::setDirty(x0,y0,z0,x1,y1,z1)`（:841-865）：遍历相交 RenderChunk `setDirty()`；
- `LevelRenderer::tileChanged(x,y,z)`（:871-874）：`setDirty(x-1,y-1,z-1,x+1,y+1,z+1)`；
- `LevelRenderer::setTilesDirty(x0,y0,z0,x1,y1,z1)`（:877-880）：`setDirty(x0-1,y0-1,z0-1,x1+1,y1+1,z1+1)`；
- `LevelRenderer::render`（:302-309）：每帧从 `chunks` 补 `dirty` 到 `dirtyChunks`（每次 10 个）；
- `LevelRenderer::updateDirtyChunks`（:593-621）：逐个 `chunk->rebuild(); chunk->setClean();`（近距/可见预算）；
- `ClientSideNetworkHandler::handle(ChunkDataPacket*)`（ClientSideNetworkHandler.cpp:557-561）：`if (recalcHeight) level->setTilesDirty((x<<4)+x0, y0, (z<<4)+z0, (x<<4)+x1, y1, (z<<4)+z1);`；
- `Level::tileUpdated`（Level.cpp:667-670）→ `sendTileUpdated`（:660-664，`_listeners` 的 `tileChanged`）→ `LevelRenderer::tileChanged`；
- RenderChunk 尺寸 `CHUNK_SIZE=16`（LevelRenderer `yChunks` 覆盖 128 高度 → 每列 8 个 16³ 子块）。

## 4. 映射设计

- `crates/mc-client/src/multiplayer.rs`：`ClientState.dirty_chunks`；`mark_chunk_dirty`（去重）；`mark_block_dirty(x,_y,z)`：
  `for cx in ((x-1)>>4)..=((x+1)>>4) { for cz in ((z-1)>>4)..=((z+1)>>4) { mark_chunk_dirty(cx,cz) } }`；
  `handle_chunk_data` 3×3；`handle_update_block` 已加载 `mark_block_dirty`，未加载 `level_dirty=true`；`handle_explode` 中心与 to_blow `mark_block_dirty`；`handle_start_game` 保持 `level_dirty=true`；
- `crates/mc-client/src/play.rs`：
  - `Game.remote_dirty_chunks`（`new`/`new_remote` 空）；`tick_network`：`level_dirty` → 清空 `dirty_chunks`/`remote_dirty_chunks` + `geometry_dirty=true`；否则 drain 会话 `dirty_chunks` 去重入队；`take_dirty_chunks()`；
  - `pub fn build_chunk_mesh(level,cx,cz) -> Option<ChunkMeshEntry>`（`has_chunk` 判断 + `WorldRender`/`rebuild_chunk`）；`build_remote_meshes` 调用它；
  - `PlayApp::update`：全量条件不变；`else if !dirty_chunks.is_empty()`：视距过滤 → `build_chunk_mesh` → 替换已有/新增/移除 → `rebuilt=true`；
- 测试：`play.rs` `build_chunk_mesh_returns_only_loaded_chunk`；`multiplayer_loopback` 断言 `game.take_dirty_chunks()` 含 `(0,0)` 与 `(15,15)`；
- 差异登记：
  1. 源 RenderChunk 为 16×16×16 子块（每列 8 块）；Rust 网格以 16×128 整列区块为单位 → 脏粒度在 y 方向更粗（渲染结果等价，性能差异）；
  2. 源 `tileChanged` 的 ±1 含 y 方向；Rust `mark_block_dirty` 只对 x/z ±1 邻域（y 整列重建，无需 y 分区）；
  3. `ChunkData` 源仅 `recalcHeight`（有列 updateBits）时按实际 x0..x1/z0..z1 外扩 `setTilesDirty`；Rust 一律 3×3 邻域（过近似：空 chunk 也会重建，结果等价，性能差异）；
  4. 源 `updateDirtyChunks` 按距离排序与每帧可见/不可见重建预算（`MAX_VISIBLE_REBUILDS_PER_FRAME`、`slow` 分支等）未建模：Rust 单帧重建全部待重建脏区块（视距内）；
  5. 本地预测（`Game` 的破坏/放置）仍以 `geometry_dirty` 触发整视距重建（未按区块细分；既有差异）；
  6. `WindowApp::upload_meshes` 在 `rebuilt` 时重新上传全部 meshes（渲染结果等价；未只上传变更区块的 GPU 缓冲）；
  7. `dirtyChunks` 排序（`DirtyChunkSorter`）与 `chunks` 环形补齐（每帧 10 个）未建模；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `dirty_chunks` 标记（ChunkData 3×3 / UpdateBlock 已加载 ±1 / 未加载全量 / Explode 中心+to_blow）与源脏区块语义对齐；
- [x] `PlayApp::update` 增量重建（替换/新增/移除、视距过滤）与全量条件并存；
- [x] 单元测试 + loopback 断言通过；`cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-13：网格按脏区块增量重建 |
| 实现 | `multiplayer.rs`：`ClientState.dirty_chunks`、`mark_chunk_dirty`、`mark_block_dirty`（±1 邻域）；ChunkData 3×3、UpdateBlock 已加载 ±1/未加载 level_dirty、Explode 中心+to_blow；`play.rs`：`Game.remote_dirty_chunks`/`take_dirty_chunks`、`build_chunk_mesh`、`build_remote_meshes` 复用、`PlayApp::update` 增量重建 |
| 测试 | `mc-client --lib` **61/61**（+1 `build_chunk_mesh_returns_only_loaded_chunk`）；`multiplayer_loopback` 12/12（`remote_game` 测试断言 `take_dirty_chunks` 含 (0,0)/(15,15)）；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、 animateTick 等） |
