//! Player 核心（PORT-WORLD-036）。
//!
//! 源 world/entity/player/Player.h/.cpp + Abilities.h：构造默认值、hurt 难度调整、
//! armor 4 槽、die/travel 覆写、awardKillScore、NBT（Inventory/Armor/Dimension/Spawn）。
//! 睡眠系统/drop ItemEntity/attack 交互/容器菜单属后续卡（差异登记）。

use super::EntityIdCounter;
use super::{Mob, MobLevel};
use crate::entity::synched::DataValue;
use crate::inventory::Inventory;
use crate::item_instance::ItemInstance;
use crate::item_table::item;
use crate::level::Level;
use crate::pos::Pos;
use mc_core::nbt::Tag;
use mc_core::random::Random;
use std::collections::BTreeMap;

/// 源 Player::MAX_HEALTH（Player.h:43）。
pub const MAX_HEALTH: i32 = 20;
/// 源 Player::getHeadHeight（:652-654）。
pub const PLAYER_HEAD_HEIGHT: f32 = 0.12;
/// 源 NUM_ARMOR（Player.h:190）。
pub const NUM_ARMOR: usize = 4;
/// 源 MAX_NAME_LENGTH（Player.h:42）。
pub const MAX_NAME_LENGTH: usize = 16;
/// 源 `Player::DATA_PLAYER_FLAGS_ID`（Player.h:37）。
pub const DATA_PLAYER_FLAGS_ID: i32 = 16;
/// 源 `Player::DATA_BED_POSITION_ID`（Player.h:38）。
pub const DATA_BED_POSITION_ID: i32 = 17;
/// 源 `Player::PLAYER_SLEEP_FLAG`（Player.h:39）。
pub const PLAYER_SLEEP_FLAG: i32 = 1;
/// 源 `Player::SLEEP_DURATION`（Player.h:46）。
pub const SLEEP_DURATION: i32 = 100;
/// 源 `Player::WAKE_UP_DURATION`（Player.h:47）。
pub const WAKE_UP_DURATION: i32 = 10;

/// 源 `BedSleepingResult`（Player.h:20-28）。
pub mod bed_sleeping_result {
    pub const OK: i32 = 0;
    pub const NOT_POSSIBLE_HERE: i32 = 1;
    pub const NOT_POSSIBLE_NOW: i32 = 2;
    pub const TOO_FAR_AWAY: i32 = 3;
    pub const OTHER_PROBLEM: i32 = 4;
    pub const NOT_SAFE: i32 = 5;
}

/// 源 Difficulty（Difficulty.h——PEACEFUL/EASY/NORMAL/HARD）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

/// 源 Abilities（Abilities.h:8-45）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Abilities {
    pub invulnerable: bool,
    pub flying: bool,
    pub mayfly: bool,
    pub instabuild: bool,
}

impl Abilities {
    /// 源 addSaveData（:19-28）。注意：源 :23 flying 写的是 invulnerable（源缺陷，保留）。
    pub fn add_save_data(&self, parent: &mut BTreeMap<String, Tag>) {
        let mut tag: BTreeMap<String, Tag> = BTreeMap::new();
        tag.insert(
            "invulnerable".to_string(),
            Tag::Byte(self.invulnerable as i8),
        );
        // 源 :23 putBoolean("flying", invulnerable)——flying 字段写的是 invulnerable 值
        tag.insert("flying".to_string(), Tag::Byte(self.invulnerable as i8));
        tag.insert("mayfly".to_string(), Tag::Byte(self.mayfly as i8));
        tag.insert("instabuild".to_string(), Tag::Byte(self.instabuild as i8));
        parent.insert("abilities".to_string(), Tag::Compound(tag));
    }

    /// 源 loadSaveData（:30-39）——load 无源缺陷（四项各读各的）。
    pub fn load_save_data(&mut self, parent: &BTreeMap<String, Tag>) {
        if let Some(Tag::Compound(tag)) = parent.get("abilities") {
            if let Some(Tag::Byte(v)) = tag.get("invulnerable") {
                self.invulnerable = *v != 0;
            }
            if let Some(Tag::Byte(v)) = tag.get("flying") {
                self.flying = *v != 0;
            }
            if let Some(Tag::Byte(v)) = tag.get("mayfly") {
                self.mayfly = *v != 0;
            }
            if let Some(Tag::Byte(v)) = tag.get("instabuild") {
                self.instabuild = *v != 0;
            }
        }
    }
}

