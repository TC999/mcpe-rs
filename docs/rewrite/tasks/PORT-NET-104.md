---
id: PORT-NET-104
title: "ADR-002 阶段 4b-1：服务端世界生成（worldgen 下沉 mc-world + NetServer 启动生成 + setInitialSpawn + dedicated 默认值）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/worldgen.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_worldgen.rs
  - crates/mc-client/src/worldgen.rs
  - crates/mc-server/src/net_server.rs
  - crates/mc-server/src/main.rs
  - crates/mc-server/tests/net_server_loopback.rs
  - docs/rewrite/tasks/PORT-NET-104.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-103, PORT-WORLD-045]
equivalence: L1
estimate: 0.5d
---

## 0. ADR-002 阶段 4b 拆分（本卡裁定）

阶段 4b 原定义为「服务端世界加载/生成与 ServerPlayer 生命周期」，拆为三小卡：

| 子阶段 | 范围 | 卡 |
|---|---|---|
| 4b-1 | 服务端世界生成（worldgen 下沉 mc-world + NetServer 启动生成 + `setInitialSpawn` + dedicated 默认值） | PORT-NET-104（本卡） |
| 4b-2 | ServerPlayer 生命周期（`ServerPlayer.cpp` 剩余：take/hurtArmor/completeUsingItem/容器/stopSleepInBed/`_sentHealth`） | 待开卡 |
| 4b-3 | 服务端世界 tick（`ServerLevel::tick` / `CreatorLevel::tick` / chunkSource tick 循环） | 待开卡 |

## 1. 目标

让 `NetServer` 启动即拥有源 dedicated 的 16×16 区块世界（seed 可配）并得到源 `Level::setInitialSpawn` 的出生点；把区块生成逻辑从 mc-client 下沉到 mc-world，供客户端与服务端共用（避免分叉）。同时修正阶段 4a 的 dedicated 默认值：`is_creative=true`（源 `main_dedicated.cpp:55` `LevelSettings(getEpochTimeS(), GameType::Creative)`）与 `max_connections=16`（源 `Minecraft::hostMultiplayer` 的 `STANDALONE_SERVER` 分支 `host(user->name, port, 16)`）。

源路径：
- `cpp/handheld/src/main_dedicated.cpp:55-59`（settings = Creative；`selectLevel` → `hostMultiplayer(port)`）；
- `cpp/handheld/src/client/Minecraft.cpp:250-267`（`selectLevel` = 构造 `ServerLevel` + `setLevel` → `prepareLevel`）；
- `cpp/handheld/src/client/Minecraft.cpp:359-432`（`prepareLevel`：16×16 区块生成 → 光照 → `setInitialSpawn`）；
- `cpp/handheld/src/client/Minecraft.cpp:1297-1311`（`hostMultiplayer`：`#ifdef STANDALONE_SERVER host(user->name, port, 16)`）；
- `cpp/handheld/src/world/level/Level.cpp:429-445`（`setInitialSpawn`）、`:467-473`（`getTopTile`）；
- `cpp/handheld/src/world/level/dimension/Dimension.cpp:40-50`（`isValidSpawn`）；
- `cpp/handheld/src/world/level/Level.cpp:39`（`random(1)`）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 世界生成 | `NetServer` 默认配置（`generate_world=true`、seed 0）启动 | `level.chunks.len()==256`（cx,cz ∈ 0..16）；`level.seed==config.seed` | L1 |
| 生成共用 | `mc_world::worldgen::generate_world` 与 `generate_chunks(radius=1)` | 重叠区块（(0,0)/(1,1)/(0,1)/(1,0)）逐字节相同（同一份实现） | L1 |
| 确定性 | 同 seed 两次 `generate_world` | 全部区块 `data.blocks` 相同 | L1 |
| 初始出生点 | 生成后的 `level.set_initial_spawn()` | 起点 (128,128)；结果 `is_valid_spawn(x,z)` 为真；`spawn=(x,64,z)`；使用 `level.random` | L1 |
| 出生点有效性 | `is_valid_spawn(x,z)` | `get_top_tile(x,z)` != 95 且 `collision::is_solid_render(top)`；`get_top_tile` 从 y=63 向上取首个非空方块 | L1 |
| StartGame 坐标 | 客户端登录（世界已生成、spawn 已求得） | `StartGamePacket` 的 x/z 基于 `level.shared_spawn_pos()`；`game_type=Creative`（默认） | L1 |
| dedicated 默认 | `NetServerConfig::default()` | `is_creative=true`；`max_connections=16`；`seed=0`；`generate_world=true` | L1 |
| 客户端区块 | 客户端 `RequestChunk(8,8)`（不再手动 ensure_chunk） | 收到 `ChunkData` == `ChunkDataPacket::from_chunk(8,8, chunk.data, chunk.update_map)` | L1 |

