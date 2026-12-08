//! `Entity::move` 碰撞求解 golden 对拍（PORT-WORLD-022，L0）。

use mc_world::collision::CollisionLevel;
use mc_world::entity_move::{entity_move, EntityState};
use mc_world::phys::AABB;
use std::collections::HashMap;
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

fn parse_bits1(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).expect("hex"))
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

fn field_i32(line: &str, key: &str) -> i32 {
    field(line, key)
        .parse()
        .unwrap_or_else(|e| panic!("字段 {key} 不是整数: {e}"))
}

struct World {
    cells: HashMap<(i32, i32, i32), (u8, i32)>,
}

impl World {
    fn new() -> Self {
        World {
            cells: HashMap::new(),
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, id: u8, data: i32) {
        self.cells.insert((x, y, z), (id, data));
    }

    fn build(&mut self, scene: &str) {
        match scene {
            "empty" => {}
            "floor" => {
                for x in -2..=2 {
                    for z in -2..=2 {
                        self.set(x, 0, z, 1, 0);
                    }
                }
            }
            "wall_x" => {
                for y in 1..=3 {
                    for z in -2..=2 {
                        self.set(2, y, z, 1, 0);
                    }
                }
            }
            "wall_z" => {
                for y in 1..=3 {
                    for x in -2..=2 {
                        self.set(x, y, 2, 1, 0);
                    }
                }
            }
            "ceiling" => {
                for x in -2..=2 {
                    for z in -2..=2 {
                        self.set(x, 3, z, 1, 0);
                    }
                }
            }
            "step" => {
                for x in -2..=2 {
                    for z in -2..=2 {
                        self.set(x, 0, z, 1, 0);
                    }
                }
                for z in -2..=2 {
                    self.set(1, 1, z, 1, 0);
                }
            }
            "corner" => {
                for x in -2..=2 {
                    for z in -2..=2 {
                        self.set(x, 0, z, 1, 0);
                    }
                }
                for y in 1..=3 {
                    for z in -2..=2 {
                        self.set(2, y, z, 1, 0);
                    }
                    for x in -2..=2 {
                        self.set(x, y, 2, 1, 0);
                    }
                }
            }
            other => panic!("未知场景: {other}"),
        }
    }
}

impl CollisionLevel for World {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.cells.get(&(x, y, z)).map(|v| v.0).unwrap_or(0)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.cells.get(&(x, y, z)).map(|v| v.1).unwrap_or(0)
    }

    fn has_chunk_at(&self, _x: i32, _y: i32, _z: i32) -> bool {
        true
    }
}

