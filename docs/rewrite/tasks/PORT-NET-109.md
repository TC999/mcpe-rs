---
id: PORT-NET-109
title: "ADR-002 阶段 4b-3c-2：tickTiles 调度骨架（_chunksToPoll 9×9 + 每区块 20 次随机采样 + _randValue/_addend + Tile::shouldTick 表与 Tile::tick 分派）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/tile_tick.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-server/tests/net_server_loopback.rs
  - docs/rewrite/tasks/PORT-NET-109.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-108, PORT-NET-102]
equivalence: L1
estimate: 0.5d
---

## 0. ADR-002 阶段 4b-3c 剩余拆分（本卡裁定）

| 子阶段 | 范围 | 卡 |
|---|---|---|
| 4b-3c-2 | `tickTiles` 调度骨架（pollChunkOffsets 57 对偏移 × 20 随机采样 + `_randValue/_addend` + `shouldTick` 表 + `Tile::tick` 分派点） | PORT-NET-109（本卡） |
| 4b-3c-3 | `Tile::tick` 各覆写（Grass/红石矿/冰/雪/作物/液体…）移植（逐批） | 待开卡 |
| 4b-3c-4 | `ChunkSource::tick` / tileEntities tick / `tickEntities` 的 `pendingRemoved` 清理 | 待开卡 |

## 1. 目标

移植源 `Level::tickTiles()`（Level.cpp:257-337）的**调度骨架**，并在 `Level::tick` 中接入：

- `_chunksToPoll`：对每个玩家，取 `floor(px/16)` 加 `pollChunkOffsets`（Level.cpp:260-267，菱形 57 对偏移，并非满 9×9），仅保留 `0 <= x,z < CHUNK_CACHE_WIDTH(16)`；
- `_randValue = _randValue * 3 + _addend`（32-bit 回绕）；`val = _randValue >> 2`；`x = val & 15; z = (val >> 8) & 15; y = (val >> 16) & 127`；
- 每区块 20 次采样，`id = chunk.getTile(x, y, z)`，`shouldTick[id]` 为真时 `Tile::tiles[id]->tick(level, xo+x, y, zo+z, &random)`；
- 建 `Tile::shouldTick[]` 表（`setTicking(true)` 注册的 20 个 id）与 `tick_tile` 分派点（当前所有 `Tile::tick` 覆写都未移植 → no-op，差异登记，后续卡逐个填）。

源路径：
- `cpp/handheld/src/world/level/Level.cpp:257-337`（`tickTiles`）；`:42-43`（`_randValue(42184323)`、`_addend(1013904223)`）；`:234`（`Level::tick` 内 `tickTiles()` 在 `tickPendingTicks` 之后）；
- `cpp/handheld/src/world/level/Level.h:323-324`（`_randValue`/`_addend`）、`:329`（`_chunksToPoll`）；
- `cpp/handheld/src/world/level/ChunkPos.h:22-36`（`hashCode` + `operator<`：`std::set<ChunkPos>` 排序）；
- `cpp/handheld/src/world/level/tile/Tile.cpp:55`（`shouldTick[] = {false}`）、`:694-697`（`setTicking`）；
- `setTicking(true)` 位置：GrassTile.cpp:9、LiquidTile.h:141、LiquidTileStatic.h:17-18（仅 lava）、LeafTile.h:36、Bush.h:17/23、Mushroom.cpp:8、TorchTile.h:20、CropTile.cpp:7、FarmTile.h:18、RedStoneOreTile.h:20-22（仅 lit=74）、TopSnowTile.h:20、IceTile.h:19、SnowTile.h:19、CactusTile.h:23、ReedTile.h:21、StemTile.cpp:5。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 无玩家 | `level.entities` 空 | `tick_tiles` 不采样、`rand_value` 不变 | L1 |
| 采样计数 | 玩家在 (8,64,8)（pcx=0,pcz=0，菱形界内 19 区块） | `rand_value` 推进 `20×19=380` 次 `v*3+1013904223` | L1 |
| 采样计数（边界） | 玩家在 (16,64,16)（pcx=1 → 菱形界内 30 区块） | 推进 `20×30=600` 次 | L1 |
| 采样坐标 | `rand_value` 初始 42184323 | `val=rand>>2`；`x=val&15, z=(val>>8)&15, y=(val>>16)&127` | L1 |
| shouldTick 表 | 20 个 id | true：2,8,10,11,18,37,38,39,40,50,59,60,74,78,79,80,81,83,105,254；其余 false（含 0,1,9,12,13,73,95） | L1 |
| Tile::tick 分派 | 采样命中 shouldTick | 当前 `tick_tile` no-op（20 个 `Tile::tick` 覆写未移植，差异登记） | L1 |
| Level::tick 顺序 | 每次 `Level::tick` | `tick_tiles()` 在 `tick_pending_ticks(false)` 之后、`update_lights` 之前（源 `tickTiles` 位于 `tickPendingTicks` 之后） | L1 |
| 端到端 | `NetServer` Ready 后多次 tick | `level.rand_value` 变化（tickTiles 已运行） | L1 |

