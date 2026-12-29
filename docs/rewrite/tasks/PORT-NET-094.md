---
id: PORT-NET-094
title: "阶段 3 差异收敛（世界小项）：GravelTile 燧石掉落（10%）+ Sheep 死亡掉落（羊毛，未剪毛）+ Mob 伤害随机源（causeFallDamage/outOfWorld 用 Mob::random）+ StoneSlabTile::onPlace 源注释澄清"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_drop.rs
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/src/entity/anim.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_tile_drop.rs
  - crates/mc-world/tests/golden_kinds.rs
  - crates/mc-world/tests/golden_mob.rs
  - docs/rewrite/tasks/PORT-NET-094.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-090, PORT-NET-093, PORT-WORLD-033, PORT-WORLD-039, PORT-NET-072]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-090 / 093 登记的小差异：
- 「`Sheep::dropDeathLoot`（未剪毛掉带颜色 cloth）仍未接线（缺 isSheared/颜色状态）」；
- 「`GravelTile::getResource`（10% flint）掉落差异保持」；
- 「`Mob::cause_fall_damage` 仍用 `Random::new(0)`」（及 `Mob::out_of_world_mob` 同类占位）；
- 「`StoneSlabTile::onPlace` 未移植」登记澄清（源中该函数被注释掉，源不生效）。

源路径：
- `GravelTile.h:24-27` `getResource(data, random)`：`random.nextInt(10)==0 ? Item::flint->id : id`；
- `Sheep.cpp:26-42`（构造 `entityData.define(DATA_WOOL_ID, (char)0)`）、`:122-146`（getColor/setColor/isSheared/setSheared，低 4 位颜色 + 0x10 剪毛位）、`:171-180`（`dropDeathLoot`：`if (!isSheared()) spawnAtLocation(new ItemInstance(Tile::cloth->id, 1, getColor()), 0)`）；`Sheep.h:25 DATA_WOOL_ID=16`；
- `Mob::causeFallDamage`（Mob.cpp:541-556）→ `hurt(NULL, dmg)`；`Mob::outOfWorld` 覆写（:915-921）→ `hurt(NULL, 4)`；`Mob::hurt` 的随机 `hurtDir` 使用成员 `this->random`；
- `StoneSlabTile.cpp:85-103`：`onPlace` 整段被 `/* ... */` 注释掉（源不生效）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `resource(TILE_GRAVEL, ...)` | `nextInt(10)==0` | 返回 `ITEM_FLINT(318)` | L1 |
| `resource(TILE_GRAVEL, ...)` | `nextInt(10)!=0` | 返回 `13`（砾石） | L1 |
| `spawn_resources(12/13?)` 路径 | odds=1.0、砾石 | 先 `next_float()` 门控、再 `resource` 的 `nextInt(10)`；flint→(318,1,0)、否则 (13,1,0) | L1 |
| `spawn_sheep` | 构造 | `entity_data` 定义 `DATA_WOOL_ID=0`：`sheep_color()=0`、`!sheep_is_sheared()` | L1 |
| Sheep 颜色/剪毛位 | `set_color(5)` / `set_sheared(true)` | 颜色低 4 位、0x10 剪毛位互不干扰；`set_sheared(false)` 清 0x10 | L1 |
| Sheep 死亡掉落 | 未剪毛 | `spawn_at_location(x,y,z, cloth(35), 1, color)`（aux=颜色） | L1 |
| Sheep 死亡掉落 | 已剪毛 | 无掉落（覆写不调用基类） | L1 |
| Sheep getDeathLoot | `SHEEP_BEHAVIOR.death_loot` | 35（cloth） | L1 |
| `Mob::cause_fall_damage` | dmg>0、`mob.random` seed | `hurt_dir = (next_float()*2) as i32 as f32 * 180`（按 self.random 序列） | L1 |
| `Mob::out_of_world_mob` | `mob.random` seed | 同上（hurt(4)）；health 减 4 | L1 |
| StoneSlab onPlace | 放置 43/44 | 源注释 → 不合并（无行为）；文档澄清 | L1 |

## 3. 源行为笔记

- `GravelTile::getResource`（GravelTile.h:24-27）：`if (random->nextInt(10) == 0) return Item::flint->id; return id;`（`Tile::spawnResources` 基类每次迭代 `if (random.nextFloat() <= odds) { type = getResource(data, random); ... }`）；
- `Sheep`（Sheep.cpp:36、122-146）：`DATA_WOOL_ID` char：`getColor = byte & 0x0f`；`isSheared = (byte & 0x10) != 0`；`setColor` 保留高 4 位；`setSheared` 置/清 0x10 保留颜色；
- `Sheep::dropDeathLoot`（Sheep.cpp:171-180）：`if (!isSheared()) spawnAtLocation(new ItemInstance(Tile::cloth->id, 1, getColor()), 0);`；`Sheep::getDeathLoot` 返回 `Tile::cloth->id`（35）；
- `Mob::causeFallDamage`（Mob.cpp:541-556）：`dmg = ceil(distance - 3)`；`if (dmg > 0) { playSound(...); hurt(NULL, dmg); }`；
- `Mob::outOfWorld`（Mob.cpp:915-921）：`old = health; hurt(NULL, 4); if (health >= old) actuallyHurt(4);`；
- `Mob::hurt`（Mob.cpp:391-441）：`hurtDir = (int)(random.nextFloat() * 2.0f) * 180.0f`（成员 `random`）。

