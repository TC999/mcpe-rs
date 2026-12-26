//! 方块破坏掉落 golden 测试（PORT-NET-072 · tile_drop）。

use mc_core::random::Random;
use mc_world::level::Level;
use mc_world::tile_drop::*;

type Drop = (i32, i32, i32);
type DropCase = (u8, i32, Vec<Drop>);

fn drops(level: &Level) -> Vec<Drop> {
    level
        .item_entities
        .iter()
        .map(|it| (it.item.id, it.item.count, it.item.aux_value))
        .collect()
}

#[test]
fn spawn_resources_default_stone_and_grass() {
    let mut level = Level::new();
    let mut rng = Random::new(1);
    spawn_resources(&mut level, 1, 4, 64, 4, 0, 1.0, &mut rng);
    assert_eq!(drops(&level), vec![(1, 1, 0)]);
    let it = &level.item_entities[0];
    assert_eq!(it.throw_time, 10, "源 spawnResources 设 throwTime=10");
    assert!(it.entity.x >= 4.15 && it.entity.x < 4.85);
    assert!(it.entity.y >= 64.15 && it.entity.y < 64.85);
    assert!(it.entity.z >= 4.15 && it.entity.z < 4.85);
    // GrassTile::getResource → Tile::dirt->getResource(0) = 3
    let mut level = Level::new();
    let mut rng = Random::new(1);
    spawn_resources(&mut level, TILE_GRASS, 4, 64, 4, 0, 1.0, &mut rng);
    assert_eq!(drops(&level), vec![(TILE_DIRT as i32, 1, 0)]);
}

#[test]
fn spawn_resources_aux_and_special_tiles() {
    let cases: &[DropCase] = &[
        (TILE_CLOTH, 5, vec![(35, 1, 5)]),
        (TILE_SAPLING, 2, vec![(6, 1, 2)]),
        (TILE_TREE_TRUNK, 1, vec![(17, 1, 1)]),
        (TILE_STONE_BRICK_SMOOTH, 2, vec![(98, 1, 2)]),
        (TILE_QUARTZ_BLOCK, 3, vec![(155, 1, 3)]),
        (TILE_STONE_SLAB, 2, vec![(44, 1, 2), (44, 1, 2)]),
        (TILE_STONE_SLAB_HALF, 5, vec![(44, 1, 5)]),
        (TILE_FURNACE_LIT, 0, vec![(61, 1, 0)]),
        (TILE_DOOR_WOOD, 0, vec![(ITEM_DOOR_WOOD, 1, 0)]),
        (TILE_DOOR_WOOD, 8, vec![]),
        (TILE_DOOR_IRON, 0, vec![(ITEM_DOOR_IRON, 1, 0)]),
        (TILE_DOOR_IRON, 8, vec![]),
        (TILE_BED, 0, vec![(ITEM_BED, 1, 0)]),
        (TILE_BED, 8, vec![]),
        (TILE_COAL_ORE, 0, vec![(ITEM_COAL, 1, 0)]),
        (TILE_EMERALD_ORE, 0, vec![(ITEM_EMERALD, 1, 0)]),
    ];
    for (tile_id, data, expect) in cases {
        let mut level = Level::new();
        let mut rng = Random::new(9);
        spawn_resources(&mut level, *tile_id, 4, 64, 4, *data, 1.0, &mut rng);
        assert_eq!(&drops(&level), expect, "tile={tile_id} data={data}");
    }
    // lapisOre: 4+nextInt(5) 个 blue dye（aux=BLUE=4）
    let mut level = Level::new();
    let mut rng = Random::new(3);
    spawn_resources(&mut level, TILE_LAPIS_ORE, 4, 64, 4, 0, 1.0, &mut rng);
    let d = drops(&level);
    assert!((4..=8).contains(&d.len()), "lapis count in 4..=8: {d:?}");
    assert!(d.iter().all(|x| *x == (ITEM_DYE_POWDER, 1, DYE_BLUE)));
    // lightGem: 2+nextInt(3) 个 yellowDust
    let mut level = Level::new();
    let mut rng = Random::new(3);
    spawn_resources(&mut level, TILE_LIGHT_GEM, 4, 64, 4, 0, 1.0, &mut rng);
    let d = drops(&level);
    assert!((2..=4).contains(&d.len()), "lightGem count in 2..=4: {d:?}");
    assert!(d.iter().all(|x| *x == (ITEM_YELLOW_DUST, 1, 0)));
    // melon: 3+nextInt(5) 个 melon
    let mut level = Level::new();
    let mut rng = Random::new(3);
    spawn_resources(&mut level, TILE_MELON, 4, 64, 4, 0, 1.0, &mut rng);
    let d = drops(&level);
    assert!((3..=7).contains(&d.len()), "melon count in 3..=7: {d:?}");
    assert!(d.iter().all(|x| *x == (ITEM_MELON, 1, 0)));
}

