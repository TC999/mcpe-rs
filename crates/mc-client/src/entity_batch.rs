//! 实体渲染批次（源 LevelRenderer::renderEntities + EntityRenderDispatcher::render）。
//!
//! 对应 PORT-CLIENT-127/128：把 Level.mobs 转成 EntityView，按实体类型选模型/纹理，
//! 调 Dispatcher::bake 产出世界空间顶点，再按纹理名分组；128 接入剔除与排序。

use mc_core::mth;
use mc_render::entity_model::{
    ChickenModel, CowModel, CreeperModel, HumanoidModel, PigModel, SheepFurModel, SheepModel,
    SkeletonModel, SpiderModel, ZombieModel,
};
use mc_render::entity_render::{Dispatcher, EntityView, RenderableModel};
use mc_render::frustum::FrustumCuller;
use mc_render::tesselator::Vertex;
use mc_render::transform::TransformStack;
use mc_world::entity::mob::kinds::mob_types;
use mc_world::entity::mob::player::Player;
use mc_world::entity::mob::Mob;
use mc_world::level::Level;

/// 一批同纹理的实体顶点（源「bindTexture → draw」的等价结构）。
#[derive(Debug, Clone, PartialEq)]
pub struct EntityBatch {
    pub texture: &'static str,
    pub verts: Vec<Vertex>,
    /// 受伤/死亡红色 overlay 批次（PORT-CLIENT-130：用 `pipeline.overlay` 绘制）。
    pub overlay: bool,
}

/// 源各 Mob 子类构造器里设的 entityRendererId 与 textureName。
///
/// 返回 (rendererId, texture, humanoid)；None = 本实现尚未移植该模型。
/// 依据：EntityRendererId.h:4-26、Chicken.cpp:15-17、Cow.cpp:9-11、Pig.cpp:6-8、
/// Sheep.cpp:30-32、Zombie.cpp:20-21、Skeleton.cpp:9-10、Creeper.cpp:13-14、
/// PigZombie.cpp:13（继承 Zombie 的渲染器 id，仅覆写 getTexture）。
pub fn mob_render_info(entity_type: i32) -> Option<(i32, &'static str, bool)> {
    match entity_type {
        mob_types::CHICKEN => Some((6, "mob/chicken.png", false)),
        mob_types::COW => Some((7, "mob/cow.png", false)),
        mob_types::PIG => Some((8, "mob/pig.png", false)),
        mob_types::SHEEP => Some((9, "mob/sheep.png", false)),
        mob_types::ZOMBIE => Some((11, "mob/zombie.png", true)),
        mob_types::SKELETON => Some((12, "mob/skeleton.png", true)),
        mob_types::CREEPER => Some((14, "mob/creeper.png", false)),
        // 源 PigZombie extends Zombie：渲染器仍是 ER_ZOMBIE_RENDERER（Zombie.cpp:20）。
        mob_types::PIG_ZOMBIE => Some((11, "mob/pigzombie.png", true)),
        // 源 `Spider.cpp:10-11`：`entityRendererId = ER_SPIDER_RENDERER`、`textureName = "mob/spider.png"`。
        mob_types::SPIDER => Some((13, "mob/spider.png", false)),
        _ => None,
    }
}

/// 按实体类型构造模型（humanoid 决定 HumanoidMobRenderer 的持物/潜行标志）。
pub fn mob_model(entity_type: i32) -> Option<(Box<dyn RenderableModel>, bool)> {
    match entity_type {
        mob_types::CHICKEN => Some((Box::new(ChickenModel::new()), false)),
        mob_types::COW => Some((Box::new(CowModel::new()), false)),
        mob_types::PIG => Some((Box::new(PigModel::new(0.0)), false)),
        mob_types::SHEEP => Some((Box::new(SheepModel::new()), false)),
        mob_types::ZOMBIE | mob_types::PIG_ZOMBIE => Some((Box::new(ZombieModel::new()), true)),
        mob_types::SKELETON => Some((Box::new(SkeletonModel::new()), true)),
        mob_types::CREEPER => Some((Box::new(CreeperModel::new(0.0)), false)),
        mob_types::SPIDER => Some((Box::new(SpiderModel::new()), false)),
        _ => None,
    }
}

