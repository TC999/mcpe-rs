//! 光照传播测试（PORT-WORLD-046）。
//!
//! 对拍基准：Level.cpp:729-839（getRawBrightness/getBrightness）、1789-1868（updateLights）、
//! LightUpdate.cpp:65-194、LevelChunk.cpp:154-243（heightmap/skyLight）、379-403。

use mc_world::level::Level;
use mc_world::lighting::{
    apply_light_update, brightness_ramp, tile_light_block, tile_light_emission, LightLayer,
    LightUpdate,
};

fn flat_chunk() -> Level {
    let mut level = Level::new();
    let chunk = level.ensure_chunk(0, 0);
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..64 {
                chunk.data.blocks[((x << 11) | (z << 7) | y) as usize] = 1;
            }
            chunk.data.blocks[((x << 11) | (z << 7) | 63) as usize] = 2;
        }
    }
    level.recalc_heightmap_chunk(0, 0);
    level
}

#[test]
fn brightness_ramp_matches_formula() {
    // i=0 → v=1 → 0.15；i=15 → v=1/16
    let r0 = brightness_ramp(0);
    assert!((r0 - 0.15).abs() < 1e-5, "ramp(0)={r0}");
    let r15 = brightness_ramp(15);
    let v = 1.0 - 15.0 / 16.0;
    let expect = ((1.0 - v) / (v * 3.0 + 1.0)) * 0.95 + 0.15;
    assert!((r15 - expect).abs() < 1e-5);
    assert!(brightness_ramp(3) > brightness_ramp(0));
}

#[test]
fn light_block_derivation() {
    // 空气 0；石头派生 255；树叶显式 1；水显式 3
    assert_eq!(tile_light_block(0), 0);
    assert_eq!(tile_light_block(1), 255);
    assert_eq!(tile_light_block(18), 1);
    assert_eq!(tile_light_block(8), 3);
    assert_eq!(tile_light_block(50), 0, "火把不阻挡光");
    assert_eq!(tile_light_emission(50), 14, "火把发光 14");
    assert_eq!(tile_light_emission(89), 15, "萤石发光 15");
    assert_eq!(tile_light_emission(1), 0);
}

#[test]
fn recalc_heightmap_and_sky_light_column() {
    let level = flat_chunk();
    let c = level.chunks.get(&(0, 0)).unwrap();
    assert_eq!(c.heightmap[0] as i32, 64, "地表 y=63 → 高度 64");
    // 地面以上的空气列天空光为 15
    assert_eq!(level.get_light_brightness(LightLayer::Sky, 0, 100, 0), 15);
    assert_eq!(level.get_light_brightness(LightLayer::Sky, 0, 64, 0), 15);
    // 地面内为 0
    assert_eq!(level.get_light_brightness(LightLayer::Sky, 0, 63, 0), 0);
    assert!(level.is_sky_lit_at(0, 64, 0));
    assert!(!level.is_sky_lit_at(0, 63, 0));
}

#[test]
fn raw_brightness_uses_sky_darken() {
    let mut level = flat_chunk();
    assert_eq!(level.get_raw_brightness(0, 100, 0, true), 15);
    level.sky_darken = 4;
    assert_eq!(
        level.get_raw_brightness(0, 100, 0, true),
        11,
        "15 - skyDarken"
    );
    assert_eq!(level.get_raw_brightness(0, -1, 0, true), 0, "y<0 → 0");
    assert_eq!(
        level.get_raw_brightness(0, 128, 0, true),
        11,
        "y>=DEPTH 同公式"
    );
}

#[test]
fn block_light_bfs_propagates() {
    let mut level = flat_chunk();
    // 放一个萤石（emission 15）
    assert!(level.set_tile(8, 70, 8, 89));
    while level.update_lights() {}
    assert_eq!(level.get_light_brightness(LightLayer::Block, 8, 70, 8), 15);
    assert_eq!(level.get_light_brightness(LightLayer::Block, 9, 70, 8), 14);
    assert_eq!(level.get_light_brightness(LightLayer::Block, 10, 70, 8), 13);
    assert_eq!(level.get_light_brightness(LightLayer::Block, 11, 70, 8), 12);
    // 空气衰减 1/格
    assert_eq!(level.get_light_brightness(LightLayer::Block, 8, 71, 8), 14);
}

#[test]
fn block_light_stops_at_opaque_block() {
    let mut level = flat_chunk();
    // 光路上放石头墙（x=9）
    assert!(level.set_tile(9, 70, 8, 1));
    assert!(level.set_tile(8, 70, 8, 89));
    while level.update_lights() {}
    assert_eq!(level.get_light_brightness(LightLayer::Block, 8, 70, 8), 15);
    assert_eq!(
        level.get_light_brightness(LightLayer::Block, 9, 70, 8),
        0,
        "石头自身不挡光传播只吸收入射"
    );
    // 光可以绕过单格墙：路径 4 步（右/上/右/下）→ 15-4 = 11（源 BFS 同样如此）
    assert_eq!(level.get_light_brightness(LightLayer::Block, 10, 70, 8), 11);
}

