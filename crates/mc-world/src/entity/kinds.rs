//! Monster/Animal 子类数据与行为覆写层（PORT-WORLD-039）。
//!
//! 源 world/entity/EntityTypes.h（MobTypes）、monster/Monster 与 animal/Animal 基座、
//! monster/Zombie 与 animal/Pig 子类：实体类型枚举、基座行为、数据覆写（健康/速度/伤害/护甲/掉落/音效）。
//! 寻路（findPath/GoalSelector）与 aiStep 移动决策属后续卡（差异登记）。

use super::EntityIdCounter;
use super::{Mob, MobLevel};
use crate::entity::synched::DataValue;
use crate::item_instance::ItemInstance;
use crate::level::Level;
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
/// 源 `Tile::cloth` id（Sheep::getDeathLoot/dropDeathLoot，Sheep.cpp:122-180）。
pub const SHEEP_CLOTH_ID: i32 = 35;
/// 源 `Sheep::DATA_WOOL_ID`（Sheep.h:25）：char 低 4 位颜色、0x10 剪毛标志。
pub const DATA_WOOL_ID: i32 = 16;
/// 源 `Item::shears`（Item.cpp:275 `new ShearsItem(103)`，id = 103 + 256；与 item_table `Shears` 一致）。
pub const SHEARS_ITEM_ID: i32 = crate::tile_drop::ITEM_SHEARS;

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
    // 源 getEntityTypeId() 覆写（Entity::save 要求 id != 0，Entity.cpp:824-831）
    m.entity.entity_type = behavior.entity_type;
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
    pub fn monster_tick_peaceful_removal(
        &mut self,
        difficulty_peaceful: bool,
        is_client_side: bool,
    ) {
        if !is_client_side && difficulty_peaceful {
            self.remove_mob();
        }
    }

    /// 源 remove()（Entity::remove）。
    pub fn remove_mob(&mut self) {
        self.entity.remove();
    }

    /// 源 Monster::hurt 的 targetId 记录（:36-50）。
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

    /// 源 Zombie::getArmorValue 覆写（:82-86）：super+2 钳 20。
    pub fn zombie_armor_value(&self, super_value: i32) -> i32 {
        let armor = super_value + 2;
        if armor > 20 {
            20
        } else {
            armor
        }
    }

    /// 源 `Sheep::getColor()`（Sheep.cpp:122-125）：`entityData.getByte(DATA_WOOL_ID) & 0x0f`。
    pub fn sheep_color(&self) -> i32 {
        (self.entity_data.get_byte(DATA_WOOL_ID) & 0x0f) as i32
    }

    /// 源 `Sheep::setColor(int)`（Sheep.cpp:127-131）。
    pub fn sheep_set_color(&mut self, color: i32) {
        let current = self.entity_data.get_byte(DATA_WOOL_ID) as u8;
        let value = (current & 0xf0) | ((color as u8) & 0x0f);
        self.entity_data
            .set(DATA_WOOL_ID, DataValue::Byte(value as i8));
    }

    /// 源 `Sheep::isSheared()`（Sheep.cpp:133-136）：`(byte & 0x10) != 0`。
    pub fn sheep_is_sheared(&self) -> bool {
        (self.entity_data.get_byte(DATA_WOOL_ID) & 0x10) != 0
    }

    /// 源 `Sheep::setSheared(bool)`（Sheep.cpp:138-146）。
    pub fn sheep_set_sheared(&mut self, value: bool) {
        let current = self.entity_data.get_byte(DATA_WOOL_ID) as u8;
        let v = if value {
            current | 0x10
        } else {
            current & !0x10
        };
        self.entity_data.set(DATA_WOOL_ID, DataValue::Byte(v as i8));
    }

    /// 源 Zombie::die 的羽毛掉落（:109-116）。
    pub fn zombie_die_feather_drop(
        &mut self,
        level: &mut impl MobLevel,
        random: &mut Random,
    ) -> bool {
        if random.next_int_bounded(4) == 0 {
            let count = random.next_int_bounded(1) + 1;
            level.spawn_at_location(
                self.entity.x,
                self.entity.y,
                self.entity.z,
                FEATHER_ID,
                count,
                0,
            );
            return true;
        }
        false
    }

    /// 源 Zombie::aiStep 的日光灼烧判定（:53-69）。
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

// ---- 其余子类（PORT-WORLD-039 批量，源 Skeleton/Spider/PigZombie/Cow/Chicken/Sheep.cpp）----