/// 源 Entity::getBrightness(a)（Entity.cpp:402-412）。
///
/// 取包围盒中段的高度采样点；只有该包围盒完全落在已加载区块内时才有亮度，
/// 否则返回 0（源 level->hasChunksAt(...) 为假）。
pub fn entity_brightness(level: &Level, e: &mc_world::entity::Entity) -> f32 {
    let x_tile = mth::floor(e.x);
    let hh = (e.bb.y1 - e.bb.y0) * 0.66;
    let y_tile = mth::floor(e.y - e.height_offset + hh);
    let z_tile = mth::floor(e.z);
    if level.has_chunks_at_box(
        mth::floor(e.bb.x0),
        mth::floor(e.bb.y0),
        mth::floor(e.bb.z0),
        mth::floor(e.bb.x1),
        mth::floor(e.bb.y1),
        mth::floor(e.bb.z1),
    ) {
        level.get_brightness(x_tile, y_tile, z_tile)
    } else {
        0.0
    }
}

/// 生物 → 渲染视图（源 Mob 的渲染字段快照）。
pub fn mob_view(mob: &Mob, level: &Level) -> EntityView {
    let e = &mob.entity;
    let (renderer_id, _, _) = mob_render_info(e.entity_type).unwrap_or((0, "mob/char.png", false));
    EntityView {
        x: e.x,
        y: e.y,
        z: e.z,
        x_old: e.x_old,
        y_old: e.y_old,
        z_old: e.z_old,
        y_rot: e.y_rot,
        y_rot_o: e.y_rot_o,
        x_rot: e.x_rot,
        x_rot_o: e.x_rot_o,
        y_body_rot: mob.y_body_rot,
        y_body_rot_o: mob.y_body_rot_o,
        height_offset: e.height_offset,
        walk_anim_speed: mob.walk_anim_speed,
        walk_anim_speed_o: mob.walk_anim_speed_o,
        walk_anim_pos: mob.walk_anim_pos,
        tick_count: e.tick_count,
        death_time: mob.death_time,
        hurt_time: mob.hurt_time,
        attack_anim: mob.attack_anim,
        o_attack_anim: mob.o_attack_anim,
        // 源 0.6.1 的生物无 age 字段（isBaby() 恒 false；差异见任务卡 OPEN-Q-2）。
        is_baby: false,
        is_sneaking: mob.sneaking,
        // 源 getCarriedItem() 只有 Player/PigZombie 覆写，本卡不建持物模型。
        has_carried_item: false,
        brightness: entity_brightness(level, e),
        renderer_id,
    }
}

/// 剔除用视图（源 Entity 的剔除字段；shouldRender + culler.isVisible + hasChunkAt）。
pub fn cull_view(mob: &Mob) -> crate::level_cull::EntityView {
    let e = &mob.entity;
    let (renderer_id, _, _) = mob_render_info(e.entity_type).unwrap_or((0, "mob/char.png", false));
    let bb = e.bb;
    crate::level_cull::EntityView {
        x: e.x,
        y: e.y,
        z: e.z,
        x_old: e.x_old,
        y_old: e.y_old,
        z_old: e.z_old,
        bb: (bb.x0, bb.y0, bb.z0, bb.x1, bb.y1, bb.z1),
        view_scale: 1.0,
        renderer_id,
        is_player: false,
        sleeping: false,
    }
}

