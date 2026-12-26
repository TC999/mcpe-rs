//! 源 `Tile::tick` 虚派发与 `Tile::shouldTick[]` 表（PORT-NET-109；覆写实现 PORT-NET-110）。
//!
//! `should_tick` = 源 `Tile::shouldTick[id]`（`Tile.cpp:55` `bool Tile::shouldTick[] = {false};`，
//! `setTicking(true)`（`Tile.cpp:694-697`）注册的 20 个 id）；`tick_tile` = `Tile::tiles[id]->tick(...)` 分派点。
//!
//! 已移植（4b-3c-3a）：RedStoneOreTile 74 → 73、IceTile 79 → 9、SnowTile 80 → 0、
//! TopSnowTile 78 → 0、Mushroom 39/40 扩散。4b-3c-3b-1（PORT-NET-111）：GrassTile 2、TorchTile 50、
//! CropTile 59、FarmTile 60、StemTile 105。4b-3c-3b-2（PORT-NET-112）：LeafTile 18/254（checkBuffer 洪泛 + die）。
//! 4b-3c-3c-1（PORT-NET-113）：Cactus 81 / Reed 83 / Bush 37/38；LiquidTileStatic 11 的 tick 源首行 `return`（no-op）。
//! 4b-3c-3c-2（PORT-NET-114）：LiquidTileDynamic 8/10 流动（getDepth/getHighest/getSpread/getSlopeDistance/trySpreadTo/setStatic）。
//! `shouldTick` 的 20 个 id 全部已实现（源 `Tile::tick` 覆写全覆盖；LiquidTile 基类 tick 为空）。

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
        2 => grass_tick(level, x, y, z),
        8 | 10 => liquid_tick(level, id, x, y, z),
        18 | 254 => leaf_tick(level, x, y, z),
        37 | 38 => bush_tick(level, id, x, y, z),
        50 => torch_tick(level, x, y, z),
        59 => crop_tick(level, x, y, z),
        60 => farm_tick(level, x, y, z),
        105 => stem_tick(level, x, y, z),
        74 => redstone_ore_tick(level, x, y, z),
        81 => cactus_tick(level, x, y, z),
        83 => reed_tick(level, x, y, z),
        // 11 = calmLava（`LiquidTileStatic`，lava）：源 `LiquidTileStatic::tick` 首行 `return;`（@fire 禁用）→ no-op。
        11 => Vec::new(),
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

/// 源 `Level::MAX_BRIGHTNESS`（Level.h:73）。
const MAX_BRIGHTNESS: i32 = 15;
/// 源 `GrassTile::MIN_BRIGHTNESS`（GrassTile.h:17）。
const MIN_BRIGHTNESS: i32 = 4;

/// 源 `GrassTile::tick`（GrassTile.cpp:34-50）：
/// - 客户端直接返回；
/// - `getRawBrightness(x,y+1,z) < MIN_BRIGHTNESS && 上方材质 blocksLight()` → `nextInt(4)==0` 才 `setTile(dirt 3)`；
/// - 否则 `getRawBrightness(x,y+1,z) >= MAX_BRIGHTNESS - 6` → 随机邻位 `(x+nextInt(3)-1, y+nextInt(5)-3, z+nextInt(3)-1)`
///   若为 dirt 且上方亮度 >= MIN_BRIGHTNESS 且上方不挡光 → `setTile(grass 2)`。
fn grass_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.is_client_side {
        return Vec::new();
    }
    let mut changed = Vec::new();
    let above_light = level.get_raw_brightness(x, y + 1, z, true);
    let above_blocks_light = level.get_material_at(x, y + 1, z).blocks_light();
    if above_light < MIN_BRIGHTNESS && above_blocks_light {
        let mut random = std::mem::replace(&mut level.random, Random::new(0));
        let roll = random.next_int_bounded(4);
        level.random = random;
        if roll != 0 {
            return changed;
        }
        if level.set_tile(x, y, z, 3) {
            changed.push((x, y, z));
        }
    } else if above_light >= MAX_BRIGHTNESS - 6 {
        let mut random = std::mem::replace(&mut level.random, Random::new(0));
        let xt = x + random.next_int_bounded(3) - 1;
        let yt = y + random.next_int_bounded(5) - 3;
        let zt = z + random.next_int_bounded(3) - 1;
        level.random = random;
        if level.get_tile(xt, yt, zt) == 3
            && level.get_raw_brightness(xt, yt + 1, zt, true) >= MIN_BRIGHTNESS
            && !level.get_material_at(xt, yt + 1, zt).blocks_light()
            && level.set_tile(xt, yt, zt, 2)
        {
            changed.push((xt, yt, zt));
        }
    }
    changed
}

