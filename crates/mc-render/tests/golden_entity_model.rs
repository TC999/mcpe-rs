//! 生物模型装配层对拍（PORT-RENDER-014，L0）。
//!
//! golden 由 C++ 参考实现生成（\`golden_gen.cpp\` 的 \`make_entity_model_cases()\`，
//! 复刻 Model/HumanoidModel/QuadrupedModel/PigModel/CowModel 的装配与 setupAnim）。
//! 本测试用 Rust 侧 \`mc_render::entity_model\` 复算同组用例，逐位比对各部件顶点与姿态。

use mc_render::entity_model::{
    ChickenModel, CowModel, CreeperModel, HumanoidModel, Model, PigModel, QuadrupedModel,
    SheepFurModel, SheepModel, SkeletonModel, SpiderModel, ZombieModel,
};
use mc_render::model::ModelPart;
use mc_render::tesselator::{Tesselator, Vertex};
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()))
}

fn sfield<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {}", &line[..line.len().min(120)]))
        + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
}

fn ifield(line: &str, key: &str) -> i32 {
    let pat = format!("\"{key}\": ");
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim().parse().expect("字段不是整数")
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn vbits(v: &Vertex) -> String {
    format!(
        "{}:{}:{}:{}:{}:{:08x}",
        bits(v.x),
        bits(v.y),
        bits(v.z),
        bits(v.u),
        bits(v.v),
        v.color
    )
}

/// 与 C++ 生成器共用的动画输入表（4 组）。
const ANIMS: [(f32, f32, f32, f32, f32); 4] = [
    (3.0, 1.0, 0.5, 30.0, 20.0),
    (1.25, 0.75, -2.0, -45.0, 10.0),
    (7.5, 1.0, 12.0, 0.0, -30.0),
    (0.0, 0.0, 0.0, 90.0, 45.0),
];

/// 附加状态表（与 C++ 生成器共用）。
const ZOMBIE_ATTACK: [f32; 4] = [0.0, 0.35, 0.0, 0.6];
const SHEEP_HEAD_XROT: [f32; 4] = [0.0, 0.35, -0.2, 0.6];

enum AnyModel {
    Humanoid(Box<HumanoidModel>),
    Quadruped(Box<QuadrupedModel>),
    Pig(Box<PigModel>),
    Cow(Box<CowModel>),
    Chicken(Box<ChickenModel>),
    Creeper(Box<CreeperModel>),
    Sheep(Box<SheepModel>),
    SheepFur(Box<SheepFurModel>),
    Zombie(Box<ZombieModel>),
    Skeleton(Box<SkeletonModel>),
    Spider(Box<SpiderModel>),
}

impl AnyModel {
    /// 装配态（默认标志）。
    fn build(name: &str) -> Self {
        match name {
            "humanoid" => AnyModel::Humanoid(Box::new(HumanoidModel::new(0.0, 0.0))),
            "quadruped" => AnyModel::Quadruped(Box::new(QuadrupedModel::new(12, 0.0))),
            "pig" => AnyModel::Pig(Box::new(PigModel::new(0.0))),
            "cow" => AnyModel::Cow(Box::new(CowModel::new())),
            "chicken" => AnyModel::Chicken(Box::new(ChickenModel::new())),
            "creeper" => AnyModel::Creeper(Box::new(CreeperModel::new(0.0))),
            "sheep" => AnyModel::Sheep(Box::new(SheepModel::new())),
            "sheepfur" => AnyModel::SheepFur(Box::new(SheepFurModel::new())),
            "zombie" => AnyModel::Zombie(Box::new(ZombieModel::new())),
            "skeleton" => AnyModel::Skeleton(Box::new(SkeletonModel::new())),
            "spider" => AnyModel::Spider(Box::new(SpiderModel::new())),
            other => panic!("未知模型: {other}"),
        }
    }

    /// 动画态：按 anim 编号设置附加状态，再 setupAnim。
    fn build_anim(name: &str, anim: usize) -> Self {
        let a = ANIMS[anim];
        match name {
            "humanoid" => {
                let mut m = HumanoidModel::new(0.0, 0.0);
                match anim {
                    0 => {}
                    1 => {
                        m.base.attack_time = 0.4;
                        m.sneaking = true;
                    }
                    2 => {
                        m.base.riding = true;
                        m.holding_left_hand = true;
                        m.holding_right_hand = true;
                    }
                    _ => m.bow_and_arrow = true,
                }
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Humanoid(Box::new(m))
            }
            "quadruped" => {
                let mut m = QuadrupedModel::new(12, 0.0);
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Quadruped(Box::new(m))
            }
            "chicken" => {
                let mut m = ChickenModel::new();
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Chicken(Box::new(m))
            }
            "creeper" => {
                let mut m = CreeperModel::new(0.0);
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Creeper(Box::new(m))
            }
            "sheep" => {
                let mut m = SheepModel::new();
                m.head_x_rot = SHEEP_HEAD_XROT[anim];
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Sheep(Box::new(m))
            }
            "sheepfur" => {
                let mut m = SheepFurModel::new();
                m.head_x_rot = SHEEP_HEAD_XROT[anim];
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::SheepFur(Box::new(m))
            }
            "zombie" => {
                let mut m = ZombieModel::new();
                m.humanoid.base.attack_time = ZOMBIE_ATTACK[anim];
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Zombie(Box::new(m))
            }
            "skeleton" => {
                let mut m = SkeletonModel::new();
                m.zombie.humanoid.base.attack_time = ZOMBIE_ATTACK[anim];
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Skeleton(Box::new(m))
            }
            "spider" => {
                let mut m = SpiderModel::new();
                m.setup_anim(a.0, a.1, a.2, a.3, a.4);
                AnyModel::Spider(Box::new(m))
            }
            other => panic!("未知动画模型: {other}"),
        }
    }

    fn parts(&self) -> Vec<(&'static str, &ModelPart)> {
        match self {
            AnyModel::Humanoid(m) => m.parts(),
            AnyModel::Quadruped(m) => m.parts(),
            AnyModel::Pig(m) => m.parts(),
            AnyModel::Cow(m) => m.parts(),
            AnyModel::Chicken(m) => m.parts(),
            AnyModel::Creeper(m) => m.parts(),
            AnyModel::Sheep(m) => m.parts(),
            AnyModel::SheepFur(m) => m.parts(),
            AnyModel::Zombie(m) => m.parts(),
            AnyModel::Skeleton(m) => m.parts(),
            AnyModel::Spider(m) => m.parts(),
        }
    }
}

fn find_part<'a>(parts: &'a [(&'static str, &'a ModelPart)], name: &str) -> &'a ModelPart {
    parts
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("模型缺少部件 {name}"))
        .1
}

