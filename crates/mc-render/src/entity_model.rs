//! 生物模型装配层（源 `cpp/handheld/src/client/model/`）。
//!
//! 对应 PORT-RENDER-014：`Model` 基类 + `HumanoidModel` / `QuadrupedModel` /
//! `PigModel` / `CowModel` 的**部件装配**与 `setupAnim` 姿态计算。
//!
//! # 范围
//!
//! - 构造：各 `ModelPart` 的 texOffs / addBox 尺寸与 g 外扩 / setPos / mirror
//! - `setupAnim`：纯数学姿态（不依赖 Entity；`riding` / `holding*` / `sneaking` /
//!   `attackTime` / `bowAndArrow` 均为模型自身字段，可由调用方设置）
//!
//! # 不在本卡
//!
//! - `render()` / `renderHorrible()`（GE 状态与 young 缩放）→ 后续卡
//! - `prepareMobModel()`（依赖 Mob 实体状态）→ 实体卡
//! - `ModelPart` 的 GPU 编译缓存

use crate::model::ModelPart;
use mc_core::mth;

/// 源 `Model` 基类（`model/Model.h:19-48`）。
#[derive(Debug, Clone)]
pub struct Model {
    pub attack_time: f32,
    pub riding: bool,
    pub tex_width: i32,
    pub tex_height: i32,
    pub young: bool,
}

impl Default for Model {
    fn default() -> Self {
        Model {
            attack_time: 0.0,
            riding: false,
            tex_width: 64,
            tex_height: 32,
            young: true,
        }
    }
}

impl Model {
    /// 源 `ModelPart::setModel` 中对 `setTexSize` 的调用（`ModelPart.cpp:56-59`）。
    pub fn apply_tex_size(&self, part: &mut ModelPart) {
        part.set_tex_size(self.tex_width as f32, self.tex_height as f32);
    }
}

/// 源 `HumanoidModel`（`model/HumanoidModel.h:9-26` + `.cpp:7-52,119-220`）。
#[derive(Debug, Clone)]
pub struct HumanoidModel {
    pub base: Model,
    pub head: ModelPart,
    pub body: ModelPart,
    pub arm0: ModelPart,
    pub arm1: ModelPart,
    pub leg0: ModelPart,
    pub leg1: ModelPart,
    pub holding_left_hand: bool,
    pub holding_right_hand: bool,
    pub sneaking: bool,
    pub bow_and_arrow: bool,
}

impl HumanoidModel {
    /// 源 `HumanoidModel(float g = 0, float yOffset = 0)`（`HumanoidModel.cpp:7-52`）。
    pub fn new(g: f32, y_offset: f32) -> Self {
        let base = Model::default();
        let mut head = ModelPart::new(0, 0);
        let mut body = ModelPart::new(16, 16);
        let mut arm0 = ModelPart::new(24 + 16, 16);
        let mut arm1 = ModelPart::new(24 + 16, 16);
        let mut leg0 = ModelPart::new(0, 16);
        let mut leg1 = ModelPart::new(0, 16);

        head.add_box_g(-4.0, -8.0, -4.0, 8, 8, 8, g);
        head.set_pos(0.0, 0.0 + y_offset, 0.0);

        body.add_box_g(-4.0, 0.0, -2.0, 8, 12, 4, g);
        body.set_pos(0.0, 0.0 + y_offset, 0.0);

        arm0.add_box_g(-3.0, -2.0, -2.0, 4, 12, 4, g);
        arm0.set_pos(-5.0, 2.0 + y_offset, 0.0);

        arm1.mirror = true;
        arm1.add_box_g(-1.0, -2.0, -2.0, 4, 12, 4, g);
        arm1.set_pos(5.0, 2.0 + y_offset, 0.0);

        leg0.add_box_g(-2.0, 0.0, -2.0, 4, 12, 4, g);
        leg0.set_pos(-2.0, 12.0 + y_offset, 0.0);

        leg1.mirror = true;
        leg1.add_box_g(-2.0, 0.0, -2.0, 4, 12, 4, g);
        leg1.set_pos(2.0, 12.0 + y_offset, 0.0);

        let mut m = HumanoidModel {
            base,
            head,
            body,
            arm0,
            arm1,
            leg0,
            leg1,
            holding_left_hand: false,
            holding_right_hand: false,
            sneaking: false,
            bow_and_arrow: false,
        };
        m.apply_tex_sizes();
        m
    }

    fn apply_tex_sizes(&mut self) {
        for p in [
            &mut self.head,
            &mut self.body,
            &mut self.arm0,
            &mut self.arm1,
            &mut self.leg0,
            &mut self.leg1,
        ] {
            self.base.apply_tex_size(p);
        }
    }

