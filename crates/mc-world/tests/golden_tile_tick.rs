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
