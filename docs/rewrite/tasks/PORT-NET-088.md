---
id: PORT-NET-088
title: "阶段 3 差异收敛：Explosion::explode()（16³ 壳层射线破坏 + 实体冲击 + 铺火）+ Level::getSeenPercent + ClipLevel for Level"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/explosion.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_explosion.rs
  - docs/rewrite/tasks/PORT-NET-088.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-087, PORT-WORLD-021, PORT-WORLD-024]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

收敛 PORT-NET-087 登记的差异：「`Explosion::explode()`（射线破坏 + 实体冲击 + fire）未移植，仅保留 `fire` 字段」。

源路径：
- `Explosion::explode()`（Explosion.cpp:19-114）；
- `Level::getSeenPercent(center, bb)`（Level.cpp:1674-1691）；
- `Level::clip(a, b, liquid=false, solidOnly=false)`（Level.cpp:849-954），实体冲击用 `getSeenPercent`；
- `Tile::getExplosionResistance(source)`（Tile.cpp:596-599，恒 `explosionResistance / 5`）；
- `Level::getEntities(source, bb)`（Level.cpp:1901-1914）+ `LevelChunk::getEntities`（LevelChunk.cpp:469-484）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 壳层采样数 | 任一 `(x,y,z,r)` | `level.random.nextFloat()` 消耗恰为 `16³-14³ = 1352` 次 | L1 |
| 射线收集 | 爆心周围实心石层 `r=4` | `toBlow` 非空、含爆心所在方块 `(8,64,8)`、不含远处 `(15,64,15)`；所有格子距爆心各轴 ≤ `2r`（射线最远 `r*1.3/0.225*0.3 = 1.733r`） | L1 |
| 爆炸后清理 | 同上 + `finalize_explosion` | 命中方块 `(8,64,8)` 变 0；远处 `(15,64,15)` 仍是 stone | L1 |
| 抗性扣减 | `t > 0` 时 `remainingPower -= (explosionResistance/5 + 0.3) * 0.3` | 由实心层测试覆盖（每步扣减使射线更短） | L1 |
| 实体冲击（mob） | zombie 位 `(3.5,64,0.5)`、爆心 `(0.5,64,0.5)`、`r=2`（`r2=4`） | `dist=0.75`、`push=0.25`、`dmg=(0.0625+0.25)/2*8*4+1=6` → 血 `12-6=6`；`xd += 0.25` | L1 |
| 实体冲击（player） | player 位 `(0.5,64,2.5)`、同上 | `dist=0.5`、`push=0.5`、`dmg=13` → 血 `20-13=7`；`zd += 0.5` | L1 |
| 实体冲击（item） | item 位 `(0.5,64,-2.5)`、health=5、同上 | `dmg=6` → `item.hurt` 移除（`entity.removed`） | L1 |
| source 排除 | `source.entity_id == zombie.entity_id` | 该 zombie 不受爆炸伤害（血 12） | L1 |
| `getSeenPercent` | 空场地 | 1.0 | L1 |
| `getSeenPercent` | 石墙（x=1 列，`y 62..=67`）完全遮挡 | 0.0 | L1 |
| fire 铺火 | 石地 `y=63` + `fire=true`，`explosion.random` 独立 RNG | 逆序遍历 `toBlow`：`t==0 && solid[below] && nextInt(3)==0` 处才放火(51)，与逐点手算集合一致 | L1 |
| fire 关闭 | `fire=false` | 不铺火（`toBlow` 不含火） | L1 |

## 3. 源行为笔记

- `Explosion::explode()`（Explosion.cpp:19-114）：
  - `:23-61` 壳层：`size=16`，`(xx!=0 && xx!=15) && (yy!=0 && yy!=15) && (zz!=0 && zz!=15)` 才 `continue`（跳过内部 14³）；
    `xd=xx/15*2-1`（同理 yd/zd）→ 归一化 `d=sqrt(xd²+yd²+zd²)`；
    `remainingPower = r * (0.7 + level->random.nextFloat() * 0.6)`；`stepSize=0.3`；
    `while (remainingPower > 0) { xt=floor(xp)…; t=getTile; if (t>0) remainingPower -= (getExplosionResistance(source)+0.3)*0.3; if (remainingPower>0) toBlow.insert; xp+=xd*0.3…; remainingPower -= 0.3*0.75; }`；
  - `:63-96` 实体冲击：`r += r`（临时翻倍）；`AABB(floor(x-r-1), floor(y-r-1), floor(z-r-1), floor(x+r+1), floor(y+r+1), floor(z+r+1))` 后 `level->getEntities(source, bb)`；
    对每个 `e`：`dist = e->distanceTo(x,y,z)/r`；`dist<=1` 时 `xa/ya/za = e.pos - center` → `Mth::invSqrt` 归一化；`sp = getSeenPercent(center, e->bb)`；`pow = (1-dist)*sp`；
    `e->hurt(source, (int)((pow*pow+pow)/2*8*r+1))`；`push=pow`；`e->xd += xa*push`（yd/zd 同理）；末尾 `r = org`；
  - `:98-113` fire：`toBlowArray`（set 顺序 = hashCode 升序）从末尾逆序；`t=getTile(xt,yt,zt)`、`b=getTile(xt,yt-1,zt)`；
    `t==0 && Tile::solid[b] && random.nextInt(3)==0` → `setTileNoUpdate(xt,yt,zt, fire id=51)`。注意此 `random` 是 `Explosion::random`（成员），不是 `level->random`。
