//! 实体渲染批次（PORT-CLIENT-127）。

use mc_client::entity_batch::{
    build_mob_batches, build_player_batches, build_special_batches, mob_render_info,
};
use mc_core::random::Random;
use mc_world::entity::mob::kinds::mob_types;
use mc_world::entity::mob::Mob;
use mc_world::level::Level;

fn add_mob(level: &mut Level, entity_type: i32, x: f32, y: f32, z: f32) {
    // PORT-CLIENT-128：`hasChunkAt` 需要实体所在区块已加载；测试世界需补 0,0 区块。
    level.ensure_chunk(x as i32 >> 4, z as i32 >> 4);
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
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
    assert_eq!(batches.len(), 1, "应只有一批");
    assert_eq!(batches[0].texture, "mob/zombie.png");
    // humanoid：6 部件 × 1 cube × 36 顶点
    assert_eq!(batches[0].verts.len(), 216);
}

#[test]
fn unsupported_mob_is_skipped() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    // 未知实体类型（SpiderModel 已移植；9999 无对应模型）。
    add_mob(&mut level, 9999, 0.0, 64.0, 0.0);
    assert!(
        build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None).is_empty(),
        "未知实体类型应跳过"
    );
}

#[test]
fn spider_batch_uses_spider_texture_and_all_parts() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::SPIDER, 8.0, 64.0, 8.0);
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
    let b = batches
        .iter()
        .find(|b| b.texture == "mob/spider.png")
        .expect("蜘蛛批次");
    // 11 个部件 × 单 cube 36 顶点
    assert_eq!(b.verts.len(), 11 * 36);
}

#[test]
fn batches_group_by_texture() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::ZOMBIE, 0.0, 64.0, 0.0);
    add_mob(&mut level, mob_types::ZOMBIE, 4.0, 64.0, 0.0);
    add_mob(&mut level, mob_types::PIG, 8.0, 64.0, 0.0);
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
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
    // 无区块 → 源 `hasChunksAt` 为假 → getBrightness=0（PORT-CLIENT-128 前直接可见）。
    let level = Level::new();
    let mut rnd = Random::new(1);
    let mut mob = Mob::new(&level.counter, &mut rnd);
    mob.entity.entity_type = mob_types::ZOMBIE;
    mob.entity.set_pos(8.0, 64.0, 8.0);
    assert_eq!(
        mc_client::entity_batch::entity_brightness(&level, &mob.entity),
        0.0,
        "无区块时亮度应为 0"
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
    assert_eq!(
        mob_render_info(mob_types::SPIDER),
        Some((13, "mob/spider.png", false))
    );
}
#[test]
fn far_entity_is_culled() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::ZOMBIE, 8.0, 64.0, 8.0);
    // 相机距实体很远 → shouldRender 距离-尺寸判定为假
    let batches = build_mob_batches(&level, 0.0, (500.0, 0.0, 500.0), None);
    assert!(batches.is_empty(), "远处实体应被剔除");
}

#[test]
fn entity_in_unloaded_chunk_is_culled() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    // 不调用 ensure_chunk：实体所在区块未加载 → hasChunkAt 为假
    let mut rnd = Random::new(1);
    let mut mob = Mob::new(&level.counter, &mut rnd);
    mob.entity.entity_type = mob_types::ZOMBIE;
    mob.entity.set_pos(8.0, 64.0, 8.0);
    level.add_mob(mob);
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
    assert!(batches.is_empty(), "未加载区块的实体应被剔除");
}

#[test]
fn frustum_culls_entity_behind_camera() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::ZOMBIE, 8.0, 64.0, 8.0);
    // 用 identity proj/modl 构造视锥（P×V）；把实体放在视锥外（x 很大）。
    let proj = [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let view = [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let frustum = mc_render::frustum::Frustum::calculate(&view, &proj);
    let culler = mc_render::frustum::FrustumCuller::new(frustum);
    let batches = build_mob_batches(&level, 0.0, (8.0, 64.0, 8.0), Some(&culler));
    // identity 视锥只包含 [-1,1]^3；实体在 (8,64,8) 之外 → 应被剔除。
    assert!(batches.is_empty(), "视锥外实体应被剔除");
}
#[test]
fn item_entity_flat_batch_uses_items_texture() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut rnd = Random::new(1);
    let e = mc_world::entity::Entity::new(&level.counter);
    let item = mc_world::item_instance::ItemInstance::new(288, 1, 0);
    level
        .item_entities
        .push(mc_world::entity::item::ItemEntity::new_at(
            e, 8.0, 64.0, 8.0, item, &mut rnd,
        ));
    let batches = build_special_batches(&level, 0.0, 0.0, (4.0, 64.0, 4.0), None);
    let b = batches
        .iter()
        .find(|b| b.texture == "gui/items.png")
        .expect("物品批次");
    assert_eq!(b.verts.len(), 6, "单份平面图标 quad 应为 6 顶点");
}

