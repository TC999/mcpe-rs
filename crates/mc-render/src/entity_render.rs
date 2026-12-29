//! 实体渲染调度（源 `client/renderer/entity/`）。
//!
//! 对应 PORT-RENDER-018：`EntityRenderDispatcher` 的插值/分发与 `MobRenderer::render`
//! 的变换序列（含 `HumanoidMobRenderer` 的持物/潜行标志）。轨迹复用 PORT-RENDER-017 的
//! `TransformStack`，逐操作与 golden 对拍。
//!
//! # 与源的边界
//!
//! `Entity`/`Mob` 尚未移植，本模块用 `EntityView`（纯数据）承载渲染所需的可观测字段；
//! `Level`/`Options`/`Font`/纹理绑定与 `additionalRendering`（手持物）不在本卡范围。

use crate::entity_model::{
    ChickenModel, CowModel, CreeperModel, HumanoidModel, PigModel, QuadrupedModel, SheepFurModel,
    SheepModel, SkeletonModel, SpiderModel, ZombieModel,
};
use crate::model::ModelPart;
use crate::transform::TransformStack;
use mc_core::mth;

/// 实体渲染所需的 Mob 视图（源 `Entity`/`Mob` 的可观测字段）。
#[derive(Debug, Clone, Copy)]
pub struct EntityView {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_old: f32,
    pub y_old: f32,
    pub z_old: f32,
    pub y_rot: f32,
    pub y_rot_o: f32,
    pub x_rot: f32,
    pub x_rot_o: f32,
    pub y_body_rot: f32,
    pub y_body_rot_o: f32,
    pub height_offset: f32,
    pub walk_anim_speed: f32,
    pub walk_anim_speed_o: f32,
    pub walk_anim_pos: f32,
    pub tick_count: i32,
    pub death_time: i32,
    pub hurt_time: i32,
    pub attack_anim: f32,
    pub o_attack_anim: f32,
    pub is_baby: bool,
    pub is_sneaking: bool,
    pub has_carried_item: bool,
    /// 源 `Entity::getBrightness(a)`（依赖 Level，作为输入）。
    pub brightness: f32,
    /// 源 `Entity::entityRendererId`。
    pub renderer_id: i32,
}

impl EntityView {
    /// 源 `Mob::getAttackAnim(a)`（`Mob.cpp:923-928`）。
    pub fn get_attack_anim(&self, a: f32) -> f32 {
        let mut diff = self.attack_anim - self.o_attack_anim;
        if diff < 0.0 {
            diff += 1.0;
        }
        self.o_attack_anim + diff * a
    }
}

/// 渲染模型抽象（源 `Model` 虚函数 + 各模型）。
pub trait RenderableModel {
    fn set_attack_time(&mut self, v: f32);
    fn set_riding(&mut self, v: bool);
    fn set_young(&mut self, v: bool);
    fn set_holding_right_hand(&mut self, _v: bool) {}
    fn set_sneaking(&mut self, _v: bool) {}
    /// 源 `Model::setupAnim(time, r, bob, yRot, xRot, scale)`（scale 不参与）。
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32);
    fn parts(&self) -> Vec<(&'static str, &ModelPart)>;
}

macro_rules! impl_renderable_plain {
    ($ty:ty, $base:ident) => {
        impl RenderableModel for $ty {
            fn set_attack_time(&mut self, v: f32) {
                self.$base.attack_time = v;
            }
            fn set_riding(&mut self, v: bool) {
                self.$base.riding = v;
            }
            fn set_young(&mut self, v: bool) {
                self.$base.young = v;
            }
            fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
                <$ty>::setup_anim(self, time, r, bob, y_rot, x_rot);
            }
            fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
                <$ty>::parts(self)
            }
        }
    };
}

impl RenderableModel for HumanoidModel {
    fn set_attack_time(&mut self, v: f32) {
        self.base.attack_time = v;
    }
    fn set_riding(&mut self, v: bool) {
        self.base.riding = v;
    }
    fn set_young(&mut self, v: bool) {
        self.base.young = v;
    }
    fn set_holding_right_hand(&mut self, v: bool) {
        self.holding_right_hand = v;
    }
    fn set_sneaking(&mut self, v: bool) {
        self.sneaking = v;
    }
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        HumanoidModel::setup_anim(self, time, r, bob, y_rot, x_rot);
    }
    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        HumanoidModel::parts(self)
    }
}

impl_renderable_plain!(QuadrupedModel, base);

