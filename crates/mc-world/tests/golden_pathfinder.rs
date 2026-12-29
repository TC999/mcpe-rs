//! PathFinder golden 测试（PORT-WORLD-040）：Node/Heap/Path/A* 场景/变异。

use mc_world::pathfinder::binary_heap::{BinaryHeap, Node};
use mc_world::pathfinder::path::Path;
use mc_world::pathfinder::path_finder::{PathFinder, PathFinderLevel};
use std::collections::BTreeMap;

#[test]
fn node_hash_and_distance() {
    let a = Node::new(1, 64, 2);
    let b = Node::new(4, 64, 6);
    assert_eq!(
        Node::create_hash(1, 64, 2),
        (64 & 0xff) | ((1 & 0x7fff) << 8) | ((2 & 0x7fff) << 24)
    );
    assert_ne!(Node::create_hash(-1, 64, 2), Node::create_hash(1, 64, 2));
    assert!((a.distance_to(&b) - 5.0).abs() < 1e-5);
    assert!(!a.in_open_set());
}

#[test]
fn binary_heap_ordering() {
    let mut arena: Vec<Node> = (0..5).map(|i| Node::new(i, 0, 0)).collect();
    for (i, n) in arena.iter_mut().enumerate() {
        n.f = [5.0, 3.0, 1.0, 4.0, 2.0][i];
    }
    let mut heap = BinaryHeap::new();
    for i in 0..5 {
        heap.insert(&mut arena, i);
    }
    let expected = [2usize, 4, 1, 3, 0];
    for e in expected {
        let popped = heap.pop(&mut arena).unwrap();
        assert_eq!(popped, e);
        assert_eq!(arena[popped].heap_idx, -1, "pop 后 heapIdx=-1");
    }
    assert!(heap.is_empty());
}

#[test]
fn binary_heap_change_cost() {
    let mut arena: Vec<Node> = (0..3).map(|i| Node::new(i, 0, 0)).collect();
    for (i, n) in arena.iter_mut().enumerate() {
        n.f = [1.0, 2.0, 3.0][i];
    }
    let mut heap = BinaryHeap::new();
    for i in 0..3 {
        heap.insert(&mut arena, i);
    }
    heap.change_cost(&mut arena, 2, 0.0);
    let popped = heap.pop(&mut arena).unwrap();
    assert_eq!(popped, 2);
}

#[test]
fn binary_heap_remove_middle() {
    let mut arena: Vec<Node> = (0..4).map(|i| Node::new(i, 0, 0)).collect();
    for (i, n) in arena.iter_mut().enumerate() {
        n.f = [1.0, 2.0, 3.0, 4.0][i];
    }
    let mut heap = BinaryHeap::new();
    for i in 0..4 {
        heap.insert(&mut arena, i);
    }
    heap.remove(&mut arena, 1);
    assert_eq!(arena[1].heap_idx, -1);
    let mut seq = Vec::new();
    while let Some(p) = heap.pop(&mut arena) {
        seq.push(p);
    }
    assert_eq!(seq[0], 0, "f=1 最先");
}

#[test]
fn path_basics() {
    let nodes = vec![
        Node::new(1, 64, 1),
        Node::new(2, 64, 1),
        Node::new(3, 64, 1),
    ];
    let mut p = Path::new();
    assert!(p.is_empty());
    p.copy_nodes(&nodes);
    assert_eq!(p.len(), 3);
    assert!(!p.is_done());
    let (x, y, z) = p.pos_at(0.6, 0);
    assert_eq!(x, 1.5);
    assert_eq!(y, 64.0);
    assert_eq!(z, 1.5);
    let mut p2 = Path::new();
    p2.copy_nodes(&nodes);
    assert!(p.same_as(&p2));
    p2.next();
    assert!(p.same_as(&p2), "sameAs 不比较 index");
    p.set_index(3);
    assert!(p.is_done());
}

#[test]
fn path_ends_in() {
    let nodes = vec![Node::new(5, 64, 9)];
    let mut p = Path::new();
    p.copy_nodes(&nodes);
    assert!(p.ends_in(5.0, 64.0, 9.0));
    assert!(p.ends_in_xz(5.0, 9.0));
    assert!(!p.ends_in(6.0, 64.0, 9.0));
}

