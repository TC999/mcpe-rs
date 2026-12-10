//! 渲染统计对拍（PORT-CLIENT-106，L0）。
use mc_client::render_stats::{
    clamp_blue, gather_stats1, gather_stats2, sky_anaglyph, ChunkStats, EntityStats,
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
fn golden_render_stats_matches_cpp() {
    let json = read_golden("client/render_stats.json");
    let mut checks = 0usize;

    let g1 = case_lines(&json, "stats1");
    let cases1 = [
        ChunkStats {
            rendered_chunks: 3,
            total_chunks: 10,
            offscreen_chunks: 5,
            occluded_chunks: 1,
            empty_chunks: 2,
        },
        ChunkStats::default(),
    ];
    for (i, s) in cases1.iter().enumerate() {
        let got = gather_stats1(s).replace('\n', "\\n");
        assert_eq!(sfield(g1[i], "args"), got, "stats1 {i}");
        checks += 1;
    }

    let g2 = case_lines(&json, "stats2");
    let cases2 = [
        EntityStats {
            rendered_entities: 7,
            total_entities: 20,
            culled_entities: 5,
        },
        EntityStats::default(),
    ];
    for (i, s) in cases2.iter().enumerate() {
        assert_eq!(sfield(g2[i], "args"), gather_stats2(s), "stats2 {i}");
        checks += 1;
    }

    let ga = case_lines(&json, "anaglyph");
    let (r, g, b) = sky_anaglyph((0.3, 0.6, 0.9));
    assert_eq!(
        sfield(ga[0], "args"),
        format!("{}:{}:{}", bits(r), bits(g), bits(b)),
        "anaglyph"
    );
    checks += 1;

    let gc = case_lines(&json, "clamp");
    for (i, sb) in [1.5f32, 0.8].iter().enumerate() {
        let (r, g, b) = clamp_blue((0.1, 0.2, *sb));
        assert_eq!(
            sfield(gc[i], "args"),
            format!("{}:{}:{}", bits(r), bits(g), bits(b)),
            "clamp {i}"
        );
        checks += 1;
    }

    assert!(checks >= 7, "检查点过少: {checks}");
}