impl RenderableModel for PigModel {
    fn set_attack_time(&mut self, v: f32) {
        self.quad.base.attack_time = v;
    }
    fn set_riding(&mut self, v: bool) {
        self.quad.base.riding = v;
    }
    fn set_young(&mut self, v: bool) {
        self.quad.base.young = v;
    }
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        PigModel::setup_anim(self, time, r, bob, y_rot, x_rot);
    }
    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        PigModel::parts(self)
    }
}

impl RenderableModel for CowModel {
    fn set_attack_time(&mut self, v: f32) {
        self.quad.base.attack_time = v;
    }
    fn set_riding(&mut self, v: bool) {
        self.quad.base.riding = v;
    }
    fn set_young(&mut self, v: bool) {
        self.quad.base.young = v;
    }
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        CowModel::setup_anim(self, time, r, bob, y_rot, x_rot);
    }
    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        CowModel::parts(self)
    }
}

impl_renderable_plain!(ChickenModel, base);
impl_renderable_plain!(CreeperModel, base);
impl_renderable_plain!(SpiderModel, base);

impl RenderableModel for SheepModel {
    fn set_attack_time(&mut self, v: f32) {
        self.quad.base.attack_time = v;
    }
    fn set_riding(&mut self, v: bool) {
        self.quad.base.riding = v;
    }
    fn set_young(&mut self, v: bool) {
        self.quad.base.young = v;
    }
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        SheepModel::setup_anim(self, time, r, bob, y_rot, x_rot);
    }
    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        SheepModel::parts(self)
    }
}

impl RenderableModel for SheepFurModel {
    fn set_attack_time(&mut self, v: f32) {
        self.quad.base.attack_time = v;
    }
    fn set_riding(&mut self, v: bool) {
        self.quad.base.riding = v;
    }
    fn set_young(&mut self, v: bool) {
        self.quad.base.young = v;
    }
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        SheepFurModel::setup_anim(self, time, r, bob, y_rot, x_rot);
    }
    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        SheepFurModel::parts(self)
    }
}

impl RenderableModel for ZombieModel {
    fn set_attack_time(&mut self, v: f32) {
        self.humanoid.base.attack_time = v;
    }
    fn set_riding(&mut self, v: bool) {
        self.humanoid.base.riding = v;
    }
    fn set_young(&mut self, v: bool) {
        self.humanoid.base.young = v;
    }
    fn set_holding_right_hand(&mut self, v: bool) {
        self.humanoid.holding_right_hand = v;
    }
    fn set_sneaking(&mut self, v: bool) {
        self.humanoid.sneaking = v;
    }
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        ZombieModel::setup_anim(self, time, r, bob, y_rot, x_rot);
    }
    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        ZombieModel::parts(self)
    }
}

impl RenderableModel for SkeletonModel {
    fn set_attack_time(&mut self, v: f32) {
        self.zombie.humanoid.base.attack_time = v;
    }
    fn set_riding(&mut self, v: bool) {
        self.zombie.humanoid.base.riding = v;
    }
    fn set_young(&mut self, v: bool) {
        self.zombie.humanoid.base.young = v;
    }
    fn set_holding_right_hand(&mut self, v: bool) {
        self.zombie.humanoid.holding_right_hand = v;
    }
    fn set_sneaking(&mut self, v: bool) {
        self.zombie.humanoid.sneaking = v;
    }
    fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        SkeletonModel::setup_anim(self, time, r, bob, y_rot, x_rot);
    }
    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        SkeletonModel::parts(self)
    }
}
/// 源 `EntityRenderDispatcher` 的 `assign()` 表（构造器注册的 17 个 id）。
pub fn renderer_registered(id: i32) -> bool {
    matches!(
        id,
        2 | 3 | 4 | 6 | 7 | 8 | 9 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20
    )
}

/// 源 `EntityRenderDispatcher`（`EntityRenderDispatcher.cpp:92-177`）。
#[derive(Debug, Clone, Default)]
pub struct Dispatcher {
    pub x_off: f32,
    pub y_off: f32,
    pub z_off: f32,
    pub player_rot_y: f32,
    pub player_rot_x: f32,
    pub x_player: f32,
    pub y_player: f32,
    pub z_player: f32,
}

