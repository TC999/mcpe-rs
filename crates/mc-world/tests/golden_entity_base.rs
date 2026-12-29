//! Entity 基座 golden 测试（PORT-WORLD-032）：构造锚点 + 行为 + NBT round-trip + 变异。

use mc_core::nbt::Tag;
use mc_world::entity::{Entity, EntityIdCounter, EntityLevel, TOTAL_AIR_SUPPLY};

/// 记录型 Level（hurt 调用计数 + 水/岩浆状态）。
struct TestLevel {
    in_water: bool,
    in_lava: bool,
    hurt_calls: Vec<i32>,
    splashes: usize,
}
impl TestLevel {
    fn new() -> Self {
        TestLevel {
            in_water: false,
            in_lava: false,
            hurt_calls: Vec::new(),
            splashes: 0,
        }
    }
}
impl EntityLevel for TestLevel {
    fn check_in_water(&self, _bb: &mc_world::phys::aabb::AABB) -> bool {
        self.in_water
    }
    fn check_in_lava(&self, _bb: &mc_world::phys::aabb::AABB) -> bool {
        self.in_lava
    }
    fn hurt(&mut self, damage: i32) {
        self.hurt_calls.push(damage);
    }
    fn play_splash(&mut self) {
        self.splashes += 1;
    }
}

fn counter() -> EntityIdCounter {
    mc_core::mth::init_mth();
    EntityIdCounter::new()
}

#[test]
fn entity_constructor_defaults() {
    let c = counter();
    let e = Entity::new(&c);
    assert_eq!(e.entity_id, 1);
    // 构造默认值（Entity.cpp:15-72）
    assert_eq!(e.bb_width, 0.6);
    assert_eq!(e.bb_height, 1.8);
    assert_eq!(e.height_offset, 0.0);
    assert!(e.slide);
    assert_eq!(e.air_capacity, TOTAL_AIR_SUPPLY);
    assert_eq!(e.air_supply, TOTAL_AIR_SUPPLY);
    assert_eq!(e.air_supply, 300); // 15*20
    assert_eq!(e.flame_time, 1);
    assert_eq!(e.next_step, 1);
    assert!(e.make_step_sound);
    assert!(e.first_tick);
    assert!(!e.removed);
    assert!(!e.on_ground);
    assert_eq!(e.view_scale, 1.0);
    assert_eq!(e.pushthrough, 0.0);
    assert_eq!(e.foot_size, 0.0);
    assert_eq!(e.fall_distance, 0.0);
    assert_eq!(e.on_fire, 0);
    // setPos(0,0,0) 的 AABB（bbWidth=0.6 → 半宽 0.3）
    assert_eq!(e.bb.x0, -0.3);
    assert_eq!(e.bb.x1, 0.3);
    assert_eq!(e.bb.y0, 0.0);
    assert_eq!(e.bb.y1, 1.8);
    // 第二个实体 id=2（同一 counter）
    let e2 = Entity::new(&c);
    assert_eq!(e2.entity_id, 2);
}

#[test]
fn entity_set_pos_and_set_size() {
    let c = counter();
    let mut e = Entity::new(&c);
    e.set_size(0.4, 1.5);
    e.set_pos(10.0, 5.0, -3.0);
    assert_eq!(e.x, 10.0);
    assert_eq!(e.bb.x0, 9.8);
    assert_eq!(e.bb.x1, 10.2);
    assert_eq!(e.bb.z0, -3.2);
    assert_eq!(e.bb.z1, -2.8);
    assert_eq!(e.bb.y0, 5.0);
    assert_eq!(e.bb.y1, 6.5); // y + bb_height
}

#[test]
fn entity_turn_clamps() {
    let c = counter();
    let mut e = Entity::new(&c);
    // turn(xo, yo)：yRot += xo*0.15、xRot -= yo*0.15、钳 ±90
    e.turn(600.0, 0.0); // yRot += 90
    assert_eq!(e.y_rot, 90.0);
    assert_eq!(e.y_rot_o, 90.0); // rotO 同步差值
    e.turn(600.0, 0.0);
    assert_eq!(e.y_rot, 180.0); // yRot 不钳
    assert_eq!(e.y_rot_o, 180.0);
    // xRot 钳 ±90
    e.turn(0.0, 1000.0); // xRot -= 150 → -150 钳 -90
    assert_eq!(e.x_rot, -90.0);
    assert_eq!(e.x_rot_o, -90.0);
}