#[test]
fn spawn_resources_crop_and_melon_stem_extra_seeds() {
    // 成熟作物 (data=7)：1 个 wheat + 最多 3 个 seeds_wheat
    let mut level = Level::new();
    let mut rng = Random::new(11);
    spawn_resources(&mut level, TILE_CROPS, 4, 64, 4, 7, 1.0, &mut rng);
    let d = drops(&level);
    assert_eq!(
        d.iter().filter(|x| **x == (ITEM_WHEAT, 1, 0)).count(),
        1,
        "{d:?}"
    );
    assert!(d
        .iter()
        .all(|x| *x == (ITEM_WHEAT, 1, 0) || *x == (ITEM_SEEDS_WHEAT, 1, 0)));
    assert!(
        d.iter().filter(|x| **x == (ITEM_SEEDS_WHEAT, 1, 0)).count() <= 3,
        "{d:?}"
    );
    // 未成熟作物 (data=0)：无 wheat，仅可能 seeds_wheat
    let mut level = Level::new();
    let mut rng = Random::new(11);
    spawn_resources(&mut level, TILE_CROPS, 4, 64, 4, 0, 1.0, &mut rng);
    let d = drops(&level);
    assert!(d.iter().all(|x| *x == (ITEM_SEEDS_WHEAT, 1, 0)), "{d:?}");
    // 西瓜茎 (data=15)：基类 getResource=-1 → 无基础掉落；3 次 nextInt(15)>15 恒假 → 3 个 seeds_melon
    let mut level = Level::new();
    let mut rng = Random::new(5);
    spawn_resources(&mut level, TILE_MELON_STEM, 4, 64, 4, 15, 1.0, &mut rng);
    assert_eq!(
        drops(&level),
        vec![(ITEM_SEEDS_MELON, 1, 0); 3],
        "melon stem data=15 → 3 seeds"
    );
}

#[test]
fn spawn_resources_leaves_scan_sapling_and_apple() {
    // 常绿树叶 data=1：只可能掉 sapling(aux=1)，不会掉苹果
    let mut saw_sapling = false;
    for seed in 0..200i64 {
        let mut level = Level::new();
        let mut rng = Random::new(seed);
        spawn_resources(&mut level, TILE_LEAVES, 4, 64, 4, 1, 1.0, &mut rng);
        for d in drops(&level) {
            assert_eq!(d, (TILE_SAPLING as i32, 1, 1), "seed={seed}");
            saw_sapling = true;
        }
    }
    assert!(saw_sapling, "scan 200 seeds should find sapling drop");
    // 普通树叶 data=0：可能掉 sapling(aux=0) 或 apple(aux=0)
    let mut saw_apple = false;
    let mut saw_sapling = false;
    for seed in 0..2000i64 {
        let mut level = Level::new();
        let mut rng = Random::new(seed);
        spawn_resources(&mut level, TILE_LEAVES, 4, 64, 4, 0, 1.0, &mut rng);
        for d in drops(&level) {
            assert!(
                d == (TILE_SAPLING as i32, 1, 0) || d == (ITEM_APPLE, 1, 0),
                "seed={seed} drop={d:?}"
            );
            if d == (ITEM_APPLE, 1, 0) {
                saw_apple = true;
            } else {
                saw_sapling = true;
            }
        }
    }
    assert!(
        saw_sapling && saw_apple,
        "scan 2000 seeds: sapling={saw_sapling} apple={saw_apple}"
    );
}