/// 源 Player 战斗/状态核心（组合 Mob；渲染/网络字段属客户端层）。
#[derive(Debug, Clone)]
pub struct Player {
    pub mob: Mob,
    pub abilities: Abilities,
    pub user_type: i8,
    pub score: i32,
    pub o_bob: f32,
    pub bob: f32,
    pub name: String,
    pub dimension: i32,
    /// 源 foodData.foodLevel（SimpleFoodData）。
    pub food_level: i32,
    pub inventory: Inventory,
    /// 源 armor[4] 值数组。
    pub armor: [ItemInstance; NUM_ARMOR],
    pub use_item: ItemInstance,
    pub use_item_duration: i32,
    pub respawn_pos: (i32, i32, i32),
    pub has_respawn_position: bool,
    pub bed_position: (i32, i32, i32),
    pub player_is_sleeping: bool,
    /// 源 `short sleepCounter`（Player.h:188）。
    pub sleep_counter: i16,
    /// 源 `bool allPlayersSleeping`（Player.h:195）。
    pub all_players_sleeping: bool,
    /// 源 `RakNet::RakNetGUID owner`（Player.h:179）：多人唯一的客户端标识；
    /// 线上/比较只用 `g`（`u64`）。单机默认 0。
    pub owner: u64,
}

impl Player {
    /// 源构造（Player.cpp:27-67）。spawn_pos 经参数（源 level->getSharedSpawnPos）。
    pub fn new(
        counter: &EntityIdCounter,
        random: &mut Random,
        is_creative: bool,
        spawn_pos: (i32, i32, i32),
    ) -> Self {
        let mut p = Player {
            mob: Mob::new(counter, random),
            abilities: Abilities::default(),
            user_type: 0,
            score: 0,
            o_bob: 0.0,
            bob: 0.0,
            name: String::new(),
            dimension: 0,
            food_level: 0,
            inventory: Inventory::new(is_creative),
            armor: [
                ItemInstance::null(),
                ItemInstance::null(),
                ItemInstance::null(),
                ItemInstance::null(),
            ],
            use_item: ItemInstance::null(),
            use_item_duration: 0,
            respawn_pos: (0, -1, 0),
            has_respawn_position: false,
            bed_position: (0, 0, 0),
            player_is_sleeping: false,
            sleep_counter: 0,
            all_players_sleeping: false,
            owner: 0,
        };
        // 源 :42 canRemove = false
        p.mob.entity.can_remove = false;
        // 源 :64-65：entityData.define(DATA_PLAYER_FLAGS_ID, (TypeChar) 0);
        // define(DATA_BED_POSITION_ID, Pos())。
        p.mob
            .entity_data
            .define(DATA_PLAYER_FLAGS_ID, DataValue::Byte(0));
        p.mob
            .entity_data
            .define(DATA_BED_POSITION_ID, DataValue::Pos(Pos::default()));
        // 源 :53 heightOffset = 1.62
        p.mob.entity.height_offset = 1.62;
        // 源 :56 moveTo(spawn + 0.5, +1, +0.5, 0, 0)
        p.mob.entity.move_to(
            spawn_pos.0 as f32 + 0.5,
            spawn_pos.1 as f32 + 1.0,
            spawn_pos.2 as f32 + 0.5,
            0.0,
            0.0,
        );
        // 源 :58 health = MAX_HEALTH
        p.mob.health = MAX_HEALTH;
        // 源 :61 flameTime = 20
        p.mob.entity.flame_time = 20;
        p
    }

    /// 源 _init()（:483-488）。
    pub fn init(&mut self) {
        self.o_bob = 0.0;
        self.bob = 0.0;
        self.mob.swinging = false;
        self.mob.swing_time = 0;
        self.score = 0;
    }

    /// 源 reset()（:478-481）。
    pub fn reset(&mut self) {
        self.mob.reset();
        self.init();
    }

    /// 源 `isSleeping()`（Player.cpp:72-74）：`return playerIsSleeping;`。
    pub fn is_sleeping(&self) -> bool {
        self.player_is_sleeping
    }

    /// 源 `Player::isSleepingLongEnough()`（Player.cpp:193-195）：
    /// `isSleeping() && sleepCounter >= SLEEP_DURATION`。
    pub fn is_sleeping_long_enough(&self) -> bool {
        self.is_sleeping() && self.sleep_counter >= SLEEP_DURATION as i16
    }

    /// 源 `setAllPlayersSleeping()`（Player.cpp:171-174）：`sleepCounter = 0; allPlayersSleeping = true;`。
    pub fn set_all_players_sleeping(&mut self) {
        self.sleep_counter = 0;
        self.all_players_sleeping = true;
    }