#[test]
fn primed_tnt_and_falling_tile_batches() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut rnd = Random::new(1);
    level
        .primed_tnts
        .push(mc_world::entity::primed_tnt::PrimedTnt::new_at(
            &level.counter,
            8.0,
            64.0,
            8.0,
            &mut rnd,
        ));
    level
        .falling_tiles
        .push(mc_world::entity::falling_tile::FallingTile::new_at(
            &level.counter,
            8.0,
            64.0,
            8.0,
            12,
            0,
        ));
    let batches = build_special_batches(&level, 0.0, 0.0, (4.0, 64.0, 4.0), None);
    let terrain = batches
        .iter()
        .find(|b| b.texture == "terrain.png")
        .expect("地形批次");
    // TNT 36 + 下落方块 36
    assert_eq!(terrain.verts.len(), 72);
}
#[test]
fn hurt_mob_produces_overlay_batch() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::ZOMBIE, 8.0, 64.0, 8.0);
    level.mobs[0].hurt_time = 5;
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
    let normal = batches
        .iter()
        .find(|b| b.texture == "mob/zombie.png" && !b.overlay)
        .expect("正常批次");
    let overlay = batches.iter().find(|b| b.overlay).expect("overlay 批次");
    assert_eq!(overlay.texture, "mob/zombie.png");
    assert_eq!(normal.verts.len(), 216);
    assert_eq!(overlay.verts.len(), 216);
    // overlay 批次位于正常批次之后
    let last_normal = batches.iter().rposition(|b| !b.overlay).unwrap();
    let overlay_pos = batches.iter().position(|b| b.overlay).unwrap();
    assert!(overlay_pos > last_normal, "overlay 应在正常批次之后");
}

#[test]
fn unhurt_mob_has_no_overlay_batch() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    add_mob(&mut level, mob_types::PIG, 8.0, 64.0, 8.0);
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
    assert!(
        batches.iter().all(|b| !b.overlay),
        "未受伤不应有 overlay 批次"
    );
}
#[test]
fn sheep_with_wool_gets_fur_batch() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut rnd = Random::new(1);
    let mut mob = mc_world::entity::mob::kinds::spawn_sheep(&level.counter, &mut rnd);
    mob.entity.set_pos(8.0, 64.0, 8.0);
    level.add_mob(mob);
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
    assert!(batches.iter().any(|b| b.texture == "mob/sheep.png"));
    let fur = batches
        .iter()
        .find(|b| b.texture == "mob/sheep_fur.png")
        .expect("未剪毛羊应有毛皮批次");
    assert!(!fur.verts.is_empty());
}

#[test]
fn sheared_sheep_has_no_fur_batch() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut rnd = Random::new(1);
    let mut mob = mc_world::entity::mob::kinds::spawn_sheep(&level.counter, &mut rnd);
    mob.entity.set_pos(8.0, 64.0, 8.0);
    mob.sheep_set_sheared(true);
    level.add_mob(mob);
    let batches = build_mob_batches(&level, 0.0, (4.0, 64.0, 4.0), None);
    assert!(batches.iter().all(|b| b.texture != "mob/sheep_fur.png"));
}

fn add_player(level: &mut Level, x: f32, y: f32, z: f32) -> usize {
    level.ensure_chunk(x as i32 >> 4, z as i32 >> 4);
    let mut rnd = Random::new(1);
    let mut p = mc_world::entity::mob::player::Player::new(
        &level.counter,
        &mut rnd,
        false,
        (x as i32, y as i32, z as i32),
    );
    p.mob.entity.set_pos(x, y, z);
    level.add_player(p)
}

#[test]
fn player_batch_uses_char_texture_and_humanoid() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    let idx = add_player(&mut level, 8.0, 64.0, 8.0);
    let batches = build_player_batches(&level, 0.0, true, Some(idx));
    let b = batches
        .iter()
        .find(|b| b.texture == "mob/char.png")
        .expect("玩家批次");
    // HumanoidModel：6 部件 × 1 cube × 36 顶点
    assert_eq!(b.verts.len(), 216);
}

