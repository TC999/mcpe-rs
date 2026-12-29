//! HUD 图标纹理对拍（PORT-CLIENT-121，L0）。
//!
//! golden 由 C++ 参考实现生成（golden_gen.cpp 的 make_hud_icon_cases()），
//! 覆盖 Gui.cpp:567-614（生命/气泡）、:686-693（消息透明度）、
//! :509/:594-600/:720-733（准星/生命图标/快捷栏 blit）的 UV 与顶点。

use mc_client::hud_render::{bubble_counts, hearts_blink, message_alpha};
use mc_client::textures::blit_uv;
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

/// 源 `GuiComponent::blit`（GuiComponent.cpp:27-54）。
#[allow(clippy::too_many_arguments)]
fn blit(x: f32, y: f32, sx: i32, sy: i32, w: f32, h: f32, sw: i32, sh: i32) -> Vec<Vertex> {
    blit_colored(x, y, sx, sy, w, h, sw, sh, 0xffff_ffff)
}

/// 带 ABGR 颜色的 `blit`（源依赖当前 glColor 状态）。
#[allow(clippy::too_many_arguments)]
fn blit_colored(
    x: f32,
    y: f32,
    sx: i32,
    sy: i32,
    w: f32,
    h: f32,
    sw: i32,
    sh: i32,
    color: u32,
) -> Vec<Vertex> {
    let sw = if sw == 0 { w as i32 } else { sw };
    let sh = if sh == 0 { h as i32 } else { sh };
    let uv = blit_uv(sx, sy, sw, sh);
    let mut t = Tesselator::new();
    t.begin_quads();
    t.color_abgr(color);
    // 源 Gui::blitOffset = -90（Gui.cpp:72）
    t.vertex_uv(x, y + h, -90.0, uv[0], uv[3]);
    t.vertex_uv(x + w, y + h, -90.0, uv[2], uv[3]);
    t.vertex_uv(x + w, y, -90.0, uv[2], uv[1]);
    t.vertex_uv(x, y, -90.0, uv[0], uv[1]);
    t.end()
}

fn check_verts(json: &str, case: &str, verts: &[Vertex], checks: &mut usize) {
    let g = case_lines(json, case);
    assert_eq!(verts.len(), g.len(), "case {case}: 顶点数");
    for (i, v) in verts.iter().enumerate() {
        assert_eq!(sfield(g[i], "args"), vbits(v), "case {case} #{i}");
        *checks += 1;
    }
}

#[test]
fn golden_hud_icon_states_match_cpp() {
    let json = read_golden("client/hud_icon.json");
    let mut checks = 0usize;

    for (i, t) in [0, 1, 5, 9, 10, 12, 15, 18].iter().enumerate() {
        let got = if hearts_blink(*t) { "1" } else { "0" };
        let g = case_lines(&json, "blink");
        assert_eq!(sfield(g[i], "args"), got, "blink {i} (t={t})");
        checks += 1;
    }

    let total = mc_world::entity::TOTAL_AIR_SUPPLY;
    assert_eq!(total, 300, "源 Entity::TOTAL_AIR_SUPPLY = 15 * 20");
    for (i, air) in [300, 200, 100, 20, 2, 0].iter().enumerate() {
        let (full, half) = bubble_counts(*air, total);
        let got = format!("{full}:{half}");
        let g = case_lines(&json, "bubbles");
        assert_eq!(sfield(g[i], "args"), got, "bubbles {i} (air={air})");
        checks += 1;
    }

    for (i, ticks) in [0, 50, 100, 150, 180, 190, 200].iter().enumerate() {
        let g = case_lines(&json, "msg_alpha");
        assert_eq!(
            sfield(g[i], "args"),
            message_alpha(*ticks).to_string(),
            "msg_alpha {i}"
        );
        checks += 1;
    }

    assert!(checks >= 20, "检查点过少: {checks}");
}

#[test]
fn golden_hud_icon_vertices_match_cpp() {
    let json = read_golden("client/hud_icon.json");
    let mut checks = 0usize;
    // 640x480 经 InvGuiScale=1/3 后的屏幕尺寸
    let sw = 213i32;
    let sh = 160i32;
    let num_slots = 9i32;
    let x_base = sw / 2 - num_slots * 10;
    let y_base = sh - 22;
    let slots_width = 20 * num_slots;

    check_verts(
        &json,
        "hotbar_left",
        &blit_colored(
            x_base as f32,
            y_base as f32,
            0,
            0,
            slots_width as f32,
            22.0,
            slots_width,
            22,
            0x80ff_ffff,
        ),
        &mut checks,
    );
    check_verts(
        &json,
        "hotbar_right",
        &blit_colored(
            (x_base + slots_width) as f32,
            y_base as f32,
            180,
            0,
            2.0,
            22.0,
            2,
            22,
            0x80ff_ffff,
        ),
        &mut checks,
    );
    let selected = 4;
    check_verts(
        &json,
        "selection_box",
        &blit_colored(
            (x_base - 1 + 20 * selected) as f32,
            (y_base - 1) as f32,
            0,
            22,
            24.0,
            22.0,
            24,
            22,
            0x80ff_ffff,
        ),
        &mut checks,
    );

    for (i, x) in [2i32, 2 + 3 * 8, 2 + 9 * 8].iter().enumerate() {
        let verts = blit(*x as f32, 2.0, 16 + 4 * 9, 0, 9.0, 9.0, 9, 9);
        check_verts(&json, &format!("heart_{i}"), &verts, &mut checks);
    }

    // 源 Gui.cpp:509 用整数除法
    let crosshair = blit(
        (sw / 2 - 8) as f32,
        (sh / 2 - 8) as f32,
        0,
        0,
        16.0,
        16.0,
        16,
        16,
    );
    check_verts(&json, "crosshair", &crosshair, &mut checks);

    assert!(checks >= 40, "检查点过少: {checks}");
}