/// 已加载区块位图（源 LevelRenderer::renderEntities 的 chunkMap）。
///
/// 下标 = (x >> 4) * map_width + (z >> 4)。
/// 把 Level.chunks 的 (cx, cz) 键集映射到位图；map_width 为 x 方向跨度。
pub fn chunk_map(level: &Level) -> (Vec<bool>, i32) {
    let keys: Vec<(i32, i32)> = level.chunks.keys().copied().collect();
    if keys.is_empty() {
        return (Vec::new(), 0);
    }
    // `has_chunk_at(x,y,z)` 用 `(x>>4, z>>4)` 直接索引 `[cx*map_width+cz]`，
    // 且要求 `0 <= cx,cz < map_width`（源 `Level::hasChunkAt`）。
    // 因此 map_width = max(最大区块坐标)+1，每个已加载区块放到其绝对 `(cx,cz)` 位。
    let max_c = keys.iter().map(|(x, z)| (*x).max(*z)).max().unwrap();
    let w = (max_c + 1) as usize;
    let mut bits = vec![false; w * w];
    for (x, z) in &keys {
        let cx = (*x).max(0) as usize;
        let cz = (*z).max(0) as usize;
        if cx < w && cz < w {
            bits[cx * w + cz] = true;
        }
    }
    (bits, w as i32)
}

/// 构建全部 mob 的渲染批次（剔除 + 排序 + 按纹理分组）。
///
/// 源 LevelRenderer::renderEntities（LevelRenderer.cpp:911-963）：
/// shouldRender → culler.isVisible → 第一人称跳过 → hasChunkAt → render_sort。
/// cam 为相机插值坐标；culler 为当前视锥（None = 跳过视锥剔除）。
pub fn build_mob_batches(
    level: &Level,
    a: f32,
    cam: (f32, f32, f32),
    culler: Option<&FrustumCuller>,
) -> Vec<EntityBatch> {
    let mut out: Vec<EntityBatch> = Vec::new();
    let (cmap, cmap_w) = chunk_map(level);
    let cull_views: Vec<crate::level_cull::EntityView> = level.mobs.iter().map(cull_view).collect();
    let visible = vec![true; cull_views.len()];
    let mut sel = crate::level_cull::select_render_entities(
        &cull_views,
        cam.0,
        cam.1,
        cam.2,
        &visible,
        true, // third_person：mob 表不含相机玩家
        None,
        &cmap,
        cmap_w,
    );
    crate::level_cull::render_sort(&cull_views, &mut sel);
    for i in sel {
        let mob = &level.mobs[i];
        let Some((texture, _)) = mob_render_info(mob.entity.entity_type).map(|(_, t, h)| (t, h))
        else {
            continue;
        };
        let Some((mut model, humanoid)) = mob_model(mob.entity.entity_type) else {
            continue;
        };
        if let Some(c) = culler {
            if !c.is_visible(&mob.entity.bb) {
                continue;
            }
        }
        let view = mob_view(mob, level);
        let needs_overlay = mob.hurt_time > 0 || mob.death_time > 0;
        let mut st = TransformStack::new();
        let mut all = Vec::new();
        if needs_overlay {
            // 源 `MobRenderer.cpp:92-131`：正常一遍 + 受伤/死亡 overlay 一遍。
            Dispatcher::default().bake_overlay(
                &view,
                a,
                humanoid,
                model.as_mut(),
                &mut st,
                &mut all,
            );
            let half = all.len() / 2;
            let overlay_verts = all.split_off(half);
            push_batch(&mut out, texture, all, false);
            push_batch(&mut out, texture, overlay_verts, true);
        } else {
            Dispatcher::default().bake(&view, a, humanoid, model.as_mut(), &mut st, &mut all);
            push_batch(&mut out, texture, all, false);
        }
        // PORT-CLIENT-131：羊皮毛层（源 `SheepRenderer::prepareArmor`：layer 0 且未剪毛）。
        if mob.entity.entity_type == mob_types::SHEEP && !mob.sheep_is_sheared() {
            let color = mob.sheep_color().clamp(0, 15) as usize;
            let c = mc_world::entity::mob::kinds::SHEEP_COLORS[color];
            let br = view.brightness;
            let tint = [br * c[0], br * c[1], br * c[2], 1.0];
            let mut fur = SheepFurModel::new();
            let mut st_fur = TransformStack::new();
            let mut fur_verts = Vec::new();
            Dispatcher::default().bake_tinted(
                &view,
                a,
                false,
                &mut fur,
                &mut st_fur,
                tint,
                &mut fur_verts,
            );
            push_batch(
                &mut out,
                crate::textures::name::MOB_SHEEP_FUR,
                fur_verts,
                false,
            );
        }
    }
    out
}