/// 源掉落模式（dropDeathLoot 覆写；None = 基类 nextInt(3) × deathLoot）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DropPattern {
    /// 基类：count = nextInt(3) 个 deathLoot。
    Default,
    /// 源 Zombie（无常规掉落）。
    None,
    /// 源 Skeleton：arrow × nextInt(3) + bone × nextInt(3)（:87-98）。
    SkeletonArrowsBones,
    /// 源 Cow：leather × nextInt(3) + beef_raw × (nextInt(3)+1)（:60-75）。
    CowLeatherBeef,
    /// 源 Chicken：feather × nextInt(3) + chicken_raw × 1（:97-108）。
    ChickenFeatherMeat,
    /// 源 PigZombie：goldIngot × nextInt(2)（:112-118）。
    PigZombieGold,
}

/// 源 Item id（掉落用）。
pub mod loot_items {
    pub const ARROW: i32 = 262;
    pub const STRING: i32 = 287;
    pub const FEATHER: i32 = 288;
    pub const GOLD_INGOT: i32 = 266;
    pub const LEATHER: i32 = 334;
    pub const BONE: i32 = 352;
    pub const BEEF_RAW: i32 = 363;
    pub const CHICKEN_RAW: i32 = 365;
}

/// 子类构造/行为数据的附加覆写（KindBehavior 之外的虚方法快照）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindExtras {
    /// 源 dropDeathLoot 覆写。
    pub drop: DropPattern,
    /// 源 fireImmune（PigZombie :15）。
    pub fire_immune: bool,
    /// 源 causeFallDamage 空覆写（Chicken :73-75）。
    pub fall_damage_immune: bool,
    /// 源 makeStepSound 覆写（Spider :64-66 false）。
    pub make_step_sound: Option<bool>,
    /// 源 getAttackTime（PigZombie :136-138 = 40）。
    pub attack_time: Option<i32>,
}

/// 源 Skeleton（Skeleton.cpp:4-102）。
pub const SKELETON_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::SKELETON,
    base_type: mob_types::BASE_ENEMY,
    max_health: 10,
    run_speed: 0.7,
    attack_damage: MONSTER_BASE_ATTACK_DAMAGE,
    armor_bonus: 0,
    ambient_sound: Some("mob.skeleton"),
    hurt_sound: "mob.skeletonhurt",
    death_sound: "mob.skeletonhurt",
    death_loot: loot_items::ARROW,
    size: None,
};
pub const SKELETON_EXTRAS: KindExtras = KindExtras {
    drop: DropPattern::SkeletonArrowsBones,
    fire_immune: false,
    fall_damage_immune: false,
    make_step_sound: None,
    attack_time: None,
};

/// 源 Spider（Creeper.cpp 内容实为 Spider 代码——源文件错位，见任务卡 §3）。
pub const SPIDER_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::SPIDER,
    base_type: mob_types::BASE_ENEMY,
    max_health: 8,
    run_speed: 0.5,
    attack_damage: MONSTER_BASE_ATTACK_DAMAGE,
    armor_bonus: 0,
    ambient_sound: Some("mob.spider"),
    hurt_sound: "mob.spider",
    death_sound: "mob.spiderdeath",
    death_loot: loot_items::STRING,
    size: Some((1.4, 0.9)),
};
pub const SPIDER_EXTRAS: KindExtras = KindExtras {
    drop: DropPattern::Default,
    fire_immune: false,
    fall_damage_immune: false,
    make_step_sound: Some(false),
    attack_time: None,
};

/// 源 PigZombie（PigZombie.cpp:7-138）。
pub const PIG_ZOMBIE_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::PIG_ZOMBIE,
    base_type: mob_types::BASE_ENEMY,
    max_health: 10, // 未覆写 getMaxHealth → Mob 基类 10
    run_speed: 0.7,
    attack_damage: 5,
    armor_bonus: 0,
    ambient_sound: Some("mob.zombiepig.zpig"),
    hurt_sound: "mob.zombiepig.zpighurt",
    death_sound: "mob.zombiepig.zpigdeath",
    death_loot: 0,
    size: None,
};
pub const PIG_ZOMBIE_EXTRAS: KindExtras = KindExtras {
    drop: DropPattern::PigZombieGold,
    fire_immune: true,
    fall_damage_immune: false,
    make_step_sound: None,
    attack_time: Some(40),
};

