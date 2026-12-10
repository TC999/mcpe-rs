//! 纹理混合对拍（PORT-CLIENT-111，L0）。
use mc_client::texture_blend::{crisp_blend, dynamic_tex_offset, smooth_blend};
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
fn case_lines<'a>(json: &'a str, case: &str) -> Vec<&'a str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"args\": ") && sfield(l, "case") == case)
        .collect()
}

#[test]
fn golden_texture_blend_matches_cpp() {
    let json = read_golden("client/texture_blend.json");
    let mut checks = 0usize;

    let pairs: [(i32, i32); 4] = [
        (0xFFFF_FFFFu32 as i32, 0),
        (0x8040_2010u32 as i32, 0x4020_1008),
        (0x0012_3456, 0x00ab_cdefu32 as i32),
        (0x7f00_ff00, 0x8100_1122u32 as i32),
    ];

    let gsm = case_lines(&json, "smooth");
    for (i, (c0, c1)) in pairs.iter().enumerate() {
        let got = format!("0x{:08x}", smooth_blend(*c0, *c1) as u32);
        assert_eq!(sfield(gsm[i], "args"), got, "smooth {i}");
        checks += 1;
    }

    let gcr = case_lines(&json, "crisp");
    for (i, (c0, c1)) in pairs.iter().enumerate() {
        let got = format!("0x{:08x}", crisp_blend(*c0, *c1) as u32);
        assert_eq!(sfield(gcr[i], "args"), got, "crisp {i}");
        checks += 1;
    }

    let gdy = case_lines(&json, "dyntex");
    for (i, (idx, sx, sy)) in [(0i32, 0i32, 0i32), (17, 1, 2), (255, 3, 3), (5, 0, 1)]
        .iter()
        .enumerate()
    {
        let (x, y) = dynamic_tex_offset(*idx, *sx, *sy);
        assert_eq!(sfield(gdy[i], "args"), format!("{x}:{y}"), "dyntex {i}");
        checks += 1;
    }

    assert!(checks >= 12, "检查点过少: {checks}");
}