/// 物品图标索引（源 `ItemInstance::getIcon()`）：方块 id 走 tile 纹理，物品查 `item_table`。
pub fn item_icon(id: i32, _aux: i32) -> i32 {
    if id < 256 {
        crate::tile_texture::tile_texture(id as u8)
    } else {
        mc_world::item_table::item(id).map(|d| d.icon).unwrap_or(-1)
    }
}

/// 源 `Tile::getRenderShape()` 的常用 id 映射（未列出的按 `SHAPE_BLOCK`）。
pub fn tile_render_shape(tile_id: i32) -> i32 {
    use crate::render_shape::*;
    match tile_id {
        6 | 30 | 31 | 37 | 38 | 39 | 40 | 83 => SHAPE_CROSS_TEXTURE,
        59 => SHAPE_ROWS,
        81 => SHAPE_CACTUS,
        50 => SHAPE_TORCH,
        64 | 71 => SHAPE_DOOR,
        65 => SHAPE_LADDER,
        8..=11 => SHAPE_WATER,
        51 => SHAPE_FIRE,
        26 => SHAPE_BED,
        53 | 67 | 108 | 109 | 114 | 128 | 156 => SHAPE_STAIRS,
        85 => SHAPE_FENCE,
        107 => SHAPE_FENCE_GATE,
        102 => SHAPE_IRON_FENCE,
        63 | 68 => SHAPE_INVISIBLE,
        105 => SHAPE_STEM,
        _ => SHAPE_BLOCK,
    }
}

fn interp_entity(e: &mc_world::entity::Entity, a: f32) -> (f32, f32, f32) {
    (
        e.x_old + (e.x - e.x_old) * a,
        e.y_old + (e.y - e.y_old) * a,
        e.z_old + (e.z - e.z_old) * a,
    )
}

fn push_batch(
    out: &mut Vec<EntityBatch>,
    texture: &'static str,
    verts: Vec<Vertex>,
    overlay: bool,
) {
    if verts.is_empty() {
        return;
    }
    match out
        .iter_mut()
        .find(|b| b.texture == texture && b.overlay == overlay)
    {
        Some(b) => b.verts.extend(verts),
        None => out.push(EntityBatch {
            texture,
            verts,
            overlay,
        }),
    }
}

/// 源 `EntityRendererId`（`EntityRendererId.h:5-25`）：特殊实体的渲染器 id。
pub const RENDERER_TNT: i32 = 2;
pub const RENDERER_ITEM: i32 = 4;
pub const RENDERER_FALLING_TILE: i32 = 20;

/// 特殊实体引用的种类（下标指向对应集合）。
#[derive(Debug, Clone, Copy)]
enum SpecialRef {
    Item(usize),
    Tnt(usize),
    FallingTile(usize),
}

/// 特殊实体的剔除视图（源 `Entity` 的剔除字段）。
fn special_cull_view(
    e: &mc_world::entity::Entity,
    renderer_id: i32,
) -> crate::level_cull::EntityView {
    let bb = e.bb;
    crate::level_cull::EntityView {
        x: e.x,
        y: e.y,
        z: e.z,
        x_old: e.x_old,
        y_old: e.y_old,
        z_old: e.z_old,
        bb: (bb.x0, bb.y0, bb.z0, bb.x1, bb.y1, bb.z1),
        view_scale: e.view_scale,
        renderer_id,
        is_player: false,
        sleeping: false,
    }
}