    /// 按名取部件（golden 对拍用）。
    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        vec![
            ("head", &self.head),
            ("body", &self.body),
            ("arm0", &self.arm0),
            ("arm1", &self.arm1),
            ("leg0", &self.leg0),
            ("leg1", &self.leg1),
        ]
    }

    /// 源 `HumanoidModel::setupAnim`（`HumanoidModel.cpp:119-220`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        let pi = mth::PI;
        self.head.y_rot = y_rot / (180.0f32 / pi);
        self.head.x_rot = x_rot / (180.0f32 / pi);

        let tcos0 = mth::cos(time * 0.6662f32) * r;
        let tcos1 = mth::cos(time * 0.6662f32 + pi) * r;

        self.arm0.x_rot = tcos1;
        self.arm1.x_rot = tcos0;
        self.arm0.z_rot = 0.0;
        self.arm1.z_rot = 0.0;

        self.leg0.x_rot = tcos0 * 1.4f32;
        self.leg1.x_rot = tcos1 * 1.4f32;
        self.leg0.y_rot = 0.0;
        self.leg1.y_rot = 0.0;

        if self.base.riding {
            self.arm0.x_rot += -pi / 2.0f32 * 0.4f32;
            self.arm1.x_rot += -pi / 2.0f32 * 0.4f32;
            self.leg0.x_rot = -pi / 2.0f32 * 0.8f32;
            self.leg1.x_rot = -pi / 2.0f32 * 0.8f32;
            self.leg0.y_rot = pi / 2.0f32 * 0.2f32;
            self.leg1.y_rot = -pi / 2.0f32 * 0.2f32;
        }

        if self.holding_left_hand {
            self.arm1.x_rot = self.arm1.x_rot * 0.5f32 - pi / 2.0f32 * 0.2f32 * 1.0f32;
        }
        if self.holding_right_hand {
            self.arm0.x_rot = self.arm0.x_rot * 0.5f32 - pi / 2.0f32 * 0.2f32 * 1.0f32;
        }
        self.arm0.y_rot = 0.0;
        self.arm1.y_rot = 0.0;

        if self.base.attack_time > -9990.0 {
            let mut swing = self.base.attack_time;
            self.body.y_rot = mth::sin(mth::sqrt(swing) * pi * 2.0f32) * 0.2f32;
            self.arm0.z = mth::sin(self.body.y_rot) * 5.0f32;
            self.arm0.x = -mth::cos(self.body.y_rot) * 5.0f32;
            self.arm1.z = -mth::sin(self.body.y_rot) * 5.0f32;
            self.arm1.x = mth::cos(self.body.y_rot) * 5.0f32;
            self.arm0.y_rot += self.body.y_rot;
            self.arm1.y_rot += self.body.y_rot;
            self.arm1.x_rot += self.body.y_rot;

            swing = 1.0f32 - self.base.attack_time;
            swing *= swing;
            swing *= swing;
            swing = 1.0f32 - swing;
            let aa = mth::sin(swing * pi);
            let bb = mth::sin(self.base.attack_time * pi) * -(self.head.x_rot - 0.7f32) * 0.75f32;
            self.arm0.x_rot -= aa * 1.2f32 + bb;
            self.arm0.y_rot += self.body.y_rot * 2.0f32;
            self.arm0.z_rot = mth::sin(self.base.attack_time * pi) * -0.4f32;
        }

        if self.sneaking {
            self.body.x_rot = 0.5f32;
            self.arm0.x_rot += 0.4f32;
            self.arm1.x_rot += 0.4f32;
            self.leg0.z = 4.0f32;
            self.leg1.z = 4.0f32;
            self.leg0.y = 9.0f32;
            self.leg1.y = 9.0f32;
            self.head.y = 1.0f32;
        } else {
            self.body.x_rot = 0.0f32;
            self.leg0.z = 0.0f32;
            self.leg1.z = 0.0f32;
            self.leg0.y = 12.0f32;
            self.leg1.y = 12.0f32;
            self.head.y = 0.0f32;
        }

        let bcos = mth::cos(bob * 0.09f32) * 0.05f32 + 0.05f32;
        let bsin = mth::sin(bob * 0.067f32) * 0.05f32;

        self.arm0.z_rot += bcos;
        self.arm1.z_rot -= bcos;
        self.arm0.x_rot += bsin;
        self.arm1.x_rot -= bsin;

        if self.bow_and_arrow {
            let attack2 = 0.0f32;
            let attack = 0.0f32;

            self.arm0.z_rot = 0.0;
            self.arm1.z_rot = 0.0;
            self.arm0.y_rot = -(0.1f32 - attack2 * 0.6f32) + self.head.y_rot;
            self.arm1.y_rot = (0.1f32 - attack2 * 0.6f32) + self.head.y_rot + 0.4f32;
            self.arm0.x_rot = -pi / 2.0f32 + self.head.x_rot;
            self.arm1.x_rot = -pi / 2.0f32 + self.head.x_rot;
            self.arm0.x_rot -= attack2 * 1.2f32 - attack * 0.4f32;
            self.arm1.x_rot -= attack2 * 1.2f32 - attack * 0.4f32;

            self.arm0.z_rot += bcos;
            self.arm1.z_rot -= bcos;
            self.arm0.x_rot += bsin;
            self.arm1.x_rot -= bsin;
        }
    }
}

