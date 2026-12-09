//! 射线拾取对拍（PORT-WORLD-023，L0）。

use mc_world::hit_result::{level_clip, ClipLevel};
use mc_world::phys::vec3::Vec3;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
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

/// 与 C++ makeClipWorld 一致：24×24 平地 y=4（grass=1），(5,4,5) 为水(9, data=1)。
struct ClipWorld {
    tiles: std::collections::HashMap<(i32, i32, i32), i32>,
    datas: std::collections::HashMap<(i32, i32, i32), i32>,
}

impl ClipWorld {
    fn flat() -> Self {
        let mut lv = ClipWorld {
            tiles: std::collections::HashMap::new(),
            datas: std::collections::HashMap::new(),
        };
        for x in 0..24 {
            for z in 0..24 {
                let t = if x == 5 && z == 5 { 9 } else { 1 };
                let d = if t == 9 { 1 } else { 0 };
                lv.tiles.insert((x, 4, z), t);
                lv.datas.insert((x, 4, z), d);
            }
        }
        lv
    }
}

impl ClipLevel for ClipWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        *self.tiles.get(&(x, y, z)).unwrap_or(&0)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        *self.datas.get(&(x, y, z)).unwrap_or(&0)
    }

    fn may_pick(&self, tile_id: i32, data: i32, liquid: bool) -> bool {
        if tile_id == 9 {
            return liquid && data == 0;
        }
        tile_id > 0
    }

    fn tile_has_aabb(&self, tile_id: i32) -> bool {
        tile_id != 0
    }

    fn tile_shape(&self, _tile_id: i32, _data: i32, _x: i32, _y: i32, _z: i32) -> [f32; 6] {
        [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]
    }
}

#[test]
fn golden_clip_ray_matches_cpp() {
    let path = workspace_root().join("tests/golden/collision/clip_ray.json");
    let json = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}", path.display()));
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"face\": ") || l.starts_with("{\"hit\": "))
        .collect();
    assert!(!lines.is_empty(), "clip_ray golden 为空");

    // 与 C++ cases 一致的场景表
    struct SC {
        name: &'static str,
        a: (f32, f32, f32),
        b: (f32, f32, f32),
        liquid: bool,
        solid_only: bool,
    }
    let cases = [
        SC {
            name: "diag_hit",
            a: (8.5, 10.0, 8.5),
            b: (8.5, 3.0, 8.5),
            liquid: false,
            solid_only: false,
        },
        SC {
            name: "straight_dn",
            a: (8.5, 10.0, 8.5),
            b: (8.5, 2.0, 8.5),
            liquid: false,
            solid_only: false,
        },
        SC {
            name: "miss_sky",
            a: (8.5, 20.0, 8.5),
            b: (8.5, 12.0, 8.5),
            liquid: false,
            solid_only: false,
        },
        SC {
            name: "solid_only",
            a: (8.5, 10.0, 8.5),
            b: (8.5, 3.0, 8.5),
            liquid: false,
            solid_only: true,
        },
        SC {
            name: "liquid_pick",
            a: (5.5, 8.0, 5.5),
            b: (5.5, 3.0, 5.5),
            liquid: true,
            solid_only: false,
        },
        SC {
            name: "long_walk",
            a: (0.5, 8.5, 0.5),
            b: (20.5, 8.5, 20.5),
            liquid: false,
            solid_only: false,
        },
        SC {
            name: "x_hit",
            a: (-5.0, 4.5, 8.5),
            b: (15.0, 4.5, 8.5),
            liquid: false,
            solid_only: false,
        },
    ];

    let level = ClipWorld::flat();
    let mut hit_checked = 0usize;
    let mut nohit_checked = 0usize;

    for (line_no, line) in lines.iter().enumerate() {
        let name = field(line, "kind");
        let _ = name; // kind 恒 clip_ray
        let want_hit = field_i32(line, "hit") == 1;

        // 用例按行序对应 cases[0..6]（C++ 输出顺序）
        let idx = if want_hit { hit_checked } else { nohit_checked };
        // 顺序敏感：命中用例是 diag_hit/straight_dn/solid_only，未命中是 miss_sky/liquid_pick/long_walk
        // 直接按 C++ 输出行序（cases 顺序）对应：行 i ↔ cases[i]
        let _ = idx;

        let sc = &cases[line_no];

        let r = level_clip(
            &level,
            &Vec3::new(sc.a.0, sc.a.1, sc.a.2),
            &Vec3::new(sc.b.0, sc.b.1, sc.b.2),
            sc.liquid,
            sc.solid_only,
        );

        assert_eq!(r.is_hit(), want_hit, "[{}] 命中状态不匹配", sc.name,);

        if want_hit {
            assert_eq!(field_i32(line, "face"), r.face, "[{}] face 不匹配", sc.name);
            assert_eq!(
                field_i32(line, "tile_x"),
                r.x,
                "[{}] tile_x 不匹配",
                sc.name
            );
            assert_eq!(
                field_i32(line, "tile_y"),
                r.y,
                "[{}] tile_y 不匹配",
                sc.name
            );
            assert_eq!(
                field_i32(line, "tile_z"),
                r.z,
                "[{}] tile_z 不匹配",
                sc.name
            );
            // 命中点逐位
            let px = f32::from_bits(u32::from_str_radix(field(line, "px"), 16).unwrap());
            let py = f32::from_bits(u32::from_str_radix(field(line, "py"), 16).unwrap());
            let pz = f32::from_bits(u32::from_str_radix(field(line, "pz"), 16).unwrap());
            assert_eq!(r.pos.x.to_bits(), px.to_bits(), "[{}] px 不匹配", sc.name);
            assert_eq!(r.pos.y.to_bits(), py.to_bits(), "[{}] py 不匹配", sc.name);
            assert_eq!(r.pos.z.to_bits(), pz.to_bits(), "[{}] pz 不匹配", sc.name);
            hit_checked += 1;
        } else {
            nohit_checked += 1;
        }
    }

    assert!(hit_checked >= 3, "命中用例偏少: {hit_checked}");
    assert!(nohit_checked >= 3, "未命中用例偏少: {nohit_checked}");
}

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

