//! 源 `Tile::tick` 虚派发与 `Tile::shouldTick[]` 表（PORT-NET-109；覆写实现 PORT-NET-110）。
//!
//! `should_tick` = 源 `Tile::shouldTick[id]`（`Tile.cpp:55` `bool Tile::shouldTick[] = {false};`，
//! `setTicking(true)`（`Tile.cpp:694-697`）注册的 21 个 id）；`tick_tile` = `Tile::tiles[id]->tick(...)` 分派点。
//!
//! 已移植（4b-3c-3a）：RedStoneOreTile 74 → 73、IceTile 79 → 9、SnowTile 80 → 0、
//! TopSnowTile 78 → 0、Mushroom 39/40 扩散。其余 `shouldTick` 方块（Grass/Torch/Leaf/Crop/Farm/Stem/
//! Cactus/Reed/Bush/Liquid）留后续卡（4b-3c-3b/3c），当前 `tick_tile` 返回空。

use mc_core::random::Random;

use crate::collision::is_solid_render;
use crate::level::Level;
use crate::lighting::LightLayer;
use crate::tile_drop;

/// 源 `Tile::shouldTick[id]`（`Tile.cpp:55` + 各构造 `setTicking(true)`）：
///
/// - GrassTile 2（GrassTile.cpp:9）；
/// - LiquidTileDynamic 8/10（LiquidTile.h:141）；LiquidTileStatic 仅 lava 11（LiquidTileStatic.h:17-18；9 为 false）；
/// - LeafTile 18/254（LeafTile.h:36）；
/// - Bush 37/38（Bush.h:17/23）；Mushroom 39/40（Mushroom.cpp:8）；
/// - TorchTile 50（TorchTile.h:20）；CropTile 59（CropTile.cpp:7）；FarmTile 60（FarmTile.h:18）；
/// - RedStoneOreTile 74（RedStoneOreTile.h:20-22；构造 `if (lit) setTicking(true)` → 仅 lit=74；73 为 false）；
/// - TopSnowTile 78（TopSnowTile.h:20）；IceTile 79（IceTile.h:19）；SnowTile 80（SnowTile.h:19）；
/// - CactusTile 81（CactusTile.h:23）；ReedTile 83（ReedTile.h:21）；StemTile 105（StemTile.cpp:5）。
pub fn should_tick(id: i32) -> bool {
    matches!(
        id,
        2 | 8
            | 10
            | 11
            | 18
            | 37
            | 38
            | 39
            | 40
            | 50
            | 59
            | 60
            | 74
            | 78
            | 79
            | 80
            | 81
            | 83
            | 105
            | 254
    )
}

/// 源 `Tile::tiles[id]->tick(this, x, y, z, &random)` 的虚派发点（`Level.cpp:328-330`）。
/// 返回 `set_tile` 实际发生变更的坐标（供 `Level::tick_tiles` 收集 → `ServerLevel` 广播 `UpdateBlock`）。
pub fn tick_tile(level: &mut Level, id: i32, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    match id {
        74 => redstone_ore_tick(level, x, y, z),
        79 => ice_tick(level, x, y, z),
        80 => snow_tick(level, x, y, z),
        78 => top_snow_tick(level, x, y, z),
        39 | 40 => mushroom_tick(level, id, x, y, z),
        _ => Vec::new(),
    }
}

/// 源 `RedStoneOreTile::tick`（RedStoneOreTile.h:52-56）：`if (id == redStoneOre_lit->id) setTile(73)`。
fn redstone_ore_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.get_tile(x, y, z) == 74 && level.set_tile(x, y, z, 73) {
        vec![(x, y, z)]
    } else {
        Vec::new()
    }
}

fn call_spawn_resources(
    level: &mut Level,
    tile_id: u8,
    x: i32,
    y: i32,
    z: i32,
    data: i32,
    odds: f32,
) {
    let mut random = std::mem::replace(&mut level.random, Random::new(0));
    tile_drop::spawn_resources(level, tile_id, x, y, z, data, odds, &mut random);
    level.random = random;
}

/// 源 `IceTile::tick`（IceTile.h:33-38）：`getBrightness(Block) > 11 - Tile::lightBlock[79]`（79 的 lightBlock=3）
/// → `spawnResources(level,x,y,z,data)`（odds=1.0）+ `setTile(9 calmWater)`。
fn ice_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    let light_block = crate::tile_table::tile(79)
        .map(|t| t.light_block)
        .unwrap_or(0);
    if level.get_light_brightness(LightLayer::Block, x, y, z) > 11 - light_block {
        let data = level.get_data(x, y, z);
        call_spawn_resources(level, 79, x, y, z, data, 1.0);
        if level.set_tile(x, y, z, 9) {
            vec![(x, y, z)]
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    }
}

