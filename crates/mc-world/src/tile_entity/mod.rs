//! TileEntity 基座与熔炉（PORT-WORLD-030）。
//!
//! 源 world/level/tile/entity/：TileEntity 基座（type/位置/NBT id 映射）、
//! FurnaceRecipes（13 条烧炼表）、FurnaceTileEntity（tick 状态机 + NBT）。
//! Chest/NetherReactor/Sign TileEntity 与 Level 写入交互属后续卡。

use crate::item_instance::ItemInstance;
use crate::storage::entities_dat::StoredTileEntity;
use mc_core::nbt::Tag;
use std::collections::BTreeMap;

/// 源 TileEntityType（TileEntity.h:16-23）。
pub mod chest;
pub mod nether_reactor;
pub mod sign;
pub mod tile_entity_type {
    pub const UNDEFINED: i32 = 0;
    pub const FURNACE: i32 = 1;
    pub const CHEST: i32 = 2;
    pub const NETHER_REACTOR: i32 = 3;
    pub const SIGN: i32 = 4;
}

/// 源 `Tile::isEntityTile[t]`（EntityTile.cpp:27-36 构造置位；Tile.cpp:205-263 的 EntityTile 子类：
/// ChestTile 54、FurnaceTile 61/62、SignTile 63、wallSign 68、NetherReactor 247）。
/// 用于 `Level::getTileEntity` 的懒创建与 `EntityTile::triggerEvent` 判定（PORT-NET-084）。
pub fn is_entity_tile(tile: i32) -> bool {
    matches!(tile, 54 | 61 | 62 | 63 | 68 | 247)
}

/// 按 EntityTile 类型创建对应 TileEntity 默认实例（源 `EntityTile::newTileEntity()` 各覆写）。
pub fn new_tile_entity_for_tile(tile: i32) -> Option<StoredTileEntity> {
    match tile {
        54 => Some(StoredTileEntity::Chest(Box::default())),
        61 | 62 => Some(StoredTileEntity::Furnace(Box::default())),
        63 | 68 => Some(StoredTileEntity::Sign(Box::default())),
        247 => Some(StoredTileEntity::NetherReactor(Box::default())),
        _ => None,
    }
}

/// 源 TileEntity::initTileEntities 的类型名映射（TileEntity.cpp:35-50）。
pub fn type_id_to_name(type_id: i32) -> Option<&'static str> {
    match type_id {
        tile_entity_type::FURNACE => Some("Furnace"),
        tile_entity_type::CHEST => Some("Chest"),
        tile_entity_type::NETHER_REACTOR => Some("NetherReactor"),
        tile_entity_type::SIGN => Some("Sign"),
        _ => None,
    }
}

/// 源 TileEntity 基座数据（TileEntity.h:74-94；Level 指针省略）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileEntityBase {
    pub type_id: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// 源 data（-1 = 未缓存）。
    pub data: i32,
    /// 源 remove。
    pub removed: bool,
}

impl TileEntityBase {
    /// 源构造（TileEntity.cpp:57-67）。
    pub fn new(type_id: i32) -> Self {
        TileEntityBase {
            type_id,
            x: 0,
            y: 0,
            z: 0,
            data: -1,
            removed: false,
        }
    }

    /// 源 TileEntity::save 基础段（:77-89）：id 字符串 + x/y/z。
    pub fn save_base(&self, tag: &mut BTreeMap<String, Tag>) -> bool {
        let Some(name) = type_id_to_name(self.type_id) else {
            return false;
        };
        tag.insert("id".to_string(), Tag::String(name.to_string()));
        tag.insert("x".to_string(), Tag::Int(self.x));
        tag.insert("y".to_string(), Tag::Int(self.y));
        tag.insert("z".to_string(), Tag::Int(self.z));
        true
    }

    /// 源 TileEntity::load 基础段（:69-75）。
    pub fn load_base(&mut self, tag: &BTreeMap<String, Tag>) {
        if let Some(Tag::Int(v)) = tag.get("x") {
            self.x = *v;
        }
        if let Some(Tag::Int(v)) = tag.get("y") {
            self.y = *v;
        }
        if let Some(Tag::Int(v)) = tag.get("z") {
            self.z = *v;
        }
    }
}

/// NBT 键名（源 FurnaceTileEntity.cpp:98-110）。
mod nbt_keys {
    pub const BURN_TIME: &str = "BurnTime";
    pub const COOK_TIME: &str = "CookTime";
    pub const ITEMS: &str = "Items";
    pub const SLOT: &str = "Slot";
}

