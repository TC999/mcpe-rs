//! PathNavigation（PORT-WORLD-041）。
//!
//! 源 world/entity/ai/PathNavigation.h:17-235：moveTo/createPath/tick/updatePath/
//! getSurfaceY/canUpdatePath。createPath 用 040 的 PathFinder 闭环。canMoveDirectly DDA
//! 平滑段属 042 卡（差异登记）。

use super::ai::MoveControl;
use super::Mob;
use crate::pathfinder::path::Path;
use crate::pathfinder::path_finder::{PathFinder, PathFinderLevel};
use mc_core::mth;

/// Level 查询钩子（继承 PathFinderLevel 的 tile 查询 + 实体环境检测）。
pub trait NavigationLevel: PathFinderLevel {
    fn entity_in_lava(&self, x: f32, y0: f32, z: f32) -> bool;
}

/// 源 PathNavigation。
#[derive(Default)]
pub struct PathNavigation {
    pub path: Option<Path>,
    pub move_control: MoveControl,
    pub speed: f32,
    pub max_dist: f32,
    pub avoid_water: bool,
    pub avoid_sun: bool,
    pub can_open_doors: bool,
    tick_count: i32,
    last_stuck_check: i32,
    last_stuck_check_pos: (f32, f32, f32),
}

impl PathNavigation {
    /// 源构造（:20-34）：maxDist 注入。
    pub fn new(max_dist: f32) -> Self {
        PathNavigation {
            max_dist,
            ..Default::default()
        }
    }

