//! Mob travel 摩擦移动与 aiStep 骨架（PORT-WORLD-035）。
//!
//! 源 world/entity/Mob.cpp:558-757：travel 三分支（水/岩浆/地面摩擦与重力）、
//! aiStep 骨架（isImmobile/jumping/输入衰减/速度包装）。move 碰撞几何复用
//! entity_move.rs（022/023）。

use super::Mob;
use crate::entity_move::EntityState;
use crate::phys::AABB;

/// 源 travel 地面默认摩擦：0.6 * 0.91（Mob.cpp:586-588 的 0.91 基线与 onGround 0.6）。
pub const GROUND_FRICTION: f32 = 0.6 * 0.91;
/// 源空气摩擦（Mob.cpp:586/598 的 0.91）。
pub const AIR_FRICTION: f32 = 0.91;
/// 源 travel 水分支衰减（Mob.cpp:565-567）。
pub const WATER_DRAG: f32 = 0.80;
/// 源 travel 岩浆分支衰减（Mob.cpp:577-579）。
pub const LAVA_DRAG: f32 = 0.50;
/// 源地面重力（Mob.cpp:620-621）：yd -= 0.08; yd *= 0.98。
pub const GRAVITY: f32 = 0.08;
pub const GRAVITY_DRAG: f32 = 0.98;
/// 源 jumpFromGround（Mob.cpp:846）。
pub const JUMP_POWER: f32 = 0.42;

/// Level 查询钩子（travel 的环境检测）。
pub trait TravelLevel {
    /// 源 isInWater()。
    fn check_in_water(&self, bb: &AABB) -> bool;
    /// 源 isInLava()。
    fn check_in_lava(&self, bb: &AABB) -> bool;
    /// 源 onLadder()：脚下或头顶是 ladder（tile id 65）。
    fn on_ladder(&self, x: f32, y0: f32, z: f32) -> bool;
    /// 源 isFree(xa, ya, za)（isFree 检测）。
    fn is_free(&self, bb: &AABB, xa: f32, ya: f32, za: f32) -> bool;
    /// 源脚下 tile 的 friction（Mob.cpp:589-592）；空气/无 tile 返回 None。
    fn ground_tile_friction(&self, x: f32, y0: f32, z: f32) -> Option<f32>;
    /// 源 move() 的几何求解（委托 entity_move；返回水平碰撞）。
    fn move_entity(
        &mut self,
        state: &mut EntityState,
        xa: f32,
        ya: f32,
        za: f32,
    ) -> crate::entity_move::MoveResult;
}

/// 源 friction2 公式（Mob.cpp:595）：
/// (0.6²·0.91²·0.6·0.91) / (friction³)。
pub fn ground_friction2(friction: f32) -> f32 {
    (0.6 * 0.6 * 0.91 * 0.91 * 0.6 * 0.91) / (friction * friction * friction)
}

/// Mob 字段的 EntityState 视图（entity_move 输入）。
fn entity_state(m: &Mob) -> EntityState {
    EntityState {
        bb: m.entity.bb,
        x: m.entity.x,
        y: m.entity.y,
        z: m.entity.z,
        height_offset: m.entity.height_offset,
        y_slide_offset: m.entity.y_slide_offset,
        foot_size: m.entity.foot_size,
        slide: m.entity.slide,
        no_physics: m.entity.no_physics,
        is_stuck_in_web: m.entity.is_stuck_in_web,
        on_ground: m.entity.on_ground,
    }
}

/// EntityState 写回 Mob。
fn apply_state(m: &mut Mob, s: &EntityState, result: &crate::entity_move::MoveResult) {
    m.entity.bb = s.bb;
    m.entity.x = s.x;
    m.entity.y = s.y;
    m.entity.z = s.z;
    m.entity.y_slide_offset = s.y_slide_offset;
    m.entity.on_ground = s.on_ground;
    m.entity.is_stuck_in_web = s.is_stuck_in_web;
    m.entity.horizontal_collision = result.horizontal_collision;
    m.entity.vertical_collision = result.vertical_collision;
    m.entity.collision = result.collision;
    if result.clear_xd {
        m.entity.xd = 0.0;
    }
    if result.clear_yd {
        m.entity.yd = 0.0;
    }
    if result.clear_zd {
        m.entity.zd = 0.0;
    }
}