## 4. 映射设计

- `crates/mc-world/src/tile_drop.rs`：新增 `ITEM_FLINT=318`、`TILE_GRAVEL=13`；`resource()` 增加 `TILE_GRAVEL` 分支；
- `crates/mc-world/src/entity/kinds.rs`：
  - 新增 `SHEEP_CLOTH_ID=35`、`DATA_WOOL_ID=16`；`SHEEP_BEHAVIOR.death_loot` 0 → `SHEEP_CLOTH_ID`（源 `getDeathLoot`）；
  - `spawn_sheep` 定义 `entity_data.define(DATA_WOOL_ID, DataValue::Byte(0))`；
  - `Mob` 方法 `sheep_color`/`sheep_set_color`/`sheep_is_sheared`/`sheep_set_sheared`（位运算对应源）；
- `crates/mc-world/src/entity/mob.rs`：
  - `drop_death_loot` 先判 `entity_type == SHEEP`：未剪毛 → `spawn_at_location(x,y,z,35,1,color)` 后 return（覆写不调用基类）；
  - `cause_fall_damage` 借出 `self.random`（`mem::replace`）传给 `hurt_base`，不再 `Random::new(0)`；
- `crates/mc-world/src/entity/anim.rs`：`out_of_world_mob` 同改用 `self.random`；
- `crates/mc-world/src/level.rs`：`on_tile_place` 注释澄清 `StoneSlabTile::onPlace` 源已注释（不生效）。

差异登记：
1. `Sheep::addAdditionalSaveData/readAdditionalSaveData`（`Sheared`/`Color`）未接入 Mob NBT 分派（Rust `Mob::add_additional_save_data` 仅通用字段，子类 NBT 覆写未移植）→ 仍为差异；
2. `Sheep::interact`（shears 剪毛掉落，Sheep.cpp:91-100）与 `getSheepColor(random)` 随机颜色未移植（spawn 默认 0）；
3. `Mob::hurt_base` 的 `random` 仍由调用方注入（`cause_fall_damage`/`out_of_world_mob` 现传 `self.random`；服务端 handler 等既有调用点仍传外部 random，属既有注入约定）；
4. `tile_drop::resource(TILE_GRAVEL)` 与 `spawn_resources` 的 RNG 消耗顺序对齐源（`next_float` 门控先于 `getResource` 的 `nextInt(10)`）；
5. `StoneSlabTile::onPlace` 源注释（差登记澄清）：`LiquidTileDynamic::onPlace` 仍未移植。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `resource(TILE_GRAVEL)` 的 flint/砾石双分支与 `spawn_resources` 路径测试；
- [x] Sheep `DATA_WOOL_ID` 颜色/剪毛位、未剪毛掉 `cloth×1`（aux=颜色）、已剪毛无掉落、`getDeathLoot`=35；
- [x] `cause_fall_damage` / `out_of_world_mob` 的 hurt_dir 按 `Mob::random` 计算；
- [x] StoneSlab onPlace 源注释说明已更新；
- [x] fmt / clippy / test / verify 全绿。

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛（世界小项）：砾石燧石掉落 + Sheep 羊毛掉落/颜色数据 + Mob 伤害随机源 + StoneSlab 注解澄清 |
| 测试 | `golden_tile_drop` **9/9**（新增 `gravel_resource_returns_flint_ten_percent`）；`golden_kinds` **32/32**（新增 `sheep_drop_death_loot_cloth_unless_sheared`）；`golden_mob` **22/22**（新增 `mob_fall_damage_uses_mob_random_for_hurt_dir`、`mob_out_of_world_uses_mob_random_for_hurt_dir`）；`golden_heavy_tile` 9/9、`golden_tnt` 8/8、`golden_explosion` 11/11、`mc-net --lib` 271/271、`raknet_instance_handlers` 35/35；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`cargo check --workspace --all-targets` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) `StoneSlabTile::onPlace` 在源 `StoneSlabTile.cpp:85-103` 被 `/* */` 注释，旧差异登记「未移植」实为源不生效——已澄清；(2) 源 `Mob::hurt` 的 `hurtDir` 用成员 `Mob::random`，`causeFallDamage`/`outOfWorld` 的 hurt 应走同一随机器（Rust 之前传 `Random::new(0)` 占位）；(3) Sheep 的 `DATA_WOOL_ID` 为 char：低 4 位颜色 + 0x10 剪毛位，`setColor`/`setSheared` 必须保位操作；(4) `GravelTile::getResource` 在 `spawn_resources` 中位于 odds 门控之后消费随机（`next_float` 后 `nextInt(10)`）。 |
| 后续 | PORT-NET-095：继续差异收敛（FallingTile AddEntity(66)/客户端 IdFallingTile、流体/床/箱子等 Tile::use 与 onPlace、ContainerMenu/GUI、未移植实体 Arrow/Egg/Snowball/Painting、StartGame 平台层、Creeper/BedTile 调用方、TNT 服务端 tick/RemoveEntity 自动广播、Sheep NBT/剪毛 interact）或 ADR-002 阶段 4 |