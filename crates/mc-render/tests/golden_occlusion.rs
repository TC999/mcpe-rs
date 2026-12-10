//! 遮挡查询对拍（PORT-RENDER-016，L0）。
//!
//! golden 由 C++ 参考实现生成（\`golden_gen.cpp\` 的 \`make_occlusion_cases()\`，
//! 复刻 LevelRenderer.cpp:311-417 / :537-580）。5 帧共享同一份区块状态，逐帧比对
//! 统计量、批次、查询事件与区块状态。

use mc_render::occlusion::{render_frame, FrameParams, OqChunk};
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
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {}", &line[..line.len().min(160)]))
        + pat.len();
    let rest = &line[start..];
    let end = rest.find('"').expect("字段无终止引号");
    &rest[..end]
}

fn ifield(line: &str, key: &str) -> i32 {
    let pat = format!("\"{key}\": ");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {}", &line[..line.len().min(160)]))
        + pat.len();
    let rest = &line[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim().parse().expect("字段不是整数")
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

/// 与 C++ 生成器一致的初始区块表。
fn init_chunks() -> Vec<OqChunk> {
    (0..40)
        .map(|i: i32| OqChunk {
            x: (i % 5) * 16,
            y: ((i / 5) % 4) * 16,
            z: (i % 3) * 16,
            empty: [i % 7 == 0, (i + 1) % 7 == 0, (i + 2) % 7 == 0],
            is_empty: i % 11 == 0,
            visible: i % 5 != 1,
            occlusion_visible: i % 2 == 0,
            occlusion_querying: i % 6 == 0,
            distance_sqr: (i * i * 64) as f32,
        })
        .collect()
}

/// (occlusion_check, anaglyph3d, layer, ticks, px, py, pz)
const FRAMES: [(bool, bool, usize, i32, f32, f32, f32); 5] = [
    (true, false, 0, 0, 0.5, 64.25, -3.75),
    (true, false, 0, 1, 1.5, 64.25, -3.75),
    (true, true, 0, 2, 2.5, 64.25, -3.75),
    (false, false, 0, 3, 3.5, 64.25, -3.75),
    (true, false, 1, 4, 4.5, 64.25, -3.75),
];

#[test]
fn golden_occlusion_matches_cpp() {
    let json = read_golden("render/occlusion.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with('{'))
        .collect();
    assert!(!lines.is_empty(), "occlusion golden 为空");

    let mut chunks = init_chunks();
    let mut checks = 0usize;

    for (frame, f) in FRAMES.iter().enumerate() {
        let p = FrameParams {
            occlusion_check: f.0,
            anaglyph3d: f.1,
            layer: f.2,
            ticks: f.3,
            player_render: [f.4, f.5, f.6],
        };
        let trace = render_frame(&mut chunks, &p);

        // 1) totals
        let totals: Vec<&&str> = lines
            .iter()
            .filter(|l| {
                sfield_opt(l, "kind") == Some("totals")
                    && ifield_opt(l, "frame") == Some(frame as i32)
            })
            .collect();
        assert_eq!(totals.len(), 1, "frame {frame}: totals 条数");
        let t = totals[0];
        assert_eq!(ifield(t, "count"), trace.count, "frame {frame}: count");
        assert_eq!(
            ifield(t, "total"),
            trace.counters.total,
            "frame {frame}: total"
        );
        assert_eq!(
            ifield(t, "empty"),
            trace.counters.empty,
            "frame {frame}: empty"
        );
        assert_eq!(
            ifield(t, "offscreen"),
            trace.counters.offscreen,
            "frame {frame}: offscreen"
        );
        assert_eq!(
            ifield(t, "occluded"),
            trace.counters.occluded,
            "frame {frame}: occluded"
        );
        assert_eq!(
            ifield(t, "rendered"),
            trace.counters.rendered,
            "frame {frame}: rendered"
        );
        checks += 1;

        // 2) batches
        let gb: Vec<&&str> = lines
            .iter()
            .filter(|l| {
                sfield_opt(l, "kind") == Some("batch")
                    && ifield_opt(l, "frame") == Some(frame as i32)
            })
            .collect();
        assert_eq!(gb.len(), trace.batches.len(), "frame {frame}: 批次数");
        for (k, b) in trace.batches.iter().enumerate() {
            let g = gb[k];
            assert_eq!(
                ifield(g, "from"),
                b.from as i32,
                "frame {frame} batch {k}: from"
            );
            assert_eq!(ifield(g, "to"), b.to as i32, "frame {frame} batch {k}: to");
            assert_eq!(
                ifield(g, "count"),
                b.count,
                "frame {frame} batch {k}: count"
            );
            let joined = b
                .rendered
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",");
            assert_eq!(
                sfield(g, "rendered"),
                joined,
                "frame {frame} batch {k}: rendered"
            );
            checks += 1;
        }

        // 3) 查询事件
        let ge: Vec<&&str> = lines
            .iter()
            .filter(|l| {
                sfield_opt(l, "kind") == Some("event")
                    && ifield_opt(l, "frame") == Some(frame as i32)
            })
            .collect();
        assert_eq!(ge.len(), trace.events.len(), "frame {frame}: 事件数");
        for (k, e) in trace.events.iter().enumerate() {
            let g = ge[k];
            assert_eq!(ifield(g, "i"), e.index as i32, "frame {frame} event {k}: i");
            assert_eq!(sfield(g, "dx"), bits(e.dx), "frame {frame} event {k}: dx");
            assert_eq!(sfield(g, "dy"), bits(e.dy), "frame {frame} event {k}: dy");
            assert_eq!(sfield(g, "dz"), bits(e.dz), "frame {frame} event {k}: dz");
            assert_eq!(
                ifield(g, "applied"),
                e.applied as i32,
                "frame {frame} event {k}: applied"
            );
            checks += 1;
        }

        // 4) 帧后区块状态
        let gc: Vec<&&str> = lines
            .iter()
            .filter(|l| {
                sfield_opt(l, "kind") == Some("chunk")
                    && ifield_opt(l, "frame") == Some(frame as i32)
            })
            .collect();
        assert_eq!(gc.len(), chunks.len(), "frame {frame}: 区块状态条数");
        for (i, c) in chunks.iter().enumerate() {
            let g = gc[i];
            assert_eq!(ifield(g, "i"), i as i32, "frame {frame} chunk {i}: i");
            assert_eq!(
                ifield(g, "visible"),
                c.visible as i32,
                "frame {frame} chunk {i}: visible"
            );
            assert_eq!(
                ifield(g, "occlVis"),
                c.occlusion_visible as i32,
                "frame {frame} chunk {i}: occlVis"
            );
            assert_eq!(
                ifield(g, "querying"),
                c.occlusion_querying as i32,
                "frame {frame} chunk {i}: querying"
            );
            checks += 1;
        }
    }

    assert!(checks > 200, "对拍检查点过少: {checks}");
}

#[test]
fn disabled_query_still_counts() {
    // occlusion_check=false：走单批 else 分支，统计仍按 layer==0 累计。
    let mut chunks = init_chunks();
    let p = FrameParams {
        occlusion_check: false,
        ..FrameParams::default()
    };
    let trace = render_frame(&mut chunks, &p);
    assert_eq!(trace.batches.len(), 1);
    assert_eq!(trace.batches[0].from, 0);
    assert_eq!(trace.batches[0].to, chunks.len());
    assert_eq!(trace.counters.total, 40);
    assert_eq!(
        trace.counters.empty
            + trace.counters.offscreen
            + trace.counters.occluded
            + trace.counters.rendered,
        40
    );
    assert!(trace.events.is_empty(), "关闭查询不应发事件");
}

fn sfield_opt<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn ifield_opt(line: &str, key: &str) -> Option<i32> {
    let pat = format!("\"{key}\": ");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim().parse().ok()
}