- `Tile::getExplosionResistance`（Tile.cpp:596-599）= `explosionResistance / 5.0f`；`StairTile` 委托基类（唯一覆写）。
- `Level::getSeenPercent`（Level.cpp:1674-1691）：`xs=1/((x1-x0)*2+1)`（y/z 同理）；三层 `for (float v=0; v<=1; v+=s)` 采样；`if (!clip(Vec3(x,y,z), center).isHit()) hits++`；`hits/count`。
- `Level::clip(a,b,liquid=false,solidOnly=false)`（Level.cpp:849-954）DDA 体素推进（PORT-WORLD-021 已 L1 对拍）。
- `Level::getEntities`（Level.cpp:1901-1914）→ `LevelChunk::getEntities`（LevelChunk.cpp:469-484）：chunk x/z 范围 `floor((bb±2)/16)`，每个 chunk 迭代 `entityBlocks[yc]`，条件 `e != except && e->bb.intersects(bb)`。

## 4. 映射设计

- `crates/mc-world/src/explosion.rs`：
  - 新增 `pub struct ExplosionSource { x, z, entity_id, hostile }` 表达源 `Entity* source` 中被读取的字段；`Explosion` 新增 `pub source: Option<ExplosionSource>`、`pub random: Random`（默认 `Random::new(0)`，可 `set_seed`）；
  - 新增 `pub fn explode(&mut self, level: &mut Level, mob_level: &mut impl MobLevel, random: &mut Random)`：
    - 借出 `level.random`（`std::mem::replace`）做射线循环（1352 次 `next_float`）后归还；
    - `r2 = self.r + self.r`（局部，不改 `self.r`；源末尾 `r = org` 复原）；
    - 实体候选：`blast_hit(level, center, r2, &query, source_id, &entity)` 依次扫 `level.entities`（玩家）→ `level.mobs` → `level.item_entities`，过滤 `removed` / source id / `!bb.intersects(query)` / `!dist<=1`；
      `blast_hit` 返回 `(xa, ya, za, push, dmg)`（`dmg = ((push*push+push)/2*8*r2+1) as i32`，`push=(1-dist)*sp`，`sp=get_seen_percent`）；
    - 应用：Player → `hurt(dmg, is_hostile, difficulty, mob_level, random)`；Mob → `hurt_base(dmg, source_pos, mob_level, random)`；ItemEntity → `it.hurt(dmg)`；随后三类都 `xd/yd/zd += xa/ya/za * push`；
    - `fire`：`self.to_blow.values().rev()` 逆序，`t==0 && (0..=255).contains(&below) && is_solid(below as u8) && self.random.next_int_bounded(3)==0` → `level.set_tile(..., 51)`；
  - `finalize_explosion` 不变。
- `crates/mc-world/src/level.rs`：
  - `pub fn get_seen_percent(level: &Level, center: (f32,f32,f32), bb: &AABB) -> f32`（printf 采样 `clip` 未命中率）；
  - `impl crate::collision::ClipLevel for Level`：`tile_may_pick`（仅液体 8..=11 走 `liquid && data==0`，其余 true）、`tile_aabb_at` → `tile_aabb_dynamic`、`tile_clip_at`（楼梯 `stair_clip`，其余局部满格 `tile_clip`）；
  - 上述均为复用既有 `collision::level_clip`（PORT-WORLD-021 已对拍）接缝。