/// Vec3::clipX/Y/Z 单元：平方阈值与 [0,1] 参数域。
#[test]
fn vec3_clip_semantics() {
    let a = Vec3::new(0.0, 0.0, 0.0);
    let b = Vec3::new(1.0, 1.0, 1.0);

    // clipX(xt=0.5) → 交点 (0.5,0.5,0.5)
    let hit = mc_world::hit_result::vec3_clip_x(&a, &b, 0.5).unwrap();
    assert_eq!(hit.x.to_bits(), 0.5f32.to_bits());
    assert_eq!(hit.y.to_bits(), 0.5f32.to_bits());

    // 平行（xd=0）→ None（平方阈值）
    assert!(mc_world::hit_result::vec3_clip_x(&a, &b, 2.0).is_none()); // d>1

    // d 恰为 0/1 边界 → 有效
    let hit0 = mc_world::hit_result::vec3_clip_x(&a, &b, 0.0).unwrap();
    assert_eq!(hit0.x.to_bits(), 0.0f32.to_bits());
    let hit1 = mc_world::hit_result::vec3_clip_x(&a, &b, 1.0).unwrap();
    assert_eq!(hit1.x.to_bits(), 1.0f32.to_bits());

    // NaN 起点：xd*xd < 1e-7 对 NaN 恒 false（NaN 比较不成立）→ 返回 Some(NaN 点)。
    // 这是源行为（C++ Vec3::clipX 同样穿透）；上层 Level::clip:854 的 NaN 检查负责拦截。
    let nan = Vec3::new(f32::NAN, 0.0, 0.0);
    let r_nan = mc_world::hit_result::vec3_clip_x(&nan, &b, 0.5);
    assert!(
        r_nan.is_some(),
        "clipX 不拦截 NaN——源行为，由 Level::clip:854 拦截"
    );
}

