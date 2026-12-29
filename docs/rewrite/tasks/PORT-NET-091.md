---
id: PORT-NET-091
title: "阶段 3 差异收敛：PrimedTnt 实体 + TntTile 行为（use/destroy/wasExploded）+ Explosion wasExploded 钩子 + 服务端 use/remove_block 指向 TNT"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/primed_tnt.rs
  - crates/mc-world/src/tile_tnt.rs
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/explosion.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-client/src/play.rs
  - crates/mc-world/tests/golden_tnt.rs
  - crates/mc-world/tests/golden_explosion.rs
  - crates/mc-world/tests/golden_item_entity.rs
  - crates/mc-world/tests/golden_level.rs
  - docs/rewrite/tasks/PORT-NET-091.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-089, PORT-NET-090, PORT-WORLD-032, PORT-WORLD-046]
equivalence: L1
estimate: 1d
---

## 1. 目标

收敛 PORT-NET-089 / 090 登记的差异：「TntTile::use/destroy/wasExploded（PrimedTnt 未移植）；Explosion::finalize_explosion 的
`wasExploded` 钩子未建模；服务端 `handle_remove_block` 的 `oldTile->destroy` 与 `handle_use_item` 的 `Tile::use` 未接线」。

源路径：
- `PrimedTnt`（`world/entity/item/PrimedTnt.{h,cpp}`：构造、`tick`、`explode`、NBT `Fuse`、`getEntityTypeId`=65）；
- `TntTile`（`world/level/tile/TntTile.h` 内联：`use` / `destroy` / `wasExploded` / `neighborChanged`）；
- `Explosion::finalizeExplosion`（Explosion.cpp:155-164）末尾 `!isClientSide → Tile::tiles[t]->wasExploded(level, x, y, z)`；
- `ServerSideNetworkHandler::handle(RemoveBlockPacket*)`（:365 `oldTile->destroy(level, x, y, z, data)`）；
- `ServerSideNetworkHandler::handle(UseItemPacket*)`（:510 `if (t && t->use(level, x, y, z, player)) return;`）；
- `Level::tickEntities`（Level.cpp:1330-1380）对 PrimedTnt 的 `Entity::tick`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| PrimedTnt 构造 | `new_at(counter, x, y, z, rng)` | entity_type=65、life=80、blocks_building、`set_size(0.98,0.98)`、height_offset=bb_h/2、make_step_sound=false；`xd=sin(rot*DEGRAD)*-0.02`、`yd=0.2`、`zd=cos(rot*DEGRAD)*-0.02`（`rot = nextFloat()*PI*2`）；xo/yo/zo=x/y/z | L1 |
| PrimedTnt 默认构造 | `new_default(counter)` | life=80 / type=65 / size 0.98（存档读取用） | L1 |
| PrimedTnt::tick 服务端 | life=1 | 重力 `yd-=0.04` + `move` + 摩擦系数 0.98（onGround 0.7/-0.5）；life→0 → `remove()` + `level->explode(NULL,x,y,z,3.1)` → 清块 | L1 |
| PrimedTnt::tick 客户端 | `is_client_side=true`、life=1 | `remove`/explode 不执行；方块不变（源 `!isClientSide` 守卫） | L1 |
| NBT | life=37 | `add_additional_save_data` 写 `Fuse`=Byte(37)；读回 37 | L1 |
| TntTile::destroy | `data & EXPLODE_BIT(1)` 且非客户端 | 生成 PrimedTnt 于 `(x+.5,y+.5,z+.5)` 加入 level；data=0 / 客户端 → 不生成 | L1 |
| TntTile::wasExploded | 爆炸摧毁到 TNT 方块（非客户端） | 生成 PrimedTnt；`life = nextInt(80/4) + 80/8` ∈ [10,29] | L1 |
| TntTile::use | 手持 flaskAndSteel(259) | `carried.hurt(1)` + `destroy(..., EXPLODE_BIT)` + `setTile(0)` → true；空手/其它物品 → false（TNT 保留） | L1 |
| Explosion::finalize_explosion | toBlow 含 TNT 方块（非客户端） | set_tile 0 后调 `was_exploded`（生成 PrimedTnt）；客户端不生成 | L1 |
| Level::tick_entities | level 内 primed_tnts | 逐 tick（life 2→1→0 → explode+remove）；新加 PrimedTnt 保留 | L1 |
| 服务端 RemoveBlock | TNT tile data=1 | `tile_tnt::destroy` 引燃生成 PrimedTnt；data=0 不引燃 | L1 |
| 服务端 UseItem | 手持打火石对 TNT 方块使用 | TNT 方块变 0 + PrimedTnt 生成 + flintAndSteel aux 0→1 | L1 |

## 3. 源行为笔记

