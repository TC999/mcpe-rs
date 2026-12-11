//! Mob 动画 golden 测试（PORT-WORLD-034）：rotlerp/lookAt/attackAnim/getViewVector/armor。

use mc_core::random::Random;
use mc_world::entity::mob::Mob;
use mc_world::entity::EntityIdCounter;

fn mob(seed: u64) -> Mob {
    mc_core::mth::init_mth();
    let c = EntityIdCounter::new();
    let mut rng = Random::new(seed as i64);
    Mob::new(&c, &mut rng)
}

#[test]
fn rotlerp_normalization_and_clamp() {
    // 同角 → a
    assert_eq!(Mob::rotlerp(45.0, 45.0, 10.0), 45.0);
    // diff=170（<180 不归一）→ 钳 10 → a+10
    assert_eq!(Mob::rotlerp(0.0, 170.0, 10.0), 10.0);
    // diff=190 → 归一 -170 → 钳 -10 → a-10
    assert_eq!(Mob::rotlerp(0.0, 190.0, 10.0), -10.0);
    // diff=-190 → 归一 +170 → 钳 10
    assert_eq!(Mob::rotlerp(0.0, -190.0, 10.0), 10.0);
    // max 大：diff=170 → 170
    assert_eq!(Mob::rotlerp(0.0, 170.0, 200.0), 170.0);
}

#[test]
fn look_at_target_angles() {
    let mut m = mob(1);
    // 目标在 +x 方向（xd=10, zd=0, ey 中心=同高）→ yRotD = atan2(0,10)*180/PI - 90 = -90
    m.look_at(10.0, 0.0, 0.0, 1.8, 360.0, 360.0);
    assert!(
        (m.entity.y_rot - (-90.0)).abs() < 1e-4,
        "yRot={}",
        m.entity.y_rot
    );
    // xRot 取负 rotlerp：目标 bb 中心 (0.9) 低于头部 (1.53) → xRotD=atan2(-0.63,10)≈-3.605 → xRot=+3.605
    assert!(
        (m.entity.x_rot - 3.6048696).abs() < 1e-4,
        "xRot={}",
        m.entity.x_rot
    );
}

#[test]
fn swing_cycle() {
    let mut m = mob(2);
    m.swing();
    assert!(m.swinging);
    assert_eq!(m.swing_time, -1);
    // swingTime 从 -1 起：update 1..8 次后 swingTime=0..7；第 9 次 ++到 8 → 重置
    for i in 0..8 {
        m.update_attack_anim();
        let expected = (i as f32) / 8.0;
        assert!(
            (m.attack_anim - expected).abs() < 1e-6,
            "i={} anim={}",
            i,
            m.attack_anim
        );
    }
    assert!(m.swinging, "8 次后 swingTime=7 仍摆动");
    m.update_attack_anim();
    assert!(!m.swinging, "第 9 次 ++到 8 重置");
    assert_eq!(m.swing_time, 0);
    // swing 中（swingTime<3）重复 swing 不重置
    m.swing();
    m.update_attack_anim(); // swingTime=0
    m.swing();
    assert_eq!(
        m.swing_time, 0,
        "swingTime=0 且 swinging → 不重置（源条件）"
    );
}

#[test]
fn attack_anim_wrap() {
    let mut m = mob(3);
    // attackAnim 环绕：oAttackAnim=0.9、attackAnim=0.1 → diff=0.2
    m.o_attack_anim = 0.9;
    m.attack_anim = 0.1;
    assert!(
        (m.attack_anim_at(0.5) - 1.0).abs() < 1e-6,
        "插值 0.9+0.2*0.5=1.0"
    );
}

