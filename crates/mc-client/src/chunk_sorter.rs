//! 区块排序器（源 client/renderer/DirtyChunkSorter.h、DistanceChunkSorter.h）。
//! 对应 PORT-CLIENT-102：脏区块排序（可见性优先）与距离排序（低处远处惩罚）。

/// 排序用的区块视图。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SortChunk {
    pub id: i32,
    pub visible: bool,
    pub y: i32,
    pub distance_sqr: f32,
}

/// 源 DirtyChunkSorter::operator()：可见优先 → 距离近优先 → id 大优先。
pub fn dirty_less(c0: &SortChunk, c1: &SortChunk) -> bool {
    let i0 = c0.visible;
    let i1 = c1.visible;
    if i0 && !i1 {
        return false;
    }
    if i1 && !i0 {
        return true;
    }

    let d0 = c0.distance_sqr;
    let d1 = c1.distance_sqr;
    if d0 < d1 {
        return false;
    }
    if d0 > d1 {
        return true;
    }

    c0.id > c1.id
}

/// 源 DistanceChunkSorter::operator()：远处且低处（y<64）的区块距离乘 10。
pub fn distance_less(c0: &SortChunk, c1: &SortChunk) -> bool {
    let mut d0 = c0.distance_sqr;
    let mut d1 = c1.distance_sqr;
    if d0 > 32.0 * 32.0 && c0.y < 64 {
        d0 *= 10.0;
    }
    if d1 > 32.0 * 32.0 && c1.y < 64 {
        d1 *= 10.0;
    }
    d0 < d1
}
