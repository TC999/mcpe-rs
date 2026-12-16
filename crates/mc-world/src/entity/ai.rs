//! MoveControl 与 GoalSelector（PORT-WORLD-041）。
//!
//! 源 world/entity/ai/control/MoveControl.cpp + goal/Goal.h + goal/GoalSelector.h。

use super::path_navigation::{NavigationLevel, PathNavigation};
use super::Mob;
use crate::pathfinder::path_finder::{PathFinder, PathFinderLevel};
use mc_core::mth;

/// 源 MoveControl::MAX_TURN（MoveControl.cpp:4）。
pub const MOVE_MAX_TURN: f32 = 30.0;
/// 源 MIN_SPEED（:6）：0.0005；MIN_SPEED_SQR = 平方。
pub const MIN_SPEED: f32 = 0.0005;
pub const MIN_SPEED_SQR: f32 = MIN_SPEED * MIN_SPEED;

/// 源 MoveControl（MoveControl.h:10-15）。
#[derive(Debug, Clone, Default)]
pub struct MoveControl {
    pub wanted_x: f32,
    pub wanted_y: f32,
    pub wanted_z: f32,
    pub speed: f32,
    has_wanted: bool,
}

/// tick 结果（跳请求经 JumpControl 语义）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveTick {
    NoWanted,
    TooSlow,
    Moved { jump_requested: bool },
}

impl MoveControl {
    /// 源构造（:10-17）：wanted = mob 当前位置。
    pub fn new(mob: &Mob) -> Self {
        MoveControl {
            wanted_x: mob.entity.x,
            wanted_y: mob.entity.y,
            wanted_z: mob.entity.z,
            speed: 0.0,
            has_wanted: false,
        }
    }

    /// 源 hasWanted（:19-21）。
    pub fn has_wanted(&self) -> bool {
        self.has_wanted
    }

    /// 源 getSpeed（:23-25）。
    pub fn get_speed(&self) -> f32 {
        self.speed
    }

    /// 源 setWantedPosition（:27-34）。
    pub fn set_wanted_position(&mut self, x: f32, y: f32, z: f32, speed: f32) {
        self.wanted_x = x;
        self.wanted_y = y;
        self.wanted_z = z;
        self.speed = speed;
        self.has_wanted = true;
    }

    /// 源 tick()（:36-55）。
    pub fn tick(&mut self, mob: &mut Mob) -> MoveTick {
        // 源 :37 mob->setYya(0)
        mob.yya = 0.0;
        if !self.has_wanted {
            return MoveTick::NoWanted;
        }
        self.has_wanted = false;

        let y_floor = mth::floor(mob.entity.bb.y0 + 0.5) as f32;
        let xd = self.wanted_x - mob.entity.x;
        let zd = self.wanted_z - mob.entity.z;
        let yd = self.wanted_y - y_floor;
        let dd = xd * xd + yd * yd + zd * zd;
        if dd < MIN_SPEED_SQR {
            return MoveTick::TooSlow;
        }

        let y_rot_d = (mth::atan2(zd, xd) * 180.0 / mth::PI) - 90.0;
        mob.entity.y_rot = Mob::rotlerp(mob.entity.y_rot, y_rot_d, MOVE_MAX_TURN);
        // 源 :52 mob->setSpeed(speed)：ai_speed=speed 且 yya=speed
        mob.ai_speed = self.speed;
        mob.yya = self.speed;

        // 源 :54：yd > 0 且水平距 < 1 → JumpControl.jump()
        let jump_requested = yd > 0.0 && xd * xd + zd * zd < 1.0;
        MoveTick::Moved { jump_requested }
    }
}

/// 实体目标快照（源 getTarget()/getLastHurtByMob()/getNearestPlayer() 的公共字段）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GoalTarget {
    pub entity_id: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub bb_y0: f32,
    pub bb_y1: f32,
    pub alive: bool,
    pub is_player: bool,
    pub invulnerable: bool,
}