/// 掉落物 / 点燃 TNT / 下落方块的渲染批次
/// （源 `ItemRenderer` / `TntRenderer` / `FallingTileRenderer`）。
///
/// PORT-CLIENT-134：按 `LevelRenderer::renderEntities`（`LevelRenderer.cpp:911-963`）
/// 接入 `shouldRender` + 视锥 + `hasChunkAt` + `rendererId` 升序排序。
pub fn build_special_batches(
    level: &Level,
    a: f32,
    player_rot_y: f32,
    cam: (f32, f32, f32),
    culler: Option<&FrustumCuller>,
) -> Vec<EntityBatch> {
    use mc_render::entity_special_render as spec;
    use mc_render::tile_renderer::FaceParams;
    let mut out: Vec<EntityBatch> = Vec::new();

    // 源 `LevelRenderer::renderEntities`：统一 shouldRender → 视锥 → hasChunkAt → renderSort。
    let (cmap, cmap_w) = chunk_map(level);
    let mut views: Vec<crate::level_cull::EntityView> = Vec::new();
    let mut refs: Vec<SpecialRef> = Vec::new();
    for (i, item) in level.item_entities.iter().enumerate() {
        views.push(special_cull_view(&item.entity, RENDERER_ITEM));
        refs.push(SpecialRef::Item(i));
    }
    for (i, tnt) in level.primed_tnts.iter().enumerate() {
        views.push(special_cull_view(&tnt.entity, RENDERER_TNT));
        refs.push(SpecialRef::Tnt(i));
    }
    for (i, ft) in level.falling_tiles.iter().enumerate() {
        views.push(special_cull_view(&ft.entity, RENDERER_FALLING_TILE));
        refs.push(SpecialRef::FallingTile(i));
    }
    let visible = vec![true; views.len()];
    let mut sel = crate::level_cull::select_render_entities(
        &views, cam.0, cam.1, cam.2, &visible,
        true, // third_person：特殊实体表中无相机玩家
        None, &cmap, cmap_w,
    );
    crate::level_cull::render_sort(&views, &mut sel);

    for i in sel {
        let kind = refs[i];
        let entity = match kind {
            SpecialRef::Item(idx) => &level.item_entities[idx].entity,
            SpecialRef::Tnt(idx) => &level.primed_tnts[idx].entity,
            SpecialRef::FallingTile(idx) => &level.falling_tiles[idx].entity,
        };
        if let Some(c) = culler {
            if !c.is_visible(&entity.bb) {
                continue;
            }
        }
        match kind {
            SpecialRef::Item(idx) => {
                let item = &level.item_entities[idx];
                let e = &item.entity;
                let (x, y, z) = interp_entity(e, a);
                let id = item.item.id;
                let shape = tile_render_shape(id);
                let is_3d = id < 256 && crate::render_shape::can_render_shape(shape);
                let inp = spec::ItemRenderInput {
                    x,
                    y,
                    z,
                    a,
                    age: item.age,
                    bob_offs: item.bob_offs,
                    count: item.item.count,
                    item_id: id,
                    icon: item_icon(id, item.item.aux_value),
                    brightness: entity_brightness(level, e),
                    player_rot_y,
                    is_block_3d: is_3d,
                    block_shape: FaceParams::FULL,
                    block_tex: [crate::tile_texture::tile_texture(id as u8); 6],
                    cross_or_torch: shape == crate::render_shape::SHAPE_CROSS_TEXTURE
                        || shape == crate::render_shape::SHAPE_TORCH,
                    sand_or_sandstone: id == 12 || id == 24,
                };
                let verts = spec::render_item_entity(&inp);
                let texture = if is_3d || id < 256 {
                    crate::textures::name::TERRAIN
                } else {
                    crate::textures::name::GUI_ITEMS
                };
                push_batch(&mut out, texture, verts, false);
            }
            SpecialRef::Tnt(idx) => {
                let tnt = &level.primed_tnts[idx];
                let e = &tnt.entity;
                let (x, y, z) = interp_entity(e, a);
                let verts = spec::render_tnt(
                    tnt.life,
                    a,
                    x,
                    y,
                    z,
                    entity_brightness(level, e),
                    &FaceParams::FULL,
                    [10, 9, 8, 8, 8, 8],
                );
                push_batch(&mut out, crate::textures::name::TERRAIN, verts, false);
            }
            SpecialRef::FallingTile(idx) => {
                let ft = &level.falling_tiles[idx];
                let e = &ft.entity;
                let (x, y, z) = interp_entity(e, a);
                let id = ft.tile.max(0) as u8;
                let tex = [crate::tile_texture::tile_texture(id); 6];
                let verts = spec::render_falling_tile(
                    &crate::play::WorldRender { level },
                    &FaceParams::FULL,
                    tex,
                    x,
                    y,
                    z,
                );
                push_batch(&mut out, crate::textures::name::TERRAIN, verts, false);
            }
        }
    }
    out
}
/// 源 `EntityRendererId::ER_PLAYER_RENDERER`（`EntityRendererId.h:21`）。
pub const RENDERER_PLAYER: i32 = 16;