/// 源 FurnaceRecipes（FurnaceRecipes.cpp:36-58，13 条；insert 不覆盖）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FurnaceRecipes {
    recipes: BTreeMap<i32, (i32, i32, i32)>,
}

impl FurnaceRecipes {
    /// 源构造（FurnaceRecipes.cpp:36-58）。
    pub fn init() -> Self {
        let mut r = FurnaceRecipes::default();
        // (输入 id, 输出 id, 输出 count, 输出 aux)
        let entries: [(i32, i32, i32, i32); 13] = [
            (15, 265, 1, 0),  // ironOre -> ironIngot
            (14, 266, 1, 0),  // goldOre -> goldIngot
            (56, 264, 1, 0),  // emeraldOre -> emerald
            (12, 20, 1, 0),   // sand -> glass
            (319, 320, 1, 0), // porkChop_raw -> cooked
            (363, 364, 1, 0), // beef_raw -> cooked
            (365, 366, 1, 0), // chicken_raw -> cooked
            (4, 1, 1, 0),     // stoneBrick -> rock
            (337, 336, 1, 0), // clay -> brick
            (81, 351, 1, 2),  // cactus -> dye GREEN
            (40, 351, 1, 1),  // mushroom2 -> dye RED
            (17, 263, 1, 1),  // treeTrunk -> charcoal
            (87, 405, 1, 0),  // netherrack -> netherbrick
        ];
        for (input, out_id, out_count, out_aux) in entries {
            r.add_furnace_recipe(input, (out_id, out_count, out_aux));
        }
        r
    }

    /// 源 addFurnaceRecipe（:15-18）：insert 不覆盖。
    pub fn add_furnace_recipe(&mut self, item_id: i32, result: (i32, i32, i32)) {
        self.recipes.entry(item_id).or_insert(result);
    }

    /// 源 isFurnaceItem（:20-23）。
    pub fn is_furnace_item(&self, item_id: i32) -> bool {
        self.recipes.contains_key(&item_id)
    }

    /// 源 getResult（:25-29）。
    pub fn get_result(&self, item_id: i32) -> Option<(i32, i32, i32)> {
        self.recipes.get(&item_id).copied()
    }

    /// 源 getRecipes()。
    pub fn recipes(&self) -> &BTreeMap<i32, (i32, i32, i32)> {
        &self.recipes
    }
}

/// 源 FurnaceTileEntity::BURN_INTERVAL（FurnaceTileEntity.h:17）。
pub const BURN_INTERVAL: i32 = 200;

impl Default for FurnaceTileEntity {
    /// 源构造默认值（与 new() 一致）。
    fn default() -> Self {
        Self::new()
    }
}

/// 槽位常量（FurnaceTileEntity.h:66-68）。
pub const SLOT_INGREDIENT: usize = 0;
pub const SLOT_FUEL: usize = 1;
pub const SLOT_RESULT: usize = 2;

/// Level 交互钩子（源 tick 中 level->isClientSide / FurnaceTile::setLit / setChanged）。
pub trait FurnaceLevel {
    /// 源 level->isClientSide。
    fn is_client_side(&self) -> bool;
    /// 源 FurnaceTile::setLit(lit, level, x, y, z)。
    fn set_lit(&mut self, lit: bool, x: i32, y: i32, z: i32);
    /// 源 setChanged()。
    fn on_changed(&mut self);
}

/// 无 Level 的空实现（headless 测试/纯逻辑用）。
#[derive(Debug, Default, Clone, Copy)]
pub struct NoLevel;
impl FurnaceLevel for NoLevel {
    fn is_client_side(&self) -> bool {
        false
    }
    fn set_lit(&mut self, _lit: bool, _x: i32, _y: i32, _z: i32) {}
    fn on_changed(&mut self) {}
}

/// 源 FurnaceTileEntity（值数组 3 槽 + 状态机）。
#[derive(Debug, Clone, PartialEq)]
pub struct FurnaceTileEntity {
    pub base: TileEntityBase,
    pub lit_time: i32,
    pub lit_duration: i32,
    pub tick_count: i32,
    /// 源 ItemInstance items[3]——值数组，空槽 = isNull 实例。
    pub items: [ItemInstance; 3],
    finished: bool,
    can_be_finished: bool,
}

impl FurnaceTileEntity {
    /// 源构造（:13-23）。
    pub fn new() -> Self {
        FurnaceTileEntity {
            base: TileEntityBase::new(tile_entity_type::FURNACE),
            lit_time: 0,
            lit_duration: 0,
            tick_count: 0,
            items: [
                ItemInstance::null(),
                ItemInstance::null(),
                ItemInstance::null(),
            ],
            finished: false,
            can_be_finished: false,
        }
    }

