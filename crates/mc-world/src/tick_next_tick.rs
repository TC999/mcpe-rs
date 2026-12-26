//! 源 `world/level/TickNextTickData.{h,cpp}` + `Level::addToTickNextTick/tickPendingTicks` 的排队数据（PORT-NET-093）。
//!
//! `TickNextTickData`：`x,y,z,tileId,delay` + 全局自增 `c`（源 `static long C`）。
//! 排序 `operator<`：`delay` 升序，其次 `c` 升序（`_tickNextTickSet` 为 `std::set`，以 `operator<` 判等价）。
//! 注意：源 `operator==` 仅比较 `x,y,z,tileId`，但 `std::set::find` 走 `operator<`（含 `c`，每次新建都不同）→
//! 实际总是找不到重复项并插入（同格可重复调度）；Rust `BTreeSet` 以 `Ord`（delay, c）保持同一插入行为。
//! `hash_code()`：`(((x * 128 * 1024) + (z * 128) + y) * 256) + tileId`（保留供对拍/调试）。

use std::cmp::Ordering;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

/// 源 `TickNextTickData::C`（TickNextTickData.cpp:3，全局自增）。
static NEXT_C: AtomicU64 = AtomicU64::new(0);

/// 源 `TickNextTickData`（TickNextTickData.h:6-23）。
#[derive(Debug, Clone)]
pub struct TickNextTickData {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub tile_id: i32,
    /// 源 `delay`（`long`）；由 `addToTickNextTick` 的 `setDelay(tickDelay + levelData.getTime())` 写入。
    /// 差异：源构造未初始化 `delay`（`tileId<=0` 时 UB）；Rust 默认 0。
    pub delay: i64,
    /// 源私有 `long c`（`++C`）。
    c: u64,
}

impl TickNextTickData {
    /// 源构造（TickNextTickData.cpp:5-7）：`c = ++C`。
    pub fn new(x: i32, y: i32, z: i32, tile_id: i32) -> Self {
        TickNextTickData {
            x,
            y,
            z,
            tile_id,
            delay: 0,
            c: NEXT_C.fetch_add(1, AtomicOrdering::Relaxed) + 1,
        }
    }

    /// 源 `hashCode()`（TickNextTickData.cpp:13-15）。
    pub fn hash_code(&self) -> i32 {
        (((self.x * 128 * 1024) + (self.z * 128) + self.y) * 256) + self.tile_id
    }

    /// 源 `operator==`（:9-11）：`x,y,z,tileId` 相同（不含 delay/c）。
    pub fn same_block(&self, other: &TickNextTickData) -> bool {
        self.x == other.x && self.y == other.y && self.z == other.z && self.tile_id == other.tile_id
    }

    /// 源 `setDelay(long l)`（:17-20）。
    pub fn set_delay(&mut self, delay: i64) {
        self.delay = delay;
    }
}

impl PartialEq for TickNextTickData {
    /// 与 `Ord` 一致（`delay, c`）以匹配 `std::set` 的等价判定语义。
    fn eq(&self, other: &Self) -> bool {
        self.delay == other.delay && self.c == other.c
    }
}
impl Eq for TickNextTickData {}

impl PartialOrd for TickNextTickData {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TickNextTickData {
    /// 源 `operator<`（TickNextTickData.cpp:22-28）：`delay` 升序，其次 `c` 升序。
    fn cmp(&self, other: &Self) -> Ordering {
        match self.delay.cmp(&other.delay) {
            Ordering::Equal => self.c.cmp(&other.c),
            ord => ord,
        }
    }
}