/// 源 `TorchTile::tick`（TorchTile.h:71-74）：`super::tick`（`Tile::tick` 基类空）+
/// `if (getData == 0) onPlace(level,x,y,z)`（`TorchTile.h:76-89`）。
fn torch_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.get_data(x, y, z) == 0 {
        torch_on_place(level, x, y, z)
    } else {
        Vec::new()
    }
}

/// 源 `TorchTile::onPlace`（TorchTile.h:76-89）：按邻侧实心/下方连接设置指向 data 1..5，再 `checkCanSurvive`。
fn torch_on_place(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    let mut changed = Vec::new();
    let dir = if level.is_solid_blocking_tile(x - 1, y, z) {
        1
    } else if level.is_solid_blocking_tile(x + 1, y, z) {
        2
    } else if level.is_solid_blocking_tile(x, y, z - 1) {
        3
    } else if level.is_solid_blocking_tile(x, y, z + 1) {
        4
    } else if torch_is_connection(level, x, y - 1, z) {
        5
    } else {
        0
    };
    if dir != 0 && level.set_data(x, y, z, dir) {
        changed.push((x, y, z));
    }
    if !torch_may_place(level, x, y, z) && level.get_tile(x, y, z) == 50 {
        let data = level.get_data(x, y, z);
        call_spawn_resources(level, 50, x, y, z, data, 1.0);
        if level.set_tile(x, y, z, 0) {
            changed.push((x, y, z));
        }
    }
    changed
}

/// 源 `TorchTile::mayPlace`（TorchTile.h:43-55）。
fn torch_may_place(level: &Level, x: i32, y: i32, z: i32) -> bool {
    level.is_solid_blocking_tile(x - 1, y, z)
        || level.is_solid_blocking_tile(x + 1, y, z)
        || level.is_solid_blocking_tile(x, y, z - 1)
        || level.is_solid_blocking_tile(x, y, z + 1)
        || torch_is_connection(level, x, y - 1, z)
}

/// 源 `TorchTile::isConnection`（TorchTile.h:154-163）：实心或 fence(85)/glass(20)。
fn torch_is_connection(level: &Level, x: i32, y: i32, z: i32) -> bool {
    if level.is_solid_blocking_tile(x, y, z) {
        return true;
    }
    let tile = level.get_tile(x, y, z);
    tile == 85 || tile == 20
}

/// 源 `FarmTile::tick`（FarmTile.h:47-60）：近水 → data 7；否则 data>0 → data-1；
/// data==0 且上方无作物 → `setTile(dirt 3)`。
fn farm_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    let mut changed = Vec::new();
    if farm_is_near_water(level, x, y, z) {
        if level.set_data(x, y, z, 7) {
            changed.push((x, y, z));
        }
    } else {
        let moisture = level.get_data(x, y, z);
        if moisture > 0 {
            if level.set_data(x, y, z, moisture - 1) {
                changed.push((x, y, z));
            }
        } else if !farm_is_under_crops(level, x, y, z) && level.set_tile(x, y, z, 3) {
            changed.push((x, y, z));
        }
    }
    changed
}

/// 源 `FarmTile::isNearWater`（FarmTile.h:96-107）：`x±4 × y..y+1 × z±4` 内存在 `Material::water`。
fn farm_is_near_water(level: &Level, x: i32, y: i32, z: i32) -> bool {
    for xx in x - 4..=x + 4 {
        for yy in y..=y + 1 {
            for zz in z - 4..=z + 4 {
                // 源 `getMaterial == Material::water`：water 材质方块 8/9（Material 值无法区分 water/lava）。
                let tile = level.get_tile(xx, yy, zz);
                if tile == 8 || tile == 9 {
                    return true;
                }
            }
        }
    }
    false
}

