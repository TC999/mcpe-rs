//! 实体工厂（源 `world/entity/EntityFactory.cpp`；PORT-NET-153）。
//!
//! 存档 `entities.dat` 的 `Entities` 段逐条经本模块重建为具体实体：
//! `id < 64` → Mob（`mob_spawner::create_mob` = 源 `MobFactory::CreateMob`）；
//! 64/65/66 → ItemEntity / PrimedTnt / FallingTile（源 `CreateEntity`）。
//!
//! 差异登记：
//! - 源 `CreateEntity` 另有 Arrow / ThrownEgg / Snowball / Painting（未移植）→ 返回 `None`；
//! - 源 `Mth::random()` 为全局静态序列 → 本模块用调用方传入的 `Random`（同 PORT-WORLD-039 约定），
//!   仅影响 Mob 构造的初始 yRot 等，随后被 `load` 覆盖；
//! - 源 `e->load(tag)` 的布尔返回值在源中未被检查 → 本模块同样忽略。

use super::falling_tile::{FallingTile, FALLING_TILE_ENTITY_TYPE};
use super::item::{ItemEntity, ITEM_ENTITY_TYPE};
use super::mob::Mob;
use super::primed_tnt::{PrimedTnt, PRIMED_TNT_ENTITY_TYPE};
use super::EntityIdCounter;
use crate::item_table;
use crate::mob_spawner;
use mc_core::nbt::Tag;
use mc_core::random::Random;
use std::collections::BTreeMap;

/// 源 `EntityFactory::loadEntity` 的返回：重建后的具体实体（源 `Entity*`）。
pub enum LoadedEntity {
    /// `Mob` 结构体较大（约 2.9KB），装箱以避免枚举尺寸被最大分支支配（clippy::large_enum_variant）。
    Mob(Box<Mob>),
    Item(ItemEntity),
    PrimedTnt(PrimedTnt),
    FallingTile(FallingTile),
}

/// 源 `EntityFactory::loadEntity(CompoundTag* tag, Level* level)`（EntityFactory.cpp:26-57）。
///
/// 无 `id` / 负数 id / 未移植类型 / ItemEntity 物品非法 → `None`（源返回 NULL，调用方丢弃）。
pub fn load_entity(
    tag: &BTreeMap<String, Tag>,
    counter: &EntityIdCounter,
    random: &mut Random,
) -> Option<LoadedEntity> {
    // 源 :29 `if (!tag->contains("id")) return NULL;`
    let id = match tag.get("id") {
        Some(Tag::Int(v)) => *v,
        _ => return None,
    };
    // 源 :34-35 `if (id < 0) LOGE(...)` → 不创建实体
    if id < 0 {
        return None;
    }
    // 源 :36-37 `id < 64` → MobFactory::CreateMob（未知 mob 类型 → NULL）
    if id < 64 {
        let mut mob = mob_spawner::create_mob(id, counter, random)?;
        // 源 :43 `e->load(tag)`（Entity::load + Mob::readAdditionalSaveData）
        mob.load(tag);
        return Some(LoadedEntity::Mob(Box::new(mob)));
    }
    // 源 :38-39 `else e = CreateEntity(id, level)`
    Some(match id {
        ITEM_ENTITY_TYPE => {
            let mut it = ItemEntity::new_default(counter);
            it.entity.load(tag);
            it.read_additional_save_data(tag);
            // 源 :46-53 的 fixes：`item.isNull() || item.id < 0 || !Item::items[item.id]` → delete + NULL
            if it.item.is_null() || it.item.id < 0 || item_table::item(it.item.id).is_none() {
                return None;
            }
            LoadedEntity::Item(it)
        }
        PRIMED_TNT_ENTITY_TYPE => {
            let mut tnt = PrimedTnt::new_default(counter);
            tnt.entity.load(tag);
            tnt.read_additional_save_data(tag);
            LoadedEntity::PrimedTnt(tnt)
        }
        FALLING_TILE_ENTITY_TYPE => {
            let mut ft = FallingTile::new_default(counter);
            ft.entity.load(tag);
            ft.read_additional_save_data(tag);
            LoadedEntity::FallingTile(ft)
        }
        _ => return None,
    })
}
