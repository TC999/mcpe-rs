---
id: PORT-NET-152
title: "ADR-002 阶段 4c 后续-35：updateDirtyChunks 选择/重建精确复刻（toAdd 插入算法、可见性提前退出、压缩顺序）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-152.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-151]
equivalence: L1
estimate: 0.4d
---

## 0. 范围（PORT-NET-151 §4 登记的剩余差异）

1. 源 `LevelRenderer::updateDirtyChunks`（LevelRenderer.cpp:593-749）`toAdd[3]` 插入算法、near 排序与压缩顺序未逐行复刻（Rust 之前以“距离最近 3 个 + pending”近似）；
2. 远子块 `!visible && i != count-1` 提前退出条件此前用 `i > 0` 近似；时间预算 break 时未重建远子块的归属与源不同；
3. 核对 `TilePlanter` 图标（Rust item_table icon=27 已定义）、Slab 其他 aux（iconcrack 固定 `getIcon(0)`）。

## 1. 目标

1. 新 `pub struct DirtyChunkSelection { near, to_add: [Option<ChunkSectionKey>;3], remaining }` 与
   `pub fn select_dirty_chunks_source(dirty, pcx, pcz, px, py, pz) -> DirtyChunkSelection`：逐行复刻源快速路径选择段：
   - 视野外（`|cx-pcx|>VIEW_CHUNKS || |cz-pcz|>VIEW_CHUNKS`）或非法 cy 丢弃；
   - `distanceToSqr > 32²` 的远子块：
     `for index in 0..3 { if toAdd[index].is_some() && !dirty_less(toAdd[index], chunk) { break } }`；`index -= 1`；`if index > 0 { x=index; while (--x != 0) toAdd[x-1]=toAdd[x]; toAdd[index]=chunk }`
     （源 :635-656 的 `index--`/`index>0` 边界逐行复刻；未插入的 chunk 保留在 remaining）；
   - `distanceToSqr <= 32²` 的近子块进 `near`；`near` 按 `dirty_less`（源 `DirtyChunkSorter`：visible 恒 true、id=原 dirty 下标、y=cy*16、子块中心距离）排序；
   - 压缩：非空 `to_add` 项从 `remaining` 移除，其余保持原顺序（源 :721-741）；
2. `PlayApp::update` 重建段改按源顺序：
   - `start = Instant::now()`（源 `chunkWatch.start()` 在 near 前）；
   - `near.iter().rev()` 全部重建（源 `for (i = size-1; i >= 0; i--)`）；
   - `for i in (0..3).rev()` 处理 `to_add[i]`：
     - 时间预算：`start.elapsed() >= 10ms` → break（源非空 toAdd 在压缩中已被移除 → 本次未重建的远子块不再保留；源行为）；
     - visible 提前退出：`!visible && i != 2`（源 `i != count-1`）→ 把 `to_add[i]`（及 `to_add[0]`，若 i!=0 且不同）放回 pending，break（源 `toAdd[i]=NULL; toAdd[0]=NULL; break;` 后清空项不被压缩移除 → 留在 dirtyChunks）；
     - 否则重建该子块；
   - `pending_dirty_chunks = pending`；
3. 核对：`TilePlanter` 项（id 338，tile_id 83）Rust `icon: 27` 已定义（源 `setIcon(11,1)` = 11+16=27）→ `breaking_item_icon` 走 `icon>=0` 分支，无 fallback；
   Slab 已由 PORT-NET-151 固定 `getIcon(0)`=5（iconcrack 传 `getIcon(0)`）；
4. 测试：`dirty_selection_matches_source_toadd_insertion_and_compaction`（替换旧 dirty 预算测试）：
   dirty `[(0,4,0),(2,4,0),(4,4,0),(5,4,0),(6,4,0),(8,4,0),(0,0,0)]`，player (40,70,8)，pcx=2,pcz=0：
   - `near == [(2,4,0)]`；
   - `to_add == [None, Some((4,4,0)), Some((0,4,0))]`（源插入边界：只有 2 个进入 toAdd；其余被 dirty_less 阻断）；
   - `remaining == [(5,4,0),(6,4,0),(0,0,0)]`（原顺序压缩；视野外 (8,4,0) 丢弃）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | toAdd 插入边界 | 上述 dirty 列表 | `[None, Some((4,4,0)), Some((0,4,0))]` | L1 |
| 2 | near 选择 | 同上 | `[(2,4,0)]`（d=4 ≤ 1024） | L1 |
| 3 | remaining 顺序 | 同上 | `[(5,4,0),(6,4,0),(0,0,0)]` 原顺序 | L1 |
| 4 | 视野外丢弃 | (8,4,0)（cx=8 > 2+4） | 不在任何输出 | L1 |
| 5 | 既有测试 | 其余 97 项 | 全通过 | L1 |