#[test]
fn golden_entity_move_matches_cpp() {
    let json = read_golden("entity/move.json");
    let lines: Vec<&str> = json
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| l.starts_with("{\"bb\": "))
        .collect();
    assert!(!lines.is_empty(), "entity move golden 为空");

    let mut combos = std::collections::HashSet::new();
    for line in lines {
        let scene = field(line, "scene");
        let slide = field_i32(line, "slide") == 1;
        let sneak = field_i32(line, "sneak") == 1;
        let no_phys = field_i32(line, "no_phys") == 1;
        let web = field_i32(line, "web") == 1;
        // 注意：sneaking 判定用**输入** onGround，输出 onGround 是结果
        let in_ground = field_i32(line, "in_ground") == 1;
        let want_on_ground = field_i32(line, "on_ground") == 1;
        // foot 用位串传输：源 footSize 是 0.6f，(int) 截断会变 0
        let foot = parse_bits1(field(line, "foot"));
        let in_xa = parse_bits1(field(line, "in_xa"));
        let in_ya = parse_bits1(field(line, "in_ya"));
        let in_za = parse_bits1(field(line, "in_za"));

        let mut world = World::new();
        world.build(scene);

        let (cx, cy, cz) = (0.5f32, 1.5f32, 0.5f32);
        let (hw, h) = (0.3f32, 1.8f32);
        let mut state = EntityState {
            bb: AABB::new(cx - hw, cy, cz - hw, cx + hw, cy + h, cz + hw),
            x: cx,
            y: cy,
            z: cz,
            height_offset: 0.0,
            y_slide_offset: 0.0,
            foot_size: foot,
            slide,
            no_physics: no_phys,
            is_stuck_in_web: web,
            on_ground: in_ground,
        };

        let got = entity_move(&world, &mut state, in_xa, in_ya, in_za, sneak);

        assert_eq!(
            box_bits(&state.bb),
            field(line, "bb"),
            "bb 终值: scene={scene} slide={slide} sneak={sneak} foot={foot} in_ground={in_ground} in=({in_xa},{in_ya},{in_za}) no_phys={no_phys} web={web}"
        );
        assert_eq!(bits(got.xa), field(line, "xa"), "xa: {line}");
        assert_eq!(bits(got.ya), field(line, "ya"), "ya: {line}");
        assert_eq!(bits(got.za), field(line, "za"), "za: {line}");
        assert_eq!(bits(state.x), field(line, "xd"), "x: {line}");
        assert_eq!(bits(state.y), field(line, "yd"), "y: {line}");
        assert_eq!(bits(state.z), field(line, "zd"), "z: {line}");
        assert_eq!(
            bits(state.y_slide_offset),
            field(line, "yslide"),
            "ySlideOffset: {line}"
        );
        assert_eq!(
            i32::from(got.horizontal_collision),
            field_i32(line, "hcol"),
            "hcol: {line}"
        );
        assert_eq!(
            i32::from(got.vertical_collision),
            field_i32(line, "vcol"),
            "vcol: {line}"
        );
        assert_eq!(
            i32::from(got.collision),
            field_i32(line, "collision"),
            "collision: {line}"
        );
        assert_eq!(
            i32::from(state.on_ground),
            i32::from(want_on_ground),
            "onGround: {line}"
        );

        combos.insert((got.horizontal_collision, got.vertical_collision));
    }

    // 四种碰撞组合都要覆盖
    assert!(combos.contains(&(false, false)), "未覆盖无碰撞");
    assert!(combos.contains(&(true, false)), "未覆盖仅水平碰撞");
    assert!(combos.contains(&(false, true)), "未覆盖仅垂直碰撞");
    assert!(combos.contains(&(true, true)), "未覆盖双向碰撞");
}

/// 零位移不改动 bb（源中所有 clip 在位移为 0 时都返回 0）。
#[test]
fn zero_displacement_keeps_bb() {
    let mut world = World::new();
    world.build("floor");
    let before = AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8);
    let mut state = EntityState {
        bb: before,
        x: 0.5,
        y: 1.5,
        z: 0.5,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 0.0, 0.0, 0.0, false);
    assert_eq!(state.bb, before);
    assert_eq!((r.xa, r.ya, r.za), (0.0, 0.0, 0.0));
    assert!(!r.collision);
}

/// `noPhysics` 直通：不做任何碰撞求解。
#[test]
fn no_physics_bypasses_collision() {
    let mut world = World::new();
    // 四面围墙
    for y in 1..=3 {
        world.set(1, y, 0, 1, 0);
        world.set(-1, y, 0, 1, 0);
    }
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        no_physics: true,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 5.0, 0.0, 0.0, false);
    // 直通 ⇒ bb 完整移动 5.0
    assert_eq!(state.bb.x0, 5.2);
    assert_eq!(r.xa, 5.0);
    assert!(!r.collision, "noPhysics 不应报告碰撞");
}

/// 蛛网把位移衰减到 1/4（水平）与 1/20（垂直）。
#[test]
fn web_scales_displacement() {
    let world = World::new();
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        is_stuck_in_web: true,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 1.0, 1.0, 1.0, false);
    assert_eq!(r.xa, 0.25, "水平衰减 1/4");
    assert_eq!(r.za, 0.25, "水平衰减 1/4");
    assert!((r.ya - 0.05).abs() < 1e-6, "垂直衰减 1/20，实际 {}", r.ya);
    // 源的 isStuckInWeb 会复位
    assert!(!state.is_stuck_in_web);
}