/// 源 `SnowTile::tick`（SnowTile.h:30-35）：`getBrightness(Block) > 11` →
/// `spawnResources(level,x,y,z,data,0)`（odds=0）+ `setTile(0)`。
fn snow_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.get_light_brightness(LightLayer::Block, x, y, z) > 11 {
        let data = level.get_data(x, y, z);
        call_spawn_resources(level, 80, x, y, z, data, 0.0);
        if level.set_tile(x, y, z, 0) {
            vec![(x, y, z)]
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    }
}

/// 源 `TopSnowTile::tick`（TopSnowTile.h:72-77）：`getBrightness(Block) > 11` →
/// `spawnResources(level,x,y,z,data)`（odds=1.0）+ `setTile(0)`。
fn top_snow_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.get_light_brightness(LightLayer::Block, x, y, z) > 11 {
        let data = level.get_data(x, y, z);
        call_spawn_resources(level, 78, x, y, z, data, 1.0);
        if level.set_tile(x, y, z, 0) {
            vec![(x, y, z)]
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    }
}

/// 源 `Mushroom::canSurvive`（Mushroom.cpp:49-55）：
/// `y<0 || y>=LEVEL_HEIGHT → false`；`getRawBrightness(x,y,z) < 13 && Tile::solid[below]`。
fn mushroom_can_survive(level: &Level, x: i32, y: i32, z: i32) -> bool {
    if !(0..crate::data_layer::LEVEL_HEIGHT).contains(&y) {
        return false;
    }
    let below = level.get_tile(x, y - 1, z);
    level.get_raw_brightness(x, y, z, true) < 13 && is_solid_render(below as u8)
}

/// 源 `Mushroom::tick`（Mushroom.cpp:11-39）：`nextInt(25)==0` 且扫描 (x±4,z±4,y-1..y+1) 同 id 未达 5 个
/// → 4 次随机尝试漂移，最终 `isEmptyTile && canSurvive` 时 `setTile(x2,y2,z2,id)`（扩散一格）。
fn mushroom_tick(
    level: &mut Level,
    id: i32,
    mut x: i32,
    mut y: i32,
    mut z: i32,
) -> Vec<(i32, i32, i32)> {
    let mut random = std::mem::replace(&mut level.random, Random::new(0));
    let mut changed = Vec::new();
    if random.next_int_bounded(25) == 0 {
        let r = 4;
        let mut max = 5;
        let mut reached_max = false;
        'scan: for xx in x - r..=x + r {
            for zz in z - r..=z + r {
                for yy in y - 1..=y + 1 {
                    if level.get_tile(xx, yy, zz) == id {
                        max -= 1;
                        if max <= 0 {
                            reached_max = true;
                            break 'scan;
                        }
                    }
                }
            }
        }
        if !reached_max {
            let mut x2 = x + random.next_int_bounded(3) - 1;
            let mut y2 = y + random.next_int_bounded(2) - random.next_int_bounded(2);
            let mut z2 = z + random.next_int_bounded(3) - 1;
            for _ in 0..4 {
                if level.get_tile(x2, y2, z2) == 0 && mushroom_can_survive(level, x2, y2, z2) {
                    x = x2;
                    y = y2;
                    z = z2;
                }
                x2 = x + random.next_int_bounded(3) - 1;
                y2 = y + random.next_int_bounded(2) - random.next_int_bounded(2);
                z2 = z + random.next_int_bounded(3) - 1;
            }
            if level.get_tile(x2, y2, z2) == 0
                && mushroom_can_survive(level, x2, y2, z2)
                && level.set_tile(x2, y2, z2, id)
            {
                changed.push((x2, y2, z2));
            }
        }
    }
    level.random = random;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_tick_matches_source_set_ticking() {
        for id in [
            2, 8, 10, 11, 18, 37, 38, 39, 40, 50, 59, 60, 74, 78, 79, 80, 81, 83, 105, 254,
        ] {
            assert!(should_tick(id), "id {id} must tick");
        }
        for id in [
            0, 1, 3, 7, 9, 12, 13, 17, 19, 36, 41, 49, 51, 58, 61, 72, 73, 75, 76, 77, 82, 84, 95,
            104, 106, 253, 255,
        ] {
            assert!(!should_tick(id), "id {id} must not tick");
        }
    }
}
