//! AABB / Vec3 / HitResult golden 对拍（PORT-WORLD-016，L0 逐位）。
//!
//! 与其它对拍不同：`tests/golden/aabb/*.json` 由 `golden_gen.cpp`
//! **直接 #include 真实源码**（`world/phys/AABB.h` 等）生成，不是逐行复刻。
//! 因此本测试用 `f32::to_bits` 做逐位比较（能发现 -0.0 与 +0.0 的差异）。

use mc_world::phys::{HitResultType, Vec3, AABB};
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

/// 把 golden 里的 "a:b:c" 位串解析成三个 f32。
fn parse_bits3(s: &str) -> Vec3 {
    let parts: Vec<&str> = s.split(':').collect();
    assert_eq!(parts.len(), 3, "位串应有三段: {s}");
    Vec3::new(
        f32::from_bits(u32::from_str_radix(parts[0], 16).expect("hex")),
        f32::from_bits(u32::from_str_radix(parts[1], 16).expect("hex")),
        f32::from_bits(u32::from_str_radix(parts[2], 16).expect("hex")),
    )
}

fn parse_bits1(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).expect("hex"))
}

fn parse_box(s: &str) -> AABB {
    let parts: Vec<&str> = s.split(':').collect();
    assert_eq!(parts.len(), 6, "包围盒应有六段: {s}");
    let v: Vec<f32> = parts
        .iter()
        .map(|p| f32::from_bits(u32::from_str_radix(p, 16).expect("hex")))
        .collect();
    AABB::new(v[0], v[1], v[2], v[3], v[4], v[5])
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn box_bits(b: &AABB) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        bits(b.x0),
        bits(b.y0),
        bits(b.z0),
        bits(b.x1),
        bits(b.y1),
        bits(b.z1)
    )
}

fn vec_bits(v: &Vec3) -> String {
    format!("{}:{}:{}", bits(v.x), bits(v.y), bits(v.z))
}

/// 极简 JSON 行解析：取 `"key": ` 之后到分隔符的值（去引号）。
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

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

/// `"clipx": [1, "bits"]` → (bool, Vec3)
fn field_clip(line: &str, key: &str) -> (bool, Vec3) {
    let pat = format!("\"{key}\": [");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("缺少字段 {key}: {line}"))
        + pat.len();
    let rest = &line[start..];
    let end = rest.find(']').expect("clip 数组未闭合");
    let inner = &rest[..end];
    let (ok, bits) = inner.split_once(", ").expect("clip 数组应有两项");
    (ok.trim() == "1", parse_bits3(bits.trim().trim_matches('"')))
}

fn iter_case_lines(json: &str) -> Vec<&str> {
    json.lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with('{') && l.ends_with('}') && l.contains("\": "))
        .collect()
}

#[test]
fn golden_aabb_predicates_match_cpp() {
    let json = read_golden("aabb/cases.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"a\": "))
        .collect();
    assert!(!lines.is_empty(), "golden 为空");

    let mut checked = 0;
    for line in lines {
        let a = parse_box(field(line, "a"));
        let c = parse_box(field(line, "c"));

        assert_eq!(
            i32::from(a.intersects(&c)),
            field_i32(line, "inter"),
            "intersects: {line}"
        );
        assert_eq!(
            i32::from(a.intersects_inner(&c)),
            field_i32(line, "inner"),
            "intersects_inner: {line}"
        );
        assert_eq!(
            i32::from(a.intersects_bounds(c.x0, c.y0, c.z0, c.x1, c.y1, c.z1)),
            field_i32(line, "inter_bounds"),
            "intersects(6): {line}"
        );
        assert_eq!(
            i32::from(a.contains(&Vec3::new(c.x0, c.y0, c.z0))),
            field_i32(line, "contains"),
            "contains: {line}"
        );
        assert_eq!(bits(a.get_size()), field(line, "get_size"), "get_size");
        checked += 1;
    }
    assert!(checked >= 64, "用例太少: {checked}");
}

#[test]
fn golden_aabb_ops_match_cpp() {
    let json = read_golden("aabb/cases.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"clone_move\": "))
        .collect();
    assert!(!lines.is_empty(), "golden 为空");

    for line in lines {
        let src = parse_box(field(line, "src"));
        // 位移直接读 golden（不能从 clone_move 反推：f32 相减不精确）
        let xa = parse_bits1(field(line, "xa"));
        let ya = parse_bits1(field(line, "ya"));
        let za = parse_bits1(field(line, "za"));

        assert_eq!(
            box_bits(&src.clone_move(xa, ya, za)),
            field(line, "clone_move"),
            "clone_move"
        );
        assert_eq!(
            box_bits(&src.expand(xa, ya, za)),
            field(line, "expand"),
            "expand"
        );
        assert_eq!(box_bits(&src.grow(xa, ya, za)), field(line, "grow"), "grow");
        assert_eq!(
            box_bits(&src.shrink(xa, ya, za)),
            field(line, "shrink"),
            "shrink"
        );
    }
}