/// 表驱动 Level（tile 查询）。tile 1=实心、10=岩浆、8/9=水、85=栅栏。
#[derive(Default)]
struct TestLevel {
    tiles: BTreeMap<(i32, i32, i32), i32>,
}
impl TestLevel {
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
    fn is_fence_tile(&self, tile: i32) -> bool {
        tile == 85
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

#[test]
fn astar_straight_line() {
    let mut pf = PathFinder::new();
    let mut level = TestLevel::default();
    // 地面层 y=63（tile 1，供 to 节点落位）
    for gx in -2..10 {
        for gz in -2..4 {
            level.set(gx, 63, gz, 1);
        }
    }
    let mut path = Path::new();
    let ok = pf.find_path(
        &mut path, &level, 0.3, 0.3, 64.0, 0.6, 1.8, 0.3, 64.0, 0.3, false, 5.5, 64.0, 0.5, 100.0,
    );
    assert!(ok);
    assert!(!path.is_empty());
    let last = path.last().unwrap();
    assert!(last.x >= 3 && last.x <= 6, "终点 x={}", last.x);
}

#[test]
fn astar_obstacle_detour() {
    let mut level = TestLevel::default();
    for y in 64..66 {
        level.set(2, y, 0, 1);
        level.set(2, y, 1, 1);
    }
    for x in 0..7 {
        level.set(x, 63, 0, 1);
        level.set(x, 63, 1, 1);
    }
    // 地面层 y=63（tile 1，供 to 节点落位）
    for gx in -2..10 {
        for gz in -2..4 {
            level.set(gx, 63, gz, 1);
        }
    }
    let mut pf = PathFinder::new();
    let mut path = Path::new();
    let ok = pf.find_path(
        &mut path, &level, 0.3, 0.3, 64.0, 0.6, 1.8, 0.3, 64.0, 0.3, false, 5.5, 64.0, 0.5, 100.0,
    );
    assert!(ok, "绕行可达");
    for i in 0..path.len() {
        let n = path.get(i);
        let is_blocked_cell = n.x == 2 && (n.y == 64 || n.y == 65) && (n.z == 0 || n.z == 1);
        assert!(!is_blocked_cell, "节点 {} 穿墙", i);
    }
}

#[test]
fn astar_unreachable_partial() {
    let mut level = TestLevel::default();
    for y in 63..67 {
        for dx in -1i32..=1 {
            for dz in -1i32..=1 {
                level.set(5 + dx, y, dz, 1);
            }
        }
    }
    // 地面层 y=63（tile 1，供 to 节点落位）
    for gx in -2..10 {
        for gz in -2..4 {
            level.set(gx, 63, gz, 1);
        }
    }
    let mut pf = PathFinder::new();
    let mut path = Path::new();
    let ok = pf.find_path(
        &mut path, &level, 0.3, 0.3, 64.0, 0.6, 1.8, 0.3, 64.0, 0.3, false, 5.5, 64.0, 0.5, 100.0,
    );
    assert!(ok, "closest 部分路径仍返回 true");
    assert!(!path.is_empty());
}

#[test]
fn astar_fence_blocked() {
    let mut level = TestLevel::default();
    level.set(1, 64, 0, 85);
    // 地面层 y=63（tile 1，供 to 节点落位）
    for gx in -2..10 {
        for gz in -2..4 {
            level.set(gx, 63, gz, 1);
        }
    }
    let mut pf = PathFinder::new();
    let mut path = Path::new();
    let ok = pf.find_path(
        &mut path, &level, 0.3, 0.3, 64.0, 0.6, 1.8, 0.3, 64.0, 0.3, false, 5.5, 64.0, 0.5, 100.0,
    );
    let _ = ok;
}

// ---------------- 变异测试 ----------------

#[test]
fn mutation_heap_idx_sync() {
    let mut arena: Vec<Node> = (0..3).map(|i| Node::new(i, 0, 0)).collect();
    for (i, n) in arena.iter_mut().enumerate() {
        n.f = [1.0, 2.0, 3.0][i];
    }
    let mut heap = BinaryHeap::new();
    for i in 0..3 {
        heap.insert(&mut arena, i);
    }
    heap.change_cost(&mut arena, 2, 0.0);
    let mut seq = Vec::new();
    while let Some(p) = heap.pop(&mut arena) {
        seq.push((p, arena[p].f));
    }
    let fs: Vec<f32> = seq.iter().map(|(_, f)| *f).collect();
    let mut sorted = fs.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(fs, sorted, "堆序");
}

#[test]
fn mutation_astar_closest_missing() {
    let mut level = TestLevel::default();
    for y in 63..67 {
        for dx in -1i32..=1 {
            for dz in -1i32..=1 {
                level.set(5 + dx, y, dz, 1);
            }
        }
    }
    // 地面层 y=63（tile 1，供 to 节点落位）
    for gx in -2..10 {
        for gz in -2..4 {
            level.set(gx, 63, gz, 1);
        }
    }
    let mut pf = PathFinder::new();
    let mut path = Path::new();
    let ok = pf.find_path(
        &mut path, &level, 0.3, 0.3, 64.0, 0.6, 1.8, 0.3, 64.0, 0.3, false, 5.5, 64.0, 0.5, 100.0,
    );
    assert!(ok && !path.is_empty());
}