#[test]
fn first_person_local_player_is_skipped() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    let idx = add_player(&mut level, 8.0, 64.0, 8.0);
    let batches = build_player_batches(&level, 0.0, false, Some(idx));
    assert!(
        batches.iter().all(|b| b.texture != "mob/char.png"),
        "第一人称本地玩家应跳过"
    );
}

#[test]
fn third_person_local_player_is_drawn() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    let idx = add_player(&mut level, 8.0, 64.0, 8.0);
    let batches = build_player_batches(&level, 0.0, true, Some(idx));
    assert!(batches.iter().any(|b| b.texture == "mob/char.png"));
}

#[test]
fn armor_layer_produces_armor_texture() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    let idx = add_player(&mut level, 8.0, 64.0, 8.0);
    // 源 ArmorItem：铁头盔 id 为 306/307 等；用 item_table 查一个 Armor 物品。
    let armor_id = mc_world::item_table::item(306)
        .map(|d| d.id)
        .expect("头盔物品 306");
    level.entities[idx].armor[0] = mc_world::item_instance::ItemInstance::new(armor_id, 1, 0);
    let batches = build_player_batches(&level, 0.0, true, Some(idx));
    // 头盔：modelIndex*2 + 0 → armor/<material>_1.png
    assert!(
        batches
            .iter()
            .any(|b| b.texture.starts_with("armor/") && b.texture.ends_with("_1.png")),
        "应产出头盔护甲批次"
    );
}

#[test]
fn special_far_entity_is_culled() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut rnd = Random::new(1);
    let e = mc_world::entity::Entity::new(&level.counter);
    let item = mc_world::item_instance::ItemInstance::new(288, 1, 0);
    level
        .item_entities
        .push(mc_world::entity::item::ItemEntity::new_at(
            e, 8.0, 64.0, 8.0, item, &mut rnd,
        ));
    let batches = build_special_batches(&level, 0.0, 0.0, (500.0, 0.0, 500.0), None);
    assert!(batches.is_empty(), "远处特殊实体应被剔除");
}

#[test]
fn special_in_unloaded_chunk_is_culled() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    let mut rnd = Random::new(1);
    let e = mc_world::entity::Entity::new(&level.counter);
    let item = mc_world::item_instance::ItemInstance::new(288, 1, 0);
    level
        .item_entities
        .push(mc_world::entity::item::ItemEntity::new_at(
            e, 8.0, 64.0, 8.0, item, &mut rnd,
        ));
    let batches = build_special_batches(&level, 0.0, 0.0, (4.0, 64.0, 4.0), None);
    assert!(batches.is_empty(), "未加载区块的特殊实体应被剔除");
}

#[test]
fn special_frustum_culls_entity_behind_camera() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut rnd = Random::new(1);
    level
        .primed_tnts
        .push(mc_world::entity::primed_tnt::PrimedTnt::new_at(
            &level.counter,
            8.0,
            64.0,
            8.0,
            &mut rnd,
        ));
    let proj = [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let view = [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let frustum = mc_render::frustum::Frustum::calculate(&view, &proj);
    let culler = mc_render::frustum::FrustumCuller::new(frustum);
    let batches = build_special_batches(&level, 0.0, 0.0, (8.0, 64.0, 8.0), Some(&culler));
    assert!(batches.is_empty(), "视锥外的特殊实体应被剔除");
}

#[test]
fn special_batches_sorted_by_renderer_id() {
    mc_core::mth::init_mth();
    let mut level = Level::new();
    level.ensure_chunk(0, 0);
    let mut rnd = Random::new(1);
    let e = mc_world::entity::Entity::new(&level.counter);
    let item = mc_world::item_instance::ItemInstance::new(288, 1, 0);
    level
        .item_entities
        .push(mc_world::entity::item::ItemEntity::new_at(
            e, 9.0, 64.0, 9.0, item, &mut rnd,
        ));
    level
        .primed_tnts
        .push(mc_world::entity::primed_tnt::PrimedTnt::new_at(
            &level.counter,
            8.0,
            64.0,
            8.0,
            &mut rnd,
        ));
    level
        .falling_tiles
        .push(mc_world::entity::falling_tile::FallingTile::new_at(
            &level.counter,
            8.0,
            64.0,
            8.0,
            12,
            0,
        ));
    let batches = build_special_batches(&level, 0.0, 0.0, (4.0, 64.0, 4.0), None);
    // renderer_id：TNT=2 → item=4 → falling=20；首次出现的纹理顺序即批次的首次出现顺序
    assert_eq!(batches[0].texture, "terrain.png", "TNT 应在最前");
    assert_eq!(batches[1].texture, "gui/items.png", "item 在 TNT 之后");
}
