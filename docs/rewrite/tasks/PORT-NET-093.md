---
id: PORT-NET-093
title: "阶段 3 差异收敛：Level 计划刻（TickNextTickData / addToTickNextTick / tickPendingTicks）+ HeavyTile（沙/砾石）onPlace/neighborChanged/tick/checkSlide + FallingTile 实体"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tick_next_tick.rs
  - crates/mc-world/src/tile_heavy.rs
  - crates/mc-world/src/entity/falling_tile.rs
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_heavy_tile.rs
  - docs/rewrite/tasks/PORT-NET-093.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-086, PORT-NET-091, PORT-WORLD-021, PORT-WORLD-044]
equivalence: L1
estimate: 1d
---

## 1. 目标

收敛 PORT-NET-086 登记差异：「`HeavyTile::onPlace`（重力方块下落）未移植」（另含 `StoneSlabTile::onPlace`、`LiquidTileDynamic::onPlace` 仍保留）；
及 PORT-NET-092 剩余「未移植实体 FallingTile / HeavyTile onPlace」。

源路径：
- `TickNextTickData`（`TickNextTickData.{h,cpp}`：构造 `c=++C`、`hashCode`、`operator==`/`operator<`、`setDelay`）；
- `Level::_tickNextTickSet`（Level.h:322）、`Level::addToTickNextTick`（Level.cpp:1307-1330）、`Level::tickPendingTicks(bool force)`（:338-358）、`Level::tick` 中 `tickPendingTicks(false)`（:223）；
- `Level::MAX_TICK_TILES_PER_TICK`（Level.h:66）＝100、`Level::instaTick`（Level.h:288，默认 false）；
- `Level::tileUpdated`（:661-670）→ `updateNeighborsAt`（:706-713）→ `neighborChanged`（:715-719）；
- `HeavyTile`（`HeavyTile.{h,cpp}`：`onPlace`/`neighborChanged`/`tick`/`getTickDelay`=2、`static instaFall`、`isFree`、`checkSlide`、`falling`/`onLand` 空钩子）；`GravelTile.h`（继承 HeavyTile）；`Tile.cpp:172-173 sand=(new HeavyTile(12,18)) / gravel=(new GravelTile(13,19))`；
- `FallingTile`（`FallingTile.{h,cpp}`：ctor/`init`/`isPickable`/`tick`/NBT `Tile,Data,Time`/`getEntityTypeId`=66）；
- `Level::mayPlace`（Level.cpp:1962-1978）、`Level::isUnobstructed`（:1556-1563）、`Tile::mayPlace` 基类（Tile.cpp:739-742）；
- `EntityFactory.cpp:18` `IdFallingTile → new FallingTile(level)`（本卡仅世界侧，网络见差异）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| TickNextTickData | `new(1,2,3,12)` | `hash_code = (((x*128*1024)+(z*128)+y)*256)+tileId`；`same_block` 比 x/y/z/tileId；`<` 先 delay 后 c；`set_delay` | L1 |
| 计划刻调度 | `time=10`、`set_tile(4,64,4,12)`（r=8 区块在） | `tick_next_tick_set` +1：`(4,64,4,12,delay=12)` | L1 |
| `tick_pending_ticks(false)` | time<delay | break，不执行不移除；time==delay → 执行并擦除；集合空→false | L1 |
| `Level::tick` | — | 先 `time+=1`、`update_sky_darken`、`tick_pending_ticks(false)`，再光照队列 | L1 |
| HeavyTile onPlace | 放置沙(12) | 调度 tick（delay=2） | L1 |
| HeavyTile checkSlide（r=32 区块不全） | 沙悬空、沙下为空气、3×3 区块 | 直接瞬移下落到最近支撑（原格 0、落点 12）；不生成实体 | L1 |
| HeavyTile checkSlide（区块齐全） | 5×5 区块、沙悬空 | 生成 `FallingTile` 于 `(x+.5,y+.5,z+.5)` tile=id data=原 data；原方块保留 | L1 |
| FallingTile tick | time==1 原格匹配 | `set_tile(0)`；不匹配 → removed；落地 `onGround` → `may_place && set_tile_and_data` 放回并 remove；`time>100 && !client` → removed | L1 |
| FallingTile NBT | `(tile=12,data=3,time=7)` | `Tile/Data/Time` 三个 Byte 往返 | L1 |
| FallingTile tile==0 | `tile=0` | 首 tick 直接 removed | L1 |
| 邻居更新 | 沙下方支撑移除 | `set_tile`(0) → `update_neighbors_at` → 沙 `neighbor_changed` 重新调度计划刻；执行后悬空沙下落/消失 | L1 |
| `may_place` | 空位/水/火 → true；石 → false；`ignoreEntities=false` 且被 blocksBuilding 实体挡 → false | 与源 `Level::mayPlace` 子集一致 | L1 |
| 客户端守卫 | `is_client_side=true` | HeavyTile tick 不 checkSlide；邻居更新直接 return | L1 |

