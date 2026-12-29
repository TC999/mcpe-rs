//! 源 `world/entity/item/PrimedTnt.{h,cpp}`（PORT-NET-091）。
//!
//! 点亮的 TNT 实体：构造（life=80 / 0.98³ 大小 / 随机初速度）、`tick`（重力 + 摩擦 +
//! 引信倒计时，服务端 `life <= 0` → `remove` + `level->explode(NULL, x, y, z, 3.1)`）、`isPickable`、
//! NBT `Fuse` 读写、`getEntityTypeId() == IdPrimedTnt(65)`。
//!
//! 差异登记：
//! - 源 `entityRendererId` / `getShadowHeightOffs` 属渲染层，不建模；
//! - 源 `level->addParticle(smoke, ...)`（引信烟）无 headless 粒子后端 → 不建模；
//! - 源 `new PrimedTnt` 的随机 yRot 初速度用 `Mth::random()` 全局静态随机 → Rust 经 `random` 参数注入；
//! - 源 `Level::addEntity` 的 `entityAdded` 广播（AddEntityPacket type 65）未接线 → 仅 `Level.add_primed_tnt`；
//! - `move(xd, yd, zd)` 复用 `entity_move`（与 ItemEntity 相同差异/约定）。

use super::{Entity, EntityIdCounter};
use crate::collision::CollisionLevel;
use crate::entity::mob::MobLevel;
use crate::entity_move::{entity_move, EntityState};
use crate::level::Level;
use mc_core::mth;
use mc_core::nbt::Tag;
use mc_core::random::Random;
use std::collections::BTreeMap;

/// 源 `EntityTypes::IdPrimedTnt`（EntityTypes.h:26）。
pub const PRIMED_TNT_ENTITY_TYPE: i32 = 65;
/// 源构造 life 初值（PrimedTnt.cpp:7）。
pub const PRIMED_TNT_LIFE: i32 = 80;
/// 源 `PrimedTnt::explode` 的爆炸半径（PrimedTnt.cpp:77）。
pub const EXPLOSION_RADIUS: f32 = 3.1;

/// 源 `PrimedTnt`（PrimedTnt.h:16-38）。
#[derive(Debug, Clone)]
pub struct PrimedTnt {
    pub entity: Entity,
    pub life: i32,
}

impl PrimedTnt {
    fn init(entity: &mut Entity) {
        entity.entity_type = PRIMED_TNT_ENTITY_TYPE;
        entity.blocks_building = true;
        entity.set_size(0.98, 0.98);
        entity.height_offset = entity.bb_height / 2.0;
        entity.make_step_sound = false;
    }

    /// 源 `PrimedTnt(Level* level)` 默认构造（PrimedTnt.cpp:6-15，存档读取用）。
    pub fn new_default(counter: &EntityIdCounter) -> Self {
        let mut entity = Entity::new(counter);
        Self::init(&mut entity);
        PrimedTnt {
            entity,
            life: PRIMED_TNT_LIFE,
        }
    }

    /// 源 `PrimedTnt(Level* level, float x, float y, float z)`（PrimedTnt.cpp:17-40）。
    /// `random` 等价源 `Mth::random()`（随机 yRot / 初速度）。
    pub fn new_at(counter: &EntityIdCounter, x: f32, y: f32, z: f32, random: &mut Random) -> Self {
        let mut entity = Entity::new(counter);
        Self::init(&mut entity);
        entity.set_pos(x, y, z);
        let rot = random.next_float() * mth::PI * 2.0;
        entity.xd = mth::sin(rot * mth::DEGRAD) * -0.02;
        entity.yd = 0.2;
        entity.zd = mth::cos(rot * mth::DEGRAD) * -0.02;
        entity.make_step_sound = false;
        entity.xo = x;
        entity.yo = y;
        entity.zo = z;
        PrimedTnt {
            entity,
            life: PRIMED_TNT_LIFE,
        }
    }

    /// 源 `isPickable()`（PrimedTnt.cpp:42-45）：`!removed`。
    pub fn is_pickable(&self) -> bool {
        !self.entity.removed
    }