## 3. 源行为笔记

- `pollChunkOffsets`（Level.cpp:260-267）：57 对 `(dx,dz)`（菱形：dz=-4 行 dx∈{-1,0,1}；dz=-3 ∈{-2..2}；dz=-2 ∈{-3..3}；dz=-1/0/1 ∈{-4..4}；dz=2 ∈{-3..3}；dz=3 ∈{-2..2}；dz=4 ∈{-1,0,1}）；
- 源 `_chunksToPoll` 用 `std::set<ChunkPos>`（按 `hashCode` 升序）；`0 <= x,z < 16` 时 `hashCode = (x<<16)|z` → 等价 `BTreeSet<(x,z)>` 的 (x,z) 升序；
- `tickTiles` 循环：`for cp in _chunksToPoll { lc = getChunk(cp.x, cp.z); for i in 0..20 { _randValue = _randValue*3 + _addend; val = _randValue >> 2; x = val & 15; z = (val >> 8) & 15; y = (val >> 16) & 127; id = lc->getTile(x,y,z); if (Tile::shouldTick[id]) Tile::tiles[id]->tick(this, x+xo, y, z+zo, &random); } }`；
- `Tile::shouldTick`：`bool shouldTick[] = {false}`，`initTiles` 中 `setTicking(true)` 的表（见 §1）；`LiquidTileStatic` 仅 lava 为 true（calmWater 9 为 false、calmLava 11 为 true）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - 字段 `pub rand_value: i32`（默认 42184323，源 `_randValue`）；常量 `RAND_VALUE_INIT=42184323`、`ADDEND=1013904223`；`POLL_CHUNK_OFFSETS`（源 57 对偏移）；
  - `pub fn tick_tiles(&mut self)`：建 `BTreeSet<(i32,i32)>`（对每个玩家 `pcx=floor(x/16.0)` 等 9×9 偏移、`0..16` 界内）→ 按 (x,z) 升序遍历 → 每块 20 次采样（`wrapping_mul(3).wrapping_add(ADDEND)`、`>>2`、位掩码）→ `id = self.get_tile(xo+x, y, zo+z)` → `should_tick(id)` → `tick_tile(self, id, xo+x, y, zo+z)`；
  - `Level::tick`：`tick_pending_ticks(false)` 之后、`while self.update_lights() {}` 之前调用 `self.tick_tiles()`；
- `crates/mc-world/src/tile_tick.rs`（新）：`pub fn should_tick(id: i32) -> bool`（20 个 id）；`pub fn tick_tile(_level, _id, _x, _y, _z)`（no-op 分派点，注释列出未移植的 `Tile::tick` 覆写）；
- `crates/mc-world/src/lib.rs`：`pub mod tile_tick;`；
- 测试：`golden_level` +2（采样计数/边界 + should_tick 表/Level::tick 调用）；`mc-server` 集成 +1（`NetServer` tick 后 `rand_value` 变化）。