#[test]
fn entity_interpolate_turn_no_rot_o_accumulate() {
    // interpolateTurn 不更新 rotO 累加（源 :455-461 无 rotO 语句）
    let c = counter();
    let mut e = Entity::new(&c);
    e.interpolate_turn(600.0, 0.0);
    assert_eq!(e.y_rot, 90.0);
    assert_eq!(e.y_rot_o, 0.0, "rotO 不动");
}

#[test]
fn entity_move_relative() {
    let c = counter();
    let mut e = Entity::new(&c);
    // 低速 return（dist < 0.01）
    e.move_relative(0.001, 0.001, 1.0);
    assert_eq!(e.xd, 0.0);
    assert_eq!(e.zd, 0.0);
    // yRot=0：xa 沿 x 轴
    e.move_relative(3.0, 4.0, 1.0);
    // dist=5 → speed/dist=0.2 → xa=0.6, za=0.8 → cos(0)=1,sin(0)=0 → xd=0.6, zd=0.8
    assert!((e.xd - 0.6).abs() < 1e-6, "xd={}", e.xd);
    assert!((e.zd - 0.8).abs() < 1e-6, "zd={}", e.zd);
    // dist < 1 → dist=1
    let mut e2 = Entity::new(&counter());
    e2.move_relative(0.3, 0.4, 1.0);
    assert!((e2.xd - 0.3).abs() < 1e-6);
    assert!((e2.zd - 0.4).abs() < 1e-6);
}

#[test]
fn entity_distance_and_push() {
    let c = counter();
    let mut e = Entity::new(&c);
    e.set_pos(0.0, 0.0, 0.0);
    assert_eq!(e.distance_to(3.0, 4.0, 0.0), 5.0);
    assert_eq!(e.distance_to_sqr(3.0, 4.0, 0.0), 25.0);
    // push：两实体相邻，dd=absMax(dx,dz)（带符号）
    let mut a = Entity::new(&counter());
    a.set_pos(0.0, 0.0, 0.0);
    let b = (1.0, 0.0); // b 在 x=1
    a.push_from(b.0, b.1, 0.0);
    // dd=absMax(-1, 0)=-1？absMax 带符号：|−1|>=|0| → a=−1 → dd=−1 → sqrt(|−1|)... 源 dd 先 abs 后比较？
    // 源 Mth::absMax(a,b) = a>=b ? a : b（带符号，a=xa=-1, b=za=0 → 0>=? 源实现见 mth.rs）
    // 推力方向：远离 b → xa 负
    assert!(a.xd < 0.0, "被推离 b: xd={}", a.xd);
}

#[test]
fn entity_base_tick_fire() {
    let c = counter();
    let mut e = Entity::new(&c);
    let mut level = TestLevel::new();
    // onFire 计数：设置 onFire=41 → tick1（41%20=1≠0 不伤害）→40；tick2（40%20=0 → hurt(1)）→39
    e.on_fire = 41;
    e.base_tick(&mut level);
    assert_eq!(e.on_fire, 40);
    // 修正：41%20=1 → 无伤害，onFire 40
    e.base_tick(&mut level); // 40%20=0 → hurt(1), onFire=39
    assert_eq!(level.hurt_calls, vec![1]);
    assert_eq!(e.on_fire, 39);
    // fireImmune：onFire -= 4 钳 0，无伤害
    let c2 = counter();
    let mut e2 = Entity::new(&c2);
    e2.fire_immune = true;
    e2.on_fire = 3;
    e2.base_tick(&mut level);
    assert_eq!(e2.on_fire, 0);
    assert_eq!(level.hurt_calls.len(), 1); // 无新增
}