    /// 源 getItem(slot)（:29-31）——值语义拷贝。
    pub fn get_item(&self, slot: usize) -> ItemInstance {
        self.items[slot]
    }

    /// 源 setItem(slot, item)（:48-53）：count 钳 64。
    pub fn set_item(&mut self, slot: usize, item: Option<&ItemInstance>) {
        self.items[slot] = item.copied().unwrap_or_else(ItemInstance::null);
        if let Some(it) = item {
            if it.count > self.max_stack_size() {
                self.items[slot].count = self.max_stack_size();
            }
        }
    }

    /// 源 removeItem(slot, count)（:33-46）。
    pub fn remove_item(&mut self, slot: usize, count: i32) -> ItemInstance {
        if !self.items[slot].is_null() {
            if self.items[slot].count <= count {
                let item = self.items[slot];
                self.items[slot].set_null();
                return item;
            }
            let removed = self.items[slot].remove(count);
            if self.items[slot].count == 0 {
                self.items[slot].set_null();
            }
            return removed;
        }
        ItemInstance::null()
    }

    /// 源 getMaxStackSize()（:114-116）= LARGE_MAX_STACK_SIZE。
    pub fn max_stack_size(&self) -> i32 {
        64
    }

    /// 源 getContainerSize()（:118-120）。
    pub fn container_size(&self) -> i32 {
        3
    }

    /// 源 shouldSave()（:59-64）。
    pub fn should_save(&self) -> bool {
        if self.lit_time > 0 {
            return true;
        }
        self.items.iter().any(|it| !it.is_null())
    }

    /// 源 getBurnProgress(max)（:122-124）。
    pub fn burn_progress(&self, max: i32) -> i32 {
        self.tick_count * max / BURN_INTERVAL
    }

    /// 源 getLitProgress(max)（:126-129）。
    pub fn lit_progress(&self, max: i32) -> i32 {
        let dur = if self.lit_duration == 0 {
            BURN_INTERVAL
        } else {
            self.lit_duration
        };
        self.lit_time * max / dur
    }

    /// 源 isLit()（:131-133）。
    pub fn is_lit(&self) -> bool {
        self.lit_time > 0
    }

    /// 源 isFinished()（:182-185）。
    pub fn is_finished(&self) -> bool {
        self.can_be_finished && self.finished
    }

    /// 源 isSlotEmpty(slot)（:248-251）。
    pub fn is_slot_empty(&self, slot: usize) -> bool {
        self.items[slot].is_null()
    }

    /// 源 tick()（:135-180）。
    pub fn tick(&mut self, level: &mut impl FurnaceLevel, recipes: &FurnaceRecipes) {
        let was_lit = self.lit_time > 0;
        let mut changed = false;
        if self.lit_time > 0 {
            self.lit_time -= 1;
        }

        if !level.is_client_side() {
            if self.lit_time == 0 && self.can_burn(recipes) {
                self.lit_duration = self.get_burn_duration(&self.items[SLOT_FUEL]);
                self.lit_time = self.lit_duration;
                if self.lit_time > 0 {
                    changed = true;
                    if !self.items[SLOT_FUEL].is_null() {
                        self.items[SLOT_FUEL].count -= 1;
                        if self.items[SLOT_FUEL].count == 0 {
                            self.items[SLOT_FUEL].set_null();
                        }
                    }
                }
            }

            if self.is_lit() && self.can_burn(recipes) {
                self.tick_count += 1;
                if self.tick_count == BURN_INTERVAL {
                    self.tick_count = 0;
                    self.burn(recipes);
                    changed = true;
                }
            } else {
                self.tick_count = 0;
            }

            if was_lit != (self.lit_time > 0) {
                changed = true;
                level.set_lit(self.lit_time > 0, self.base.x, self.base.y, self.base.z);
            }
        }

        if changed {
            level.on_changed();
        } else if !was_lit {
            self.finished = true;
        }
    }

    /// 源 burn()（:188-196）。
    pub fn burn(&mut self, recipes: &FurnaceRecipes) {
        if !self.can_burn(recipes) {
            return;
        }
        let Some(result) = recipes.get_result(self.items[SLOT_INGREDIENT].id) else {
            return;
        };
        let (rid, rcount, raux) = result;
        if self.items[SLOT_RESULT].is_null() {
            self.items[SLOT_RESULT] = ItemInstance::new(rid, rcount, raux);
        } else if self.items[SLOT_RESULT].id == rid {
            self.items[SLOT_RESULT].count += 1;
        }
        self.items[SLOT_INGREDIENT].count -= 1;
        if self.items[SLOT_INGREDIENT].count <= 0 {
            self.items[SLOT_INGREDIENT].set_null();
        }
    }