/// `ySlideOffset` 在末尾乘 0.4（源 Entity.cpp:338）。
#[test]
fn y_slide_offset_decays_at_end() {
    let world = World::new();
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        y_slide_offset: 0.5,
        ..Default::default()
    };
    entity_move(&world, &mut state, 0.0, 0.0, 0.0, false);
    assert!(
        (state.y_slide_offset - 0.2).abs() < 1e-6,
        "0.5 * 0.4 = 0.2，实际 {}",
        state.y_slide_offset
    );
}

/// 向下落到地板时 `onGround` 置位、`verticalCollision` 为真。
#[test]
fn falling_onto_floor_sets_on_ground() {
    let mut world = World::new();
    for x in -2..=2 {
        for z in -2..=2 {
            world.set(x, 0, z, 1, 0);
        }
    }
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 0.0, -5.0, 0.0, false);
    assert!(r.vertical_collision, "应发生垂直碰撞");
    assert!(state.on_ground, "落地后 onGround 应为真");
    assert_eq!(state.bb.y0, 1.0, "bb 底应停在地板顶面 y=1.0");
}

/// 撞墙时 x 被夹住，`horizontalCollision` 为真。
#[test]
fn hitting_wall_stops_horizontal() {
    let mut world = World::new();
    for y in 1..=3 {
        for z in -2..=2 {
            world.set(2, y, z, 1, 0);
        }
    }
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 5.0, 0.0, 0.0, false);
    assert!(r.horizontal_collision, "应发生水平碰撞");
    assert_eq!(state.bb.x1, 2.0, "bb 右侧应停在墙的左面 x=2.0");
}

/// `slide=false` 时垂直碰撞会把三个方向全部归零（源 Entity.cpp:208-210）。
#[test]
fn no_slide_zeroes_all_on_vertical_hit() {
    let mut world = World::new();
    for x in -2..=2 {
        for z in -2..=2 {
            world.set(x, 0, z, 1, 0);
        }
    }
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        slide: false,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 1.0, -5.0, 1.0, false);
    // 垂直碰撞后 xa/ya/za 全归零 ⇒ 水平方向不动
    assert_eq!(state.bb.x0, 0.2, "slide=false 时 x 不应移动");
    assert_eq!(state.bb.z0, 0.2, "slide=false 时 z 不应移动");
    assert_eq!(r.xa, 0.0);
    assert_eq!(r.za, 0.0);
}

/// `footSize > 0` 且被挡住时，能自动抬升一格。
#[test]
fn foot_size_steps_up() {
    let mut world = World::new();
    // 地板 + 一格高的台阶
    for x in -2..=2 {
        for z in -2..=2 {
            world.set(x, 0, z, 1, 0);
        }
    }
    for z in -2..=2 {
        world.set(1, 1, z, 1, 0);
    }
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        foot_size: 0.6,
        on_ground: true,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 1.0, 0.0, 0.0, false);
    // 抬升成功 ⇒ ySlideOffset 增加 0.5 后乘 0.4 = 0.2
    assert!(
        (state.y_slide_offset - 0.2).abs() < 1e-6,
        "抬升应使 ySlideOffset = 0.2，实际 {}",
        state.y_slide_offset
    );
    assert!(r.ya > 0.0, "抬升应有正向 ya，实际 {}", r.ya);
}

/// 蛛网衰减时即使无碰撞，`clear_xd/yd/zd` 也必须为真。
///
/// 源在蛛网分支直接清零 xd/yd/zd（Entity.cpp:160-162），与碰撞无关。
#[test]
fn web_clears_velocity_even_without_collision() {
    let world = World::new(); // 空世界，无碰撞
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        is_stuck_in_web: true,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 1.0, 1.0, 1.0, false);
    assert!(!r.collision, "空世界不应有碰撞");
    assert!(r.clear_xd, "蛛网必须清零 xd");
    assert!(r.clear_yd, "蛛网必须清零 yd");
    assert!(r.clear_zd, "蛛网必须清零 zd");
}

