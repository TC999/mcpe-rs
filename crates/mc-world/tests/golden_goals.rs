//! 具体 Goal + canMoveDirectly DDA golden 测试（PORT-WORLD-042）。
//!
//! 对拍基准：world/entity/ai/goal/{MeleeAttackGoal,RandomStrollGoal}.h、
//! goal/target/{TargetGoal,HurtByTargetGoal,NearestAttackableTargetGoal}.h、
//! ai/util/RandomPos.h、ai/PathNavigation.h:237-328（canMoveDirectly/canWalkOn/canWalkAbove）。

use mc_core::random::Random;
use mc_world::entity::mob::ai::goals::{
    HurtByTargetGoal, MeleeAttackGoal, NearestAttackableTargetGoal, RandomStrollGoal,
};
use mc_world::entity::mob::ai::{Goal, GoalContext, GoalLevel, GoalSelector, GoalTarget};
use mc_world::entity::mob::path_navigation::{NavigationLevel, PathNavigation};
use mc_world::entity::mob::Mob;
use mc_world::entity::EntityIdCounter;
use mc_world::pathfinder::binary_heap::Node;
use mc_world::pathfinder::path::Path;
use mc_world::pathfinder::path_finder::{PathFinder, PathFinderLevel};
use std::collections::BTreeMap;

/// 表驱动 Level：tile 1=实心、10=岩浆、8/9=水；实体与玩家按 id 表查询。
#[derive(Default)]
struct TestLevel {
    tiles: BTreeMap<(i32, i32, i32), i32>,
    mobs: BTreeMap<i32, GoalTarget>,
    players: Vec<GoalTarget>,
    hurts: Vec<(i32, i32, i32)>,
    sight: bool,
    values: BTreeMap<(i32, i32, i32), f32>,
}

impl TestLevel {
    fn flat_ground(&mut self) {
        for x in -4..24 {
            for z in -4..8 {
                self.tiles.insert((x, 63, z), 1);
            }
        }
    }
    fn set(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        self.tiles.insert((x, y, z), tile);
    }
}

impl PathFinderLevel for TestLevel {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        *self.tiles.get(&(x, y, z)).unwrap_or(&0)
    }
    fn get_data(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }
    fn material_blocks_motion(&self, tile: i32) -> bool {
        tile == 1
    }
    fn material_is_lava(&self, tile: i32) -> bool {
        tile == 10
    }
    fn is_water_tile(&self, tile: i32) -> bool {
        tile == 8 || tile == 9
    }
    fn is_fence_tile(&self, _tile: i32) -> bool {
        false
    }
    fn is_door_tile(&self, _tile: i32) -> Option<bool> {
        None
    }
    fn is_door_open(&self, _x: i32, _y: i32, _z: i32, _d: i32) -> bool {
        false
    }
    fn entity_in_water(&self, _x: i32, _y0: f32, _z: i32) -> bool {
        false
    }
}

impl NavigationLevel for TestLevel {
    fn entity_in_lava(&self, _x: f32, _y0: f32, _z: f32) -> bool {
        false
    }
}

impl GoalLevel for TestLevel {
    fn nearest_player(&self, x: f32, y: f32, z: f32, max_dist: f32) -> Option<GoalTarget> {
        let max_sqr = max_dist * max_dist;
        let mut best: Option<(f32, GoalTarget)> = None;
        for p in &self.players {
            let dx = p.x - x;
            let dy = p.y - y;
            let dz = p.z - z;
            let d = dx * dx + dy * dy + dz * dz;
            if max_dist >= 0.0 && d >= max_sqr {
                continue;
            }
            if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                best = Some((d, *p));
            }
        }
        best.map(|(_, t)| t)
    }
    fn mob_by_id(&self, entity_id: i32) -> Option<GoalTarget> {
        if entity_id == 0 {
            return None;
        }
        self.mobs.get(&entity_id).copied()
    }
    fn can_see(&self, _viewer: &Mob, _target: &GoalTarget) -> bool {
        self.sight
    }
    fn walk_target_value(&self, _mob: &Mob, x: i32, y: i32, z: i32) -> f32 {
        *self.values.get(&(x, y, z)).unwrap_or(&0.0)
    }
    fn hurt_target(&mut self, source_id: i32, target_id: i32, damage: i32) -> bool {
        self.hurts.push((source_id, target_id, damage));
        true
    }
}

fn make_mob(seed: i64) -> Mob {
    let counter = EntityIdCounter::new();
    let mut rng = Random::new(seed);
    let mut mob = Mob::new(&counter, &mut rng);
    mob.entity.on_ground = true;
    mob.entity.set_pos(0.5, 64.0, 0.5);
    mob
}

