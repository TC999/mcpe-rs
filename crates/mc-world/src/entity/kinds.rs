//! Monster/Animal 子类数据与行为覆写层（PORT-WORLD-039）。
//!
//! 源 world/entity/EntityTypes.h（MobTypes）、monster/Monster 与 animal/Animal 基座、
//! monster/Zombie 与 animal/Pig 子类：实体类型枚举、基座行为、数据覆写（健康/速度/伤害/护甲/掉落/音效）。
//! 寻路（findPath/GoalSelector）与 aiStep 移动决策属后续卡（差异登记）。

use super::EntityIdCounter;
use super::{Mob, MobLevel};
use mc_core::random::Random;

/// 源 MobTypes（EntityTypes.h:38-54）。
pub mod mob_types {
    pub const BASE_ENEMY: i32 = 1;
    pub const BASE_CREATURE: i32 = 2;
    pub const BASE_WATER_CREATURE: i32 = 3;

    pub const CHICKEN: i32 = 10;
    pub const COW: i32 = 11;
    pub const PIG: i32 = 12;
    pub const SHEEP: i32 = 13;

    pub const ZOMBIE: i32 = 32;
    pub const CREEPER: i32 = 33;
    pub const SKELETON: i32 = 34;
    pub const SPIDER: i32 = 35;
    pub const PIG_ZOMBIE: i32 = 36;
}

/// 源 Item::feather id（Zombie::die 掉落，Zombie.cpp:113）。
pub const FEATHER_ID: i32 = 288;
/// 源 Item::porkChop_raw id（Pig::getDeathLoot）。
pub const PORKCHOP_RAW_ID: i32 = 319;

/// 子类行为数据表（源各类 get* 覆写的静态快照）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindBehavior {
    /// 源 getEntityTypeId()。
    pub entity_type: i32,
    /// 源 getCreatureBaseType()。
    pub base_type: i32,
    /// 源 getMaxHealth()。
    pub max_health: i32,
    /// 源 runSpeed（构造赋值）。
    pub run_speed: f32,
    /// 源 attackDamage（Monster 构造 2；Zombie 4）。
    pub attack_damage: i32,
    /// 源 getArmorValue() 附加值（Zombie +2，基类 0）。
    pub armor_bonus: i32,
    /// 源 getAmbientSound()（None = 无环境音）。
    pub ambient_sound: Option<&'static str>,
    /// 源 getHurtSound()。
    pub hurt_sound: &'static str,
    /// 源 getDeathSound()。
    pub death_sound: &'static str,
    /// 源 getDeathLoot()（0 = 无掉落）。
    pub death_loot: i32,
    /// 源 setSize(w, h)（None = 默认 0.6/1.8）。
    pub size: Option<(f32, f32)>,
}

/// 源 Zombie（Zombie.cpp:15-123）。
pub const ZOMBIE_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::ZOMBIE,
    base_type: mob_types::BASE_ENEMY,
    max_health: 12,
    run_speed: 0.5,
    attack_damage: 4,
    armor_bonus: 2,
    ambient_sound: Some("mob.zombie"),
    hurt_sound: "mob.zombiehurt",
    death_sound: "mob.zombiedeath",
    death_loot: 0,
    size: None,
};

/// 源 Pig（Pig.cpp:4-70）。
pub const PIG_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::PIG,
    base_type: mob_types::BASE_CREATURE,
    max_health: 10,
    run_speed: 0.7,
    attack_damage: 2,
    armor_bonus: 0,
    ambient_sound: Some("mob.pig"),
    hurt_sound: "mob.pig",
    death_sound: "mob.pigdeath",
    death_loot: PORKCHOP_RAW_ID,
    size: Some((0.9, 0.9)),
};

/// Monster 基座构造默认（Monster.cpp:9-17）：attackDamage=2 等。
pub const MONSTER_BASE_ATTACK_DAMAGE: i32 = 2;
/// 源 Animal::getAmbientSoundInterval（:31-34）：12 * TicksPerSecond。
pub const ANIMAL_AMBIENT_INTERVAL: i32 = 12 * 20;
/// 源 Animal::hurt 的 fleeTime（:17）：3 * TicksPerSecond。
pub const ANIMAL_FLEE_TICKS: i32 = 3 * 20;

