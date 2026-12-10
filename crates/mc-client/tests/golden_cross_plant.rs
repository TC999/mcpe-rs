//! 十字植物对拍（PORT-CLIENT-081，L0）。
use mc_client::cross_plant::{
    decompose_color, tallgrass_offset, tallgrass_position, tallgrass_seed,
};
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

#[test]
fn golden_cross_plant_matches_cpp() {
    let json = read_golden("client/cross_plant.json");
    let mut checks = 0usize;

    let gc = case_lines(&json, "color");
    for (i, col) in [0x44aa22i32, 0xffffff, 0x001234].iter().enumerate() {
        let (r, g, b) = decompose_color(*col);
        assert_eq!(
            sfield(gc[i], "args"),
            format!("{}:{}:{}", bits(r), bits(g), bits(b)),
            "color {i}"
        );
        checks += 1;
    }

    let gg = case_lines(&json, "grass");
    for (i, (x, y, z)) in [(10i32, 64i32, 10i32), (-5, 3, 7), (0, 3, 4)]
        .iter()
        .enumerate()
    {
        let seed = tallgrass_seed(*x, *y, *z);
        // 直接比较增量（源就是这样算的）；从位置反推会引入浮点误差。
        let (dx, dy, dz) = tallgrass_offset(seed);
        let got = format!("{}:{}:{}:{}", seed, bits(dx), bits(dy), bits(dz));
        assert_eq!(sfield(gg[i], "args"), got, "grass {i}");
        // 同时验证组合位置与增量一致（容差 1e-5）。
        let (px, py, pz) = tallgrass_position(*x, *y, *z);
        assert!((px - (*x as f32 + dx)).abs() < 1e-5);
        assert!((py - (*y as f32 + dy)).abs() < 1e-5);
        assert!((pz - (*z as f32 + dz)).abs() < 1e-5);
        checks += 1;
    }

    assert!(checks >= 5, "检查点过少: {checks}");
}