/// Level 实体查询钩子（源 Level::getNearestPlayer / getMob / canSee）。
pub trait GoalLevel: NavigationLevel {
    /// 源 Level::getNearestPlayer(x, y, z, maxDist)；maxDist < 0 表示不限。
    fn nearest_player(&self, x: f32, y: f32, z: f32, max_dist: f32) -> Option<GoalTarget>;
    /// 源 Level::getMob(entityId)。
    fn mob_by_id(&self, entity_id: i32) -> Option<GoalTarget>;
    /// 源 Mob::canSee(target)（射线无阻挡）。
    fn can_see(&self, viewer: &Mob, target: &GoalTarget) -> bool {
        let _ = (viewer, target);
        true
    }
    /// 源 getWalkTargetValue（getBrightness 的 level 部分）。
    fn walk_target_value(&self, _mob: &Mob, _x: i32, _y: i32, _z: i32) -> f32 {
        0.0
    }
    /// 源 Mob::doHurtTarget(target)：对目标实体造成伤害。
    fn hurt_target(&mut self, _source_id: i32, _target_id: i32, _damage: i32) -> bool {
        false
    }
}

/// 目标 goal 所需的上下文（mob + level 查询 + 导航状态）。
pub struct GoalContext<'a> {
    pub mob: &'a mut Mob,
    pub level: &'a mut dyn GoalLevel,
    pub navigation: &'a mut PathNavigation,
    pub path_finder: &'a mut PathFinder,
}

/// `GoalSelector::tick` 有上下文版本使用的 trait 扩展；无上下文方法默认沿用旧签名，
/// 保证 PORT-WORLD-041 的纯逻辑 goal 与测试保持兼容。
pub trait Goal {
    fn can_use(&mut self) -> bool;

    /// 源默认 = canUse()。
    fn can_continue_to_use(&mut self) -> bool {
        self.can_use()
    }

    /// 源默认 true。
    fn can_interrupt(&mut self) -> bool {
        true
    }

    fn start(&mut self) {}
    fn stop(&mut self) {}
    fn tick(&mut self) {}

    fn required_control_flags(&self) -> i32;

    /// 源私有字段 setter（实现方保存并经 required_control_flags 返回）。
    fn set_required_control_flags(&mut self, flags: i32);

    /// 带上下文变体；默认回退到无上下文方法（兼容 041 的纯逻辑 goal）。
    fn can_use_ctx(&mut self, _ctx: &mut GoalContext<'_>) -> bool {
        self.can_use()
    }
    fn can_continue_to_use_ctx(&mut self, _ctx: &mut GoalContext<'_>) -> bool {
        self.can_continue_to_use()
    }
    fn start_ctx(&mut self, _ctx: &mut GoalContext<'_>) {
        self.start();
    }
    fn stop_ctx(&mut self, _ctx: &mut GoalContext<'_>) {
        self.stop();
    }
    fn tick_ctx(&mut self, _ctx: &mut GoalContext<'_>) {
        self.tick();
    }
}

/// 源 GoalSelector::InternalGoal（GoalSelector.h:6-28）。
struct InternalGoal {
    prio: i32,
    is_using: bool,
    goal: Box<dyn Goal>,
}

impl InternalGoal {
    fn new(prio: i32, goal: Box<dyn Goal>) -> Self {
        InternalGoal {
            prio,
            is_using: false,
            goal,
        }
    }
}

/// 源 GoalSelector（GoalSelector.h:31-102）。
#[derive(Default)]
pub struct GoalSelector {
    goals: Vec<InternalGoal>,
}

impl GoalSelector {
    pub fn new() -> Self {
        GoalSelector::default()
    }

    /// 源 addGoal（:31-33）。
    pub fn add_goal(&mut self, prio: i32, goal: Box<dyn Goal>) {
        self.goals.push(InternalGoal::new(prio, goal));
    }

    /// 源 tick()（:35-75）。
    pub fn tick(&mut self) {
        let mut to_start: Vec<usize> = Vec::new();

        for i in 0..self.goals.len() {
            let is_using = self.goals[i].is_using;

            if is_using {
                let continue_ok = self.goals[i].goal.can_continue_to_use();
                let system_ok = self.can_use_in_system(i);
                if !system_ok || !continue_ok {
                    self.goals[i].goal.stop();
                    self.goals[i].is_using = false;
                } else {
                    continue;
                }
            }

            let system_ok = self.can_use_in_system(i);
            let can_use = system_ok && self.goals[i].goal.can_use();
            if !can_use {
                continue;
            }

            to_start.push(i);
            self.goals[i].is_using = true;
        }

        // 源 :61-65 toStart 统一 start
        for &i in &to_start {
            self.goals[i].goal.start();
        }

        // 源 :68-74 使用中 tick
        for goal in self.goals.iter_mut() {
            if goal.is_using {
                goal.goal.tick();
            }
        }
    }