impl Mob {
    /// 源 travel(xa, ya)（:558-626）。
    pub fn travel(&mut self, level: &mut impl TravelLevel, xa: f32, ya: f32) {
        let bb = self.entity.bb;
        if level.check_in_water(&bb) {
            // 源 :560-572
            let yo = self.entity.y;
            self.entity.move_relative(xa, ya, 0.02);
            let mut state = entity_state(self);
            let result =
                level.move_entity(&mut state, self.entity.xd, self.entity.yd, self.entity.zd);
            apply_state(self, &state, &result);
            self.entity.xd *= WATER_DRAG;
            self.entity.yd *= WATER_DRAG;
            self.entity.zd *= WATER_DRAG;
            self.entity.yd -= 0.02;
            if result.horizontal_collision
                && level.is_free(
                    &self.entity.bb,
                    self.entity.xd,
                    self.entity.yd + 0.6 - self.entity.y + yo,
                    self.entity.zd,
                )
            {
                self.entity.yd = 0.3;
            }
        } else if level.check_in_lava(&bb) {
            // 源 :573-584
            let yo = self.entity.y;
            self.entity.move_relative(xa, ya, 0.02);
            let mut state = entity_state(self);
            let result =
                level.move_entity(&mut state, self.entity.xd, self.entity.yd, self.entity.zd);
            apply_state(self, &state, &result);
            self.entity.xd *= LAVA_DRAG;
            self.entity.yd *= LAVA_DRAG;
            self.entity.zd *= LAVA_DRAG;
            self.entity.yd -= 0.02;
            if result.horizontal_collision
                && level.is_free(
                    &self.entity.bb,
                    self.entity.xd,
                    self.entity.yd + 0.6 - self.entity.y + yo,
                    self.entity.zd,
                )
            {
                self.entity.yd = 0.3;
            }
        } else {
            // 源 :585-624
            let mut friction = AIR_FRICTION;
            if self.entity.on_ground {
                friction = GROUND_FRICTION;
                if let Some(tile_friction) = level.ground_tile_friction(
                    self.entity.x,
                    self.entity.bb.y0 - 0.5,
                    self.entity.z,
                ) {
                    friction = tile_friction * 0.91;
                }
            }

            let friction2 = ground_friction2(friction);
            let speed = if self.entity.on_ground {
                self.walking_speed * friction2
            } else {
                self.flying_speed
            };
            self.entity.move_relative(xa, ya, speed);

            // 源 :598-605 friction 重取
            let mut friction2_use = AIR_FRICTION;
            if self.entity.on_ground {
                friction2_use = GROUND_FRICTION;
                if let Some(tile_friction) = level.ground_tile_friction(
                    self.entity.x,
                    self.entity.bb.y0 - 0.5,
                    self.entity.z,
                ) {
                    friction2_use = tile_friction * 0.91;
                }
            }

            // 源 :606-611 梯子
            let on_ladder = level.on_ladder(self.entity.x, self.entity.bb.y0, self.entity.z);
            if on_ladder {
                self.entity.fall_distance = 0.0;
                if self.entity.yd < -0.15 {
                    self.entity.yd = -0.15;
                }
                if self.is_sneaking_flag() && self.entity.yd < 0.0 {
                    self.entity.yd = 0.0;
                }
            }

            let mut state = entity_state(self);
            let result =
                level.move_entity(&mut state, self.entity.xd, self.entity.yd, self.entity.zd);
            apply_state(self, &state, &result);

            // 源 :616-618
            if result.horizontal_collision && on_ladder {
                self.entity.yd = 0.2;
            }

            self.entity.yd -= GRAVITY;
            self.entity.yd *= GRAVITY_DRAG;
            self.entity.xd *= friction2_use;
            self.entity.zd *= friction2_use;
        }
    }

    /// 源 isSneaking() 的 Mob 覆写（:1101-1103 经 sharedFlag；基座以字段简化）。
    pub fn is_sneaking_flag(&self) -> bool {
        self.sneaking
    }

    /// 源 setSneaking(value)（:1109-1111）。
    pub fn set_sneaking_flag(&mut self, v: bool) {
        self.sneaking = v;
    }

    /// 源 aiStep() 骨架（:688-737 的 headless 部分）。jumping 环境经 level。
    pub fn ai_step(&mut self, level: &mut impl TravelLevel) {
        // 源 :693-711
        if self.is_immobile() {
            self.jumping = false;
            self.xxa = 0.0;
            self.yya = 0.0;
            self.y_rot_a = 0.0;
        } else {
            // 源 :714-715 inWater/inLava 检测
            let in_water = level.check_in_water(&self.entity.bb);
            let in_lava = level.check_in_lava(&self.entity.bb);

            // 源 :717-725 jumping
            if self.jumping {
                if in_water || in_lava {
                    self.entity.yd += 0.04;
                } else if self.entity.on_ground {
                    self.jump_from_ground();
                }
            }

            // 源 :727-729 输入衰减
            self.xxa *= 0.98;
            self.yya *= 0.98;
            self.y_rot_a *= 0.9;
        }

        // 源 :731-737 速度包装 + travel
        let normal_speed = self.walking_speed;
        let normal_flying = self.flying_speed;
        self.walking_speed *= self.walking_speed_modifier();
        self.flying_speed *= self.walking_speed_modifier();
        let (xa, ya) = (self.xxa, self.yya);
        self.travel(level, xa, ya);
        self.walking_speed = normal_speed;
        self.flying_speed = normal_flying;
    }

    /// 源 setYya(yya)（:1023-1026）。
    pub fn set_yya(&mut self, yya: f32) {
        self.yya = yya;
    }

    /// 源 setSpeed(speed)（:1032-1035）。
    pub fn set_ai_speed(&mut self, speed: f32) {
        self.yya = speed;
        self.ai_speed = speed;
    }

    /// 源 setJumping(jump)（:1037-1039）。
    pub fn set_jumping(&mut self, jump: bool) {
        self.jumping = jump;
    }
}

/// 源 aiStep 输入字段集合的占位（xxa/yya/yRotA）。
#[derive(Debug, Clone, Copy, Default)]
pub struct AiInputs;