/// 源 Cow（Cow.cpp:6-79）。
pub const COW_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::COW,
    base_type: mob_types::BASE_CREATURE,
    max_health: 10,
    run_speed: 0.7,
    attack_damage: MONSTER_BASE_ATTACK_DAMAGE,
    armor_bonus: 0,
    ambient_sound: Some("mob.cow"),
    hurt_sound: "mob.cowhurt",
    death_sound: "mob.cowhurt",
    death_loot: loot_items::LEATHER,
    size: Some((0.9, 1.3)),
};
pub const COW_EXTRAS: KindExtras = KindExtras {
    drop: DropPattern::CowLeatherBeef,
    fire_immune: false,
    fall_damage_immune: false,
    make_step_sound: None,
    attack_time: None,
};

/// 源 Chicken（Chicken.cpp:5-113）。
pub const CHICKEN_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::CHICKEN,
    base_type: mob_types::BASE_CREATURE,
    max_health: 4,
    run_speed: 0.7,
    attack_damage: MONSTER_BASE_ATTACK_DAMAGE,
    armor_bonus: 0,
    ambient_sound: Some("mob.chicken"),
    hurt_sound: "mob.chickenhurt",
    death_sound: "mob.chickenhurt",
    death_loot: 0, // getDeathLoot 被注释（:92-95），dropDeathLoot 覆写
    size: Some((0.3, 0.7)),
};
pub const CHICKEN_EXTRAS: KindExtras = KindExtras {
    drop: DropPattern::ChickenFeatherMeat,
    fire_immune: false,
    fall_damage_immune: true,
    make_step_sound: None,
    attack_time: None,
};

/// 源 Sheep（Sheep.cpp:26-42）。
pub const SHEEP_BEHAVIOR: KindBehavior = KindBehavior {
    entity_type: mob_types::SHEEP,
    base_type: mob_types::BASE_CREATURE,
    max_health: 8,
    run_speed: 0.7,
    attack_damage: MONSTER_BASE_ATTACK_DAMAGE,
    armor_bonus: 0,
    ambient_sound: None, // Sheep 无 getAmbientSound 覆写（基类 NULL）
    hurt_sound: "random.hurt",
    death_sound: "random.hurt",
    death_loot: SHEEP_CLOTH_ID,
    size: Some((0.9, 1.3)),
};
pub const SHEEP_EXTRAS: KindExtras = KindExtras {
    drop: DropPattern::Default,
    fire_immune: false,
    fall_damage_immune: false,
    make_step_sound: None,
    attack_time: None,
};

/// 源 Sheep::COLOR（:5-22）：16 色 RGB。
pub const SHEEP_COLORS: [[f32; 3]; 16] = [
    [1.0, 1.0, 1.0],
    [0.95, 0.7, 0.2],
    [0.9, 0.5, 0.85],
    [0.6, 0.7, 0.95],
    [0.9, 0.9, 0.2],
    [0.5, 0.8, 0.1],
    [0.95, 0.7, 0.8],
    [0.3, 0.3, 0.3],
    [0.6, 0.6, 0.6],
    [0.3, 0.6, 0.7],
    [0.7, 0.4, 0.9],
    [0.2, 0.4, 0.8],
    [0.5, 0.4, 0.3],
    [0.4, 0.5, 0.2],
    [0.8, 0.3, 0.3],
    [0.1, 0.1, 0.1],
];

/// 源 Creeper：**Creeper.cpp 的实现内容实为 Spider**（源文件错位），Creeper 数据无法提取。
/// 仅 Creeper.h 声明存在（maxHealth/swell/ DATA_SWELL_DIR=16/MAX_SWELL=30）——登记为源异常。
pub const CREEPER_HEADER_CONSTANTS: (i32, i32) = (16, 30); // (DATA_SWELL_DIR, MAX_SWELL)

/// 统一 spawn 入口（按 entity_type 应用 KindBehavior/KindExtras）。
pub fn spawn_kind_behavior(
    behavior: &KindBehavior,
    extras: &KindExtras,
    counter: &EntityIdCounter,
    random: &mut Random,
) -> Mob {
    let mut m = spawn_kind(behavior, counter, random);
    m.entity.fire_immune = extras.fire_immune;
    m.entity.make_step_sound = extras.make_step_sound.unwrap_or(true);
    m
}