impl Dispatcher {
    /// 源 `prepare(level, font, player, options, a)` 中的插值部分（` :92-116`）；
    /// 睡眠分支依赖 Level/Tile，暂不实现。
    pub fn prepare(&mut self, player: &EntityView, a: f32) {
        self.player_rot_y = player.y_rot_o + (player.y_rot - player.y_rot_o) * a;
        self.player_rot_x = player.x_rot_o + (player.x_rot - player.x_rot_o) * a;
        self.x_player = player.x_old + (player.x - player.x_old) * a;
        self.y_player = player.y_old + (player.y - player.y_old) * a;
        self.z_player = player.z_old + (player.z - player.z_old) * a;
    }

    /// 源 `distanceToSqr(x,y,z)`（` :171-177`）。
    pub fn distance_to_sqr(&self, x: f32, y: f32, z: f32) -> f32 {
        let xd = x - self.x_player;
        let yd = y - self.y_player;
        let zd = z - self.z_player;
        xd * xd + yd * yd + zd * zd
    }

    /// 源 `render(Entity* entity, float a)`（` :118-129`）+ `render(entity,x,y,z,rot,a)`。
    pub fn render(
        &self,
        e: &EntityView,
        a: f32,
        humanoid: bool,
        model: &mut dyn RenderableModel,
        stack: &mut TransformStack,
    ) {
        let x = e.x_old + (e.x - e.x_old) * a;
        let y = e.y_old + (e.y - e.y_old) * a;
        let z = e.z_old + (e.z - e.z_old) * a;

        let br = e.brightness;
        stack.color(br, br, br, 1.0);

        render_mob(
            e,
            model,
            humanoid,
            x - self.x_off,
            y - self.y_off,
            z - self.z_off,
            a,
            stack,
        );
    }

    /// 源 `EntityRenderDispatcher::render` 的**几何烘焙版本**（PORT-RENDER-022）。
    ///
    /// 与 [`Dispatcher::render`] 相同的插值/偏移；区别是产出世界空间顶点，
    /// 并把亮度色乘进顶点色（等价源 `glColor4f(br, br, br, 1)`）。
    #[allow(clippy::too_many_arguments)]
    pub fn bake(
        &self,
        e: &EntityView,
        a: f32,
        humanoid: bool,
        model: &mut dyn RenderableModel,
        stack: &mut TransformStack,
        out: &mut Vec<crate::tesselator::Vertex>,
    ) {
        let x = e.x_old + (e.x - e.x_old) * a;
        let y = e.y_old + (e.y - e.y_old) * a;
        let z = e.z_old + (e.z - e.z_old) * a;

        bake_mob(
            e,
            model,
            humanoid,
            x - self.x_off,
            y - self.y_off,
            z - self.z_off,
            a,
            stack,
            out,
        );
    }

    /// 与 [`Dispatcher::bake`] 相同，但顶点色由调用方指定（PORT-RENDER-026，供毛皮层）。
    #[allow(clippy::too_many_arguments)]
    pub fn bake_tinted(
        &self,
        e: &EntityView,
        a: f32,
        humanoid: bool,
        model: &mut dyn RenderableModel,
        stack: &mut TransformStack,
        tint: [f32; 4],
        out: &mut Vec<crate::tesselator::Vertex>,
    ) {
        let x = e.x_old + (e.x - e.x_old) * a;
        let y = e.y_old + (e.y - e.y_old) * a;
        let z = e.z_old + (e.z - e.z_old) * a;
        bake_mob_tinted(
            e,
            model,
            humanoid,
            x - self.x_off,
            y - self.y_off,
            z - self.z_off,
            a,
            stack,
            tint,
            out,
        );
    }

    /// 与 [`Dispatcher::bake`] 相同，但把受伤/死亡红色 overlay 第二遍也烘焙进 `out`
    /// （PORT-RENDER-025；源 `MobRenderer.cpp:99-110` 的 `glColor4f(br,0,0,0.4)`）。
    #[allow(clippy::too_many_arguments)]
    pub fn bake_overlay(
        &self,
        e: &EntityView,
        a: f32,
        humanoid: bool,
        model: &mut dyn RenderableModel,
        stack: &mut TransformStack,
        out: &mut Vec<crate::tesselator::Vertex>,
    ) {
        let x = e.x_old + (e.x - e.x_old) * a;
        let y = e.y_old + (e.y - e.y_old) * a;
        let z = e.z_old + (e.z - e.z_old) * a;
        bake_mob_overlay(
            e,
            model,
            humanoid,
            x - self.x_off,
            y - self.y_off,
            z - self.z_off,
            a,
            stack,
            out,
        );
    }
}