#[test]
fn tallgrass_drop_scan_and_shears_player_destroy() {
    let mut saw_seed = false;
    let mut saw_none = false;
    for seed in 0..200i64 {
        let mut level = Level::new();
        let mut rng = Random::new(seed);
        spawn_resources(&mut level, TILE_TALLGRASS, 4, 64, 4, 0, 1.0, &mut rng);
        let d = drops(&level);
        if d.is_empty() {
            saw_none = true;
        } else {
            assert_eq!(d, vec![(ITEM_SEEDS_WHEAT, 1, 0)]);
            saw_seed = true;
        }
    }
    assert!(saw_seed && saw_none, "nextInt(8)==0 → seeds; else -1");
    // shears：掉落 tallgrass 方块本身（aux=data）
    let mut level = Level::new();
    let mut rng = Random::new(0);
    player_destroy(
        &mut level,
        TILE_TALLGRASS,
        4,
        64,
        4,
        3,
        Some(ITEM_SHEARS),
        &mut rng,
    );
    assert_eq!(drops(&level), vec![(TILE_TALLGRASS as i32, 1, 3)]);
    // 非 shears：与 spawn_resources 同路径
    let mut l1 = Level::new();
    let mut l2 = Level::new();
    let mut r1 = Random::new(42);
    let mut r2 = Random::new(42);
    player_destroy(&mut l1, TILE_TALLGRASS, 4, 64, 4, 0, None, &mut r1);
    spawn_resources(&mut l2, TILE_TALLGRASS, 4, 64, 4, 0, 1.0, &mut r2);
    assert_eq!(drops(&l1), drops(&l2));
    // leaves + shears：掉 leaves 方块（aux = data & 3）
    let mut level = Level::new();
    let mut rng = Random::new(0);
    player_destroy(
        &mut level,
        TILE_LEAVES,
        4,
        64,
        4,
        5,
        Some(ITEM_SHEARS),
        &mut rng,
    );
    assert_eq!(drops(&level), vec![(TILE_LEAVES as i32, 1, 1)]);
}

#[test]
fn player_destroy_non_special_tiles_fall_back_to_spawn_resources() {
    // 石头 + shears：不特殊处理 → 默认掉落石头
    let mut level = Level::new();
    let mut rng = Random::new(0);
    player_destroy(&mut level, 1, 4, 64, 4, 0, Some(ITEM_SHEARS), &mut rng);
    assert_eq!(drops(&level), vec![(1, 1, 0)]);
    // dirt (material DIRT always_destroyable)
    let mut level = Level::new();
    let mut rng = Random::new(0);
    player_destroy(&mut level, TILE_DIRT, 4, 64, 4, 0, None, &mut rng);
    assert_eq!(drops(&level), vec![(TILE_DIRT as i32, 1, 0)]);
}

#[test]
fn spawn_resources_client_side_is_noop() {
    let mut level = Level::new();
    level.is_client_side = true;
    let mut rng = Random::new(0);
    spawn_resources(&mut level, 1, 4, 64, 4, 0, 1.0, &mut rng);
    assert!(level.item_entities.is_empty());
    // 客户端 playerDestroy（shears 分支要求 !isClientSide → 走 super → 仍空）
    player_destroy(
        &mut level,
        TILE_LEAVES,
        4,
        64,
        4,
        0,
        Some(ITEM_SHEARS),
        &mut rng,
    );
    assert!(level.item_entities.is_empty());
}

#[test]
fn resource_tables_match_source_overrides() {
    let mut rng = Random::new(0);
    assert_eq!(resource(TILE_GRASS, 0, &mut rng), 3);
    assert_eq!(resource(1, 0, &mut rng), 1);
    assert_eq!(resource(TILE_COAL_ORE, 0, &mut rng), ITEM_COAL);
    assert_eq!(resource(TILE_EMERALD_ORE, 0, &mut rng), ITEM_EMERALD);
    assert_eq!(resource(TILE_LAPIS_ORE, 0, &mut rng), ITEM_DYE_POWDER);
    assert_eq!(resource(TILE_DOOR_WOOD, 0, &mut rng), ITEM_DOOR_WOOD);
    assert_eq!(resource(TILE_DOOR_WOOD, 8, &mut rng), 0);
    assert_eq!(resource(TILE_DOOR_IRON, 0, &mut rng), ITEM_DOOR_IRON);
    assert_eq!(resource(TILE_FURNACE, 0, &mut rng), TILE_FURNACE as i32);
    assert_eq!(resource(TILE_FURNACE_LIT, 0, &mut rng), TILE_FURNACE as i32);
    assert_eq!(resource(TILE_LIGHT_GEM, 0, &mut rng), ITEM_YELLOW_DUST);
    assert_eq!(resource(TILE_MELON, 0, &mut rng), ITEM_MELON);
    assert_eq!(
        resource(TILE_STONE_SLAB, 0, &mut rng),
        TILE_STONE_SLAB_HALF as i32
    );
    assert_eq!(
        resource(TILE_STONE_SLAB_HALF, 0, &mut rng),
        TILE_STONE_SLAB_HALF as i32
    );
    assert_eq!(resource(TILE_LEAVES, 0, &mut rng), TILE_SAPLING as i32);
    assert_eq!(spawn_resources_aux_value(TILE_LAPIS_ORE, 0), DYE_BLUE);
    assert_eq!(spawn_resources_aux_value(TILE_LEAVES, 5), 1);
    assert_eq!(spawn_resources_aux_value(TILE_SAPLING, 3), 3);
    assert_eq!(spawn_resources_aux_value(TILE_STONE_SLAB, 9), 1);
    assert_eq!(spawn_resources_aux_value(TILE_CLOTH, 7), 7);
    assert_eq!(spawn_resources_aux_value(TILE_STONE_BRICK_SMOOTH, 2), 2);
    assert_eq!(spawn_resources_aux_value(TILE_QUARTZ_BLOCK, 3), 3);
    assert_eq!(spawn_resources_aux_value(TILE_TREE_TRUNK, 1), 1);
    assert_eq!(spawn_resources_aux_value(1, 5), 0);
    assert_eq!(resource_count(TILE_STONE_SLAB, &mut rng), 2);
    assert_eq!(resource_count(TILE_STONE_SLAB_HALF, &mut rng), 1);
    assert_eq!(resource_count(TILE_CROPS, &mut rng), 1);
    let c = resource_count(TILE_LAPIS_ORE, &mut rng);
    assert!((4..=8).contains(&c));
}