/// Tile::clip 半格形状（上楼梯顶面等语义的前置）。
#[test]
fn tile_clip_half_shape() {
    use mc_world::hit_result::tile_clip;

    // 半格 [0,0,0]-[1,0.5,1]：从上方垂直射入 → 顶面 face=1
    let shape = [0.0, 0.0, 0.0, 1.0, 0.5, 1.0];
    let a = Vec3::new(0.5, 2.0, 0.5);
    let b = Vec3::new(0.5, -1.0, 0.5);
    let r = tile_clip(&shape, 0, 0, 0, &a, &b);
    assert!(r.is_hit());
    assert_eq!(r.face, 1, "应命中顶面");
    assert_eq!(r.pos.y.to_bits(), 0.5f32.to_bits(), "命中点在 y=0.5");

    // 侧面水平射入 → face=4（x- 面）
    let a2 = Vec3::new(-1.0, 0.25, 0.5);
    let b2 = Vec3::new(2.0, 0.25, 0.5);
    let r2 = tile_clip(&shape, 0, 0, 0, &a2, &b2);
    assert!(r2.is_hit());
    assert_eq!(r2.face, 4, "水平射入应命中 x- 面");
    assert_eq!(r2.pos.x.to_bits(), 0.0f32.to_bits());
}

/// 变异守护：face 配对与回退方向（源 Level.cpp:900-938 的关键配对）。
#[test]
fn clip_ray_mutation_guards() {
    let level = ClipWorld::flat();

    // 从上向下穿过自己脚下的方块：命中 face=1（UP）
    let r = level_clip(
        &level,
        &Vec3::new(8.5, 6.0, 8.5),
        &Vec3::new(8.5, 2.0, 8.5),
        false,
        false,
    );
    assert!(r.is_hit(), "应命中脚下方块");
    assert_eq!(r.face, 1, "向下射入应命中 UP 面");
    assert_eq!((r.x, r.y, r.z), (8, 4, 8), "tile 坐标应回退正确");

    // 从方块内部向上射：穿过 UP 面离开（进入上方空气）→ 不命中（起点所在格即空）
    let r2 = level_clip(
        &level,
        &Vec3::new(8.5, 4.5, 8.5),
        &Vec3::new(8.5, 20.0, 8.5),
        false,
        false,
    );
    // 起点在 (8,4,8) 内部（草方块上）——DDA 从 (8,4,8) 起步？起点格 = 终点格不同即步进。
    // a=(8.5,4.5,8.5) floor=(8,4,8)；b=(8.5,20,8.5) floor=(8,20,8)。不同 → 步进向上。
    // yTile1>yTile0 → yClip=5, yDist=(5-4.5)/(15.5)≈0.032；face=0（DOWN 面）
    // 步进后 a.y=5，yTile0=5，face=0 不回退 → tile(8,5,8)=空气 → 继续 → 终点到达 NO_HIT
    assert!(!r2.is_hit(), "向上离开不应命中");

    // liquid 参数：水 tile(9) data=0 时 liquid=true 可拾取（源 LiquidTile :39-41）
    // 本夹具的水 data=1 不可拾取——加一个 data=0 水场景直接测 may_pick 逻辑
    struct WaterWorld {
        inner: ClipWorld,
    }
    impl ClipLevel for WaterWorld {
        fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
            self.inner.get_tile(x, y, z)
        }
        fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
            if (x, y, z) == (5, 4, 5) {
                0
            } else {
                self.inner.get_data(x, y, z)
            }
        }
        fn may_pick(&self, tile_id: i32, data: i32, liquid: bool) -> bool {
            self.inner.may_pick(tile_id, data, liquid)
        }
        fn tile_has_aabb(&self, tile_id: i32) -> bool {
            self.inner.tile_has_aabb(tile_id)
        }
        fn tile_shape(&self, tile_id: i32, data: i32, x: i32, y: i32, z: i32) -> [f32; 6] {
            self.inner.tile_shape(tile_id, data, x, y, z)
        }
    }
    let wlv = WaterWorld {
        inner: ClipWorld::flat(),
    };
    let r3 = level_clip(
        &wlv,
        &Vec3::new(5.5, 8.0, 5.5),
        &Vec3::new(5.5, 3.0, 5.5),
        true,
        false,
    );
    assert!(r3.is_hit(), "liquid=true 且水 data=0 应可拾取");
    assert_eq!((r3.x, r3.y, r3.z), (5, 4, 5));
}
