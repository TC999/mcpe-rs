//! PORT-NET-110：`Tile::tick` 第一批（红石矿/冰/雪/顶层雪/蘑菇）+ snow/ice 资源表。

use mc_core::random::Random;
use mc_world::level::Level;
use mc_world::lighting::LightLayer;
use mc_world::tile_drop;
use mc_world::tile_tick::{should_tick, tick_tile};

#[test]
fn redstone_ore_tick_relights_and_returns_change() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 3, 74));
    let changed = tick_tile(&mut level, 74, 2, 63, 3);
    assert_eq!(changed, vec![(2, 63, 3)]);
    assert_eq!(level.get_tile(2, 63, 3), 73);
    // 源 `RedStoneOreTile` 仅 lit（74）setTicking(true)；73 不在 shouldTick 表。
    assert!(should_tick(74));
    assert!(!should_tick(73));
    assert!(tick_tile(&mut level, 73, 2, 63, 3).is_empty());
    assert_eq!(level.get_tile(2, 63, 3), 73);
}

#[test]
fn ice_tick_melts_above_block_light_threshold() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(1, 63, 1, 79));
    // 冰 lightBlock=3 → 源条件 `getBrightness(Block) > 11 - 3 = 8`。
    level.set_light_brightness(LightLayer::Block, 1, 63, 1, 8);
    assert!(tick_tile(&mut level, 79, 1, 63, 1).is_empty());
    assert_eq!(level.get_tile(1, 63, 1), 79);
    level.set_light_brightness(LightLayer::Block, 1, 63, 1, 9);
    let changed = tick_tile(&mut level, 79, 1, 63, 1);
    assert_eq!(changed, vec![(1, 63, 1)]);
    assert_eq!(level.get_tile(1, 63, 1), 9, "ice → calmWater(9)");
    assert!(level.item_entities.is_empty(), "IceTile getResourceCount=0");
}

#[test]
fn snow_and_top_snow_melt_above_block_light_11() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 80));
    level.set_light_brightness(LightLayer::Block, 2, 63, 2, 11);
    assert!(tick_tile(&mut level, 80, 2, 63, 2).is_empty());
    assert_eq!(level.get_tile(2, 63, 2), 80);
    level.set_light_brightness(LightLayer::Block, 2, 63, 2, 12);
    // SnowTile：spawnResources(..., odds=0) + setTile(0)。
    let changed = tick_tile(&mut level, 80, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_tile(2, 63, 2), 0);
    assert!(
        level.item_entities.is_empty(),
        "odds=0 → 通常无掉落（count=4）"
    );

    // TopSnowTile：spawnResources(..., odds=1.0，count=0) + setTile(0)。
    assert!(level.set_tile(3, 63, 2, 78));
    level.set_light_brightness(LightLayer::Block, 3, 63, 2, 12);
    let changed = tick_tile(&mut level, 78, 3, 63, 2);
    assert_eq!(changed, vec![(3, 63, 2)]);
    assert_eq!(level.get_tile(3, 63, 2), 0);
    assert!(level.item_entities.is_empty(), "TopSnow getResourceCount=0");
}

#[test]
fn mushroom_tick_spreads_to_valid_air_spot() {
    let mut found = None;
    for seed in 0..400i64 {
        let mut level = Level::new();
        level.ensure_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                level.set_tile(x, 63, z, 1);
            }
        }
        assert!(level.set_tile(8, 64, 8, 39));
        level.random = Random::new(seed);
        let changed = tick_tile(&mut level, 39, 8, 64, 8);
        if !changed.is_empty() {
            found = Some((seed, level, changed));
            break;
        }
    }
    let (_seed, level, changed) = found.expect("some seed must spread the mushroom");
    assert_eq!(changed.len(), 1);
    let (cx, cy, cz) = changed[0];
    assert_ne!((cx, cy, cz), (8, 64, 8), "spread must move to another cell");
    assert_eq!(level.get_tile(cx, cy, cz), 39);
    assert_eq!(
        level.get_tile(cx, cy - 1, cz),
        1,
        "mushroom sits on solid block"
    );
}

