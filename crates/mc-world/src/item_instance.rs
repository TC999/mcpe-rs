//! ItemInstance 完整语义（PORT-WORLD-026）。
//!
//! 源 `world/item/ItemInstance.h/.cpp`：构造族、isNull/matches/sameItem、堆叠与耐久、
//! remove、clone 族、NBT save/load（L0 三字段）。交互方法（useOn/use/snap 等）留待交互卡。

use crate::item_table::{item, ItemKind};
use mc_core::nbt::Tag;

/// 源 `ItemInstance`（ItemInstance.cpp:6-49）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemInstance {
    /// 源 `id`（完整 id；0 表示空实例）。
    pub id: i32,
    /// 源 `count`。
    pub count: i32,
    /// 源 `auxValue`。
    pub aux_value: i32,
}

/// NBT 字段名（源 ItemInstance.cpp:232-241）。
const NBT_ID: &str = "id";
const NBT_COUNT: &str = "Count";
const NBT_DAMAGE: &str = "Damage";

/// 源 `DyePowderItem::COLOR_DESCS`（DyePowderItem.cpp:14-16）。
static DYE_COLOR_DESCS: [&str; 16] = [
    "black",
    "red",
    "green",
    "brown",
    "blue",
    "purple",
    "cyan",
    "silver",
    "gray",
    "pink",
    "lime",
    "yellow",
    "lightBlue",
    "magenta",
    "orange",
    "white",
];

/// 源 `StoneSlabTile::SLAB_NAMES`（StoneSlabTile.cpp:7-9）。
static SLAB_NAMES: [&str; 6] = [
    "stone",
    "sand",
    "wood",
    "cobble",
    "brick",
    "smoothStoneBrick",
];

impl ItemInstance {
    /// 源 `ItemInstance(int id, int count, int damage)`（ItemInstance.cpp:34-36）。
    pub fn new(id: i32, count: i32, damage: i32) -> Self {
        ItemInstance {
            id,
            count,
            aux_value: damage,
        }
    }

    /// 源 `ItemInstance()`（:6-8）。
    pub fn null() -> Self {
        ItemInstance::new(0, 0, 0)
    }

    /// 源 `isNull()`（:51-53）：(id|count|auxValue) == 0。
    pub fn is_null(&self) -> bool {
        (self.id | self.count | self.aux_value) == 0
    }

    /// 源 `setNull()`（:55-57）。
    pub fn set_null(&mut self) {
        self.id = 0;
        self.count = 0;
        self.aux_value = 0;
    }

    /// 源 `remove(int count)`（:63-66）：this.count -= n，返回按**参数 n** 构造的实例。
    pub fn remove(&mut self, n: i32) -> ItemInstance {
        self.count -= n;
        ItemInstance::new(self.id, n, self.aux_value)
    }

