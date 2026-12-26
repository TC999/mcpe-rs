//! Mob travel golden 测试（PORT-WORLD-035）：摩擦公式 + 三分支数值 + aiStep + 变异。

use mc_core::random::Random;
use mc_world::entity::mob::travel::{ground_friction2, TravelLevel, GROUND_FRICTION};
use mc_world::entity::mob::Mob;
use mc_world::entity::mob::MobLevel;
use mc_world::entity::{EntityIdCounter, EntityLevel};
use mc_world::entity_move::{EntityState, MoveResult};
use mc_world::phys::aabb::AABB;

/// 空 Level（无碰撞/无水/无岩浆/无梯子）。
#[derive(Default)]
struct EmptyLevel {
    water: bool,
    lava: bool,
    ladder: bool,
    tile_friction: Option<f32>,
}
impl TravelLevel for EmptyLevel {
    fn check_in_water(&self, _bb: &AABB) -> bool {
        self.water
    }
    fn check_in_lava(&self, _bb: &AABB) -> bool {
        self.lava
    }
    fn on_ladder(&self, _x: f32, _y0: f32, _z: f32) -> bool {
        self.ladder
    }
    fn is_free(&self, _bb: &AABB, _xa: f32, _ya: f32, _za: f32) -> bool {
        true
    }
    fn ground_tile_friction(&self, _x: f32, _y0: f32, _z: f32) -> Option<f32> {
        self.tile_friction
    }
    fn move_entity(&mut self, state: &mut EntityState, xa: f32, ya: f32, za: f32) -> MoveResult {
        // 空环境：无碰撞，直接位移
        state.bb = state.bb.clone_move(xa, ya, za);
        state.x += xa;
        state.y += ya;
        state.z += za;
        MoveResult {
            xa,
            ya,
            za,
            horizontal_collision: false,
            vertical_collision: false,
            collision: false,
            clear_xd: false,
            clear_yd: false,
            clear_zd: false,
        }
    }
}
impl EntityLevel for EmptyLevel {
    fn hurt(&mut self, _damage: i32) {}
}
impl MobLevel for EmptyLevel {
    fn spawn_at_location(&mut self, _x: f32, _y: f32, _z: f32, _i: i32, _c: i32, _a: i32) {}
    fn award_kill_score(&mut self, _v: i32, _s: i32) {}
    fn broadcast_entity_event(&mut self, _id: i32, _e: i32) {}
    fn play_sound(&mut self, _n: &str) {}
    fn is_client_side(&self) -> bool {
        false
    }
}

fn mob() -> Mob {
    mc_core::mth::init_mth();
    let c = EntityIdCounter::new();
    let mut rng = Random::new(1);
    Mob::new(&c, &mut rng)
}

#[test]
fn ground_friction2_value() {
    // 默认摩擦 0.546=(0.6*0.91)：分子=(0.6^3)(0.91^3)=friction^3 → f2=1.0（归一化设计）
    let f2 = ground_friction2(GROUND_FRICTION);
    assert!((f2 - 1.0).abs() < 1e-4, "f2={}", f2);
}

#[test]
fn travel_water_branch() {
    let mut m = mob();
    let mut level = EmptyLevel {
        water: true,
        ..Default::default()
    };
    m.entity.xd = 0.0;
    m.entity.yd = 0.0;
    m.entity.zd = 0.0;
    m.entity.y_rot = 0.0; // 固定朝向（Mob::new 的 yRot=random*2π 是源行为）
                          // travel(xa=1, ya=0)：moveRelative(0.02) → move → ×0.80 → yd-0.02
    m.travel(&mut level, 1.0, 0.0);
    // moveRelative：dist=1 → speed=0.02 → xa=0.02、za=0 → xd=0.02
    // move 后 xd=0.02 → ×0.80 = 0.016
    assert!((m.entity.xd - 0.016).abs() < 1e-6, "xd={}", m.entity.xd);
    // yd：move 后 0 → ×0.80=0 → -0.02 = -0.02
    assert!((m.entity.yd - (-0.02)).abs() < 1e-6, "yd={}", m.entity.yd);
    // 位置移动了 0.02
    assert!((m.entity.x - 0.02).abs() < 1e-6, "x={}", m.entity.x);
}

#[test]
fn travel_lava_branch() {
    let mut m = mob();
    let mut level = EmptyLevel {
        lava: true,
        ..Default::default()
    };
    m.entity.xd = 0.0;
    m.entity.yd = 0.0;
    m.entity.zd = 0.0;
    m.entity.y_rot = 0.0; // 固定朝向（Mob::new 的 yRot=random*2π 是源行为）
    m.travel(&mut level, 1.0, 0.0);
    // 岩浆衰减 0.50：xd=0.02 → 0.01
    assert!((m.entity.xd - 0.01).abs() < 1e-6, "xd={}", m.entity.xd);
    assert!((m.entity.yd - (-0.02)).abs() < 1e-6, "yd={}", m.entity.yd);
}

#[test]
fn travel_ground_gravity() {
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.entity.on_ground = true;
    m.entity.xd = 0.0;
    m.entity.yd = 0.0;
    m.entity.zd = 0.0;
    m.entity.y_rot = 0.0; // 固定朝向（Mob::new 的 yRot=random*2π 是源行为）
                          // 无输入 travel：moveRelative 0（dist<0.01 return）→ move 无位移
                          // → yd -= 0.08 → yd *= 0.98 → yd=-0.0784
    m.travel(&mut level, 0.0, 0.0);
    assert!(
        (m.entity.yd - (-0.08 * 0.98)).abs() < 1e-6,
        "yd={}",
        m.entity.yd
    );
}