/// 一轮模型绘制的回调：`(model, scale, time, r, bob, y_rot, x_rot, stack)`。
///
/// 轨迹版实现走 [`render_model_pass`]，烘焙版走 [`bake_model_pass`]；
/// 两者的变换序列由 [`render_mob_body`] 统一驱动，禁止各写一份。
type ModelPass<'a> =
    dyn FnMut(&mut dyn RenderableModel, f32, f32, f32, f32, f32, f32, &mut TransformStack) + 'a;

/// 源 `EntityRendererId::ER_SPIDER_RENDERER`（`EntityRendererId.h:18`）。
pub const RENDERER_SPIDER: i32 = 13;

/// 源 `MobRenderer::getFlipDegrees`（`MobRenderer.cpp:178-180`）与 `SpiderRenderer` 覆写
/// （`SpiderRenderer.h:23-25`）：死亡翻转角度（默认 90，Spider 180）。
pub fn flip_degrees(e: &EntityView) -> f32 {
    if e.renderer_id == RENDERER_SPIDER {
        180.0
    } else {
        90.0
    }
}

/// 源 `MobRenderer::render`（`MobRenderer.cpp:29-140`）的**公共变换序列**。
///
/// `pass` 负责「一轮模型绘制」：轨迹版走 `render_model_pass`（记录 draw），
/// 烘焙版走 `bake_model_pass`（产出世界空间顶点）。`overlay` 控制受伤/死亡的第二遍
/// 绘制（源 `glColor4f(br,0,0,0.4)` + `GL_EQUAL`），烘焙侧因缺 GPU 深度状态而关闭。
#[allow(clippy::too_many_arguments)]
fn render_mob_body(
    e: &EntityView,
    model: &mut dyn RenderableModel,
    humanoid: bool,
    x: f32,
    y: f32,
    z: f32,
    a: f32,
    stack: &mut TransformStack,
    overlay: bool,
    pass: &mut ModelPass<'_>,
) {
    if humanoid {
        // 源 `HumanoidMobRenderer::render`（`HumanoidMobRenderer.cpp:73-83`）
        model.set_holding_right_hand(e.has_carried_item);
        model.set_sneaking(e.is_sneaking);
    }

    stack.push();

    model.set_attack_time(e.get_attack_anim(a));
    model.set_riding(false);
    model.set_young(e.is_baby);

    let body_rot = e.y_body_rot_o + (e.y_body_rot - e.y_body_rot_o) * a;
    let head_rot = e.y_rot_o + (e.y_rot - e.y_rot_o) * a;
    let head_rotx = e.x_rot_o + (e.x_rot - e.x_rot_o) * a;

    let yoffset = e.height_offset;
    stack.translate(x, y - yoffset, z);

    let bob = e.tick_count as f32 + a;
    stack.rotate(180.0 - body_rot, 0.0, 1.0, 0.0);
    if e.death_time > 0 {
        let mut fall = (e.death_time as f32 + a - 1.0) / 20.0 * 1.6;
        fall = mth::sqrt(fall);
        if fall > 1.0 {
            fall = 1.0;
        }
        // 源 `MobRenderer::setupRotations`（MobRenderer.cpp:146-156）：`fall * getFlipDegrees(mob)`。
        // 基类 90（:178-180），`SpiderRenderer` 覆写 180（SpiderRenderer.h:23-25）。
        stack.rotate(fall * flip_degrees(e), 0.0, 0.0, 1.0);
    }

    let ascale = 1.0f32 / 16.0f32;
    stack.scale(-1.0, -1.0, 1.0);
    stack.translate(0.0, -24.0 * ascale - 0.125f32 / 16.0f32, 0.0);

    let mut ws = e.walk_anim_speed_o + (e.walk_anim_speed - e.walk_anim_speed_o) * a;
    let mut wp = e.walk_anim_pos - e.walk_anim_speed * (1.0 - a);
    if e.is_baby {
        wp *= 3.0;
    }
    if ws > 1.0 {
        ws = 1.0;
    }

    let br = e.brightness;
    pass(
        &mut *model,
        ascale,
        wp,
        ws,
        bob,
        head_rot - body_rot,
        head_rotx,
        stack,
    );

    if overlay && (e.hurt_time > 0 || e.death_time > 0) {
        stack.color(br, 0.0, 0.0, 0.4);
        pass(
            &mut *model,
            ascale,
            wp,
            ws,
            bob,
            head_rot - body_rot,
            head_rotx,
            stack,
        );
    }

    stack.pop();

    if humanoid {
        model.set_holding_right_hand(false);
    }
}

