---
id: PORT-NET-119
title: "ADR-002 阶段 4c 后续-2：本地预测与 updatesToReset（MultiPlayerLevel 覆写 + tick 回滚 + clearResetRegion）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - docs/rewrite/tasks/PORT-NET-119.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-118]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-117 §0「不在本卡」第 4 项）

本地预测与 `updatesToReset` 机制：源 `MultiPlayerLevel` 的 `ResetInfo`/`updatesToReset`/`TICKS_BEFORE_RESET`、
`setDataNoUpdate`/`setTileNoUpdate`/`setTileAndDataNoUpdate` 覆写、`doSetTileAndData`、`clearResetRegion`，以及 `tick` 中的倒计时回滚
（MultiPlayerLevel.h:22-36、:68-87、:155-194、:256）。

## 1. 目标

1. `Level` 新增 `ClientTileReset { x, y, z, ticks, tile, data }`、`CLIENT_RESET_TICKS = 80`（`TicksPerSecond * 4`）与 `client_update_resets: Vec<ClientTileReset>`；
2. 显式 `client_*` 方法（等价 `MultiPlayerLevel` 覆写）：
   - `client_set_data_no_update` / `client_set_tile_and_data_no_update` / `client_set_tile_no_update`：基类写入成功后压入
     `ClientTileReset { x,y,z,ticks:80, tile:旧 tile, data:旧 data }`；失败/值未变返回 false 不入列；
   - `client_do_set_tile_and_data`：先 `clear_reset_region(x,y,z,x,y,z)` 再 `set_tile_and_data`（不新增回滚项）；
   - `clear_reset_region(x0,y0,z0,x1,y1,z1)`：移除盒内项；
3. `Level::tick` 的 `multiplayer_client` 分支：每 tick 对 `client_update_resets` 倒计时，`ticks == 0` 时写回旧 tile/data 并移除
   （源 `super::setTileAndDataNoUpdate(r.tile, r.data)` + `sendTileUpdated`；Rust 无 listener → 无广播）；
4. 测试：`mc-world` `golden_level` 新增 1 项（覆盖记录/79 tick 未回滚/第 80 tick 回滚/setData 与 setTileAndDataNoUpdate 旧值/doSetTileAndData 清同格/clearResetRegion 盒）；
5. 不改既有 `set_tile_no_update`/`set_tile`/`set_tile_and_data` 基类语义；`ClientSideNetworkHandler::handle(ChunkDataPacket*)` 使用的基类 `setTileNoUpdate` 路径不产生回滚项（源 `Level*` 静态类型调用非虚方法）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 记录旧值 | `multiplayer_client=true`，空 (1,10,2)，`client_set_tile_no_update(1,10,2,7)` | tile=7；`client_update_resets.len()==1`；项 = (1,10,2,80,0,0) | L1 |
| 2 | 回滚时点 | 对 #1 连 `tick` 79 次 → 再 1 次 | 第 79 tick 仍 tile=7、列表非空；第 80 tick tile=0、列表空 | L1 |
| 3 | setDataNoUpdate | 已有 (2,5,2) tile=3 data=1 → `client_set_data_no_update(2,5,2,9)` | data=9；记录 (3,1)；80 tick 后回到 (3,1) | L1 |
| 4 | setTileAndDataNoUpdate | (2,5,2) 旧 (3,1) → `client_set_tile_and_data_no_update(2,5,2,4,3)` | 现在 (4,3)；记录旧 (3,1) | L1 |
| 5 | doSetTileAndData | 先 `client_set_tile_no_update(4,6,1,6)` 留下同格回滚项 → `client_do_set_tile_and_data(4,6,1,5,1)` | 回滚项清空；现在 (5,1) | L1 |
| 6 | clearResetRegion | 两个回滚项 (1,10,2)/(3,10,2) → `clear_reset_region(1,10,2,1,10,2)` | 仅剩 x=3 项 | L1 |
| 7 | 非联机无变化 | `multiplayer_client=false` 的既有测试/golden | 行为不变；`tick` 不处理 `client_update_resets` | L1 |

## 3. 源行为笔记