#[test]
fn mushroom_tick_stops_at_five_same_type() {
    // 找一个第一次 nextInt(25) == 0 的 seed。
    let mut seed = None;
    for s in 0..200i64 {
        let mut r = Random::new(s);
        if r.next_int_bounded(25) == 0 {
            seed = Some(s);
            break;
        }
    }
    let seed = seed.expect("seed with nextInt(25)==0");
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    // 9×9×3 扫描范围内放 5 个同 id → `--max <= 0` → return，不扩散。
    let positions = [
        (8, 64, 8),
        (9, 64, 8),
        (10, 64, 8),
        (11, 64, 8),
        (12, 64, 8),
    ];
    for (x, y, z) in positions {
        assert!(level.set_tile(x, y, z, 39));
    }
    level.random = Random::new(seed);
    let changed = tick_tile(&mut level, 39, 8, 64, 8);
    assert!(
        changed.is_empty(),
        "5 same-type mushrooms in range → no spread"
    );
    for (x, y, z) in positions {
        assert_eq!(level.get_tile(x, y, z), 39);
    }
}

#[test]
fn snow_ice_resource_table_matches_source() {
    let mut rng = Random::new(0);
    assert_eq!(
        tile_drop::resource_count(tile_drop::TILE_TOP_SNOW, &mut rng),
        0
    );
    assert_eq!(tile_drop::resource_count(tile_drop::TILE_ICE, &mut rng), 0);
    assert_eq!(tile_drop::resource_count(tile_drop::TILE_SNOW, &mut rng), 4);
    assert_eq!(tile_drop::resource(tile_drop::TILE_SNOW, 0, &mut rng), 332);
    assert_eq!(
        tile_drop::resource(tile_drop::TILE_TOP_SNOW, 0, &mut rng),
        332
    );
    assert_eq!(tile_drop::ITEM_SNOWBALL, 332);
}

fn seed_with_roll(n: i32, expected: i32) -> i64 {
    for s in 0..10000i64 {
        if Random::new(s).next_int_bounded(n) == expected {
            return s;
        }
    }
    panic!("no seed for roll {expected}/{n}");
}

#[test]
fn grass_tick_dies_in_dark_and_spreads_in_light() {
    // 暗：上方为挡光方块（stone）且 raw brightness < MIN_BRIGHTNESS(4) → nextInt(4)==0 才变 dirt。
    let dark_seed = seed_with_roll(4, 0);
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 2));
    assert!(level.set_tile(2, 64, 2, 1)); // stone above blocks light
    level.random = Random::new(dark_seed);
    let changed = tick_tile(&mut level, 2, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_tile(2, 63, 2), 3, "grass → dirt");

    // 暗但 roll!=0 → 不变。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 2));
    assert!(level.set_tile(2, 64, 2, 1));
    level.random = Random::new(seed_with_roll(4, 1));
    assert!(tick_tile(&mut level, 2, 2, 63, 2).is_empty());
    assert_eq!(level.get_tile(2, 63, 2), 2);

    // 亮：上方 raw brightness >= MAX_BRIGHTNESS-6（9）；随机邻位 (dx,dy,dz)=(1,0,0) 为 dirt 且上方亮/不挡光 → 变 grass。
    let spread_seed = {
        let mut found = None;
        for s in 0..100000i64 {
            let mut r = Random::new(s);
            let a = r.next_int_bounded(3) - 1;
            let b = r.next_int_bounded(5) - 3;
            let c = r.next_int_bounded(3) - 1;
            if a == 1 && b == 0 && c == 0 {
                found = Some(s);
                break;
            }
        }
        found.expect("seed for offsets (1,0,0)")
    };
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 2)); // grass
    assert!(level.set_tile(3, 63, 2, 3)); // dirt target
    level.set_light_brightness(LightLayer::Block, 2, 64, 2, 9);
    level.set_light_brightness(LightLayer::Block, 3, 64, 2, 9);
    level.random = Random::new(spread_seed);
    let changed = tick_tile(&mut level, 2, 2, 63, 2);
    assert_eq!(changed, vec![(3, 63, 2)]);
    assert_eq!(level.get_tile(3, 63, 2), 2, "dirt → grass");
}