## 3. 源行为笔记

- `TickNextTickData`：`delay` 升序、`c` 升序；`operator==` 仅 x/y/z/tileId；`std::set::find(td)` 走 `operator<`（含 c，新对象 c 恒更大）→ 实际找不到重复项，同格可重复插入；
- `addToTickNextTick`（:1307-1330）：`instaTick` 且 hasChunksAt(r=8) 且当前格 id==tileId>0 → 立即 `Tile::tick`；否则 hasChunksAt(r=8) 时 `td.delay = tickDelay + levelData.time`（tileId>0）并插入；
- `tickPendingTicks(force)`（:338-358）：`count = min(size, 100)`；循环取 begin()；`!force && td.delay > time` → break（不擦除）；hasChunksAt(r=8) 且 `getTile == tileId && >0` → `Tile::tick(this, x,y,z, &random)`；擦除该条；返回集合非空；
- `HeavyTile`：`onPlace`/`neighborChanged` → `addToTickNextTick(x,y,z,id,2)`；`tick` → `if (!isClientSide) checkSlide`；
- `checkSlide`：`if (isFree(x,y-1,z) && y>=0) { r=32; if (instaFall || !hasChunksAt(...)) { setTile(0); while (isFree(x,y-1,z) && y>0) y--; if (y>0) setTile(x,y,z,id); } else if (!isClientSide) { new FallingTile(level, x+.5,y+.5,z+.5, id, data); falling(e); addEntity(e); } }`；
- `isFree`：`t==0 || t==fire || material==water || material==lava`；
- `FallingTile::tick`：`tile==0 → remove`；`xo/yo/zo=x/y/z; time++`；`yd-=0.04; move; *=0.98`；非客户端：`time==1` 时 `getTile==tile ? setTile(0) : remove(); return`；`onGround` → `xd*=0.7; zd*=0.7; yd*=-0.5; remove(); if (mayPlace(tile,xt,yt,zt,true,1) && setTileAndData(xt,yt,zt,tile,data)) {} else if(!client) { /*spawnAtLocation 注释*/ }`；else `time > 20*5 && !client` → `remove()`；
- `FallingTile` ctor：`blocksBuilding=true; setSize(0.98,0.98); heightOffset=bbHeight/2; makeStepSound=false; xd=yd=zd=0`；`new_at` 额外 `setPos(x,y,z)` 并 `xo=xOld=x; yo=yOld=y; zo=zOld=z`。

## 4. 映射设计