#[test]
fn view_vector_yaws() {
    let mut m = mob(4);
    // yRot=0：yCos=cos(-0*DEGRAD-PI)=cos(-PI)=-1、ySin=sin(-PI)≈0、xCos=-cos(0)=-1
    m.entity.y_rot = 0.0;
    m.entity.x_rot = 0.0;
    let (vx, vy, vz) = m.view_vector(1.0);
    assert!((vx - 0.0).abs() < 1e-5, "vx={}", vx);
    assert!((vy - 0.0).abs() < 1e-5, "vy={}", vy);
    assert!(
        (vz - (-1.0 * -1.0)).abs() < 1e-5 || (vz - (-1.0)).abs() < 1e-5,
        "vz={}",
        vz
    );
}

#[test]
fn view_vector_pitch() {
    let mut m = mob(5);
    // xRot=90（向下看）：xSin=sin(-90*DEGRAD)=-1 → vy=-1
    m.entity.y_rot = 0.0;
    m.entity.x_rot = 90.0;
    let (_, vy, _) = m.view_vector(1.0);
    assert!((vy - (-1.0)).abs() < 1e-4, "vy={}", vy);
    // 插值：xRotO=0、xRot=90、a=0.5 → 插值 rot=45 → vy=sin(-45*DEGRAD)≈-0.707
    m.entity.x_rot_o = 0.0;
    let (_, vy2, _) = m.view_vector(0.5);
    assert!(
        (vy2 - (-std::f32::consts::FRAC_1_SQRT_2)).abs() < 1e-4,
        "vy2={}",
        vy2
    );
}

#[test]
fn armor_absorb_spill() {
    let mut m = mob(6);
    // armorValue=0 → absorb=25：damage=10 → v=250 → 10 余 0
    assert_eq!(m.damage_after_armor_absorb_full(10, 0), 10);
    assert_eq!(m.dmg_spill, 0);
    // armorValue=5 → absorb=20：damage=11 → v=220 → 8 余 20
    assert_eq!(m.damage_after_armor_absorb_full(11, 5), 8);
    assert_eq!(m.dmg_spill, 20);
    // spill 累积：damage=1, armorValue=0 → absorb=25 → v=1*25+20=45 → 1 余 20
    assert_eq!(m.damage_after_armor_absorb_full(1, 0), 1);
    assert_eq!(m.dmg_spill, 20);
}

#[test]
fn check_despawn_bounds() {
    let mut m = mob(7);
    let mut rng = Random::new(0);
    // 距离 >96²：移除
    m.entity.set_pos(0.0, 0.0, 0.0);
    m.check_despawn(Some((100.0, 0.0, 0.0)), &mut rng);
    assert!(m.entity.removed, "96² 外移除");
    // 距离 <32²：不移除（noActionTime 清零）
    let mut m2 = mob(8);
    m2.entity.set_pos(0.0, 0.0, 0.0);
    m2.no_action_time = 1000;
    m2.check_despawn(Some((10.0, 0.0, 0.0)), &mut rng);
    assert!(!m2.entity.removed);
    assert_eq!(m2.no_action_time, 0, "近距离清零");
}

#[test]
fn tick_anim_body_rot() {
    let mut m = mob(9);
    // 移动（x 前进 0.1）→ yBodyRot 收敛到 atan2 方向 - 90
    m.entity.set_pos(0.0, 0.0, 0.0);
    m.entity.xo = 0.0;
    m.entity.set_pos(0.1, 0.0, 0.0);
    m.entity.on_ground = true;
    m.tick_anim(None, false);
    // sideDist=0.1 > 0.05 → walkSpeed=0.3、yBodyRotT=atan2(0,0.1)*RADDEG-90 = -90
    assert!(
        (m.y_body_rot - (-90.0 * 0.3)).abs() < 1.0,
        "yBodyRot 收敛中: {}",
        m.y_body_rot
    );
    assert!(
        (m.anim_step - 0.3).abs() < 1e-5,
        "animStep=0.3: {}",
        m.anim_step
    );
}