/// 便捷构造。
pub fn spawn_skeleton(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    spawn_kind_behavior(&SKELETON_BEHAVIOR, &SKELETON_EXTRAS, counter, random)
}
pub fn spawn_spider(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    spawn_kind_behavior(&SPIDER_BEHAVIOR, &SPIDER_EXTRAS, counter, random)
}
pub fn spawn_pig_zombie(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    spawn_kind_behavior(&PIG_ZOMBIE_BEHAVIOR, &PIG_ZOMBIE_EXTRAS, counter, random)
}
pub fn spawn_cow(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    spawn_kind_behavior(&COW_BEHAVIOR, &COW_EXTRAS, counter, random)
}
pub fn spawn_chicken(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    spawn_kind_behavior(&CHICKEN_BEHAVIOR, &CHICKEN_EXTRAS, counter, random)
}
pub fn spawn_sheep(counter: &EntityIdCounter, random: &mut Random) -> Mob {
    let mut m = spawn_kind_behavior(&SHEEP_BEHAVIOR, &SHEEP_EXTRAS, counter, random);
    // 源 Sheep 构造（Sheep.cpp:36）：`entityData.define(DATA_WOOL_ID, (char) 0)`（颜色/剪毛共用）
    m.entity_data.define(DATA_WOOL_ID, DataValue::Byte(0));
    m
}

/// 源 `ClothTile::getTileDataForItemAuxValue(int)`（ClothTile.h:47-49）：`~auxValue & 0xf`。
pub fn cloth_tile_data_for_item_aux_value(aux_value: i32) -> i32 {
    !aux_value & 0xf
}

/// 源 `ClothTile::getItemAuxValueForTileData(int)`（ClothTile.h:52-54）：`~data & 0xf`。
pub fn cloth_item_aux_value_for_tile_data(data: i32) -> i32 {
    !data & 0xf
}

/// 源 `DyePowderItem::interactEnemy(ItemInstance*, Mob*)`（DyePowderItem.cpp:111-124）：
/// 目标为羊：`newColor = ClothTile::getTileDataForItemAuxValue(item.aux)`；
/// `!isSheared() && getColor() != newColor` → `setColor(newColor)` + `item.count--`。
/// 源由 `ItemInstance::interactEnemy` 虚分派到 DyePowderItem（`Item::items[id]`）；此处显式校验 id。
pub fn dye_interact_enemy(item: &mut ItemInstance, mob: &mut Mob) {
    if item.id != crate::tile_drop::ITEM_DYE_POWDER {
        return;
    }
    if mob.entity.entity_type == mob_types::SHEEP {
        let new_color = cloth_tile_data_for_item_aux_value(item.aux_value);
        if !mob.sheep_is_sheared() && mob.sheep_color() != new_color {
            mob.sheep_set_color(new_color);
            item.count -= 1;
        }
    }
}

/// 源 `Sheep::getSheepColor(Random*)`（Sheep.cpp:148-165）：
/// `nextInt(100)`：<5→`15-BLACK`(15)、<10→`15-GRAY`(7)、<15→`15-SILVER`(8)、<18→`15-BROWN`(12)；
/// 随后 `nextInt(500)==0` → `15-PINK`(6)；否则 0（白）。
pub fn sheep_get_color(random: &mut Random) -> i32 {
    let next_int = random.next_int_bounded(100);
    if next_int < 5 {
        return 15 - crate::recipes::dye::BLACK;
    }
    if next_int < 10 {
        return 15 - crate::recipes::dye::GRAY;
    }
    if next_int < 15 {
        return 15 - crate::recipes::dye::SILVER;
    }
    if next_int < 18 {
        return 15 - crate::recipes::dye::BROWN;
    }
    if random.next_int_bounded(500) == 0 {
        return 15 - crate::recipes::dye::PINK;
    }
    0
}
/// 源 `Sheep::interact(Player*)`（Sheep.cpp:87-103）。
///
/// 手持 `Item::shears(359)` 且未剪毛且非 baby：
/// - 非客户端：`setSheared(true)`；`count = 1 + random.nextInt(3)` 个 `spawnAtLocation(ItemInstance(cloth,1,getColor()), 1)`
///   （每个 ItemEntity 再 `yd += nextFloat()*0.05`、`xd += (nextFloat()-nextFloat())*0.1`、`zd += 同类*0.1`）；
/// - 无论客户端与否：`item->hurt(1)`；
/// - 始终返回 `super::interact`（Animal/Entity 基类 false）。
///
/// `random` 为源 `Mob::random` 成员 → 使用 `mob.random`（借出后归还）。
/// 差异：baby 标志（`isBaby()`）未建模 → 视为非 baby；`DyePowderItem::interactEnemy`（染羊）已另行移植（PORT-NET-098）。
pub fn sheep_interact(level: &mut Level, mob: &mut Mob, player_idx: usize) -> bool {
    let Some(mut item) = level.entities[player_idx].inventory.get_selected() else {
        return false;
    };
    if item.id != SHEARS_ITEM_ID || mob.sheep_is_sheared() {
        return false;
    }
    if !level.is_client_side {
        mob.sheep_set_sheared(true);
        let color = mob.sheep_color();
        let (x, y, z) = (mob.entity.x, mob.entity.y, mob.entity.z);
        let mut rng = std::mem::replace(&mut mob.random, Random::new(0));
        let count = 1 + rng.next_int_bounded(3);
        for _ in 0..count {
            let idx = level.spawn_item(x, y + 1.0, z, SHEEP_CLOTH_ID, 1, color, &mut rng);
            let e = &mut level.item_entities[idx];
            e.throw_time = 10;
            e.entity.yd += rng.next_float() * 0.05;
            e.entity.xd += (rng.next_float() - rng.next_float()) * 0.1;
            e.entity.zd += (rng.next_float() - rng.next_float()) * 0.1;
        }
        mob.random = rng;
    }
    item.hurt(1);
    level.entities[player_idx].set_carried_item(Some(item));
    false
}

