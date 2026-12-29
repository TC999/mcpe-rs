//! ItemEntity 掉落物与拾取（源 world/entity/item/ItemEntity.cpp:10-211）。
//!
//! 行为规格见 docs/rewrite/tasks/PORT-WORLD-046.md。

use super::{Entity, EntityIdCounter};
use crate::collision::CollisionLevel;
use crate::entity_move::{entity_move, EntityState};
use crate::item_instance::ItemInstance;
use crate::phys::AABB;
use mc_core::nbt::Tag;
use mc_core::random::Random;
use std::collections::BTreeMap;

/// 源 ItemEntity::LIFETIME（:10）= 5 * 60 * TicksPerSecond。
pub const ITEM_LIFETIME: i32 = 5 * 60 * 20;
/// 源 EntityTypes::IdItemEntity（EntityTypes.h:24）。
pub const ITEM_ENTITY_TYPE: i32 = 64;

/// 源 ItemEntity（ItemEntity.h:13-47）。
#[derive(Debug, Clone)]
pub struct ItemEntity {
    pub entity: Entity,
    pub item: ItemInstance,
    pub age: i32,
    pub throw_time: i32,
    pub bob_offs: f32,
    pub tick_count: i32,
    pub health: i32,
    pub life_time: i32,
}

impl ItemEntity {
    /// 源 `ItemEntity(Level* level)` 默认构造（ItemEntity.cpp:36-49）：存档重建用（`EntityFactory`）。
    /// 不置坐标（由随后的 `Entity::load` 覆盖）。
    ///
    /// 差异登记（PORT-NET-153）：源 `bobOffs = Mth::random() * PI * 2`（全局随机，不入存档、纯视觉）
    /// → Rust 置 0.0，避免消耗调用方 `Random` 序列。
    pub fn new_default(counter: &EntityIdCounter) -> Self {
        let mut entity = Entity::new(counter);
        entity.entity_type = ITEM_ENTITY_TYPE;
        entity.set_size(0.25, 0.25);
        entity.height_offset = entity.bb_height / 2.0;
        entity.make_step_sound = false;
        ItemEntity {
            entity,
            item: ItemInstance::null(),
            age: 0,
            throw_time: 0,
            bob_offs: 0.0,
            tick_count: 0,
            health: 5,
            life_time: ITEM_LIFETIME,
        }
    }

    /// 源 ItemEntity(x, y, z, item) 构造（:12-34）。
    pub fn new_at(
        entity: Entity,
        x: f32,
        y: f32,
        z: f32,
        item: ItemInstance,
        random: &mut Random,
    ) -> Self {
        let mut e = entity;
        e.entity_type = ITEM_ENTITY_TYPE;
        e.set_size(0.25, 0.25);
        e.height_offset = e.bb_height / 2.0;
        e.set_pos(x, y, z);
        e.y_rot = random.next_float() * 360.0;
        e.xd = random.next_float() * 0.2 - 0.1;
        e.yd = 0.2;
        e.zd = random.next_float() * 0.2 - 0.1;
        e.make_step_sound = false;
        ItemEntity {
            entity: e,
            item,
            age: 0,
            throw_time: 0,
            bob_offs: random.next_float() * mc_core::mth::PI * 2.0,
            tick_count: 0,
            health: 5,
            life_time: ITEM_LIFETIME,
        }
    }

    /// 源 Entity::getEntityTypeId（:205-207）。
    pub fn type_id(&self) -> i32 {
        ITEM_ENTITY_TYPE
    }

    /// 源 isItemEntity（:201-203）。
    pub fn is_item_entity(&self) -> bool {
        true
    }

    /// 源 ItemEntity::tick（:56-96）。
    pub fn tick<L: CollisionLevel>(&mut self, level: &L, random: &mut Random) {
        // super::tick() = baseTick（源 Entity.cpp:463-466）
        self.entity.tick_count += 1;
        self.entity.xo = self.entity.x;
        self.entity.yo = self.entity.y;
        self.entity.zo = self.entity.z;
        if self.throw_time > 0 {
            self.throw_time -= 1;
        }
        self.entity.xo = self.entity.x;
        self.entity.yo = self.entity.y;
        self.entity.zo = self.entity.z;

        self.entity.yd -= 0.04;
        // 岩浆：上浮 + 随机水平速度（源 :65-70；随机源为 sharedRandom）
        let lava = {
            let tile = level.get_tile(
                mc_core::mth::floor(self.entity.x),
                mc_core::mth::floor(self.entity.y),
                mc_core::mth::floor(self.entity.z),
            ) as i32;
            let _ = tile;
            // 材质判断用 Tile 表；CollisionLevel 不暴露材质，这里按 lava id 判定
            matches!(
                level.get_tile(
                    mc_core::mth::floor(self.entity.x),
                    mc_core::mth::floor(self.entity.y),
                    mc_core::mth::floor(self.entity.z)
                ),
                10 | 11
            )
        };
        if lava {
            self.entity.yd = 0.2;
            self.entity.xd = (random.next_float() - random.next_float()) * 0.2;
            self.entity.zd = (random.next_float() - random.next_float()) * 0.2;
        }
        self.check_in_tile(level, random);
        self.move_entity(level);

        let mut friction = 0.98f32;
        if self.entity.on_ground {
            friction = 0.6 * 0.98;
            let t = level.get_tile(
                mc_core::mth::floor(self.entity.x),
                mc_core::mth::floor(self.entity.bb.y0) - 1,
                mc_core::mth::floor(self.entity.z),
            );
            if t > 0 {
                friction = 0.6 * 0.98; // 源 Tile::friction 默认 0.6（差异登记）
            }
        }
        self.entity.xd *= friction;
        self.entity.yd *= 0.98;
        self.entity.zd *= friction;
        if self.entity.on_ground {
            self.entity.yd *= -0.5;
        }
        self.tick_count += 1;
        self.age += 1;
        if self.age >= self.life_time {
            self.entity.remove();
        }
    }