#[test]
fn torch_tick_places_direction_and_breaks_when_unsupported() {
    // data==0 + 左侧实心 → onPlace 设 data=1；mayPlace 通过（左侧实心）→ 火把保留。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 50));
    assert!(level.set_tile(1, 63, 2, 1)); // stone at x-1
    let changed = tick_tile(&mut level, 50, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_data(2, 63, 2), 1);
    assert_eq!(level.get_tile(2, 63, 2), 50);

    // 无支撑：dir 不设；mayPlace 失败 → spawnResources + setTile(0)（火把掉落）。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(5, 63, 5, 50));
    level.random = Random::new(1);
    let changed = tick_tile(&mut level, 50, 5, 63, 5);
    assert_eq!(changed, vec![(5, 63, 5)]);
    assert_eq!(level.get_tile(5, 63, 5), 0);
    assert_eq!(level.item_entities.len(), 1, "torch drops as item");
    assert_eq!(level.get_data(5, 63, 5), 0);

    // data!=0 → tick 不动。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 50));
    assert!(level.set_data(2, 63, 2, 1));
    assert!(tick_tile(&mut level, 50, 2, 63, 2).is_empty());
}

#[test]
fn farm_tick_moisture_and_revert() {
    // 近水 → data 7
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 60));
    assert!(level.set_tile(2, 63, 0, 9)); // calmWater within ±4 (same chunk)
    let changed = tick_tile(&mut level, 60, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_data(2, 63, 2), 7);

    // 无水下 data>0 → data-1
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 60));
    assert!(level.set_data(2, 63, 2, 3));
    let changed = tick_tile(&mut level, 60, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_data(2, 63, 2), 2);

    // 无水下 data==0 且上方无作物 → dirt
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 60));
    let changed = tick_tile(&mut level, 60, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_tile(2, 63, 2), 3, "farmland → dirt");

    // 无水下 data==0 但上方有作物 → 保留
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 60));
    assert!(level.set_tile(2, 64, 2, 59));
    assert!(tick_tile(&mut level, 60, 2, 63, 2).is_empty());
    assert_eq!(level.get_tile(2, 63, 2), 60);
}

#[test]
fn crop_tick_grows_and_growth_speed_matches_formula() {
    use mc_world::tile_tick::growth_speed;
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 59)); // crops age 0
    assert!(level.set_tile(2, 62, 2, 60)); // farmland (dry) below
                                           // speed = 1 + 中心湿润/干燥 farmland：干燥=1 → 2.0；邻位无 farmland。
    assert_eq!(growth_speed(&level, 59, 2, 63, 2), 2.0);
    // 湿润 farmland (data>0) → 中心 3 → 4.0。
    assert!(level.set_data(2, 62, 2, 7));
    assert_eq!(growth_speed(&level, 59, 2, 63, 2), 4.0);
    // 邻位（非中心）farmland 只贡献 /4。
    assert!(level.set_tile(3, 62, 2, 60)); // dry farmland at (x+1,z)
    assert_eq!(growth_speed(&level, 59, 2, 63, 2), 4.0 + 1.0 / 4.0);
    assert!(level.set_data(2, 62, 2, 0));
    let expected_speed = growth_speed(&level, 59, 2, 63, 2);
    let n = (25.0 / expected_speed) as i32;
    let seed = seed_with_roll(n, 0);
    level.set_light_brightness(LightLayer::Block, 2, 63, 2, 9);
    level.random = Random::new(seed);
    let changed = tick_tile(&mut level, 59, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_data(2, 63, 2), 1, "age++");

    // age==7 → 不增长
    assert!(level.set_data(2, 63, 2, 7));
    level.random = Random::new(seed);
    assert!(tick_tile(&mut level, 59, 2, 63, 2).is_empty());
}

