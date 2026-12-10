//! 手持物变换对拍（PORT-RENDER-020，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_held_item_cases()）。

use mc_render::entity_model::HumanoidModel;
use mc_render::entity_render::{render_held_item, HeldItemKind};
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

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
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

fn op_parts(op: &Op) -> (&'static str, String) {
    let csv3 = |v: [f32; 3]| format!("{},{},{}", bits(v[0]), bits(v[1]), bits(v[2]));
    let csv4 = |v: [f32; 4]| {
        format!(
            "{},{},{},{}",
            bits(v[0]),
            bits(v[1]),
            bits(v[2]),
            bits(v[3])
        )
    };
    let mat = |m: &[f32; 16]| m.iter().map(|v| bits(*v)).collect::<Vec<_>>().join(",");
    match op {
        Op::Push => ("push", String::new()),
        Op::Pop => ("pop", String::new()),
        Op::Translate(v) => ("translate", csv3(*v)),
        Op::Rotate(v) => ("rotate", csv4(*v)),
        Op::Scale(v) => ("scale", csv3(*v)),
        Op::Color(v) => ("color", csv4(*v)),
        Op::RenderItem => ("renderItem", String::new()),
        Op::Draw { id, m } => ("draw", format!("{}|{}", id, mat(m))),
        Op::DrawSlow { id, m } => ("drawSlow", format!("{}|{}", id, mat(m))),
    }
}

fn posed_humanoid() -> HumanoidModel {
    let mut m = HumanoidModel::new(0.0, 0.0);
    m.setup_anim(3.0, 1.0, 0.5, 30.0, 20.0);
    m
}

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

#[test]
fn golden_held_item_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/held_item.json");
    let cases = [
        ("held_block", HeldItemKind::Block),
        ("held_bow", HeldItemKind::Bow),
        ("held_hand", HeldItemKind::HandEquipped),
        ("held_other", HeldItemKind::Other),
    ];

    let m = posed_humanoid();
    let mut checks = 0usize;
    for (name, kind) in cases {
        let g = case_lines(&json, name);
        assert!(!g.is_empty(), "case {name} 无 golden");
        let mut stack = TransformStack::new();
        render_held_item(&m.arm0, Some(kind), &mut stack);
        let trace = stack.trace();
        assert_eq!(trace.len(), g.len(), "case {name}: 操作数");
        for (k, op) in trace.iter().enumerate() {
            let (opname, args) = op_parts(op);
            assert_eq!(ifield(g[k], "i"), k as i32, "case {name} #{k}: i");
            assert_eq!(sfield(g[k], "op"), opname, "case {name} #{k}: op");
            assert_eq!(sfield(g[k], "args"), args, "case {name} #{k}: args");
            checks += 1;
        }
    }

    // 无手持物：无任何操作
    let g = case_lines(&json, "held_none");
    assert!(g.is_empty(), "held_none 应为空");
    let mut stack = TransformStack::new();
    render_held_item(&m.arm0, None, &mut stack);
    assert!(stack.trace().is_empty(), "无手持物不应产生变换");

    assert!(checks > 30, "检查点过少: {checks}");
}

#[test]
fn held_item_scales_by_three_quarters() {
    // Block 分支 s = 8/16 * 0.75 = 0.375
    let m = posed_humanoid();
    let mut stack = TransformStack::new();
    render_held_item(&m.arm0, Some(HeldItemKind::Block), &mut stack);
    let scale = stack
        .trace()
        .iter()
        .find_map(|op| match op {
            Op::Scale(v) => Some(*v),
            _ => None,
        })
        .expect("应有 scale");
    assert_eq!(bits(scale[0]), bits(0.375));
    assert_eq!(bits(scale[1]), bits(-0.375));
}
