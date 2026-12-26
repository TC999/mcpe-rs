//! 源 `world/level/Explosion.{h,cpp}`（PORT-NET-087 / PORT-NET-088）。
//!
//! - PORT-NET-087：`Explosion::finalizeExplosion`（Explosion.cpp:116-166）与 `toBlow` 的
//!   `std::set<TilePos>` 语义（按 `TilePos::hashCode` 去重 / 排序）；
//! - PORT-NET-088：`Explosion::explode`（Explosion.cpp:19-114）。

use crate::entity::mob::player::Difficulty;
use crate::entity::mob::MobLevel;
use crate::level::Level;
use crate::phys::AABB;
use crate::pos::Pos;
use crate::tile_drop;
use crate::tile_table;
use mc_core::mth;
use mc_core::random::Random;
use std::collections::BTreeMap;

/// 源 `Tile::fire->id`（`Tile.cpp:273` `new FireTile(51, ...)`）。
const FIRE_ID: i32 = 51;

/// 源 `Explosion::source`（`Entity*`）中 `explode()` 实际读取的字段。
///
/// `Explosion.cpp` 对 `source` 的读取只有三处：
/// 1. `getExplosionResistance(source)` —— 所有方块都命`基类` `explosionResistance / 5`
///    （`StairTile` 委托基类）→ 不依赖 source；
/// 2. `level->getEntities(source, bb)` —— 排除 `source` 自身（`entity_id`）；
/// 3. `e->hurt(source, dmg)` —— `Mob::hurt` 的击退方向 `(source->x, source->z)` 与
///    `Player::hurt` 的敌对判定（`getCreatureBaseType() == BaseEnemy || getEntityTypeId() == IdArrow`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExplosionSource {
    pub x: f32,
    pub z: f32,
    /// 源 `Entity::entityId`：`getEntities(source, ...)` 排除项。
    pub entity_id: i32,
    /// 源 `getCreatureBaseType() == MobTypes::BaseEnemy || getEntityTypeId() == EntityTypes::IdArrow`。
    pub hostile: bool,
}

/// 源 `Explosion`（Explosion.h:16-36）；`level` / `source` 由调用方注入（Rust 无裸指针）。
pub struct Explosion {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    /// 源 `TilePosSet toBlow`：`std::set<TilePos>` 以 `TilePos::operator<`（仅比较 `hashCode()`）
    /// 排序，故同 `hashCode` 的不同坐标视为同一元素且保留**首次**插入者。
    /// Rust 以 `BTreeMap<hash_code, Pos>` + `entry().or_insert()` 等价表达。
    pub to_blow: BTreeMap<i32, Pos>,
    pub fire: bool,
    /// 源 `Explosion::source`（`Entity*`）；`None` = NULL（PrimedTnt / BedTile 路径）。
    pub source: Option<ExplosionSource>,
    /// 源 `Explosion.h:33` 的私有 `Random random`（仅 `fire` 分支 `nextInt(3)` 使用）。
    /// 差异：源默认构造以 `getTimeMs()` 播种；此处 `Random::new(0)`（可复现；调用方可 set_seed）。
    pub random: Random,
}

/// 服务端 tick 期间 `Level::explode` 的广播事件（源 `Level::explode` 方法内
/// `raknetInstance->send(ExplodePacket)`；Rust 世界层无网络回环 → 记录事件，由 mc-net 广播）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExplosionEvent {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    /// `TilePosSet` 顺序（`hashCode` 升序）的 `toBlow`。
    pub to_blow: Vec<Pos>,
}

/// 源 `Explosion.cpp:72-94` 的实体冲击结果：`(xa, ya, za, push, dmg)`。
type BlastHit = (f32, f32, f32, f32, i32);

/// 源 `Explosion.cpp:72-94` 对单个实体的冲击参数。
/// 返回 `None` = 不在候选（removed / source 自身 / AABB 不相交 / `dist > 1`）。
fn blast_hit(
    level: &Level,
    center: (f32, f32, f32),
    r: f32,
    query: &AABB,
    source_id: Option<i32>,
    e: &crate::entity::Entity,
) -> Option<BlastHit> {
    if e.removed || Some(e.entity_id) == source_id || !e.bb.intersects(query) {
        return None;
    }
    let dist = e.distance_to(center.0, center.1, center.2) / r;
    if !(0.0..=1.0).contains(&dist) {
        return None;
    }
    let mut xa = e.x - center.0;
    let mut ya = e.y - center.1;
    let mut za = e.z - center.2;
    let ida = mth::inv_sqrt(xa * xa + ya * ya + za * za);
    xa *= ida;
    ya *= ida;
    za *= ida;
    let sp = crate::level::get_seen_percent(level, center, &e.bb);
    let push = (1.0 - dist) * sp;
    let dmg = ((push * push + push) / 2.0 * 8.0 * r + 1.0) as i32;
    Some((xa, ya, za, push, dmg))
}