    /// 带上下文的 tick（042）：调度顺序与 `tick` 完全一致，仅把判定/回调转交 `_ctx`。
    pub fn tick_ctx(&mut self, ctx: &mut GoalContext<'_>) {
        let mut to_start: Vec<usize> = Vec::new();

        for i in 0..self.goals.len() {
            let is_using = self.goals[i].is_using;

            if is_using {
                let continue_ok = self.goals[i].goal.can_continue_to_use_ctx(ctx);
                let system_ok = self.can_use_in_system(i);
                if !system_ok || !continue_ok {
                    self.goals[i].goal.stop_ctx(ctx);
                    self.goals[i].is_using = false;
                } else {
                    continue;
                }
            }

            if !self.can_use_in_system(i) {
                continue;
            }
            if !self.goals[i].goal.can_use_ctx(ctx) {
                continue;
            }

            to_start.push(i);
            self.goals[i].is_using = true;
        }

        for &i in &to_start {
            self.goals[i].goal.start_ctx(ctx);
        }

        for goal in self.goals.iter_mut() {
            if goal.is_using {
                goal.goal.tick_ctx(ctx);
            }
        }
    }

    /// 源 canUseInSystem（:81-94）。idx 为候选 goal 的下标。
    fn can_use_in_system(&mut self, idx: usize) -> bool {
        let goal_prio = self.goals[idx].prio;
        for i in 0..self.goals.len() {
            if i == idx {
                continue;
            }
            let ig_prio = self.goals[i].prio;
            let ig_is_using = self.goals[i].is_using;
            if goal_prio >= ig_prio {
                if ig_is_using && !self.can_co_exist(idx, i) {
                    return false;
                }
            } else if ig_is_using {
                let interrupt = self.goals[i].goal.can_interrupt();
                if !interrupt {
                    return false;
                }
            }
        }
        true
    }

    /// 源 canCoExist（:96-98）：flags 按位与 == 0。
    fn can_co_exist(&self, a: usize, b: usize) -> bool {
        (self.goals[a].goal.required_control_flags() & self.goals[b].goal.required_control_flags())
            == 0
    }

    /// 测试/调试：goal 使用状态。
    pub fn is_using(&self, idx: usize) -> bool {
        self.goals[idx].is_using
    }

    /// 测试/调试：goal 数。
    pub fn goal_count(&self) -> usize {
        self.goals.len()
    }
}

/// 具体 goal 实现（PORT-WORLD-042）：RandomStroll / MeleeAttack / HurtBy / NearestAttackable。
/// 目标查询与导航按源 GoalSelector 的调用上下文注入；行为规格见 042 任务卡。
pub mod goals {
    use super::*;
    use crate::pathfinder::path::Path;

    /// 源 Control flags（Control.h）：Move=1, Look=2, Jump=4, Target=1（TargetGoal 独立标志位）。
    pub const MOVE_FLAG: i32 = 1;
    pub const LOOK_FLAG: i32 = 2;
    pub const TARGET_FLAG: i32 = 1;

