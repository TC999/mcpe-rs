---
id: PORT-NET-131
title: "ADR-002 阶段 4c 后续-14：本地预测方块变更按区块脏粒度（Level.client_tile_changes 队列 + Game 脏区块消费）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-131.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-130]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-130 §4 差异 5 + LevelListener 客户端路径）

- 本地预测（破坏/放置）此前在联机窗口仍 `geometry_dirty` 全量重建；源 `Level::tileUpdated` → `sendTileUpdated` →
  `LevelListener::tileChanged` → `LevelRenderer::tileChanged` → `setDirty(±1)` 只脏对应区块（Level.cpp:660-670、LevelRenderer.cpp:871-874）；
- 源 `_listeners` 注册表在 Rust 中由显式队列/脏区块消费等价表达（服务器广播仍用 `pending_tile_changes`/`tick_tile_changes`）。

## 1. 目标

1. `Level` 新增 `client_tile_changes: Vec<(i32,i32,i32)>`；`multiplayer_client` 下 `set_tile` / `set_tile_and_data` / `set_data`
   实际变化时 push `(x,y,z)`（源 `tileUpdated` → listener 的队列化等价）；无变化/非联机客户端不记录；
2. `Game`：
   - `mark_local_geometry_dirty()`：单机置 `geometry_dirty = true`（既有全量路径）；联机不置（交由 `client_tile_changes`）；
   - 替换 3 处本地预测 `geometry_dirty = true`（生存破坏成功 / 创造破坏成功 / `use_item_on` 放置成功）；
   - `drain_local_tile_changes()`：消费 `level.client_tile_changes`，每条按 `(x±1)>>4, (z±1)>>4` 标脏区块（源 `tileChanged` ±1 邻域）；
   - 在 `tick_network`（每帧）与 `tick_remote`（世界 tick 后）调用；
3. 测试：`play.rs` 单元 `local_prediction_changes_mark_chunk_dirty`（StartGame 同步后 `level.set_tile` → `tick_network` → `take_dirty_chunks` 含 `(0,0)`）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 记录本地变更 | `multiplayer_client=true`，`set_tile(1,20,1,1)`（0→1） | `client_tile_changes` 含 `(1,20,1)` | L1 |
| 2 | 无变化不记录 | 同坐标 `set_tile(1,20,1,1)` 再设（值不变） | `client_tile_changes` 不新增 | L1 |
| 3 | 非联机不记录 | `multiplayer_client=false` 的 `set_tile` | `client_tile_changes` 为空；既有单机 `geometry_dirty` 路径不变 | L1 |
| 4 | 脏区块消费 | Game（联机，已同步）本地 `set_tile` → `tick_network()` → `take_dirty_chunks()` | 含 `(0,0)`（`(1±1)>>4, (1±1)>>4` 邻域） | L1 |
| 5 | 单机不变 | 单机 `start_destroy`/`use_item_on`/破坏 | `geometry_dirty == true`（全量重建既有行为）；s1_play/golden 全绿 | L1 |

## 3. 源行为笔记

- `Level::tileUpdated(x,y,z,tile)`（Level.cpp:667-670）：`sendTileUpdated(x,y,z); updateNeighborsAt(x,y,z,tile);`；
- `Level::sendTileUpdated`（:660-664）：遍历 `_listeners` 调用 `tileChanged(x,y,z)`；
- `LevelRenderer::tileChanged`（LevelRenderer.cpp:871-874）：`setDirty(x-1, y-1, z-1, x+1, y+1, z+1)`；
- `Level::setTile`（Level.cpp:643-650）→ `setTileNoUpdate` + `tileUpdated`；`Level::setTileAndData`（:652-658）→ `tileUpdated`；`Level::setData`（:607-622）→ `tileUpdated`；
- `GameMode::destroyBlock` / `useItemOn`：本地调用 `level->setTile*`（客户端预测），触发 `tileUpdated` → 渲染脏标记；
- `Level::setTileNoUpdate`（:579-587）等 no-update API 不调用 `tileUpdated`（ChunkData 路径另由 handler 的 setTilesDirty 标脏）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：字段 `client_tile_changes`（`Level::new` 空）；`set_tile` 末尾、`set_tile_and_data` 末尾、`set_data` 变化后：`if self.multiplayer_client { self.client_tile_changes.push((x,y,z)); }`；
- `crates/mc-client/src/play.rs`：`mark_local_geometry_dirty()`（仅 `remote.is_none()` 置 `geometry_dirty`）；`drain_local_tile_changes()`（±1 邻域入 `remote_dirty_chunks`）；
  `tick_network` 末尾与 `tick_remote` 的 `sync_remote_gui_messages` 后调用；3 处本地预测置脏改为 `mark_local_geometry_dirty()`；
- 测试：`local_prediction_changes_mark_chunk_dirty`；
- 差异登记：
  1. 源 `_listeners` 为多播注册表（LevelRenderer、其他监听者）；Rust 以 `client_tile_changes` 队列 + 窗口脏区块消费实现客户端渲染监听（等价）；服务器广播继续使用既有 `pending_tile_changes`/`tick_tile_changes`（非本队列）；
  2. 源 `tileChanged` 的 ±1 含 y；Rust 只 x/z ±1（y 整列重建，同 PORT-NET-130 差异）；
  3. `set_tile_no_update` 不记录（源 no-update 不调 tileUpdated；ChunkData 由会话 `dirty_chunks` 3×3 覆盖）；
  4. `client_set_*` 预测回滚方法调用 `set_tile_and_data`/`set_data` 也会记录脏区块（源 `MultiPlayerLevel` 覆写的 super no-update 路径不调 `tileUpdated` → 差异，多一次邻居通知/脏标记；沿 PORT-NET-119 差异补充登记）；
  5. 本地预测在联机模式下不再置 `geometry_dirty`（全量重建）；源对应仅脏区块；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level.client_tile_changes` 记录（set_tile/set_tile_and_data/set_data，仅联机客户端实际变化）；
- [x] `Game` 本地预测路径改走脏区块消费，单机 `geometry_dirty` 全量路径不变；
- [x] 单元测试通过；`cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-world -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-14：本地预测方块变更按区块脏粒度 |
| 实现 | `mc-world::Level`：`client_tile_changes` + set_tile/set_tile_and_data/set_data 记录（multiplayer_client）；`play.rs`：`mark_local_geometry_dirty`（单机 geometry_dirty/联机走队列）、`drain_local_tile_changes`（±1 邻域 → remote_dirty_chunks）、tick_network/tick_remote 调用、3 处本地预测置脏替换 |
| 测试 | `mc-client --lib` **62/62**（+1 `local_prediction_changes_mark_chunk_dirty`）；`multiplayer_loopback` 12/12；`cargo test -j 2 -p mc-world -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、未触发动作包等） |
