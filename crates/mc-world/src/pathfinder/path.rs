//! 路径节点序列（PORT-WORLD-040）。
//!
//! 源 world/level/pathfinder/Path.h/.cpp：A* 结果的节点序列与游标。

use super::binary_heap::Node;
use mc_core::mth;

/// 源 Path（Path.h:10-51 / Path.cpp）。
#[derive(Debug, Clone, Default)]
pub struct Path {
    nodes: Vec<Node>,
    index: usize,
}

impl Path {
    pub fn new() -> Self {
        Path {
            nodes: Vec::new(),
            index: 0,
        }
    }

    /// 源 copyNodes（:23-32）：深拷贝节点序列并重置游标。
    pub fn copy_nodes(&mut self, nodes: &[Node]) {
        self.nodes = nodes.to_vec();
        self.index = 0;
    }

    /// 源 next（:56-59）。
    pub fn next(&mut self) {
        self.index += 1;
    }

    /// 源 isEmpty（:18-21）。
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// 源 isDone（:71-74）：index >= length。
    pub fn is_done(&self) -> bool {
        self.index >= self.nodes.len()
    }

    /// 源 last（:76-82）。
    pub fn last(&self) -> Option<&Node> {
        self.nodes.last()
    }

    /// 源 get(i)（:84-87）。
    pub fn get(&self, i: usize) -> &Node {
        &self.nodes[i]
    }

    /// 源 getIndex/setIndex（:89-97）。
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn set_index(&mut self, index: usize) {
        self.index = index;
    }

    /// 源 getSize/setSize（:61-69）。
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// 源 setSize（:61-64）——注意只改 length 不缩容。
    pub fn set_len(&mut self, size: usize) {
        if size <= self.nodes.len() {
            self.nodes.truncate(size);
        }
    }

    /// 源 getPos(e, index)（:99-105）：
    /// x = node.x + (int)(bbWidth+1)*0.5、y = node.y、z 同 x。
    pub fn pos_at(&self, bb_width: f32, index: usize) -> (f32, f32, f32) {
        let n = &self.nodes[index];
        let x = n.x as f32 + ((bb_width + 1.0) as i32) as f32 * 0.5;
        let z = n.z as f32 + ((bb_width + 1.0) as i32) as f32 * 0.5;
        (x, n.y as f32, z)
    }

    /// 源 currentPos(e)（:51-54）。
    pub fn current_pos(&self, bb_width: f32) -> (f32, f32, f32) {
        self.pos_at(bb_width, self.index)
    }

    /// 源 sameAs（:107-117）。
    pub fn same_as(&self, other: &Path) -> bool {
        if other.nodes.len() != self.nodes.len() {
            return false;
        }
        for (a, b) in self.nodes.iter().zip(other.nodes.iter()) {
            if a.x != b.x || a.y != b.y || a.z != b.z {
                return false;
            }
        }
        true
    }

    /// 源 endsIn（:119-126）。
    pub fn ends_in(&self, px: f32, py: f32, pz: f32) -> bool {
        match self.last() {
            Some(end) => {
                end.x as i32 == mth::floor(px)
                    && end.y as i32 == mth::floor(py)
                    && end.z as i32 == mth::floor(pz)
            }
            None => false,
        }
    }

    /// 源 endsInXZ（:128-134）。
    pub fn ends_in_xz(&self, px: f32, pz: f32) -> bool {
        match self.last() {
            Some(end) => end.x as i32 == mth::floor(px) && end.z as i32 == mth::floor(pz),
            None => false,
        }
    }
}
