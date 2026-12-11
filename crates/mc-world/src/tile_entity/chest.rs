//! ChestTileEntity（PORT-WORLD-031）。
//!
//! 源 world/level/tile/entity/ChestTileEntity.h/.cpp：27 槽箱子（FillingContainer 组合）、
//! shouldSave/save/load NBT、openness 开合动画状态机。邻居指针联网（大箱子 n/e/w/s）、
//! tileEvent/playSound 经 trait 钩子抽象。

use super::{tile_entity_type, TileEntityBase};
use crate::filling_container::{container_type, FillingContainer};
use crate::item_instance::ItemInstance;
use mc_core::nbt::Tag;
use std::collections::BTreeMap;

/// 源 `ItemsSize = 9*3`（ChestTileEntity.h:62）。
pub const ITEMS_SIZE: usize = 27;

/// 源 `SharedConstants::TicksPerSecond`（=20，SharedConstants.h）。
pub const TICKS_PER_SECOND: i32 = 20;

/// Level 交互钩子（邻居指针/tileEvent/playSound 属 level 层）。
pub trait ChestLevel {
    /// 源 `level->getTile(x,y,z) == Tile::chest->id`。
    fn is_chest_at(&self, _x: i32, _y: i32, _z: i32) -> bool {
        false
    }
    /// 源 `level->getTileEntity(x,y,z)`（邻居 TileEntity 指针，未移植返回 None）。
    fn chest_at(&self, _x: i32, _y: i32, _z: i32) -> Option<()> {
        None
    }
    /// 源 `level->tileEvent(x, y, z, EVENT_SET_OPEN_COUNT, openCount)`。
    fn tile_event_open_count(&mut self, _x: i32, _y: i32, _z: i32, _count: i32) {}
    /// 源 `level->playSound(...)`。
    fn play_sound(&mut self, _name: &str) {}
}

/// 无 Level 的空实现。
#[derive(Debug, Default, Clone, Copy)]
pub struct NoChestLevel;
impl ChestLevel for NoChestLevel {}

/// 源 `ChestTileEntity`（TileEntity + FillingContainer 双继承的组合）。
#[derive(Debug, Clone)]
pub struct ChestTileEntity {
    pub base: TileEntityBase,
    /// 源 FillingContainer(27, 0, CONTAINER, false)。
    pub container: FillingContainer,
    pub has_checked_neighbors: bool,
    /// 邻居指针 n/e/w/s 的存在标记（Level 卡接入后升级为实体引用）。
    pub neighbors: [bool; 4], // n, e, w, s
    pub openness: f32,
    pub o_openness: f32,
    pub open_count: i32,
    tick_interval: i32,
}

impl Default for ChestTileEntity {
    /// 源构造默认值。
    fn default() -> Self {
        Self::new()
    }
}

impl ChestTileEntity {
    /// 源构造（:7-17）。
    pub fn new() -> Self {
        ChestTileEntity {
            base: TileEntityBase::new(tile_entity_type::CHEST),
            container: FillingContainer::new(
                ITEMS_SIZE as i32,
                0,
                container_type::CONTAINER,
                false,
            ),
            has_checked_neighbors: false,
            neighbors: [false; 4],
            openness: 0.0,
            o_openness: 0.0,
            open_count: 0,
            tick_interval: 0,
        }
    }

    /// 源 `getContainerSize()`（:19-22）。
    pub fn container_size(&self) -> i32 {
        ITEMS_SIZE as i32
    }

    /// 源 `getMaxStackSize()`（:118-121）。
    pub fn max_stack_size(&self) -> i32 {
        64
    }