- `MultiPlayerLevel.h:22`：`TICKS_BEFORE_RESET = SharedConstants::TicksPerSecond * 4`（80）；
- `MultiPlayerLevel.h:24-36`：`ResetInfo { x,y,z,ticks,tile,data }`（构造 ticks=80）；
- `MultiPlayerLevel.h:68-76`（`tick`）：`for updatesToReset`：`if (--r.ticks == 0) { super::setTileAndDataNoUpdate(r.x,r.y,r.z,r.tile,r.data); super::sendTileUpdated(...); erase; } else ++it;`；
- `MultiPlayerLevel.h:79-87`（`clearResetRegion`）：盒内项 erase；
- `MultiPlayerLevel.h:155-183`：`setDataNoUpdate`/`setTileAndDataNoUpdate`/`setTileNoUpdate`：取旧 `t=getTile`、`d=getData`；若 `super::...` 成功 → `updatesToReset.push(ResetInfo(x,y,z,t,d))` 返回 true；
- `MultiPlayerLevel.h:185-194`（`doSetTileAndData`）：`clearResetRegion(x,y,z,x,y,z)`；若 `super::setTileAndDataNoUpdate(x,y,z,tile,data)` → `tileUpdated(x,y,z,tile)` return true；
- `MultiPlayerLevel.h:256`：`ResetInfoList updatesToReset`；
- 源基类同名方法非虚（Level.h:107-112、Level.cpp:569-658）；`ClientSideNetworkHandler::handle(ChunkDataPacket*)` 的 `level` 为 `Level*` → 写 ChunkData 走基类 `setTileNoUpdate`，不进入 `updatesToReset`；
- `Level::sendTileUpdated`（Level.cpp:660-664）→ 遍历 `_listeners` 的 `tileChanged`（Rust 无 listener 注册）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - 新增 `ClientTileReset`（`pub` 字段）、`CLIENT_RESET_TICKS = 80`、`Level.client_update_resets: Vec<ClientTileReset>`（`Level::new` 空）；
  - 新增 `client_set_data_no_update` / `client_set_tile_and_data_no_update` / `client_set_tile_no_update`：
    先取 `get_tile`/`get_data` 旧值，调用既有 `set_data`/`set_tile_and_data`/`set_tile_no_update`，成功则 push `ClientTileReset { ticks: CLIENT_RESET_TICKS, tile: old_tile, data: old_data }`；
  - `client_do_set_tile_and_data`：`clear_reset_region(x,y,z,x,y,z)` + `set_tile_and_data`；
  - `clear_reset_region`：`retain(|r| !(x0..=x1 且 y0..=y1 且 z0..=z1))`；
  - `Level::tick` 客户端分支（PORT-NET-118 引入）在 `update_sky_darken` 后：`while i < len { resets[i].ticks -= 1; if == 0 { remove(i); set_tile_and_data(r.x,r.y,r.z,r.tile,r.data); } else i += 1; }`（源 `--ticks == 0` 的等价）；
- 测试：`crates/mc-world/tests/golden_level.rs` 追加 `client_multiplayer_level_reset_mechanism_matches_source` 覆盖 §2 #1-#6；
- 差异登记：
  1. 源 `MultiPlayerLevel` 覆写的是**非虚**基类方法（仅 `MultiPlayerLevel*` 静态类型可达）；Rust 不改变既有基类方法，改以显式 `client_*` 方法表达（`handle_chunk_data` 路径不变，不产生回滚项）；
  2. 回滚写回用 `set_tile_and_data`（含 chunk hooks/光照；源为 `super::setTileAndDataNoUpdate` + `sendTileUpdated`）；`sendTileUpdated` 无 listener，`update_neighbors_at` 在 `is_client_side` 下 no-op（等价）；
  3. 源 `sendTileUpdated` 的 `_listeners` 广播未建模（Rust 无 listener 注册，既有差异）；
  4. `MultiPlayerLevel` 的实体覆盖（`putEntity`/`getEntity`/`forced`/`reEntries`/`entitiesById`）未建模：源 `addEntity` 仅在失败时入 `reEntries`、`tick` 每 tick 最多重加 10 个；Rust 分表 Vec 添加恒成功、按 id 查找已由既有 get_entity 覆盖（差异登记）；
  5. 源 `MultiPlayerLevel::setTileNoUpdate` 走基类 `LevelChunk::setTile` 的 hooks（onRemove/光照）；Rust 既有 `set_tile_no_update` 为 raw 写入（既有差异，本卡沿用）；本卡 client_* 的旧值记录/回滚行为与源一致；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `client_set_data_no_update` / `client_set_tile_no_update` / `client_set_tile_and_data_no_update` 记录旧 tile/data（ticks=80）；
- [x] `client_do_set_tile_and_data` 清同格回滚项并写入；`clear_reset_region` 只清盒内；
- [x] `Level::tick` 客户端分支按 80 tick 回滚旧值并移除；单机/服务端默认行为不变；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-world -p mc-client -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-2：本地预测/updatesToReset（MultiPlayerLevel 覆写） |
| 实现 | `Level`：`ClientTileReset` + `CLIENT_RESET_TICKS=80` + `client_update_resets`；`client_set_data_no_update`/`client_set_tile_no_update`/`client_set_tile_and_data_no_update`/`client_do_set_tile_and_data`/`clear_reset_region`；`tick` 客户端分支 80 tick 回滚 |
| 测试 | `mc-world` `golden_level` **37/37**（+1 `client_multiplayer_level_reset_mechanism_matches_source`）；相关 crate 测试全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | PORT-NET-120：服务器发现/JoinGameScreen UI |