/// 源 dropDeathLoot 分发（各覆写的物品生成序列）。level.spawn_at_location 收集。
pub fn roll_death_loot(
    pattern: &DropPattern,
    death_loot: i32,
    random: &mut Random,
    out: &mut Vec<(i32, i32)>, // (item, count)
) {
    match pattern {
        DropPattern::Default => {
            if death_loot > 0 {
                let count = random.next_int_bounded(3);
                if count > 0 {
                    out.push((death_loot, 1));
                    for _ in 1..count {
                        out.push((death_loot, 1));
                    }
                }
            }
        }
        DropPattern::None => {}
        DropPattern::SkeletonArrowsBones => {
            let arrows = random.next_int_bounded(3);
            for _ in 0..arrows {
                out.push((loot_items::ARROW, 1));
            }
            let bones = random.next_int_bounded(3);
            for _ in 0..bones {
                out.push((loot_items::BONE, 1));
            }
        }
        DropPattern::CowLeatherBeef => {
            let leather = random.next_int_bounded(3);
            for _ in 0..leather {
                out.push((loot_items::LEATHER, 1));
            }
            let meat = random.next_int_bounded(3) + 1;
            for _ in 0..meat {
                out.push((loot_items::BEEF_RAW, 1));
            }
        }
        DropPattern::ChickenFeatherMeat => {
            let feathers = random.next_int_bounded(3);
            for _ in 0..feathers {
                out.push((loot_items::FEATHER, 1));
            }
            out.push((loot_items::CHICKEN_RAW, 1));
        }
        DropPattern::PigZombieGold => {
            let gold = random.next_int_bounded(2);
            for _ in 0..gold {
                out.push((loot_items::GOLD_INGOT, 1));
            }
        }
    }
}

/// 按 `entity_type` 返回子类行为数据（源虚方法表的快照，PORT-NET-070）。
/// `None` = 未登记/基类（调用方使用 Mob 基类默认）。
pub fn behavior_for(entity_type: i32) -> Option<&'static KindBehavior> {
    match entity_type {
        mob_types::ZOMBIE => Some(&ZOMBIE_BEHAVIOR),
        mob_types::PIG => Some(&PIG_BEHAVIOR),
        mob_types::SKELETON => Some(&SKELETON_BEHAVIOR),
        mob_types::SPIDER => Some(&SPIDER_BEHAVIOR),
        mob_types::PIG_ZOMBIE => Some(&PIG_ZOMBIE_BEHAVIOR),
        mob_types::COW => Some(&COW_BEHAVIOR),
        mob_types::CHICKEN => Some(&CHICKEN_BEHAVIOR),
        mob_types::SHEEP => Some(&SHEEP_BEHAVIOR),
        _ => None,
    }
}

/// 按 `entity_type` 返回子类附加覆写（`KindExtras`，`dropDeathLoot` 模式等）；
/// `None` = 未登记/基类（调用方使用 `DropPattern::Default`）。
pub fn extras_for(entity_type: i32) -> Option<&'static KindExtras> {
    match entity_type {
        mob_types::SKELETON => Some(&SKELETON_EXTRAS),
        mob_types::SPIDER => Some(&SPIDER_EXTRAS),
        mob_types::PIG_ZOMBIE => Some(&PIG_ZOMBIE_EXTRAS),
        mob_types::COW => Some(&COW_EXTRAS),
        mob_types::CHICKEN => Some(&CHICKEN_EXTRAS),
        mob_types::SHEEP => Some(&SHEEP_EXTRAS),
        _ => None,
    }
}