差异登记：
1. 20 个 `shouldTick` 方块的 `Tile::tick` 覆写全部未移植 → `tick_tile` no-op（后续 4b-3c-3 逐批移植；采样/表/顺序已与源一致）；
2. 源 `getChunk(cp.x, cp.z)` 对未加载区块会懒加载/生成；Rust `level.chunks` 不存在时 `get_tile` 返回 0（采样仍发生、id=0 → shouldTick false 跳过）——未生成/未加载区块的差异；
3. 源 `_chunksToPoll` 用 `std::set` 按 `hashCode`（`(x<<16)|z`）排序；在 `0<=x,z<16` 界内与 `BTreeSet<(x,z)>` 升序等价；
4. `_randValue` 初始 42184323、`_addend` 1013904223（int 32-bit 回绕）——Rust 用 `i32` wrapping；
5. 源 `Tile::tiles[id]->tick(..., &random)` 用 `level->random`；Rust `tick_tile` 在需要时从 `level.random` 取（当前 no-op）；
6. `tickTiles` 在源 `Level::tick` 的 `tickTiles` 之后是 `sendEntityData`（PORT-NET-107）；Rust `Level::tick` 以 `update_lights` 结尾（既有结构），`send_entity_data` 由 `ServerLevel::tick` 调用。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::tick_tiles` 调度（9×9 界内、排序、20 次采样、`_randValue` 序列）与源等价；
- [x] `should_tick` 20 个 id 表与源一致；`tick_tile` 分派点已建立（no-op 差异登记）；
- [x] `Level::tick` 在 `tick_pending_ticks` 之后调用 `tick_tiles`；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-3c-2：tickTiles 调度骨架 |
| 新模块 | `mc-world::tile_tick`：`should_tick(id)`（20 个 id，源 `Tile::shouldTick`）与 `tick_tile(level, id, x, y, z)` 分派点（当前 no-op，差异登记） |
| Level 新增 | 字段 `rand_value`（默认 `RAND_VALUE_INIT=42184323`）；常量 `RAND_VALUE_INIT`/`ADDEND=1013904223`/`POLL_CHUNK_OFFSETS`（57 对菱形偏移）；`tick_tiles()`（`_chunksToPoll` 菱形界内 `BTreeSet` 排序、每块 20 次采样、`wrapping_mul(3).wrapping_add(ADDEND)`、`>>2`、位掩码、`should_tick` → `tick_tile`）；`Level::tick` 在 `tick_pending_ticks(false)` 之后调用 `tick_tiles()` |
| 测试 | `mc-world` `golden_level` **31/31**（+1 `tick_tiles_schedules_20_samples_per_chunk_in_bounds`：无玩家不采样、玩家 (8,8) → 380 次、玩家 (16,16) → 600 次、`Level::tick` 调用）；`mc-world --lib` **83/83**（+1 `should_tick_matches_source_set_ticking`：20 true / 27 false）；`mc-server` `net_server_loopback` **13/13**（+1 `server_level_runs_tick_tiles`）；`cargo test -j 2 -p mc-world -p mc-net -p mc-server` 全绿 |
| 构建 | fmt / clippy（mc-world/mc-net/mc-server, -D warnings）通过；`python tools/golden/verify.py` 通过（files=203） |
| 关键发现 | (1) 源 `pollChunkOffsets` 是菱形 57 对而非 9×9 满方形（dz=-4 行 dx∈{-1,0,1}，…）→ 玩家在 (0,0) 区块界内 19 块 → 380 次采样；(2) 源 `_chunksToPoll` 用 `std::set<ChunkPos>`（`hashCode=(x<<16)|z`）在界内与 `BTreeSet<(x,z)>` 同序；(3) `shouldTick` 20 id 含 `LeafTile` 18/254、`LiquidTileDynamic` 8/10、`LiquidTileStatic` 仅 11（lava）；(4) 20 个 `Tile::tick` 覆写目前均未移植 → `tick_tile` no-op（骨架/采样已对拍，行为留 4b-3c-3）；(5) 玩家坐标 `floor(x/16)`（float）→ Rust `mth::floor(x/16.0)` |
| 后续 | PORT-NET-110：4b-3c-3 `Tile::tick` 覆写移植（Grass/红石矿/冰/雪/作物/液体/叶子…）；PORT-NET-111：4b-3c-4 `ChunkSource::tick` / tileEntities tick / `pendingRemoved` 清理 |