## 3. 源行为笔记

- `main_dedicated.cpp`：`LevelSettings settings(getEpochTimeS(), GameType::Creative)` → `selectLevel(levelDir, levelName, settings)` → `hostMultiplayer(port)`；
- `Minecraft::prepareLevel`：`for x=8..256 step16 for z=8..256 step16 level->getTile(x,64,z)`（懒加载 chunk + 光照）→ 清 updateMap → `if (level->isNew()) level->setInitialSpawn()` → `saveLevelData`/`saveAll`/`saveGame` → `level->prepare()`；
- `Level::setInitialSpawn`：`xSpawn=128, ySpawn=64, zSpawn=128`；`while (!dimension->isValidSpawn(xSpawn,zSpawn))` { `+= nextInt(32) - nextInt(32)`（各一次、按 x 再 z）；`<4 → +=32`；`>=252 → -=32` } → `levelData.setSpawn(xSpawn,64,zSpawn)`；
- `Level::getTopTile`：`int y = 63; while (!isEmptyTile(x, y+1, z)) ++y; return getTile(x,y,z)`；
- `Dimension::isValidSpawn`：`topTile = getTopTile(x,z); if (topTile == invisible_bedrock(95)) return false; return Tile::tiles[topTile]->isSolidRender();`；
- `Level::random(1)`（Level.cpp:39）；`Minecraft::hostMultiplayer`：`#ifdef STANDALONE_SERVER raknetInstance->host(user->name, port, 16);`。

## 4. 映射设计

- `crates/mc-world/src/worldgen.rs`（新）：从 `mc-client/src/worldgen.rs` 迁入 `generate_chunks(level, seed, radius)`、`decorate`、`surface_y`；新增 `WORLD_CHUNKS=16` 与 `generate_world(level, seed)`（生成 cx,cz ∈ 0..16，按 4b 世界 16×16）；内部 `generate_chunk_region(level, seed, cx0, cz0, n, m)` 泛化（先全部地形→装饰，再 heightmap→light gaps→light BFS，沿用 PORT-WORLD-045 既有顺序）；
- `crates/mc-client/src/worldgen.rs`：只 `pub use mc_world::worldgen::{generate_chunks, surface_y};`（公共 API 不变，`play.rs`/`s1_play` 零改动）；
- `crates/mc-world/src/level.rs`：新增 `get_top_tile`、`is_valid_spawn`、`set_initial_spawn`（用 `self.random.next_int_bounded(32)`、`self.set_spawn_pos`）；
- `crates/mc-server/src/net_server.rs`：`NetServerConfig` 加 `seed: i64`、`generate_world: bool`；默认 `is_creative=true`、`max_connections=16`、`seed=0`、`generate_world=true`；`start`：`level.seed = config.seed`；`level.random = Random::new(1)`；`if config.generate_world { worldgen::generate_world(&mut level, seed); level.set_initial_spawn(); }`（在 `NetServer` 入构前，保证 `handle_login` 用生成后的 spawn）；
- `crates/mc-server/src/main.rs`：新增 `--seed <i64>`、`--survival`（默认 creative）；`--creative` 保留为兼容开关；
- 测试：`mc-world/tests/golden_worldgen.rs` 新增 4 项；`mc-server/tests/net_server_loopback.rs` 新增 1 项（启动即生成世界 + 区块请求）；现有 `start_server` 设 `generate_world=false` 保持快测。

