//! 模型变换与矩阵栈对拍（PORT-RENDER-017，L0）。
//!
//! golden 由 C++ 参考实现生成（\`golden_gen.cpp\` 的 \`make_transform_cases()\`，
//! 复刻 ModelPart::render/renderRollable/translateTo/renderHorrible 的调用顺序与
//! GL 矩阵运算）。逐操作比对 (op, args)。

use mc_render::entity_model::HumanoidModel;
use mc_render::model::ModelPart;
use mc_render::transform::{Op, TransformStack};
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
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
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

fn bits3(v: [f32; 3]) -> String {
    format!("{},{},{}", bits(v[0]), bits(v[1]), bits(v[2]))
}

fn bits4(v: [f32; 4]) -> String {
    format!(
        "{},{},{},{}",
        bits(v[0]),
        bits(v[1]),
        bits(v[2]),
        bits(v[3])
    )
}

fn mat(m: &[f32; 16]) -> String {
    m.iter().map(|v| bits(*v)).collect::<Vec<_>>().join(",")
}

fn op_parts(op: &Op) -> (&'static str, String) {
    match op {
        Op::Push => ("push", String::new()),
        Op::Pop => ("pop", String::new()),
        Op::Translate(v) => ("translate", bits3(*v)),
        Op::Rotate(v) => ("rotate", bits4(*v)),
        Op::Scale(v) => ("scale", bits3(*v)),
        Op::Color(v) => ("color", bits4(*v)),
        Op::RenderItem => ("renderItem", String::new()),
        Op::Draw { id, m } => ("draw", format!("{}|{}", id, mat(m))),
        Op::DrawSlow { id, m } => ("drawSlow", format!("{}|{}", id, mat(m))),
    }
}

#[allow(clippy::too_many_arguments)]
fn node(
    id: &'static str,
    x: f32,
    y: f32,
    z: f32,
    xr: f32,
    yr: f32,
    zr: f32,
    visible: bool,
) -> ModelPart {
    let mut p = ModelPart::new(0, 0);
    p.id = id.to_string();
    p.x = x;
    p.y = y;
    p.z = z;
    p.x_rot = xr;
    p.y_rot = yr;
    p.z_rot = zr;
    p.visible = visible;
    p
}

fn tree() -> ModelPart {
    let mut root = node("root", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, true);
    let mut a = node("a", 1.0, 2.0, 3.0, 30.0, 20.0, 10.0, true);
    a.children
        .push(node("a0", 0.5, -1.0, 2.0, 0.0, 45.0, 0.0, true));
    a.children
        .push(node("a1", 1.0, 1.0, 1.0, 10.0, 10.0, 10.0, false));
    let mut b = node("b", 2.0, 0.0, -1.0, 0.0, 0.0, 0.0, true);
    b.children
        .push(node("b0", 0.0, 0.0, 0.0, -15.0, 0.0, 0.0, true));
    root.children.push(a);
    root.children.push(b);
    root.children
        .push(node("c", 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, false));
    root
}

/// 运行一个场景并按 golden 顺序产出 (i, op, args)。
fn run_case(
    json: &str,
    case: &str,
    expected: &mut usize,
    mut run: impl FnMut(&mut TransformStack),
) {
    let g: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield_opt(l, "case") == Some(case))
        .collect();
    assert!(!g.is_empty(), "case {case} 无 golden");

    let mut stack = TransformStack::new();
    run(&mut stack);
    let trace = stack.trace();

    assert_eq!(trace.len(), g.len(), "case {case}: 操作数");
    for (k, op) in trace.iter().enumerate() {
        let (name, args) = op_parts(op);
        let line = g[k];
        assert_eq!(ifield(line, "i"), k as i32, "case {case} #{k}: i");
        assert_eq!(sfield(line, "op"), name, "case {case} #{k}: op");
        assert_eq!(sfield(line, "args"), args, "case {case} #{k}: args");
        *expected += 1;
    }
}

fn sfield_opt<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

#[test]
fn golden_transform_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/transform.json");
    let mut checks = 0usize;

    let t = tree();
    run_case(&json, "tree", &mut checks, |s| t.render_traced(1.0, s));
    let t = tree();
    run_case(&json, "tree_scaled", &mut checks, |s| {
        t.render_traced(0.5, s)
    });

    run_case(&json, "humanoid", &mut checks, |s| {
        let mut m = HumanoidModel::new(0.0, 0.0);
        m.setup_anim(3.0, 1.0, 0.5, 30.0, 20.0);
        // 与 C++ 生成器一致：按 head/body/arm0/arm1/leg0/leg1 顺序，带部件名绘制
        m.head.id = "head".into();
        m.body.id = "body".into();
        m.arm0.id = "arm0".into();
        m.arm1.id = "arm1".into();
        m.leg0.id = "leg0".into();
        m.leg1.id = "leg1".into();
        let scale = 1.0f32 / 16.0f32;
        for p in [&m.head, &m.body, &m.arm0, &m.arm1, &m.leg0, &m.leg1] {
            p.render_traced(scale, s);
        }
    });

    let r = node("roll", 1.0, 2.0, 3.0, 15.0, -10.0, 5.0, true);
    run_case(&json, "rollable", &mut checks, |s| {
        r.render_rollable_traced(1.0, s)
    });
    run_case(&json, "translate_to", &mut checks, |s| {
        r.translate_to_traced(1.0, s);
        r.render_traced(1.0, s);
    });
    run_case(&json, "horrible_rot", &mut checks, |s| {
        r.render_horrible_traced(1.0, s)
    });

    let h = node("hpos", 2.0, 3.0, 4.0, 0.0, 0.0, 0.0, true);
    run_case(&json, "horrible_pos", &mut checks, |s| {
        h.render_horrible_traced(1.0, s)
    });
    let hn = node("hnone", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, true);
    run_case(&json, "horrible_none", &mut checks, |s| {
        hn.render_horrible_traced(1.0, s)
    });

    assert!(checks > 50, "检查点过少: {checks}");
}

#[test]
fn matrix_ops_match_gl_semantics() {
    // 平移/缩放后乘：当前矩阵右乘；push/pop 恢复。
    mc_core::mth::init_mth();
    let mut s = TransformStack::new();
    s.translate(1.0, 2.0, 3.0);
    s.push();
    s.translate(10.0, 0.0, 0.0);
    let inner = *s.current();
    assert_eq!(inner[12], 11.0);
    s.pop();
    assert_eq!(s.current()[12], 1.0);
    assert_eq!(s.current()[13], 2.0);
    assert_eq!(s.current()[14], 3.0);

    // glRotatef(90, 0,0,1) 把 +X 轴转到 +Y
    let mut s = TransformStack::new();
    s.rotate(90.0, 0.0, 0.0, 1.0);
    let m = *s.current();
    // 列 0 = 旋转后的 X 轴
    assert!((m[0] - 0.0).abs() < 1e-4);
    assert!((m[1] - 1.0).abs() < 1e-4);
}