#[test]
fn golden_aabb_collide_match_cpp() {
    let json = read_golden("aabb/collide.json");
    // 只取夹取用例（含 "xa" 字段），clip 专项用例另测
    let lines: Vec<&str> = iter_case_lines(&json)
        .into_iter()
        .filter(|l| l.contains("\"xa\": "))
        .collect();
    assert!(!lines.is_empty(), "golden 为空");

    for line in lines {
        let a = parse_box(field(line, "a"));
        let c = parse_box(field(line, "c"));
        let xa = parse_bits1(field(line, "xa"));
        let ya = parse_bits1(field(line, "ya"));
        let za = parse_bits1(field(line, "za"));

        assert_eq!(
            bits(a.clip_x_collide(&c, xa)),
            field(line, "x"),
            "clipXCollide: {line}"
        );
        assert_eq!(
            bits(a.clip_y_collide(&c, ya)),
            field(line, "y"),
            "clipYCollide: {line}"
        );
        assert_eq!(
            bits(a.clip_z_collide(&c, za)),
            field(line, "z"),
            "clipZCollide: {line}"
        );
    }
}

#[test]
fn golden_vec3_matches_cpp() {
    let json = read_golden("aabb/vec3.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"a\": "))
        .collect();
    assert!(!lines.is_empty(), "golden 为空");

    for line in lines {
        let a = parse_bits3(field(line, "a"));
        let b = parse_bits3(field(line, "b"));

        assert_eq!(vec_bits(&a.add(0.5, -0.5, 1.5)), field(line, "add"), "add");
        assert_eq!(vec_bits(&a.sub(0.5, -0.5, 1.5)), field(line, "sub"), "sub");
        assert_eq!(vec_bits(&a.negated()), field(line, "neg"), "negated");
        assert_eq!(vec_bits(&a.normalized()), field(line, "norm"), "normalized");
        assert_eq!(vec_bits(&a.cross(&b)), field(line, "cross"), "cross");
        assert_eq!(bits(a.dot(&b)), field(line, "dot"), "dot");
        assert_eq!(bits(a.length()), field(line, "len"), "length");
        assert_eq!(bits(a.distance_to(&b)), field(line, "dist"), "distanceTo");
        assert_eq!(vec_bits(&a.lerp(&b, 0.25)), field(line, "lerp"), "lerp");

        let mut xr = a;
        xr.x_rot(0.7);
        assert_eq!(vec_bits(&xr), field(line, "xrot"), "xRot");
        let mut yr = a;
        yr.y_rot(1.3);
        assert_eq!(vec_bits(&yr), field(line, "yrot"), "yRot");
        let mut zr = a;
        zr.z_rot(2.1);
        assert_eq!(vec_bits(&zr), field(line, "zrot"), "zRot");
        assert_eq!(
            vec_bits(&Vec3::from_polar_xy(0.9, 2.5)),
            field(line, "polar"),
            "fromPolarXY"
        );

        let (okx, px) = field_clip(line, "clipx");
        let mut res = Vec3::default();
        let got = a.clip_x(&b, 0.5, &mut res);
        assert_eq!(got, okx, "clipX 返回值");
        if got {
            assert_eq!(vec_bits(&res), vec_bits(&px), "clipX 结果");
        }

        let (oky, py) = field_clip(line, "clipy");
        let got = a.clip_y(&b, 0.5, &mut res);
        assert_eq!(got, oky, "clipY 返回值");
        if got {
            assert_eq!(vec_bits(&res), vec_bits(&py), "clipY 结果");
        }

        let (okz, pz) = field_clip(line, "clipz");
        let got = a.clip_z(&b, 0.5, &mut res);
        assert_eq!(got, okz, "clipZ 返回值");
        if got {
            assert_eq!(vec_bits(&res), vec_bits(&pz), "clipZ 结果");
        }
    }
}

/// 边界语义自检：相接时 `intersects` 为假、`intersects_inner` 为真。
#[test]
fn touching_boxes_distinguish_intersects_variants() {
    let a = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let touching = AABB::new(1.0, 0.0, 0.0, 2.0, 1.0, 1.0);
    assert!(!a.intersects(&touching), "相接应算不相交");
    assert!(a.intersects_inner(&touching), "相接应算相交（inner）");

    let overlapping = AABB::new(0.5, 0.5, 0.5, 2.0, 2.0, 2.0);
    assert!(a.intersects(&overlapping));
    assert!(a.intersects_inner(&overlapping));
}

/// `contains` 的边界点不算在内部。
#[test]
fn contains_excludes_boundary() {
    let a = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    assert!(!a.contains(&Vec3::new(0.0, 0.5, 0.5)), "x0 边界不算内部");
    assert!(!a.contains(&Vec3::new(1.0, 0.5, 0.5)), "x1 边界不算内部");
    assert!(a.contains(&Vec3::new(0.5, 0.5, 0.5)), "内部点应命中");
}

