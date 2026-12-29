//! Mob 动画与视觉向量（PORT-WORLD-034）。
//!
//! 源 world/entity/Mob.cpp 的动画段：tick 动画（animStep/yBodyRot/behind）、rotlerp、
//! lookAt、updateWalkAnim、swing 系、getPos/getViewVector、checkDespawn、
//! getDamageAfterArmorAbsorb（dmgSpill）、jumpFromGround、outOfWorld 覆写。

use super::{Mob, SWING_DURATION};
use crate::entity::TOTAL_AIR_SUPPLY;
use mc_core::mth;
use mc_core::random::Random;

impl Mob {
    /// 源 rotlerp(a, b, max)（Mob.cpp:890-904）：diff 归一 ±180 后钳 ±max。
    pub fn rotlerp(a: f32, b: f32, max: f32) -> f32 {
        let mut diff = b - a;
        while diff < -180.0 {
            diff += 360.0;
        }
        while diff >= 180.0 {
            diff -= 360.0;
        }
        if diff > max {
            diff = max;
        }
        if diff < -max {
            diff = -max;
        }
        a + diff
    }

    /// 源 lookAt(e, yMax, xMax)（:859-878）。目标坐标与 bb 上下沿传入。
    pub fn look_at(&mut self, ex: f32, ez: f32, ey0: f32, ey1: f32, y_max: f32, x_max: f32) {
        let xd = ex - self.entity.x;
        let zd = ez - self.entity.z;
        let yd = (ey0 + ey1) / 2.0 - (self.entity.y + self.head_height());
        let sd = mth::sqrt(xd * xd + zd * zd);
        let y_rot_d = (mth::atan2(zd, xd) * 180.0 / mth::PI) - 90.0;
        let x_rot_d = mth::atan2(yd, sd) * 180.0 / mth::PI;
        self.entity.x_rot = -Self::rotlerp(self.entity.x_rot, x_rot_d, x_max);
        self.entity.y_rot = Self::rotlerp(self.entity.y_rot, y_rot_d, y_max);
    }

    /// 源 updateWalkAnim()（:628-637）。
    pub fn update_walk_anim(&mut self) {
        self.walk_anim_speed_o = self.walk_anim_speed;
        let xxd = self.entity.x - self.entity.xo;
        let zzd = self.entity.z - self.entity.zo;
        let mut wst = mth::sqrt(xxd * xxd + zzd * zzd) * 4.0;
        if wst > 1.0 {
            wst = 1.0;
        }
        self.walk_anim_speed += (wst - self.walk_anim_speed) * 0.4;
        self.walk_anim_pos += self.walk_anim_speed;
    }

    /// 源 swing()（:1094-1099）。
    pub fn swing(&mut self) {
        if !self.swinging || self.swing_time >= 3 || self.swing_time < 0 {
            self.swing_time = -1;
            self.swinging = true;
        }
    }

    /// 源 updateAttackAnim()（:1080-1092）。
    pub fn update_attack_anim(&mut self) {
        if self.swinging {
            self.swing_time += 1;
            if self.swing_time >= SWING_DURATION {
                self.swing_time = 0;
                self.swinging = false;
            }
        } else {
            self.swing_time = 0;
        }
        self.attack_anim = self.swing_time as f32 / SWING_DURATION as f32;
    }

    /// 源 getAttackAnim(a)（:923-928）。
    pub fn attack_anim_at(&self, a: f32) -> f32 {
        let mut diff = self.attack_anim - self.o_attack_anim;
        if diff < 0.0 {
            diff += 1.0;
        }
        self.o_attack_anim + diff * a
    }