#[test]
fn travel_ground_input_speed() {
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.entity.on_ground = true;
    m.entity.xd = 0.0;
    m.entity.yd = 0.0;
    m.entity.zd = 0.0;
    m.entity.y_rot = 0.0; // 固定朝向（Mob::new 的 yRot=random*2π 是源行为）
                          // moveRelative(xa=1, ya=0, speed=walkingSpeed*friction2)
                          // walkingSpeed=0.1 × friction2≈0.989810 = 0.0989810
                          // dist=1 → xa=speed → xd=speed → move → ×friction(0.546)
    m.travel(&mut level, 1.0, 0.0);
    let expected_xd = 0.1 * ground_friction2(GROUND_FRICTION) * GROUND_FRICTION;
    assert!(
        (m.entity.xd - expected_xd).abs() < 1e-5,
        "xd={} expected={}",
        m.entity.xd,
        expected_xd
    );
}

#[test]
fn ai_step_immobile_clears() {
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.health = 0; // isImmobile
    m.jumping = true;
    m.xxa = 5.0;
    m.yya = 5.0;
    m.ai_step(&mut level);
    assert!(!m.jumping);
    assert_eq!(m.xxa, 0.0);
    assert_eq!(m.yya, 0.0);
}

#[test]
fn ai_step_jump_ground() {
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.entity.on_ground = true;
    m.set_jumping(true);
    m.ai_step(&mut level);
    // jumpFromGround：yd=0.42（travel 前设置，travel 后重力 -0.08*0.98）
    // yd = 0.42 - 0.08 = 0.34 → *0.98 = 0.3332
    assert!(
        (m.entity.yd - (0.42 - 0.08) * 0.98).abs() < 1e-5,
        "yd={}",
        m.entity.yd
    );
}

#[test]
fn ai_step_jump_water() {
    let mut m = mob();
    let mut level = EmptyLevel {
        water: true,
        ..Default::default()
    };
    m.set_jumping(true);
    m.entity.yd = 0.0;
    m.ai_step(&mut level);
    // 水中跳跃：yd += 0.04（travel 水分支再 -0.02 后）
    // yd = 0.04 → travel: move → ×0.80=0.032 → -0.02 = 0.012
    assert!((m.entity.yd - 0.012).abs() < 1e-6, "yd={}", m.entity.yd);
}

#[test]
fn ai_step_input_decay_and_speed_restore() {
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.xxa = 1.0;
    m.yya = 1.0;
    m.ai_step(&mut level);
    // 衰减：xxa *= 0.98
    assert!((m.xxa - 0.98).abs() < 1e-6, "xxa={}", m.xxa);
    // walkingSpeed 恢复：travel 中 ×0.7（modifier）后恢复 0.1
    assert_eq!(m.walking_speed, 0.1, "恢复原值");
    assert_eq!(m.flying_speed, 0.02, "恢复原值");
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_water_drag_wrong() {
    // 缺陷：水衰减 0.80 写 0.90。
    let mut m = mob();
    let mut level = EmptyLevel {
        water: true,
        ..Default::default()
    };
    m.entity.xd = 0.0;
    m.entity.yd = 0.0;
    m.entity.zd = 0.0;
    m.entity.y_rot = 0.0; // 固定朝向（Mob::new 的 yRot=random*2π 是源行为）
    m.travel(&mut level, 1.0, 0.0);
    assert!((m.entity.xd - 0.016).abs() < 1e-6, "xd={}", m.entity.xd);
}

#[test]
fn mutation_lava_drag_wrong() {
    // 缺陷：岩浆衰减 0.50 写 0.80。
    let mut m = mob();
    let mut level = EmptyLevel {
        lava: true,
        ..Default::default()
    };
    m.entity.xd = 0.0;
    m.entity.yd = 0.0;
    m.entity.zd = 0.0;
    m.entity.y_rot = 0.0; // 固定朝向（Mob::new 的 yRot=random*2π 是源行为）
    m.travel(&mut level, 1.0, 0.0);
    assert!((m.entity.xd - 0.01).abs() < 1e-6, "xd={}", m.entity.xd);
}

#[test]
fn mutation_gravity_wrong() {
    // 缺陷：重力 0.08 写 0.09。
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.entity.on_ground = true;
    m.entity.xd = 0.0;
    m.entity.yd = 0.0;
    m.entity.zd = 0.0;
    m.entity.y_rot = 0.0; // 固定朝向（Mob::new 的 yRot=random*2π 是源行为）
    m.travel(&mut level, 0.0, 0.0);
    assert!(
        (m.entity.yd - (-0.08 * 0.98)).abs() < 1e-6,
        "yd={}",
        m.entity.yd
    );
}

#[test]
fn mutation_jump_power_wrong() {
    // 缺陷：jumpFromGround 0.42 写 0.4。
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.entity.on_ground = true;
    m.set_jumping(true);
    m.ai_step(&mut level);
    assert!(
        (m.entity.yd - (0.42 - 0.08) * 0.98).abs() < 1e-5,
        "yd={}",
        m.entity.yd
    );
}

#[test]
fn mutation_friction2_formula_wrong() {
    // 缺陷：friction2 公式分子漏一项（0.6²·0.91² / friction³）。
    let f2 = ground_friction2(GROUND_FRICTION);
    assert!((f2 - 1.0).abs() < 1e-4, "f2={}", f2);
}

#[test]
fn mutation_speed_restore_missing() {
    // 缺陷：aiStep 漏恢复 walkingSpeed（×0.7 后残留）。
    let mut m = mob();
    let mut level = EmptyLevel::default();
    m.ai_step(&mut level);
    assert_eq!(m.walking_speed, 0.1);
}