    /// 写回 carried item 到选中槽位（源 `inventory->getSelected()` 返回可修改指针；Rust get_selected 返回拷贝）。
    /// `None` = 清空该选中槽位对应的 linked 槽（等价 `clearSlot(inventory->selected)`）。
    pub fn set_carried_item(&mut self, item: Option<ItemInstance>) {
        let selected = self.inventory.selected;
        if let Some(&inv_slot) = self.inventory.base.linked_slots.get(selected as usize) {
            if inv_slot >= 0 {
                if let Some(slot) = self.inventory.base.items.get_mut(inv_slot as usize) {
                    *slot = item;
                }
            }
        }
    }

    /// 源 `Player::drop(ItemInstance* item, bool randomly)`（Player.cpp:515-549）：
    /// `item == NULL || item.isNull()` 返回；在 `(x, y - 0.3 + getHeadHeight(), z)` 生成 ItemEntity，
    /// `throwTime = 20 * 2`；randomly 时随机方向 0.5 速度（yd=0.2），否则按视角方向 0.3 + 随机扰动。
    ///
    /// 差异：`ItemEntity` 构造经 `Level::spawn_item`（`ItemEntity::new_at` 随机消耗顺序与源构造不同，
    /// 既有差异）；随后覆盖 throw_time 与速度（源构造初始速度同样被覆盖）。
    pub fn drop(
        &mut self,
        item: ItemInstance,
        randomly: bool,
        level: &mut Level,
        random: &mut Random,
    ) {
        if item.is_null() {
            return;
        }
        let x = self.mob.entity.x;
        let y = self.mob.entity.y - 0.3 + self.head_height();
        let z = self.mob.entity.z;
        let idx = level.spawn_item(x, y, z, item.id, item.count, item.aux_value, random);
        let ent = &mut level.item_entities[idx];
        ent.throw_time = 20 * 2;
        if randomly {
            let pow = random.next_float() * 0.5;
            let dir = random.next_float() * mth_pi() * 2.0;
            ent.entity.xd = -mth_sin(dir) * pow;
            ent.entity.zd = mth_cos(dir) * pow;
            ent.entity.yd = 0.2;
        } else {
            let mut pow = 0.3f32;
            let y_rot = self.mob.entity.y_rot / 180.0 * mth_pi();
            let x_rot = self.mob.entity.x_rot / 180.0 * mth_pi();
            ent.entity.xd = -mth_sin(y_rot) * mth_cos(x_rot) * pow;
            ent.entity.zd = mth_cos(y_rot) * mth_cos(x_rot) * pow;
            ent.entity.yd = -mth_sin(x_rot) * pow + 0.1;
            pow = 0.02f32;
            let dir = random.next_float() * mth_pi() * 2.0;
            pow *= random.next_float();
            ent.entity.xd += mth_cos(dir) * pow;
            ent.entity.yd += (random.next_float() - random.next_float()) * 0.1;
            ent.entity.zd += mth_sin(dir) * pow;
        }
    }

    /// 源 `getCarriedItem()->setAuxValue(aux)` 的可变等价（源 getCarriedItem 返回 inventory 内指针，:751-753）。
    pub fn set_carried_aux_value(&mut self, aux: i32) {
        let selected = self.inventory.selected;
        if let Some(&inv_slot) = self.inventory.base.linked_slots.get(selected as usize) {
            if inv_slot >= 0 {
                if let Some(Some(item)) = self.inventory.base.items.get_mut(inv_slot as usize) {
                    item.aux_value = aux;
                }
            }
        }
    }

    /// 源 `Player::stopUsingItem()`（Player.cpp:302-310）：
    /// 携带物品与 useItem 同 id 时恢复 aux → useItem=null → duration=0 →
    /// `!level->isClientSide` 时 `setSharedFlag(FLAG_USINGITEM, false)`。
    ///
    /// 差异登记：`setSharedFlag` 经 `SynchedEntityData::clear_flag(DATA_SHARED_FLAGS_ID=0, FLAG_USINGITEM=4)`
    /// 实现（源 Mob::setSharedFlag → entityData.clearFlag；PORT-NET-077 标志位）。
    pub fn stop_using_item(&mut self, is_client_side: bool) {
        if let Some(carried) = self.inventory.get_selected() {
            if self.use_item.id == carried.id {
                self.set_carried_aux_value(self.use_item.aux_value);
            }
        }
        self.use_item.set_null();
        self.use_item_duration = 0;
        if !is_client_side {
            self.mob
                .entity_data
                .clear_flag(super::DATA_SHARED_FLAGS_ID, super::FLAG_USINGITEM);
        }
    }

