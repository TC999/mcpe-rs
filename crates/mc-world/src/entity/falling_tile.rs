//! 源 `world/entity/item/FallingTile.{h,cpp}`（PORT-NET-093）。
//!
//! 下落的沙/砾石实体：`tick`（重力 + 摩擦 + 落地 `mayPlace/setTileAndData` 放回方块 + 5 秒超时移除）、
//! `entity_type=66`、NBT `Tile`/`Data`/`Time`。
//!
//! 差异登记：
//! - 源 `level->spawnAtLocation(tile, 1)`（落地失败 / 超时，源码中均被注释）→ 不建模（源同：注释掉无掉落）；
//! - `entityRendererId` / `getShadowHeightOffs` / `getLevel` 属渲染层或 Rust 无裸 Level 指针 → 不建模；
//! - 源 `move(xd,yd,zd)` 走 `entity_move`（同 ItemEntity/PrimedTnt 约定）；
//! - `level->addEntity(e)` 的网络 `entityAdded`（AddEntityPacket type 66）未接线（差异登记，后续卡）。

use super::{Entity, EntityIdCounter};
use crate::collision::CollisionLevel;
use crate::entity_move::{entity_move, EntityState};
use crate::level::Level;
use mc_core::mth;
use mc_core::nbt::Tag;
use std::collections::BTreeMap;

/// 源 `EntityTypes::IdFallingTile`（EntityTypes.h:27）。
pub const FALLING_TILE_ENTITY_TYPE: i32 = 66;

/// 源 `FallingTile`（FallingTile.h:11-40）。
#[derive(Debug, Clone)]
pub struct FallingTile {
    pub entity: Entity,
    pub tile: i32,
    pub data: i32,
    pub time: i32,
}

impl FallingTile {
    fn init(entity: &mut Entity) {
        entity.entity_type = FALLING_TILE_ENTITY_TYPE;
        entity.blocks_building = true;
        entity.set_size(0.98, 0.98);
        entity.height_offset = entity.bb_height / 2.0;
        entity.make_step_sound = false;
        entity.xd = 0.0;
        entity.yd = 0.0;
        entity.zd = 0.0;
    }

    /// 源 `FallingTile(Level* level)` 默认构造（FallingTile.cpp:8-14，存档/EntityFactory 用）。
    pub fn new_default(counter: &EntityIdCounter) -> Self {
        let mut entity = Entity::new(counter);
        Self::init(&mut entity);
        FallingTile {
            entity,
            tile: 0,
            data: 0,
            time: 0,
        }
    }

    /// 源 `FallingTile(Level* level, float x, float y, float z, int tile, int data)`（:16-32）。
    pub fn new_at(counter: &EntityIdCounter, x: f32, y: f32, z: f32, tile: i32, data: i32) -> Self {
        let mut entity = Entity::new(counter);
        Self::init(&mut entity);
        entity.set_pos(x, y, z);
        entity.xo = x;
        entity.x_old = x;
        entity.yo = y;
        entity.y_old = y;
        entity.zo = z;
        entity.z_old = z;
        FallingTile {
            entity,
            tile,
            data,
            time: 0,
        }
    }

    /// 源 `isPickable()`（:37-39）：`!removed`。
    pub fn is_pickable(&self) -> bool {
        !self.entity.removed
    }

    /// 源 `Entity::move(xd, yd, zd)`（走 entity_move）。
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

    /// 源 `tick()`（FallingTile.cpp:41-90）。
    /// `time == 1` 校验原方块仍在并 `setTile(0)`；落地 `onGround` → `mayPlace && setTileAndData` 放回；
    /// 否则 `time > 20*5 && !isClientSide` → `remove()`（源 `spawnAtLocation` 注释掉 → 无掉落）。
    pub fn tick(&mut self, level: &mut Level) {
        if self.tile == 0 {
            self.entity.remove();
            return;
        }
        self.entity.xo = self.entity.x;
        self.entity.yo = self.entity.y;
        self.entity.zo = self.entity.z;
        self.time += 1;

        self.entity.yd -= 0.04;
        self.move_entity(&*level);
        self.entity.xd *= 0.98;
        self.entity.yd *= 0.98;
        self.entity.zd *= 0.98;

        if !level.is_client_side {
            let xt = mth::floor(self.entity.x);
            let yt = mth::floor(self.entity.y);
            let zt = mth::floor(self.entity.z);
            if self.time == 1 {
                if level.get_tile(xt, yt, zt) == self.tile {
                    level.set_tile(xt, yt, zt, 0);
                } else {
                    self.entity.remove();
                    return;
                }
            }
            if self.entity.on_ground {
                self.entity.xd *= 0.7;
                self.entity.zd *= 0.7;
                self.entity.yd *= -0.5;
                self.entity.remove();
                if level.may_place(self.tile, xt, yt, zt, true, 1)
                    && level.set_tile_and_data(xt, yt, zt, self.tile, self.data)
                {
                    // 放回成功
                }
            } else if self.time > 20 * 5 {
                self.entity.remove();
            }
        }
    }

    /// 源 `addAdditonalSaveData`（FallingTile.cpp:103-107）：`Tile`/`Data`/`Time` 各 `putByte`。
    pub fn add_additional_save_data(&self, tag: &mut BTreeMap<String, Tag>) {
        tag.insert("Tile".to_string(), Tag::Byte(self.tile as i8));
        tag.insert("Data".to_string(), Tag::Byte(self.data as i8));
        tag.insert("Time".to_string(), Tag::Byte(self.time as i8));
    }

    /// 源 `readAdditionalSaveData`（FallingTile.cpp:109-113）。
    pub fn read_additional_save_data(&mut self, tag: &BTreeMap<String, Tag>) {
        if let Some(Tag::Byte(v)) = tag.get("Tile") {
            self.tile = *v as i32;
        }
        if let Some(Tag::Byte(v)) = tag.get("Data") {
            self.data = *v as i32;
        }
        if let Some(Tag::Byte(v)) = tag.get("Time") {
            self.time = *v as i32;
        }
    }
}