/// 源 `PlayerRenderer::armorFilenames[10]`（`PlayerRenderer.cpp:7-13`）：材质索引 ×2 + 外层(1)。
pub fn armor_texture(model_index: i32, layer2: bool) -> &'static str {
    let idx = (model_index * 2 + if layer2 { 1 } else { 0 }) as usize;
    match idx {
        0 => "armor/cloth_1.png",
        1 => "armor/cloth_2.png",
        2 => "armor/chain_1.png",
        3 => "armor/chain_2.png",
        4 => "armor/iron_1.png",
        5 => "armor/iron_2.png",
        6 => "armor/diamond_1.png",
        7 => "armor/diamond_2.png",
        8 => "armor/gold_1.png",
        _ => "armor/gold_2.png",
    }
}

/// 玩家 → 渲染视图（源 `Player` 的渲染字段；`is_player=true`、`renderer_id=ER_PLAYER_RENDERER`）。
pub fn player_view(player: &Player, level: &Level) -> EntityView {
    let e = &player.mob.entity;
    EntityView {
        x: e.x,
        y: e.y,
        z: e.z,
        x_old: e.x_old,
        y_old: e.y_old,
        z_old: e.z_old,
        y_rot: e.y_rot,
        y_rot_o: e.y_rot_o,
        x_rot: e.x_rot,
        x_rot_o: e.x_rot_o,
        y_body_rot: player.mob.y_body_rot,
        y_body_rot_o: player.mob.y_body_rot_o,
        height_offset: e.height_offset,
        walk_anim_speed: player.mob.walk_anim_speed,
        walk_anim_speed_o: player.mob.walk_anim_speed_o,
        walk_anim_pos: player.mob.walk_anim_pos,
        tick_count: e.tick_count,
        death_time: player.mob.death_time,
        hurt_time: player.mob.hurt_time,
        attack_anim: player.mob.attack_anim,
        o_attack_anim: player.mob.o_attack_anim,
        is_baby: false,
        is_sneaking: player.mob.sneaking,
        has_carried_item: false,
        brightness: entity_brightness(level, e),
        renderer_id: RENDERER_PLAYER,
    }
}