- 新增 `crates/mc-world/src/tick_next_tick.rs`：`TickNextTickData { x,y,z,tile_id,delay,c }`（`c` 来自全局 `AtomicU64`，`++C`）；`hash_code` / `same_block` / `set_delay`；`Ord`=(delay,c)；
- `crates/mc-world/src/level.rs`：
  - `Level` 新增 `pub tick_next_tick_set: BTreeSet<TickNextTickData>`、`pub insta_tick: bool`、`pub falling_tiles: Vec<FallingTile>`；`MAX_TICK_TILES_PER_TICK=100`；
  - `add_to_tick_next_tick`、`tick_pending_ticks(force)`（`tile_heavy::tile_tick` 分派，`self.random` 借出同既有模式）；
  - `tick()` 在 `update_sky_darken` 后、光照队列前调 `tick_pending_ticks(false)`；
  - `tick_entities` 末尾 `tick_falling_tiles()`；`add_falling_tile`/`tick_falling_tiles`；`get_entity_mut`/`remove_entity` 增加 falling_tiles 分支；
  - `update_neighbors_at`（六邻格；仅 12/13 调 `tile_heavy::neighbor_changed`）；`set_tile` / `set_tile_and_data` 末尾 `tile_updated_neighbors`；
  - `is_unobstructed(&AABB)`（遍历 players/mobs/item_entities/primed_tnts/falling_tiles 的 `!removed && blocks_building && bb.intersects`）；
  - `may_place(tile_id,x,y,z,ignore_entities,face)` + `tile_may_place`（基类 `t==0 || replaceable`）；water/lava/fire/topSnow 视 NULL；
  - `on_tile_place` 增加 `12 | 13 => tile_heavy::on_place(...)`；
- 新增 `crates/mc-world/src/tile_heavy.rs`：`SAND_ID=12`、`GRAVEL_ID=13`、`HEAVY_TICK_DELAY=2`、`INSTA_FALL: AtomicBool`；`is_heavy`/`on_place`/`neighbor_changed`/`tile_tick`/`is_free`/`check_slide`；
- 新增 `crates/mc-world/src/entity/falling_tile.rs`：`FallingTile { entity, tile, data, time }`、`new_default`/`new_at`/`is_pickable`/`tick(level)`/NBT；`move_entity` 复用 `entity_move`；
- 模块导出：`lib.rs` 增 `tick_next_tick`、`tile_heavy`；`entity/mod.rs` 增 `falling_tile`。