#[test]
fn stem_tick_grows_and_spawns_melon() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(2, 63, 2, 105)); // melon stem age 0
    assert!(level.set_tile(2, 62, 2, 60)); // farmland below (dry) → speed 2.0 → nextInt(12+1)
    let speed = mc_world::tile_tick::growth_speed(&level, 105, 2, 63, 2);
    let n = (25.0 / speed) as i32 + 1;
    level.set_light_brightness(LightLayer::Block, 2, 64, 2, 9);
    level.random = Random::new(seed_with_roll(n, 0));
    let changed = tick_tile(&mut level, 105, 2, 63, 2);
    assert_eq!(changed, vec![(2, 63, 2)]);
    assert_eq!(level.get_data(2, 63, 2), 1, "stem age++");

    // age==7：四邻无 fruit → 在 (x-1,y,z) 且下方 dirt/grass/farmland 放 fruit(103)。
    assert!(level.set_data(2, 63, 2, 7));
    assert!(level.set_tile(1, 62, 2, 3)); // dirt below target
    level.random = Random::new(seed_with_roll(n, 0));
    let changed = tick_tile(&mut level, 105, 2, 63, 2);
    assert_eq!(changed, vec![(1, 63, 2)]);
    assert_eq!(level.get_tile(1, 63, 2), 103, "melon fruit placed");

    // 已有 fruit 邻位 → 不产生新 fruit。
    level.random = Random::new(seed_with_roll(n, 0));
    assert!(tick_tile(&mut level, 105, 2, 63, 2).is_empty());
}

#[test]
fn leaf_tick_decays_without_wood_and_clears_update_bit_with_wood() {
    // 无树原木：UPDATE_LEAF_BIT(4) 的树叶 → die（setTile 0）+ 变更坐标。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 18));
    assert!(level.set_data(8, 63, 8, 4));
    level.random = Random::new(1);
    let changed = tick_tile(&mut level, 18, 8, 63, 8);
    assert_eq!(changed, vec![(8, 63, 8)]);
    assert_eq!(level.get_tile(8, 63, 8), 0, "leaf decays without wood");

    // 距离 1 的树原木（17）：洪泛 mid>=0 → 清 UPDATE_LEAF_BIT（4 → 0）；源 setDataNoUpdate 不广播。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 7, 17)); // wood at (x, y, z-1)
    assert!(level.set_tile(8, 63, 8, 18));
    assert!(level.set_data(8, 63, 8, 4));
    let changed = tick_tile(&mut level, 18, 8, 63, 8);
    assert!(changed.is_empty(), "data-only clear must not broadcast");
    assert_eq!(level.get_tile(8, 63, 8), 18);
    assert_eq!(level.get_data(8, 63, 8), 0, "UPDATE_LEAF_BIT cleared");

    // 距离 5（r=4 之外）的原木 → 不在洪泛范围 → 仍 die。
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 3, 17)); // z-5
    assert!(level.set_tile(8, 63, 8, 18));
    assert!(level.set_data(8, 63, 8, 4));
    level.random = Random::new(1);
    let changed = tick_tile(&mut level, 18, 8, 63, 8);
    assert_eq!(changed, vec![(8, 63, 8)]);
    assert_eq!(level.get_tile(8, 63, 8), 0);
}

#[test]
fn leaf_tick_ignores_persistent_and_non_update_leaves() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    // PERSISTENT_LEAF_BIT(8) | UPDATE_LEAF_BIT(4) → 玩家放置，不参与衰变。
    assert!(level.set_tile(8, 63, 8, 18));
    assert!(level.set_data(8, 63, 8, 12));
    assert!(tick_tile(&mut level, 18, 8, 63, 8).is_empty());
    assert_eq!(level.get_tile(8, 63, 8), 18);
    assert_eq!(level.get_data(8, 63, 8), 12);
    // 无 UPDATE_LEAF_BIT → 不检查。
    assert!(level.set_data(8, 63, 8, 0));
    assert!(tick_tile(&mut level, 18, 8, 63, 8).is_empty());
    assert_eq!(level.get_tile(8, 63, 8), 18);
}