    /// 源 tick 的动画段（:270-376 的 arrowCount/lSteps/animStep/yBodyRot 部分）。
    /// aiStep/travel/push 属 035 卡。
    pub fn tick_anim(
        &mut self,
        l_target: Option<(f32, f32, f32, f32, f32, i32)>, // (lx, ly, lz, lyr, lxr, lSteps)
        has_attack_anim: bool,
    ) {
        // 源 :274-282 arrowCount 衰减
        if self.arrow_count > 0 {
            if self.remove_arrow_time <= 0 {
                self.remove_arrow_time = 20 * 3;
            }
            self.remove_arrow_time -= 1;
            if self.remove_arrow_time <= 0 {
                self.arrow_count -= 1;
            }
        }

        // 源 :284-301 lSteps 插值
        if let Some((lx, ly, lz, lyr, lxr, l_steps)) = l_target {
            if l_steps > 0 {
                let xt = self.entity.x + (lx - self.entity.x) / l_steps as f32;
                let yt = self.entity.y + (ly - self.entity.y) / l_steps as f32;
                let zt = self.entity.z + (lz - self.entity.z) / l_steps as f32;
                let mut yrd = lyr - self.entity.y_rot;
                while yrd < -180.0 {
                    yrd += 360.0;
                }
                while yrd >= 180.0 {
                    yrd -= 360.0;
                }
                self.entity.y_rot += yrd / l_steps as f32;
                self.entity.x_rot += (lxr - self.entity.x_rot) / l_steps as f32;
                let _l_steps = l_steps - 1;
                self.entity.set_pos(xt, yt, zt);
                self.entity.set_rot(self.entity.y_rot, self.entity.x_rot);
                // lSteps-- 由调用方维护（字段在 035 完整化）
            }
        }

        // 源 :307-375 动画主体
        let xd = self.entity.x - self.entity.xo;
        let zd = self.entity.z - self.entity.zo;
        let side_dist = mth::sqrt(xd * xd + zd * zd);

        let mut y_body_rot_t = self.y_body_rot;
        let mut walk_speed = 0.0f32;
        let mut t_run = 0.0f32;
        if side_dist <= 0.05 {
            // 静止
        } else {
            t_run = 1.0;
            walk_speed = side_dist * 3.0;
            y_body_rot_t = mth::atan2(zd, xd) * mth::RADDEG - 90.0;
        }
        if has_attack_anim {
            y_body_rot_t = self.entity.y_rot;
        }
        if !self.entity.on_ground {
            t_run = 0.0;
        }
        let _ = t_run;
        // run 字段属速度平滑（源 :330 run += (tRun - run) * 0.3）——run 字段在 Mob 未建，跳过

        // 源 :338-343 yBodyRot 收敛
        let mut y_body_rot_d = y_body_rot_t - self.y_body_rot;
        while y_body_rot_d < -180.0 {
            y_body_rot_d += 360.0;
        }
        while y_body_rot_d >= 180.0 {
            y_body_rot_d -= 360.0;
        }
        self.y_body_rot += y_body_rot_d * 0.3;

        // 源 :345-356 headDiff 钳与 behind
        let mut head_diff = self.entity.y_rot - self.y_body_rot;
        while head_diff < -180.0 {
            head_diff += 360.0;
        }
        while head_diff >= 180.0 {
            head_diff -= 360.0;
        }
        let behind = head_diff < -90.0 || head_diff >= 90.0;
        #[allow(clippy::manual_clamp)] // 源为两个独立 if 语句
        if head_diff < -75.0 {
            head_diff = -75.0;
        }
        if head_diff >= 75.0 {
            head_diff = 75.0;
        }
        self.y_body_rot = self.entity.y_rot - head_diff;
        if head_diff * head_diff > 50.0 * 50.0 {
            self.y_body_rot += head_diff * 0.2;
        }
        let mut walk_speed_final = walk_speed;
        if behind {
            walk_speed_final *= -1.0;
        }

        // 源 :361-374 rotO ±180 归一
        while self.entity.y_rot - self.entity.y_rot_o < -180.0 {
            self.entity.y_rot_o -= 360.0;
        }
        while self.entity.y_rot - self.entity.y_rot_o >= 180.0 {
            self.entity.y_rot_o += 360.0;
        }
        while self.y_body_rot - self.y_body_rot_o < -180.0 {
            self.y_body_rot_o -= 360.0;
        }
        while self.y_body_rot - self.y_body_rot_o >= 180.0 {
            self.y_body_rot_o += 360.0;
        }
        while self.entity.x_rot - self.entity.x_rot_o < -180.0 {
            self.entity.x_rot_o -= 360.0;
        }
        while self.entity.x_rot - self.entity.x_rot_o >= 180.0 {
            self.entity.x_rot_o += 360.0;
        }

        // 源 :375 animStep += walkSpeed
        self.anim_step += walk_speed_final;
    }

