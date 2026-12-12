//! MoveControl 与 GoalSelector（PORT-WORLD-041）。
//!
//! 源 world/entity/ai/control/MoveControl.cpp + goal/Goal.h + goal/GoalSelector.h。

use super::Mob;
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

/// 源 Goal trait（Goal.h:6-42）。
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