    /// 源 `Player::startUsingItem(ItemInstance instance, int duration)`（Player.cpp:293-300）：
    /// `if (instance == useItem) return; useItem = instance; useItemDuration = duration;
    ///  if (!level->isClientSide) setSharedFlag(FLAG_USINGITEM, true);`
    ///
    /// 客户端（PORT-NET-135）：`use_item` 非空即 `isUsingItem()`（源 Player.cpp:264-266）。
    pub fn start_using_item(
        &mut self,
        instance: ItemInstance,
        duration: i32,
        is_client_side: bool,
    ) {
        if self.use_item == instance {
            return;
        }
        self.use_item = instance;
        self.use_item_duration = duration;
        if !is_client_side {
            self.mob
                .entity_data
                .set_flag(super::DATA_SHARED_FLAGS_ID, super::FLAG_USINGITEM);
        }
    }

    /// 源 `Player::releaseUsingItem()`（Player.cpp:312-317）：
    /// `if (!useItem.isNull()) useItem.releaseUsing(level, this, useItemDuration); stopUsingItem();`
    ///
    /// 差异登记：`ItemInstance::releaseUsing` → `Item::releaseUsing` 的物品特定行为（BowItem 拉弓放箭等）
    /// 未移植；当前 Rust `use_item` 恒为空（无 startUsingItem 调用链），`!useItem.isNull()` 分支不可达。
    pub fn release_using_item(&mut self, is_client_side: bool) {
        if !self.use_item.is_null() {
            // 差异登记：Item::releaseUsing 未移植（BowItem 等）。
        }
        self.stop_using_item(is_client_side);
    }

    /// 源 `Player::stopSleepInBed(bool forcefulWakeUp, bool updateLevelList, bool saveRespawnPoint)`
    /// （Player.cpp:135-166）：睡醒起身、清床占用位、找站立位置、复位重生点与睡眠标志。
    ///
    /// 差异登记：
    /// - `level->updateSleepingPlayerList()`（ServerLevel.cpp:12-28 汇总名单并发 ALL_PLAYERS_SLEEPING）：
    ///   Rust Level 未建模该名单/LevelEvent → `update_level_list` 无效果（客户端调用点为 false；
    ///   服务端 STOP_SLEEPING 待后续卡接线）；
    /// - `BedTile::setOccupied/findStandUpPosition` 复用 `crate::bed`；
    /// - `entityData.clearFlag(DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG)` 由
    ///   `SynchedEntityData::clear_flag` 实现（PORT-NET-077）；
    /// - 源 `if (true || saveRespawnPoint)` 恒真 → 总是 `set_respawn_position`（保留源行为）。
    pub fn stop_sleep_in_bed(
        &mut self,
        level: &mut Level,
        forceful_wake_up: bool,
        update_level_list: bool,
        save_respawn_point: bool,
    ) {
        if !self.is_sleeping() {
            return;
        }
        self.mob.entity.set_size(0.6, 1.8);
        // 源 setDefaultHeadHeight()
        self.mob.entity.height_offset = 1.62;
        let (bx, by, bz) = self.bed_position;
        let mut stand_up = (bx, by, bz);
        if level.get_tile(bx, by, bz) == crate::bed::BED_TILE_ID as i32 {
            crate::bed::set_occupied(level, bx, by, bz, false);
            if let Some(pos) = crate::bed::find_stand_up_position(level, bx, by, bz, 0) {
                stand_up = pos;
            }
            let h = self.mob.entity.height_offset;
            self.mob.entity.set_pos(
                stand_up.0 as f32 + 0.5,
                stand_up.1 as f32 + h + 0.1,
                stand_up.2 as f32 + 0.5,
            );
        }
        self.player_is_sleeping = false;
        // 源 `if (!level->isClientSide && updateLevelList) level->updateSleepingPlayerList();`
        let _ = update_level_list;
        if forceful_wake_up {
            self.sleep_counter = 0;
        } else {
            self.sleep_counter = SLEEP_DURATION as i16;
        }
        // 源 `if (true || saveRespawnPoint)` 恒真；未找到站位时 newRespawnPos 为默认 (0,0,0)。
        let _ = save_respawn_point;
        let new_respawn =
            crate::bed::find_stand_up_position(level, bx, by, bz, 0).unwrap_or((0, 0, 0));
        self.set_respawn_position(new_respawn);
        self.mob
            .entity_data
            .clear_flag(DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG);
        self.all_players_sleeping = false;
    }

    /// 源 `Player::checkBed()`（Player.cpp:215-217）：`bedPosition` 处方块 == bed。
    pub fn check_bed(&self, level: &Level) -> bool {
        level.get_tile(
            self.bed_position.0,
            self.bed_position.1,
            self.bed_position.2,
        ) == crate::bed::BED_TILE_ID as i32
    }