fn target(id: i32, x: f32, y: f32, z: f32) -> GoalTarget {
    GoalTarget {
        entity_id: id,
        x,
        y,
        z,
        bb_y0: y,
        bb_y1: y + 1.8,
        alive: true,
        is_player: false,
        invulnerable: false,
    }
}

// ─────────────── MeleeAttackGoal ───────────────

#[test]
fn melee_can_use_requires_target_and_path() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.mobs.insert(2, target(2, 5.5, 64.0, 0.5));
    let mut mob = make_mob(1);
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = MeleeAttackGoal::new(0.5, false, 0);

    {
        let mut ctx = GoalContext {
            mob: &mut mob,
            level: &mut level,
            navigation: &mut nav,
            path_finder: &mut pf,
        };
        assert!(!goal.can_use_ctx(&mut ctx), "无目标不得启动");
    }

    mob.attack_target_id = 2;
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(goal.can_use_ctx(&mut ctx), "有目标且有路 → 启动");
}

#[test]
fn melee_attack_type_nonzero_rejected() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.mobs.insert(2, target(2, 5.5, 64.0, 0.5));
    let mut mob = make_mob(1);
    mob.attack_target_id = 2;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = MeleeAttackGoal::new(0.5, false, 1);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(
        !goal.can_use_ctx(&mut ctx),
        "attackType!=0 对非玩家恒 false"
    );
}

#[test]
fn melee_tick_hurts_in_range_with_cooldown() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.mobs.insert(2, target(2, 1.0, 64.0, 0.5));
    let mut mob = make_mob(1);
    mob.attack_target_id = 2;
    mob.attack_damage = 4;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = MeleeAttackGoal::new(0.5, true, 0);
    {
        let mut ctx = GoalContext {
            mob: &mut mob,
            level: &mut level,
            navigation: &mut nav,
            path_finder: &mut pf,
        };
        assert!(goal.can_use_ctx(&mut ctx));
        goal.start_ctx(&mut ctx);
        goal.tick_ctx(&mut ctx);
        assert_eq!(goal.attack_time, 20, "命中后 attackTime=20");
        goal.tick_ctx(&mut ctx);
        assert_eq!(goal.attack_time, 19, "每 tick 递减 1");
        for _ in 0..18 {
            goal.tick_ctx(&mut ctx);
        }
        assert_eq!(goal.attack_time, 1, "冷却剩 1 tick");
        goal.tick_ctx(&mut ctx);
        assert_eq!(goal.attack_time, 20, "归零当 tick 立即再命中");
    }
    assert_eq!(level.hurts.len(), 2, "首 tick 命中 + 冷却结束后再命中");
    assert_eq!(level.hurts[0], (1, 2, 4), "伤害取 attackDamage");
}

#[test]
fn melee_out_of_range_no_hurt() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.mobs.insert(2, target(2, 8.0, 64.0, 0.5));
    let mut mob = make_mob(1);
    mob.attack_target_id = 2;
    mob.attack_damage = 4;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = MeleeAttackGoal::new(0.5, true, 0);
    {
        let mut ctx = GoalContext {
            mob: &mut mob,
            level: &mut level,
            navigation: &mut nav,
            path_finder: &mut pf,
        };
        assert!(goal.can_use_ctx(&mut ctx));
        goal.start_ctx(&mut ctx);
        goal.tick_ctx(&mut ctx);
        assert_eq!(goal.attack_time, 0, "未命中不消耗冷却");
    }
    assert!(level.hurts.is_empty(), "超出近战半径不命中");
}

// ─────────────── RandomStrollGoal ───────────────

fn seed_with_zero_roll() -> i64 {
    for seed in 0..100_000i64 {
        let mut r = Random::new(seed);
        if r.next_int_bounded(120) == 0 {
            return seed;
        }
    }
    panic!("找不到种子");
}

#[test]
fn stroll_no_action_gate() {
    let seed = seed_with_zero_roll();
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut mob = make_mob(seed);
    mob.no_action_time = 100;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = RandomStrollGoal::new(0.5);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(!goal.can_use_ctx(&mut ctx), "noActionTime >= 100 拒绝");
}

#[test]
fn stroll_random_interval_gate() {
    let mut seed = 0i64;
    loop {
        let mut r = Random::new(seed);
        if r.next_int_bounded(120) != 0 {
            break;
        }
        seed += 1;
    }
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut mob = make_mob(seed);
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = RandomStrollGoal::new(0.5);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(!goal.can_use_ctx(&mut ctx), "nextInt(120)!=0 拒绝");
}