差异登记：
1. 源 `prepareLevel` 逐 chunk 懒加载（`getTile` 触发 ChunkSource）+ 每 chunk 内生成/装饰/光照；本卡沿用 PORT-WORLD-045 既有的「先全部地形→装饰→统一光照」顺序（mc-client 既有实现原样下沉，未新增差异）；
2. 源 `prepareLevel` 之后还有 `saveLevelData`/`saveAll`/`saveGame`/`loadEntities`/`level->prepare()`（存储与 chunkSource tick）未接（留 4b-3/后续存储卡）；
3. 源 `Dimension::isValidSpawn` 对 `Tile::tiles[topTile]` 无空指针检查（top=0 时源 UB）；Rust `collision::is_solid_render(0)=false` 安全处理；
4. 源 `Level.random(1)`；`Level::new()` 默认 `Random::new(0)`（既有差异），`NetServer::start` 赋 `Random::new(1)` 后再 `set_initial_spawn`；
5. 源 dedicated seed 取 `getEpochTimeS()`（时间）；Rust 默认 `seed=0` 可复现，`--seed` 可指定；
6. 源 `#if defined(CREATORMODE)` 分支选 `CreatorLevel`；Rust 无此分支（既有 headless Level，同 4a）；
7. 源 `Level` 有 `isFindingSpawn` 标志；Rust 无该字段（无观察者）→ 不建；
8. 源 `Minecraft::hostMultiplayer` 非 standalone 用 `host(name, port)`（默认 4）；Rust dedicated 只走 STANDALONE_SERVER 分支 16；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `mc_world::worldgen::generate_world` / `generate_chunks` 共用 + `generate_world` 覆盖 16×16 + 确定性；
- [x] `Level::get_top_tile` / `is_valid_spawn` / `set_initial_spawn` 与源等价；
- [x] `NetServer` 默认启动生成世界并得出合法 spawn；`StartGame` 坐标/游戏模式/连接上限按 dedicated 源修正；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-world -p mc-client -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-1：服务端世界生成 |
| 新模块 | `mc-world::worldgen`（`WORLD_CHUNKS=16`、`generate_chunks`、`generate_world`、`surface_y`；`decorate` 私有）；`mc-world::level` 新增 `get_top_tile`/`is_valid_spawn`/`set_initial_spawn`；`mc-client::worldgen` 改为 re-export（公共 API 不变） |
| 行为 | `NetServer::start`：`level.seed = config.seed`、`level.random = Random::new(1)`、`generate_world(16×16)`、`set_initial_spawn()`（源 prepareLevel / Level.cpp:429 / Level.cpp:39）；dedicated 默认 `is_creative=true`、`max_connections=16`、`seed=0`、`generate_world=true` |
| 测试 | `mc-world` 集成 `golden_worldgen` **4/4**（16×16 覆盖 + 与 `generate_chunks` 共享区块逐字节相同、确定性、`set_initial_spawn` 合法落点、get_top_tile/is_valid_spawn 规则）；`mc-server` 集成 `net_server_loopback` **8/8**（新增 `world_generation_on_start_serves_chunks`：256 区块 + 合法 spawn + 真实 UDP 请求 (8,8) 得到 ChunkData）；`cargo test -j 2 -p mc-world -p mc-client -p mc-server` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-client -p mc-server --all-targets --all-features -- -D warnings` 通过；`cargo run -q -p mc-server --features server -- --port 0 --seed 12345 --ticks 2` 正常启动/退出 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `Level::random` 的源初值是 `random(1)`（Level.cpp:39），`setInitialSpawn` 的 `nextInt(32)` 序列依赖它；Rust `Level::new` 仍是 0（既有差异），由 `NetServer::start` 赋 1；(2) `Dimension::isValidSpawn` = 顶层非 95 且 `isSolidRender`，Rust 以 `collision::is_solid_render`（`tile_table::is_solid`）等价；(3) 源 dedicated 的 creative 来自 `main_dedicated.cpp` 的 `LevelSettings(getEpochTimeS(), GameType::Creative)`、16 连接来自 `hostMultiplayer` 的 STANDALONE_SERVER 分支（4 是 `RakNetInstance::host` 默认，dedicated 不适用）；(4) 世界生成沿用 PORT-WORLD-045 的「先地形/装饰再统一光照」顺序（既有差异，未新增） |
| 后续 | PORT-NET-105：阶段 4b-2 ServerPlayer 生命周期（take/hurtArmor/completeUsingItem/容器/stopSleepInBed/`_sentHealth`）；PORT-NET-106：阶段 4b-3 服务端世界 tick |