/// 玩家护甲层模型（源 `PlayerRenderer::prepareArmor`，`PlayerRenderer.cpp:53-80`）。
///
/// `layer`：0 头盔 / 1 胸甲 / 2 护腿 / 3 靴子。返回 (纹理, 模型)；无护甲返回 None。
fn player_armor(player: &Player, layer: usize) -> Option<(&'static str, HumanoidModel)> {
    let item = player.get_armor(layer);
    if !mc_world::item_instance::ItemInstance::is_armor_item(Some(&item)) {
        return None;
    }
    let def = mc_world::item_table::item(item.id)?;
    let (slot, model_index) = match def.kind {
        mc_world::item_table::ItemKind::Armor {
            slot, model_index, ..
        } => (slot, model_index),
        _ => return None,
    };
    if slot != layer {
        return None;
    }
    let layer2 = layer == 2;
    let texture = armor_texture(model_index, layer2);
    // 源 `armorParts2 = HumanoidModel(0.5f)`（layer 2），`armorParts1 = HumanoidModel(1.0f)`。
    let g = if layer == 2 { 0.5 } else { 1.0 };
    let mut armor = HumanoidModel::new(g, 0.0);
    armor.head.visible = layer == 0;
    armor.body.visible = layer == 1 || layer == 2;
    armor.arm0.visible = layer == 1;
    armor.arm1.visible = layer == 1;
    armor.leg0.visible = layer == 2 || layer == 3;
    armor.leg1.visible = layer == 2 || layer == 3;
    Some((texture, armor))
}

/// 构建全部玩家的渲染批次（源 `PlayerRenderer`）。
///
/// `local_player_index`：第一人称跳过（源 `LevelRenderer::renderEntities` 的 `!thirdPerson && isPlayer`）。
pub fn build_player_batches(
    level: &Level,
    a: f32,
    third_person: bool,
    local_player_index: Option<usize>,
) -> Vec<EntityBatch> {
    let mut out: Vec<EntityBatch> = Vec::new();
    for (i, player) in level.entities.iter().enumerate() {
        // 第一人称本地玩家跳过。
        if local_player_index == Some(i) && !third_person {
            continue;
        }
        let view = player_view(player, level);
        let needs_overlay = view.hurt_time > 0 || view.death_time > 0;
        let mut model = HumanoidModel::new(0.0, 0.0);
        let mut verts = Vec::new();
        let mut overlay_verts = Vec::new();
        bake_player_part(
            &view,
            a,
            &mut model,
            &mut verts,
            &mut overlay_verts,
            needs_overlay,
        );
        push_batch(&mut out, crate::textures::name::MOB_CHAR, verts, false);
        if !overlay_verts.is_empty() {
            push_batch(
                &mut out,
                crate::textures::name::MOB_CHAR,
                overlay_verts,
                true,
            );
        }
        for layer in 0..4 {
            if let Some((texture, mut armor)) = player_armor(player, layer) {
                let mut arm_verts = Vec::new();
                let mut arm_overlay = Vec::new();
                bake_player_part(
                    &view,
                    a,
                    &mut armor,
                    &mut arm_verts,
                    &mut arm_overlay,
                    needs_overlay,
                );
                push_batch(&mut out, texture, arm_verts, false);
                if !arm_overlay.is_empty() {
                    push_batch(&mut out, texture, arm_overlay, true);
                }
            }
        }
    }
    out
}

/// 一轮玩家部件的烘焙（正常一遍 + 受伤/死亡 overlay 一遍，源 `MobRenderer.cpp:92-131`）。
fn bake_player_part(
    view: &EntityView,
    a: f32,
    model: &mut HumanoidModel,
    normal: &mut Vec<Vertex>,
    overlay: &mut Vec<Vertex>,
    needs_overlay: bool,
) {
    let mut st = TransformStack::new();
    if needs_overlay {
        let mut all = Vec::new();
        Dispatcher::default().bake_overlay(view, a, true, model, &mut st, &mut all);
        let half = all.len() / 2;
        let ov = all.split_off(half);
        normal.extend(all);
        overlay.extend(ov);
    } else {
        Dispatcher::default().bake(view, a, true, model, &mut st, normal);
    }
}
