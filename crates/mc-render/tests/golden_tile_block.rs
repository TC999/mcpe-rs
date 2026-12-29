//! TileRenderer::renderTile(SHAPE_BLOCK) / renderBlock golden 对拍（PORT-RENDER-023，L0）。

use mc_render::tesselator::{Tesselator, Vertex};
use mc_render::tile_renderer::{
    render_block, render_tile_block, BlockFace, FaceParams, RenderLevel,
};
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_golden(relative: &str) -> String {
    let path = workspace_root().join("tests/golden").join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read golden: {e}"))
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat).unwrap_or_else(|| panic!("missing {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("no terminator");
    &rest[..end]
}

fn field_usize(line: &str, key: &str) -> usize {
    let pat = format!("\"{key}\": ");
    let start = line.find(&pat).unwrap_or_else(|| panic!("missing {key}")) + pat.len();
    let rest = &line[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim().parse().expect("not int")
}

fn vbits(v: &Vertex) -> String {
    format!(
        "{:08x}:{:08x}:{:08x}:{:08x}:{:08x}:{:08x}",
        v.x.to_bits(),
        v.y.to_bits(),
        v.z.to_bits(),
        v.u.to_bits(),
        v.v.to_bits(),
        v.color
    )
}

/// 按 `(x,y,z)` 相对坐标返回邻面亮度；`br[0]` 为中心，`br[1..7]` 为 down/up/north/south/west/east。
struct TestLevel {
    center: f32,
    neighbors: [f32; 6],
}

impl RenderLevel for TestLevel {
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        if (x, y, z) == (0, 0, 0) {
            self.center
        } else if y < 0 {
            self.neighbors[0]
        } else if y > 0 {
            self.neighbors[1]
        } else if z < 0 {
            self.neighbors[2]
        } else if z > 0 {
            self.neighbors[3]
        } else if x < 0 {
            self.neighbors[4]
        } else {
            self.neighbors[5]
        }
    }
    fn should_render_face(&self, _x: i32, _y: i32, _z: i32, _face: BlockFace) -> bool {
        true
    }
}

fn build_case(name: &str) -> Vec<Vertex> {
    let tex = [8, 8, 8, 8, 8, 8];
    let full = FaceParams::FULL;
    match name {
        "tile_block_white" => {
            let mut t = Tesselator::new();
            render_tile_block(&mut t, &full, tex, [1.0, 1.0, 1.0, 1.0])
        }
        "tile_block_half" => {
            let mut t = Tesselator::new();
            render_tile_block(&mut t, &full, tex, [0.5, 0.5, 0.5, 1.0])
        }
        "tile_block_zero" => {
            let mut t = Tesselator::new();
            render_tile_block(&mut t, &full, tex, [0.0, 0.0, 0.0, 1.0])
        }
        "tile_block_channels" => {
            let mut t = Tesselator::new();
            render_tile_block(&mut t, &full, tex, [0.25, 0.5, 0.75, 0.5])
        }
        "render_block_uniform" => {
            let level = TestLevel {
                center: 1.0,
                neighbors: [1.0; 6],
            };
            let mut t = Tesselator::new();
            render_block(&mut t, &level, &full, tex, 0, 0, 0)
        }
        "render_block_gradient" => {
            let level = TestLevel {
                center: 0.5,
                neighbors: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6],
            };
            let mut t = Tesselator::new();
            render_block(&mut t, &level, &full, tex, 0, 0, 0)
        }
        other => panic!("unknown tile_block case: {other}"),
    }
}

#[test]
fn golden_tile_block_matches_cpp() {
    let json = read_golden("render/tile_block.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"case\": "))
        .collect();
    assert!(!lines.is_empty(), "tile_block golden 为空");
    let mut checked = 0usize;
    for line in lines {
        let name = field(line, "case");
        let expect_n = field_usize(line, "n");
        let expect = field(line, "verts");
        let verts = build_case(name);
        assert_eq!(verts.len(), expect_n, "{name}: 顶点数不符");
        let got = verts.iter().map(vbits).collect::<Vec<_>>().join("|");
        assert_eq!(got, expect, "{name}: 顶点位串不一致");
        checked += 1;
    }
    assert_eq!(checked, 6, "tile_block 用例数应为 6");
}
#[test]
fn render_tile_block_restores_offset() {
    let mut t = Tesselator::new();
    let _ = render_tile_block(&mut t, &FaceParams::FULL, [8, 8, 8, 8, 8, 8], [1.0; 4]);
    // 再塞一个四边形：偏移应已复原为 0，否则坐标会被 -0.5 平移。
    t.begin_quads();
    t.vertex_uv(0.0, 0.0, 0.0, 0.0, 0.0);
    t.vertex_uv(1.0, 0.0, 0.0, 0.0, 0.0);
    t.vertex_uv(1.0, 1.0, 0.0, 0.0, 0.0);
    t.vertex_uv(0.0, 1.0, 0.0, 0.0, 0.0);
    let out = t.end();
    assert_eq!((out[0].x, out[0].y), (0.0, 0.0), "offset 未复原");
}
