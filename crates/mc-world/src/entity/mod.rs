//! Entity 基座（PORT-WORLD-032）。
//!
//! 源 world/entity/Entity.h/.cpp：字段全集、构造默认值、setPos/turn/moveRelative/
//! baseTick/checkFallDamage/lerp/save/load。move 碰撞主体已由 entity_move.rs（022/023）
//! 覆盖；Level 查询经 EntityLevel trait 抽象。

use crate::phys::aabb::AABB;
use mc_core::mth;

pub mod entity_factory;
pub mod falling_tile;
#[path = "item.rs"]
pub mod item;
#[path = "mob.rs"]
pub mod mob;
pub mod primed_tnt;
pub mod synched;
use mc_core::nbt::Tag;
use std::collections::BTreeMap;

/// 源 SharedConstants::TicksPerSecond。
pub const TICKS_PER_SECOND: i32 = 20;

/// 源 Entity::TOTAL_AIR_SUPPLY = 15 * TicksPerSecond（Entity.h:27）。
pub const TOTAL_AIR_SUPPLY: i32 = 15 * TICKS_PER_SECOND;

/// 源 LEVEL_WIDTH/LEVEL_DEPTH（LevelConstants.h:9-10）：16 chunk * 16 块。
pub const LEVEL_WIDTH: i32 = 256;
pub const LEVEL_DEPTH: i32 = 256;

/// 源 lavaHurt 的火焰时长：30 * TicksPerSecond = 600。
const LAVA_FIRE_TICKS: i32 = 30 * TICKS_PER_SECOND;

/// 实体 ID 计数器（源 Entity::entityCounter，构造 ++）。
#[derive(Default)]
pub struct EntityIdCounter(std::cell::Cell<i32>);
impl EntityIdCounter {
    pub const fn new() -> Self {
        EntityIdCounter(std::cell::Cell::new(0))
    }
    /// 源 entityId = ++entityCounter。
    pub fn next(&self) -> i32 {
        let v = self.0.get() + 1;
        self.0.set(v);
        v
    }
}

/// Level 查询钩子（baseTick 的水/岩浆检测等）。
pub trait EntityLevel {
    /// 源 isInWater() 的 level 部分：checkAndHandleWater(bb.grow(0,-0.4,0), water)。
    fn check_in_water(&self, bb: &AABB) -> bool {
        let _ = bb;
        false
    }
    /// 源 isInLava()：containsMaterial(bb.grow(-0.1,-0.4,-0.1), lava)。
    fn check_in_lava(&self, bb: &AABB) -> bool {
        let _ = bb;
        false
    }
    /// 源 hurt(source, damage)（baseTick 火焰/岩浆伤害）。
    fn hurt(&mut self, damage: i32);
    /// 源 level->playSound（baseTick 水花，headless 无操作）。
    fn play_splash(&mut self) {}
}

/// 源 Entity 基座字段全集（Entity.h:152-224）。
#[derive(Debug, Clone)]
pub struct Entity {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_chunk: i32,
    pub y_chunk: i32,
    pub z_chunk: i32,
    pub entity_id: i32,
    /// 源 getEntityTypeId() 的返回（子类覆盖；基座以字段表达）。
    pub entity_type: i32,
    pub view_scale: f32,
    pub xo: f32,
    pub yo: f32,
    pub zo: f32,
    pub xd: f32,
    pub yd: f32,
    pub zd: f32,
    pub y_rot: f32,
    pub x_rot: f32,
    pub y_rot_o: f32,
    pub x_rot_o: f32,
    pub bb: AABB,
    pub height_offset: f32,
    pub bb_width: f32,
    pub bb_height: f32,
    pub walk_dist_o: f32,
    pub walk_dist: f32,
    pub x_old: f32,
    pub y_old: f32,
    pub z_old: f32,
    pub y_slide_offset: f32,
    pub foot_size: f32,
    pub pushthrough: f32,
    pub tick_count: i32,
    pub invulnerable_time: i32,
    pub air_supply: i32,
    pub on_fire: i32,
    pub flame_time: i32,
    pub fall_distance: f32,
    pub blocks_building: bool,
    pub in_chunk: bool,
    pub on_ground: bool,
    pub horizontal_collision: bool,
    pub vertical_collision: bool,
    pub collision: bool,
    pub hurt_marked: bool,
    pub slide: bool,
    pub removed: bool,
    pub no_physics: bool,
    pub can_remove: bool,
    pub invisible: bool,
    pub really_remove_if_player: bool,
    pub air_capacity: i32,
    pub make_step_sound: bool,
    pub was_in_water: bool,
    pub fire_immune: bool,
    pub first_tick: bool,
    pub next_step: i32,
    pub is_stuck_in_web: bool,
    /// 子类覆写 causeFallDamage 为空（Chicken）——分支在 check_fall_damage。
    pub fall_damage_immune: bool,
}

