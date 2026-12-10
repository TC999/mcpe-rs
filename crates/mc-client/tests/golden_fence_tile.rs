//! 栅栏对拍（PORT-CLIENT-087，L0）。
use mc_client::fence_tile::{connects_to, fence_aabb, fence_shape, FenceLinks, NeighborTile};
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
fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}
fn hex6(t: (f32, f32, f32, f32, f32, f32)) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        bits(t.0),
        bits(t.1),
        bits(t.2),
        bits(t.3),
        bits(t.4),
        bits(t.5)
    )
}

#[test]
fn golden_fence_tile_matches_cpp() {
    let json = read_golden("client/fence_tile.json");
    let mut checks = 0usize;

    let gc = case_lines(&json, "conn");
    let cases = [
        NeighborTile {
            tile_id: 85,
            solid_blocking: false,
            cube_shaped: false,
            vegetable: false,
        },
        NeighborTile {
            tile_id: 107,
            solid_blocking: false,
            cube_shaped: false,
            vegetable: false,
        },
        NeighborTile {
            tile_id: 1,
            solid_blocking: true,
            cube_shaped: true,
            vegetable: false,
        },
        NeighborTile {
            tile_id: 1,
            solid_blocking: true,
            cube_shaped: true,
            vegetable: true,
        },
        NeighborTile::air(),
        NeighborTile {
            tile_id: 1,
            solid_blocking: true,
            cube_shaped: false,
            vegetable: false,
        },
    ];
    for (i, n) in cases.iter().enumerate() {
        assert_eq!(
            sfield(gc[i], "args"),
            (connects_to(85, 107, n) as i32).to_string(),
            "conn {i}"
        );
        checks += 1;
    }

    let gs = case_lines(&json, "shape");
    let ga = case_lines(&json, "aabb");
    let links = [
        FenceLinks {
            north: true,
            south: true,
            west: true,
            east: true,
        },
        FenceLinks {
            north: false,
            south: false,
            west: false,
            east: false,
        },
        FenceLinks {
            north: true,
            south: false,
            west: false,
            east: false,
        },
    ];
    for (i, l) in links.iter().enumerate() {
        assert_eq!(sfield(gs[i], "args"), hex6(fence_shape(l)), "shape {i}");
        assert_eq!(sfield(ga[i], "args"), hex6(fence_aabb(l)), "aabb {i}");
        checks += 2;
    }

    assert!(checks >= 12, "检查点过少: {checks}");
}
