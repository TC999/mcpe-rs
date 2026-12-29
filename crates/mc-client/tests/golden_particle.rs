//! 粒子几何对拍（PORT-CLIENT-120，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_particle_cases()），
//! 覆盖 Particle.cpp:76-79 的 UV、TerrainParticle.h:41-44 的子 tile UV、
//! ParticleEngine.cpp:41-46 的相机基向量与 Particle.cpp:89-92 的四个顶点。

use mc_client::particle::{base_uv, terrain_uv};
use mc_client::particle_render::{particle_quad, ParticleCamera};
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

fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

#[test]
fn golden_particle_uv_matches_cpp() {
    let json = read_golden("client/particle.json");
    let mut checks = 0usize;

    // Particle.cpp:76-79
    for (i, tex) in [0, 1, 7, 17, 49, 255].iter().enumerate() {
        let (u0, v0, u1, v1) = base_uv(*tex);
        let got = format!("{},{},{},{}", bits(u0), bits(v0), bits(u1), bits(v1));
        let g = case_lines(&json, "base_uv");
        assert_eq!(sfield(g[i], "args"), got, "base_uv {i} (tex={tex})");
        checks += 1;
    }

    // TerrainParticle.h:41-44
    let texs = [3, 18, 52, 205];
    let uos = [0.0f32, 2.0, 1.5, 0.25];
    let vos = [0.0f32, 0.0, 3.0, 1.75];
    for i in 0..4 {
        let (u0, v0, u1, v1) = terrain_uv(texs[i], uos[i], vos[i]);
        let got = format!("{},{},{},{}", bits(u0), bits(v0), bits(u1), bits(v1));
        let g = case_lines(&json, "terrain_uv");
        assert_eq!(sfield(g[i], "args"), got, "terrain_uv {i}");
        checks += 1;
    }

    // ParticleEngine.cpp:41-46 的相机基向量
    mc_core::mth::init_mth();
    let rots = [(0.0f32, 0.0f32), (90.0, 0.0), (45.0, 30.0), (-120.0, -60.0)];
    for (i, (y_rot, x_rot)) in rots.iter().enumerate() {
        let c = ParticleCamera::new(0.0, 0.0, 0.0, *y_rot, *x_rot);
        let got = format!(
            "{},{},{},{},{}",
            bits(c.xa),
            bits(c.za),
            bits(c.xa2),
            bits(c.za2),
            bits(c.ya)
        );
        let g = case_lines(&json, "camera");
        assert_eq!(sfield(g[i], "args"), got, "camera {i}");
        checks += 1;
    }

    assert!(checks >= 14, "检查点过少: {checks}");
}

#[test]
fn golden_particle_quads_match_cpp() {
    let json = read_golden("client/particle.json");
    mc_core::mth::init_mth();
    let cam = ParticleCamera::new(0.0, 0.0, 0.0, 30.0, 20.0);

    struct Case {
        tex: i32,
        size: f32,
        color: (f32, f32, f32),
        a: f32,
        x: f32,
        y: f32,
        z: f32,
        terrain: bool,
    }
    let cases = [
        Case {
            tex: 0,
            size: 1.0,
            color: (1.0, 1.0, 1.0),
            a: 0.5,
            x: 0.5,
            y: 64.0,
            z: 0.0,
            terrain: false,
        },
        Case {
            tex: 17,
            size: 2.0,
            color: (0.6, 0.6, 0.6),
            a: 1.0,
            x: 0.5,
            y: 64.0,
            z: 0.0,
            terrain: true,
        },
        Case {
            tex: 49,
            size: 0.5,
            color: (1.0, 0.5, 0.25),
            a: 0.0,
            x: 1.0,
            y: 70.0,
            z: 0.0,
            terrain: false,
        },
    ];

    let mut checks = 0usize;
    for (i, c) in cases.iter().enumerate() {
        let (u0, v0, u1, v1) = if c.terrain {
            terrain_uv(c.tex, 1.0, 2.0)
        } else {
            base_uv(c.tex)
        };
        let mut t = Tesselator::new();
        // Tesselator 把 quad 拆成 6 个三角形顶点
        let verts = particle_quad(
            &mut t,
            &cam,
            c.a,
            (c.x, c.y, c.z),
            (c.x, c.y + 1.0, c.z),
            c.size,
            c.color,
            (u0, v0, u1, v1),
        );
        let g = case_lines(&json, &format!("quad_{i}"));
        assert_eq!(verts.len(), g.len(), "quad_{i} 顶点数");
        for (k, v) in verts.iter().enumerate() {
            assert_eq!(sfield(g[k], "args"), vbits(v), "quad_{i} #{k}");
            checks += 1;
        }
    }
    assert!(checks >= 18, "检查点过少: {checks}");
}