    /// 源 canBurn()（:214-223）。
    pub fn can_burn(&self, recipes: &FurnaceRecipes) -> bool {
        if self.items[SLOT_INGREDIENT].is_null() {
            return false;
        }
        let Some(result) = recipes.get_result(self.items[SLOT_INGREDIENT].id) else {
            return false;
        };
        if self.items[SLOT_RESULT].is_null() {
            return true;
        }
        if !self.items[SLOT_RESULT].same_item(&ItemInstance::new(result.0, result.1, result.2)) {
            return false;
        }
        let result_max = crate::item_table::item(result.0)
            .map(|d| d.max_stack)
            .unwrap_or(0);
        if self.items[SLOT_RESULT].count < self.max_stack_size()
            && self.items[SLOT_RESULT].count < self.items[SLOT_RESULT].max_stack_size()
        {
            return true;
        }
        if self.items[SLOT_RESULT].count < result_max {
            return true;
        }
        false
    }

    /// 源静态 getBurnDuration(item)（:226-241）。
    pub fn get_burn_duration(&self, item: &ItemInstance) -> i32 {
        if item.is_null() {
            return 0;
        }
        let id = item.id;
        if id < 256 {
            if let Some(t) = crate::tile_table::tile(id as u8) {
                if t.material == crate::material::materials::WOOD {
                    return BURN_INTERVAL * 3 / 2;
                }
            }
        }
        if id == 280 {
            return BURN_INTERVAL / 2;
        }
        if id == 263 {
            return BURN_INTERVAL * 8;
        }
        0
    }

    /// 源静态 isFuel(item)（:243-246）。
    pub fn is_fuel(&self, item: &ItemInstance) -> bool {
        self.get_burn_duration(item) > 0
    }

    /// 源 save(base)（:94-112）：BurnTime/CookTime + Items ListTag。
    pub fn save(&self, base: &mut BTreeMap<String, Tag>) -> bool {
        if !self.base.save_base(base) {
            return false;
        }
        base.insert(
            nbt_keys::BURN_TIME.to_string(),
            Tag::Short(self.lit_time as i16),
        );
        base.insert(
            nbt_keys::COOK_TIME.to_string(),
            Tag::Short(self.tick_count as i16),
        );
        let mut item_tags: Vec<Tag> = Vec::new();
        for (i, it) in self.items.iter().enumerate() {
            if !it.is_null() {
                let mut tag_map: BTreeMap<String, Tag> = BTreeMap::new();
                tag_map.insert(nbt_keys::SLOT.to_string(), Tag::Byte(i as i8));
                if let Tag::Compound(inst_map) = it.save() {
                    for (k, v) in inst_map {
                        tag_map.insert(k, v);
                    }
                }
                item_tags.push(Tag::Compound(tag_map));
            }
        }
        base.insert(
            nbt_keys::ITEMS.to_string(),
            Tag::List {
                element_type: mc_core::nbt::TagType::Compound,
                items: item_tags,
            },
        );
        true
    }

    /// 源 load(base)（:66-92）。
    pub fn load(&mut self, base: &BTreeMap<String, Tag>) {
        self.base.load_base(base);
        let empty_items: Vec<Tag> = Vec::new();
        let list: &[Tag] = match base.get(nbt_keys::ITEMS) {
            Some(Tag::List { items, .. }) => items,
            _ => &empty_items,
        };
        for i in 0..3 {
            self.items[i].set_null();
        }
        for t in list {
            if let Tag::Compound(tag) = t {
                let slot = match tag.get(nbt_keys::SLOT) {
                    Some(Tag::Byte(v)) => *v as i32,
                    _ => continue,
                };
                if (0..3).contains(&slot) {
                    match ItemInstance::from_tag(&Tag::Compound(tag.clone())) {
                        Some(loaded) => self.items[slot as usize] = loaded,
                        None => self.items[slot as usize].set_null(),
                    }
                }
            }
        }
        if let Some(Tag::Short(v)) = base.get(nbt_keys::BURN_TIME) {
            self.lit_time = *v as i32;
        }
        if let Some(Tag::Short(v)) = base.get(nbt_keys::COOK_TIME) {
            self.tick_count = *v as i32;
        }
        self.lit_duration = self.get_burn_duration(&self.items[SLOT_FUEL]);
    }
}
