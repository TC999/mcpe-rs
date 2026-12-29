//! Mob 基座战斗核心（PORT-WORLD-033）。
//!
//! 源 world/entity/Mob.h/.cpp：health/hurt 完整链（无敌帧/lastHurt/knockback）/heal/die/
//! causeFallDamage/baseTick 扩展/NBT。动画（yBodyRot/animStep）、travel、AI、网络 sent
//! 系列属 034 卡与客户端层；SynchedEntityData 以占位表达。

use super::synched::{DataValue, SynchedEntityData};
use super::{Entity, EntityIdCounter, EntityLevel, TOTAL_AIR_SUPPLY};
use mc_core::mth;
use mc_core::nbt::Tag;
use mc_core::random::Random;
use std::collections::BTreeMap;

/// 源 Mob::ATTACK_DURATION（Mob.h:27）。
pub const ATTACK_DURATION: i32 = 5;
/// 源 Mob::SWING_DURATION（Mob.h:28）。
pub const SWING_DURATION: i32 = 8;
/// 源 invulnerableDuration（Mob.cpp:29）。
pub const INVULNERABLE_DURATION: i32 = 20;
/// 源 getMaxHealth() 基类（Mob.h:81）。
pub const BASE_MAX_HEALTH: i32 = 10;
/// 源 getAmbientSoundInterval()（:135-138）：8 * TicksPerSecond。
pub const AMBIENT_SOUND_INTERVAL: i32 = 8 * 20;
/// 源 deathTime 移除阈值（:190）：> TicksPerSecond。
pub const DEATH_TIME_REMOVE: i32 = 20;

/// 源 SharedFlagsInformation::DATA_SHARED_FLAGS_ID（Mob.cpp:70）。
pub const DATA_SHARED_FLAGS_ID: i32 = 0;
/// 源 SharedFlagsInformation::FLAG_USINGITEM（SharedFlags.h:11）。
pub const FLAG_USINGITEM: i32 = 4;
/// 源 DATA_AIR_SUPPLY_ID（Entity.h:222）。
pub const DATA_AIR_SUPPLY_ID: i32 = 1;

#[path = "anim.rs"]
pub mod anim;

#[path = "travel.rs"]
pub mod travel;

#[path = "kinds.rs"]
pub mod kinds;

#[path = "ai.rs"]
pub mod ai;

#[path = "path_navigation.rs"]
pub mod path_navigation;

#[path = "player.rs"]
pub mod player;

/// 源 `EntityEvent`（EntityEvent.h:8-20）。
pub mod entity_event {
    pub const JUMP: i32 = 1;
    pub const HURT: i32 = 2;
    pub const DEATH: i32 = 3;
    pub const START_ATTACKING: i32 = 4;
    pub const STOP_ATTACKING: i32 = 5;
    pub const TAMING_FAILED: i32 = 6;
    pub const TAMING_SUCCEEDED: i32 = 7;
    pub const SHAKE_WETNESS: i32 = 8;
    pub const USE_ITEM_COMPLETE: i32 = 9;
    pub const EAT_GRASS: i32 = 10;
}

/// 死亡掉落/击杀分/实体生成钩子（源 dropDeathLoot/spawnAtLocation/awardKillScore）。
pub trait MobLevel {
    /// 源 `Entity::spawnAtLocation(resource, count, yOffs)`（Entity.cpp:899-917）：
    /// 在实体自身坐标 `(x, y + yOffs, z)` 生成 `ItemEntity`（`throwTime = 10`）。
    /// Rust 由调用方传入实体坐标（源 `Entity` 的 `this->x/y/z`）。
    fn spawn_at_location(&mut self, x: f32, y: f32, z: f32, item_id: i32, count: i32, aux: i32);
    /// 源 awardKillScore(victim, score)。
    fn award_kill_score(&mut self, victim_id: i32, score: i32);
    /// 源 `Level::broadcastEntityEvent(Entity* e, char event)`（HURT/DEATH 事件）。
    /// `entity_id` 为事件所属实体（源 `this`；爆炸等多实体场景下每个实体各自广播）。
    fn broadcast_entity_event(&mut self, entity_id: i32, event: i32);
    /// 源 level->playSound(this, name, volume, pitch)。
    fn play_sound(&mut self, name: &str);
    /// 源 level->isClientSide。
    fn is_client_side(&self) -> bool;
}

