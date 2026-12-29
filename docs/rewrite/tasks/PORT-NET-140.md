---
id: PORT-NET-140
title: "ADR-002 阶段 4c 后续-23：窗口区块渲染排序（DistanceChunkSorter + 同距平局保持输入序）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - docs/rewrite/tasks/PORT-NET-140.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-139]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（用户剩余差异 5 的“同距区块排序平局顺序”）

源 `LevelRenderer::render`（LevelRenderer.cpp:331-333）每帧 `resortChunks` + `DistanceChunkSorter` 排序 `sortedChunks` 后按序绘制；
`DistanceChunkSorter`（DistanceChunkSorter.h:15-23）：`d=c->distanceToSqr(player)`，`d>32² && y<64` 时 `d*=10`，
`return d0 < d1`（无平局判据）。Rust 窗口此前按 `meshes` 构建顺序上传/绘制（无距离排序）。

## 1. 目标

1. `play::sort_chunk_order(chunks, px, py, pz) -> Vec<usize>`：源 `Chunk::distanceToSqr`（区块中心 `(cx*16+8, 64, cz*16+8)`，
   Rust 16×128 整列区块的中心近似）+ `chunk_sorter::distance_less`（复用既有 L0 端口：远处低 y ×10）；
   平局保持输入顺序（Rust 稳定排序）；
2. `PlayApp::update` 末尾调用 `sort_render_meshes()`（源 `LevelRenderer::render` 每帧排序），按 `sort_chunk_order` 重排 `meshes`；
3. `WindowApp::upload_meshes` 增量分支：上传变更区块后把 `uploaded` 重排为 `app.meshes` 顺序（缓冲按 `(cx,cz)` 复用，缺失才上传），
   使 GPU 绘制顺序与源 `sortedChunks` 一致；全量重建分支已按 `app.meshes` 顺序上传；
4. 测试：`render_chunk_distance_order_matches_distance_sorter_with_stable_ties`（近→远；近距平局；远距平局（×10 双方相同）；非平局）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 距离排序 | chunks [(0,0),(1,0),(2,0)], player (100,70,8) | 顺序 [2,1,0]（中心距离 3636 < 5812 < 8500） | L1 |
| 2 | 近距平局 | chunks [(0,0),(1,0)], player (16,70,8) | [0,1]（对称距离相等 → 输入顺序） | L1 |
| 3 | 远距平局 | chunks [(14,0),(10,0)], player (200,70,8) | [0,1]（d=1060>32²，双方 ×10 相等 → 输入顺序） | L1 |
| 4 | 一般排序 | chunks [(3,3),(0,0),(2,1)], player (0,70,0) | [1,2,0]（164 < 2212 < 6308） | L1 |

## 3. 源行为笔记

- `LevelRenderer::render`（LevelRenderer.cpp:331-333）：`resortChunks(floor(player.x), floor(player.y), floor(player.z));` + `DistanceChunkSorter distanceSorter(player); std::sort(sortedChunks, sortedChunks+chunksLength, distanceSorter);`；
- `resortChunks`（:241-290）：每帧折叠区块位置（位置环绕，Rust 已有 `chunk_resort` L0）；
- `DistanceChunkSorter::operator()`（DistanceChunkSorter.h:15-23）：`if (d0 > 32*32 && c0->y < 64) d0 *= 10.0f; ... return d0 < d1;`（无平局判据）；
- `Chunk::setPos`（Chunk.cpp）：`xm = x + xs/2; ym = y + ys/2; zm = z + zs/2`；`Chunk::distanceToSqr(player)`：`(player.x-xm)²+(player.y-ym)²+(player.z-zm)²`；
- `LevelRenderer::renderChunks`（:537-581）：按 `sortedChunks` 顺序加入 RenderList 并绘制。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`pub fn sort_chunk_order`；`PlayApp::sort_render_meshes` 在 `update` 末尾调用（每帧排序）；
- `crates/mc-client/src/play_window.rs`：`upload_meshes` 增量分支重排 `uploaded` 为 `app.meshes` 顺序（并按序补传缺失缓冲）；
- `crates/mc-client/src/chunk_sorter.rs`：既有 `distance_less`（PORT-CLIENT-102）直接复用；
- 差异登记：
  1. Rust 网格为 16×128 整列区块（无源 16³ y 子块）→ 中心 y 取 64、`SortChunk.y=0`：
     `d>32² && y<64` 的 ×10 对每个整列区块在远处统一生效（源按子块 y 区分，仅 y<64 的子块受罚）；
  2. 平局顺序：Rust 稳定排序保持输入顺序（meshes 构建顺序/上次顺序）；源 `std::sort` 对相等元素顺序未指定（实现相关）；
     DirtyChunkSorter 的 id 平局判据已在 `dirty_less`（既有）；
  3. 渲染排序以整列区块为粒度；源按 16³ 子块排序（随 16³ 子块差异延续）；
  4. `resortChunks` 的位置环绕（负坐标折叠）在渲染排序中未重做：Rust 网格坐标即世界区块坐标（`chunk_resort` L0 已有折叠函数，窗口未使用）；
  5. 排序在 `PlayApp::update`（每帧）做，源在 `LevelRenderer::render` 每帧做（同频）；`update` 无网格变化时也重排（O(n log n)，n=视距²）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `sort_chunk_order` 与源 `DistanceChunkSorter` 距离公式一致（含低 y ×10 惩罚），平局保持输入顺序；
- [x] `PlayApp::update` 每帧重排 meshes；窗口 `uploaded` 与 `meshes` 顺序一致（增量分支复用/补传）；
- [x] 测试覆盖 4 类排序；fmt/clippy/test/golden 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-23：窗口区块渲染距离排序与平局顺序 |
| 实现 | `play::sort_chunk_order` + `PlayApp::sort_render_meshes`（update 末尾）；`play_window::upload_meshes` 增量分支按 `app.meshes` 顺序重排 `uploaded` |
| 测试 | `mc-client --lib` **81/81**（+1 `render_chunk_distance_order_matches_distance_sorter_with_stable_ties`）；`cargo test -j 2 -p mc-client -p mc-world` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 差异 4 的 tickEntities 单表插入序 / MultiPlayerLevel::reEntries / 实体攻击交互；差异 5 的 animateTick / 16³ y 子块与每帧重建预算 |