#[test]
fn cactus_tick_grows_with_age_10_and_height_cap() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 81));
    assert!(level.set_data(8, 63, 8, 9));
    let changed = tick_tile(&mut level, 81, 8, 63, 8);
    assert_eq!(changed, vec![(8, 63, 8)]);
    assert_eq!(level.get_data(8, 63, 8), 10);
    assert_eq!(level.get_tile(8, 64, 8), 0);
    // age >= 10 → 上方长一格 + 自身 data 清零
    let changed = tick_tile(&mut level, 81, 8, 63, 8);
    assert_eq!(changed, vec![(8, 64, 8), (8, 63, 8)]);
    assert_eq!(level.get_tile(8, 64, 8), 81);
    assert_eq!(level.get_data(8, 63, 8), 0);

    // 上方非空 → 不处理
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 81));
    assert!(level.set_data(8, 63, 8, 10));
    assert!(level.set_tile(8, 64, 8, 1));
    assert!(tick_tile(&mut level, 81, 8, 63, 8).is_empty());

    // 本列已有 3 个 cactus → height >= 3 → 不增长
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 61, 8, 81));
    assert!(level.set_tile(8, 62, 8, 81));
    assert!(level.set_tile(8, 63, 8, 81));
    assert!(level.set_data(8, 63, 8, 10));
    assert!(tick_tile(&mut level, 81, 8, 63, 8).is_empty());
}

#[test]
fn reed_tick_grows_at_15_and_height_cap() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 83));
    assert!(level.set_data(8, 63, 8, 14));
    let changed = tick_tile(&mut level, 83, 8, 63, 8);
    assert_eq!(changed, vec![(8, 63, 8)]);
    assert_eq!(level.get_data(8, 63, 8), 15);
    let changed = tick_tile(&mut level, 83, 8, 63, 8);
    assert_eq!(changed, vec![(8, 64, 8), (8, 63, 8)]);
    assert_eq!(level.get_tile(8, 64, 8), 83);
    assert_eq!(level.get_data(8, 63, 8), 0);

    // 高度 3 → 不增长；上方非空 → 不处理
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 61, 8, 83));
    assert!(level.set_tile(8, 62, 8, 83));
    assert!(level.set_tile(8, 63, 8, 83));
    assert!(level.set_data(8, 63, 8, 15));
    assert!(tick_tile(&mut level, 83, 8, 63, 8).is_empty());
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 83));
    assert!(level.set_data(8, 63, 8, 15));
    assert!(level.set_tile(8, 64, 8, 1));
    assert!(tick_tile(&mut level, 83, 8, 63, 8).is_empty());
}

#[test]
fn bush_tick_dies_without_valid_ground_and_survives_with_light() {
    // 下方无有效方块 → canSurvive false → spawnResources + setTile(0)
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 37));
    level.random = Random::new(2);
    let changed = tick_tile(&mut level, 37, 8, 63, 8);
    assert_eq!(changed, vec![(8, 63, 8)]);
    assert_eq!(level.get_tile(8, 63, 8), 0);
    assert_eq!(level.item_entities.len(), 1, "bush drops");

    // 下方 grass + 方块光 8 → 存活
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 62, 8, 2));
    assert!(level.set_tile(8, 63, 8, 38));
    level.set_light_brightness(LightLayer::Block, 8, 63, 8, 8);
    assert!(tick_tile(&mut level, 38, 8, 63, 8).is_empty());
    assert_eq!(level.get_tile(8, 63, 8), 38);

    // 下方 farmland + 无方块光，但 canSeeSky 为真（空区块高度图 0 → y>=0）→ 存活
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 62, 8, 60));
    assert!(level.set_tile(8, 63, 8, 37));
    assert!(tick_tile(&mut level, 37, 8, 63, 8).is_empty());

    // 下方 dirt 也允许
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 62, 8, 3));
    assert!(level.set_tile(8, 63, 8, 37));
    assert!(tick_tile(&mut level, 37, 8, 63, 8).is_empty());

    // calmLava 11：tick 源首行 return → no-op
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 11));
    assert!(tick_tile(&mut level, 11, 8, 63, 8).is_empty());
    assert_eq!(level.get_tile(8, 63, 8), 11);
}

