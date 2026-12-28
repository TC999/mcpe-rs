//! 实体渲染批次（源 `LevelRenderer::renderEntities` + `EntityRenderDispatcher::render`）。
//!
//! 对应 PORT-CLIENT-127：把 `Level.mobs` 转成 [`EntityView`]，按实体类型选模型/纹理，
//! 调 [`Dispatcher::bake`] 产出**世界空间顶点**，再按纹理名分组——窗口侧只需
//! 逐批次上传并 draw，与区块网格共用同一个 3D 管线与 MVP。

use mc_core::mth;
use mc_render::entity_model::{
    ChickenModel, CowModel, CreeperModel, PigModel, SheepModel, SkeletonModel, ZombieModel,
};
use mc_render::entity_render::{Dispatcher, EntityView, RenderableModel};
use mc_render::tesselator::Vertex;
use mc_render::transform::TransformStack;
use mc_world::entity::mob::kinds::mob_types;
use mc_world::entity::mob::Mob;
use mc_world::level::Level;

/// 一批同纹理的实体顶点（源「`bindTexture` → draw」的等价结构）。
#[derive(Debug, Clone, PartialEq)]
pub struct EntityBatch {
    pub texture: &'static str,
    pub verts: Vec<Vertex>,
}

/// 源各 Mob 子类构造器里设的 `entityRendererId` 与 `textureName`。
///
/// 返回 `(rendererId, texture, humanoid)`；`None` = 本实现尚未移植该模型。
/// 依据：`EntityRendererId.h:4-26`、`Chicken.cpp:15-17`、`Cow.cpp:9-11`、`Pig.cpp:6-8`、
/// `Sheep.cpp:30-32`、`Zombie.cpp:20-21`、`Skeleton.cpp:9-10`、`Creeper.cpp:13-14`、
/// `PigZombie.cpp:13`（继承 `Zombie` 的渲染器 id，仅覆写 `getTexture`）。
pub fn mob_render_info(entity_type: i32) -> Option<(i32, &'static str, bool)> {
    match entity_type {
        mob_types::CHICKEN => Some((6, "mob/chicken.png", false)),
        mob_types::COW => Some((7, "mob/cow.png", false)),
        mob_types::PIG => Some((8, "mob/pig.png", false)),
        mob_types::SHEEP => Some((9, "mob/sheep.png", false)),
        mob_types::ZOMBIE => Some((11, "mob/zombie.png", true)),
        mob_types::SKELETON => Some((12, "mob/skeleton.png", true)),
        mob_types::CREEPER => Some((14, "mob/creeper.png", false)),
        // 源 `PigZombie` extends `Zombie`：渲染器仍是 `ER_ZOMBIE_RENDERER`（Zombie.cpp:20）。
        mob_types::PIG_ZOMBIE => Some((11, "mob/pigzombie.png", true)),
        // 源 `Spider` 用 `ER_SPIDER_RENDERER`（Spider.cpp:10），但 `SpiderModel` 未移植。
        _ => None,
    }
}

/// 按实体类型构造模型（`humanoid` 决定 `HumanoidMobRenderer` 的持物/潜行标志）。
pub fn mob_model(entity_type: i32) -> Option<(Box<dyn RenderableModel>, bool)> {
    match entity_type {
        mob_types::CHICKEN => Some((Box::new(ChickenModel::new()), false)),
        mob_types::COW => Some((Box::new(CowModel::new()), false)),
        mob_types::PIG => Some((Box::new(PigModel::new(0.0)), false)),
        mob_types::SHEEP => Some((Box::new(SheepModel::new()), false)),
        mob_types::ZOMBIE | mob_types::PIG_ZOMBIE => Some((Box::new(ZombieModel::new()), true)),
        mob_types::SKELETON => Some((Box::new(SkeletonModel::new()), true)),
        mob_types::CREEPER => Some((Box::new(CreeperModel::new(0.0)), false)),
        _ => None,
    }
}

/// 源 `Entity::getBrightness(a)`（`Entity.cpp:402-412`）。
///
/// 取包围盒中段的高度采样点；只有该包围盒完全落在已加载区块内时才有亮度，
/// 否则返回 0（源 `level->hasChunksAt(...)` 为假）。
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

/// 生物 → 渲染视图（源 `Mob` 的渲染字段快照）。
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
        // 源 0.6.1 的生物无 age 字段（`isBaby()` 恒 false；差异见任务卡 OPEN-Q-2）。
        is_baby: false,
        is_sneaking: mob.sneaking,
        // 源 `getCarriedItem()` 只有 Player/PigZombie 覆写，本卡不建持物模型。
        has_carried_item: false,
        brightness: entity_brightness(level, e),
        renderer_id,
    }
}

/// 构建全部 mob 的渲染批次（按纹理分组，保持首次出现顺序）。
///
/// 源 `LevelRenderer::renderEntities`（`LevelRenderer.cpp:911-963`）在剔除与排序后
/// 逐个 `EntityRenderDispatcher::render`；本卡先做「全量烘焙 + 按纹理合并」，
/// 剔除/排序留后续卡（纯逻辑已在 `level_cull`）。
pub fn build_mob_batches(level: &Level, a: f32) -> Vec<EntityBatch> {
    let mut out: Vec<EntityBatch> = Vec::new();
    for mob in &level.mobs {
        let Some((_, texture, _)) = mob_render_info(mob.entity.entity_type) else {
            continue;
        };
        let Some((mut model, humanoid)) = mob_model(mob.entity.entity_type) else {
            continue;
        };
        let view = mob_view(mob, level);
        let mut st = TransformStack::new();
        let mut verts = Vec::new();
        Dispatcher::default().bake(&view, a, humanoid, model.as_mut(), &mut st, &mut verts);
        if verts.is_empty() {
            continue;
        }
        match out.iter_mut().find(|b| b.texture == texture) {
            Some(b) => b.verts.extend(verts),
            None => out.push(EntityBatch { texture, verts }),
        }
    }
    out
}