    /// 源 Entity::move(xd, yd, zd)（走 entity_move）。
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

    /// 源 checkInTile（:131-186）：陷入实心方块时向最近空侧弹出。
    fn check_in_tile<L: CollisionLevel>(&mut self, level: &L, random: &mut Random) {
        use crate::tile_table::is_solid;
        let x_tile = mc_core::mth::floor(self.entity.x);
        let y_tile = mc_core::mth::floor(self.entity.y);
        let z_tile = mc_core::mth::floor(self.entity.z);
        let xd = self.entity.x - x_tile as f32;
        let yd = self.entity.y - y_tile as f32;
        let zd = self.entity.z - z_tile as f32;
        let solid = |x: i32, y: i32, z: i32| is_solid(level.get_tile(x, y, z));
        if solid(x_tile, y_tile, z_tile) {
            let west = !solid(x_tile - 1, y_tile, z_tile);
            let east = !solid(x_tile + 1, y_tile, z_tile);
            let up = !solid(x_tile, y_tile - 1, z_tile);
            let down = !solid(x_tile, y_tile + 1, z_tile);
            let north = !solid(x_tile, y_tile, z_tile - 1);
            let south = !solid(x_tile, y_tile, z_tile + 1);
            let mut dir = -1;
            let mut closest = 9999.0f32;
            if west && xd < closest {
                closest = xd;
                dir = 0;
            }
            if east && 1.0 - xd < closest {
                closest = 1.0 - xd;
                dir = 1;
            }
            if up && yd < closest {
                closest = yd;
                dir = 2;
            }
            if down && 1.0 - yd < closest {
                closest = 1.0 - yd;
                dir = 3;
            }
            if north && zd < closest {
                closest = zd;
                dir = 4;
            }
            // 源 :171-173 south 分支的 closest 赋值被注释（只设 dir）
            if south && 1.0 - zd < closest {
                dir = 5;
            }
            let speed = random.next_float() * 0.2 + 0.1;
            match dir {
                0 => self.entity.xd = -speed,
                1 => self.entity.xd = speed,
                2 => self.entity.yd = -speed,
                3 => self.entity.yd = speed,
                4 => self.entity.zd = -speed,
                5 => self.entity.zd = speed,
                _ => {}
            }
        }
    }

    /// 源 monster/other hurt（:103-111）：扣血、<=0 移除。
    pub fn hurt(&mut self, damage: i32) {
        self.entity.mark_hurt();
        self.health -= damage;
        if self.health <= 0 {
            self.entity.remove();
        }
    }

    /// 源 playerTouch（:113-124）：非客户端 + throwTime==0 + 玩家存活 + 入包成功 → 移除。
    /// 返回是否被拾取。
    pub fn player_touch(
        &mut self,
        is_client_side: bool,
        player_alive: bool,
        add_item: impl FnOnce(&mut ItemInstance) -> bool,
    ) -> bool {
        if is_client_side {
            return false;
        }
        if self.throw_time == 0 && player_alive && add_item(&mut self.item) {
            self.entity.remove();
            return true;
        }
        false
    }

    /// 源 addAdditonalSaveData（:188-192）。
    pub fn add_additional_save_data(&self, tag: &mut BTreeMap<String, Tag>) {
        tag.insert("Health".to_string(), Tag::Short(self.health as i16));
        tag.insert("Age".to_string(), Tag::Short(self.age as i16));
        tag.insert("Item".to_string(), self.item.save());
    }

    /// 源 readAdditionalSaveData（:194-199）。
    pub fn read_additional_save_data(&mut self, tag: &BTreeMap<String, Tag>) {
        if let Some(Tag::Short(v)) = tag.get("Health") {
            self.health = (*v as u32 & 0xff) as i32;
        }
        if let Some(Tag::Short(v)) = tag.get("Age") {
            self.age = *v as i32;
        }
        if let Some(item_tag) = tag.get("Item") {
            if let Some(loaded) = ItemInstance::from_tag(item_tag) {
                self.item = loaded;
            }
        }
    }
}

/// 玩家 AABB 与掉落物 AABB 的拾取检测（源 Player::touch 的 getEntities(this, bb.grow(1,0,1))）。
pub fn can_pickup(player_bb: &AABB, item_bb: &AABB) -> bool {
    let grown = player_bb.grow(1.0, 0.0, 1.0);
    grown.intersects(item_bb)
}