/// 源 `QuadrupedModel`（`model/QuadrupedModel.h:11-26` + `.cpp:5-39,111-123`）。
#[derive(Debug, Clone)]
pub struct QuadrupedModel {
    pub base: Model,
    pub head: ModelPart,
    pub body: ModelPart,
    pub leg0: ModelPart,
    pub leg1: ModelPart,
    pub leg2: ModelPart,
    pub leg3: ModelPart,
    pub y_head_offs: f32,
    pub z_head_offs: f32,
}

impl QuadrupedModel {
    /// 源 `QuadrupedModel(int legSize, float g)`（`QuadrupedModel.cpp:5-39`）。
    pub fn new(leg_size: i32, g: f32) -> Self {
        let base = Model::default();
        let ls = leg_size as f32;

        let mut head = ModelPart::new(0, 0);
        let mut body = ModelPart::new(28, 8);
        let mut leg0 = ModelPart::new(0, 16);
        let mut leg1 = ModelPart::new(0, 16);
        let mut leg2 = ModelPart::new(0, 16);
        let mut leg3 = ModelPart::new(0, 16);

        head.add_box_g(-4.0, -4.0, -8.0, 8, 8, 8, g);
        head.set_pos(0.0, 12.0 + 6.0 - ls, -6.0);

        body.add_box_g(-5.0, -10.0, -7.0, 10, 16, 8, g);
        body.set_pos(0.0, 11.0 + 6.0 - ls, 2.0);

        leg0.add_box_g(-2.0, 0.0, -2.0, 4, leg_size, 4, g);
        leg0.set_pos(-3.0, 18.0 + 6.0 - ls, 7.0);

        leg1.add_box_g(-2.0, 0.0, -2.0, 4, leg_size, 4, g);
        leg1.set_pos(3.0, 18.0 + 6.0 - ls, 7.0);

        leg2.add_box_g(-2.0, 0.0, -2.0, 4, leg_size, 4, g);
        leg2.set_pos(-3.0, 18.0 + 6.0 - ls, -5.0);

        leg3.add_box_g(-2.0, 0.0, -2.0, 4, leg_size, 4, g);
        leg3.set_pos(3.0, 18.0 + 6.0 - ls, -5.0);

        let mut m = QuadrupedModel {
            base,
            head,
            body,
            leg0,
            leg1,
            leg2,
            leg3,
            y_head_offs: 8.0,
            z_head_offs: 4.0,
        };
        m.apply_tex_sizes();
        m
    }

    fn apply_tex_sizes(&mut self) {
        for p in [
            &mut self.head,
            &mut self.body,
            &mut self.leg0,
            &mut self.leg1,
            &mut self.leg2,
            &mut self.leg3,
        ] {
            self.base.apply_tex_size(p);
        }
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        vec![
            ("head", &self.head),
            ("body", &self.body),
            ("leg0", &self.leg0),
            ("leg1", &self.leg1),
            ("leg2", &self.leg2),
            ("leg3", &self.leg3),
        ]
    }

    /// 源 `QuadrupedModel::setupAnim`（`QuadrupedModel.cpp:111-123`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, _bob: f32, y_rot: f32, x_rot: f32) {
        let pi = mth::PI;
        self.head.x_rot = x_rot / (180.0f32 / pi);
        self.head.y_rot = y_rot / (180.0f32 / pi);
        self.body.x_rot = 90.0f32 / (180.0f32 / pi);

        let pend = mth::cos(time * 0.6662f32) * 1.4f32 * r;
        self.leg0.x_rot = pend;
        self.leg1.x_rot = -pend;
        self.leg2.x_rot = -pend;
        self.leg3.x_rot = pend;
    }
}

/// 源 `PigModel`（`model/PigModel.cpp:3-8`）。
#[derive(Debug, Clone)]
pub struct PigModel {
    pub quad: QuadrupedModel,
}

impl PigModel {
    pub fn new(g: f32) -> Self {
        let mut quad = QuadrupedModel::new(6, g);
        quad.head
            .tex_offs(16, 16)
            .add_box_g(-2.0, 0.0, -9.0, 4, 3, 1, g);
        quad.y_head_offs = 4.0;
        PigModel { quad }
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        self.quad.parts()
    }

    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        self.quad.setup_anim(time, r, bob, y_rot, x_rot);
    }
}