/// 源 `FarmTile::isUnderCrops`（FarmTile.h:85-94，r=0）：`(x, y+1, z)` 为 crops(59)。
fn farm_is_under_crops(level: &Level, x: i32, y: i32, z: i32) -> bool {
    level.get_tile(x, y + 1, z) == 59
}

/// 源 `CropTile::getGrowthSpeed`（CropTile.cpp:30-65）/`StemTile::getGrowthSpeed`（StemTile.cpp:53-88）：
/// 同构（仅 `this->id` 不同）。`tile_id` 为当前作物/茎的 id。
pub fn growth_speed(level: &Level, tile_id: i32, x: i32, y: i32, z: i32) -> f32 {
    let mut speed = 1.0f32;
    let n = level.get_tile(x, y, z - 1);
    let s = level.get_tile(x, y, z + 1);
    let w = level.get_tile(x - 1, y, z);
    let e = level.get_tile(x + 1, y, z);
    let d0 = level.get_tile(x - 1, y, z - 1);
    let d1 = level.get_tile(x + 1, y, z - 1);
    let d2 = level.get_tile(x + 1, y, z + 1);
    let d3 = level.get_tile(x - 1, y, z + 1);
    let horizontal = w == tile_id || e == tile_id;
    let vertical = n == tile_id || s == tile_id;
    let diagonal = d0 == tile_id || d1 == tile_id || d2 == tile_id || d3 == tile_id;
    for xx in x - 1..=x + 1 {
        for zz in z - 1..=z + 1 {
            let t = level.get_tile(xx, y - 1, zz);
            let mut tile_speed = 0.0f32;
            if t == 60 {
                tile_speed = 1.0;
                if level.get_data(xx, y - 1, zz) > 0 {
                    tile_speed = 3.0;
                }
            }
            if xx != x || zz != z {
                tile_speed /= 4.0;
            }
            speed += tile_speed;
        }
    }
    if diagonal || (horizontal && vertical) {
        speed /= 2.0;
    }
    speed
}

/// 源 `CropTile::tick`（CropTile.cpp:12-24）：`getRawBrightness(x,y,z) >= MAX_BRIGHTNESS-6` 时
/// `age<7` → `nextInt(int(25 / growthSpeed)) == 0` → `setData(age+1)`。
fn crop_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    let mut changed = Vec::new();
    if level.get_raw_brightness(x, y, z, true) >= MAX_BRIGHTNESS - 6 {
        let age = level.get_data(x, y, z);
        if age < 7 {
            let speed = growth_speed(level, 59, x, y, z);
            let n = (25.0 / speed) as i32;
            let mut random = std::mem::replace(&mut level.random, Random::new(0));
            let roll = random.next_int_bounded(n);
            level.random = random;
            if roll == 0 && level.set_data(x, y, z, age + 1) {
                changed.push((x, y, z));
            }
        }
    }
    changed
}

/// 源 `StemTile::tick`（StemTile.cpp:14-47）：`getRawBrightness(x,y+1,z) >= MAX_BRIGHTNESS-6` 时
/// `nextInt(int(25 / growthSpeed) + 1) == 0` → `age<7` 则 `setData(age+1)`；
/// 否则（age>=7）四邻无 fruit(103) 时在 `(x±1, y-1.., z±1)` 找 `air + 下方 farmland(60)/dirt(3)/grass(2)` 放置 fruit。
fn stem_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    let mut changed = Vec::new();
    if level.get_raw_brightness(x, y + 1, z, true) >= MAX_BRIGHTNESS - 6 {
        let speed = growth_speed(level, 105, x, y, z);
        let n = (25.0 / speed) as i32 + 1;
        let mut random = std::mem::replace(&mut level.random, Random::new(0));
        let roll = random.next_int_bounded(n);
        level.random = random;
        if roll == 0 {
            let age = level.get_data(x, y, z);
            if age < 7 {
                if level.set_data(x, y, z, age + 1) {
                    changed.push((x, y, z));
                }
            } else {
                let fruit = 103;
                if level.get_tile(x - 1, y, z) == fruit
                    || level.get_tile(x + 1, y, z) == fruit
                    || level.get_tile(x, y, z - 1) == fruit
                    || level.get_tile(x, y, z + 1) == fruit
                {
                    return changed;
                }
                for a in 0..4 {
                    let (xx, zz) = match a {
                        0 => (x - 1, z),
                        1 => (x + 1, z),
                        2 => (x, z - 1),
                        _ => (x, z + 1),
                    };
                    let below = level.get_tile(xx, y - 1, zz);
                    if level.get_tile(xx, y, zz) == 0 && (below == 60 || below == 3 || below == 2) {
                        if level.set_tile(xx, y, zz, fruit) {
                            changed.push((xx, y, zz));
                        }
                        break;
                    }
                }
            }
        }
    }
    changed
}