impl Entity {
    /// 源构造（Entity.cpp:15-72）：全部默认值 + setPos(0,0,0) + init()。
    pub fn new(counter: &EntityIdCounter) -> Self {
        let mut e = Entity {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_chunk: 0,
            y_chunk: 0,
            z_chunk: 0,
            entity_id: 0,
            entity_type: 0,
            view_scale: 1.0,
            xo: 0.0,
            yo: 0.0,
            zo: 0.0,
            xd: 0.0,
            yd: 0.0,
            zd: 0.0,
            y_rot: 0.0,
            x_rot: 0.0,
            y_rot_o: 0.0,
            x_rot_o: 0.0,
            bb: AABB::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            height_offset: 0.0,
            bb_width: 0.6,
            bb_height: 1.8,
            walk_dist_o: 0.0,
            walk_dist: 0.0,
            x_old: 0.0,
            y_old: 0.0,
            z_old: 0.0,
            y_slide_offset: 0.0,
            foot_size: 0.0,
            pushthrough: 0.0,
            tick_count: 0,
            invulnerable_time: 0,
            air_supply: TOTAL_AIR_SUPPLY,
            on_fire: 0,
            flame_time: 1,
            fall_distance: 0.0,
            blocks_building: false,
            in_chunk: false,
            on_ground: false,
            horizontal_collision: false,
            vertical_collision: false,
            collision: false,
            hurt_marked: false,
            slide: true,
            removed: false,
            no_physics: false,
            can_remove: true,
            invisible: false,
            really_remove_if_player: false,
            air_capacity: TOTAL_AIR_SUPPLY,
            make_step_sound: true,
            was_in_water: false,
            fire_immune: false,
            first_tick: true,
            next_step: 1,
            is_stuck_in_web: false,
            fall_damage_immune: false,
        };
        e.entity_id = counter.next();
        e.set_pos(0.0, 0.0, 0.0);
        e.init();
        e
    }

    /// 源 _init()（:692-701）。
    pub fn init(&mut self) {
        self.xo = self.x;
        self.x_old = self.x;
        self.yo = self.y;
        self.y_old = self.y;
        self.zo = self.z;
        self.z_old = self.z;
        self.x_rot_o = self.x_rot;
        self.y_rot_o = self.y_rot;
        self.on_fire = 0;
        self.removed = false;
        self.fall_distance = 0.0;
    }

    /// 源 reset()（:689-691）。
    pub fn reset(&mut self) {
        self.init();
    }