/// 源 `CowModel`（`model/CowModel.cpp:3-29`）。
#[derive(Debug, Clone)]
pub struct CowModel {
    pub quad: QuadrupedModel,
}

impl Default for CowModel {
    fn default() -> Self {
        Self::new()
    }
}

impl CowModel {
    pub fn new() -> Self {
        let mut quad = QuadrupedModel::new(12, 0.0);

        let mut head = ModelPart::new(0, 0);
        head.add_box(-4.0, -4.0, -6.0, 8, 8, 6);
        head.set_pos(0.0, 12.0 - 6.0 - 2.0, -8.0);
        head.tex_offs(22, 0).add_box(-5.0, -5.0, -4.0, 1, 3, 1);
        head.tex_offs(22, 0).add_box(4.0, -5.0, -4.0, 1, 3, 1);

        let mut body = ModelPart::new(18, 4);
        body.add_box(-6.0, -10.0, -7.0, 12, 18, 10);
        body.set_pos(0.0, 11.0 + 6.0 - 12.0, 2.0);
        body.tex_offs(52, 0).add_box(-2.0, 2.0, -8.0, 4, 6, 1);

        quad.leg0.x -= 1.0;
        quad.leg1.x += 1.0;
        quad.leg0.z += 0.0;
        quad.leg1.z += 0.0;
        quad.leg2.x -= 1.0;
        quad.leg3.x += 1.0;
        quad.leg2.z -= 1.0;
        quad.leg3.z -= 1.0;

        quad.z_head_offs += 2.0;

        head.set_tex_size(quad.base.tex_width as f32, quad.base.tex_height as f32);
        body.set_tex_size(quad.base.tex_width as f32, quad.base.tex_height as f32);
        quad.head = head;
        quad.body = body;

        CowModel { quad }
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        self.quad.parts()
    }

    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        self.quad.setup_anim(time, r, bob, y_rot, x_rot);
    }
}

/// 源 `ChickenModel`（`model/ChickenModel.cpp:4-100`）。
#[derive(Debug, Clone)]
pub struct ChickenModel {
    pub base: Model,
    pub head: ModelPart,
    pub beak: ModelPart,
    pub red_thing: ModelPart,
    pub body: ModelPart,
    pub leg0: ModelPart,
    pub leg1: ModelPart,
    pub wing0: ModelPart,
    pub wing1: ModelPart,
}

impl Default for ChickenModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ChickenModel {
    pub fn new() -> Self {
        let base = Model::default();
        let mut head = ModelPart::new(0, 0);
        let mut beak = ModelPart::new(14, 0);
        let mut red_thing = ModelPart::new(14, 4);
        let mut body = ModelPart::new(0, 9);
        let mut leg0 = ModelPart::new(26, 0);
        let mut leg1 = ModelPart::new(26, 0);
        let mut wing0 = ModelPart::new(24, 13);
        let mut wing1 = ModelPart::new(24, 13);

        let yo = 16.0f32;
        head.add_box(-2.0, -6.0, -2.0, 4, 6, 3);
        head.set_pos(0.0, -1.0 + yo, -4.0);

        beak.add_box(-2.0, -4.0, -4.0, 4, 2, 2);
        beak.set_pos(0.0, -1.0 + yo, -4.0);

        red_thing.add_box(-1.0, -2.0, -3.0, 2, 2, 2);
        red_thing.set_pos(0.0, -1.0 + yo, -4.0);

        body.add_box(-3.0, -4.0, -3.0, 6, 8, 6);
        body.set_pos(0.0, 0.0 + yo, 0.0);

        leg0.add_box(-1.0, 0.0, -3.0, 3, 5, 3);
        leg0.set_pos(-2.0, 3.0 + yo, 1.0);

        leg1.add_box(-1.0, 0.0, -3.0, 3, 5, 3);
        leg1.set_pos(1.0, 3.0 + yo, 1.0);

        wing0.add_box(0.0, 0.0, -3.0, 1, 4, 6);
        wing0.set_pos(-4.0, -3.0 + yo, 0.0);

        wing1.add_box(-1.0, 0.0, -3.0, 1, 4, 6);
        wing1.set_pos(4.0, -3.0 + yo, 0.0);

        let mut m = ChickenModel {
            base,
            head,
            beak,
            red_thing,
            body,
            leg0,
            leg1,
            wing0,
            wing1,
        };
        for p in [
            &mut m.head,
            &mut m.beak,
            &mut m.red_thing,
            &mut m.body,
            &mut m.leg0,
            &mut m.leg1,
            &mut m.wing0,
            &mut m.wing1,
        ] {
            m.base.apply_tex_size(p);
        }
        m
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        vec![
            ("head", &self.head),
            ("beak", &self.beak),
            ("redThing", &self.red_thing),
            ("body", &self.body),
            ("leg0", &self.leg0),
            ("leg1", &self.leg1),
            ("wing0", &self.wing0),
            ("wing1", &self.wing1),
        ]
    }

