---
id: PORT-NET-087
title: "阶段 3 差异收敛：Explosion::finalizeExplosion + toBlow 的 TilePos set 语义 + 客户端 Explode 处理器接入"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/explosion.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_explosion.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-087.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-083, PORT-NET-086, PORT-WORLD-024, PORT-WORLD-025]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-083 登记的差异：「Explosion 未移植 → 客户端 Explode 仅 level 判空（no-op）」。

源路径：
- `Explosion::finalizeExplosion()`（Explosion.cpp:116-164）；
- `Explosion::toBlow` 的 `std::set<TilePos>` 语义（Explosion.h:14/27 + TilePos.h:24-41：`operator<` 只比 `hashCode()`）；
- `ClientSideNetworkHandler::handle(ExplodePacket*)`（ClientSideNetworkHandler.cpp:430-435）；
- `Level::addParticle` / `Level::playSound` / `Level::setTileDirty` 均为 LevelListener 广播（headless 无监听者）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| toBlow 去重 | 连续 `insert_to_blow(1,2,3)` 两次 | `to_blow.len()==1`（同 hashCode 视为同一元素） | L1 |
| toBlow hashCode 冲突 | `(256,0,0)` 与 `(0,0,1)`（hashCode 均为 256） | 只保留首次插入的 `(256,0,0)`；len 不增加 | L1 |
| toBlow 迭代顺序 | 任意插入顺序 | 键（hashCode）升序 | L1 |
| 客户端 finalize | `is_client_side=true`、stone 两块 | 两块 `get_tile == 0`；`item_entities` 为空（`!isClientSide` 守卫跳过 spawnResources） | L1 |
| 粒子 RNG 消耗 | 2 块（去重后 2 项） | 仅 `j==0` 一组消耗 5 次 `nextFloat`（xa/ya/za + speed 两次），后续 RNG 与手算一致 | L1 |
| 服务端 finalize + 容器 | chest(54) 内 264×5 | 方块清除、TE 移除、掉落物 264 总数 5（经 spawnResources → ChestTile::onRemove） | L1 |
| 空气块 | toBlow 指向空气 | 无掉落、方块仍为 0 | L1 |
| 客户端 Explode 包 | `handle_explode(None, ...)` | no-op（方块不变） | L1 |
| 客户端 Explode 包命中 | toBlow = [sign 块, 重复 sign 块, 空气块] | sign 方块清除、TE 移除、无掉落；重复坐标只处理一次；空气块不变 | L1 |
| 端到端 | 登录后 server 单播 Explode(x,y,z,r,toBlow=[(1,64,2),(2,64,2)]) | client 两块清除、无掉落物 | L1 |

## 3. 源行为笔记

- `Explosion::finalizeExplosion`（Explosion.cpp:116-164）：
  - `:118` `level->playSound(x, y, z, "random.explode", 4, (1 + (nextFloat() - nextFloat()) * 0.2f) * 0.7f)`；
  - `:121-163` 按 `toBlow`（`std::set` 序 = hashCode 升序）逐块，`j` 为序号；`do { if (j & 7) break; ... } while (0)` → 仅 `j % 8 == 0` 生成粒子：`xa/ya/za = 坐标 + nextFloat()`（3 次）、`invdd = 1/sqrt(...)`、`speed = 0.5/(r/invdd+0.1) * (nextFloat()*nextFloat()+0.3)`（2 次）→ `addParticle(explode, ...)` + `addParticle(smoke, ...)`；
  - `t = getTile`；`t > 0` 时：`!isClientSide → spawnResources(..., 0.3f)`；`setTileNoUpdate(...,0)` 成功后 `updateNeighborsAt`；`setTileDirty`；`!isClientSide → wasExploded`。
- `TilePos::operator<`（TilePos.h:24-26）只比较 `hashCode()`（`x*8976890 + y*981131 + z`）→ `std::set` 中 hashCode 相同的不同坐标会被视为同一元素（保留首次插入）。
- `ClientSideNetworkHandler::handle(ExplodePacket*)`（:430-435）：`if (!level) return; Explosion explosion(level, NULL, x, y, z, r); explosion.toBlow.insert(...); explosion.finalizeExplosion();`（**不**调 `explode()`）。
- `Tile::wasExploded`（Tile.h:303 基类空）：仅 `TntTile`（生成 PrimedTnt）、`StairTile`（委托基类）覆写。
- `Level::setTileDirty` / `addParticle` / `playSound` 均经 `_listeners` 广播（Level.cpp:681-691 / 994-1002）。

## 4. 映射设计