/// 子类 Mob 构造（应用 KindBehavior 覆写）。
fn spawn_kind(behavior: &KindBehavior, counter: &EntityIdCounter, random: &mut Random) -> Mob {
    let mut m = Mob::new(counter, random);
    m.health = behavior.max_health;
    m.run_speed = behavior.run_speed;
    m.attack_damage = behavior.attack_damage;
    if let Some((w, h)) = behavior.size {
        m.entity.set_size(w, h);
    }
    m
}

/// 源 Zombie 构造（Zombie.cpp:15-39）。
pub fn spawn_zombie(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    spawn_kind(&ZOMBIE_BEHAVIOR, counter, random)
}

/// 源 Pig 构造（Pig.cpp:4-12）。
pub fn spawn_pig(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    spawn_kind(&PIG_BEHAVIOR, counter, random)
}

impl Mob {
    /// 源 Monster::tick（:30-35）：非客户端且 PEACEFUL → remove()。
    /// difficulty_peaceful 经参数（源 level->difficulty）。
    pub fn monster_tick_peaceful_removal(
        &mut self,
        difficulty_peaceful: bool,
        is_client_side: bool,
    ) {
        // 源 super::tick() 略（032 baseTick 覆盖）
        if !is_client_side && difficulty_peaceful {
            self.remove_mob();
        }
    }

    /// 源 remove()（Entity::remove）。
    pub fn remove_mob(&mut self) {
        self.entity.remove();
    }

    /// 源 Monster::hurt 的 targetId 记录（:36-50）：super 成功后记录。
    /// 返回 (受击与否, attackTargetId, lastHurtByMobId)。
    pub fn monster_hurt_record(
        &mut self,
        dmg: i32,
        source_id: Option<i32>,
        source_is_mob: bool,
        level: &mut impl MobLevel,
        random: &mut Random,
    ) -> (bool, i32, i32) {
        if self.hurt_base(dmg, None, level, random) {
            let mut attack_target_id = 0;
            let mut last_hurt_by = self.last_hurt_by_mob_id;
            if let Some(sid) = source_id {
                if sid != 0 {
                    attack_target_id = sid;
                    if source_is_mob {
                        last_hurt_by = sid;
                    }
                }
            }
            self.last_hurt_by_mob_id = last_hurt_by;
            (true, attack_target_id, last_hurt_by)
        } else {
            (false, 0, self.last_hurt_by_mob_id)
        }
    }

    /// 源 Monster::getArmorValue 覆写链的附加值（Zombie :82-86：super+2 钳 20）。
    pub fn zombie_armor_value(&self, super_value: i32) -> i32 {
        let armor = super_value + 2;
        if armor > 20 {
            20
        } else {
            armor
        }
    }

    /// 源 Zombie::die 的羽毛掉落（:109-116）：nextInt(4)==0 → spawn feather。
    /// 返回是否掉落（spawnAtLocation 经 level trait）。
    pub fn zombie_die_feather_drop(
        &mut self,
        level: &mut impl MobLevel,
        random: &mut Random,
    ) -> bool {
        // 源 super::die(source) 已由调用方处理；此处只做掉落判定
        if random.next_int_bounded(4) == 0 {
            let count = random.next_int_bounded(1) + 1;
            level.spawn_at_location(FEATHER_ID, count, 0);
            return true;
        }
        false
    }

    /// 源 Zombie::aiStep 的日光灼烧判定（:53-69）纯条件部分。
    /// fire_check_tick 前置 ++ 后 &1；is_day/brightness/can_see_sky 经参数。
    /// 返回是否应 hurt(1)。
    pub fn zombie_sunlight_check(
        &mut self,
        is_day: bool,
        is_client_side: bool,
        brightness: f32,
        can_see_sky: bool,
        random: &mut Random,
    ) -> bool {
        self.fire_check_tick += 1;
        // 源 :54 嵌套 if（(++tick & 1) && isDay）
        #[allow(clippy::collapsible_if)]
        if (self.fire_check_tick & 1) != 0 && is_day && !is_client_side {
            if brightness > 0.5 {
                return can_see_sky && (random.next_float() * 3.5) < (brightness - 0.4);
            }
        }
        false
    }

    /// 源 Animal::hurt 的 fleeTime/attackTargetId/inLove 重置（:15-21）。
    pub fn animal_hurt_reset(&mut self) {
        self.flee_time = ANIMAL_FLEE_TICKS;
        self.attack_target_id = 0;
        self.in_love = 0;
    }
}
