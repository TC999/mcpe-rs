//! A* 寻路器（PORT-WORLD-040）。
//!
//! 源 world/level/pathfinder/PathFinder.h:72-343：findPath 入口（起点水面修正/to 节点
//! 三级回退）、A* openSet 循环（closest 部分路径）、4 邻接 getNode（jumpSize/坠落深度/
//! lava 拒）、isFree 类型判定、reconstruct_path。Level 查询经 PathFinderLevel trait。

use super::binary_heap::{BinaryHeap, Node, NO_PARENT};
use super::path::Path;
use std::collections::BTreeMap;

/// 源 MAX_NODES（PathFinder.h:19）。
pub const MAX_NODES: usize = 2048;

/// isFree 类型常量（PathFinder.h:296-301）。
pub mod tile_type {
    pub const FENCE: i32 = 1;
    pub const LAVA: i32 = 2;
    pub const WATER: i32 = 3;
    pub const BLOCKED: i32 = 4;
    pub const OPEN: i32 = 5;
    pub const WALKABLE: i32 = 6;
}

/// Level 查询钩子（源 LevelSource 的 getTile/getData + Material + DoorTile::isOpen）。
pub trait PathFinderLevel {
    /// 源 level->getTile(xx, yy, zz)。0 = 空气。
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32;
    /// 源 level->getData。
    fn get_data(&self, x: i32, y: i32, z: i32) -> i32;
    /// 源 Tile::tiles[tileId]->material->blocksMotion()。
    fn material_blocks_motion(&self, tile_id: i32) -> bool;
    /// 源 material == Material::lava。
    fn material_is_lava(&self, tile_id: i32) -> bool;
    /// 源 tileId == water/calmWater。
    fn is_water_tile(&self, tile_id: i32) -> bool;
    /// 源 tileId == fence/fenceGate。
    fn is_fence_tile(&self, tile_id: i32) -> bool;
    /// 源 tileId == door_wood/door_iron。
    fn is_door_tile(&self, tile_id: i32) -> Option<bool>; // Some(is_wood)
    /// 源 DoorTile::isOpen(level, xx, yy, zz)。
    fn is_door_open(&self, x: i32, y: i32, z: i32, data: i32) -> bool;
    /// 源 e->isInWater()（起点水面修正）。
    fn entity_in_water(&self, x: i32, y0: f32, z: i32) -> bool;
}

/// A* 节点 arena + hash 映射 + openSet。
#[derive(Debug, Default)]
pub struct PathFinder {
    /// 源 nodes（hash → arena 索引）。
    nodes: BTreeMap<i32, usize>,
    arena: Vec<Node>,
    open_set: BinaryHeap,
    pub can_open_doors: bool,
    pub avoid_water: bool,
    /// 源 neighbors[32] 缓冲。
    neighbors: [usize; 32],
}

impl PathFinder {
    pub fn new() -> Self {
        PathFinder::default()
    }

    /// 源 findPath 入口（:81-146，含 from/to 计算）。bb_width/bb_height/bb_y0/
    /// start_in_water/level 传入。成功返回 true 且 path 填充。
    #[allow(clippy::too_many_arguments)]
    pub fn find_path(
        &mut self,
        path: &mut Path,
        level: &impl PathFinderLevel,
        bb_x0: f32,
        bb_z0: f32,
        bb_y0: f32,
        bb_width: f32,
        bb_height: f32,
        start_x: f32,
        _start_y: f32,
        start_z: f32,
        start_in_water: bool,
        xt: f32,
        yt: f32,
        zt: f32,
        max_dist: f32,
    ) -> bool {
        // 源 :88-89 清空节点池
        self.nodes.clear();
        self.arena.clear();
        self.open_set.clear();

        // 源 :92-103 起点 startY（水中上浮）
        let start_y_int;
        let mut avoid_water = self.avoid_water;
        if start_in_water {
            let mut sy = bb_y0 as i32;
            let sx = mc_core::mth::floor(start_x);
            let sz = mc_core::mth::floor(start_z);
            while {
                let t = level.get_tile(sx, sy, sz);
                let is_water = t == 8 || t == 9; // water/calmWater tile id
                if is_water {
                    sy += 1;
                }
                is_water
            } {}
            start_y_int = sy;
            avoid_water = false;
        } else {
            start_y_int = mc_core::mth::floor(bb_y0 + 0.5);
        }
        let saved_avoid = self.avoid_water;
        self.avoid_water = avoid_water;

        // 源 :105 from = getNode(bb.x0, startY, bb.z0)
        let from = self.get_node(
            level,
            mc_core::mth::floor(bb_x0),
            start_y_int,
            mc_core::mth::floor(bb_z0),
        );

        // 源 :107-131 to 节点三级回退
        let xx0 = mc_core::mth::floor(xt - bb_width / 2.0);
        let yy0 = mc_core::mth::floor(yt);
        let zz0 = mc_core::mth::floor(zt - bb_width / 2.0);

        let mut to = None;
        if level.get_tile(xx0, yy0 - 1, zz0) != 0 {
            to = Some(self.get_node(level, xx0, yy0, zz0));
        } else {
            let xx1 = mc_core::mth::floor(xt + bb_width / 2.0);
            let zz1 = mc_core::mth::floor(zt + bb_width / 2.0);
            'outer: for xx in xx0..=xx1 {
                for zz in zz0..=zz1 {
                    if level.get_tile(xx, yy0 - 1, zz) != 0 {
                        to = Some(self.get_node(level, xx, yy0, zz));
                        break 'outer;
                    }
                }
            }
            if to.is_none() {
                let mut yy = yy0;
                while level.get_tile(xx0, yy - 1, zz0) == 0 && yy > 0 {
                    yy -= 1;
                }
                to = Some(self.get_node(level, xx0, yy, zz0));
            }
        }
        let to = to.unwrap();

