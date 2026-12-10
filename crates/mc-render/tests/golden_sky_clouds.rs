//! 天空/云层几何对拍（PORT-RENDER-019，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_sky_clouds_cases()）。
//! 顶点数 + FNV-1a64 哈希 + 首尾顶点位串，逐例比对。

use mc_render::sky_clouds::{generate_sky, render_clouds, CloudParams};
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
    let start = line.find(&pat).unwrap_or_else(|| panic!("缺少字段 {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn vlast(v: &Vertex) -> String {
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

fn fnv1a64_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn sig(verts: &[Vertex], sky_count: usize) -> String {
    let joined = verts.iter().map(vlast).collect::<Vec<_>>().join("|");
    let mut s = format!("{}:{}", verts.len(), fnv1a64_hex(&joined));
    if let (Some(f), Some(l)) = (verts.first(), verts.last()) {
        s.push(':');
        s.push_str(&vlast(f));
        s.push(':');
        s.push_str(&vlast(l));
    }
    s.push_str(&format!(":sky={sky_count}"));
    s
}

fn golden_args<'a>(json: &'a str, case: &str) -> &'a str {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .find(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .map(|l| sfield(l, "args"))
        .unwrap_or_else(|| panic!("case {case} 无 golden"))
}

const CLOUD_CASES: [CloudParams; 3] = [
    CloudParams {
        player_xo: 1.5,
        player_x: 2.0,
        player_zo: -3.25,
        player_z: -3.0,
        player_y_old: 64.0,
        player_y: 64.5,
        ticks: 100,
        alpha: 0.5,
        cloud_color: [1.0, 1.0, 1.0],
    },
    CloudParams {
        player_xo: -5000.5,
        player_x: -4999.0,
        player_zo: 9000.25,
        player_z: 9001.0,
        player_y_old: 70.0,
        player_y: 71.5,
        ticks: 1200,
        alpha: 0.25,
        cloud_color: [0.3, 0.5, 0.8],
    },
    CloudParams {
        player_xo: 0.0,
        player_x: 0.0,
        player_zo: 0.0,
        player_z: 0.0,
        player_y_old: 0.0,
        player_y: 0.0,
        ticks: 0,
        alpha: 0.0,
        cloud_color: [0.0, 0.0, 0.0],
    },
];

#[test]
fn golden_sky_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/sky_clouds.json");
    let mut t = Tesselator::new();
    let (verts, sky_count) = generate_sky(&mut t);
    assert_eq!(verts.len(), 486, "天空输出顶点数");
    assert_eq!(sky_count, 324, "skyVertexCount");
    assert_eq!(
        golden_args(&json, "sky"),
        sig(&verts, sky_count),
        "sky 签名"
    );
}

#[test]
fn golden_clouds_match_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/sky_clouds.json");
    let names = ["clouds_a", "clouds_b", "clouds_c"];
    for (i, p) in CLOUD_CASES.iter().enumerate() {
        let mut t = Tesselator::new();
        let verts = render_clouds(&mut t, p);
        assert_eq!(verts.len(), 1536, "云层输出顶点数");
        assert_eq!(golden_args(&json, names[i]), sig(&verts, 0), "{}", names[i]);
    }
}

#[test]
fn sky_grid_is_centered() {
    mc_core::mth::init_mth();
    let mut t = Tesselator::new();
    let (verts, _) = generate_sky(&mut t);
    let xs = verts.iter().map(|v| v.x).fold(f32::NEG_INFINITY, f32::max);
    let xs_min = verts.iter().map(|v| v.x).fold(f32::INFINITY, f32::min);
    // 外层循环 xx 取到 +512，故最后一个四边形延伸到 +640
    assert_eq!(xs, 640.0);
    assert_eq!(xs_min, -512.0);
    assert!(verts.iter().all(|v| v.y == 16.0));
}