- `crates/mc-world/src/explosion.rs`（新模块）：
  - `pub struct Explosion { x, y, z, r, to_blow: BTreeMap<i32, Pos>, fire }`（`to_blow` 键 = `Pos::create_hash_code`，值 = 首次插入坐标，等价 `std::set<TilePos>`）；
  - `new(x, y, z, r)`（`fire=false`）、`insert_to_blow(x, y, z)`（`entry().or_insert()`）；
  - `finalize_explosion(&mut self, level: &mut Level)`：`std::mem::replace(&mut level.random, Random::new(0))` 借出 RNG → 逐块 `j % 8 == 0` 时消耗 5 次 `next_float`（粒子算式保留但结果丢弃）→ `t = get_tile`；`t > 0`：`!is_client_side` → `tile_drop::spawn_resources(..., 0.3, &mut rng)`；`level.set_tile(x,y,z,0)` → 归还 RNG。
- `crates/mc-world/src/lib.rs`：注册 `pub mod explosion;`。
- `crates/mc-net/src/client_handler.rs`：`handle_explode` → `Explosion::new` + 逐点 `insert_to_blow` + `finalize_explosion(level)`。
- 差异（登记）：
  1. 粒子（`addParticle`）与爆炸音效（`playSound`）无 headless 后端 → 不建模；但粒子块的 5 次 `nextFloat` 消耗**照常执行**，保持后续 `spawnResources` / 容器掉落的 RNG 序列一致；
  2. 源 `:158` `setTileNoUpdate(..., 0)` 经 `LevelChunk::setTile`（含 onRemove/onPlace 钩子、光照/高度图）；Rust 改用 `set_tile`（同为钩子 + `on_block_changed`）以保留 TE 移除语义；
  3. `updateNeighborsAt` / `setTileDirty` 依赖 LevelListener（headless 无监听者）→ 不建模；
  4. `wasExploded` 仅 TntTile（PrimedTnt 未移植）与 StairTile（委托基类空）覆写 → 不建模；
  5. `Explosion::explode()`（射线破坏 + 实体冲击 + `fire`）在源中由 PrimedTnt/Creeper 触发，Rust 尚无调用方（对应实体未移植）→ 本卡未移植，仅保留 `fire` 字段；
  6. 客户端 `finalizeExplosion` 不落物（源 `!isClientSide` 守卫），RNG 消耗仍执行。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `toBlow` 的 `std::set<TilePos>` 语义（同坐标去重、hashCode 冲突保留首次、hashCode 升序迭代）
- [x] `finalize_explosion` 客户端：清除方块、不落物、粒子 RNG 消耗与手算一致
- [x] `finalize_explosion` 服务端：`spawnResources` 掉落 + 容器 TE 掉落（chest 内物品守恒）
- [x] 空气块不产生副作用
- [x] 客户端 `handle_explode`：level 缺失 no-op、命中清除方块与 TE、重复坐标去重、空气块不变
- [x] 端到端：登录后 server 单播 Explode → client 清除方块
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：`mc_world::explosion::Explosion` + 客户端 `handle_explode` |
| 测试 | 新增 `golden_explosion` **4/4**（`to_blow_uses_tile_pos_hash_code_set_semantics`、`finalize_explosion_on_client_removes_tiles_without_drops`、`finalize_explosion_on_server_drops_and_removes_containers`、`finalize_explosion_ignores_empty_tiles`）；`mc-net --lib` **263/263**（新增 `client_handle_explode_applies_finalize_explosion`）；`raknet_instance_handlers` **33/33**（新增 `client_explode_removes_blocks_after_login`）；`golden_level` **29/29**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `Explosion::toBlow` 是 `std::set<TilePos>`，而 `TilePos::operator<` 只比 `hashCode()` → hashCode 冲突的不同坐标会被吞掉（保留首次插入），Rust 用 `BTreeMap<hashCode, Pos>` 精确表达；(2) `finalizeExplosion` 的粒子块有 `do { if (j & 7) break; ... } while (0)` 结构——只有 `j % 8 == 0` 才消耗 5 次 `nextFloat`，该消耗**必须**保留否则后续 `spawnResources` 的 RNG 序列会漂移；(3) 客户端 `handle(ExplodePacket*)` 只调 `finalizeExplosion`，从不调 `explode()`（后者由 TNT/Creeper 在服务端触发）；(4) 源 `:158` 用 `setTileNoUpdate` 清方块但 Rust 必须用 `set_tile` 才能带上 PORT-NET-085/086 的 EntityTile onRemove（容器掉落）语义。 |
| 后续 | PORT-NET-088：继续差异收敛（ContainerMenu/GUI、Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层、HeavyTile/StoneSlab/流体 onPlace、PrimedTnt→Explosion::explode）或 ADR-002 阶段 4 |