#[test]
fn sky_light_removed_block_floods_down() {
    let mut level = flat_chunk();
    // 头顶挖开一格 → 天空光下灌：setTile 到空气并刷新
    assert!(level.set_tile(5, 63, 5, 0));
    while level.update_lights() {}
    assert_eq!(
        level.get_light_brightness(LightLayer::Sky, 5, 63, 5),
        15,
        "挖开处见天"
    );
    assert_eq!(
        level.get_light_brightness(LightLayer::Sky, 5, 62, 5),
        0,
        "下方石头遮光"
    );
    // 再向下挖穿一格：新高度图=62，y=62 直接见天 → 15（源 isSkyLit 判据 y >= heightmap）
    assert!(level.set_tile(5, 62, 5, 0));
    while level.update_lights() {}
    assert_eq!(level.get_light_brightness(LightLayer::Sky, 5, 62, 5), 15);
    // y=61 是石头 → 0（遮光）
}

#[test]
fn light_update_expand_to_contain() {
    let mut a = LightUpdate::new(LightLayer::Sky, 0, 0, 0, 4, 4, 4);
    // 完全包含 → true
    assert!(a.expand_to_contain(1, 1, 1, 2, 2, 2));
    // 扩 1 且面积增加 ≤2 → 合并
    let mut b = LightUpdate::new(LightLayer::Sky, 0, 0, 0, 1, 1, 1);
    assert!(b.expand_to_contain(2, 0, 0, 2, 1, 1));
    assert_eq!(b.x1, 2);
    // 扩大太多 → 不合并
    let mut c = LightUpdate::new(LightLayer::Sky, 0, 0, 0, 1, 1, 1);
    assert!(!c.expand_to_contain(0, 0, 0, 5, 5, 5));
    assert_eq!(c.x1, 1);
}

#[test]
fn update_light_joins_recent_requests() {
    let mut level = flat_chunk();
    level.lights_enabled = true;
    level.update_light(LightLayer::Block, 1, 70, 1, 1, 70, 1, true);
    let before = level.light_updates.len();
    level.update_light(LightLayer::Block, 1, 70, 1, 1, 70, 1, true);
    assert_eq!(
        level.light_updates.len(),
        before,
        "相邻请求合并（expandToContain）"
    );
    // lightsEnabled=false 时不入队
    level.lights_enabled = false;
    let n = level.light_updates.len();
    level.update_light(LightLayer::Block, 3, 70, 3, 3, 70, 3, true);
    assert_eq!(level.light_updates.len(), n);
}

#[test]
fn apply_light_update_single_voxel() {
    let mut level = flat_chunk();
    // 直接设一个发射源并应用一次更新（不排队）
    level.set_tile_no_update(8, 70, 8, 89);
    let lu = LightUpdate::new(LightLayer::Block, 8, 70, 8, 8, 70, 8);
    apply_light_update(&mut level, &lu);
    assert_eq!(level.get_light_brightness(LightLayer::Block, 8, 70, 8), 15);
}

#[test]
fn update_light_rejects_empty_or_missing_chunk() {
    let mut level = flat_chunk();
    let before = level.light_updates.len();
    // 缺失区块的中点 → 不入队
    level.update_light(LightLayer::Sky, 100, 0, 100, 100, 0, 100, false);
    assert_eq!(level.light_updates.len(), before);
    // 空区块 → 不入队
    level.ensure_chunk(5, 5);
    level.update_light(LightLayer::Sky, 80, 0, 80, 80, 0, 80, false);
    assert_eq!(level.light_updates.len(), before);
}

#[test]
fn update_lights_is_bounded_per_call() {
    let mut level = flat_chunk();
    for i in 0..600 {
        let x = i % 16;
        let z = (i / 16) % 16;
        level.set_tile_no_update(x, 70, z, 89);
        level.update_light(LightLayer::Block, x, 70, z, x, 70, z, false);
    }
    assert!(
        level.update_lights(),
        "超过 500 条 → 返回 true 表示还有剩余"
    );
}

// ---------- 变异测试 ----------

#[test]
fn mutation_attenuation_is_one_per_block() {
    let mut level = flat_chunk();
    assert!(level.set_tile(8, 70, 8, 89));
    while level.update_lights() {}
    let l1 = level.get_light_brightness(LightLayer::Block, 9, 70, 8);
    let l2 = level.get_light_brightness(LightLayer::Block, 10, 70, 8);
    assert_eq!(l1 - l2, 1, "每格衰减 1");
}

#[test]
fn mutation_max_light_block_attenuation_threshold() {
    // tile lightBlock >= 15 且不发光 → 目标 0（源 LightUpdate.cpp:120）
    let mut level = flat_chunk();
    level.set_tile_no_update(8, 70, 8, 89); // 光源
    level.set_tile_no_update(9, 70, 8, 1); // 石头挡
    level.set_tile_no_update(10, 70, 8, 89); // 光源在墙另一侧
    let lu = LightUpdate::new(LightLayer::Block, 9, 70, 8, 9, 70, 8);
    apply_light_update(&mut level, &lu);
    assert_eq!(level.get_light_brightness(LightLayer::Block, 9, 70, 8), 0);
}

#[test]
fn mutation_sky_lit_threshold_uses_heightmap() {
    let level = flat_chunk();
    assert!(level.is_sky_lit_at(0, 64, 0));
    assert!(!level.is_sky_lit_at(0, 63, 0));
    assert!(level.is_sky_lit_at(0, 128, 0), "y>=DEPTH 恒 true");
    assert!(!level.is_sky_lit_at(0, -1, 0));
}