/// 无 Level 空实现。
#[derive(Debug, Default, Clone, Copy)]
pub struct NoMobLevel;
impl MobLevel for NoMobLevel {
    fn spawn_at_location(
        &mut self,
        _x: f32,
        _y: f32,
        _z: f32,
        _item_id: i32,
        _count: i32,
        _aux: i32,
    ) {
    }
    fn award_kill_score(&mut self, _victim_id: i32, _score: i32) {}
    fn broadcast_entity_event(&mut self, _entity_id: i32, _event: i32) {}
    fn play_sound(&mut self, _name: &str) {}
    fn is_client_side(&self) -> bool {
        false
    }
}

/// 源客户端 `level->isClientSide == true` 的最小 `MobLevel` 适配（PORT-NET-070）。
///
/// 源客户端的 `level->playSound` 会触发本地声音监听者，`broadcastEntityEvent` 等仅服务端发送；
/// headless 网络层未接音频/广播出口 → 全部空实现（差异登记，与既有 `NoMobLevel` 子集互补）。
#[derive(Debug, Default, Clone, Copy)]
pub struct ClientSideMobLevel;
impl MobLevel for ClientSideMobLevel {
    fn spawn_at_location(
        &mut self,
        _x: f32,
        _y: f32,
        _z: f32,
        _item_id: i32,
        _count: i32,
        _aux: i32,
    ) {
    }
    fn award_kill_score(&mut self, _victim_id: i32, _score: i32) {}
    fn broadcast_entity_event(&mut self, _entity_id: i32, _event: i32) {}
    fn play_sound(&mut self, _name: &str) {}
    fn is_client_side(&self) -> bool {
        true
    }
}

/// 源 Mob 战斗核心字段（组合 Entity；渲染/网络/AI 字段属 034 卡与客户端层）。
#[derive(Debug, Clone)]
pub struct Mob {
    pub entity: Entity,
    /// 源 `Mob.h:204` 的 `SynchedEntityData entityData`（`Mob.cpp:70-71` define 两项）。
    pub entity_data: SynchedEntityData,
    /// 源 Mob::random（实体级 MT19937 状态）。
    pub random: Random,
    pub invulnerable_duration: i32,
    pub health: i32,
    pub last_health: i32,
    pub hurt_time: i32,
    pub hurt_duration: i32,
    pub hurt_dir: f32,
    pub death_time: i32,
    pub attack_time: i32,
    pub invulnerable_time: i32,
    pub last_hurt: i32,
    pub dmg_spill: i32,
    pub bypass_armor: bool,
    pub no_action_time: i32,
    pub death_score: i32,
    pub walking_speed: f32,
    pub run_speed: f32,
    pub flying_speed: f32,
    // ---- AI 输入字段（PORT-WORLD-035，源 Mob.h:208/234/246）----
    pub xxa: f32,
    pub yya: f32,
    pub y_rot_a: f32,
    pub jumping: bool,
    pub sneaking: bool,
    pub ai_speed: f32,
    pub default_look_angle: f32,
    // ---- 子类字段（PORT-WORLD-039，源 Monster.h:51-54/PathfinderMob.h:54-56）----
    pub attack_damage: i32,
    pub fire_check_tick: i32,
    pub flee_time: i32,
    pub attack_target_id: i32,
    pub last_hurt_by_mob_id: i32,
    pub in_love: i32,
    // ---- 动画字段（PORT-WORLD-034，源 Mob.h:163-246 的动画/攻击子集）----
    pub arrow_count: i32,
    pub remove_arrow_time: i32,
    pub walk_anim_speed_o: f32,
    pub walk_anim_speed: f32,
    pub walk_anim_pos: f32,
    pub anim_step: f32,
    pub y_body_rot: f32,
    pub y_body_rot_o: f32,
    pub o_attack_anim: f32,
    pub attack_anim: f32,
    pub swinging: bool,
    pub swing_time: i32,
    pub look_time: i32,
    pub fall_time: f32,
    pub tilt: f32,
    pub o_tilt: f32,
    /// 源 `Mob.h:191` 的 `Vec3 aimDirection`（PORT-NET-079）：使用物品/投掷方向。
    pub aim_direction: (f32, f32, f32),
}