/// PORT-NET-094：`GravelTile::getResource`（GravelTile.h:24-27）：`nextInt(10)==0` → flint(318)，否则砾石(13)。
#[test]
fn gravel_resource_returns_flint_ten_percent() {
    // 直接路径：找 nextInt(10)==0 与 !=0 的 seed
    let flint_seed = (0..64i64)
        .find(|s| Random::new(*s).next_int_bounded(10) == 0)
        .expect("flint seed");
    let gravel_seed = (0..64i64)
        .find(|s| Random::new(*s).next_int_bounded(10) != 0)
        .expect("gravel seed");
    assert_eq!(
        resource(TILE_GRAVEL, 0, &mut Random::new(flint_seed)),
        ITEM_FLINT
    );
    assert_eq!(
        resource(TILE_GRAVEL, 0, &mut Random::new(gravel_seed)),
        TILE_GRAVEL as i32
    );
    // spawnResources 路径：先 next_float() 门控，再 resource → nextInt(10)
    let s_flint = (0..256i64)
        .find(|s| {
            let mut r = Random::new(*s);
            r.next_float();
            r.next_int_bounded(10) == 0
        })
        .expect("spawn flint seed");
    let mut level = Level::new();
    let mut rng = Random::new(s_flint);
    spawn_resources(&mut level, TILE_GRAVEL, 4, 64, 4, 0, 1.0, &mut rng);
    assert_eq!(drops(&level), vec![(ITEM_FLINT, 1, 0)]);
    let s_gravel = (0..256i64)
        .find(|s| {
            let mut r = Random::new(*s);
            r.next_float();
            r.next_int_bounded(10) != 0
        })
        .expect("spawn gravel seed");
    let mut level2 = Level::new();
    let mut rng2 = Random::new(s_gravel);
    spawn_resources(&mut level2, TILE_GRAVEL, 4, 64, 4, 0, 1.0, &mut rng2);
    assert_eq!(drops(&level2), vec![(TILE_GRAVEL as i32, 1, 0)]);
}

/// PORT-NET-097：`tile_drop` 物品 id 与 `item_table` 一致（源 Item 构造 id = 参数+256）。
#[test]
fn item_id_constants_match_item_table() {
    use mc_world::item_table;
    let cases: &[(i32, &str)] = &[
        (ITEM_APPLE, "item.apple"),
        (ITEM_COAL, "item.coal"),
        (ITEM_EMERALD, "item.emerald"),
        (ITEM_SEEDS_WHEAT, "item.seeds"),
        (ITEM_WHEAT, "item.wheat"),
        (ITEM_DOOR_WOOD, "item.doorWood"),
        (ITEM_DOOR_IRON, "item.doorIron"),
        (ITEM_YELLOW_DUST, "item.yellowDust"),
        (ITEM_DYE_POWDER, "item.dyePowder"),
        (ITEM_BED, "item.bed"),
        (ITEM_SHEARS, "item.shears"),
        (ITEM_MELON, "item.melon"),
        (ITEM_SEEDS_MELON, "item.seedsMelon"),
        (ITEM_FLINT, "item.flint"),
    ];
    for (id, desc) in cases {
        let def = item_table::item(*id).unwrap_or_else(|| panic!("missing item {id}"));
        assert_eq!(def.desc_id, *desc, "id {id}");
    }
    assert_eq!(ITEM_SHEARS, 359, "player_destroy shears 分支 id");
    assert_eq!(
        mc_world::entity::mob::kinds::SHEARS_ITEM_ID,
        ITEM_SHEARS,
        "Sheep::interact 与 tile_drop 共享 shears id"
    );
}