- 差异登记：
  1. 源 `level->random.nextFloat()` 在射线循环内消费；Rust 借出 `level.random` 同 `finalize_explosion`；
  2. `e->hurt(source, dmg)` 的 `MobLevel` 副作用（HURT/DEATH 广播、死亡掉落）经调用方注入的 `mob_level`（headless 无网络 sink）；`random` 参数等价源 `Mth::random()` 静态随机（同 `Mob::hurt_base` 约定）；
  3. `Level::getEntities(source, bb)` 源用 chunk `entityBlocks` + y 段裁剪；Rust `Level` 的 chunk 实体段只登记玩家（PORT-NET-058 既有差异）→ 直接按 `players → mobs → item_entities` 三表扫描 + `bb.intersects` + 排除 source/removed；命中顺序与源不同（影响随机消耗顺序，登记差异）；
  4. `Player::hurt` 的 `level->difficulty` 四态：Rust `Level` 只有 `difficulty_peaceful` 布尔 → 映射为 `Peaceful` / `Normal`（既有 Level 简化）；
  5. 源 `setTileNoUpdate(..., fire)` 同 `finalize_explosion` 差异：Rust 用 `set_tile` 承载 `LevelChunk::setTile` 的 onPlace/光照副作用；
  6. `getExplosionResistance(source)` 基类实现不依赖 source（且唯一覆写 `StairTile` 也委托基类）→ 直接查 `tile_table::tile(id).explosion_resistance / 5`，未知 id 按 0；
  7. `Level::explode(...)` 包装（创建 Explosion → explode → finalize → `ExplodePacket` 广播）及其调用方 PrimedTnt / Creeper / BedTile 尚未移植 → 本卡未接线，`explode()` 暂无生产调用方；
  8. `Tile::wasExploded`（TntTile 生成 PrimedTnt，未移植；StairTile 委托基类空）→ 不建模（同 087）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 壳层采样 16³-14³=1352 次 `next_float`（RNG 消耗对齐）
- [x] 射线对实心方块收集 `toBlow`，距离上界 2r；`finalize_explosion` 清除命中、远处保留
- [x] 实体冲击：mob/player/item 三类按 `dist`、`getSeenPercent` 折算伤害并叠加 `xd/yd/zd`
- [x] `source.entity_id` 排除 source 自身
- [x] `getSeenPercent`：空场 1.0 / 石墙遮挡 0.0
- [x] `fire=true` 铺火集合与源逆序 + `nextInt(3)` 逐点手算一致
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异登记」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3 差异收敛：`Explosion::explode()` + `Level::getSeenPercent` + `ClipLevel for Level` |
| 测试 | `golden_explosion` **10/10**（原 4 + 新增 `explode_ray_shell_collects_and_finalize_clears_blocks`、`explode_ray_consumes_level_random_per_shell_direction`、`explode_damages_and_pushes_entities_within_double_radius`、`explode_skips_source_entity`、`explode_fire_places_fire_only_on_air_above_solid_in_reverse_order`、`get_seen_percent_one_when_clear_and_zero_behind_wall`）；`golden_level` **29/29**、`golden_player` **26/26**、`mc-net --lib` **263/263**、`raknet_instance_handlers` **33/33**；`cargo test -p mc-world -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增数据文件；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 壳层采样是 16³ 去掉内部 14³ = 1352 个方向，每个方向消耗 1 次 `level.random.nextFloat()`；射线首格即爆心方块；射线最远距离 `r*1.3/0.225*0.3 ≈ 1.733r`（不是 r）；(2) `r += r` 只在实体段生效并复原：伤害 `(pow²+pow)/2*8*r` 与 `dist = distance/r` 均用翻倍后的 r（`2r`）；(3) 实体伤害依赖 `Level::getSeenPercent` → 需要 `ClipLevel for Level`（此前只有测试 harness 的 World 实现）；(4) fire 分支用 `Explosion::random`（成员 RNG，源默认时间播种，Rust 默认 `Random::new(0)` 可 set_seed），逆序遍历 toBlow（hashCode 降序），且条件短路顺序必须保持（先 t==0 再 solid 再 nextInt(3)）；(5) 源 `e->hurt(src, dmg)` 对 Mob 传 source 位置做击退方向、对 Player 传 `is_hostile`（BaseEnemy/Arrow）→ Rust 用 `ExplosionSource` 承载 `(x,z)` 与 `hostile`。 |
| 后续 | PORT-NET-089：继续差异收敛（ContainerMenu/GUI、Painting/FallingTile/Arrow/TNT/Egg/Snowball、StartGame 平台层、HeavyTile/StoneSlab/流体 onPlace、Level::explode 广播 + PrimedTnt/Creeper/BedTile 调用方）或 ADR-002 阶段 4 |