impl Mob {
    /// 源构造（Mob.cpp:27-85）。随机 yRot 初始化经注入 random。
    pub fn new(counter: &EntityIdCounter, random: &mut Random) -> Self {
        // 源 Mob.cpp:70-71：共享标志（Byte 0）+ 空气供给（Short TOTAL_AIR_SUPPLY）。
        let mut entity_data = SynchedEntityData::new();
        entity_data.define(DATA_SHARED_FLAGS_ID, DataValue::Byte(0));
        entity_data.define(
            DATA_AIR_SUPPLY_ID,
            DataValue::Short(TOTAL_AIR_SUPPLY as i16),
        );
        let mut mob = Mob {
            entity: Entity::new(counter),
            entity_data,
            random: random.clone(),
            invulnerable_duration: INVULNERABLE_DURATION,
            health: BASE_MAX_HEALTH,
            last_health: 20,
            hurt_time: 0,
            hurt_duration: 0,
            hurt_dir: 0.0,
            death_time: 0,
            attack_time: 0,
            invulnerable_time: 0,
            last_hurt: 0,
            dmg_spill: 0,
            bypass_armor: false,
            no_action_time: 0,
            death_score: 0,
            walking_speed: 0.1,
            run_speed: 0.7,
            flying_speed: 0.02,
            xxa: 0.0,
            yya: 0.0,
            y_rot_a: 0.0,
            jumping: false,
            sneaking: false,
            ai_speed: 0.0,
            default_look_angle: 0.0,
            attack_damage: 2,
            fire_check_tick: 0,
            flee_time: 0,
            attack_target_id: 0,
            last_hurt_by_mob_id: 0,
            in_love: 0,
            arrow_count: 0,
            remove_arrow_time: 0,
            walk_anim_speed_o: 0.0,
            walk_anim_speed: 0.0,
            walk_anim_pos: 0.0,
            anim_step: 0.0,
            y_body_rot: 0.0,
            y_body_rot_o: 0.0,
            o_attack_anim: 0.0,
            attack_anim: 0.0,
            swinging: false,
            swing_time: 0,
            look_time: 0,
            fall_time: 0.0,
            tilt: 0.0,
            o_tilt: 0.0,
            aim_direction: (0.0, 0.0, 0.0),
        };
        // 源 :76 blocksBuilding = true
        mob.entity.blocks_building = true;
        // 源 :74 health = getMaxHealth()
        mob.health = mob.max_health();
        // 源 :84 footSize = 0.5
        mob.entity.foot_size = 0.5;
        // 源 :82 yRot = random * PI * 2
        mob.entity.y_rot = random.next_float() * mth::PI * 2.0;
        mob.init();
        mob
    }

    /// 源 _init()（:519-539）。
    pub fn init(&mut self) {
        self.death_time = 0;
        self.attack_time = 0;
        self.hurt_duration = 0;
        self.hurt_time = 0;
        self.hurt_dir = 0.0;
        self.no_action_time = 0;
        self.xxa = 0.0;
        self.yya = 0.0;
        self.y_rot_a = 0.0;
        self.last_hurt = 0;
        self.health = 10;
        self.last_health = 20;
    }