- `PrimedTnt::PrimedTnt(Level*, x, y, z)`（PrimedTnt.cpp:17-40）：`life=80`；`blocksBuilding=true`；`setSize(0.98,0.98)`；`heightOffset=bbHeight/2`；`setPos`；`rot=Mth::random()*PI*2`；`xd=sin(rot*DEGRAD)*-0.02`、`yd=+0.2`、`zd=cos(rot*DEGRAD)*-0.02`；`makeStepSound=false`；`xo=x;yo=y;zo=z`；
- `PrimedTnt::tick`（:47-73）：`xo/yo/zo=x/y/z`；`yd-=0.04`；`move(xd,yd,zd)`；三轴 `*=0.98`；`onGround` → `xd*=0.7;zd*=0.7;yd*=-0.5`；`life--`；`!isClientSide && life<=0` → `remove(); explode();` 否则 `addParticle(smoke)`；**不调 `super::tick()`**；
- `PrimedTnt::explode`（:75-79）：`r=3.1f; level->explode(NULL, x, y, z, r);`；
- `TntTile::wasExploded`（TntTile.h:38-44）：`new PrimedTnt(level, x+0.5,y+0.5,z+0.5)`；`life = level->random.nextInt(life/4) + life/8`；`level->addEntity(primed)`；
- `TntTile::destroy`（:48-56）：`if (level->isClientSide) return;` `if ((data & EXPLODE_BIT) == 1) { new PrimedTnt(...); level->addEntity(tnt); level->playSound(tnt, "random.fuse", 1, 1.0f); }`；
- `TntTile::use`（:58-66）：`carried && carried->id == Item::flintAndSteel->id` → `carried->hurt(1); destroy(level,x,y,z,EXPLODE_BIT); level->setTile(x,y,z,0); return true;` 否则 `super::use`（false）；
- `Explosion::finalizeExplosion`（Explosion.cpp:155-164）：`t > 0`：`setTileNoUpdate(0)` + `updateNeighborsAt` + `setTileDirty`；随后 `if (!level->isClientSide) Tile::tiles[t]->wasExploded(level, xt, yt, zt);`；
- `Level::tickEntities`（Level.cpp:1330-1380）：`entities` 单表逐个 `e->tick()`（`PrimedTnt::tick` 属之）。

## 4. 映射设计

- `crates/mc-world/src/entity/primed_tnt.rs`（新增）：`PrimedTnt { entity, life }`，`new_default` / `new_at(counter, x,y,z, random)` / `is_pickable` / `tick(level, mob_level, random)` / `explode(...)` / `add_additional_save_data` / `read_additional_save_data`；`move_entity` 复用 `entity_move`（同 ItemEntity）；
- `crates/mc-world/src/tile_tnt.rs`（新增）：`TNT_TILE_ID=46`、`EXPLODE_BIT=1`、`FLINT_AND_STEEL_ID=259`；`destroy(level,x,y,z,data,random)`、`was_exploded(level,x,y,z,mth_random,level_random)`、`use_tile(level,x,y,z,player_idx,random)`；
- `crates/mc-world/src/level.rs`：
  - `Level` 新增 `pub primed_tnts: Vec<PrimedTnt>`（`new()` 初始化）；
  - `tick_entities(&mut self, random: &mut Random, mob_level: &mut impl MobLevel)`（签名扩展，源 `Level` 自为 MobListener → 显式注入）；末尾调 `tick_primed_tnts`；
  - `tick_primed_tnts`：`mem::take` 列表逐实体 `PrimedTnt::tick(self, mob_level, random)` → retain !removed → 保留本 tick 内新增的 PrimedTnt（尾部）；
  - `add_primed_tnt`；`get_entity_mut` / `remove_entity` 追加 primed_tnts 分支；
- `crates/mc-world/src/explosion.rs`：`finalize_explosion(&mut self, level: &mut Level, mth_random: &mut Random)`；`t > 0` 分支 `set_tile(...,0)` 后 `!is_client_side && t == TNT_TILE_ID` → `tile_tnt::was_exploded(level, tp.x,tp.y,tp.z, mth_random, &mut rng)`（`&mut rng` 为借出的 `level.random` 状态）；
- `crates/mc-net/src/server_handler.rs`：
  - `handle_remove_block`：`player_destroy` 后调用 `tile_tnt::destroy(level, x, y, z, data, random)`（源 `oldTile->destroy`）；
  - `handle_use_item(..., random: &mut Random)`：`tile_id == 46 && tile_tnt::use_tile(level,x,y,z,idx,random)` → return（源 `Tile::use` 仅 TNT 子集）；`ServerNetworkCallback::handle_use_item` 透传 `&mut self.event_random`；
- `crates/mc-net/src/client_handler.rs`：`handle_explode` 调 `finalize_explosion(level, &mut Random::new(0))`（客户端侧 `wasExploded` 不执行）；
- `crates/mc-client/src/play.rs`：`tick_entities(&mut self.random, &mut ClientSideMobLevel)`；
- 测试调用点：`golden_explosion` / `golden_item_entity` / `golden_level` 同步签名，新增 `crates/mc-world/tests/golden_tnt.rs`（8 测）与 mc-net 2 测。