impl Explosion {
    /// 源构造（Explosion.cpp:8-17）：`fire = false`、`toBlow` 空。
    pub fn new(x: f32, y: f32, z: f32, r: f32) -> Self {
        Explosion {
            x,
            y,
            z,
            r,
            to_blow: BTreeMap::new(),
            fire: false,
            source: None,
            random: Random::new(0),
        }
    }

    /// 源 `toBlow.insert(TilePos(x, y, z))`（`std::set` 语义：同 `hashCode` 不覆盖）。
    pub fn insert_to_blow(&mut self, x: i32, y: i32, z: i32) {
        self.to_blow
            .entry(Pos::create_hash_code(x, y, z))
            .or_insert(Pos::new(x, y, z));
    }

    /// 源 `Explosion::explode()`（Explosion.cpp:19-114）。
    ///
    /// - 16³ 壳层采样（`size = 16`，跳过三轴都非边界的内部点）：逐方向从爆心 0.3 步进，
    ///   `remainingPower = r * (0.7f + level->random.nextFloat() * 0.6f)`；命中 `t > 0` 时
    ///   扣 `(getExplosionResistance(source) + 0.3f) * 0.3f`；`remainingPower > 0` 才 `toBlow.insert`；
    ///   每步再扣 `0.3f * 0.75f`。
    /// - `r += r` 后以 `AABB(floor(x-r-1)..floor(x+r+1))` 取实体，逐个 `hurt(source, dmg)` 并叠加 `xd/yd/zd`；
    ///   末尾 `r = org` 复原。
    /// - `fire` 时逆序（`toBlowArray` 降序 = hashCode 降序）遍历 `toBlow`：`t == 0 && solid[below] &&
    ///   random.nextInt(3) == 0` → `setTileNoUpdate(..., fire)`。
    ///
    /// 差异登记：
    /// 1. 源 `level->random.nextFloat()` 在射线循环内消费 → 借出 `level.random`（同 `finalize_explosion`）；
    /// 2. `e->hurt(source, dmg)` 的 `MobLevel` 副作用由调用方注入（headless 无网络 sink）；
    ///    `random` 参数等价源 `Mth::random()` 静态随机（同 `Mob::hurt_base` 约定）；
    /// 3. `level->getEntities(source, bb)` 在源中用 chunk `entityBlocks`（y 段裁剪）→ Rust 按
    ///    `players` → `mobs` → `item_entities` 三张表扫描 + `bb.intersects` + 排除 source / removed
    ///    （Rust chunk 实体段只登记玩家，PORT-WORLD-021 既有差异）。
    /// 4. `Player::hurt` 的 `level->difficulty` 四态在 Rust `Level` 中只有 `difficulty_peaceful` 布尔
    ///    → `Peaceful` / `Normal` 二态（既有 Level 简化）。
    /// 5. `setTileNoUpdate(..., fire)` 同 `finalize_explosion`：用 `set_tile` 承载 `LevelChunk::setTile`
    ///    的钩子 / 光照副作用。
    pub fn explode(
        &mut self,
        level: &mut Level,
        mob_level: &mut impl MobLevel,
        random: &mut Random,
    ) {
        // ---- 源 :21-61：16³ 壳层射线 ----
        let size = 16i32;
        let mut rng = std::mem::replace(&mut level.random, Random::new(0));
        for xx in 0..size {
            for yy in 0..size {
                for zz in 0..size {
                    if (xx != 0 && xx != size - 1)
                        && (yy != 0 && yy != size - 1)
                        && (zz != 0 && zz != size - 1)
                    {
                        continue;
                    }
                    let mut xd = xx as f32 / (size - 1) as f32 * 2.0 - 1.0;
                    let mut yd = yy as f32 / (size - 1) as f32 * 2.0 - 1.0;
                    let mut zd = zz as f32 / (size - 1) as f32 * 2.0 - 1.0;
                    let d = mth::sqrt(xd * xd + yd * yd + zd * zd);
                    xd /= d;
                    yd /= d;
                    zd /= d;

                    let mut remaining_power = self.r * (0.7f32 + rng.next_float() * 0.6f32);
                    let mut xp = self.x;
                    let mut yp = self.y;
                    let mut zp = self.z;
                    let step_size = 0.3f32;
                    while remaining_power > 0.0 {
                        let xt = mth::floor(xp);
                        let yt = mth::floor(yp);
                        let zt = mth::floor(zp);
                        let t = level.get_tile(xt, yt, zt);
                        if t > 0 {
                            let resistance = tile_table::tile(t as u8)
                                .map(|d| d.explosion_resistance)
                                .unwrap_or(0.0);
                            remaining_power -= (resistance / 5.0 + 0.3) * step_size;
                        }
                        if remaining_power > 0.0 {
                            self.insert_to_blow(xt, yt, zt);
                        }
                        xp += xd * step_size;
                        yp += yd * step_size;
                        zp += zd * step_size;
                        remaining_power -= step_size * 0.75;
                    }
                }
            }
        }
        level.random = rng;

        // ---- 源 :63-96：r += r 后实体冲击（本实现用局部 r2，不改写 self.r）----
        let r2 = self.r + self.r;
        let x0 = mth::floor(self.x - r2 - 1.0);
        let x1 = mth::floor(self.x + r2 + 1.0);
        let y0 = mth::floor(self.y - r2 - 1.0);
        let y1 = mth::floor(self.y + r2 + 1.0);
        let z0 = mth::floor(self.z - r2 - 1.0);
        let z1 = mth::floor(self.z + r2 + 1.0);
        let query = AABB::new(
            x0 as f32, y0 as f32, z0 as f32, x1 as f32, y1 as f32, z1 as f32,
        );
        let center = (self.x, self.y, self.z);
        let source_id = self.source.map(|s| s.entity_id);

        let mut player_hits: Vec<(usize, BlastHit)> = Vec::new();
        for (i, p) in level.entities.iter().enumerate() {
            if let Some(h) = blast_hit(level, center, r2, &query, source_id, &p.mob.entity) {
                player_hits.push((i, h));
            }
        }
        let mut mob_hits: Vec<(usize, BlastHit)> = Vec::new();
        for (i, m) in level.mobs.iter().enumerate() {
            if let Some(h) = blast_hit(level, center, r2, &query, source_id, &m.entity) {
                mob_hits.push((i, h));
            }
        }
        let mut item_hits: Vec<(usize, BlastHit)> = Vec::new();
        for (i, it) in level.item_entities.iter().enumerate() {
            if let Some(h) = blast_hit(level, center, r2, &query, source_id, &it.entity) {
                item_hits.push((i, h));
            }
        }

        let source_pos = self.source.map(|s| (s.x, s.z));
        let is_hostile = self.source.is_some_and(|s| s.hostile);
        let difficulty = if level.difficulty_peaceful {
            Difficulty::Peaceful
        } else {
            Difficulty::Normal
        };

        for (i, (xa, ya, za, push, dmg)) in player_hits {
            level.entities[i].hurt(dmg, is_hostile, difficulty, &mut *mob_level, random);
            let e = &mut level.entities[i].mob.entity;
            e.xd += xa * push;
            e.yd += ya * push;
            e.zd += za * push;
        }
        for (i, (xa, ya, za, push, dmg)) in mob_hits {
            let m = &mut level.mobs[i];
            m.hurt_base(dmg, source_pos, &mut *mob_level, random);
            m.entity.xd += xa * push;
            m.entity.yd += ya * push;
            m.entity.zd += za * push;
        }
        for (i, (xa, ya, za, push, dmg)) in item_hits {
            let it = &mut level.item_entities[i];
            it.hurt(dmg);
            it.entity.xd += xa * push;
            it.entity.yd += ya * push;
            it.entity.zd += za * push;
        }

        // ---- 源 :101-113：fire 分支（toBlow 降序）----
        if self.fire {
            let positions: Vec<Pos> = self.to_blow.values().copied().collect();
            for tp in positions.iter().rev() {
                let t = level.get_tile(tp.x, tp.y, tp.z);
                let b = level.get_tile(tp.x, tp.y - 1, tp.z);
                if t == 0
                    && (0..=255).contains(&b)
                    && tile_table::is_solid(b as u8)
                    && self.random.next_int_bounded(3) == 0
                {
                    level.set_tile(tp.x, tp.y, tp.z, FIRE_ID);
                }
            }
        }
    }