fn assert_state(part: &ModelPart, line: &str, ctx: &str) {
    assert_eq!(bits(part.x), sfield(line, "x"), "{ctx}: x");
    assert_eq!(bits(part.y), sfield(line, "y"), "{ctx}: y");
    assert_eq!(bits(part.z), sfield(line, "z"), "{ctx}: z");
    assert_eq!(bits(part.x_rot), sfield(line, "xRot"), "{ctx}: xRot");
    assert_eq!(bits(part.y_rot), sfield(line, "yRot"), "{ctx}: yRot");
    assert_eq!(bits(part.z_rot), sfield(line, "zRot"), "{ctx}: zRot");
}

#[test]
fn golden_entity_model_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/entity_model.json");
    let mut n_part = 0usize;
    let mut n_anim = 0usize;

    for line in json.lines() {
        let line = line.trim().trim_end_matches(',');
        if line.starts_with("{\"kind\": \"part\"") {
            let model = sfield(line, "model");
            let part_name = sfield(line, "part");
            let expect_n = ifield(line, "n") as usize;
            let expect = sfield(line, "verts");

            let m = AnyModel::build(model);
            let parts = m.parts();
            let part = find_part(&parts, part_name);

            let mut t = Tesselator::new();
            let verts = part.compile(&mut t, 1.0);
            assert_eq!(verts.len(), expect_n, "{model}.{part_name} 顶点数");
            let got = verts.iter().map(vbits).collect::<Vec<_>>().join("|");
            assert_eq!(got, expect, "{model}.{part_name} 顶点位串");

            // 装配态属性
            assert_eq!(
                part.mirror as i32,
                ifield(line, "mirror"),
                "{model}.{part_name} mirror"
            );
            assert_eq!(
                part.visible as i32,
                ifield(line, "visible"),
                "{model}.{part_name} visible"
            );
            let (tx, ty) = part.tex_off();
            assert_eq!(tx, ifield(line, "texX"), "{model}.{part_name} texX");
            assert_eq!(ty, ifield(line, "texY"), "{model}.{part_name} texY");
            assert_state(part, line, &format!("{model}.{part_name}@build"));
            n_part += 1;
        } else if line.starts_with("{\"anim\": ") {
            let model = sfield(line, "model");
            let part_name = sfield(line, "part");
            let anim = ifield(line, "anim") as usize;

            let m = AnyModel::build_anim(model, anim);
            let parts = m.parts();
            let part = find_part(&parts, part_name);
            assert_state(part, line, &format!("{model}.{part_name}@anim{anim}"));
            n_anim += 1;
        }
    }

    assert_eq!(n_part, 73, "part 用例数");
    assert_eq!(n_anim, 244, "anim 用例数");
}