差异登记：
1. `Level::tick_entities` 签名新增 `mob_level`（源 `Level` 自身实现 MobListener；Rust 无回环，同 PORT-NET-088/089 注入约定）；
2. 源 `entities` 为单表按插入序遍历（含 PrimedTnt）；Rust 分表 `players → item_entities → mobs → primed_tnts`（既有分表差异，本卡追加 primed_tnts）；tick 期间新增的 PrimedTnt（爆炸引燃）延后到下一 tick 处理（源同表可能继续遍历）；
3. `PrimedTnt::new_at` / `was_exploded` 的随机初速度经 `random`/`mth_random` 参数注入（源 `Mth::random()` 全局静态）；
4. `explode()` 的 `level->explode` 世界侧返回 toBlow 被丢弃：服务端广播需经 `ServerSideNetworkHandler::explode`；TNT 服务端 tick 尚未接入服务端主循环（`mc-server` 仍 stub）→ 仅 `Level::tick_primed_tnts`/`tick_entities` 可触发；
5. `TntTile::neighborChanged`（红石信号引燃：`Tile::isSignalSource` / `Level::hasNeighborSignal`）未移植 → 不建模；
6. `TntTile::destroy` / `wasExploded` 的 `level->addEntity` 只加入 `Level.primed_tnts`（源 `entityAdded` → `AddEntityPacket(type 65)` 广播与客户端 `handle_add_entity` IdPrimedTnt 未接线 → 差异保留）；
7. `playSound(tnt, "random.fuse", 1, 1.0)` 服务端无监听者 → no-op；`addParticle(smoke)` 无粒子后端 → 不建模；`entityRendererId` / `getShadowHeightOffs` 属渲染层；
8. `Tile::use` 仅 TNT 方块接入；床/箱子/工作台/门等其余方块仍为未移植差异；
9. `handle_use_item` 签名新增 `random: &mut Random`（`ServerNetworkCallback` 用 `event_random`）；
10. `Explosion::finalize_explosion` 签名新增 `mth_random`（客户端调用传 `Random::new(0)`，分支不执行）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] PrimedTnt 构造（含随机初速度逐字）/ `tick`（重力+摩擦+引信）/ `explode` / NBT / isPickable 与源一致；
- [x] 客户端侧 PrimedTnt 不爆炸；
- [x] TntTile `destroy`（EXPLODE_BIT、客户端守卫）/ `wasExploded`（life 区间）/ `use`（flintAndSteel hurt(1) + 清方块）；
- [x] `Explosion::finalize_explosion` 对 TNT 方块调 `wasExploded`；客户端不触发；
- [x] `Level::tick_primed_tnts` 倒计时并触发爆炸移除；
- [x] 服务端 `handle_remove_block` / `handle_use_item` 触发 TNT 引燃；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：PrimedTnt 实体 + TntTile 行为 + wasExploded 钩子 + 服务端 use/remove_block TNT 接线 |
| 测试 | `golden_tnt` **8/8**（新增：构造/重力引信/客户端不炸/NBT/destroy/wasExploded/use/finalize 钩子/tick 集成）；`golden_explosion` **11/11**；`golden_level` **29/29**；`golden_kinds` **31/31**；`mc-net --lib` **267/267**（新增 `server_use_item_on_tnt_with_flint_and_steel_ignites_primed_tnt`、`handle_remove_block_tnt_destroy_hook_ignites_only_with_explode_bit`）；`raknet_instance_handlers` **34/34**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增 golden 数据；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `PrimedTnt::tick` 不调 `baseTick`（无 tickCount/baseTick 副作用）；(2) `TntTile::wasExploded` 的 PrimedTnt 构造用 `Mth::random()`，引信 life 用 `level->random`，两随机源需分别注入（`finalize_explosion` 中 `level.random` 已借出为局部 rng）；(3) `Explosion::finalize_explosion` 的 `wasExploded` 在 `setTileNoUpdate(0)` 之后、以清除前的 `t` 分派；(4) `tick_entities` 需注入 MobLevel（PrimedTnt 的 explode 需要 hurt 副作用 sink）；(5) `Level` 分表导致 tick 顺序与源单表不同（既有差异，已在 docs 登记）。 |
| 后续 | PORT-NET-092：继续差异收敛（PrimedTnt 的 AddEntityPacket 广播/客户端 IdPrimedTnt、Creeper/BedTile 调用方、ContainerMenu/GUI、未移植实体 Painting/FallingTile/Arrow/Egg/Snowball、StartGame 平台层、HeavyTile/StoneSlab/流体 onPlace）或 ADR-002 阶段 4 |