    /// 源 `ChickenModel::setupAnim`（`ChickenModel.cpp:82-100`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        let pi = mth::PI;
        self.head.x_rot = -(x_rot / (180.0f32 / pi));
        self.head.y_rot = y_rot / (180.0f32 / pi);

        self.beak.x_rot = self.head.x_rot;
        self.beak.y_rot = self.head.y_rot;

        self.red_thing.x_rot = self.head.x_rot;
        self.red_thing.y_rot = self.head.y_rot;

        self.body.x_rot = 90.0f32 / (180.0f32 / pi);

        let pend = mth::cos(time * 0.6662f32) * 1.4f32 * r;
        self.leg0.x_rot = pend;
        self.leg1.x_rot = -pend;
        self.wing0.z_rot = bob;
        self.wing1.z_rot = -bob;
    }
}

/// 源 `CreeperModel`（`model/CreeperModel.h:11-80`，header-only）。
#[derive(Debug, Clone)]
pub struct CreeperModel {
    pub base: Model,
    pub head: ModelPart,
    pub body: ModelPart,
    pub leg0: ModelPart,
    pub leg1: ModelPart,
    pub leg2: ModelPart,
    pub leg3: ModelPart,
}

impl CreeperModel {
    pub fn new(g: f32) -> Self {
        let base = Model::default();
        let mut head = ModelPart::new(0, 0);
        let mut body = ModelPart::new(16, 16);
        let mut leg0 = ModelPart::new(0, 16);
        let mut leg1 = ModelPart::new(0, 16);
        let mut leg2 = ModelPart::new(0, 16);
        let mut leg3 = ModelPart::new(0, 16);

        let yo = 4.0f32;
        head.add_box_g(-4.0, -8.0, -4.0, 8, 8, 8, g);
        head.set_pos(0.0, yo, 0.0);

        body.add_box_g(-4.0, 0.0, -2.0, 8, 12, 4, g);
        body.set_pos(0.0, yo, 0.0);

        leg0.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg0.set_pos(-2.0, 12.0 + yo, 4.0);

        leg1.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg1.set_pos(2.0, 12.0 + yo, 4.0);

        leg2.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg2.set_pos(-2.0, 12.0 + yo, -4.0);

        leg3.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg3.set_pos(2.0, 12.0 + yo, -4.0);

        let mut m = CreeperModel {
            base,
            head,
            body,
            leg0,
            leg1,
            leg2,
            leg3,
        };
        for p in [
            &mut m.head,
            &mut m.body,
            &mut m.leg0,
            &mut m.leg1,
            &mut m.leg2,
            &mut m.leg3,
        ] {
            m.base.apply_tex_size(p);
        }
        m
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        vec![
            ("head", &self.head),
            ("body", &self.body),
            ("leg0", &self.leg0),
            ("leg1", &self.leg1),
            ("leg2", &self.leg2),
            ("leg3", &self.leg3),
        ]
    }

    /// 源 `CreeperModel::setupAnim`（`CreeperModel.h:70-79`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, _bob: f32, y_rot: f32, x_rot: f32) {
        let pi = mth::PI;
        self.head.y_rot = y_rot / (180.0f32 / pi);
        self.head.x_rot = x_rot / (180.0f32 / pi);

        let pend = (mth::cos(time * 0.6662f32) * 1.4f32) * r;
        self.leg0.x_rot = pend;
        self.leg1.x_rot = -pend;
        self.leg2.x_rot = -pend;
        self.leg3.x_rot = pend;
    }
}

/// 源 `SheepModel`（`model/SheepModel.cpp:6-32`）。
#[derive(Debug, Clone)]
pub struct SheepModel {
    pub quad: QuadrupedModel,
    /// 源 `headXRot`，由 `prepareMobModel` 写入（依赖 Mob，另行移植）。
    pub head_x_rot: f32,
}

impl Default for SheepModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SheepModel {
    pub fn new() -> Self {
        let mut quad = QuadrupedModel::new(12, 0.0);

        let mut head = ModelPart::new(0, 0);
        head.add_box(-3.0, -4.0, -6.0, 6, 6, 8);
        head.set_pos(0.0, 12.0 - 6.0, -8.0);

        let mut body = ModelPart::new(28, 8);
        body.add_box(-4.0, -10.0, -7.0, 8, 16, 6);
        body.set_pos(0.0, 11.0 + 6.0 - 12.0, 2.0);

        head.set_tex_size(quad.base.tex_width as f32, quad.base.tex_height as f32);
        body.set_tex_size(quad.base.tex_width as f32, quad.base.tex_height as f32);
        quad.head = head;
        quad.body = body;

        SheepModel {
            quad,
            head_x_rot: 0.0,
        }
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        self.quad.parts()
    }

