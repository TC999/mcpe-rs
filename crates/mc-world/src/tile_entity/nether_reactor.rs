//! NetherReactorTileEntity 存档字段（PORT-WORLD-043）。
//!
//! 源 world/level/tile/entity/NetherReactorTileEntity.cpp:75-96：save/load 的
//! IsInitialized / Progress / HasFinished 三字段；反应堆运行逻辑（buildDome/tick 等）
//! 属后续卡（差异登记）。

use super::{tile_entity_type, TileEntityBase};
use mc_core::nbt::Tag;
use std::collections::BTreeMap;

/// NBT 键（源 :77-88）。
pub mod nbt_keys {
    pub const IS_INITIALIZED: &str = "IsInitialized";
    pub const PROGRESS: &str = "Progress";
    pub const HAS_FINISHED: &str = "HasFinished";
}

/// 源 NetherReactorTileEntity 存档子集（TileEntity + 3 字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetherReactorTileEntity {
    pub base: TileEntityBase,
    pub is_initialized: bool,
    pub has_finished: bool,
    pub cur_level: i32,
    pub progress: i16,
}

impl Default for NetherReactorTileEntity {
    fn default() -> Self {
        Self::new()
    }
}

impl NetherReactorTileEntity {
    /// 源构造（:13-19）：isInitialized=false、progress=0、curLevel=0、hasFinished=false。
    pub fn new() -> Self {
        NetherReactorTileEntity {
            base: TileEntityBase::new(tile_entity_type::NETHER_REACTOR),
            is_initialized: false,
            has_finished: false,
            cur_level: 0,
            progress: 0,
        }
    }

    /// 源 shouldSave()（:21-23）：恒 true。
    pub fn should_save(&self) -> bool {
        true
    }

    /// 源 save(tag)（:84-92）。level->setNightMode 属 Level 层（差异登记）。
    pub fn save(&self, tag: &mut BTreeMap<String, Tag>) -> bool {
        if !self.base.save_base(tag) {
            return false;
        }
        tag.insert(
            nbt_keys::IS_INITIALIZED.to_string(),
            Tag::Byte(self.is_initialized as i8),
        );
        tag.insert(nbt_keys::PROGRESS.to_string(), Tag::Short(self.progress));
        tag.insert(
            nbt_keys::HAS_FINISHED.to_string(),
            Tag::Byte(self.has_finished as i8),
        );
        true
    }

    /// 源 load(tag)（:75-82）：IsInitialized=false 时 **不读** Progress/HasFinished。
    pub fn load(&mut self, tag: &BTreeMap<String, Tag>) {
        self.base.load_base(tag);
        self.is_initialized =
            matches!(tag.get(nbt_keys::IS_INITIALIZED), Some(Tag::Byte(v)) if *v != 0);
        if self.is_initialized {
            if let Some(Tag::Short(v)) = tag.get(nbt_keys::PROGRESS) {
                self.progress = *v;
            }
            self.has_finished =
                matches!(tag.get(nbt_keys::HAS_FINISHED), Some(Tag::Byte(v)) if *v != 0);
        }
    }
}
