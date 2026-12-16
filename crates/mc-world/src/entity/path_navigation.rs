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

    /// 源 createPath(Mob* target)（:57-64）：目标坐标 = (target.x+0.5, target.bb.y0+0.5, target.z+0.5)。
    #[allow(clippy::too_many_arguments)]
    pub fn create_path_to_target(
        &mut self,
        level: &impl NavigationLevel,
        path_finder: &mut PathFinder,
        mob: &Mob,
        path: &mut Path,
        start_in_water: bool,
        target_x: f32,
        target_bb_y0: f32,
        target_z: f32,
    ) -> bool {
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
            target_x + 0.5,
            target_bb_y0 + 0.5,
            target_z + 0.5,
            self.max_dist,
        )
    }

    /// 源 updatePath()（:153-194），含 canMoveDirectly DDA 平滑段。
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

        // 源 :175-184 canMoveDirectly DDA 平滑：从 firstElevation-1 反向找可直接走到的最远节点
        let sx = mob.entity.bb_width.ceil() as i32;
        let sy = mob.entity.bb_height as i32 + 1;
        let sz = sx;
        let mut i = first_elevation as isize - 1;
        while i >= path.index() as isize {
            let stop = path.pos_at(mob.entity.bb_width, i as usize);
            if Self::can_move_directly(
                mob,
                in_water,
                level_tiles,
                (mob_pos.0, mob_pos.1, mob_pos.2),
                stop,
                sx,
                sy,
                sz,
            ) {
                path.set_index(i as usize);
                break;
            }
            i -= 1;
        }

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

    /// 源 canMoveDirectly(startPos, stopPos, sx, sy, sz)（PathNavigation.h:237-287）。
    #[allow(clippy::too_many_arguments)]
    fn can_move_directly(
        mob: &Mob,
        in_water: bool,
        level: &impl PathFinderLevel,
        start: (f32, f32, f32),
        stop: (f32, f32, f32),
        mut sx: i32,
        sy: i32,
        mut sz: i32,
    ) -> bool {
        let grid_pos_x = mth::floor(start.0);
        let grid_pos_z = mth::floor(start.2);

        let mut dir_x = stop.0 - start.0;
        let mut dir_z = stop.2 - start.2;
        let dist_sqr = dir_x * dir_x + dir_z * dir_z;
        if dist_sqr < 0.00001 {
            return false;
        }

        let nf = mth::inv_sqrt(dist_sqr);
        dir_x *= nf;
        dir_z *= nf;

        sx += 2;
        sz += 2;
        if !Self::can_walk_on(
            level,
            mob,
            in_water,
            grid_pos_x,
            start.1 as i32,
            grid_pos_z,
            sx,
            sy,
            sz,
            start,
            dir_x,
            dir_z,
        ) {
            return false;
        }
        sx -= 2;
        sz -= 2;

        let delta_x = 1.0 / mth::abs(dir_x);
        let delta_z = 1.0 / mth::abs(dir_z);

        let mut max_x = grid_pos_x as f32 - start.0;
        let mut max_z = grid_pos_z as f32 - start.2;
        if dir_x >= 0.0 {
            max_x += 1.0;
        }
        if dir_z >= 0.0 {
            max_z += 1.0;
        }
        max_x /= dir_x;
        max_z /= dir_z;

        let step_x = if dir_x < 0.0 { -1 } else { 1 };
        let step_z = if dir_z < 0.0 { -1 } else { 1 };
        let grid_goal_x = mth::floor(stop.0);
        let grid_goal_z = mth::floor(stop.2);
        let mut current_dir_x = grid_goal_x - grid_pos_x;
        let mut current_dir_z = grid_goal_z - grid_pos_z;
        let mut gx = grid_pos_x;
        let mut gz = grid_pos_z;
        while current_dir_x * step_x > 0 || current_dir_z * step_z > 0 {
            if max_x < max_z {
                max_x += delta_x;
                gx += step_x;
                current_dir_x = grid_goal_x - gx;
            } else {
                max_z += delta_z;
                gz += step_z;
                current_dir_z = grid_goal_z - gz;
            }
            if !Self::can_walk_on(
                level,
                mob,
                in_water,
                gx,
                start.1 as i32,
                gz,
                sx,
                sy,
                sz,
                start,
                dir_x,
                dir_z,
            ) {
                return false;
            }
        }
        true
    }

    /// 源 canWalkOn（PathNavigation.h:289-310）。
    #[allow(clippy::too_many_arguments)]
    fn can_walk_on(
        level: &impl PathFinderLevel,
        mob: &Mob,
        in_water: bool,
        x: i32,
        y: i32,
        z: i32,
        sx: i32,
        sy: i32,
        sz: i32,
        start: (f32, f32, f32),
        goal_dir_x: f32,
        goal_dir_z: f32,
    ) -> bool {
        let start_x = x - sx / 2;
        let start_z = z - sz / 2;
        if !Self::can_walk_above(
            level, start_x, y, start_z, sx, sy, sz, start, goal_dir_x, goal_dir_z,
        ) {
            return false;
        }
        for xx in start_x..start_x + sx {
            for zz in start_z..start_z + sz {
                let dx = xx as f32 + 0.5 - start.0;
                let dz = zz as f32 + 0.5 - start.2;
                if dx * goal_dir_x + dz * goal_dir_z < 0.0 {
                    continue;
                }
                let tile = level.get_tile(xx, y - 1, zz);
                if tile <= 0 {
                    return false;
                }
                if level.is_water_tile(tile) && !in_water {
                    return false;
                }
                if level.material_is_lava(tile) {
                    return false;
                }
            }
        }
        let _ = mob;
        true
    }

    /// 源 canWalkAbove（PathNavigation.h:312-328）。
    #[allow(clippy::too_many_arguments)]
    fn can_walk_above(
        level: &impl PathFinderLevel,
        start_x: i32,
        start_y: i32,
        start_z: i32,
        sx: i32,
        sy: i32,
        sz: i32,
        start: (f32, f32, f32),
        goal_dir_x: f32,
        goal_dir_z: f32,
    ) -> bool {
        for xx in start_x..start_x + sx {
            for yy in start_y..start_y + sy {
                for zz in start_z..start_z + sz {
                    let dx = xx as f32 + 0.5 - start.0;
                    let dz = zz as f32 + 0.5 - start.2;
                    if dx * goal_dir_x + dz * goal_dir_z < 0.0 {
                        continue;
                    }
                    let tile = level.get_tile(xx, yy, zz);
                    if tile <= 0 {
                        continue;
                    }
                    if level.material_blocks_motion(tile) {
                        return false;
                    }
                }
            }
        }
        true
    }
}