    fn level_ref<'a>(level: &'a dyn GoalLevel) -> LevelRef<'a> {
        LevelRef(level)
    }

    /// 把 `GoalLevel` trait object 适配回 `NavigationLevel` / `PathFinderLevel`。
    pub struct LevelRef<'a>(pub &'a dyn GoalLevel);
    impl PathFinderLevel for LevelRef<'_> {
        fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
            self.0.get_tile(x, y, z)
        }
        fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
            self.0.get_data(x, y, z)
        }
        fn material_blocks_motion(&self, tile_id: i32) -> bool {
            self.0.material_blocks_motion(tile_id)
        }
        fn material_is_lava(&self, tile_id: i32) -> bool {
            self.0.material_is_lava(tile_id)
        }
        fn is_water_tile(&self, tile_id: i32) -> bool {
            self.0.is_water_tile(tile_id)
        }
        fn is_fence_tile(&self, tile_id: i32) -> bool {
            self.0.is_fence_tile(tile_id)
        }
        fn is_door_tile(&self, tile_id: i32) -> Option<bool> {
            self.0.is_door_tile(tile_id)
        }
        fn is_door_open(&self, x: i32, y: i32, z: i32, data: i32) -> bool {
            self.0.is_door_open(x, y, z, data)
        }
        fn entity_in_water(&self, x: i32, y0: f32, z: i32) -> bool {
            self.0.entity_in_water(x, y0, z)
        }
    }
    impl NavigationLevel for LevelRef<'_> {
        fn entity_in_lava(&self, x: f32, y0: f32, z: f32) -> bool {
            self.0.entity_in_lava(x, y0, z)
        }
    }

    /// 源 RandomStrollGoal（RandomStrollGoal.h:15-51）+ RandomPos::getPos（RandomPos.h:12-68）。
    pub struct RandomStrollGoal {
        pub speed: f32,
        wanted_x: f32,
        wanted_y: f32,
        wanted_z: f32,
        flags: i32,
    }
    impl RandomStrollGoal {
        pub fn new(speed: f32) -> Self {
            RandomStrollGoal {
                speed,
                wanted_x: 0.0,
                wanted_y: 0.0,
                wanted_z: 0.0,
                flags: MOVE_FLAG,
            }
        }
        pub fn wanted(&self) -> (f32, f32, f32) {
            (self.wanted_x, self.wanted_y, self.wanted_z)
        }
    }
    impl Goal for RandomStrollGoal {
        fn can_use(&mut self) -> bool {
            false
        }
        fn can_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            if ctx.mob.no_action_time >= 20 * 5 {
                return false;
            }
            if ctx.mob.random.next_int_bounded(120) != 0 {
                return false;
            }
            // 源 RandomPos::getPos(pos, mob, 10, 7)：10 次采样取 walkTargetValue 最大。
            let mut has_best = false;
            let mut best = -99999.0f32;
            let (mut xb, mut yb, mut zb) = (0, 0, 0);
            let base_x = mth::floor(ctx.mob.entity.x);
            let base_y = mth::floor(ctx.mob.entity.y);
            let base_z = mth::floor(ctx.mob.entity.z);
            for _ in 0..10 {
                let xt = ctx.mob.random.next_int_bounded(20) - 10;
                let yt = ctx.mob.random.next_int_bounded(14) - 7;
                let zt = ctx.mob.random.next_int_bounded(20) - 10;
                let x = xt + base_x;
                let y = yt + base_y;
                let z = zt + base_z;
                let value = ctx.level.walk_target_value(ctx.mob, x, y, z);
                if value > best {
                    best = value;
                    xb = x;
                    yb = y;
                    zb = z;
                    has_best = true;
                }
            }
            if !has_best {
                return false;
            }
            self.wanted_x = xb as f32;
            self.wanted_y = yb as f32;
            self.wanted_z = zb as f32;
            true
        }
        fn can_continue_to_use(&mut self) -> bool {
            false
        }
        fn can_continue_to_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            !ctx.navigation.is_done()
        }
        fn start(&mut self) {}
        fn start_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            let lvl = level_ref(&*ctx.level);
            let mut scratch = Path::new();
            let in_water = ctx.level.entity_in_water(
                mth::floor(ctx.mob.entity.x),
                ctx.mob.entity.bb.y0,
                mth::floor(ctx.mob.entity.z),
            );
            ctx.navigation.move_to(
                &lvl,
                ctx.path_finder,
                ctx.mob,
                &mut scratch,
                in_water,
                self.wanted_x,
                self.wanted_y,
                self.wanted_z,
                self.speed,
            );
        }
        fn stop(&mut self) {}
        fn tick(&mut self) {}
        fn required_control_flags(&self) -> i32 {
            self.flags
        }
        fn set_required_control_flags(&mut self, flags: i32) {
            self.flags = flags;
        }
    }

    /// 源 MeleeAttackGoal（MeleeAttackGoal.h:14-92）。
    pub struct MeleeAttackGoal {
        pub speed: f32,
        pub track_target: bool,
        pub attack_type: i32,
        pub attack_time: i32,
        target_id: i32,
        path: Option<Path>,
        flags: i32,
    }
    impl MeleeAttackGoal {
        pub fn new(speed: f32, track_target: bool, attack_type: i32) -> Self {
            MeleeAttackGoal {
                speed,
                track_target,
                attack_type,
                attack_time: 0,
                target_id: 0,
                path: None,
                flags: MOVE_FLAG | LOOK_FLAG,
            }
        }
        fn resolve_target(&mut self, ctx: &GoalContext<'_>) -> Option<GoalTarget> {
            let t = ctx.level.mob_by_id(ctx.mob.attack_target_id)?;
            if self.attack_type != 0 {
                return None;
            }
            Some(t)
        }
        fn create_path_to(&mut self, ctx: &mut GoalContext<'_>, target: &GoalTarget) -> bool {
            let lvl = level_ref(&*ctx.level);
            let mut p = Path::new();
            let in_water = ctx.level.entity_in_water(
                mth::floor(ctx.mob.entity.x),
                ctx.mob.entity.bb.y0,
                mth::floor(ctx.mob.entity.z),
            );
            if !ctx.navigation.can_update_path(&lvl, ctx.mob) {
                return false;
            }
            ctx.path_finder.can_open_doors = ctx.navigation.can_open_doors;
            ctx.path_finder.avoid_water = ctx.navigation.avoid_water;
            ctx.path_finder.find_path(
                &mut p,
                &lvl,
                ctx.mob.entity.bb.x0,
                ctx.mob.entity.bb.z0,
                ctx.mob.entity.bb.y0,
                ctx.mob.entity.bb_width,
                ctx.mob.entity.bb_height,
                ctx.mob.entity.x,
                ctx.mob.entity.bb.y0 + 0.5,
                ctx.mob.entity.z,
                in_water,
                target.x + 0.5,
                target.bb_y0 + 0.5,
                target.z + 0.5,
                ctx.navigation.max_dist,
            );
            if p.is_empty() {
                self.path = None;
                return false;
            }
            self.path = Some(p);
            true
        }
    }
    impl Goal for MeleeAttackGoal {
        fn can_use(&mut self) -> bool {
            false
        }
        fn can_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            let Some(target) = self.resolve_target(ctx) else {
                return false;
            };
            self.target_id = target.entity_id;
            self.create_path_to(ctx, &target)
        }
        fn can_continue_to_use(&mut self) -> bool {
            false
        }
        fn can_continue_to_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            let Some(target) = self.resolve_target(ctx) else {
                return false;
            };
            self.target_id = target.entity_id;
            if !self.track_target {
                return !ctx.navigation.is_done();
            }
            true
        }
        fn start(&mut self) {}
        fn start_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            if let Some(mut p) = self.path.take() {
                ctx.navigation.move_to_path(&mut p, self.speed, ctx.mob);
            }
        }
        fn stop(&mut self) {}
        fn stop_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            self.target_id = 0;
            ctx.navigation.stop();
        }
        fn tick(&mut self) {}
        fn tick_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            let Some(target) = ctx.level.mob_by_id(self.target_id) else {
                return;
            };
            if self.track_target || ctx.level.can_see(ctx.mob, &target) {
                let lvl = level_ref(&*ctx.level);
                let mut scratch = Path::new();
                let in_water = ctx.level.entity_in_water(
                    mth::floor(ctx.mob.entity.x),
                    ctx.mob.entity.bb.y0,
                    mth::floor(ctx.mob.entity.z),
                );
                ctx.navigation.move_to(
                    &lvl,
                    ctx.path_finder,
                    ctx.mob,
                    &mut scratch,
                    in_water,
                    target.x + 0.5,
                    target.bb_y0 + 0.5,
                    target.z + 0.5,
                    self.speed,
                );
            }
            self.attack_time = (self.attack_time - 1).max(0);
            let melee_radius_sqr =
                (ctx.mob.entity.bb_width * 2.0) * (ctx.mob.entity.bb_width * 2.0);
            if ctx
                .mob
                .entity
                .distance_to_sqr(target.x, target.bb_y0, target.z)
                > melee_radius_sqr
            {
                return;
            }
            if self.attack_time > 0 {
                return;
            }
            self.attack_time = 20;
            ctx.mob.swing();
            let source_id = ctx.mob.entity.entity_id;
            let damage = ctx.mob.attack_damage;
            ctx.level.hurt_target(source_id, target.entity_id, damage);
        }
        fn required_control_flags(&self) -> i32 {
            self.flags
        }
        fn set_required_control_flags(&mut self, flags: i32) {
            self.flags = flags;
        }
    }

    /// 源 TargetGoal 基类（TargetGoal.h:13-55）。
    pub struct TargetGoal {
        pub within: f32,
        pub must_see: bool,
        target_id: i32,
        flags: i32,
    }
    impl TargetGoal {
        pub fn new(within: f32, must_see: bool) -> Self {
            TargetGoal {
                within,
                must_see,
                target_id: 0,
                flags: TARGET_FLAG,
            }
        }
        fn can_continue_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            let Some(t) = ctx.level.mob_by_id(ctx.mob.attack_target_id) else {
                return false;
            };
            if !t.alive {
                return false;
            }
            let dx = ctx.mob.entity.x - t.x;
            let dy = ctx.mob.entity.y - t.y;
            let dz = ctx.mob.entity.z - t.z;
            if dx * dx + dy * dy + dz * dz > self.within * self.within {
                return false;
            }
            if self.must_see && !ctx.level.can_see(ctx.mob, &t) {
                return false;
            }
            true
        }
        fn can_attack(
            &self,
            ctx: &GoalContext<'_>,
            target: &GoalTarget,
            allow_invulnerable: bool,
        ) -> bool {
            if target.entity_id == ctx.mob.entity.entity_id {
                return false;
            }
            if !target.alive {
                return false;
            }
            if target.bb_y1 <= ctx.mob.entity.bb.y0 || target.bb_y0 >= ctx.mob.entity.bb.y1 {
                return false;
            }
            if target.is_player && !allow_invulnerable && target.invulnerable {
                return false;
            }
            if self.must_see && !ctx.level.can_see(ctx.mob, target) {
                return false;
            }
            true
        }
        fn stop_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            ctx.mob.attack_target_id = 0;
        }
        fn fields(&self) -> (&f32, &bool, &i32) {
            (&self.within, &self.must_see, &self.flags)
        }
    }

    /// 源 HurtByTargetGoal（HurtByTargetGoal.h:9-39）。
    pub struct HurtByTargetGoal {
        base: TargetGoal,
        pub alert_same_type: bool,
    }
    impl HurtByTargetGoal {
        pub fn new(alert_same_type: bool) -> Self {
            HurtByTargetGoal {
                base: TargetGoal::new(16.0, false),
                alert_same_type,
            }
        }
    }
    impl Goal for HurtByTargetGoal {
        fn can_use(&mut self) -> bool {
            false
        }
        fn can_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            let Some(t) = ctx.level.mob_by_id(ctx.mob.last_hurt_by_mob_id) else {
                return false;
            };
            self.base.target_id = t.entity_id;
            self.base.can_attack(ctx, &t, true)
        }
        fn can_continue_to_use(&mut self) -> bool {
            false
        }
        fn can_continue_to_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            self.base.can_continue_ctx(ctx)
        }
        fn start(&mut self) {}
        fn start_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            ctx.mob.attack_target_id = self.base.target_id;
        }
        fn stop(&mut self) {}
        fn stop_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            self.base.stop_ctx(ctx);
        }
        fn tick(&mut self) {}
        fn required_control_flags(&self) -> i32 {
            self.base.flags
        }
        fn set_required_control_flags(&mut self, flags: i32) {
            self.base.flags = flags;
        }
    }

    /// 源 NearestAttackableTargetGoal（NearestAttackableTargetGoal.h:11-40）。
    pub struct NearestAttackableTargetGoal {
        base: TargetGoal,
        pub target_type: i32,
        pub random_interval: i32,
        target_id: i32,
    }
    impl NearestAttackableTargetGoal {
        pub fn new(target_type: i32, within: f32, random_interval: i32, must_see: bool) -> Self {
            NearestAttackableTargetGoal {
                base: TargetGoal::new(within, must_see),
                target_type,
                random_interval,
                target_id: 0,
            }
        }
    }
    impl Goal for NearestAttackableTargetGoal {
        fn can_use(&mut self) -> bool {
            false
        }
        fn can_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            if self.random_interval > 0
                && ctx.mob.random.next_int_bounded(self.random_interval) != 0
            {
                return false;
            }
            let mut potential = None;
            if self.target_type == 1 {
                potential = ctx.level.nearest_player(
                    ctx.mob.entity.x,
                    ctx.mob.entity.y,
                    ctx.mob.entity.z,
                    self.base.within,
                );
            }
            let Some(t) = potential else {
                return false;
            };
            if !self.base.can_attack(ctx, &t, false) {
                return false;
            }
            self.target_id = t.entity_id;
            true
        }
        fn can_continue_to_use(&mut self) -> bool {
            false
        }
        fn can_continue_to_use_ctx(&mut self, ctx: &mut GoalContext<'_>) -> bool {
            self.base.can_continue_ctx(ctx)
        }
        fn start(&mut self) {}
        fn start_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            ctx.mob.attack_target_id = self.target_id;
        }
        fn stop(&mut self) {}
        fn stop_ctx(&mut self, ctx: &mut GoalContext<'_>) {
            self.base.stop_ctx(ctx);
        }
        fn tick(&mut self) {}
        fn required_control_flags(&self) -> i32 {
            self.base.flags
        }
        fn set_required_control_flags(&mut self, flags: i32) {
            self.base.flags = flags;
        }
    }

    /// 目标 goal 的 within 只读访问（测试/调试）。
    impl TargetGoal {
        pub fn within(&self) -> f32 {
            *self.fields().0
        }
    }
}
