//! PORT-NET-104（ADR-002 阶段 4b-1）：worldgen 下沉共享与初始出生点。

use mc_core::random::Random;
use mc_world::level::Level;
use mc_world::worldgen::{generate_chunks, generate_world, surface_y, WORLD_CHUNKS};

#[test]
fn generate_world_covers_sixteen_by_sixteen_and_matches_generate_chunks() {
    let seed = 12345;
    let mut world = Level::new();
    generate_world(&mut world, seed);
    assert_eq!(WORLD_CHUNKS, 16);
    assert_eq!(world.chunks.len(), (WORLD_CHUNKS * WORLD_CHUNKS) as usize);

    // 客户端既有入口（以原点为中心 radius=1）与服务端世界共用同一实现：重叠区块逐字节相同。
    let mut centered = Level::new();
    generate_chunks(&mut centered, seed, 1);
    for (cx, cz) in [(0, 0), (1, 1), (0, 1), (1, 0)] {
        let a = &world
            .chunks
            .get(&(cx, cz))
            .expect("world chunk")
            .data
            .blocks;
        let b = &centered
            .chunks
            .get(&(cx, cz))
            .expect("client chunk")
            .data
            .blocks;
        assert_eq!(a, b, "chunk ({cx},{cz}) must match generate_chunks");
    }
}

#[test]
fn generate_world_is_deterministic() {
    let mut a = Level::new();
    let mut b = Level::new();
    generate_world(&mut a, 99);
    generate_world(&mut b, 99);
    assert_eq!(a.chunks.len(), b.chunks.len());
    for (key, chunk) in &a.chunks {
        let other = b.chunks.get(key).expect("same chunk keys");
        assert_eq!(
            chunk.data.blocks, other.data.blocks,
            "chunk {key:?} must be byte-identical"
        );
    }
}

#[test]
fn set_initial_spawn_lands_on_solid_block_within_bounds() {
    let mut level = Level::new();
    generate_world(&mut level, 12345);
    // 源 Level::Level 成员 random(1)（Level.cpp:39）。
    level.random = Random::new(1);
    level.set_initial_spawn();
    let (x, y, z) = level.shared_spawn_pos();
    assert_eq!(y, 64);
    assert!(
        (0..256).contains(&x) && (0..256).contains(&z),
        "spawn ({x},{z}) must be inside the world"
    );
    assert!(level.is_valid_spawn(x, z), "spawn ({x},{z}) must be valid");
    assert_ne!(
        level.get_top_tile(x, z),
        0,
        "spawn column must have a solid top"
    );
    // generate_world 的区块已经覆盖 (0..16, 0..16)，出生点列必须在已生成区块内。
    assert!(level.chunks.contains_key(&(x >> 4, z >> 4)));
}

#[test]
fn top_tile_and_valid_spawn_match_source_rules() {
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    level.set_tile(1, 63, 1, 1); // stone
    assert_eq!(level.get_top_tile(1, 1), 1);
    assert!(level.is_valid_spawn(1, 1));
    level.set_tile(1, 64, 1, 2); // grass above
    assert_eq!(level.get_top_tile(1, 1), 2);
    // invisible_bedrock(95) 顶层 → 无效出生点（Dimension::isValidSpawn）。
    level.set_tile(1, 65, 1, 95);
    assert_eq!(level.get_top_tile(1, 1), 95);
    assert!(!level.is_valid_spawn(1, 1));
    // 空气列 → top=0 → is_solid_render(0)=false。
    assert_eq!(level.get_top_tile(5, 5), 0);
    assert!(!level.is_valid_spawn(5, 5));
    // surface_y 保留在 worldgen（客户端 play 使用）。
    assert_eq!(surface_y(&level, 1, 1), 65.0);
}