## 3. 源行为笔记

- `LevelRenderer::updateDirtyChunks`（LevelRenderer.cpp:593-749，`slow=false`）：`const int count=3; Chunk* toAdd[count]={NULL};`；
- 远子块插入（:635-656）：
  `if (chunk->distanceToSqr(player) > 1024.0f) { int index; for (index=0; index<count; index++) { if (toAdd[index] != NULL && dirtyChunkSorter(toAdd[index], chunk) == false) break; } index--; if (index > 0) { int x=index; while (--x != 0) { toAdd[x-1]=toAdd[x]; } toAdd[index]=chunk; } continue; }`；
- 近子块（:662-671）：`nearChunks->push_back(chunk); dirtyChunks[i]=NULL;`；排序 :680-682；逆序重建 :684-688；
- 远子块重建（:695-715）：`for (i=count-1; i>=0; i--) { chunk=toAdd[i]; if (!chunk) continue; ttt=chunkWatch.stopContinue(); if (ttt >= MaxFrameTime) break;
  if (!chunk->visible && i != count-1) { toAdd[i]=NULL; toAdd[0]=NULL; break; } chunk->rebuild(); chunk->setClean(); secondaryRemoved++; }`；
- 压缩（:717-745）：保留 `dirtyChunks` 中非 NULL 且不等于任何非空 `toAdd[i]` 的项（保持原顺序）；
- `DirtyChunkSorter`：可见优先 → 距离升序 → `id` 大优先；`getLinearCoord` / `cullStep`（PORT-NET-151）；
- `TilePlanterItem`（Item.cpp:256）：`Item::reeds = (new TilePlanterItem(82, Tile::reeds))->setIcon(11,1)`（icon=11+16=27）；
- `StoneSlabTileItem::getIcon(aux)` 覆写（PORT-NET-151 已按 getIcon(0)=5）；
- `chunkWatch.stopContinue()` 以毫秒递减计时；`MaxFrameTime = 1.0f/100.0f`。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`DirtyChunkSelection`、`select_dirty_chunks_source`；`PlayApp::update` near 逆序 + toAdd 2→0 + 时间/visible 提前退出 + pending = remaining 及清空项；测试更新；
- 差异登记：
  1. `DirtyChunkSorter` 的 `id` 平局：源使用 `Chunk::id`（LevelRenderer 建立子块顺序的全局递增 id，`updateChunks` 分配）；Rust 以 dirty 列表原下标作 id（近似；平局同距时顺序可能不同）；
  2. 源 `chunkWatch` 基于 `getTimeMs()`（毫秒，进程运行时钟）；Rust `Instant::now()` 单调高精度计时；`MaxFrameTime=10ms` 判定近似（更精确）；
  3. 源时间预算 break 后非空 toAdd 项已被压缩移除（不再重建，源行为）；Rust 同样不再保留（逐行复刻）；
  4. 源 `visible` 取 `Chunk::visible`（上一次 cull 结果，受 cullStep 节流/遮挡查询影响）；Rust 取现有 mesh 的 `visible`（无对应 mesh 默认 true；不建模遮挡查询）；
  5. 源 `toAdd` 项在源中为 chunk 指针（可见时即脏子块本体）；Rust 以子块键表达；
  6. 其余保留：遮挡查询未建模；`getTimeMs()` 基准差异；Slab 其他 aux/其他 TileItem 纹理表既有；`animate_tick` 时间种子；`TilePlanter` icon=27 既有 item_table 数据（无代码改动）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `select_dirty_chunks_source` 逐行复刻 toAdd 插入/near 排序/压缩；
- [x] PlayApp 重建顺序与时间/visible 提前退出与源一致（含时间 break 丢弃语义）；
- [x] 测试通过；全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-35：`updateDirtyChunks` 选择/重建精确复刻 |
| 实现 | `play.rs`：`DirtyChunkSelection`、`select_dirty_chunks_source`（toAdd[3] 插入/近排序/压缩）、`PlayApp::update` 重建顺序与提前退出、测试 |
| 测试 | `mc-client --lib` **98/98**（`dirty_selection_matches_source_toadd_insertion_and_compaction` 替换旧预算测试）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | DirtyChunkSorter id 平局用 dirty 下标近似；chunkWatch 为 Instant 近似；visible 取现有 mesh（遮挡查询未建模）；getTimeMs 基准；其余既有登记 |
