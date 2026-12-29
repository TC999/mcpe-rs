//! 地形特征装饰（源 `world/level/levelgen/feature/`）。

use crate::material::Material;

/// 方块世界的最小接口。
///
/// 源 Feature 直接用完整 `Level*`；本 trait 只暴露各 Feature 实际用到的方法，
/// 使 Feature 可脱离 Level 独立对拍（02 §6.4）。
///
/// 各方法的边界语义必须与源 `Level` 一致（见 `docs/rewrite/tasks/PORT-WORLD-00x.md`）。
pub trait BlockWorld {
    /// 源 `Level::getTile`（`Level.cpp:515`）：`y` 越界返回 0。
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8;

    /// 源 `Level::setTileNoUpdate`（`Level.cpp:579`）：`y` 越界返回 false。
    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool;

    /// 源 `Level::setTileAndDataNoUpdate`（`Level.cpp:569`）：`y` 越界返回 false。
    ///
    /// 默认实现忽略 `data`（仅当实现者不关心元数据时可用）；
    /// 需要区分 data 的实现（如测试世界的哈希校验）必须覆写。
    fn set_tile_and_data_no_update(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        tile: u8,
        _data: i32,
    ) -> bool {
        self.set_tile_no_update(x, y, z, tile)
    }

    /// 源 `Tile::solid[id]`（`Tile.cpp:384`）：`solid[id] = isSolidRender()`。
    fn is_solid(&self, tile: u8) -> bool {
        crate::tile_table::is_solid(tile)
    }

    /// 源 `Level::isEmptyTile`（`Level.cpp:528`）：`getTile == 0`。
    fn is_empty_tile(&self, x: i32, y: i32, z: i32) -> bool {
        self.get_tile(x, y, z) == 0
    }

    /// 源 `Level::getMaterial`（`Level.cpp:589`）：0 号方块返回 `Material::air`。
    fn get_material(&self, x: i32, y: i32, z: i32) -> Material;

    /// 源 `Level::getRawBrightness`。
    ///
    /// 依赖光照系统（尚未移植），本 trait 只要求实现者提供确定值。
    fn get_raw_brightness(&self, x: i32, y: i32, z: i32) -> i32;

    /// 源 `Level::canSeeSky`。
    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool;

    /// 源 `Level::getBrightness(LightLayer::Sky, x, y, z)`（`Level.cpp:812`）。
    ///
    /// 依赖光照系统（尚未移植）。默认实现按「能看见天空即 15，否则 0」近似，
    /// 这与源在**无遮挡空气柱**场景下精确相等（见 PORT-WORLD-013 §6 D-1）。
    /// 需要精确光照的实现者必须覆写。
    fn get_sky_brightness(&self, x: i32, y: i32, z: i32) -> i32 {
        if self.can_see_sky(x, y, z) {
            15
        } else {
            0
        }
    }
}

pub mod clay;
pub mod conifer;
pub mod dungeon;
pub mod lake;
pub mod large_cave;
pub mod ore;
pub mod plant;
pub mod spring;
pub mod tree;

pub use clay::ClayFeature;
pub use conifer::{PineFeature, SpruceFeature};
pub use dungeon::DungeonFeature;
pub use lake::LakeFeature;
pub use large_cave::{BlockArray, LargeCaveFeature};
pub use ore::OreFeature;
pub use plant::{CactusFeature, FlowerFeature, ReedsFeature, TallgrassFeature};
pub use spring::SpringFeature;
pub use tree::{BirchFeature, TreeFeature};