    /// 源 `Player::startSleepInBed(int x, int y, int z)`（Player.cpp:75-133；PORT-NET-137）。
    ///
    /// 差异登记：
    /// - `level->dimension->isNaturalDimension()` 在 0.6.1 仅基类返回 false（无维度子类覆写）→ 条件恒假，省略；
    /// - 附近敌对检查用 `level.mobs` 的 `base_type == BASE_ENEMY` + AABB(x±8,y±5,z±8) 近似
    ///   `level->getEntitiesOfClass(MobTypes::BaseEnemy, ...)`；
    /// - `setBedOffset(direction)`（`bedOffsetX/Z` 渲染偏移）Rust Player 未建模；
    /// - `level->updateSleepingPlayerList()`（服务端名单/LevelEvent）未建模（no-op）。
    pub fn start_sleep_in_bed(&mut self, level: &mut Level, x: i32, y: i32, z: i32) -> i32 {
        if !level.is_client_side {
            if self.is_sleeping() || self.mob.health <= 0 {
                return bed_sleeping_result::OTHER_PROBLEM;
            }
            let e = &self.mob.entity;
            if (e.x - x as f32).abs() > 3.0
                || (e.y - y as f32).abs() > 4.0
                || (e.z - z as f32).abs() > 3.0
            {
                return bed_sleeping_result::TOO_FAR_AWAY;
            }
            if level.is_day() {
                return bed_sleeping_result::NOT_POSSIBLE_NOW;
            }
            let enemy_near = level.mobs.iter().any(|m| {
                let e = &m.entity;
                let base_type = super::kinds::behavior_for(e.entity_type)
                    .map(|b| b.base_type)
                    .unwrap_or(0);
                base_type == super::kinds::mob_types::BASE_ENEMY
                    && e.x >= x as f32 - 8.0
                    && e.x <= x as f32 + 8.0
                    && e.y >= y as f32 - 5.0
                    && e.y <= y as f32 + 5.0
                    && e.z >= z as f32 - 8.0
                    && e.z <= z as f32 + 8.0
            });
            if enemy_near {
                return bed_sleeping_result::NOT_SAFE;
            }
        }
        self.mob.entity.set_size(0.2, 0.2);
        self.mob.entity.height_offset = 0.2;
        if level.has_chunk_at(x, y, z) {
            let data = level.get_data(x, y, z);
            let direction = crate::bed::direction(data);
            let (mut xo, mut zo) = (0.5f32, 0.5f32);
            match direction {
                0 => zo = 0.9, // SOUTH
                1 => xo = 0.1, // WEST
                2 => zo = 0.1, // NORTH
                3 => xo = 0.9, // EAST
                _ => {}
            }
            self.mob
                .entity
                .set_pos(x as f32 + xo, y as f32 + 15.0 / 16.0, z as f32 + zo);
        } else {
            self.mob
                .entity
                .set_pos(x as f32 + 0.5, y as f32 + 1.0 / 16.0, z as f32 + 0.5);
        }
        self.player_is_sleeping = true;
        self.sleep_counter = 0;
        self.bed_position = (x, y, z);
        self.mob.entity.xd = 0.0;
        self.mob.entity.zd = 0.0;
        self.mob.entity.yd = 0.0;
        self.mob
            .entity_data
            .set(DATA_BED_POSITION_ID, DataValue::Pos(Pos::new(x, y, z)));
        self.mob
            .entity_data
            .set_flag(DATA_PLAYER_FLAGS_ID, PLAYER_SLEEP_FLAG);
        bed_sleeping_result::OK
    }

    /// 源 `Player::tick()`（Player.cpp:219-247）的睡眠部分（`super::tick()`、食物与容器分支未移植，4b-3b）：
    ///
    /// - 睡眠中：`sleepCounter++`（上限 `SLEEP_DURATION`）；非客户端时 `!checkBed()` → `stopSleepInBed(true,true,false)`、
    ///   `level->isDay()` → `stopSleepInBed(false,true,true)`；
    /// - 非睡眠且 `sleepCounter > 0`：`sleepCounter++`，到 `SLEEP_DURATION + WAKE_UP_DURATION` 归零；
    /// - `shouldSleep != isSleeping()` 的 entityData 同步（`startSleepInBed` 未移植）未建模（差异登记）。
    pub fn tick_sleep(&mut self, level: &mut Level) {
        if self.is_sleeping() {
            self.sleep_counter += 1;
            if self.sleep_counter > SLEEP_DURATION as i16 {
                self.sleep_counter = SLEEP_DURATION as i16;
            }
            if !level.is_client_side {
                if !self.check_bed(level) {
                    self.stop_sleep_in_bed(level, true, true, false);
                } else if level.is_day() {
                    self.stop_sleep_in_bed(level, false, true, true);
                }
            }
        } else if self.sleep_counter > 0 {
            self.sleep_counter += 1;
            if self.sleep_counter >= (SLEEP_DURATION + WAKE_UP_DURATION) as i16 {
                self.sleep_counter = 0;
            }
        }
    }

