//! 寻路节点与二叉堆（PORT-WORLD-040）。
//!
//! 源 world/level/pathfinder/Node.h + BinaryHeap.h：A* 节点（hash/g/h/f/heapIdx）与
//! 按 f 排序的小顶堆。节点存于调用方 arena（Vec<Node>），堆持有 arena 索引。

use mc_core::mth;

/// 源 came_from 的空标记。
pub const NO_PARENT: usize = usize::MAX;

/// 源 Node（Node.h:9-60）。
#[derive(Debug, Clone, Copy)]
pub struct Node {
    pub heap_idx: i32,
    pub g: f32,
    pub h: f32,
    pub f: f32,
    /// 源 cameFrom 指针（arena 索引；NO_PARENT = 无）。
    pub came_from: usize,
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub closed: bool,
    hash: i32,
}

impl Node {
    /// 源构造（Node.h:12-22）。
    pub fn new(x: i16, y: i16, z: i16) -> Self {
        Node {
            heap_idx: -1,
            g: 0.0,
            h: 0.0,
            f: 0.0,
            came_from: NO_PARENT,
            x,
            y,
            z,
            closed: false,
            hash: Self::create_hash(x as i32, y as i32, z as i32),
        }
    }

    /// 源 createHash（Node.h:24-26）。
    pub fn create_hash(x: i32, y: i32, z: i32) -> i32 {
        (y & 0xff)
            | ((x & 0x7fff) << 8)
            | ((z & 0x7fff) << 24)
            | (if x < 0 { 0x0080000000u32 as i32 } else { 0 })
            | (if z < 0 { 0x0000008000i32 } else { 0 })
    }

    /// 源 distanceTo（Node.h:28-33）。
    pub fn distance_to(&self, to: &Node) -> f32 {
        let xd = (to.x - self.x) as f32;
        let yd = (to.y - self.y) as f32;
        let zd = (to.z - self.z) as f32;
        mth::sqrt(xd * xd + yd * yd + zd * zd)
    }

    /// 源 operator==（Node.h:35-37）。
    pub fn same_pos(&self, rhs: &Node) -> bool {
        self.hash == rhs.hash && self.x == rhs.x && self.y == rhs.y && self.z == rhs.z
    }

    /// 源 inOpenSet（Node.h:43-45）。
    pub fn in_open_set(&self) -> bool {
        self.heap_idx >= 0
    }
}

/// 源 BinaryHeap（BinaryHeap.h:9-199）：arena 索引小顶堆（按 node.f）。
#[derive(Debug, Default)]
pub struct BinaryHeap {
    /// arena 索引的堆数组（heap[0] 为 f 最小）。
    heap: Vec<usize>,
}

impl BinaryHeap {
    pub fn new() -> Self {
        BinaryHeap { heap: Vec::new() }
    }

    /// 源 insert（:25-49）：尾插 + 上浮。
    pub fn insert(&mut self, arena: &mut [Node], idx: usize) {
        self.heap.push(idx);
        arena[idx].heap_idx = self.heap.len() as i32 - 1;
        let last = self.heap.len() - 1;
        self.up_heap(arena, last);
    }

    /// 源 clear（:51-53）。
    pub fn clear(&mut self) {
        self.heap.clear();
    }

    /// 源 pop（:55-64）：取根，末元素换根后下浮。
    pub fn pop(&mut self, arena: &mut [Node]) -> Option<usize> {
        if self.heap.is_empty() {
            return None;
        }
        let popped = self.heap[0];
        let last = self.heap.len() - 1;
        self.heap[0] = self.heap[last];
        self.heap.truncate(last);
        if !self.heap.is_empty() {
            self.down_heap(arena, 0);
        }
        arena[popped].heap_idx = -1;
        Some(popped)
    }

    /// 源 remove（:66-85）：末元素换入被删位后按 f 上/下浮。
    pub fn remove(&mut self, arena: &mut [Node], idx: usize) {
        let heap_idx = arena[idx].heap_idx as usize;
        let last = self.heap.len() - 1;
        self.heap[heap_idx] = self.heap[last];
        self.heap.truncate(last);
        if self.heap.len() > heap_idx {
            if arena[self.heap[heap_idx]].f < arena[idx].f {
                self.up_heap(arena, heap_idx);
            } else {
                self.down_heap(arena, heap_idx);
            }
        }
        arena[idx].heap_idx = -1;
    }

    /// 源 changeCost（:87-99）。
    pub fn change_cost(&mut self, arena: &mut [Node], idx: usize, new_cost: f32) {
        let old_cost = arena[idx].f;
        arena[idx].f = new_cost;
        let heap_idx = arena[idx].heap_idx as usize;
        if new_cost < old_cost {
            self.up_heap(arena, heap_idx);
        } else {
            self.down_heap(arena, heap_idx);
        }
    }

    /// 源 size/isEmpty（:101-108）。
    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// 源 upHeap（:111-131）：节点上浮（heap 元素为 arena 索引，同步 heap_idx）。
    fn up_heap(&mut self, arena: &mut [Node], mut idx: usize) {
        let node_arena_idx = self.heap[idx];
        let cost = arena[node_arena_idx].f;
        while idx > 0 {
            let parent_idx = (idx - 1) >> 1;
            let parent_arena_idx = self.heap[parent_idx];
            if cost < arena[parent_arena_idx].f {
                self.heap[idx] = parent_arena_idx;
                arena[parent_arena_idx].heap_idx = idx as i32;
                idx = parent_idx;
            } else {
                break;
            }
        }
        self.heap[idx] = node_arena_idx;
        arena[node_arena_idx].heap_idx = idx as i32;
    }

    /// 源 downHeap（:133-193）：节点下沉（左右子取 f 小者比较）。
    fn down_heap(&mut self, arena: &mut [Node], mut idx: usize) {
        let node_arena_idx = self.heap[idx];
        let cost = arena[node_arena_idx].f;
        loop {
            let left_idx = 1 + (idx << 1);
            let right_idx = left_idx + 1;
            if left_idx >= self.heap.len() {
                break;
            }
            let left_arena = self.heap[left_idx];
            let left_cost = arena[left_arena].f;
            let (right_arena, right_cost) = if right_idx >= self.heap.len() {
                (usize::MAX, f32::MAX)
            } else {
                (self.heap[right_idx], arena[self.heap[right_idx]].f)
            };
            if left_cost < right_cost {
                if left_cost < cost {
                    self.heap[idx] = left_arena;
                    arena[left_arena].heap_idx = idx as i32;
                    idx = left_idx;
                } else {
                    break;
                }
            } else if right_cost < cost {
                self.heap[idx] = right_arena;
                arena[right_arena].heap_idx = idx as i32;
                idx = right_idx;
            } else {
                break;
            }
        }
        self.heap[idx] = node_arena_idx;
        arena[node_arena_idx].heap_idx = idx as i32;
    }
}