/// `AABB::clip` 的面对号编码与未命中路径。
#[test]
fn clip_reports_face_codes() {
    let box_ = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);

    // 从 -x 方向射入 → 命中 x0 面（face=4）
    let hit = box_.clip(&Vec3::new(-1.0, 0.5, 0.5), &Vec3::new(2.0, 0.5, 0.5));
    assert!(hit.is_hit());
    assert_eq!(hit.kind, HitResultType::Tile);
    assert_eq!(hit.f, 4, "x0 面应编码为 4");

    // 从 +x 方向射入 → 命中 x1 面（face=5）
    let hit = box_.clip(&Vec3::new(2.0, 0.5, 0.5), &Vec3::new(-1.0, 0.5, 0.5));
    assert_eq!(hit.f, 5, "x1 面应编码为 5");

    // 从 -y 方向射入 → 命中 y0 面（face=0）
    let hit = box_.clip(&Vec3::new(0.5, -1.0, 0.5), &Vec3::new(0.5, 2.0, 0.5));
    assert_eq!(hit.f, 0, "y0 面应编码为 0");

    // 从 -z 方向射入 → 命中 z0 面（face=2）
    let hit = box_.clip(&Vec3::new(0.5, 0.5, -1.0), &Vec3::new(0.5, 0.5, 2.0));
    assert_eq!(hit.f, 2, "z0 面应编码为 2");

    // 完全在盒外且不相交 → NO_HIT
    let hit = box_.clip(&Vec3::new(5.0, 5.0, 5.0), &Vec3::new(6.0, 6.0, 6.0));
    assert!(!hit.is_hit(), "不相交应返回 NO_HIT");
}

/// `Vec3` 构造器把 -0.0 归一化为 +0.0，但 `set` 不归一化。
#[test]
fn vec3_constructor_normalizes_negative_zero() {
    let v = Vec3::new(-0.0, -0.0, -0.0);
    assert_eq!(bits(v.x), "00000000", "-0.0 应被归一化为 +0.0");
    assert_eq!(bits(v.y), "00000000");
    assert_eq!(bits(v.z), "00000000");

    let mut w = Vec3::default();
    w.set(-0.0, -0.0, -0.0);
    assert_eq!(bits(w.x), "80000000", "set 不应归一化 -0.0");
    assert_eq!(bits(w.y), "80000000");
    assert_eq!(bits(w.z), "80000000");
}

/// `expand` 对零位移不扩张（源的两个 if 都不走）。
#[test]
fn expand_with_zero_does_not_change() {
    let a = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    assert_eq!(a.expand(0.0, 0.0, 0.0), a, "零位移不应改变包围盒");
    let e = a.expand(2.0, 0.0, -3.0);
    assert_eq!(e.x1, 3.0, "正 x 位移只扩 x1");
    assert_eq!(e.x0, 0.0, "正 x 位移不动 x0");
    assert_eq!(e.z0, -3.0, "负 z 位移只扩 z0");
    assert_eq!(e.z1, 1.0, "负 z 位移不动 z1");
}

/// `AABB::clip` 的专项对拍：覆盖 contains_x/y/z 校验失败与多面等距。
#[test]
fn golden_aabb_clip_match_cpp() {
    let json = read_golden("aabb/collide.json");
    let lines: Vec<&str> = iter_case_lines(&json)
        .into_iter()
        .filter(|l| l.contains("\"face\": "))
        .collect();
    assert!(!lines.is_empty(), "clip golden 为空");

    let unit = AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let mut hits = 0;
    for line in lines {
        let a = parse_bits3(field(line, "a"));
        let b = parse_bits3(field(line, "b"));
        let want_hit = field_i32(line, "hit") == 1;
        let want_face = field_i32(line, "face");
        let want_pos = parse_bits3(field(line, "pos"));

        let got = unit.clip(&a, &b);
        assert_eq!(got.is_hit(), want_hit, "clip 是否命中: {line}");
        if want_hit {
            assert_eq!(got.f, want_face, "clip 面对号: {line}");
            assert_eq!(vec_bits(&got.pos), vec_bits(&want_pos), "clip 交点: {line}");
            hits += 1;
        }
    }
    assert!(hits >= 4, "应覆盖至少 4 个命中路径（实际 {hits}）");
}
/// `Vec3::negate`（就地取负）在源中**没有任何调用点**（`Vec3.h:98` 仅定义），
/// 因此 golden 只覆盖了 `negated()`（值版本）。这里补一条直接单测。
///
/// 注意：`negate()` 是**就地**修改且**不走构造器**，所以 `-0.0` 会被保留为 `-0.0`
/// （`negated()` 走构造器，会把 `-0.0` 归一化为 `+0.0`）。
#[test]
fn vec3_negate_in_place_keeps_negative_zero() {
    let mut v = Vec3::new(0.0, 1.5, -2.5);
    v.negate();
    assert_eq!(
        bits(v.x),
        "80000000",
        "+0.0 取负应为 -0.0（就地，不走构造器）"
    );
    assert_eq!(v.y, -1.5);
    assert_eq!(v.z, 2.5);

    // 值版本走构造器，-0.0 会被归一化为 +0.0
    let w = v.negated();
    assert_eq!(bits(w.x), "00000000", "negated() 走构造器，应归一化为 +0.0");
}