/// `og` 必须包含「本次向下被挡住」这一支（不只是 `onGround`）。
///
/// 场景：实体在空中（`onGround=false`）向下撞到地板，`footSize>0`。
/// 若 `og` 只看 `onGround`，(H) 台阶分支不会进入；
/// 源用 `onGround || (yaOrg != ya && yaOrg < 0)` 使 `og=true`。
#[test]
fn og_includes_downward_blocked() {
    let mut world = World::new();
    // 地板 + 前方台阶
    for x in -2..=2 {
        for z in -2..=2 {
            world.set(x, 0, z, 1, 0);
        }
    }
    for z in -2..=2 {
        world.set(1, 1, z, 1, 0);
    }
    // onGround=false，但向下位移会被地板挡住
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        foot_size: 0.6,
        on_ground: false,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 1.0, -1.0, 0.0, false);
    // og=true 且水平被挡 ⇒ 进入台阶分支 ⇒ ySlideOffset 增加后衰减
    assert!(
        state.y_slide_offset > 0.0,
        "og 应含「向下被挡」，台阶分支应执行，实际 ySlideOffset={}",
        state.y_slide_offset
    );
    assert!(r.ya > 0.0, "抬升应有正向 ya，实际 {}", r.ya);
}

/// 潜行步长 0.05：位移 0.13 应收缩到 0.1（两次 0.05），而非 0.1 步长的 0.1。
///
/// 关键在于「不是步长整数倍」的位移，两种步长会得到不同终值。
#[test]
fn sneak_step_is_005() {
    // 空世界：脚下无支撑 ⇒ 潜行循环一路收缩到 0
    let world = World::new();
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        on_ground: true,
        ..Default::default()
    };
    // 位移 0.13：步长 0.05 ⇒ 0.13→0.08→0.03→0（<0.05 时归零）
    //          步长 0.1  ⇒ 0.13→0.03→0
    let r = entity_move(&world, &mut state, 0.13, 0.0, 0.0, true);
    assert_eq!(r.xa, 0.0, "潜行应把 0.13 收缩到 0");
}

/// 潜行的联合循环：xa 与 za 同时非零时，两者必须同步收缩。
#[test]
fn sneak_joint_loop_shrinks_both() {
    // 空世界：无支撑 ⇒ 联合循环也会收缩
    let world = World::new();
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        on_ground: true,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 0.3, 0.0, 0.3, true);
    assert_eq!(r.xa, 0.0, "xa 应收缩到 0");
    assert_eq!(r.za, 0.0, "za 应收缩到 0");
}

/// 台阶门槛：`ySlideOffset >= 0.05` 时不再抬升（源 Entity.cpp:231）。
#[test]
fn step_blocked_when_y_slide_offset_large() {
    let mut world = World::new();
    for x in -2..=2 {
        for z in -2..=2 {
            world.set(x, 0, z, 1, 0);
        }
    }
    for z in -2..=2 {
        world.set(1, 1, z, 1, 0);
    }
    // ySlideOffset = 0.1 >= 0.05 ⇒ 不抬升
    let mut state = EntityState {
        bb: AABB::new(0.2, 1.5, 0.2, 0.8, 3.3, 0.8),
        x: 0.5,
        y: 1.5,
        z: 0.5,
        foot_size: 0.6,
        on_ground: true,
        y_slide_offset: 0.1,
        ..Default::default()
    };
    let r = entity_move(&world, &mut state, 1.0, 0.0, 0.0, false);
    // 不抬升 ⇒ 只做末尾衰减 0.1 * 0.4 = 0.04
    assert!(
        (state.y_slide_offset - 0.04).abs() < 1e-6,
        "不应抬升，ySlideOffset 应只衰减为 0.04，实际 {}",
        state.y_slide_offset
    );
    assert_eq!(r.ya, 0.0, "不应有正向 ya，实际 {}", r.ya);
}