    /// 源 `Player::handleEntityEvent(char id)`（Player.cpp:825-831）：
    /// `USE_ITEM_COMPLETE` → `completeUsingItem()`；否则走 `Mob::handleEntityEvent`。
    pub fn handle_entity_event(&mut self, id: i32, level: &mut impl MobLevel, random: &mut Random) {
        if id == super::entity_event::USE_ITEM_COMPLETE {
            self.complete_using_item();
        } else {
            self.mob.handle_entity_event(id, level, random);
        }
    }

    /// 源 `Player::completeUsingItem()`（Player.cpp:319-351）的可移植子集。
    ///
    /// 差异登记：`startUsingItem` / `ItemInstance::useTimeDepleted` / `spawnEatParticles`
    /// 尚未移植，Rust `use_item` 恒为空 → 源 `if (!useItem.isNull())` 为假，等价 no-op；
    /// 非空 `useItem` 的完成链待物品使用系统任务卡。
    pub fn complete_using_item(&mut self) {
        // 当前 Rust 的 `use_item` 恒为空 → 源 `if (!useItem.isNull())` 为假（无动作）。
        if !self.use_item.is_null() {
            // 差异登记：非空 useItem 的完成链待物品使用系统任务卡。
        }
    }

    /// 源 `Player::resetPos(bool clearMore)`（Player.cpp:388-404）。
    /// 未睡眠时复位高度/尺寸并走 `Entity::resetPos`；`clearMore` 补满血、清死亡计时与睡眠。
    pub fn reset_pos<L: crate::collision::CollisionLevel>(&mut self, level: &L, clear_more: bool) {
        if !self.is_sleeping() {
            self.mob.entity.height_offset = 1.62;
            self.mob.entity.set_size(0.6, 1.8);
            self.mob.entity.reset_pos(level, clear_more);
        }
        self.mob.entity.invisible = false;
        if clear_more {
            self.mob.health = self.max_health();
            self.mob.death_time = 0;
            self.player_is_sleeping = false;
        }
    }

    /// 源 getMaxHealth()（:257-259）。
    pub fn max_health(&self) -> i32 {
        MAX_HEALTH
    }

    /// 源 getHeadHeight()（:652-654）。
    pub fn head_height(&self) -> f32 {
        PLAYER_HEAD_HEIGHT
    }

    /// 源 isHurt()（:661-663）。
    pub fn is_hurt(&self) -> bool {
        self.mob.health > 0 && self.mob.health < self.max_health()
    }

    /// 源 isPlayer()（:791）。
    pub fn is_player(&self) -> bool {
        true
    }

    /// 源 isShootable/isCreativeModeAllowed（:499-505）。
    pub fn is_shootable(&self) -> bool {
        true
    }
    pub fn is_creative_mode_allowed(&self) -> bool {
        true
    }

    /// 源 getWalkingSpeedModifier()（:490-492）：覆盖 Mob 的 0.7。
    pub fn walking_speed_modifier(&self) -> f32 {
        1.0
    }

    /// 源 awardKillScore(victim, score)（:495-497）。
    pub fn award_kill_score(&mut self, score: i32) {
        self.score += score;
    }

    /// 源 getScore()（:457-459）。
    pub fn score(&self) -> i32 {
        self.score
    }

    /// 源 hurt(source, dmg)（:665-694）。is_hostile：源 BaseEnemy/Arrow 判定。
    pub fn hurt(
        &mut self,
        dmg: i32,
        is_hostile: bool,
        difficulty: Difficulty,
        level: &mut impl MobLevel,
        random: &mut Random,
    ) -> bool {
        if self.abilities.invulnerable {
            return false;
        }
        self.mob.no_action_time = 0;
        if self.mob.health <= 0 {
            return false;
        }
        let mut dmg = dmg;
        if is_hostile {
            match difficulty {
                Difficulty::Peaceful => dmg = 0,
                Difficulty::Easy => dmg = dmg / 3 + 1,
                Difficulty::Hard => dmg = dmg * 3 / 2,
                Difficulty::Normal => {}
            }
        }
        if dmg == 0 {
            return false;
        }
        self.mob.hurt_base(dmg, None, level, random)
    }

    /// 源 setArmor(slot, item)（:881-887）。
    pub fn set_armor(&mut self, slot: usize, item: Option<&ItemInstance>) {
        self.armor[slot] = item.copied().unwrap_or_else(ItemInstance::null);
    }

    /// 源 getArmor(slot)（:878）。
    pub fn get_armor(&self, slot: usize) -> ItemInstance {
        self.armor[slot]
    }