#[test]
fn liquid_water_source_becomes_static_and_spreads_down() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 8)); // water dynamic, data 0 (source)
    let changed = tick_tile(&mut level, 8, 8, 63, 8);
    // 源：`setStatic` 设 9 后，下方 `setTileAndData` 的 `tileUpdated` → `updateNeighborsAt(8,62,8)` →
    // 上方静态水 `LiquidTileStatic::neighborChanged` → `setDynamic` → 9 回到 8（PORT-NET-116 接入液体邻居通知）。
    assert_eq!(
        level.get_tile(8, 63, 8),
        8,
        "static 9 re-dynamicized by neighbor update from below set (source behavior)"
    );
    assert_eq!(level.get_data(8, 63, 8), 0);
    assert_eq!(level.get_tile(8, 62, 8), 8, "below gets flowing water");
    assert_eq!(level.get_data(8, 62, 8), 8, "depth 0 + 8");
    assert!(changed.contains(&(8, 63, 8)));
    assert!(changed.contains(&(8, 62, 8)));
}

#[test]
fn liquid_flowing_water_drains_without_supply() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 8));
    assert!(level.set_data(8, 63, 8, 1));
    let changed = tick_tile(&mut level, 8, 8, 63, 8);
    assert_eq!(
        level.get_tile(8, 63, 8),
        0,
        "flowing water with no source drains"
    );
    assert_eq!(level.get_tile(8, 62, 8), 8, "…and spills below");
    assert_eq!(level.get_data(8, 62, 8), 7, "depth -1 + 8");
    assert_eq!(changed, vec![(8, 63, 8), (8, 62, 8)]);
}

#[test]
fn liquid_lava_source_becomes_static_and_spreads_down() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    assert!(level.set_tile(8, 63, 8, 10)); // lava dynamic
    let changed = tick_tile(&mut level, 10, 8, 63, 8);
    // 同水：下方 setTileAndData 的邻居通知把静态岩浆 11 经 `LiquidTileStatic::neighborChanged` 转回动态 10。
    assert_eq!(
        level.get_tile(8, 63, 8),
        10,
        "static 11 re-dynamicized by neighbor update (source behavior)"
    );
    assert_eq!(level.get_tile(8, 62, 8), 10, "below gets flowing lava");
    assert_eq!(level.get_data(8, 62, 8), 8, "depth 0 + 8");
    assert!(changed.contains(&(8, 62, 8)));
}

#[test]
fn liquid_spreads_sideways_when_below_blocked() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    // 石质地面 y=62；x/z 5..=11
    for x in 5..=11 {
        for z in 5..=11 {
            assert!(level.set_tile(x, 62, z, 1));
        }
    }
    assert!(level.set_tile(8, 63, 8, 8)); // flowing water data 1
    assert!(level.set_data(8, 63, 8, 1));
    assert!(level.set_tile(9, 63, 8, 8)); // neighbour source (set_tile 已清 data=0)
    let changed = tick_tile(&mut level, 8, 8, 63, 8);
    // 源：侧向扩散的 setTileAndData 触发 updateNeighborsAt → 静态 9 被邻居通知 re-dynamicize（data 1 保留）。
    assert_eq!(
        level.get_tile(8, 63, 8),
        8,
        "static 9 re-dynamicized by side-spread neighbor update"
    );
    assert_eq!(
        level.get_data(8, 63, 8),
        1,
        "data preserved across setDynamic"
    );
    assert_eq!(level.get_tile(9, 63, 8), 8, "neighbour source untouched");
    let spreads = [(7, 63, 8), (8, 63, 7), (8, 63, 9)];
    for (x, y, z) in spreads {
        assert_eq!(level.get_tile(x, y, z), 8, "side spread at ({x},{y},{z})");
        assert_eq!(
            level.get_data(x, y, z),
            2,
            "neighbour = depth(1)+dropOff(1)"
        );
    }
    assert!(changed.contains(&(7, 63, 8)));
    assert!(changed.contains(&(8, 63, 7)));
    assert!(changed.contains(&(8, 63, 9)));
}