#[test]
fn model_part_counts_are_expected() {
    // 单个 Cube：6 面 × 4 顶点 → 36 输出顶点。
    let h = HumanoidModel::new(0.0, 0.0);
    for (name, p) in h.parts() {
        assert_eq!(p.cubes.len(), 1, "humanoid.{name} 立方体数");
        let mut t = Tesselator::new();
        assert_eq!(p.compile(&mut t, 1.0).len(), 36, "humanoid.{name} 顶点数");
    }

    // Cow 头部含 2 个角（3 个 Cube = 108 顶点），躯干含 1 个额外盒（2 Cube = 72）。
    let cow = CowModel::new();
    let parts = cow.parts();
    let mut t = Tesselator::new();
    assert_eq!(find_part(&parts, "head").compile(&mut t, 1.0).len(), 108);
    let mut t = Tesselator::new();
    assert_eq!(find_part(&parts, "body").compile(&mut t, 1.0).len(), 72);

    // Pig 头部比 Quadruped 多一个鼻子（2 Cube = 72）。
    let pig = PigModel::new(0.0);
    let parts = pig.parts();
    let mut t = Tesselator::new();
    assert_eq!(find_part(&parts, "head").compile(&mut t, 1.0).len(), 72);
}

#[test]
fn model_defaults_match_source() {
    let m = Model::default();
    assert_eq!(m.tex_width, 64);
    assert_eq!(m.tex_height, 32);
    assert_eq!(m.attack_time, 0.0);
    assert!(!m.riding);
    assert!(m.young);
}

#[test]
fn remaining_models_part_layout() {
    // 部件数量与源一致
    assert_eq!(ChickenModel::new().parts().len(), 8);
    assert_eq!(CreeperModel::new(0.0).parts().len(), 6);
    assert_eq!(SheepModel::new().parts().len(), 6);
    assert_eq!(SheepFurModel::new().parts().len(), 6);
    assert_eq!(ZombieModel::new().parts().len(), 6);
    assert_eq!(SkeletonModel::new().parts().len(), 6);
    assert_eq!(SpiderModel::new().parts().len(), 11);
}

#[test]
fn skeleton_arms_differ_from_zombie() {
    let z = ZombieModel::new();
    let s = SkeletonModel::new();
    let mut t = Tesselator::new();
    let zv = z
        .parts()
        .into_iter()
        .find(|(n, _)| *n == "arm0")
        .unwrap()
        .1
        .compile(&mut t, 1.0);
    let mut t = Tesselator::new();
    let sv = s
        .parts()
        .into_iter()
        .find(|(n, _)| *n == "arm0")
        .unwrap()
        .1
        .compile(&mut t, 1.0);
    // Skeleton 手臂 2×12×2，Zombie(Humanoid) 手臂 4×12×4 —— 顶点位置不同
    assert_ne!(
        zv.iter()
            .map(|v| (v.x.to_bits(), v.y.to_bits(), v.z.to_bits()))
            .collect::<Vec<_>>(),
        sv.iter()
            .map(|v| (v.x.to_bits(), v.y.to_bits(), v.z.to_bits()))
            .collect::<Vec<_>>()
    );
}