    /// 源 hurtArmor(dmg)（:889-902）。
    pub fn hurt_armor(&mut self, dmg: i32) {
        let dmg = if dmg / 4 < 1 { 1 } else { dmg / 4 };
        for item in &mut self.armor {
            if !ItemInstance::is_armor_item(Some(item)) {
                continue;
            }
            item.hurt(dmg);
            if item.count == 0 {
                item.set_null();
            }
        }
    }

    /// 源 `LocalPlayer::hurtTo(int newHealth)`（LocalPlayer.cpp:334-350）。
    ///
    /// Rust 尚无 LocalPlayer 类型，暂以 `Player` 方法承接（差异登记）；
    /// `LocalPlayer::actuallyHurt` 的 GUI `closeOnPlayerHurt` 关屏分支未移植，仅保留 `Mob::actuallyHurt` 部分。
    pub fn hurt_to(&mut self, new_health: i32) {
        let dmg = self.mob.health - new_health;
        if dmg <= 0 {
            self.mob.health = new_health;
        } else {
            self.mob.last_hurt = dmg;
            self.mob.last_health = self.mob.health;
            self.mob.invulnerable_time = self.mob.invulnerable_duration;
            // 源 :344-346：bypassArmor = true; actuallyHurt(dmg); bypassArmor = false;
            self.mob.bypass_armor = true;
            self.mob.actually_hurt(dmg);
            self.mob.bypass_armor = false;
            self.mob.hurt_time = 10;
            self.mob.hurt_duration = 10;
        }
    }

    /// 源 getArmorValue()（:911-922）。
    pub fn armor_value(&self) -> i32 {
        let mut val = 0;
        for inst in self.armor.iter() {
            if !ItemInstance::is_armor_item(Some(inst)) {
                continue;
            }
            if let Some(def) = item(inst.id) {
                if let crate::item_table::ItemKind::Armor { material, slot, .. } = def.kind {
                    val += material.defense_for_slot(slot);
                }
            }
        }
        val
    }

    /// 源 getArmorTypeHash()（:904-909）。
    pub fn armor_type_hash(&self) -> i32 {
        self.armor[0].id
            + (self.armor[1].id << 8)
            + (self.armor[2].id << 16)
            + (self.armor[3].id << 24)
    }

    /// 源 die(source)（:461-476）。
    pub fn die(&mut self, has_source: bool, level: &mut impl MobLevel) {
        self.mob.die(has_source, level);
        self.mob.entity.set_size(0.2, 0.2);
        let (x, y, z) = (self.mob.entity.x, self.mob.entity.y, self.mob.entity.z);
        self.mob.entity.set_pos(x, y, z);
        self.mob.entity.yd = 0.1;
        if has_source {
            let angle = (self.mob.hurt_dir + self.mob.entity.y_rot) * mth_pi() / 180.0;
            self.mob.entity.xd = -mth_cos(angle) * 0.1;
            self.mob.entity.zd = -mth_sin(angle) * 0.1;
        } else {
            self.mob.entity.xd = 0.0;
            self.mob.entity.zd = 0.0;
        }
        self.mob.entity.height_offset = 0.1;
    }

    /// 源 travel(xa, ya) 覆写（:364-375）。委托 travel.rs 的 travel（Mob::travel）。
    pub fn travel_flying_aware(
        &mut self,
        level: &mut impl super::travel::TravelLevel,
        xa: f32,
        ya: f32,
    ) {
        if self.abilities.flying {
            let ydo = self.mob.entity.yd;
            let ofs = self.mob.flying_speed;
            self.mob.flying_speed = 0.05;
            self.mob.travel(level, xa, ya);
            self.mob.entity.yd = ydo * 0.6;
            self.mob.flying_speed = ofs;
        } else {
            self.mob.travel(level, xa, ya);
        }
    }

    /// 源 aiStep 的 PEACEFUL 回血段（:426-428）。
    #[allow(clippy::collapsible_if)] // 源为嵌套 if
    pub fn peaceful_regen(&mut self, difficulty: Difficulty) {
        if difficulty == Difficulty::Peaceful && self.mob.health < MAX_HEALTH {
            if self.mob.entity.tick_count % (12 * 20) == 0 {
                self.mob.heal(1);
            }
        }
    }

    /// 源 getRespawnPosition/setRespawnPosition（:777-789）。
    pub fn respawn_position(&self) -> (i32, i32, i32) {
        self.respawn_pos
    }

    pub fn set_respawn_position(&mut self, pos: (i32, i32, i32)) {
        self.has_respawn_position = pos.1 >= 0;
        self.respawn_pos = pos;
    }

    /// 源 hasRespawnPosition()。
    pub fn has_respawn_position(&self) -> bool {
        self.has_respawn_position
    }