差异登记：
1. `Level::tick` 保留 headless 子集：`_nightMode`/SetTimePacket、`tickTiles()`（chunk 随机方块刻）、`sendEntityData` 未建模；计划刻放在 skyDarken 与光照队列之间（源在光照更新前）；
2. `TickNextTickData.delay` 默认 0（源构造未初始化，`tileId<=0` 时 UB）；`c` 使用全局 `AtomicU64`（源 `static long C`）；
3. `add_to_tick_next_tick` 的 `contains` 恒 false（`c` 唯一）→ 等价源 `std::set::find` 走 `operator<` 的实际"总插入"行为；
4. `update_neighbors_at` 仅 HeavyTile/GravelTile（12/13）的 `neighborChanged` 已移植；其余方块 `neighborChanged`（Bush/Cactus/BedTile/ChestTile/DoorTile/FarmTile/FireTile/LadderTile/LiquidTile*/SignTile/ReedTile...）与 `noNeighborUpdate` 未移植 → no-op；
5. `Level::may_place`：源 `tile->getAABB` 逐方块 AABB 未移植 → `ignoreEntities=false` 时以满格 AABB 近似；`Tile::mayPlace` 子类覆写（Crop/Reed/Bush 等）未移植 → 基类结果；`is_unobstructed` 遍历 Rust 分表实体（源 `getEntities` 用 chunk 实体段，既有差异）；
6. `tile_heavy::INSTA_FALL` 以 `AtomicBool` 表达（源 `static bool`）；`Level::insta_tick` 字段已建模但 `SpringFeature` 置位未移植；测试并行下不切换全局 `INSTA_FALL`；
7. `tile_tick` 分派仅 HeavyTile/Gravel；其余 `Tile::tick` 覆写（Bush/Cactus/Crop/Fire/Grass/Ice/Leaf/Liquid/Mushroom/RedStoneOre/Reed/Sapling/Snow/Stair/Stem/TopSnow/Torch）未移植 → no-op；
8. FallingTile 网络未接线：`get_add_packet_from_entity` 的 IdFallingTile data 特殊分支（`-(tile|(data<<16))`）与客户端 `handle_add_entity` IdFallingTile 跳过（后续卡）；`HeavyTile::checkSlide` 的 `addEntity` → `Level.add_falling_tile`（无 AddEntityPacket 广播）；
9. `FallingTile::tick` 期间新增 falling tile（无；落地方块 onPlace 只调度计划刻）—— tick 列表 take/retain 语义同 PrimedTnt（新加项延后下一 tick）；
10. `StoneSlabTile::onPlace`（StoneSlabTile.cpp:86-99）、`LiquidTileDynamic::onPlace` 仍未移植；`GravelTile::getResource`（10% flint）掉落差异保持；`HeavyTile::falling`/`onLand` 基类空钩子不建模；
11. `Explosion::finalize_explosion` 的 `level.set_tile(...)` 现会触发 `update_neighbors_at`（源 setTileNoUpdate 后显式 updateNeighborsAt，等价接近；087 登记"未建模"部分收敛）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `TickNextTickData` 构造/`hashCode`/`same_block`/`setDelay`/排序（delay 后 c）与源一致；
- [x] `add_to_tick_next_tick` 的 r=8 区块守卫、delay=tickDelay+time、instaTick 分支；`tick_pending_ticks` 的 force/delay/上限 100/擦除语义；
- [x] `Level::tick` 顺序 time→skyDarken→tickPendingTicks→lights；
- [x] HeavyTile onPlace/neighborChanged 调度 delay=2；checkSlide 的 insta-fall（区块不足 32）与 FallingTile 生成（区块齐全）分支；
- [x] FallingTile 构造/默认构造/NBT；tick 的 time==1 原格校验、落地放回、time>100 超时、tile==0 保护；
- [x] `Level::may_place`/`is_unobstructed` 子集与 `update_neighbors_at`（重型方块邻居）；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：Level 计划刻队列 + HeavyTile（沙/砾石下落）+ FallingTile 实体（世界侧） |
| 测试 | `golden_heavy_tile` **9/9**（新增：TickNextTickData 排序/hash、onPlace delay=2、insta-fall（r=32 区块不全）、FallingTile 生成+落地、邻居支撑移除再调度、FallingTile NBT、tile==0 保护、time>100 超时、may_place 水/火/replaceable/实体阻挡）；`golden_level` **29/29**、`golden_tnt` **8/8**、`golden_explosion` **11/11**、`golden_item_entity` **16/16**；`mc-net --lib` **271/271**、`raknet_instance_handlers` **35/35**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `std::set::find(td)` 因 `c` 每次不同而恒不命中 → `addToTickNextTick` 实际总是插入重复计划刻（Rust `BTreeSet` 以 (delay,c) 同语义）；(2) `HeavyTile::checkSlide` 的区块半径 32 决定走瞬移还是生成 `FallingTile`，而 `addToTickNextTick`/`tickPendingTicks` 用半径 8，测试需分别构造 3×3 与 5×5 区块；(3) `FallingTile::tick` 的 `time==1` 才清原方块，落地用 `mayPlace(..., true, 1)`（ignoreEntities=true）+ `setTileAndData`；(4) `HeavyTile::tick` 内 `if (!isClientSide)` 守卫，`tile_tick` 仅 12/13 分派；(5) `Level::setTile` 现在末尾触发 `updateNeighborsAt`（source `tileUpdated`），支撑移除可经 `neighborChanged` 重新调度沙下落。 |
| 后续 | PORT-NET-094：继续差异收敛（FallingTile AddEntity(66)/客户端 IdFallingTile 网络接线、StoneSlab/流体 onPlace、ContainerMenu/GUI、未移植实体 Arrow/Egg/Snowball/Painting、StartGame 平台层、Creeper/BedTile 调用方、TNT 服务端 tick/RemoveEntity 自动广播）或 ADR-002 阶段 4 |