        // 源 :133 size 节点
        let size_x = mc_core::mth::floor(bb_width + 1.0);
        let size_y = mc_core::mth::floor(bb_height + 1.0);

        let (out, end) = self.find_path_astar(level, from, to, size_x, size_y, max_dist);
        self.avoid_water = saved_avoid;

        if out {
            self.reconstruct_path(path, from, end);
        }
        out
    }

    /// 源 A* 主体（:148-232）。
    fn find_path_astar(
        &mut self,
        level: &impl PathFinderLevel,
        from: usize,
        to: usize,
        size_x: i32,
        size_y: i32,
        max_dist: f32,
    ) -> (bool, usize) {
        self.arena[from].g = 0.0;
        self.arena[from].h = self.arena[from].distance_to(&self.arena[to]);
        self.arena[from].f = self.arena[from].h;

        self.open_set.clear();
        self.open_set.insert(&mut self.arena, from);

        let mut closest = from;
        let mut closest_dist = self.arena[from].distance_to(&self.arena[to]);

        while !self.open_set.is_empty() {
            let x = self.open_set.pop(&mut self.arena).unwrap();

            if self.arena[x].same_pos(&self.arena[to]) {
                return (true, to);
            }

            let x_dist = self.arena[x].distance_to(&self.arena[to]);
            if x_dist < closest_dist {
                closest = x;
                closest_dist = x_dist;
            }
            self.arena[x].closed = true;

            let neighbor_count = self.get_neighbors(level, x, size_x, size_y, to, max_dist);
            for ni in 0..neighbor_count {
                let y = self.neighbors[ni];
                if self.arena[y].closed {
                    continue;
                }
                let tentative_g = self.arena[x].g + self.arena[x].distance_to(&self.arena[y]);
                if !self.arena[y].in_open_set() || tentative_g < self.arena[y].g {
                    self.arena[y].came_from = x;
                    self.arena[y].g = tentative_g;
                    self.arena[y].h = self.arena[y].distance_to(&self.arena[to]);
                    if self.arena[y].in_open_set() {
                        let cost = self.arena[y].g + self.arena[y].h;
                        self.open_set.change_cost(&mut self.arena, y, cost);
                    } else {
                        self.arena[y].f = self.arena[y].g + self.arena[y].h;
                        // 借用拆分：arena 与 open_set 分离
                        let (a1, a2) = (&mut self.arena, &mut self.open_set);
                        a2.insert(a1, y);
                    }
                }
            }
        }

        if closest == from {
            return (false, from);
        }
        (true, closest)
    }

    /// 源 getNeighbors（:234-252）：4 邻接。
    fn get_neighbors(
        &mut self,
        level: &impl PathFinderLevel,
        pos: usize,
        size_x: i32,
        size_y: i32,
        target: usize,
        max_dist: f32,
    ) -> usize {
        let mut p = 0;
        let (px, py, pz) = (
            self.arena[pos].x as i32,
            self.arena[pos].y as i32,
            self.arena[pos].z as i32,
        );

        let mut jump_size = 0;
        if self.is_free(px, py + 1, pz, size_x, size_y, level) == tile_type::OPEN {
            jump_size = 1;
        }

        let n = self.get_node_with_env(level, px, py, pz + 1, size_x, size_y, jump_size);
        let w = self.get_node_with_env(level, px - 1, py, pz, size_x, size_y, jump_size);
        let e = self.get_node_with_env(level, px + 1, py, pz, size_x, size_y, jump_size);
        let s = self.get_node_with_env(level, px, py, pz - 1, size_x, size_y, jump_size);

        for cand in [n, w, e, s].into_iter().flatten() {
            if !self.arena[cand].closed
                && self.arena[cand].distance_to(&self.arena[target]) < max_dist
            {
                self.neighbors[p] = cand;
                p += 1;
            }
        }
        p
    }

    /// 源 getNode(entity, x, y, z, size, jumpSize)（:254-281）。
    #[allow(clippy::too_many_arguments)]
    fn get_node_with_env(
        &mut self,
        level: &impl PathFinderLevel,
        x: i32,
        mut y: i32,
        z: i32,
        size_x: i32,
        size_y: i32,
        jump_size: i32,
    ) -> Option<usize> {
        let mut best = None;
        let path_type = self.is_free(x, y, z, size_x, size_y, level);
        if path_type == tile_type::WALKABLE {
            return Some(self.get_node(level, x, y, z));
        }
        if path_type == tile_type::OPEN {
            best = Some(self.get_node(level, x, y, z));
        }
        #[allow(clippy::collapsible_if)]
        if best.is_none() && jump_size > 0 && path_type != tile_type::FENCE {
            if self.is_free(x, y + jump_size, z, size_x, size_y, level) == tile_type::OPEN {
                best = Some(self.get_node(level, x, y + jump_size, z));
                y += jump_size;
            }
        }

        if best.is_some() {
            let mut drop = 0;
            let mut cost = 0;
            while y > 0 {
                cost = self.is_free(x, y - 1, z, size_x, size_y, level);
                if self.avoid_water && cost == tile_type::WATER {
                    return None;
                }
                if cost != tile_type::OPEN {
                    break;
                }
                drop += 1;
                if drop >= 4 {
                    return None;
                }
                y -= 1;
                if y > 0 {
                    best = Some(self.get_node(level, x, y, z));
                }
            }
            if cost == tile_type::LAVA {
                return None;
            }
        }

        best
    }

    /// 源 getNode(x, y, z)（:283-294）：hash 缓存复用。
    fn get_node(&mut self, _level: &impl PathFinderLevel, x: i32, y: i32, z: i32) -> usize {
        let hash = Node::create_hash(x, y, z);
        if let Some(&idx) = self.nodes.get(&hash) {
            return idx;
        }
        let idx = self.arena.len();
        self.arena.push(Node::new(x as i16, y as i16, z as i16));
        self.nodes.insert(hash, idx);
        idx
    }

    /// 源 isFree(entity, x, y, z, size)（:303-343）。
    #[allow(clippy::needless_bool, unused_assignments)]
    fn is_free(
        &self,
        x: i32,
        y: i32,
        z: i32,
        size_x: i32,
        size_y: i32,
        level: &impl PathFinderLevel,
    ) -> i32 {
        let mut walkable = false;
        for xx in x..(x + size_x) {
            for yy in y..(y + size_y) {
                for zz in z..(z + size_x) {
                    let tile_id = level.get_tile(xx, yy, zz);
                    if tile_id <= 0 {
                        continue;
                    }
                    if let Some(is_wood) = level.is_door_tile(tile_id) {
                        if is_wood && self.can_open_doors {
                            continue;
                        }
                        let data = level.get_data(xx, yy, zz);
                        if !level.is_door_open(xx, yy, zz, data) {
                            return tile_type::BLOCKED;
                        } else {
                            continue;
                        }
                    } else if level.is_water_tile(tile_id) {
                        if self.avoid_water {
                            return tile_type::WATER;
                        }
                        walkable = true;
                    } else if level.is_fence_tile(tile_id) {
                        return tile_type::FENCE;
                    }

                    if level.material_blocks_motion(tile_id) {
                        return tile_type::BLOCKED;
                    } else {
                        walkable = true;
                    }
                    if level.material_is_lava(tile_id) {
                        return tile_type::LAVA;
                    }
                }
            }
        }
        let _ = walkable;
        tile_type::OPEN
    }

    /// 源 reconstruct_path（:346-365）：cameFrom 链反转。
    fn reconstruct_path(&self, path: &mut Path, from: usize, to: usize) {
        let mut chain = Vec::new();
        let mut n = to;
        loop {
            chain.push(n);
            if n == from || self.arena[n].came_from == NO_PARENT {
                break;
            }
            n = self.arena[n].came_from;
        }
        chain.reverse();
        let nodes: Vec<Node> = chain.iter().map(|&i| self.arena[i]).collect();
        path.copy_nodes(&nodes);
    }
}