    /// 源 addAdditonalSaveData（:607-631）。sleep 系统简化（差异登记）。
    pub fn add_additional_save_data(&self, entity_tag: &mut BTreeMap<String, Tag>) {
        self.mob.add_additional_save_data(entity_tag);

        // Inventory：36+9 槽 ListTag（Slot byte + ItemInstance）
        let mut item_tags: Vec<Tag> = Vec::new();
        for (i, it) in self.inventory.base.items.iter().enumerate() {
            if let Some(inst) = it {
                if !inst.is_null() {
                    let mut slot_map: BTreeMap<String, Tag> = BTreeMap::new();
                    slot_map.insert("Slot".to_string(), Tag::Byte(i as i8));
                    if let Tag::Compound(inst_map) = inst.save() {
                        for (k, v) in inst_map {
                            slot_map.insert(k, v);
                        }
                    }
                    item_tags.push(Tag::Compound(slot_map));
                }
            }
        }
        entity_tag.insert(
            "Inventory".to_string(),
            Tag::List {
                element_type: mc_core::nbt::TagType::Compound,
                items: item_tags,
            },
        );

        // Armor：4 槽
        let mut armor_tags: Vec<Tag> = Vec::new();
        for (i, it) in self.armor.iter().enumerate() {
            if !it.is_null() {
                let mut slot_map: BTreeMap<String, Tag> = BTreeMap::new();
                slot_map.insert("Slot".to_string(), Tag::Byte(i as i8));
                if let Tag::Compound(inst_map) = it.save() {
                    for (k, v) in inst_map {
                        slot_map.insert(k, v);
                    }
                }
                armor_tags.push(Tag::Compound(slot_map));
            }
        }
        entity_tag.insert(
            "Armor".to_string(),
            Tag::List {
                element_type: mc_core::nbt::TagType::Compound,
                items: armor_tags,
            },
        );

        entity_tag.insert("Dimension".to_string(), Tag::Int(self.dimension));
        entity_tag.insert("SpawnX".to_string(), Tag::Int(self.respawn_pos.0));
        entity_tag.insert("SpawnY".to_string(), Tag::Int(self.respawn_pos.1));
        entity_tag.insert("SpawnZ".to_string(), Tag::Int(self.respawn_pos.2));
    }

    /// 源 readAdditionalSaveData（:568-605）。sleep 系统简化（差异登记）。
    pub fn read_additional_save_data(&mut self, entity_tag: &BTreeMap<String, Tag>) {
        self.mob.read_additional_save_data(entity_tag);

        if let Some(Tag::List { items, .. }) = entity_tag.get("Inventory") {
            for t in items {
                if let Tag::Compound(tag) = t {
                    let slot = match tag.get("Slot") {
                        Some(Tag::Byte(v)) => (*v as u8) as usize,
                        _ => continue,
                    };
                    if slot < self.inventory.base.items.len() {
                        match ItemInstance::from_tag(&Tag::Compound(tag.clone())) {
                            Some(loaded) => self.inventory.base.items[slot] = Some(loaded),
                            None => self.inventory.base.items[slot] = None,
                        }
                    }
                }
            }
        }
        if let Some(Tag::List { items, .. }) = entity_tag.get("Armor") {
            for t in items {
                if let Tag::Compound(tag) = t {
                    let slot = match tag.get("Slot") {
                        Some(Tag::Byte(v)) => (*v as u8) as usize,
                        _ => continue,
                    };
                    if slot < NUM_ARMOR {
                        match ItemInstance::from_tag(&Tag::Compound(tag.clone())) {
                            Some(loaded) => self.armor[slot] = loaded,
                            None => self.armor[slot] = ItemInstance::null(),
                        }
                    }
                }
            }
        }
        if let Some(Tag::Int(v)) = entity_tag.get("Dimension") {
            self.dimension = *v;
        }
        let mut spawn_found = true;
        for key in ["SpawnX", "SpawnY", "SpawnZ"] {
            if !entity_tag.contains_key(key) {
                spawn_found = false;
            }
        }
        if spawn_found {
            if let (Some(Tag::Int(x)), Some(Tag::Int(y)), Some(Tag::Int(z))) = (
                entity_tag.get("SpawnX"),
                entity_tag.get("SpawnY"),
                entity_tag.get("SpawnZ"),
            ) {
                self.respawn_pos = (*x, *y, *z);
            }
        }
        self.has_respawn_position = self.respawn_pos.1 >= 0;
    }
}

/// 源 Mth::PI 的本地重导出（die 的三角用）。
fn mth_pi() -> f32 {
    mc_core::mth::PI
}
fn mth_cos(x: f32) -> f32 {
    mc_core::mth::cos(x)
}
fn mth_sin(x: f32) -> f32 {
    mc_core::mth::sin(x)
}
