//! 告示牌渲染对拍（PORT-CLIENT-109，L0）。
use mc_client::sign_render::{
    sign_line_offsets, sign_line_text, sign_standing_rotation, sign_standing_transform,
    sign_text_layer, sign_wall_rotation, sign_wall_transform,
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
fn golden_sign_render_matches_cpp() {
    let json = read_golden("client/sign_render.json");
    let mut checks = 0usize;

    let gsr = case_lines(&json, "standrot");
    for (i, d) in [0i32, 4, 8, 15].iter().enumerate() {
        assert_eq!(
            sfield(gsr[i], "args"),
            bits(sign_standing_rotation(*d)),
            "standrot {i}"
        );
        checks += 1;
    }

    let gsx = case_lines(&json, "standxf");
    let ((tx, ty, tz), rot) = sign_standing_transform(5.0, 60.0, 7.0, 4);
    assert_eq!(
        sfield(gsx[0], "args"),
        format!("{}:{}:{}:{}", bits(tx), bits(ty), bits(tz), bits(rot)),
        "standxf"
    );
    checks += 1;

    let gwr = case_lines(&json, "wallrot");
    for (i, f) in [2i32, 4, 5, 3].iter().enumerate() {
        assert_eq!(
            sfield(gwr[i], "args"),
            bits(sign_wall_rotation(*f)),
            "wallrot {i}"
        );
        checks += 1;
    }

    let gwx = case_lines(&json, "wallxf");
    let ((wx, wy, wz), wrot, (ex, ey, ez)) = sign_wall_transform(5.0, 60.0, 7.0, 2);
    assert_eq!(
        sfield(gwx[0], "args"),
        format!(
            "{}:{}:{}:{}|{}:{}:{}",
            bits(wx),
            bits(wy),
            bits(wz),
            bits(wrot),
            bits(ex),
            bits(ey),
            bits(ez)
        ),
        "wallxf"
    );
    checks += 1;

    let gtl = case_lines(&json, "textlayer");
    let (s, (sx, sy, sz)) = sign_text_layer();
    assert_eq!(
        sfield(gtl[0], "args"),
        format!("{}|{}:{}:{}", bits(s), bits(sx), bits(sy), bits(sz)),
        "textlayer"
    );
    checks += 1;

    let gln = case_lines(&json, "lines");
    let offsets = sign_line_offsets();
    assert_eq!(
        sfield(gln[0], "args"),
        offsets
            .iter()
            .map(|v| bits(*v))
            .collect::<Vec<_>>()
            .join(":"),
        "lines"
    );
    checks += 1;

    // 文字包装
    assert_eq!(sign_line_text("hi", true), "> hi <");
    assert_eq!(sign_line_text("hi", false), "hi");
    checks += 2;

    assert!(checks >= 14, "检查点过少: {checks}");
}
