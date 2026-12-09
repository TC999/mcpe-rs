//! 视锥剔除对拍（PORT-RENDER-012，L0）。

use mc_render::frustum::{distance_chunk_sort, distance_sort_key, Frustum};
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

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\": ");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest
        .find([',', '}'])
        .unwrap_or_else(|| panic!("字段 {key} 无终止符: {line}"));
    rest[..end].trim().trim_matches('"')
}

#[allow(dead_code)]
fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

/// proj/modl 场景表（与 C++ cases 一致）。
fn pm_case(name: &str) -> ([f32; 16], [f32; 16]) {
    match name {
        "identity" => (
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        ),
        "ortho" => (
            [
                2.0 / 8.0,
                0.0,
                0.0,
                0.0,
                0.0,
                2.0 / 6.0,
                0.0,
                0.0,
                0.0,
                0.0,
                -2.0 / 18.0,
                0.0,
                0.0,
                0.0,
                -1.0,
                1.0,
            ],
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -4.0, -3.0, -9.0, 1.0,
            ],
        ),
        "translated" => (
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
            [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -2.0, -3.0, -5.0, 1.0,
            ],
        ),
        other => panic!("未知 pm: {other}"),
    }
}

fn query_case(qi: i32) -> (f32, f32, f32, f32, f32, f32, f32, f32, f32, f32) {
    match qi {
        0 => (0.0, 0.0, 0.0, 1.0, -1.0, -1.0, -1.0, 1.0, 1.0, 1.0),
        1 => (10.0, 10.0, 10.0, 2.0, 9.0, 9.0, 9.0, 11.0, 11.0, 11.0),
        2 => (-10.0, -5.0, -3.0, 1.0, -11.0, -6.0, -4.0, -9.0, -4.0, -2.0),
        3 => (100.0, 0.0, 0.0, 1.0, 99.0, -1.0, -1.0, 101.0, 1.0, 1.0),
        other => panic!("未知 qi: {other}"),
    }
}

#[test]
fn golden_frustum_matches_cpp() {
    mc_core::mth::init_mth();
    let json = read_golden("render/frustum.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"comp\": ") || l.starts_with("{\"cube\": "))
        .collect();
    assert!(!lines.is_empty(), "frustum golden 为空");

    // plane 行计数；query 行做逐位判定
    let mut plane_checked = 0usize;
    let mut query_checked = 0usize;

    for line in lines {
        let kind = field(line, "kind");
        match kind {
            "frustum_plane" => {
                plane_checked += 1;
            }
            "frustum_query" => {
                // query 前 24 个分量已就位（顺序：每场景 24 plane + 4 query）
                // 场景推进：qi=0 时是新一组。用 frustum calculate 校验
                // （planes 已在 plane 行填好——但场景归属需按 qi==0 判定）
                let qi = field_i32(line, "qi");
                let pm = field(line, "pm");
                let want_cube = field_i32(line, "cube") == 1;
                let want_cube_full = field_i32(line, "cube_full") == 1;
                let want_point = field_i32(line, "point") == 1;
                let want_sphere = field_i32(line, "sphere") == 1;

                // pm 名已给出——直接用 golden 的 pm 重建 frustum
                let (proj, modl) = pm_case(pm);
                let fr = Frustum::calculate(&proj, &modl);
                let _ = qi;

                let (qx, qy, qz, qr, x0, y0, z0, x1, y1, z1) = query_case(field_i32(line, "qi"));

                assert_eq!(fr.point_in(qx, qy, qz), want_point, "point [{pm}] 不匹配",);
                assert_eq!(
                    fr.sphere_in(qx, qy, qz, qr),
                    want_sphere,
                    "sphere [{pm}] 不匹配",
                );
                assert_eq!(
                    fr.cube_in(x0, y0, z0, x1, y1, z1),
                    want_cube,
                    "cube [{pm}] 不匹配",
                );
                assert_eq!(
                    fr.cube_fully_in(x0, y0, z0, x1, y1, z1),
                    want_cube_full,
                    "cube_full [{pm}] 不匹配",
                );
                query_checked += 1;
            }
            other => panic!("未知 kind: {other}"),
        }
    }

    assert!(plane_checked >= 72, "平面分量偏少: {plane_checked}");
    assert!(query_checked >= 12, "判定用例偏少: {query_checked}");

    // 平面分量逐位：用每场景首 query 行的 pm 重建后比对需要重排序——
    // 改为独立逐场景校验（下面的专用测试）
}

/// 平面分量逐位对拍（按场景分组，独立于 query 流）。
#[test]
fn golden_frustum_planes_bit_exact() {
    mc_core::mth::init_mth();
    let json = read_golden("render/frustum.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"comp\": "))
        .collect();
    assert!(!lines.is_empty(), "frustum plane golden 为空");

    // 行序：每 24 行一场景（plane 0..6 × row 0..4）
    let names = ["identity", "ortho", "translated"];
    let mut checked = 0usize;
    for (scene, chunk) in lines.chunks(24).enumerate() {
        let pm = names.get(scene).unwrap_or(&"unknown");
        let (proj, modl) = pm_case(pm);
        let fr = Frustum::calculate(&proj, &modl);
        for line in chunk.iter() {
            let plane = field_i32(line, "plane");
            let row = field_i32(line, "row");
            let want = f32::from_bits(
                u32::from_str_radix(field(line, "comp"), 16)
                    .unwrap_or_else(|e| panic!("comp 不是 hex: {e}")),
            );
            let got = fr.planes[plane as usize][row as usize];
            assert_eq!(
                got.to_bits(),
                want.to_bits(),
                "平面分量 [{pm}][{plane}][{row}] 不匹配",
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 72, "平面分量应 3 场景 × 24");
}

/// 排序键：×10 加权与 y 阈值。
#[test]
fn distance_sort_key_weighting() {
    // 近处不加权
    let d = 100.0f32;
    assert_eq!(
        distance_sort_key(d, 0.0),
        100.0,
        "y<64 且 d<1024 → 不加权？d=100<1024 → 不加权"
    );
    // 远处（d > 1024）y < 64 → ×10
    let d = 2000.0f32;
    assert_eq!(distance_sort_key(d, 0.0), 20000.0, "远处 y<64 应 ×10");
    // 远处 y >= 64 → 不加权
    assert_eq!(distance_sort_key(d, 64.0), 2000.0, "y=64 不加权");
    assert_eq!(distance_sort_key(d, 100.0), 2000.0, "y=100 不加权");
}

/// 排序顺序：近→远，加权项沉底。
#[test]
fn distance_chunk_sort_order() {
    let chunks = vec![
        (0, 0, 0),    // 中心附近
        (10, 0, 10),  // 远（y<64 → 加权）
        (1, 0, 1),    // 近
        (10, 64, 10), // 远（y=64 → 不加权）
    ];
    let order = distance_chunk_sort(&chunks, (8.0, 8.0, 8.0));
    // 近的 (0,0,0)、(1,0,1) 在前；远的两个加权/不加权按键排序
    assert_eq!(order[0], 0, "最近的先");
    assert_eq!(order[1], 2, "次近的次之");
    // chunk1=(10,0,10) 中心 (18,8,8+10)：d=200（未超 1024 不加权）
    // chunk3=(10,64,10) 中心 (18,72,18)：d=4296
    assert_eq!(order[2], 1, "d=200 先于 d=4296");
    assert_eq!(order[3], 3, "d=4296 最后");
}