    /// 源 `SheepModel::setupAnim`（`SheepModel.cpp:27-32`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        self.quad.setup_anim(time, r, bob, y_rot, x_rot);
        self.quad.head.x_rot = self.head_x_rot;
    }
}

/// 源 `SheepFurModel`（`model/SheepFurModel.cpp:6-49`）。
#[derive(Debug, Clone)]
pub struct SheepFurModel {
    pub quad: QuadrupedModel,
    pub head_x_rot: f32,
}

impl Default for SheepFurModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SheepFurModel {
    pub fn new() -> Self {
        let mut quad = QuadrupedModel::new(12, 0.0);

        let mut head = ModelPart::new(0, 0);
        head.add_box_g(-3.0, -4.0, -4.0, 6, 6, 6, 0.6);
        head.set_pos(0.0, 12.0 - 6.0, -8.0);

        let mut body = ModelPart::new(28, 8);
        body.add_box_g(-4.0, -10.0, -7.0, 8, 16, 6, 1.75);
        body.set_pos(0.0, 11.0 + 6.0 - 12.0, 2.0);

        let g = 0.5f32;
        let mut leg0 = ModelPart::new(0, 16);
        leg0.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg0.set_pos(-3.0, 18.0 + 6.0 - 12.0, 7.0);

        let mut leg1 = ModelPart::new(0, 16);
        leg1.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg1.set_pos(3.0, 18.0 + 6.0 - 12.0, 7.0);

        let mut leg2 = ModelPart::new(0, 16);
        leg2.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg2.set_pos(-3.0, 18.0 + 6.0 - 12.0, -5.0);

        let mut leg3 = ModelPart::new(0, 16);
        leg3.add_box_g(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg3.set_pos(3.0, 18.0 + 6.0 - 12.0, -5.0);

        for p in [
            &mut head, &mut body, &mut leg0, &mut leg1, &mut leg2, &mut leg3,
        ] {
            p.set_tex_size(quad.base.tex_width as f32, quad.base.tex_height as f32);
        }
        quad.head = head;
        quad.body = body;
        quad.leg0 = leg0;
        quad.leg1 = leg1;
        quad.leg2 = leg2;
        quad.leg3 = leg3;

        SheepFurModel {
            quad,
            head_x_rot: 0.0,
        }
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        self.quad.parts()
    }

    /// 源 `SheepFurModel::setupAnim`（`SheepFurModel.cpp:44-49`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        self.quad.setup_anim(time, r, bob, y_rot, x_rot);
        self.quad.head.x_rot = self.head_x_rot;
    }
}

/// 源 `ZombieModel`（`model/ZombieModel.h:8-35`，header-only）。
#[derive(Debug, Clone)]
pub struct ZombieModel {
    pub humanoid: HumanoidModel,
}

impl Default for ZombieModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ZombieModel {
    pub fn new() -> Self {
        ZombieModel {
            humanoid: HumanoidModel::new(0.0, 0.0),
        }
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        self.humanoid.parts()
    }

    /// 源 `ZombieModel::setupAnim`（`ZombieModel.h:12-34`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        self.humanoid.setup_anim(time, r, bob, y_rot, x_rot);
        if !self.humanoid.holding_left_hand && !self.humanoid.holding_right_hand {
            let pi = mth::PI;
            let at = self.humanoid.base.attack_time;
            let attack2 = mth::sin(at * pi);
            let attack = mth::sin((1.0f32 - (1.0f32 - at) * (1.0f32 - at)) * pi);
            self.humanoid.arm0.z_rot = 0.0;
            self.humanoid.arm1.z_rot = 0.0;
            let arm_y = 0.1f32 - attack2 * 0.6f32;
            self.humanoid.arm0.y_rot = -arm_y;
            self.humanoid.arm1.y_rot = arm_y;
            self.humanoid.arm0.x_rot = -pi / 2.0f32;
            self.humanoid.arm1.x_rot = -pi / 2.0f32;
            let swing = attack2 * 1.2f32 - attack * 0.4f32;
            self.humanoid.arm0.x_rot -= swing;
            self.humanoid.arm1.x_rot -= swing;

            let z_bob_c = mth::cos(bob * 0.09f32);
            let z_bob = z_bob_c * 0.05f32 + 0.05f32;
            let x_bob_c = mth::sin(bob * 0.067f32);
            let x_bob = x_bob_c * 0.05f32;
            self.humanoid.arm0.z_rot += z_bob;
            self.humanoid.arm1.z_rot -= z_bob;
            self.humanoid.arm0.x_rot += x_bob;
            self.humanoid.arm1.x_rot -= x_bob;
        }
    }
}