    /// 源 setSpeed（:39-41）。
    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed;
    }

    /// 源 createPath(x, y, z)（:43-50）。
    #[allow(clippy::too_many_arguments)] // 源签名对应
    pub fn create_path(
        &mut self,
        level: &impl NavigationLevel,
        path_finder: &mut PathFinder,
        mob: &Mob,
        path: &mut Path,
        start_in_water: bool,
        x: f32,
        y: f32,
        z: f32,
    ) -> bool {
        // 源 :45 canUpdatePath 门
        if !self.can_update_path(level, mob) {
            return false;
        }
        path_finder.can_open_doors = self.can_open_doors;
        path_finder.avoid_water = self.avoid_water;
        path_finder.find_path(
            path,
            level,
            mob.entity.bb.x0,
            mob.entity.bb.z0,
            mob.entity.bb.y0,
            mob.entity.bb_width,
            mob.entity.bb_height,
            mob.entity.x,
            mob.entity.bb.y0 + 0.5,
            mob.entity.z,
            start_in_water,
            x,
            y,
            z,
            self.max_dist,
        )
    }

    /// 源 moveTo(x, y, z, speed)（:52-55）。
    #[allow(clippy::too_many_arguments)] // 源签名对应
    pub fn move_to(
        &mut self,
        level: &impl NavigationLevel,
        path_finder: &mut PathFinder,
        mob: &Mob,
        path: &mut Path,
        start_in_water: bool,
        x: f32,
        y: f32,
        z: f32,
        speed: f32,
    ) -> bool {
        let mut new_path = Path::new();
        if !self.create_path(level, path_finder, mob, path, start_in_water, x, y, z) {
            // 源 :74-77 newPath NULL → deletePath + false
            self.path = None;
            return false;
        }
        self.move_to_path(&mut new_path, speed, mob)
    }

    /// 源 moveTo(path, speed, navIsPathOwner)（:73-104）。
    pub fn move_to_path(&mut self, new_path: &mut Path, speed: f32, mob: &Mob) -> bool {
        // 源 :95 size==0 → false
        if new_path.is_empty() {
            return false;
        }
        let taken = std::mem::take(new_path);
        self.path = Some(taken);
        self.speed = speed;
        // 源 :98-102
        self.last_stuck_check = self.tick_count;
        self.last_stuck_check_pos = (mob.entity.x, mob.entity.bb.y0 + 0.5, mob.entity.z);
        true
    }

    /// 源 isDone（:130-132）。
    pub fn is_done(&self) -> bool {
        match &self.path {
            None => true,
            Some(p) => p.is_done(),
        }
    }

    /// 源 stop()（:134-140）。
    pub fn stop(&mut self) {
        self.path = None;
    }

    /// 源 tick()（:111-128）。mob 的 onGround/isInWater/isInLava 经参数（level 语义）。
    pub fn tick(
        &mut self,
        mob: &mut Mob,
        on_ground: bool,
        in_water: bool,
        in_lava: bool,
        level_tiles: &impl PathFinderLevel,
    ) {
        self.tick_count += 1;
        if self.is_done() {
            return;
        }
        // 源 :117 canUpdatePath = onGround || isInLiquid
        if on_ground || in_water || in_lava {
            self.update_path(mob, in_water, level_tiles);
        }
        if self.is_done() {
            return;
        }
        // 源 :124-127
        let (tx, ty, tz) = self.path.as_ref().unwrap().current_pos(mob.entity.bb_width);
        self.move_control
            .set_wanted_position(tx, ty, tz, self.speed);
    }

    /// 源 canUpdatePath()（:214-216）：onGround || isInLiquid。
    pub fn can_update_path(&self, level: &impl NavigationLevel, mob: &Mob) -> bool {
        mob.entity.on_ground
            || level.entity_in_water(mob.entity.x as i32, mob.entity.bb.y0, mob.entity.z as i32)
            || level.entity_in_lava(mob.entity.x, mob.entity.bb.y0, mob.entity.z)
    }

    /// 源 updatePath()（:153-194）。canMoveDirectly 平滑段省略（042 卡）。
    fn update_path(&mut self, mob: &Mob, in_water: bool, level_tiles: &impl PathFinderLevel) {
        let surface_y = self.surface_y(mob, in_water, level_tiles);
        let mob_pos = (mob.entity.x, surface_y, mob.entity.z);

        let path = self.path.as_mut().unwrap();

        // 源 :158-164 firstElevation
        let mut first_elevation = path.len();
        for i in path.index()..path.len() {
            if path.get(i).y as i32 != mob_pos.1 as i32 {
                first_elevation = i;
                break;
            }
        }

        // 源 :166-173 waypoint 半径跳点
        let waypoint_radius_sqr = mob.entity.bb_width * mob.entity.bb_width;
        for i in path.index()..first_elevation {
            let (px, py, pz) = path.pos_at(mob.entity.bb_width, i);
            let dx = mob_pos.0 - px;
            let dy = mob_pos.1 - py;
            let dz = mob_pos.2 - pz;
            if dx * dx + dy * dy + dz * dz < waypoint_radius_sqr {
                path.set_index(i + 1);
            }
        }

        // 源 :175-184 canMoveDirectly 平滑（042 卡省略）

        // 源 :186-193 stuck 检测
        if self.tick_count - self.last_stuck_check > 100 {
            let dx = mob_pos.0 - self.last_stuck_check_pos.0;
            let dy = mob_pos.1 - self.last_stuck_check_pos.1;
            let dz = mob_pos.2 - self.last_stuck_check_pos.2;
            if dx * dx + dy * dy + dz * dz < 1.5 * 1.5 {
                self.stop();
            }
            self.last_stuck_check = self.tick_count;
            self.last_stuck_check_pos = mob_pos;
        }
    }

    /// 源 getSurfaceY()（:200-212）。
    fn surface_y(&self, mob: &Mob, in_water: bool, level_tiles: &impl PathFinderLevel) -> f32 {
        if !in_water {
            return mob.entity.bb.y0 + 0.5;
        }
        let mut surface = mob.entity.bb.y0 as i32;
        let mut steps = 0;
        loop {
            let tile =
                level_tiles.get_tile(mth::floor(mob.entity.x), surface, mth::floor(mob.entity.z));
            if !level_tiles.is_water_tile(tile) {
                break;
            }
            surface += 1;
            steps += 1;
            if steps > 16 {
                return mob.entity.bb.y0;
            }
        }
        surface as f32
    }
}
