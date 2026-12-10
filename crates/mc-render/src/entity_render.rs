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
    SheepModel,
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
        stack.rotate(fall * 90.0, 0.0, 0.0, 1.0);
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
    render_model_pass(
        model,
        ascale,
        wp,
        ws,
        bob,
        head_rot - body_rot,
        head_rotx,
        stack,
    );

    if e.hurt_time > 0 || e.death_time > 0 {
        stack.color(br, 0.0, 0.0, 0.4);
        render_model_pass(
            model,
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