/// 源 `LeafTile::REQUIRED_WOOD_RANGE`（LeafTile.h:21）。
const REQUIRED_WOOD_RANGE: i32 = 4;
/// 源 `LeafTile::UPDATE_LEAF_BIT`（LeafTile.h:26；源注释：注释里的 PERSISTENT/UPDATE 位相对桌面版相反）。
const UPDATE_LEAF_BIT: i32 = 4;
/// 源 `LeafTile::PERSISTENT_LEAF_BIT`（LeafTile.h:25，玩家放置）。
const PERSISTENT_LEAF_BIT: i32 = 8;

/// 源 `LeafTile::tick`（LeafTile.h:80-143）：
/// `(data & UPDATE_LEAF_BIT) != 0 && (data & PERSISTENT_LEAF_BIT) == 0` 时，以 `checkBuffer`（32³，中心 WO=16）
/// 在 `REQUIRED_WOOD_RANGE(4)` 的 ± 4 立方内做 6 邻洪泛：`treeTrunk(17) → 0`、`leaves(18) → -2`、其余 `-1`；
/// `i=1..=4` 把 `== i-1` 的 6 邻中 `== -2` 的格置 `i`；中心 `mid >= 0` → `setDataNoUpdate(data & ~UPDATE_LEAF_BIT)`，
/// 否则 `die`（`spawnResources(data & LEAF_TYPE_MASK, odds=0)` + `setTile(0)`）。
///
/// 差异登记：源 `checkBuffer` 为成员 `new int[W*W*W]` 未清零（UB）；Rust 每次 tick 以 0 初始化，且
/// 不跨调用保留（外圈 11/21 索引源为未初始化值，本实现恒 0）。
fn leaf_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.is_client_side {
        return Vec::new();
    }
    let current_data = level.get_data(x, y, z);
    if (current_data & UPDATE_LEAF_BIT) == 0 || (current_data & PERSISTENT_LEAF_BIT) != 0 {
        return Vec::new();
    }
    let r = REQUIRED_WOOD_RANGE;
    let r2 = r + 1;
    let w = 32i32;
    let ww = w * w;
    let wo = w / 2;
    let mut check_buffer = vec![0i32; (w * w * w) as usize];
    if level.has_chunks_at_box(x - r2, y - r2, z - r2, x + r2, y + r2, z + r2) {
        for xo in -r..=r {
            for yo in -r..=r {
                for zo in -r..=r {
                    let t = level.get_tile(x + xo, y + yo, z + zo);
                    let idx = ((xo + wo) * ww + (yo + wo) * w + (zo + wo)) as usize;
                    check_buffer[idx] = if t == 17 {
                        0
                    } else if t == 18 {
                        -2
                    } else {
                        -1
                    };
                }
            }
        }
        for i in 1..=REQUIRED_WOOD_RANGE {
            for xo in -r..=r {
                for yo in -r..=r {
                    for zo in -r..=r {
                        let idx = ((xo + wo) * ww + (yo + wo) * w + (zo + wo)) as usize;
                        if check_buffer[idx] == i - 1 {
                            let base = (xo + wo) * ww + (yo + wo) * w + (zo + wo);
                            for n in [base - ww, base + ww, base - w, base + w, base - 1, base + 1]
                            {
                                let ni = n as usize;
                                if check_buffer[ni] == -2 {
                                    check_buffer[ni] = i;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mid = check_buffer[(wo * ww + wo * w + wo) as usize];
    if mid >= 0 {
        // 源 `setDataNoUpdate`（不触发 tileChanged 广播）→ 不收集到 changed。
        level.set_data(x, y, z, current_data & !UPDATE_LEAF_BIT);
        Vec::new()
    } else {
        // 源 `LeafTile::die`（LeafTile.h:200-203）：spawnResources(data & LEAF_TYPE_MASK, 0) + setTile(0)。
        let data = level.get_data(x, y, z) & crate::tile_drop::LEAF_TYPE_MASK;
        let mut random = std::mem::replace(&mut level.random, Random::new(0));
        crate::tile_drop::spawn_resources(level, 18, x, y, z, data, 0.0, &mut random);
        level.random = random;
        if level.set_tile(x, y, z, 0) {
            vec![(x, y, z)]
        } else {
            Vec::new()
        }
    }
}

/// 源 `CactusTile::tick`（CactusTile.h:26-43）：
/// `isEmptyTile(x,y+1,z)` 时统计向下同 id 个数 `height`（从 1 起）；`height < 3` 时
/// `age >= 10` → `setTile(x,y+1,z,81)` + `setData(x,y,z,0)`，否则 `setData(age+1)`。
fn cactus_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.get_tile(x, y + 1, z) != 0 {
        return Vec::new();
    }
    let mut height = 1;
    while level.get_tile(x, y - height, z) == 81 {
        height += 1;
    }
    if height >= 3 {
        return Vec::new();
    }
    let age = level.get_data(x, y, z);
    if age >= 10 {
        let mut changed = Vec::new();
        if level.set_tile(x, y + 1, z, 81) {
            changed.push((x, y + 1, z));
        }
        if level.set_data(x, y, z, 0) {
            changed.push((x, y, z));
        }
        changed
    } else if level.set_data(x, y, z, age + 1) {
        vec![(x, y, z)]
    } else {
        Vec::new()
    }
}

/// 源 `ReedTile::tick`（ReedTile.h:24-40）：与 Cactus 同构，但年龄上限 15（`age == 15` 长一格并清零）且 id 83。
fn reed_tick(level: &mut Level, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if level.get_tile(x, y + 1, z) != 0 {
        return Vec::new();
    }
    let mut height = 1;
    while level.get_tile(x, y - height, z) == 83 {
        height += 1;
    }
    if height >= 3 {
        return Vec::new();
    }
    let age = level.get_data(x, y, z);
    if age == 15 {
        let mut changed = Vec::new();
        if level.set_tile(x, y + 1, z, 83) {
            changed.push((x, y + 1, z));
        }
        if level.set_data(x, y, z, 0) {
            changed.push((x, y, z));
        }
        changed
    } else if level.set_data(x, y, z, age + 1) {
        vec![(x, y, z)]
    } else {
        Vec::new()
    }
}

/// 源 `Bush::mayPlaceOn`（Bush.h:69-71）：dirt(3) / grass(2) / farmland(60)。
fn bush_may_place_on(tile: i32) -> bool {
    tile == 3 || tile == 2 || tile == 60
}

/// 源 `Bush::canSurvive`（Bush.h:41-43）：
/// `(getRawBrightness(x,y,z) >= 8 || canSeeSky(x,y,z)) && mayPlaceOn(getTile(x,y-1,z))`。
fn bush_can_survive(level: &Level, x: i32, y: i32, z: i32) -> bool {
    (level.get_raw_brightness(x, y, z, true) >= 8 || crate::levelgen::sky_visible(level, x, y, z))
        && bush_may_place_on(level.get_tile(x, y - 1, z))
}

/// 源 `Bush::tick`（Bush.h:37-39）→ `checkAlive`（Bush.h:73-79）：
/// `!canSurvive` → `spawnResources(level,x,y,z,data)`（odds 1.0）+ `setTile(0)`。
fn bush_tick(level: &mut Level, id: i32, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    if bush_can_survive(level, x, y, z) {
        return Vec::new();
    }
    let data = level.get_data(x, y, z);
    call_spawn_resources(level, id as u8, x, y, z, data, 1.0);
    if level.set_tile(x, y, z, 0) {
        vec![(x, y, z)]
    } else {
        Vec::new()
    }
}

// ===== LiquidTileDynamic 8/10（PORT-NET-114 · 4b-3c-3c-2） =====

// 注：Rust `material::Material` 是值类型，`materials::WATER` 与 `materials::LAVA` 结构完全相同
// （均 Liquid + 相同 flags），值相等无法区分源 C++ 的指针身份；液体判定改用 tile id 集合
// （water {8,9} / lava {10,11}），等价源 `getMaterial == material`。差异登记。
fn is_lava_tile(tile: i32) -> bool {
    tile == 10 || tile == 11
}

fn is_own_liquid(tile: i32, is_lava: bool) -> bool {
    if is_lava {
        is_lava_tile(tile)
    } else {
        tile == 8 || tile == 9
    }
}

/// 源 `LiquidTile::getDepth`（LiquidTile.h:150-153）：材质相同返回 data，否则 -1。
fn liquid_get_depth(level: &Level, is_lava: bool, x: i32, y: i32, z: i32) -> i32 {
    if !is_own_liquid(level.get_tile(x, y, z), is_lava) {
        -1
    } else {
        level.get_data(x, y, z)
    }
}

/// 源 `LiquidTileDynamic::isWaterBlocking`（LiquidTileDynamic.h:126-136）：
/// `getTile == 0 → false`；door_wood 64 / sign 63 / ladder 65 / reeds 83 → true；材质 `blocksMotion() || isSolid() → true`。
fn liquid_is_water_blocking(level: &Level, x: i32, y: i32, z: i32) -> bool {
    let t = level.get_tile(x, y, z);
    if t == 0 {
        return false;
    }
    if t == 64 || t == 63 || t == 65 || t == 83 {
        return true;
    }
    let m = level.get_material_at(x, y, z);
    m.blocks_motion() || m.is_solid()
}

/// 源 `LiquidTileDynamic::canSpreadTo`（LiquidTileDynamic.h:119-124）：
/// 目标材质 == 自身 或 == lava → false；否则 `!isWaterBlocking`。
fn liquid_can_spread_to(level: &Level, is_lava: bool, x: i32, y: i32, z: i32) -> bool {
    let t = level.get_tile(x, y, z);
    if is_own_liquid(t, is_lava) {
        return false;
    }
    if is_lava_tile(t) {
        return false;
    }
    !liquid_is_water_blocking(level, x, y, z)
}

/// 源 `LiquidTileDynamic::getHighest`（LiquidTileDynamic.h:94-102）：
/// `d = getDepth`；`d < 0 → current`；`d == 0 → maxCount++`；`d >= 8 → d = 0`；取 `current<0 || d<current` 的 d。
fn liquid_get_highest(
    level: &Level,
    is_lava: bool,
    x: i32,
    y: i32,
    z: i32,
    current: i32,
    max_count: &mut i32,
) -> i32 {
    let mut d = liquid_get_depth(level, is_lava, x, y, z);
    if d < 0 {
        return current;
    }
    if d == 0 {
        *max_count += 1;
    }
    if d >= 8 {
        d = 0;
    }
    if current < 0 || d < current {
        d
    } else {
        current
    }
}

/// 源 `LiquidTileDynamic::getSlopeDistance`（LiquidTileDynamic.h:187-220）递归实现。
fn liquid_get_slope_distance(
    level: &Level,
    is_lava: bool,
    x: i32,
    y: i32,
    z: i32,
    pass: i32,
    from: i32,
) -> i32 {
    let mut lowest = 1000;
    for d in 0..4 {
        if (d == 0 && from == 1)
            || (d == 1 && from == 0)
            || (d == 2 && from == 3)
            || (d == 3 && from == 2)
        {
            continue;
        }
        let (mut xx, mut zz) = (x, z);
        match d {
            0 => xx -= 1,
            1 => xx += 1,
            2 => zz -= 1,
            _ => zz += 1,
        }
        if liquid_is_water_blocking(level, xx, y, zz)
            || (is_own_liquid(level.get_tile(xx, y, zz), is_lava) && level.get_data(xx, y, zz) == 0)
        {
            continue;
        }
        if !liquid_is_water_blocking(level, xx, y - 1, zz) {
            return pass;
        }
        if pass < 4 {
            let v = liquid_get_slope_distance(level, is_lava, xx, y, zz, pass + 1, d);
            if v < lowest {
                lowest = v;
            }
        }
    }
    lowest
}

/// 源 `LiquidTileDynamic::getSpread`（LiquidTileDynamic.h:138-171）：4 向 `dist[d]`（1000 起）
/// → 最低值；`result[d] = dist[d] == lowest`。
fn liquid_get_spread(level: &Level, is_lava: bool, x: i32, y: i32, z: i32) -> [bool; 4] {
    let mut dist = [1000i32; 4];
    for d in 0..4 {
        let (mut xx, mut zz) = (x, z);
        match d {
            0 => xx -= 1,
            1 => xx += 1,
            2 => zz -= 1,
            _ => zz += 1,
        }
        if liquid_is_water_blocking(level, xx, y, zz)
            || (is_own_liquid(level.get_tile(xx, y, zz), is_lava) && level.get_data(xx, y, zz) == 0)
        {
            continue;
        }
        if !liquid_is_water_blocking(level, xx, y - 1, zz) {
            dist[d as usize] = 0;
        } else {
            dist[d as usize] = liquid_get_slope_distance(level, is_lava, xx, y, zz, 1, d);
        }
    }
    let mut lowest = dist[0];
    for &d in dist.iter().skip(1) {
        if d < lowest {
            lowest = d;
        }
    }
    let mut result = [false; 4];
    for d in 0..4 {
        result[d] = dist[d] == lowest;
    }
    result
}

/// 源 `LiquidTileDynamic::trySpreadTo`（LiquidTileDynamic.h:173-185）：`canSpreadTo` 后
/// 旧方块（lava → fizz 仅粒子；water → `Tile::tiles[old]->spawnResources(..., data)`）→ `setTileAndData(id, neighbor)`。
#[allow(clippy::too_many_arguments)]
fn liquid_try_spread_to(
    level: &mut Level,
    is_lava: bool,
    id: i32,
    x: i32,
    y: i32,
    z: i32,
    neighbor: i32,
    changed: &mut Vec<(i32, i32, i32)>,
) {
    if !liquid_can_spread_to(level, is_lava, x, y, z) {
        return;
    }
    let old = level.get_tile(x, y, z);
    if old > 0 {
        if is_lava {
            // 源 `fizz` 仅 `addParticle(largesmoke)` → 服务端无粒子（差异登记，no-op）。
        } else {
            let data = level.get_data(x, y, z);
            let mut random = std::mem::replace(&mut level.random, Random::new(0));
            crate::tile_drop::spawn_resources(level, old as u8, x, y, z, data, 1.0, &mut random);
            level.random = random;
        }
    }
    if level.set_tile_and_data(x, y, z, id, neighbor) {
        changed.push((x, y, z));
    }
}

/// 源 `LiquidTileDynamic::setStatic`（LiquidTileDynamic.h:112-117）：
/// `setTileAndDataNoUpdate(id+1, d)` + `setTilesDirty` + `sendTileUpdated`。
/// Rust 用 `set_tile_and_data`（触发 onPlace/onRemove/neighbors 钩子，差异登记）并收集变更坐标以广播 `UpdateBlock`。
fn liquid_set_static(
    level: &mut Level,
    id: i32,
    x: i32,
    y: i32,
    z: i32,
    changed: &mut Vec<(i32, i32, i32)>,
) {
    let d = level.get_data(x, y, z);
    if level.set_tile_and_data(x, y, z, id + 1, d) {
        changed.push((x, y, z));
    }
}

/// 源 `LiquidTile::getTickDelay`（LiquidTile.h:78-82）：water 5 / lava 30。
fn liquid_tick_delay(is_lava: bool) -> i32 {
    if is_lava {
        30
    } else {
        5
    }
}

/// 源 `LiquidTileDynamic::tick`（LiquidTileDynamic.h:18-91）：动态液体流动 tick（8 water / 10 lava）。
///
/// 差异：`dimension->ultraWarm` 未建模 → lava dropOff 恒 2（超热维度未移植）；`fizz` 粒子、`setTilesDirty`（渲染）不建模；
/// `setStatic` 用 `set_tile_and_data`（见其注释）；`level->random` 取/回写用于 lava 的 `nextInt(4)` 与 water 的 `spawnResources`；
/// 源 `material` 指针身份用 tile id 集合等价（见上方注释）。
fn liquid_tick(level: &mut Level, id: i32, x: i32, y: i32, z: i32) -> Vec<(i32, i32, i32)> {
    let is_lava = id == 10;
    let mut changed = Vec::new();
    let mut depth = liquid_get_depth(level, is_lava, x, y, z);
    let drop_off = if is_lava { 2 } else { 1 };
    let mut become_static = true;
    if depth > 0 {
        let mut highest = -100;
        let mut max_count = 0;
        highest = liquid_get_highest(level, is_lava, x - 1, y, z, highest, &mut max_count);
        highest = liquid_get_highest(level, is_lava, x + 1, y, z, highest, &mut max_count);
        highest = liquid_get_highest(level, is_lava, x, y, z - 1, highest, &mut max_count);
        highest = liquid_get_highest(level, is_lava, x, y, z + 1, highest, &mut max_count);
        let mut new_depth = highest + drop_off;
        if new_depth >= 8 || highest < 0 {
            new_depth = -1;
        }
        if liquid_get_depth(level, is_lava, x, y + 1, z) >= 0 {
            let above = liquid_get_depth(level, is_lava, x, y + 1, z);
            if above >= 8 {
                new_depth = above;
            } else {
                new_depth = above + 8;
            }
        }
        if max_count >= 2
            && !is_lava
            && (level.is_solid_blocking_tile(x, y - 1, z)
                || (is_own_liquid(level.get_tile(x, y - 1, z), is_lava)
                    && level.get_data(x, y, z) == 0))
        {
            new_depth = 0;
        }
        if is_lava && depth < 8 && new_depth < 8 && new_depth > depth {
            let mut random = std::mem::replace(&mut level.random, Random::new(0));
            let roll = random.next_int_bounded(4);
            level.random = random;
            if roll != 0 {
                new_depth = depth;
                become_static = false;
            }
        }
        if new_depth != depth {
            depth = new_depth;
            if depth < 0 {
                if level.set_tile(x, y, z, 0) {
                    changed.push((x, y, z));
                }
            } else {
                if level.set_data(x, y, z, depth) {
                    changed.push((x, y, z));
                }
                level.add_to_tick_next_tick(x, y, z, id, liquid_tick_delay(is_lava));
                level.update_neighbors_at(x, y, z, id);
            }
        } else if become_static {
            liquid_set_static(level, id, x, y, z, &mut changed);
        }
    } else {
        liquid_set_static(level, id, x, y, z, &mut changed);
    }
    if liquid_can_spread_to(level, is_lava, x, y - 1, z) {
        let below_data = if depth >= 8 { depth } else { depth + 8 };
        if level.set_tile_and_data(x, y - 1, z, id, below_data) {
            changed.push((x, y - 1, z));
        }
    } else if depth >= 0 && (depth == 0 || liquid_is_water_blocking(level, x, y - 1, z)) {
        let spreads = liquid_get_spread(level, is_lava, x, y, z);
        let neighbor = if depth >= 8 { 1 } else { depth + drop_off };
        if neighbor < 8 {
            if spreads[0] {
                liquid_try_spread_to(level, is_lava, id, x - 1, y, z, neighbor, &mut changed);
            }
            if spreads[1] {
                liquid_try_spread_to(level, is_lava, id, x + 1, y, z, neighbor, &mut changed);
            }
            if spreads[2] {
                liquid_try_spread_to(level, is_lava, id, x, y, z - 1, neighbor, &mut changed);
            }
            if spreads[3] {
                liquid_try_spread_to(level, is_lava, id, x, y, z + 1, neighbor, &mut changed);
            }
        }
    }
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