    /// 源 `getName()`（:66-69）。
    pub fn name(&self) -> &'static str {
        "container.chest"
    }

    /// 源 `shouldSave()`（:71-75）。
    pub fn should_save(&self) -> bool {
        self.container
            .items
            .iter()
            .any(|it| it.as_ref().map(|x| !x.is_null()).unwrap_or(false))
    }

    /// 源 `save(base)`（:99-116）。
    pub fn save(&self, base: &mut BTreeMap<String, Tag>) -> bool {
        if !self.base.save_base(base) {
            return false;
        }
        let mut item_tags: Vec<Tag> = Vec::new();
        for (i, it) in self.container.items.iter().enumerate() {
            if let Some(inst) = it {
                if !inst.is_null() {
                    let mut tag_map: BTreeMap<String, Tag> = BTreeMap::new();
                    tag_map.insert("Slot".to_string(), Tag::Byte(i as i8));
                    if let Tag::Compound(inst_map) = inst.save() {
                        for (k, v) in inst_map {
                            tag_map.insert(k, v);
                        }
                    }
                    item_tags.push(Tag::Compound(tag_map));
                }
            }
        }
        base.insert(
            "Items".to_string(),
            Tag::List {
                element_type: mc_core::nbt::TagType::Compound,
                items: item_tags,
            },
        );
        true
    }

    /// 源 `load(base)`（:77-97）：无 "Items" 键时直接 return（保留现有物品）。
    pub fn load(&mut self, base: &BTreeMap<String, Tag>) {
        self.base.load_base(base);
        let Some(Tag::List { items, .. }) = base.get("Items") else {
            return;
        };
        for t in items {
            if let Tag::Compound(tag) = t {
                let slot = match tag.get("Slot") {
                    Some(Tag::Byte(v)) => (*v as u8) as usize,
                    _ => continue,
                };
                if slot < ITEMS_SIZE {
                    match ItemInstance::from_tag(&Tag::Compound(tag.clone())) {
                        Some(loaded) => self.container.items[slot] = Some(loaded),
                        None => self.container.items[slot] = None,
                    }
                }
            }
        }
    }

    /// 源 `startOpen()`（:222-226）。
    pub fn start_open(&mut self, level: &mut impl ChestLevel, x: i32, y: i32, z: i32) {
        self.open_count += 1;
        level.tile_event_open_count(x, y, z, self.open_count);
    }

    /// 源 `stopOpen()`（:228-232）。
    pub fn stop_open(&mut self, level: &mut impl ChestLevel, x: i32, y: i32, z: i32) {
        self.open_count -= 1;
        level.tile_event_open_count(x, y, z, self.open_count);
    }

    /// 源 `triggerEvent(b0, b1)`（:215-220）：b0 == EVENT_SET_OPEN_COUNT。
    pub fn trigger_event(&mut self, b0: i32, b1: i32) {
        // ChestTile::EVENT_SET_OPEN_COUNT = 1（ChestTile.h）
        if b0 == 1 {
            self.open_count = b1;
        }
    }

    /// 源 `tick()`（:168-213）：openness 动画（音效经 trait，邻居 n/w 判断省略）。
    pub fn tick(&mut self, level: &mut impl ChestLevel, x: i32, y: i32, z: i32) {
        self.tick_interval += 1;
        if self.tick_interval >= 4 * TICKS_PER_SECOND {
            level.tile_event_open_count(x, y, z, self.open_count);
            self.tick_interval = 0;
        }

        self.o_openness = self.openness;

        let speed = 0.10f32;
        if self.open_count > 0 && self.openness == 0.0 {
            level.play_sound("random.chestopen");
        }
        if (self.open_count == 0 && self.openness > 0.0)
            || (self.open_count > 0 && self.openness < 1.0)
        {
            let old_open = self.openness;
            if self.open_count > 0 {
                self.openness += speed;
            } else {
                self.openness -= speed;
            }
            if self.openness > 1.0 {
                self.openness = 1.0;
            }
            if self.openness < 0.5 && old_open >= 0.5 {
                level.play_sound("random.chestclosed");
            }
            if self.openness < 0.0 {
                self.openness = 0.0;
            }
        }
    }
}