    /// 源 setPos(x, y, z)（:391-399）。
    pub fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
        let w = self.bb_width / 2.0;
        let h = self.bb_height;
        let y0 = y - self.height_offset + self.y_slide_offset;
        self.bb.set(x - w, y0, z - w, x + w, y0 + h, z + w);
    }

    /// 源 setRot(yRot, xRot)（:435-439）。
    pub fn set_rot(&mut self, y_rot: f32, x_rot: f32) {
        self.y_rot = y_rot;
        self.y_rot_o = y_rot;
        self.x_rot = x_rot;
        self.x_rot_o = x_rot;
    }

    /// 源 turn(xo, yo)（:441-453）。
    #[allow(clippy::manual_clamp)] // 源为两个独立 if 语句，保持逐行对应
    pub fn turn(&mut self, xo: f32, yo: f32) {
        let x_rot_old = self.x_rot;
        let y_rot_old = self.y_rot;
        self.y_rot += xo * 0.15;
        self.x_rot -= yo * 0.15;
        if self.x_rot < -90.0 {
            self.x_rot = -90.0;
        }
        if self.x_rot > 90.0 {
            self.x_rot = 90.0;
        }
        self.x_rot_o += self.x_rot - x_rot_old;
        self.y_rot_o += self.y_rot - y_rot_old;
    }

    /// 源 interpolateTurn(xo, yo)（:455-461）。
    #[allow(clippy::manual_clamp)] // 同上
    pub fn interpolate_turn(&mut self, xo: f32, yo: f32) {
        self.y_rot += xo * 0.15;
        self.x_rot -= yo * 0.15;
        if self.x_rot < -90.0 {
            self.x_rot = -90.0;
        }
        if self.x_rot > 90.0 {
            self.x_rot = 90.0;
        }
    }

    /// 源 moveRelative(xa, za, speed)（:575-590）。
    pub fn move_relative(&mut self, mut xa: f32, mut za: f32, speed: f32) {
        let mut dist = mth::sqrt(xa * xa + za * za);
        if dist < 0.01 {
            return;
        }
        if dist < 1.0 {
            dist = 1.0;
        }
        dist = speed / dist;
        xa *= dist;
        za *= dist;
        let sin_ = mth::sin(self.y_rot * mth::PI / 180.0);
        let cos_ = mth::cos(self.y_rot * mth::PI / 180.0);
        self.xd += xa * cos_ - za * sin_;
        self.zd += za * cos_ + xa * sin_;
    }

    /// 源 distanceTo(x2, y2, z2)（:615-621）。
    pub fn distance_to(&self, x2: f32, y2: f32, z2: f32) -> f32 {
        let xd = self.x - x2;
        let yd = self.y - y2;
        let zd = self.z - z2;
        mth::sqrt(xd * xd + yd * yd + zd * zd)
    }

    /// 源 distanceToSqr(x2, y2, z2)（:623-629）。
    pub fn distance_to_sqr(&self, x2: f32, y2: f32, z2: f32) -> f32 {
        let xd = self.x - x2;
        let yd = self.y - y2;
        let zd = self.z - z2;
        xd * xd + yd * yd + zd * zd
    }

    /// 源 push(e)（:643-669）——e 的坐标与 pushthrough 传入。
    pub fn push_from(&mut self, ex: f32, ez: f32, e_pushthrough: f32) {
        let mut xa = ex - self.x;
        let mut za = ez - self.z;
        let mut dd = mth::abs_max(xa, za);
        if dd >= 0.01 {
            dd = mth::sqrt(dd);
            xa /= dd;
            za /= dd;
            let mut pow = 1.0 / dd;
            if pow > 1.0 {
                pow = 1.0;
            }
            xa *= pow;
            za *= pow;
            xa *= 0.05;
            za *= 0.05;
            xa *= 1.0 - e_pushthrough;
            za *= 1.0 - e_pushthrough;
            self.push(-xa, 0.0, -za);
        }
    }

    /// 源 push(xa, ya, za)（:671-676）。
    pub fn push(&mut self, xa: f32, ya: f32, za: f32) {
        self.xd += xa;
        self.yd += ya;
        self.zd += za;
    }

    /// 源 markHurt()（:678-681）。
    pub fn mark_hurt(&mut self) {
        self.hurt_marked = true;
    }

    /// 源 hurt(source, damage) 基类（:683-687）：markHurt + false。
    pub fn hurt(&mut self, damage: i32) -> bool {
        let _ = damage;
        self.mark_hurt();
        false
    }

    /// 源 remove()（:424-427）。
    pub fn remove(&mut self) {
        self.removed = true;
    }

    /// 源 isAlive()（:754-757）。
    pub fn is_alive(&self) -> bool {
        !self.removed
    }

    /// 源 isOnFire()（:920-922）。
    pub fn is_on_fire(&self) -> bool {
        self.on_fire > 0
    }

    /// 源 setSize(w, h)（:429-433）。
    pub fn set_size(&mut self, w: f32, h: f32) {
        self.bb_width = w;
        self.bb_height = h;
    }

    /// 源 `Entity::resetPos(bool clearMore)`（Entity.cpp:93-106）：
    /// 当前 y 上逐格上移直到无碰撞方块，随后清零速度并复位 xRot。
    /// `clear_more` 在本函数未使用（源仅在 `Player::resetPos` 使用）。
    pub fn reset_pos<L: crate::collision::CollisionLevel>(&mut self, level: &L, clear_more: bool) {
        let _ = clear_more;
        let mut cubes = Vec::new();
        while self.y > 0.0 {
            self.set_pos(self.x, self.y, self.z);
            cubes.clear();
            crate::collision::get_cubes(level, &self.bb, &mut cubes);
            if cubes.is_empty() {
                break;
            }
            self.y += 1.0;
        }
        self.xd = 0.0;
        self.yd = 0.0;
        self.zd = 0.0;
        self.x_rot = 0.0;
    }

    /// 源 lerpTo(...)（:764-768）。
    pub fn lerp_to(&mut self, x: f32, y: f32, z: f32, y_rot: f32, x_rot: f32) {
        self.set_pos(x, y, z);
        self.set_rot(y_rot, x_rot);
    }

    /// 源 lerpMotion(xd, yd, zd)（:775-780）。
    pub fn lerp_motion(&mut self, xd: f32, yd: f32, zd: f32) {
        self.xd = xd;
        self.yd = yd;
        self.zd = zd;
    }

    /// 源 moveTo(...)（:597-605）。
    pub fn move_to(&mut self, x: f32, y: f32, z: f32, y_rot: f32, x_rot: f32) {
        self.x_old = x;
        self.xo = x;
        self.x = x;
        self.y_old = y;
        self.yo = y + self.height_offset;
        self.y = y;
        self.z_old = z;
        self.zo = z;
        self.z = z;
        self.y_rot = y_rot;
        self.y_rot_o = y_rot;
        self.x_rot = x_rot;
        self.x_rot_o = x_rot;
        self.set_pos(self.x, self.y, self.z);
    }

    /// 源 shouldRenderAtSqrDistance(distance)（:737-742）。
    pub fn should_render_at_sqr_distance(&self, distance: f32) -> bool {
        let size = self.bb.get_size() * 64.0 * self.view_scale;
        distance < size * size
    }

    /// 源 getShadowHeightOffs()（:749-752）。
    pub fn shadow_height_offs(&self) -> f32 {
        self.bb_height / 2.0
    }

    /// 源 getPickRadius()（:770-773）。
    pub fn pick_radius(&self) -> f32 {
        0.1
    }

    /// 源 baseTick()（:468-534）——level 查询经 trait。
    pub fn base_tick(&mut self, level: &mut impl EntityLevel) {
        self.tick_count += 1;
        self.walk_dist_o = self.walk_dist;
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;
        // 源 `baseTick` 的 `xOld = x` 只有一份；Rust 拆成 `xo/yo/zo`（源语义）与
        // `x_old/y_old/z_old`（渲染插值）。两处必须同步，否则相机/实体插值起点陈旧
        // （PORT-CLIENT-139：移动时画面在旧位置与当前位置间插值 → 卡顿）。
        self.x_old = self.x;
        self.y_old = self.y;
        self.z_old = self.z;
        self.x_rot_o = self.x_rot;
        self.y_rot_o = self.y_rot;

        let in_water = level.check_in_water(&self.bb.grow(0.0, -0.4, 0.0));
        if in_water {
            if !self.was_in_water && !self.first_tick {
                level.play_splash();
            }
            self.fall_distance = 0.0;
            self.was_in_water = true;
            self.on_fire = 0;
        } else {
            self.was_in_water = false;
        }

        // 源 :504-518。hurt(NULL, 1) 是虚调用（子类处理伤害）；基座映射为 level 事件。
        if self.on_fire > 0 {
            if self.fire_immune {
                self.on_fire -= 4;
                if self.on_fire < 0 {
                    self.on_fire = 0;
                }
            } else {
                if self.on_fire % 20 == 0 {
                    level.hurt(1);
                }
                self.on_fire -= 1;
            }
        }

        let in_lava = level.check_in_lava(&self.bb.grow(-0.1, -0.4, -0.1));
        if in_lava {
            // 源 lavaHurt()（:801-807）：hurt(NULL, 4) 虚调用 + onFire=30*20；基座映射为 level 事件
            level.hurt(4);
            self.on_fire = LAVA_FIRE_TICKS;
        }

        if self.y < -64.0 {
            self.out_of_world();
        }

        self.first_tick = false;
    }

    /// 源 outOfWorld()（:536-539）。
    pub fn out_of_world(&mut self) {
        self.remove();
    }

    /// 源 lavaHurt()（:801-807）。
    pub fn lava_hurt(&mut self) {
        if !self.fire_immune {
            self.hurt(4);
            self.on_fire = LAVA_FIRE_TICKS;
        }
    }

    /// 源 burn(dmg)（:813-817）。
    pub fn burn(&mut self, dmg: i32) {
        if !self.fire_immune {
            self.hurt(dmg);
        }
    }

    /// 源 checkFallDamage(ya, onGround)（:541-564）。
    pub fn check_fall_damage(&mut self, ya: f32, on_ground: bool) {
        if self.fall_damage_immune {
            return;
        }
        if on_ground {
            if self.fall_distance > 0.0 {
                // 源 :545-557 的 isMob 分支属 Mob 卡
                self.cause_fall_damage(self.fall_distance);
                self.fall_distance = 0.0;
            }
        } else if ya < 0.0 {
            self.fall_distance -= ya;
        }
    }

    /// 源 causeFallDamage(fallDamage2)（:566-568）：基类空实现。
    pub fn cause_fall_damage(&mut self, fall_distance: f32) {
        let _ = fall_distance;
    }

    /// 源 save(entityTag)（:823-832）。
    pub fn save(&self, entity_tag: &mut BTreeMap<String, Tag>) -> bool {
        let id = self.type_id();
        if self.removed || id == 0 {
            return false;
        }
        entity_tag.insert("id".to_string(), Tag::Int(id));
        self.save_without_id(entity_tag);
        true
    }

    /// 源 getEntityTypeId()（子类覆盖；基座以字段表达）。
    pub fn type_id(&self) -> i32 {
        self.entity_type
    }

    /// 源 saveWithoutId(entityTag)（:834-845）：Pos/Motion/Rotation Float ListTag。
    pub fn save_without_id(&self, entity_tag: &mut BTreeMap<String, Tag>) {
        let float_list = |a: f32, b: f32, c: f32| Tag::List {
            element_type: mc_core::nbt::TagType::Float,
            items: vec![Tag::Float(a), Tag::Float(b), Tag::Float(c)],
        };
        entity_tag.insert("Pos".to_string(), float_list(self.x, self.y, self.z));
        entity_tag.insert("Motion".to_string(), float_list(self.xd, self.yd, self.zd));
        entity_tag.insert(
            "Rotation".to_string(),
            Tag::List {
                element_type: mc_core::nbt::TagType::Float,
                items: vec![Tag::Float(self.y_rot), Tag::Float(self.x_rot)],
            },
        );
        entity_tag.insert("FallDistance".to_string(), Tag::Float(self.fall_distance));
        entity_tag.insert("Fire".to_string(), Tag::Short(self.on_fire as i16));
        entity_tag.insert("Air".to_string(), Tag::Short(self.air_supply as i16));
        entity_tag.insert("OnGround".to_string(), Tag::Byte(self.on_ground as i8));
    }

    /// 源 load(entityTag)（:847-893）。
    pub fn load(&mut self, entity_tag: &BTreeMap<String, Tag>) -> bool {
        let empty: Vec<Tag> = Vec::new();
        let pos: Vec<f32> = match entity_tag.get("Pos") {
            Some(Tag::List { items, .. }) => items
                .iter()
                .filter_map(|t| match t {
                    Tag::Float(v) => Some(*v),
                    _ => None,
                })
                .collect(),
            _ => empty
                .iter()
                .filter_map(|t| match t {
                    Tag::Float(v) => Some(*v),
                    _ => None,
                })
                .collect(),
        };
        let motion: Vec<f32> = match entity_tag.get("Motion") {
            Some(Tag::List { items, .. }) => items
                .iter()
                .filter_map(|t| match t {
                    Tag::Float(v) => Some(*v),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let rotation: Vec<f32> = match entity_tag.get("Rotation") {
            Some(Tag::List { items, .. }) => items
                .iter()
                .filter_map(|t| match t {
                    Tag::Float(v) => Some(*v),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        self.set_pos(0.0, 0.0, 0.0);

        self.xd = motion.first().copied().unwrap_or(0.0);
        self.yd = motion.get(1).copied().unwrap_or(0.0);
        self.zd = motion.get(2).copied().unwrap_or(0.0);

        if mth::abs(self.xd) > 10.0 {
            self.xd = 0.0;
        }
        if mth::abs(self.yd) > 10.0 {
            self.yd = 0.0;
        }
        if mth::abs(self.zd) > 10.0 {
            self.zd = 0.0;
        }

        let mut xx = pos.first().copied().unwrap_or(0.0);
        let yy = pos.get(1).copied().unwrap_or(0.0);
        let mut zz = pos.get(2).copied().unwrap_or(0.0);

        let padding = self.bb_width * 0.5 + 0.001;
        xx = mth::clamp(xx, padding, (LEVEL_WIDTH - 1) as f32 - padding);
        zz = mth::clamp(zz, padding, (LEVEL_DEPTH - 1) as f32 - padding);

        self.xo = xx;
        self.x_old = xx;
        self.x = xx;
        self.yo = yy;
        self.y_old = yy;
        self.y = yy;
        self.zo = zz;
        self.z_old = zz;
        self.z = zz;

        self.y_rot = rotation.first().copied().unwrap_or(0.0) % 360.0;
        self.y_rot_o = self.y_rot;
        self.x_rot = rotation.get(1).copied().unwrap_or(0.0) % 360.0;
        self.x_rot_o = self.x_rot;

        if let Some(Tag::Float(v)) = entity_tag.get("FallDistance") {
            self.fall_distance = *v;
        }
        if let Some(Tag::Short(v)) = entity_tag.get("Fire") {
            self.on_fire = *v as i32;
        }
        if let Some(Tag::Short(v)) = entity_tag.get("Air") {
            self.air_supply = *v as i32;
        }
        if let Some(Tag::Byte(v)) = entity_tag.get("OnGround") {
            self.on_ground = *v != 0;
        }

        self.set_pos(self.x, self.y, self.z);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PORT-CLIENT-139：`base_tick` 必须把插值旧值更新为 tick 前位置（源 `xOld = x`）。
    #[test]
    fn base_tick_records_previous_position_for_interpolation() {
        let counter = EntityIdCounter::new();
        let mut e = Entity::new(&counter);
        e.set_pos(8.5, 70.0, 8.5);
        e.base_tick(&mut crate::travel_support::WorldEntityLevel::default());
        assert_eq!((e.x_old, e.y_old, e.z_old), (8.5, 70.0, 8.5));
        assert_eq!((e.xo, e.yo, e.zo), (8.5, 70.0, 8.5));
        // 移动后、下一 tick 前：旧值仍为移动前位置（渲染插值起点）。
        e.set_pos(9.5, 70.0, 8.5);
        assert_eq!(e.x_old, 8.5);
        e.base_tick(&mut crate::travel_support::WorldEntityLevel::default());
        assert_eq!((e.x_old, e.x), (9.5, 9.5));
    }
}