    /// 源 `getItem()`（:260-262）：无效 id 返回 None（源返回 NULL）。
    pub fn item_def(&self) -> Option<&'static crate::item_table::ItemDef> {
        item(self.id)
    }

    /// 源 `getMaxStackSize()`（:84-86）。
    pub fn max_stack_size(&self) -> i32 {
        item(self.id).map(|d| d.max_stack).unwrap_or(0)
    }

    /// 源 `isDamageableItem()`（:97-99）：`items[id]->getMaxDamage() > 0`（非 canBeDepleted）。
    pub fn is_damageable_item(&self) -> bool {
        item(self.id).map(|d| d.max_damage > 0).unwrap_or(false)
    }

    /// 源 `isStackedByData()`（:107-109）。
    pub fn stacked_by_data(&self) -> bool {
        item(self.id).map(|d| d.stacked_by_data).unwrap_or(false)
    }

    /// 源 `isDamaged()`（:111-113）：isDamageableItem && aux > 0。
    pub fn is_damaged(&self) -> bool {
        self.is_damageable_item() && self.aux_value > 0
    }

    /// 源 `getDamageValue()`（:115-117）。
    pub fn damage_value(&self) -> i32 {
        self.aux_value
    }

    /// 源 `getAuxValue()`（:119-121）。
    pub fn aux(&self) -> i32 {
        self.aux_value
    }

    /// 源 `setAuxValue(int)`（:122-124）。
    pub fn set_aux(&mut self, value: i32) {
        self.aux_value = value;
    }

    /// 源 `getMaxDamage()`（:126-128）。
    pub fn max_damage(&self) -> i32 {
        item(self.id).map(|d| d.max_damage).unwrap_or(0)
    }

    /// 源 `isStackable()` 成员版（:88-90）。
    pub fn is_stackable(&self) -> bool {
        self.max_stack_size() > 1 && (!self.is_damageable_item() || !self.is_damaged())
    }

    /// 源静态 `isStackable(a, b)`（:92-95）。
    pub fn instances_stackable(a: Option<&ItemInstance>, b: Option<&ItemInstance>) -> bool {
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        a.id == b.id && b.is_stackable() && (!b.stacked_by_data() || a.aux_value == b.aux_value)
    }

    /// 源 `hurt(int i)`（:130-140）。
    pub fn hurt(&mut self, i: i32) {
        if !self.is_damageable_item() {
            return;
        }
        self.aux_value += i;
        if self.aux_value > self.max_damage() {
            self.count -= 1;
            if self.count < 0 {
                self.count = 0;
            }
            self.aux_value = 0;
        }
    }

    /// 家族 hurtEnemy 消耗：Digger=2、Weapon=1、其余=0（Item.h:296-297 默认无操作；
    /// DiggerItem.h:24-27 hurt(2)；WeaponItem.h:37-40 hurt(1)）。
    fn hurt_enemy_cost(&self) -> i32 {
        match self.item_def().map(|d| &d.kind) {
            Some(ItemKind::Shovel { .. } | ItemKind::Pickaxe { .. } | ItemKind::Hatchet { .. }) => {
                2
            }
            Some(ItemKind::Weapon { .. }) => 1,
            _ => 0,
        }
    }

    /// 源 `hurtEnemy(mob)`（:142-144）。
    pub fn hurt_enemy(&mut self) {
        self.hurt(self.hurt_enemy_cost());
    }

    /// 家族 mineBlock 消耗（DiggerItem.h:30-33 hurt(1),true；WeaponItem.h:42-45 hurt(2),true；
    /// ShearsItem.h:24-30 leaves/web → hurt(1),true；基类默认 false）。返回是否消耗耐久。
    fn mine_block_cost(&self, tile_id: u8) -> Option<i32> {
        match self.item_def().map(|d| &d.kind) {
            Some(ItemKind::Shovel { .. } | ItemKind::Pickaxe { .. } | ItemKind::Hatchet { .. }) => {
                Some(1)
            }
            Some(ItemKind::Weapon { .. }) => Some(2),
            Some(ItemKind::Shears) if tile_id == 18 || tile_id == 30 => Some(1),
            _ => None,
        }
    }

    /// 源 `mineBlock(tile, x, y, z)`（:146-148）；坐标未参与逻辑，参数省略。
    pub fn mine_block(&mut self, tile_id: u8) {
        if let Some(i) = self.mine_block_cost(tile_id) {
            self.hurt(i);
        }
    }

    /// 源 `getAttackDamage(entity)`（:150-152）；entity 参数源实现未使用。
    pub fn attack_damage(&self) -> i32 {
        item(self.id).map(|d| d.attack_damage()).unwrap_or(1)
    }

    /// 源 `canDestroySpecial(tile)`（:154-156）。
    pub fn can_destroy_special(&self, tile_id: u8) -> bool {
        item(self.id)
            .map(|d| d.can_destroy_special(tile_id))
            .unwrap_or(false)
    }

    /// 源 `matches(b)` 成员版（:225-229）：id/count/aux 全等。
    pub fn matches(&self, b: &ItemInstance) -> bool {
        self.id == b.id && self.count == b.count && self.aux_value == b.aux_value
    }

    /// 源静态 `matches(a, b)`（:170-174）。
    pub fn matches_opt(a: Option<&ItemInstance>, b: Option<&ItemInstance>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => a.matches(b),
            _ => false,
        }
    }

    /// 源静态 `matchesNulls(a, b)`（:177-183）。
    pub fn matches_nulls(a: Option<&ItemInstance>, b: Option<&ItemInstance>) -> bool {
        let a_null = a.map(|x| x.is_null()).unwrap_or(true);
        let b_null = b.map(|x| x.is_null()).unwrap_or(true);
        match (a_null, b_null) {
            (true, true) => true,
            (false, false) => a.unwrap().matches(b.unwrap()),
            _ => false,
        }
    }

    /// 源 `sameItem(b)`（:192-194）：忽略 count。
    pub fn same_item(&self, b: &ItemInstance) -> bool {
        self.id == b.id && self.aux_value == b.aux_value
    }

    /// 源 `copy()`（:165-167）。
    pub fn copy(&self) -> ItemInstance {
        ItemInstance::new(self.id, self.count, self.aux_value)
    }

    /// 源静态 `clone(item)`（:215-217）。
    pub fn clone_opt(item: Option<&ItemInstance>) -> Option<ItemInstance> {
        item.copied()
    }

    /// 源静态 `cloneSafe(item)`（:220-222）。
    pub fn clone_safe(item: Option<&ItemInstance>) -> ItemInstance {
        item.copied().unwrap_or_else(ItemInstance::null)
    }

    /// 源 `isArmorItem(instance)`（:283-292）。
    pub fn is_armor_item(instance: Option<&ItemInstance>) -> bool {
        instance
            .and_then(|x| item(x.id))
            .map(|d| matches!(d.kind, ItemKind::Armor { .. }))
            .unwrap_or(false)
    }

    /// 源 `getDescriptionId()`（ItemInstance.cpp:196-198）。
    ///
    /// `id ? Item::items[id]->getDescriptionId(this) : "EmptyItemInstance"`：虚派发到
    /// `Item::getDescriptionId(const ItemInstance*) const` 的覆写：
    /// - TileItem（含 AuxData/Sapling/Leaf 子类）：`Tile::tiles[tileId]->getDescriptionId()`
    ///   → `tile_table::tile_description_id(tileId)`；
    /// - ClothTileItem：`tile.cloth` + "." + COLOR_DESCS[(~aux) & 0xf]
    ///   （ClothTileItem.h:32-34）；
    /// - StoneSlabTileItem：`tile.stoneSlab` + "." + SLAB_NAMES[clamp(aux,0,5)]
    ///   （StoneSlabTileItem.h:35-41）；
    /// - DyePowderItem：`item.dyePowder` + "." + COLOR_DESCS[clamp(aux,0,15)]
    ///   （DyePowderItem.cpp:35-39）；
    /// - 其余（含 CoalItem：源 CoalItem.h:21 的 `getDescriptionId(ItemInstance*)`
    ///   不带 `const`，不构成对虚函数的覆写，经 `Item*` 调用走基类实现）返回
    ///   `Item::descriptionId`（item_table 的 `desc_id`）。
    pub fn description_id(&self) -> String {
        if self.id == 0 {
            return "EmptyItemInstance".to_string();
        }
        let Some(def) = item(self.id) else {
            return String::new();
        };
        match def.kind {
            ItemKind::Tile { parent } | ItemKind::AuxTile { parent } => {
                crate::tile_table::tile_description_id(parent as u8).to_string()
            }
            ItemKind::SaplingTile | ItemKind::LeafTile => {
                crate::tile_table::tile_description_id(def.id as u8).to_string()
            }
            ItemKind::ClothTile => {
                let idx = ((!self.aux_value) & 0xf) as usize;
                format!("tile.cloth.{}", DYE_COLOR_DESCS[idx])
            }
            ItemKind::SlabTile => {
                let mut aux = self.aux_value;
                if aux < 0 || aux as usize >= SLAB_NAMES.len() {
                    aux = 0;
                }
                format!("tile.stoneSlab.{}", SLAB_NAMES[aux as usize])
            }
            ItemKind::DyePowder => {
                let idx = self.aux_value.clamp(0, 15) as usize;
                format!("item.dyePowder.{}", DYE_COLOR_DESCS[idx])
            }
            _ => def.desc_id.to_string(),
        }
    }

    /// 源 save(compoundTag)（:231-236）：putShort(id) + putByte(Count) + putShort(Damage)。
    pub fn save(&self) -> Tag {
        let mut map = std::collections::BTreeMap::new();
        map.insert(NBT_ID.to_string(), Tag::Short(self.id as i16));
        map.insert(NBT_COUNT.to_string(), Tag::Byte(self.count as i8));
        map.insert(NBT_DAMAGE.to_string(), Tag::Short(self.aux_value as i16));
        Tag::Compound(map)
    }
    /// 源 load(compoundTag)（:238-242）：Count 按 unsigned char 截断。
    pub fn load(&mut self, tag: &Tag) {
        let Tag::Compound(map) = tag else {
            return;
        };
        if let Some(Tag::Short(v)) = map.get(NBT_ID) {
            self.id = *v as i32;
        }
        if let Some(Tag::Byte(v)) = map.get(NBT_COUNT) {
            self.count = (*v as u8) as i32;
        }
        if let Some(Tag::Short(v)) = map.get(NBT_DAMAGE) {
            self.aux_value = *v as i32;
        }
    }
    /// 源 fromTag(tag)（:250-258）：无效 id 返回 None（源 delete + NULL）。
    pub fn from_tag(tag: &Tag) -> Option<ItemInstance> {
        let mut inst = ItemInstance::null();
        inst.load(tag);
        item(inst.id)?;
        Some(inst)
    }
}