/// 源 `SkeletonModel`（`model/SkeletonModel.h:9-44`，header-only，继承 ZombieModel）。
#[derive(Debug, Clone)]
pub struct SkeletonModel {
    pub zombie: ZombieModel,
}

impl Default for SkeletonModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SkeletonModel {
    pub fn new() -> Self {
        let mut zombie = ZombieModel::new();
        let g = 0.0f32;
        let h = &mut zombie.humanoid;

        let mut arm0 = ModelPart::new(24 + 16, 16);
        arm0.add_box_g(-1.0, -2.0, -1.0, 2, 12, 2, g);
        arm0.set_pos(-5.0, 2.0, 0.0);

        let mut arm1 = ModelPart::new(24 + 16, 16);
        arm1.mirror = true;
        arm1.add_box_g(-1.0, -2.0, -1.0, 2, 12, 2, g);
        arm1.set_pos(5.0, 2.0, 0.0);

        let mut leg0 = ModelPart::new(0, 16);
        leg0.add_box_g(-1.0, 0.0, -1.0, 2, 12, 2, g);
        leg0.set_pos(-2.0, 12.0, 0.0);

        let mut leg1 = ModelPart::new(0, 16);
        leg1.mirror = true;
        leg1.add_box_g(-1.0, 0.0, -1.0, 2, 12, 2, g);
        leg1.set_pos(2.0, 12.0, 0.0);

        for p in [&mut arm0, &mut arm1, &mut leg0, &mut leg1] {
            h.base.apply_tex_size(p);
        }
        h.arm0 = arm0;
        h.arm1 = arm1;
        h.leg0 = leg0;
        h.leg1 = leg1;

        SkeletonModel { zombie }
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        self.zombie.parts()
    }

    /// 源 `SkeletonModel::setupAnim`（`SkeletonModel.h:40-43`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, bob: f32, y_rot: f32, x_rot: f32) {
        self.zombie.humanoid.bow_and_arrow = true;
        self.zombie.setup_anim(time, r, bob, y_rot, x_rot);
    }
}

/// 源 `SpiderModel`（`model/SpiderModel.h:12-167`，header-only）。
#[derive(Debug, Clone)]
pub struct SpiderModel {
    pub base: Model,
    pub head: ModelPart,
    pub body0: ModelPart,
    pub body1: ModelPart,
    pub leg0: ModelPart,
    pub leg1: ModelPart,
    pub leg2: ModelPart,
    pub leg3: ModelPart,
    pub leg4: ModelPart,
    pub leg5: ModelPart,
    pub leg6: ModelPart,
    pub leg7: ModelPart,
}

impl Default for SpiderModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SpiderModel {
    /// 源 `SpiderModel()`（`SpiderModel.h:18-79`）。
    pub fn new() -> Self {
        let base = Model::default();
        let mut head = ModelPart::new(32, 4);
        let mut body0 = ModelPart::new(0, 0);
        let mut body1 = ModelPart::new(0, 12);
        let mut leg0 = ModelPart::new(18, 0);
        let mut leg1 = ModelPart::new(18, 0);
        let mut leg2 = ModelPart::new(18, 0);
        let mut leg3 = ModelPart::new(18, 0);
        let mut leg4 = ModelPart::new(18, 0);
        let mut leg5 = ModelPart::new(18, 0);
        let mut leg6 = ModelPart::new(18, 0);
        let mut leg7 = ModelPart::new(18, 0);

        let g = 0.0f32;
        let yo = 18.0f32 + 6.0 - 9.0;

        head.add_box_g(-4.0, -4.0, -8.0, 8, 8, 8, g);
        head.set_pos(0.0, yo, -3.0);

        body0.add_box_g(-3.0, -3.0, -3.0, 6, 6, 6, g);
        body0.set_pos(0.0, yo, 0.0);

        body1.add_box_g(-5.0, -4.0, -6.0, 10, 8, 12, g);
        body1.set_pos(0.0, yo, 3.0 + 6.0);

        leg0.add_box_g(-15.0, -1.0, -1.0, 16, 2, 2, g);
        leg0.set_pos(-4.0, yo, 2.0);
        leg1.add_box_g(-1.0, -1.0, -1.0, 16, 2, 2, g);
        leg1.set_pos(4.0, yo, 2.0);
        leg2.add_box_g(-15.0, -1.0, -1.0, 16, 2, 2, g);
        leg2.set_pos(-4.0, yo, 1.0);
        leg3.add_box_g(-1.0, -1.0, -1.0, 16, 2, 2, g);
        leg3.set_pos(4.0, yo, 1.0);
        leg4.add_box_g(-15.0, -1.0, -1.0, 16, 2, 2, g);
        leg4.set_pos(-4.0, yo, 0.0);
        leg5.add_box_g(-1.0, -1.0, -1.0, 16, 2, 2, g);
        leg5.set_pos(4.0, yo, 0.0);
        leg6.add_box_g(-15.0, -1.0, -1.0, 16, 2, 2, g);
        leg6.set_pos(-4.0, yo, -1.0);
        leg7.add_box_g(-1.0, -1.0, -1.0, 16, 2, 2, g);
        leg7.set_pos(4.0, yo, -1.0);

        let mut m = SpiderModel {
            base,
            head,
            body0,
            body1,
            leg0,
            leg1,
            leg2,
            leg3,
            leg4,
            leg5,
            leg6,
            leg7,
        };
        for p in [
            &mut m.head,
            &mut m.body0,
            &mut m.body1,
            &mut m.leg0,
            &mut m.leg1,
            &mut m.leg2,
            &mut m.leg3,
            &mut m.leg4,
            &mut m.leg5,
            &mut m.leg6,
            &mut m.leg7,
        ] {
            m.base.apply_tex_size(p);
        }
        m
    }