#[test]
fn stroll_picks_best_walk_target_value() {
    let seed = seed_with_zero_roll();
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut r = Random::new(seed);
    assert_eq!(r.next_int_bounded(120), 0);
    let (bx, by, bz) = (0, 64, 0);
    let mut best = -99999.0f32;
    let (mut xb, mut yb, mut zb) = (0, 0, 0);
    let mut samples = Vec::new();
    for _ in 0..10 {
        let xt = r.next_int_bounded(20) - 10;
        let yt = r.next_int_bounded(14) - 7;
        let zt = r.next_int_bounded(20) - 10;
        let (x, y, z) = (bx + xt, by + yt, bz + zt);
        let value = (x * 100 + y * 10 + z) as f32;
        samples.push((x, y, z, value));
        if value > best {
            best = value;
            xb = x;
            yb = y;
            zb = z;
        }
    }
    for (x, y, z, v) in &samples {
        level.values.insert((*x, *y, *z), *v);
    }

    let mut mob = make_mob(seed);
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = RandomStrollGoal::new(0.5);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(goal.can_use_ctx(&mut ctx), "掷骰命中且采样有解");
    assert_eq!(
        goal.wanted(),
        (xb as f32, yb as f32, zb as f32),
        "取 walkTargetValue 最大的采样点"
    );
}

// ─────────────── 目标 goal ───────────────

#[test]
fn hurt_by_target_starts_and_stops() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.mobs.insert(7, target(7, 3.5, 64.0, 0.5));
    let mut mob = make_mob(1);
    mob.last_hurt_by_mob_id = 7;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = HurtByTargetGoal::new(false);
    {
        let mut ctx = GoalContext {
            mob: &mut mob,
            level: &mut level,
            navigation: &mut nav,
            path_finder: &mut pf,
        };
        assert!(goal.can_use_ctx(&mut ctx));
        goal.start_ctx(&mut ctx);
        assert_eq!(ctx.mob.attack_target_id, 7, "start 设置攻击目标");
        assert!(goal.can_continue_to_use_ctx(&mut ctx));
        goal.stop_ctx(&mut ctx);
        assert_eq!(ctx.mob.attack_target_id, 0, "stop 清空目标");
    }
}

#[test]
fn target_goal_requires_vertical_overlap() {
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut high = target(7, 3.5, 70.0, 0.5);
    high.bb_y0 = 70.0;
    high.bb_y1 = 71.8;
    level.mobs.insert(7, high);
    let mut mob = make_mob(1);
    mob.last_hurt_by_mob_id = 7;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = HurtByTargetGoal::new(false);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(!goal.can_use_ctx(&mut ctx), "垂直不相交不得锁定");
}

#[test]
fn nearest_attackable_skips_invulnerable_player() {
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut player = target(9, 3.5, 64.0, 0.5);
    player.is_player = true;
    player.invulnerable = true;
    level.players.push(player);
    let mut mob = make_mob(1);
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = NearestAttackableTargetGoal::new(1, 16.0, 0, false);
    {
        let mut ctx = GoalContext {
            mob: &mut mob,
            level: &mut level,
            navigation: &mut nav,
            path_finder: &mut pf,
        };
        assert!(
            !goal.can_use_ctx(&mut ctx),
            "allowInvulnerable=false 跳过无敌玩家"
        );
    }
    level.players[0].invulnerable = false;
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(goal.can_use_ctx(&mut ctx), "非无敌玩家可锁定");
    goal.start_ctx(&mut ctx);
    assert_eq!(mob.attack_target_id, 9);
}

#[test]
fn nearest_attackable_must_see_gate() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.players.push(target(9, 3.5, 64.0, 0.5));
    level.sight = false;
    let mut mob = make_mob(1);
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = NearestAttackableTargetGoal::new(1, 16.0, 0, true);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(!goal.can_use_ctx(&mut ctx), "mustSee 且看不见 → 拒绝");
}

// ─────────────── canMoveDirectly DDA 平滑 ───────────────

fn nav_with_nodes(nodes: &[(i32, i32, i32)]) -> PathNavigation {
    let mut nav = PathNavigation::new(16.0);
    let ns: Vec<Node> = nodes
        .iter()
        .map(|&(x, y, z)| Node::new(x as i16, y as i16, z as i16))
        .collect();
    let mut p = Path::new();
    p.copy_nodes(&ns);
    let mob = make_mob(1);
    nav.move_to_path(&mut p, 0.5, &mob);
    nav
}

#[test]
fn dda_smooths_straight_line() {
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut nav = nav_with_nodes(&[(1, 64, 0), (2, 64, 0), (3, 64, 0), (4, 64, 0)]);
    let mut mob = make_mob(1);
    nav.tick(&mut mob, true, false, false, &level);
    let idx = nav.path.as_ref().unwrap().index();
    assert_eq!(idx, 3, "直线可直接走到 firstElevation-1（=末节点）");
}

