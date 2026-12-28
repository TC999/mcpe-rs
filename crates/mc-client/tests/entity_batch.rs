//! 实体渲染批次（PORT-CLIENT-127）。

use mc_client::entity_batch::{build_mob_batches, mob_render_info};
use mc_core::random::Random;
use mc_world::entity::mob::kinds::mob_types;
use mc_world::entity::mob::Mob;
use mc_world::level::Level;

fn add_mob(level: &mut Level, entity_type: i32, x: f32, y: f32, z: f32) {
    let mut rnd = Random::new(1);
    let mut mob = Mob::new(&level.counter, &mut rnd);
    mob.entity.entity_type = entity_type;
    mob.entity.set_pos(x, y, z);
    level.add_mob(mob);
}

#[test]
fn zombie_batch_uses_zombie_texture_and_full_model() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::ZOMBIE, 8.0, 64.0, 8.0);
    let batches = build_mob_batches(&level, 0.0);
    assert_eq!(batches.len(), 1, "应只有一批");
    assert_eq!(batches[0].texture, "mob/zombie.png");
    // humanoid：6 部件 × 1 cube × 36 顶点
    assert_eq!(batches[0].verts.len(), 216);
}

#[test]
fn unsupported_mob_is_skipped() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::SPIDER, 0.0, 64.0, 0.0);
    assert!(
        build_mob_batches(&level, 0.0).is_empty(),
        "SpiderModel 未移植，应跳过"
    );
}

#[test]
fn batches_group_by_texture() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::ZOMBIE, 0.0, 64.0, 0.0);
    add_mob(&mut level, mob_types::ZOMBIE, 4.0, 64.0, 0.0);
    add_mob(&mut level, mob_types::PIG, 8.0, 64.0, 0.0);
    let batches = build_mob_batches(&level, 0.0);
    assert_eq!(batches.len(), 2, "两类生物应分成两批");
    let zombie = batches
        .iter()
        .find(|b| b.texture == "mob/zombie.png")
        .expect("zombie 批次");
    assert_eq!(zombie.verts.len(), 432, "两只僵尸应合并为一批");
    assert!(batches.iter().any(|b| b.texture == "mob/pig.png"));
}

#[test]
fn brightness_zero_tints_black() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::ZOMBIE, 8.0, 64.0, 8.0);
    let batches = build_mob_batches(&level, 0.0);
    // 无区块 → 源 `hasChunksAt` 为假 → getBrightness=0 → glColor4f(0,0,0,1)
    assert!(
        batches[0].verts.iter().all(|v| v.color == 0xff00_0000),
        "亮度 0 应得到 0xff000000（黑、不透明）"
    );
}

#[test]
fn mob_render_info_matches_source_tables() {
    assert_eq!(
        mob_render_info(mob_types::CHICKEN),
        Some((6, "mob/chicken.png", false))
    );
    assert_eq!(
        mob_render_info(mob_types::COW),
        Some((7, "mob/cow.png", false))
    );
    assert_eq!(
        mob_render_info(mob_types::PIG),
        Some((8, "mob/pig.png", false))
    );
    assert_eq!(
        mob_render_info(mob_types::SHEEP),
        Some((9, "mob/sheep.png", false))
    );
    assert_eq!(
        mob_render_info(mob_types::ZOMBIE),
        Some((11, "mob/zombie.png", true))
    );
    assert_eq!(
        mob_render_info(mob_types::SKELETON),
        Some((12, "mob/skeleton.png", true))
    );
    assert_eq!(
        mob_render_info(mob_types::CREEPER),
        Some((14, "mob/creeper.png", false))
    );
    // PigZombie 继承 Zombie 的渲染器 id，只换纹理
    assert_eq!(
        mob_render_info(mob_types::PIG_ZOMBIE),
        Some((11, "mob/pigzombie.png", true))
    );
    assert_eq!(mob_render_info(mob_types::SPIDER), None);
}
