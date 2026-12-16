//! Level 的实体层适配（travel / 碰撞 / 视线）。
//!
//! 源 world/entity/Mob.cpp:558-626（travel 的环境检测）与 Level.cpp:1119-1161（getCubes）。
//! 这里把 Level 的方块查询适配到 mc-world 各 trait，供 Mob::travel / aiStep 直接使用。

use crate::collision::{get_cubes, CollisionLevel};
use crate::entity::mob::travel::TravelLevel;
use crate::entity::mob::Mob;
use crate::entity::EntityLevel;
use crate::entity_move::{entity_move, EntityState, MoveResult};
use crate::level::Level;
use crate::phys::aabb::AABB;

/// 源 Material 的水/岩浆判定（Tile 表 material 字段）。
fn tile_is_water(id: i32) -> bool {
    id == 8 || id == 9
}

fn tile_is_lava(id: i32) -> bool {
    id == 10 || id == 11
}

/// 源 Level::containsMaterial 的 AABB 扫描（bb 内任意方块材质命中即 true）。
pub fn contains_material(level: &Level, bb: &AABB, predicate: fn(i32) -> bool) -> bool {
    let x0 = mc_core::mth::floor(bb.x0);
    let x1 = mc_core::mth::floor(bb.x1 + 1.0);
    let y0 = mc_core::mth::floor(bb.y0);
    let y1 = mc_core::mth::floor(bb.y1 + 1.0);
    let z0 = mc_core::mth::floor(bb.z0);
    let z1 = mc_core::mth::floor(bb.z1 + 1.0);
    for x in x0..x1 {
        for y in y0..y1 {
            for z in z0..z1 {
                if predicate(level.get_tile(x, y, z)) {
                    return true;
                }
            }
        }
    }
    false
}

/// 源 isInWater：checkAndHandleWater(bb.grow(0,-0.4,0), water)。
pub fn check_in_water_impl(level: &Level, bb: &AABB) -> bool {
    contains_material(level, &bb.grow(0.0, -0.4, 0.0), tile_is_water)
}

/// 源 isInLava：containsMaterial(bb.grow(-0.1,-0.4,-0.1), lava)。
pub fn check_in_lava_impl(level: &Level, bb: &AABB) -> bool {
    contains_material(level, &bb.grow(-0.1, -0.4, -0.1), tile_is_lava)
}

/// Level 的 travel 适配（源 TravelLevel）。
pub struct WorldTravelLevel<'a> {
    pub level: &'a Level,
}

impl<'a> WorldTravelLevel<'a> {
    pub fn new(level: &'a Level) -> Self {
        WorldTravelLevel { level }
    }
}

impl TravelLevel for WorldTravelLevel<'_> {
    fn check_in_water(&self, bb: &AABB) -> bool {
        check_in_water_impl(self.level, bb)
    }

    fn check_in_lava(&self, bb: &AABB) -> bool {
        check_in_lava_impl(self.level, bb)
    }

    fn on_ladder(&self, x: f32, y0: f32, z: f32) -> bool {
        let xi = mc_core::mth::floor(x);
        let zi = mc_core::mth::floor(z);
        let y = mc_core::mth::floor(y0);
        self.level.get_tile(xi, y, zi) == 65
    }

    fn is_free(&self, bb: &AABB, xa: f32, ya: f32, za: f32) -> bool {
        let grown = bb.grow(xa, ya, za);
        let mut cubes = Vec::new();
        get_cubes(self.level, &grown, &mut cubes);
        cubes.is_empty()
    }

    fn ground_tile_friction(&self, x: f32, y0: f32, z: f32) -> Option<f32> {
        let xi = mc_core::mth::floor(x);
        let zi = mc_core::mth::floor(z);
        let y = mc_core::mth::floor(y0) - 1;
        let id = self.level.get_tile(xi, y, zi);
        if id <= 0 {
            return None;
        }
        // 源 Tile::friction 默认 0.6（Tile.cpp:328），只有冰/沙等少数方块覆写；
        // 本版 tile_table 未导出 friction，按默认值返回（差异登记）。
        crate::tile_table::tile(id as u8).map(|_| 0.6f32)
    }

    fn move_entity(&mut self, state: &mut EntityState, xa: f32, ya: f32, za: f32) -> MoveResult {
        entity_move(self.level, state, xa, ya, za, false)
    }
}

/// 源 EntityLevel 的 Level 适配（baseTick 的水/岩浆检测）。
#[derive(Default)]
pub struct WorldEntityLevel {
    pub in_water: bool,
    pub in_lava: bool,
}

impl EntityLevel for WorldEntityLevel {
    fn check_in_water(&self, _bb: &AABB) -> bool {
        self.in_water
    }
    fn check_in_lava(&self, _bb: &AABB) -> bool {
        self.in_lava
    }
    fn hurt(&mut self, _damage: i32) {}
}

/// 把 Level 的方块状态写回 Mob 的实体字段（travel 之后的收尾）。
pub fn sync_mob_state(mob: &mut Mob, state: &EntityState) {
    mob.entity.bb = state.bb;
    mob.entity.x = state.x;
    mob.entity.y = state.y;
    mob.entity.z = state.z;
    mob.entity.y_slide_offset = state.y_slide_offset;
    mob.entity.on_ground = state.on_ground;
    mob.entity.is_stuck_in_web = state.is_stuck_in_web;
}

/// 源 Level 的碰撞查询适配。
pub fn cubes_at(level: &Level, bb: &AABB) -> Vec<AABB> {
    let mut out = Vec::new();
    get_cubes(level, bb, &mut out);
    out
}

/// 源 Level::hasChunkAt 的 CollisionLevel 转发（用于外部组合）。
pub fn has_chunk_at(level: &Level, x: i32, y: i32, z: i32) -> bool {
    <Level as CollisionLevel>::has_chunk_at(level, x, y, z)
}