/// 源 `MobRenderer::render`（`MobRenderer.cpp:29-140`）的轨迹版本。
#[allow(clippy::too_many_arguments)]
pub fn render_mob(
    e: &EntityView,
    model: &mut dyn RenderableModel,
    humanoid: bool,
    x: f32,
    y: f32,
    z: f32,
    a: f32,
    stack: &mut TransformStack,
) {
    render_mob_body(
        e,
        model,
        humanoid,
        x,
        y,
        z,
        a,
        stack,
        true,
        &mut |m, ascale, wp, ws, bob, y_rot, x_rot, st| {
            render_model_pass(m, ascale, wp, ws, bob, y_rot, x_rot, st);
        },
    );
}

/// 源 `MobRenderer::render` 的**几何烘焙版本**（PORT-RENDER-022）。
///
/// 与 [`render_mob`] 共用同一段变换序列；不同之处是每个部件的局部顶点在 draw 点
/// 立即乘当前矩阵并乘上亮度色 `(br, br, br, 1)`，直接产出世界空间顶点。
///
/// 受伤/死亡的红色 overlay 第二遍**不烘焙**（需要 `GL_EQUAL` 深度 + 混合，另卡）。
#[allow(clippy::too_many_arguments)]
pub fn bake_mob(
    e: &EntityView,
    model: &mut dyn RenderableModel,
    humanoid: bool,
    x: f32,
    y: f32,
    z: f32,
    a: f32,
    stack: &mut TransformStack,
    out: &mut Vec<crate::tesselator::Vertex>,
) {
    let br = e.brightness;
    bake_mob_tinted(
        e,
        model,
        humanoid,
        x,
        y,
        z,
        a,
        stack,
        [br, br, br, 1.0],
        out,
    );
}

/// 与 [`bake_mob`] 相同的变换序列，但顶点色由调用方指定 `tint`。
///
/// PORT-RENDER-026：供护甲/毛皮层（源 `SheepRenderer::prepareArmor` 的
/// `glColor4f(brightness*COLOR[color], …, 1)`）使用 `SheepFurModel` 烘焙。
/// `tint` 为源 `glColor4f` 的四个分量；[`bake_model_pass`] 会再与顶点原色 `modulate_color`。
#[allow(clippy::too_many_arguments)]
pub fn bake_mob_tinted(
    e: &EntityView,
    model: &mut dyn RenderableModel,
    humanoid: bool,
    x: f32,
    y: f32,
    z: f32,
    a: f32,
    stack: &mut TransformStack,
    tint: [f32; 4],
    out: &mut Vec<crate::tesselator::Vertex>,
) {
    render_mob_body(
        e,
        model,
        humanoid,
        x,
        y,
        z,
        a,
        stack,
        false,
        &mut |m, ascale, wp, ws, bob, y_rot, x_rot, st| {
            bake_model_pass(m, ascale, wp, ws, bob, y_rot, x_rot, tint, st, out);
        },
    );
}

/// 源 `MobRenderer::render` 的烘焙版，**含受伤/死亡红色 overlay 第二遍**（PORT-RENDER-025）。
///
/// 与 [`bake_mob`] 共用 [`render_mob_body`]；区别是 `overlay=true`：
/// `render_mob_body` 在 `hurt_time>0 || death_time>0` 时先 `stack.color(br,0,0,0.4)`
/// 再画第二遍（源 `MobRenderer.cpp:92-131`）。顶点 tint 取自 `stack.current_color()`，
/// 因此第一遍为 `(br,br,br,1)`、第二遍为 `(br,0,0,0.4)`。
///
/// 调用方应把 overlay 顶点用 `depth_compare=Equal` + `SRC_ALPHA/ONE_MINUS` 混合绘制
/// （见 [`crate::gpu::RenderPipeline::overlay`]）。
#[allow(clippy::too_many_arguments)]
pub fn bake_mob_overlay(
    e: &EntityView,
    model: &mut dyn RenderableModel,
    humanoid: bool,
    x: f32,
    y: f32,
    z: f32,
    a: f32,
    stack: &mut TransformStack,
    out: &mut Vec<crate::tesselator::Vertex>,
) {
    let br = e.brightness;
    stack.color(br, br, br, 1.0);
    render_mob_body(
        e,
        model,
        humanoid,
        x,
        y,
        z,
        a,
        stack,
        true,
        &mut |m, ascale, wp, ws, bob, y_rot, x_rot, st| {
            let tint = st.current_color();
            bake_model_pass(m, ascale, wp, ws, bob, y_rot, x_rot, tint, st, out);
        },
    );
}

