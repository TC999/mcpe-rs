---
id: PORT-NET-133
title: "ADR-002 阶段 4c 后续-16：窗口 GPU 区块缓冲增量上传（PlayApp.rebuilt_chunks/full_rebuild）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - docs/rewrite/tasks/PORT-NET-133.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-132]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-130 §4 差异 6）

`WindowApp::upload_meshes` 在 `rebuilt` 时清空 `uploaded` 并重传全部 meshes（`mem::take(app.meshes)` 后全量上传）；
源 `LevelRenderer::updateDirtyChunks` 只对脏 RenderChunk `rebuild()`（LevelRenderer.cpp:615/686），`allChanged` 才全量（:180-212）。

## 1. 目标

1. `PlayApp` 新增 `pub rebuilt_chunks: Vec<(i32,i32)>`、`pub full_rebuild: bool`（`from_game` 置空/false）；
   - `PlayApp::update` 全量分支：`full_rebuild = true; rebuilt_chunks.clear();`；
   - 增量脏区块分支：每个在视距内处理过的区块 push `(cx,cz)`（去重）；
2. `WindowApp::upload_meshes`：
   - `full_rebuild`：清空 `uploaded`，上传 `app.meshes` 全部；
   - 否则：对 `rebuilt_chunks` 逐区块移除旧 `uploaded` 条目，若 `app.meshes` 中存在该区块则上传新网格（不存在则只移除）；
   - 不再 `mem::take(app.meshes)`；
3. 测试：`playapp_full_rebuild_sets_upload_plan`（首帧 `update` 后 `full_rebuild == true`、`rebuilt_chunks` 空）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 首帧/全量 | `PlayApp::new_remote` → `update()` | `full_rebuild=true`；`rebuilt_chunks.is_empty()`；窗口全量上传 | L1 |
| 2 | 跨区块移动 | 玩家所在区块变化 | 全量重建 → `full_rebuild=true`；窗口清空重传 | L1 |
| 3 | 增量脏区块 | `dirty_chunks`（视距内） | 只重建并记录这些 `(cx,cz)`；窗口只重传对应 GPU 缓冲（旧缓冲替换） | L1 |
| 4 | 区块移除 | 脏区块网格不存在（区块卸载） | 窗口移除对应 `uploaded` 条目 | L1 |
| 5 | 渲染等价 | 上述任一 | `uploaded` 与 `app.meshes` 内容一致（按 `(cx,cz)` 一一对应） | L1 |

## 3. 源行为笔记

- `LevelRenderer::updateDirtyChunks`（LevelRenderer.cpp:593-621、:622-690）：只对 `dirtyChunks` 的 `chunk->rebuild(); chunk->setClean();`；
- `LevelRenderer::allChanged`（:180-212）：所有 RenderChunk `setDirty()` 并加入 `dirtyChunks`（触发全量重建）；
- `Chunk::rebuild`（Chunk.cpp）：重新生成对应子块顶点/GL 缓冲；
- `LevelRenderer::render`/`setDirty*` 见 PORT-NET-130。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`PlayApp { rebuilt_chunks, full_rebuild }`；`update` 全量分支 `/ 增量分支` 维护；
- `crates/mc-client/src/play_window.rs`：`upload_meshes` 按 `full_rebuild` 整表上传或按 `rebuilt_chunks` 局部替换/移除；
- 测试：`play.rs` `playapp_full_rebuild_sets_upload_plan`；
- 差异登记：
  1. 源按 RenderChunk 16³ 子块重建/上传；Rust 按 16×128 列区块（同 PORT-NET-130）；
  2. 全量重建（`allChanged` 等价）在单机/跨区块/`geometry_dirty` 时仍全量上传（源同）；
  3. `WindowApp::upload_meshes` 无 GPU 的自动化测试（依赖 wgpu surface）；通过 `rebuilt_chunks/full_rebuild` 账面 + 窗口冒烟验证；
  4. 源重建预算/排序（`updateDirtyChunks` 近距/远距 + 每帧预算）仍不建模（沿 PORT-NET-130 差异）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `PlayApp` 记录 `rebuilt_chunks`/`full_rebuild`；全量与增量分支正确；
- [x] `WindowApp::upload_meshes` 全量/增量上传与移除；不再搬移 `app.meshes`；
- [x] 单元测试通过；`cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-16：窗口 GPU 区块缓冲增量上传 |
| 实现 | `play.rs`：`PlayApp.rebuilt_chunks`/`full_rebuild`（update 全量/增量分支维护）；`play_window.rs`：`upload_meshes` 全量清空上传或按 `rebuilt_chunks` 逐区块移除旧缓冲 + 上传新网格 |
| 测试 | `mc-client --lib` **64/64**（+1 `playapp_full_rebuild_sets_upload_plan`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、未触发动作包等） |