    pub fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        vec![
            ("head", &self.head),
            ("body0", &self.body0),
            ("body1", &self.body1),
            ("leg0", &self.leg0),
            ("leg1", &self.leg1),
            ("leg2", &self.leg2),
            ("leg3", &self.leg3),
            ("leg4", &self.leg4),
            ("leg5", &self.leg5),
            ("leg6", &self.leg6),
            ("leg7", &self.leg7),
        ]
    }

    /// 源 `SpiderModel::setupAnim`（`SpiderModel.h:98-165`）。
    pub fn setup_anim(&mut self, time: f32, r: f32, _bob: f32, y_rot: f32, x_rot: f32) {
        let pi = mth::PI;
        self.head.y_rot = y_rot / (180.0f32 / pi);
        self.head.x_rot = x_rot / (180.0f32 / pi);

        let sr = pi / 4.0f32;
        self.leg0.z_rot = -sr;
        self.leg1.z_rot = sr;

        self.leg2.z_rot = -sr * 0.74;
        self.leg3.z_rot = sr * 0.74;

        self.leg4.z_rot = -sr * 0.74;
        self.leg5.z_rot = sr * 0.74;

        self.leg6.z_rot = -sr;
        self.leg7.z_rot = sr;

        let ur = pi / 8.0f32;
        let ur2 = sr;

        self.leg0.y_rot = ur2;
        self.leg1.y_rot = -ur2;
        self.leg2.y_rot = ur;
        self.leg3.y_rot = -ur;
        self.leg4.y_rot = -ur;
        self.leg5.y_rot = ur;
        self.leg6.y_rot = -ur2;
        self.leg7.y_rot = ur2;

        let c0 = -(mth::cos(time * 0.6662f32 * 2.0 + pi * 2.0 * 0.0 / 4.0) * 0.4) * r;
        let c1 = -(mth::cos(time * 0.6662f32 * 2.0 + pi * 2.0 * 2.0 / 4.0) * 0.4) * r;
        let c2 = -(mth::cos(time * 0.6662f32 * 2.0 + pi * 2.0 * 1.0 / 4.0) * 0.4) * r;
        let c3 = -(mth::cos(time * 0.6662f32 * 2.0 + pi * 2.0 * 3.0 / 4.0) * 0.4) * r;

        let s0 = (mth::sin(time * 0.6662f32 + pi * 2.0 * 0.0 / 4.0) * 0.4).abs() * r;
        let s1 = (mth::sin(time * 0.6662f32 + pi * 2.0 * 2.0 / 4.0) * 0.4).abs() * r;
        let s2 = (mth::sin(time * 0.6662f32 + pi * 2.0 * 1.0 / 4.0) * 0.4).abs() * r;
        let s3 = (mth::sin(time * 0.6662f32 + pi * 2.0 * 3.0 / 4.0) * 0.4).abs() * r;

        self.leg0.y_rot += c0;
        self.leg1.y_rot -= c0;
        self.leg2.y_rot += c1;
        self.leg3.y_rot -= c1;
        self.leg4.y_rot += c2;
        self.leg5.y_rot -= c2;
        self.leg6.y_rot += c3;
        self.leg7.y_rot -= c3;

        self.leg0.z_rot += s0;
        self.leg1.z_rot -= s0;
        self.leg2.z_rot += s1;
        self.leg3.z_rot -= s1;
        self.leg4.z_rot += s2;
        self.leg5.z_rot -= s2;
        self.leg6.z_rot += s3;
        self.leg7.z_rot -= s3;
    }
}
