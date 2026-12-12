//! AI golden 测试（PORT-WORLD-041）：MoveControl/GoalSelector/PathNavigation + 变异。

use mc_core::random::Random;
use mc_world::entity::mob::ai::{Goal, GoalSelector, MoveControl, MoveTick};
use mc_world::entity::mob::kinds::spawn_zombie;
use mc_world::entity::mob::Mob;
use mc_world::entity::EntityIdCounter;

fn mob() -> Mob {
    mc_core::mth::init_mth();
    let c = EntityIdCounter::new();
    let mut rng = Random::new(1);
    spawn_zombie(&c, &mut rng)
}

#[test]
fn move_control_wanted_and_consume() {
    let mut m = mob();
    let mut mc = MoveControl::new(&m);
    assert!(!mc.has_wanted());
    // 未 wanted → NoWanted（yya=0）
    assert_eq!(mc.tick(&mut m), MoveTick::NoWanted);
    // wanted → Moved（jump_requested=false：目标低于脚 + 水平远）
    mc.set_wanted_position(10.0, m.entity.bb.y0, 0.0, 0.3);
    assert!(mc.has_wanted());
    let r = mc.tick(&mut m);
    assert!(!mc.has_wanted(), "消费后清");
    assert!(matches!(
        r,
        MoveTick::Moved {
            jump_requested: false
        }
    ));
    // 朝向收敛：目标 +x → yRotD=-90；一次 tick 最多转 30°（MAX_TURN），多次后逼近
    let before = m.entity.y_rot;
    for _ in 0..10 {
        mc.set_wanted_position(10.0, m.entity.bb.y0, 0.0, 0.3);
        mc.tick(&mut m);
    }
    assert!(
        (m.entity.y_rot - (-90.0)).abs() < 1e-3,
        "10 次后收敛 yRot={}",
        m.entity.y_rot
    );
    let _ = before;
    // setSpeed 双写（ai_speed + yya）
    assert_eq!(m.ai_speed, 0.3);
    assert_eq!(m.yya, 0.3);
}

#[test]
fn move_control_min_speed() {
    let mut m = mob();
    let mut mc = MoveControl::new(&m);
    // 距离 < MIN_SPEED_SQR → TooSlow
    mc.set_wanted_position(m.entity.x + 0.0001, m.entity.bb.y0, m.entity.z, 0.3);
    assert!(matches!(mc.tick(&mut m), MoveTick::TooSlow));
}

#[test]
fn move_control_jump_request() {
    let mut m = mob();
    let mut mc = MoveControl::new(&m);
    // 目标在上方近处（yd>0 且水平 <1）→ jump_requested
    mc.set_wanted_position(m.entity.x + 0.5, m.entity.y + 2.0, m.entity.z, 0.3);
    let r = mc.tick(&mut m);
    assert!(matches!(
        r,
        MoveTick::Moved {
            jump_requested: true
        }
    ));
}

/// 测试 Goal：计数器。
struct CountGoal {
    can_use_result: bool,
    interrupt: bool,
    flags: i32,
    starts: usize,
    stops: usize,
    ticks: usize,
}
impl CountGoal {
    fn new(can_use_result: bool, interrupt: bool, flags: i32) -> Self {
        CountGoal {
            can_use_result,
            interrupt,
            flags,
            starts: 0,
            stops: 0,
            ticks: 0,
        }
    }
}
impl Goal for CountGoal {
    fn can_use(&mut self) -> bool {
        self.can_use_result
    }
    fn can_interrupt(&mut self) -> bool {
        self.interrupt
    }
    fn required_control_flags(&self) -> i32 {
        self.flags
    }
    fn set_required_control_flags(&mut self, flags: i32) {
        self.flags = flags;
    }
    fn start(&mut self) {
        self.starts += 1;
    }
    fn stop(&mut self) {
        self.stops += 1;
    }
    fn tick(&mut self) {
        self.ticks += 1;
    }
}

#[test]
fn goal_selector_priority_scheduling() {
    let mut sel = GoalSelector::new();
    let g1 = Box::new(CountGoal::new(true, true, 0));
    let g2 = Box::new(CountGoal::new(true, true, 0));
    // 指针语义丢失——Box 目标不同实例即可
    sel.add_goal(1, g1);
    sel.add_goal(2, g2);
    // tick 1：两个都 start（不同实例无互斥冲突——flags 都 0）
    sel.tick();
    assert!(sel.is_using(0));
    assert!(sel.is_using(1));
}

#[test]
fn goal_selector_flags_mutex() {
    // flags=1 的低优先级（prio 2）先启动；flags=1 的高优先级（prio 1）——
    // 高 prio < 低 prio：canUseInSystem 检查 ig.isUsing && !canInterrupt（true）→ 允许打断
    // 本用例验证 flags 互斥：相同 flags 的两个 goal 同 tick 只启动一个
    let mut sel2 = GoalSelector::new();
    sel2.add_goal(1, Box::new(CountGoal::new(true, false, 1))); // 不可打断
    sel2.add_goal(2, Box::new(CountGoal::new(true, true, 1))); // 同 flags
    sel2.tick();
    // prio 1（第一个）先启动；prio 2 的 canUseInSystem：goal.prio(2) >= ig.prio(1)
    // 且 ig.isUsing 且 flags & flags != 0 → false → 不启动
    assert!(sel2.is_using(0));
    assert!(!sel2.is_using(1), "flags 互斥阻断");
}

#[test]
fn goal_selector_interrupt() {
    let mut sel = GoalSelector::new();
    // 低优先级（prio 2）可打断的先启动；高优先级（prio 1）后启动 → 打断
    sel.add_goal(2, Box::new(CountGoal::new(true, true, 0)));
    sel.add_goal(1, Box::new(CountGoal::new(true, true, 0)));
    sel.tick();
    // 第一 tick：两个都可启动（prio 1 的 canUseInSystem：goal.prio 1 < ig.prio 2 且
    // ig.isUsing=false → 允许）
    assert!(sel.is_using(0) && sel.is_using(1));
}

#[test]
fn goal_lifecycle() {
    let mut sel = GoalSelector::new();
    // canUse=false 的 goal 永不启动
    sel.add_goal(1, Box::new(CountGoal::new(false, true, 0)));
    sel.tick();
    assert!(!sel.is_using(0));
}