#[test]
fn dda_stops_before_wall() {
    let mut level = TestLevel::default();
    level.flat_ground();
    // 墙在 x=3：平滑最多走到节点 1（pos 2.5），节点 2/3 需穿墙 → 拒绝
    level.set(3, 64, 0, 1);
    let mut nav = nav_with_nodes(&[(1, 64, 0), (2, 64, 0), (3, 64, 0), (4, 64, 0)]);
    let mut mob = make_mob(1);
    nav.tick(&mut mob, true, false, false, &level);
    let idx = nav.path.as_ref().unwrap().index();
    assert_eq!(idx, 1, "只能直接走到墙前节点 1（无平滑时为 0）");
}

#[test]
fn dda_rejects_water_and_lava() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.set(1, 63, 0, 8);
    let mut nav = nav_with_nodes(&[(1, 64, 0)]);
    let mut mob = make_mob(1);
    nav.tick(&mut mob, true, false, false, &level);
    assert_eq!(nav.path.as_ref().unwrap().index(), 0, "水上方不可直接走");

    let mut level2 = TestLevel::default();
    level2.flat_ground();
    level2.set(1, 63, 0, 10);
    let mut nav2 = nav_with_nodes(&[(1, 64, 0)]);
    nav2.tick(&mut mob, true, false, false, &level2);
    assert_eq!(nav2.path.as_ref().unwrap().index(), 0, "岩浆上方不可直接走");
}

#[test]
fn waypoint_radius_skips_reached_node() {
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut nav = nav_with_nodes(&[(0, 64, 0), (5, 64, 0)]);
    let mut mob = make_mob(1);
    nav.tick(&mut mob, true, false, false, &level);
    assert!(
        nav.path.as_ref().unwrap().index() >= 1,
        "已到达的 waypoint 跳过"
    );
}

#[test]
fn stuck_detection_stops_after_100_ticks() {
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut nav = nav_with_nodes(&[(1, 64, 0), (2, 64, 0)]);
    let mut mob = make_mob(1);
    for _ in 0..101 {
        nav.tick(&mut mob, true, false, false, &level);
    }
    assert!(
        nav.path.is_none(),
        "stuck 检测（>100 tick 且位移<1.5）清空路径"
    );
}

// ─────────────── 变异测试 ───────────────

#[test]
fn mutation_melee_radius_uses_bbwidth_times_two() {
    let mut level = TestLevel::default();
    level.flat_ground();
    level.mobs.insert(2, target(2, 1.7, 64.0, 0.5));
    let mut mob = make_mob(1);
    mob.attack_target_id = 2;
    mob.attack_damage = 3;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = MeleeAttackGoal::new(0.5, true, 0);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(goal.can_use_ctx(&mut ctx));
    goal.tick_ctx(&mut ctx);
    assert_eq!(
        level.hurts.len(),
        1,
        "距离 1.2 恰好命中 → 半径按 (bbWidth*2)² = 1.44"
    );
}

#[test]
fn mutation_target_goal_self_excluded() {
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut mob = make_mob(1);
    let self_id = mob.entity.entity_id;
    level.mobs.insert(self_id, target(self_id, 0.5, 64.0, 0.5));
    mob.last_hurt_by_mob_id = self_id;
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut goal = HurtByTargetGoal::new(false);
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    assert!(!goal.can_use_ctx(&mut ctx), "不得把自己当目标");
}

#[test]
fn mutation_can_move_directly_rejects_zero_distance() {
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut nav = nav_with_nodes(&[(0, 64, 0)]);
    let mut mob = make_mob(1);
    nav.tick(&mut mob, true, false, false, &level);
    let idx = nav.path.as_ref().unwrap().index();
    assert!(idx <= 1, "零距离不触发 canMoveDirectly 平滑");
}

#[test]
fn mutation_goal_selector_flags_still_enforced_with_ctx() {
    struct FixedGoal {
        flags: i32,
        started: usize,
    }
    impl Goal for FixedGoal {
        fn can_use(&mut self) -> bool {
            true
        }
        fn required_control_flags(&self) -> i32 {
            self.flags
        }
        fn set_required_control_flags(&mut self, flags: i32) {
            self.flags = flags;
        }
        fn start(&mut self) {
            self.started += 1;
        }
    }
    let mut level = TestLevel::default();
    level.flat_ground();
    let mut mob = make_mob(1);
    let mut nav = PathNavigation::new(16.0);
    let mut pf = PathFinder::new();
    let mut sel = GoalSelector::new();
    sel.add_goal(
        1,
        Box::new(FixedGoal {
            flags: 1,
            started: 0,
        }),
    );
    sel.add_goal(
        2,
        Box::new(FixedGoal {
            flags: 1,
            started: 0,
        }),
    );
    let mut ctx = GoalContext {
        mob: &mut mob,
        level: &mut level,
        navigation: &mut nav,
        path_finder: &mut pf,
    };
    sel.tick_ctx(&mut ctx);
    assert!(sel.is_using(0));
    assert!(!sel.is_using(1), "同 flags 只允许一个 goal 使用");
}
