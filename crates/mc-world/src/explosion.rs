//! 源 `world/level/Explosion.{h,cpp}`（PORT-NET-087）。
//!
//! 本卡移植 `Explosion::finalizeExplosion`（Explosion.cpp:116-164）与 `toBlow` 容器的
//! `std::set<TilePos>` 语义（按 `TilePos::hashCode` 去重 / 排序）；`Explosion::explode()`
//! （:19-114，射线破坏 + 实体冲击 + 火焰）在源中由 PrimedTnt / Creeper 等调用，Rust 尚无调用方
//! （对应实体未移植）→ 差异登记。

use crate::level::Level;
use crate::pos::Pos;
use crate::tile_drop;
use mc_core::random::Random;
use std::collections::BTreeMap;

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
        }
    }

    /// 源 `toBlow.insert(TilePos(x, y, z))`（`std::set` 语义：同 `hashCode` 不覆盖）。
    pub fn insert_to_blow(&mut self, x: i32, y: i32, z: i32) {
        self.to_blow
            .entry(Pos::create_hash_code(x, y, z))
            .or_insert(Pos::new(x, y, z));
    }

    /// 源 `Explosion::finalizeExplosion()`（Explosion.cpp:116-164）：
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
    /// 3. `wasExploded` 仅 `TntTile`（生成 PrimedTnt，未移植）与 `StairTile`（委托基类空）覆写 → 不建模。
    pub fn finalize_explosion(&mut self, level: &mut Level) {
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
            }
        }
        level.random = rng;
    }
}