    /// 源 `Entity::move(xd, yd, zd)`（走 entity_move，同 ItemEntity::move_entity）。
    fn move_entity<L: CollisionLevel>(&mut self, level: &L) {
        let state = EntityState {
            bb: self.entity.bb,
            x: self.entity.x,
            y: self.entity.y,
            z: self.entity.z,
            height_offset: self.entity.height_offset,
            y_slide_offset: self.entity.y_slide_offset,
            foot_size: self.entity.foot_size,
            slide: self.entity.slide,
            no_physics: self.entity.no_physics,
            is_stuck_in_web: self.entity.is_stuck_in_web,
            on_ground: self.entity.on_ground,
        };
        let mut state = state;
        let result = entity_move(
            level,
            &mut state,
            self.entity.xd,
            self.entity.yd,
            self.entity.zd,
            false,
        );
        self.entity.bb = state.bb;
        self.entity.x = state.x;
        self.entity.y = state.y;
        self.entity.z = state.z;
        self.entity.y_slide_offset = state.y_slide_offset;
        self.entity.on_ground = state.on_ground;
        self.entity.horizontal_collision = result.horizontal_collision;
        self.entity.vertical_collision = result.vertical_collision;
        if result.clear_xd {
            self.entity.xd = 0.0;
        }
        if result.clear_yd {
            self.entity.yd = 0.0;
        }
        if result.clear_zd {
            self.entity.zd = 0.0;
        }
    }

    /// 源 `tick()`（PrimedTnt.cpp:47-73）。
    /// 源未调用 `super::tick()`（无 `tickCount` 递增 / baseTick）。
    /// `life <= 0` 且非客户端 → `remove()` + `explode()`；否则 `addParticle(smoke)`（headless 不建模）。
    /// 返回 `Some(toBlow)` 表示本 tick 引信耗尽并执行了 `level->explode`（供服务端广播 `ExplodePacket`）。
    pub fn tick(
        &mut self,
        level: &mut Level,
        mob_level: &mut impl MobLevel,
        random: &mut Random,
    ) -> Option<Vec<crate::pos::Pos>> {
        self.entity.xo = self.entity.x;
        self.entity.yo = self.entity.y;
        self.entity.zo = self.entity.z;

        self.entity.yd -= 0.04;
        self.move_entity(&*level);
        self.entity.xd *= 0.98;
        self.entity.yd *= 0.98;
        self.entity.zd *= 0.98;

        if self.entity.on_ground {
            self.entity.xd *= 0.7;
            self.entity.zd *= 0.7;
            self.entity.yd *= -0.5;
        }
        self.life -= 1;
        if !level.is_client_side && self.life <= 0 {
            self.entity.remove();
            self.explode(level, mob_level, random)
        } else {
            None
        }
    }

    /// 源 `explode()`（PrimedTnt.cpp:75-79）：`level->explode(NULL, x, y, z, 3.1f)`。
    pub fn explode(
        &mut self,
        level: &mut Level,
        mob_level: &mut impl MobLevel,
        random: &mut Random,
    ) -> Option<Vec<crate::pos::Pos>> {
        let r = EXPLOSION_RADIUS;
        level.explode(
            None,
            self.entity.x,
            self.entity.y,
            self.entity.z,
            r,
            false,
            mob_level,
            random,
        )
    }

    /// 源 `addAdditonalSaveData`（PrimedTnt.cpp:81-83）：`putByte("Fuse", life)`。
    pub fn add_additional_save_data(&self, tag: &mut BTreeMap<String, Tag>) {
        tag.insert("Fuse".to_string(), Tag::Byte(self.life as i8));
    }

    /// 源 `readAdditionalSaveData`（PrimedTnt.cpp:85-87）：`life = getByte("Fuse")`。
    pub fn read_additional_save_data(&mut self, tag: &BTreeMap<String, Tag>) {
        if let Some(Tag::Byte(v)) = tag.get("Fuse") {
            self.life = *v as i32;
        }
    }
}