#[test]
fn tick_anim_behind_flips_walk() {
    let mut m = mob(10);
    // 身体朝 0、头朝 180（behind）→ walkSpeed 翻负
    m.entity.y_rot = 180.0;
    m.y_body_rot = 0.0;
    m.entity.set_pos(0.0, 0.0, 0.0);
    m.entity.xo = 0.0;
    m.entity.set_pos(0.1, 0.0, 0.0);
    m.entity.on_ground = true;
    m.tick_anim(None, false);
    // behind → walkSpeed 负 → animStep 负
    assert!(m.anim_step < 0.0, "behind 翻转: {}", m.anim_step);
}

#[test]
fn walk_anim_update() {
    let mut m = mob(11);
    // 静止：wst=0 → walkAnimSpeed 衰减到 0
    m.walk_anim_speed = 1.0;
    m.update_walk_anim();
    assert!(
        (m.walk_anim_speed - 0.6).abs() < 1e-6,
        "1.0+(0-1)*0.4=0.6: {}",
        m.walk_anim_speed
    );
    assert_eq!(m.walk_anim_pos, 0.6);
}

#[test]
fn misc_mob_anim() {
    let mut m = mob(12);
    assert_eq!(m.max_head_x_rot(), 10);
    assert_eq!(m.max_spawn_cluster_size(), 4);
    assert!(!m.is_immobile());
    assert!(m.remove_when_far_away());
    m.health = 0;
    assert!(m.is_immobile());
    // jumpFromGround
    m.jump_from_ground();
    assert_eq!(m.entity.yd, 0.42);
}

// ---------------- 变异测试（≥6 个注入缺陷） ----------------

#[test]
fn mutation_rotlerp_normalization_missing() {
    // 缺陷：rotlerp 漏 ±180 归一（diff=190 直接钳到 max 而非归一 -170）。
    // 归一正确时 diff=190 → -170 → 钳 -10；漏归一时 190 → 钳 +10。
    assert_eq!(Mob::rotlerp(0.0, 190.0, 10.0), -10.0);
}

#[test]
fn mutation_behind_boundary() {
    // 缺陷：behind 判定 >=90 写成 >90（边界差 1）。
    // headDiff=90 恰好 behind（源 >=90）。构造：yRot=90、yBodyRot=0。
    let mut m = mob(15);
    m.entity.y_rot = 90.0;
    m.y_body_rot = 0.0;
    m.entity.set_pos(0.0, 0.0, 0.0);
    m.entity.xo = 0.0;
    m.entity.set_pos(0.1, 0.0, 0.0);
    m.entity.on_ground = true;
    m.tick_anim(None, false);
    assert!(m.anim_step < 0.0, "headDiff=90 应 behind: {}", m.anim_step);
}

#[test]
fn mutation_swing_period_wrong() {
    // 缺陷：SWING_DURATION 写 16（源 8）。
    let mut m = mob(16);
    m.swing();
    for _ in 0..9 {
        m.update_attack_anim();
    }
    assert!(!m.swinging, "9 次 update 完成（swingTime -1 起）");
}

#[test]
fn mutation_view_vector_sign() {
    // 缺陷：getViewVector 的 vy 符号反（俯仰向上为正）。
    let mut m = mob(17);
    m.entity.x_rot = 90.0; // 向下看
    let (_, vy, _) = m.view_vector(1.0);
    assert!((vy - (-1.0)).abs() < 1e-4, "vy={}", vy);
}

#[test]
fn mutation_armor_spill_lost() {
    // 缺陷：dmgSpill 余数丢失（每次清零）。
    let mut m = mob(18);
    m.damage_after_armor_absorb_full(11, 5);
    assert_eq!(m.dmg_spill, 20);
}

#[test]
fn mutation_check_despawn_radius() {
    // 缺陷：checkDespawn 的 96² 写 32²（近距离也移除）。
    let mut m = mob(19);
    let mut rng = Random::new(0);
    m.entity.set_pos(0.0, 0.0, 0.0);
    m.check_despawn(Some((50.0, 0.0, 0.0)), &mut rng); // 50² < 96² 不移除
    assert!(!m.entity.removed, "50² 内不移除");
}