#[test]
fn entity_base_tick_water_and_lava() {
    let c = counter();
    let mut e = Entity::new(&c);
    let mut level = TestLevel::new();
    level.in_water = true;
    level.in_lava = true;
    e.on_fire = 100;
    e.fall_distance = 5.0;
    e.base_tick(&mut level);
    // 水：fallDistance=0、wasInWater=true、onFire=0
    assert_eq!(e.fall_distance, 0.0);
    assert!(e.was_in_water);
    // 岩浆：lavaHurt → hurt(4)+onFire=600（先水清零，后岩浆点火——源顺序）
    assert_eq!(level.hurt_calls, vec![4]);
    assert_eq!(e.on_fire, 600);
    // y < -64 → remove
    let mut e2 = Entity::new(&counter());
    e2.set_pos(0.0, -65.0, 0.0);
    let mut lv = TestLevel::new();
    e2.base_tick(&mut lv);
    assert!(e2.removed);
}

#[test]
fn entity_fall_damage() {
    let c = counter();
    let mut e = Entity::new(&c);
    e.fall_distance = 5.0;
    e.check_fall_damage(0.0, true); // onGround
    assert_eq!(e.fall_distance, 0.0);
    // 下落累积：ya=-3 → fallDistance += 3
    e.check_fall_damage(-3.0, false);
    assert_eq!(e.fall_distance, 3.0);
}

#[test]
fn entity_lerp_and_shadow() {
    let c = counter();
    let mut e = Entity::new(&c);
    e.lerp_to(5.0, 6.0, 7.0, 45.0, -30.0);
    assert_eq!(e.x, 5.0);
    assert_eq!(e.y_rot, 45.0);
    assert_eq!(e.x_rot, -30.0);
    e.lerp_motion(1.0, 2.0, 3.0);
    assert_eq!(e.xd, 1.0);
    assert_eq!(e.shadow_height_offs(), 0.9); // 1.8/2
    assert_eq!(e.pick_radius(), 0.1);
    // shouldRenderAtSqrDistance：size=bb.getSize()*64*1
    // bb=(−0.3,0,−0.3)→(0.3,1.8,0.3)：getSize=对角？见 AABB::get_size 实现
    // 只验证调用不 panic 与布尔类型
    let _ = e.should_render_at_sqr_distance(1000000.0);
}

#[test]
fn entity_nbt_roundtrip() {
    let c = counter();
    let mut e = Entity::new(&c);
    e.set_pos(10.0, 64.0, 250.0);
    e.xd = 0.5;
    e.yd = -0.5;
    e.zd = 1.5;
    e.y_rot = 180.0;
    e.x_rot = 45.0;
    e.fall_distance = 2.5;
    e.on_fire = 40;
    e.air_supply = 250;
    e.on_ground = true;
    let mut map = std::collections::BTreeMap::new();
    e.entity_type = 1; // 源 save 要求 type != 0
    assert!(e.save(&mut map));
    let root = Tag::Compound(map);
    let bytes = mc_core::nbt::encode("", &root);
    let (_, decoded) = mc_core::nbt::decode(&bytes).expect("decode");
    let Tag::Compound(m2) = &decoded else {
        panic!("compound");
    };
    let mut e2 = Entity::new(&counter());
    assert!(e2.load(m2));
    assert_eq!(e2.x, 10.0);
    assert_eq!(e2.y, 64.0);
    assert_eq!(e2.z, 250.0);
    assert_eq!(e2.xd, 0.5);
    assert_eq!(e2.yd, -0.5);
    assert_eq!(e2.zd, 1.5);
    assert_eq!(e2.y_rot, 180.0);
    assert_eq!(e2.x_rot, 45.0);
    assert_eq!(e2.fall_distance, 2.5);
    assert_eq!(e2.on_fire, 40);
    assert_eq!(e2.air_supply, 250);
    assert!(e2.on_ground);
}