/// 烘焙侧的一轮模型绘制：`setup_anim` + 逐部件 `render_with_hook`。
#[allow(clippy::too_many_arguments)]
fn bake_model_pass(
    model: &mut dyn RenderableModel,
    scale: f32,
    time: f32,
    r: f32,
    bob: f32,
    y_rot: f32,
    x_rot: f32,
    tint: [f32; 4],
    stack: &mut TransformStack,
    out: &mut Vec<crate::tesselator::Vertex>,
) {
    model.setup_anim(time, r, bob, y_rot, x_rot);
    for (name, part) in model.parts() {
        part.render_with_hook(name, scale, stack, &mut |_id, m, p| {
            let mut t = crate::tesselator::Tesselator::new();
            for v in p.compile(&mut t, scale) {
                let mut w = crate::model_bake::transform_vertex(m, &v);
                w.color = crate::model_bake::modulate_color(tint, w.color);
                out.push(w);
            }
        });
    }
}
#[allow(clippy::too_many_arguments)]
fn render_model_pass(
    model: &mut dyn RenderableModel,
    scale: f32,
    time: f32,
    r: f32,
    bob: f32,
    y_rot: f32,
    x_rot: f32,
    stack: &mut TransformStack,
) {
    model.setup_anim(time, r, bob, y_rot, x_rot);
    for (name, part) in model.parts() {
        part.render_traced_id(name, scale, stack);
    }
}
/// 源 `HumanoidMobRenderer::additionalRendering` 的物品分类（源 `:40-67` 的四个分支）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldItemKind {
    /// `item->id < 256 && TileRenderer::canRender(...)`：可渲染方块。
    Block,
    /// `item->id == Item::bow->id`。
    Bow,
    /// `Item::items[id]->isHandEquipped()`。
    HandEquipped,
    /// 其余（默认）。
    Other,
}

/// 源 `HumanoidMobRenderer::additionalRendering(mob, a)`（`HumanoidMobRenderer.cpp:33-71`）。
///
/// `arm0` 为模型的右臂；`kind == None` 表示无手持物（源直接返回）。
pub fn render_held_item(arm0: &ModelPart, kind: Option<HeldItemKind>, stack: &mut TransformStack) {
    let kind = match kind {
        Some(k) => k,
        None => return,
    };

    const S: f32 = 1.0f32 / 16.0f32;
    stack.push();
    arm0.translate_to_traced(S, stack);
    stack.translate(-1.0f32 / 16.0f32, 7.0f32 / 16.0f32, 1.0f32 / 16.0f32);

    match kind {
        HeldItemKind::Block => {
            let mut s = 8.0f32 / 16.0f32;
            stack.translate(0.0, 3.0f32 / 16.0f32, -5.0f32 / 16.0f32);
            s *= 0.75f32;
            stack.rotate(20.0, 1.0, 0.0, 0.0);
            stack.rotate(45.0, 0.0, 1.0, 0.0);
            stack.scale(s, -s, s);
        }
        HeldItemKind::Bow => {
            let s = 10.0f32 / 16.0f32;
            stack.translate(0.0f32 / 16.0f32, 2.0f32 / 16.0f32, 5.0f32 / 16.0f32);
            stack.rotate(-20.0, 0.0, 1.0, 0.0);
            stack.scale(s, -s, s);
            stack.rotate(-100.0, 1.0, 0.0, 0.0);
            stack.rotate(45.0, 0.0, 1.0, 0.0);
        }
        HeldItemKind::HandEquipped => {
            let s = 10.0f32 / 16.0f32;
            stack.translate(0.0, 3.0f32 / 16.0f32, 0.0);
            stack.scale(s, -s, s);
            stack.rotate(-100.0, 1.0, 0.0, 0.0);
            stack.rotate(45.0, 0.0, 1.0, 0.0);
        }
        HeldItemKind::Other => {
            let s = 6.0f32 / 16.0f32;
            stack.translate(4.0f32 / 16.0f32, 3.0f32 / 16.0f32, -3.0f32 / 16.0f32);
            stack.scale(s, s, s);
            stack.rotate(60.0, 0.0, 0.0, 1.0);
            stack.rotate(-90.0, 1.0, 0.0, 0.0);
            stack.rotate(20.0, 0.0, 0.0, 1.0);
        }
    }

    stack.record_render_item();
    stack.pop();
}