    /// 源 reset()（:514-517）。
    pub fn reset(&mut self) {
        self.entity.reset();
        self.init();
    }

    /// 源 getMaxHealth() 基类（Mob.h:81）。
    pub fn max_health(&self) -> i32 {
        BASE_MAX_HEALTH
    }

    /// 源 getWalkingSpeedModifier()（:91-101）。
    pub fn walking_speed_modifier(&self) -> f32 {
        0.7
    }

    /// 源 getHeadHeight()（:123-126）：bbHeight * 0.85。
    pub fn head_height(&self) -> f32 {
        self.entity.bb_height * 0.85
    }

    /// 源 getAmbientSoundInterval()（:135-138）。
    pub fn ambient_sound_interval(&self) -> i32 {
        AMBIENT_SOUND_INTERVAL
    }

    /// 源 getHurtSound()（Mob.cpp:461-464；子类覆写见 `KindBehavior.hurt_sound`）。
    pub fn hurt_sound(&self) -> &'static str {
        kinds::behavior_for(self.entity.entity_type)
            .map(|b| b.hurt_sound)
            .unwrap_or("random.hurt")
    }

    /// 源 getDeathSound()（Mob.cpp:466-469）。
    pub fn death_sound(&self) -> &'static str {
        kinds::behavior_for(self.entity.entity_type)
            .map(|b| b.death_sound)
            .unwrap_or("random.hurt")
    }

    /// 源 isAlive()（:678-681）：!removed && health > 0。
    pub fn is_alive(&self) -> bool {
        !self.entity.removed && self.health > 0
    }

    /// 源 isPickable()/isPushable()（:113-121）：!removed。
    pub fn is_pickable(&self) -> bool {
        !self.entity.removed
    }

    pub fn is_pushable(&self) -> bool {
        !self.entity.removed
    }

    /// 源 isShootable()（:647-650）。
    pub fn is_shootable(&self) -> bool {
        true
    }

    /// 源 isMob()（Mob.h:116）。
    pub fn is_mob(&self) -> bool {
        true
    }

    /// 源 heal(heal)（:383-389）。
    pub fn heal(&mut self, heal: i32) {
        if self.health <= 0 {
            return;
        }
        self.health += heal;
        if self.health > 20 {
            self.health = 20;
        }
        self.invulnerable_time = self.invulnerable_duration / 2;
    }

    /// 源 getDamageAfterArmorAbsorb(damage) 基类（原值）。
    pub fn damage_after_armor_absorb(&self, damage: i32) -> i32 {
        damage
    }

    /// 源 actuallyHurt(dmg)（:443-449）。
    pub fn actually_hurt(&mut self, dmg: i32) {
        let dmg = if !self.bypass_armor {
            self.damage_after_armor_absorb(dmg)
        } else {
            dmg
        };
        self.health -= dmg;
    }

    /// 源 knockback(source, dmg, xd, zd)（:471-485）。
    pub fn knockback(&mut self, xd: f32, zd: f32) {
        let dd = mth::inv_sqrt(xd * xd + zd * zd);
        let pow = 0.4;
        self.entity.xd *= 0.5;
        self.entity.yd *= 0.5;
        self.entity.zd *= 0.5;
        self.entity.xd -= xd * dd * pow;
        self.entity.yd += 0.4;
        self.entity.zd -= zd * dd * pow;
        if self.entity.yd > 0.4 {
            self.entity.yd = 0.4;
        }
    }

    /// 源 die(source)（:487-497）。
    /// 子类 `Zombie::die` 覆写（Zombie.cpp:109-116）：`super::die(source)` 后非客户端再判羽毛掉落。
    pub fn die(&mut self, has_source: bool, level: &mut impl MobLevel) {
        if self.death_score > 0 && has_source {
            level.award_kill_score(0, self.death_score);
        }
        if !level.is_client_side() {
            // 非 baby（基类 false）
            self.drop_death_loot(level);
            level.broadcast_entity_event(self.entity.entity_id, entity_event::DEATH);
            if self.entity.entity_type == kinds::mob_types::ZOMBIE {
                // 源 Zombie::die 的 random 为 Mob::random 成员（本实体的 random）
                let mut rng = std::mem::replace(&mut self.random, Random::new(0));
                self.zombie_die_feather_drop(level, &mut rng);
                self.random = rng;
            }
        }
    }

    /// 源 dropDeathLoot()（:499-507）+ 子类覆写分发（`KindExtras.drop`，PORT-WORLD-039 数据）。
    /// `random` 为源 `Mob::random` 成员 → Rust `self.random`（取代早期 `Random::new(0)` 占位）。
    pub fn drop_death_loot(&mut self, level: &mut impl MobLevel) {
        // 源 `Sheep::dropDeathLoot`（Sheep.cpp:171-180）：未剪毛 → `spawnAtLocation(ItemInstance(cloth,1,getColor()),0)`；
        // 覆写不调用基类 `Mob::dropDeathLoot`。
        if self.entity.entity_type == kinds::mob_types::SHEEP {
            if !self.sheep_is_sheared() {
                let color = self.sheep_color();
                level.spawn_at_location(
                    self.entity.x,
                    self.entity.y,
                    self.entity.z,
                    kinds::SHEEP_CLOTH_ID,
                    1,
                    color,
                );
            }
            return;
        }
        let loot = self.death_loot();
        let pattern = kinds::extras_for(self.entity.entity_type)
            .map(|e| e.drop)
            .unwrap_or(kinds::DropPattern::Default);
        let mut out: Vec<(i32, i32)> = Vec::new();
        let mut rng = std::mem::replace(&mut self.random, Random::new(0));
        kinds::roll_death_loot(&pattern, loot, &mut rng, &mut out);
        self.random = rng;
        for (item, count) in out {
            level.spawn_at_location(self.entity.x, self.entity.y, self.entity.z, item, count, 0);
        }
    }

    /// 源 getDeathLoot() 基类（:509-512）+ 子类覆写（`KindBehavior.death_loot` 快照，PORT-WORLD-039）。
    pub fn death_loot(&self) -> i32 {
        kinds::behavior_for(self.entity.entity_type)
            .map(|b| b.death_loot)
            .unwrap_or(0)
    }

    /// 源 causeFallDamage(distance)（:541-556）。
    pub fn cause_fall_damage(&mut self, distance: f32, level: &mut impl MobLevel) {
        let dmg = (distance - 3.0).ceil() as i32;
        if dmg > 0 {
            level.play_sound(if dmg > 4 {
                "damage.fallbig"
            } else {
                "damage.fallsmall"
            });
            // 源 `hurt(NULL, dmg)` 使用 `Mob::random` 成员（伤人方向随机）→ Rust self.random
            let mut rng = std::mem::replace(&mut self.random, Random::new(0));
            self.hurt_base(dmg, None, level, &mut rng);
            self.random = rng;
        }
    }
    /// 源 hurt(source, dmg) 完整链（:391-441）。source 坐标与存在性经参数；
    /// 随机扰动经注入 random（源 Mth::random() 静态）。返回是否实际受击。
    pub fn hurt_base(
        &mut self,
        dmg: i32,
        source_pos: Option<(f32, f32)>,
        level: &mut impl MobLevel,
        random: &mut Random,
    ) -> bool {
        if level.is_client_side() {
            return false;
        }
        self.no_action_time = 0;
        self.xxa = 0.0;
        self.yya = 0.0;
        self.y_rot_a = 0.0;
        if self.health <= 0 {
            return false;
        }
        // 源 :397 walkAnimSpeed = 1.5（动画字段属 034 卡）
        let mut sound = true;
        if self.invulnerable_time as f32 > self.invulnerable_duration as f32 / 2.0 {
            if dmg <= self.last_hurt {
                return false;
            }
            self.actually_hurt(dmg - self.last_hurt);
            self.last_hurt = dmg;
            sound = false;
        } else {
            self.last_hurt = dmg;
            self.last_health = self.health;
            self.invulnerable_time = self.invulnerable_duration;
            self.actually_hurt(dmg);
            self.hurt_time = 10;
            self.hurt_duration = 10;
        }
        self.hurt_dir = 0.0;
        if sound {
            level.broadcast_entity_event(self.entity.entity_id, entity_event::HURT);
            self.entity.mark_hurt();
            if let Some((sx, sz)) = source_pos {
                let mut xd = sx - self.entity.x;
                let mut zd = sz - self.entity.z;
                while xd * xd + zd * zd < 0.0001 {
                    xd = (random.next_float() - random.next_float()) * 0.01;
                    zd = (random.next_float() - random.next_float()) * 0.01;
                }
                self.hurt_dir = (mth::atan2(zd, xd) * mth::RADDEG) - self.entity.y_rot;
                self.knockback(xd, zd);
            } else {
                self.hurt_dir = (random.next_float() * 2.0) as i32 as f32 * 180.0;
            }
        }
        if self.health <= 0 {
            if sound {
                level.play_sound("random.hurt");
            }
            self.die(source_pos.is_some(), level);
        } else if sound {
            level.play_sound("random.hurt");
        }
        true
    }

    /// 源 `Mob::handleEntityEvent(char id)`（Mob.cpp:988-1005）。
    ///
    /// - HURT：重置动画字段 → 播受伤音 → `hurt(NULL, 0)`（客户端 `isClientSide` 直接返回；
    ///   服务端因 `invulnerable_time` 已置满且 `dmg(0) <= last_hurt(0)` 早退）。
    /// - DEATH：播死亡音 → `health = 0` → `die(NULL)`。
    /// - 其它：源 `super::handleEntityEvent(id)`（Entity.h:101 基类空）→ 无动作。
    ///
    /// 差异：源 `level->playSound(this, name, getSoundVolume(), getVoicePitch())` 的
    /// volume/pitch 参数与坐标未建模（`MobLevel::play_sound` 仅保留 name，既有简化）。
    pub fn handle_entity_event(&mut self, id: i32, level: &mut impl MobLevel, random: &mut Random) {
        if id == entity_event::HURT {
            self.walk_anim_speed = 1.5;
            self.invulnerable_time = self.invulnerable_duration;
            self.hurt_time = 10;
            self.hurt_duration = 10;
            self.hurt_dir = 0.0;
            let sound = self.hurt_sound();
            level.play_sound(sound);
            // 源 hurt(NULL, 0)：source == NULL、dmg == 0。
            self.hurt_base(0, None, level, random);
        } else if id == entity_event::DEATH {
            let sound = self.death_sound();
            level.play_sound(sound);
            self.health = 0;
            self.die(false, level);
        }
    }

    /// 源 baseTick() 的 Mob 扩展段（:148-237 中 150-208 行）。
    /// 源 :151 super::baseTick() 先执行；isInWall/airSupply 检测经参数传入。
    pub fn base_tick(
        &mut self,
        level: &mut impl EntityLevel,
        in_wall: bool,
        under_water_liquid: bool,
        is_water_mob: bool,
    ) {
        // 源 :150 oAttackAnim = attackAnim（动画字段属 034 卡）
        // 源 :151 super::baseTick()
        self.entity.base_tick(level);

        // 源 :160-162 isInWall → hurt(1)（虚分发映射为 level 事件）
        if self.is_alive() && in_wall {
            self.entity.mark_hurt();
            level.hurt(1);
        }

        // 源 :166-181 airSupply 水下递减（isUnderLiquid(water) 且非水生 mob）
        if self.is_alive() && under_water_liquid && !is_water_mob {
            self.entity.air_supply -= 1;
            if self.entity.air_supply == -20 {
                self.entity.air_supply = 0;
                level.hurt(2);
            }
        } else {
            self.entity.air_supply = self.entity.air_capacity;
        }

        // 源 :183-186 attackTime/hurtTime/invulnerableTime 递减
        if self.attack_time > 0 {
            self.attack_time -= 1;
        }
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.invulnerable_time > 0 {
            self.invulnerable_time -= 1;
        }

        // 源 :188-200 health<=0 → deathTime++ → >20 移除
        if self.health <= 0 {
            self.death_time += 1;
            if self.death_time > DEATH_TIME_REMOVE {
                // 源 beforeRemove() 基类空
                self.entity.remove();
            }
        }
    }

    /// 源 isWaterMob()（:683-686）基类 false。
    pub fn is_water_mob(&self) -> bool {
        false
    }

    /// 源 animateHurt()（:672-676）。
    pub fn animate_hurt(&mut self) {
        self.hurt_time = 10;
        self.hurt_duration = 10;
        self.hurt_dir = 0.0;
    }

    /// 源 Entity::save + Mob::addAdditonalSaveData 的完整链（Entity.cpp:823-845）。
    pub fn save(&self, entity_tag: &mut BTreeMap<String, Tag>) -> bool {
        if !self.entity.save(entity_tag) {
            return false;
        }
        self.add_additional_save_data(entity_tag);
        true
    }

    /// 源 Entity::load + Mob::readAdditionalSaveData（Entity.cpp:847-893）。
    pub fn load(&mut self, entity_tag: &BTreeMap<String, Tag>) -> bool {
        let ok = self.entity.load(entity_tag);
        self.read_additional_save_data(entity_tag);
        ok
    }

    /// 源 addAdditonalSaveData(entityTag)（:652-660）。
    pub fn add_additional_save_data(&self, entity_tag: &mut BTreeMap<String, Tag>) {
        entity_tag.insert("Health".to_string(), Tag::Short(self.health as i16));
        entity_tag.insert("HurtTime".to_string(), Tag::Short(self.hurt_time as i16));
        entity_tag.insert("DeathTime".to_string(), Tag::Short(self.death_time as i16));
        entity_tag.insert(
            "AttackTime".to_string(),
            Tag::Short(self.attack_time as i16),
        );
        // 源 Sheep::addAdditionalSaveData（Sheep.cpp:108-113）：putBoolean("Sheared") + putByte("Color")
        // （Tag 无 Boolean → 以 Byte 0/1 表达，差异登记）
        if self.entity.entity_type == kinds::mob_types::SHEEP {
            entity_tag.insert(
                "Sheared".to_string(),
                Tag::Byte(self.sheep_is_sheared() as i8),
            );
            entity_tag.insert("Color".to_string(), Tag::Byte(self.sheep_color() as i8));
        }
    }

    /// 源 readAdditionalSaveData(tag)（:662-670）。
    pub fn read_additional_save_data(&mut self, tag: &BTreeMap<String, Tag>) {
        if let Some(Tag::Short(v)) = tag.get("Health") {
            self.health = *v as i32;
        }
        if let Some(Tag::Short(v)) = tag.get("HurtTime") {
            self.hurt_time = *v as i32;
        }
        if let Some(Tag::Short(v)) = tag.get("DeathTime") {
            self.death_time = *v as i32;
        }
        if let Some(Tag::Short(v)) = tag.get("AttackTime") {
            self.attack_time = *v as i32;
        }
        // 源 Sheep::readAdditionalSaveData（Sheep.cpp:115-120）
        if self.entity.entity_type == kinds::mob_types::SHEEP {
            if let Some(Tag::Byte(v)) = tag.get("Sheared") {
                self.sheep_set_sheared(*v != 0);
            }
            if let Some(Tag::Byte(v)) = tag.get("Color") {
                self.sheep_set_color(*v as i32);
            }
        }
    }
}