#[test]
fn entity_load_clamps_and_motion_reset() {
    let c = counter();
    let mut e = Entity::new(&c);
    let mut map = std::collections::BTreeMap::new();
    let float_list = |a: f32, b: f32, c: f32| Tag::List {
        element_type: mc_core::nbt::TagType::Float,
        items: vec![Tag::Float(a), Tag::Float(b), Tag::Float(c)],
    };
    map.insert("Pos".to_string(), float_list(1.0, 64.0, 250.0)); // z=250 超 256-padding
    map.insert("Motion".to_string(), float_list(50.0, -0.5, 3.0)); // |xd|>10 → 0
    map.insert("Rotation".to_string(), float_list(720.0, 0.0, 0.0)); // fmod 360 → 0
    map.insert("FallDistance".to_string(), Tag::Float(1.0));
    map.insert("Fire".to_string(), Tag::Short(-30));
    map.insert("Air".to_string(), Tag::Short(100));
    map.insert("OnGround".to_string(), Tag::Byte(1));
    assert!(e.load(&map));
    // Motion |xd|>10 → 0
    assert_eq!(e.xd, 0.0);
    assert_eq!(e.yd, -0.5);
    assert_eq!(e.zd, 3.0);
    // Rotation fmod 360：720 → 0
    assert_eq!(e.y_rot, 0.0);
    // Pos 钳 [padding, 255-padding]：z=250 < 255-padding ✓ 保留
    assert_eq!(e.z, 250.0);
    assert_eq!(e.fall_distance, 1.0);
    assert_eq!(e.on_fire, -30);
    assert_eq!(e.air_supply, 100);
    assert!(e.on_ground);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_turn_clamp_missing() {
    // 缺陷：turn 漏 xRot ±90 钳制。
    let c = counter();
    let mut e = Entity::new(&c);
    e.turn(0.0, 1000.0);
    assert_eq!(e.x_rot, -90.0);
}

#[test]
fn mutation_move_relative_swapped() {
    // 缺陷：moveRelative 的 sin/cos 交叉项写反（xd 用 sin、zd 用 cos）。
    let c = counter();
    let mut e = Entity::new(&c);
    e.move_relative(3.0, 4.0, 1.0);
    assert!((e.xd - 0.6).abs() < 1e-6, "xd={}", e.xd);
    assert!((e.zd - 0.8).abs() < 1e-6, "zd={}", e.zd);
}

#[test]
fn mutation_push_missing_pushthrough() {
    // 缺陷：push 漏 pushthrough 系数（推力不受 pushthrough 衰减）。
    // pushthrough=0 时等价——设 pushthrough=0.5 验证衰减：
    let c = counter();
    let mut a = Entity::new(&c);
    a.set_pos(0.0, 0.0, 0.0);
    a.pushthrough = 0.5;
    a.push_from(1.0, 0.0, 0.5);
    // xa = 1 → 归一化 1 → pow=1 → ×0.05 → ×(1-0.5)=0.025 → push(-0.025)
    assert!((a.xd + 0.025).abs() < 1e-6, "xd={}", a.xd);
}

#[test]
fn mutation_base_tick_fire_mod() {
    // 缺陷：onFire % 20 == 0 的伤害检查漏（每 20 tick 不伤害）。
    let c = counter();
    let mut e = Entity::new(&c);
    let mut level = TestLevel::new();
    e.on_fire = 40;
    e.base_tick(&mut level);
    assert_eq!(level.hurt_calls, vec![1]);
}

#[test]
fn mutation_load_motion_clamp_missing() {
    // 缺陷：load 的 Motion |v|>10 清零漏。
    let c = counter();
    let mut e = Entity::new(&c);
    let mut map = std::collections::BTreeMap::new();
    let float_list = |a: f32, b: f32, c: f32| Tag::List {
        element_type: mc_core::nbt::TagType::Float,
        items: vec![Tag::Float(a), Tag::Float(b), Tag::Float(c)],
    };
    map.insert("Pos".to_string(), float_list(1.0, 64.0, 1.0));
    map.insert("Motion".to_string(), float_list(50.0, 0.0, 0.0));
    e.load(&map);
    assert_eq!(e.xd, 0.0);
}

#[test]
fn mutation_save_missing_on_ground() {
    // 缺陷：save 漏 OnGround 字段。
    let c = counter();
    let mut e = Entity::new(&c);
    e.on_ground = true;
    e.entity_type = 1;
    let mut map = std::collections::BTreeMap::new();
    e.save(&mut map);
    // load 回验证
    let mut e2 = Entity::new(&counter());
    e2.load(&map);
    assert!(e2.on_ground);
}