    /// 源 getPos(a)（:930-940）。返回 (x, y, z)。
    pub fn pos_at(&self, a: f32) -> (f32, f32, f32) {
        if a == 1.0 {
            return (self.entity.x, self.entity.y, self.entity.z);
        }
        (
            self.entity.xo + (self.entity.x - self.entity.xo) * a,
            self.entity.yo + (self.entity.y - self.entity.yo) * a,
            self.entity.zo + (self.entity.z - self.entity.zo) * a,
        )
    }

    /// 源 getViewVector(a)（:947-966）。返回 Vec3 分量 (x, y, z)。
    pub fn view_vector(&self, a: f32) -> (f32, f32, f32) {
        let (x_rot, y_rot) = if a == 1.0 {
            (self.entity.x_rot, self.entity.y_rot)
        } else {
            (
                self.entity.x_rot_o + (self.entity.x_rot - self.entity.x_rot_o) * a,
                self.entity.y_rot_o + (self.entity.y_rot - self.entity.y_rot_o) * a,
            )
        };
        let y_cos = mth::cos(-y_rot * mth::DEGRAD - mth::PI);
        let y_sin = mth::sin(-y_rot * mth::DEGRAD - mth::PI);
        let x_cos = -mth::cos(-x_rot * mth::DEGRAD);
        let x_sin = mth::sin(-x_rot * mth::DEGRAD);
        (y_sin * x_cos, x_sin, y_cos * x_cos)
    }

    /// 源 getLookAngle()（:942-945）= getViewVector(1)。
    pub fn look_angle(&self) -> (f32, f32, f32) {
        self.view_vector(1.0)
    }

    /// 源 jumpFromGround()（:844-847）。
    pub fn jump_from_ground(&mut self) {
        self.entity.yd = 0.42;
    }

    /// 源 outOfWorld() 覆写（:915-921）。
    pub fn out_of_world_mob(&mut self, level: &mut impl super::MobLevel) {
        let old_health = self.health;
        // 源 `outOfWorld` → `hurt(NULL, 4)` 使用 `Mob::random` 成员
        let mut rng = std::mem::replace(&mut self.random, Random::new(0));
        self.hurt_base(4, None, level, &mut rng);
        self.random = rng;
        if self.health >= old_health {
            self.actually_hurt(4);
        }
    }

    /// 源 getDamageAfterArmorAbsorb(damage) 覆写（:1116-1123）：25-armorValue + dmgSpill。
    pub fn damage_after_armor_absorb_full(&mut self, damage: i32, armor_value: i32) -> i32 {
        let absorb = 25 - armor_value;
        let v = damage * absorb + self.dmg_spill;
        // hurtArmor(damage) 基类空
        let damage = v / 25;
        self.dmg_spill = v % 25;
        damage
    }

    /// 源 checkDespawn(nearestBlocking)（:1049-1067）。
    pub fn check_despawn(&mut self, nearest: Option<(f32, f32, f32)>, random: &mut Random) {
        if let Some((px, py, pz)) = nearest {
            let remove_if_far = true; // removeWhenFarAway() 基类 true
            let xd = px - self.entity.x;
            let yd = py - self.entity.y;
            let zd = pz - self.entity.z;
            let sd = xd * xd + yd * yd + zd * zd;
            if remove_if_far && sd > 96.0 * 96.0 {
                self.entity.remove();
            }
            if self.no_action_time > 30 * 20
                && random.next_int_bounded(800) == 0
                && remove_if_far
                && sd > 32.0 * 32.0
            {
                self.entity.remove();
            } else {
                self.no_action_time = 0;
            }
        }
    }

    /// 源 getMaxHeadXRot()（:854-857）。
    pub fn max_head_x_rot(&self) -> i32 {
        10
    }

    /// 源 getMaxSpawnClusterSize()（:974-977）。
    pub fn max_spawn_cluster_size(&self) -> i32 {
        4
    }

    /// 源 isImmobile()（:839-842）。
    pub fn is_immobile(&self) -> bool {
        self.health <= 0
    }

    /// 源 removeWhenFarAway()（:849-852）基类 true。
    pub fn remove_when_far_away(&self) -> bool {
        true
    }

    /// 源 getTotalAirSupply 常量重导出（占位避免 unused）。
    pub fn air_supply_default(&self) -> i32 {
        TOTAL_AIR_SUPPLY
    }
}