    /// 源 `Explosion::finalizeExplosion()`（Explosion.cpp:116-166）：
    /// - `playSound(x, y, z, "random.explode", 4, (1 + (nextFloat() - nextFloat()) * 0.2f) * 0.7f)`；
    /// - 按 `toBlow` 的 set 顺序（`hashCode` 升序）逐块，`j` 为序号：`if (j & 7) break;` →
    ///   仅 `j % 8 == 0` 生成粒子（`explode` + `smoke` 两组）；
    /// - `t = getTile`；`t > 0` 时：`!isClientSide → spawnResources(..., 0.3f)`；
    ///   `if (setTileNoUpdate(..., 0)) updateNeighborsAt(...)`；`setTileDirty(...)`；
    ///   `!isClientSide → wasExploded(...)`。
    ///
    /// 差异登记：
    /// 1. 粒子（`addParticle`）与爆炸音效（`playSound`）无 headless 后端 → 不建模；但粒子块的
    ///    `nextFloat()` 消耗（每块组 5 次）**照常执行**，以保持后续 `spawnResources` / 容器掉落的 RNG 序列一致；
    /// 2. 源 `setTileNoUpdate` 走 `LevelChunk::setTile`（含 onRemove/onPlace 钩子与光照/高度图）；
    ///    Rust `set_tile_no_update` 只写方块，等价语义改用 `set_tile`（钩子 + `on_block_changed`）；
    ///    `updateNeighborsAt` / `setTileDirty` 依赖 LevelListener（headless 无监听者）→ 不建模；
    /// 3. `wasExploded` 仅 `TntTile`（生成 PrimedTnt，PORT-NET-091 已移植）与 `StairTile`（委托基类空）覆写 →
    ///    对 `TNT_TILE_ID` 调 `tile_tnt::was_exploded`；基线 `Tile::wasExploded` 为空。
    ///    `mth_random` 等价源 `new PrimedTnt` 的 `Mth::random()`（TNT 引信实体的随机初速度）；`level.random`
    ///    被本函数借出为局部 `rng`，其状态依次被粒子 / spawn_resources / `was_exploded` 的
    ///    `level->random.nextInt(life/4)` 消费（顺序同源）。
    pub fn finalize_explosion(&mut self, level: &mut Level, mth_random: &mut Random) {
        // 源 :118 playSound(x, y, z, "random.explode", 4, ...)：headless 无音频后端（不消耗 random）
        let mut rng = std::mem::replace(&mut level.random, Random::new(0));
        let positions: Vec<Pos> = self.to_blow.values().copied().collect();
        for (j, tp) in positions.iter().enumerate() {
            if j % 8 == 0 {
                // 源 :132-153 粒子位置/速度：结果丢弃，算式与 nextFloat 次数保持（差异 1）
                let xa = tp.x as f32 + rng.next_float();
                let ya = tp.y as f32 + rng.next_float();
                let za = tp.z as f32 + rng.next_float();
                let xd = xa - self.x;
                let yd = ya - self.y;
                let zd = za - self.z;
                let invdd = 1.0f32 / (xd * xd + yd * yd + zd * zd).sqrt();
                let mut speed = 0.5f32 / (self.r / invdd + 0.1f32);
                speed *= rng.next_float() * rng.next_float() + 0.3f32;
                let _particle_velocity =
                    (xd * invdd * speed, yd * invdd * speed, zd * invdd * speed);
            }
            let t = level.get_tile(tp.x, tp.y, tp.z);
            if t > 0 {
                if !level.is_client_side {
                    let data = level.get_data(tp.x, tp.y, tp.z);
                    tile_drop::spawn_resources(
                        level, t as u8, tp.x, tp.y, tp.z, data, 0.3, &mut rng,
                    );
                }
                // 源 :158-160：setTileNoUpdate(0) + updateNeighborsAt + setTileDirty（后两者无监听者）
                level.set_tile(tp.x, tp.y, tp.z, 0);
                // 源 :162 `if (!level->isClientSide) Tile::tiles[t]->wasExploded(level, xt, yt, zt);`
                // → 仅 `TntTile` 覆写（TntTile.h:38-44），其余为基类空
                if !level.is_client_side && t == crate::tile_tnt::TNT_TILE_ID {
                    crate::tile_tnt::was_exploded(level, tp.x, tp.y, tp.z, mth_random, &mut rng);
                }
            }
        }
        level.random = rng;
    }
}
