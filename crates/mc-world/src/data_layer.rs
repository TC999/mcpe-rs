//! 4-bit 紧凑数组（源 `cpp/handheld/src/world/level/chunk/DataLayer.h`）。
//!
//! 方块元数据、方块光、天空光都用它：每字节存两个 4-bit 值，
//! **偶数 pos 存低 4 位，奇数 pos 存高 4 位**。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-001.md`。

/// 源 `LEVEL_HEIGHT`（`LevelConstants.h:5`）。
pub const LEVEL_HEIGHT: i32 = 128;
/// 源 `CHUNK_WIDTH`（`LevelConstants.h:7`）。
pub const CHUNK_WIDTH: i32 = 16;
/// 源 `CHUNK_DEPTH`（`LevelConstants.h:8`）。
pub const CHUNK_DEPTH: i32 = 16;
/// 源 `CHUNK_COLUMNS = CHUNK_WIDTH * CHUNK_DEPTH`（`LevelConstants.h:11`）。
pub const CHUNK_COLUMNS: i32 = CHUNK_WIDTH * CHUNK_DEPTH;
/// 源 `CHUNK_BLOCK_COUNT = CHUNK_COLUMNS * LEVEL_HEIGHT`（`LevelConstants.h:12`）。
pub const CHUNK_BLOCK_COUNT: i32 = CHUNK_COLUMNS * LEVEL_HEIGHT;

/// 4-bit 紧凑数组。
///
/// 字段与源一一对应；`length` 是**字节数**（源构造函数把元素数右移一位后存入）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataLayer {
    pub data: Vec<u8>,
    pub length: i32,
    pub slot_max: i32,
}

impl DataLayer {
    /// 源 `DataLayer(int length)`（`DataLayer.h:16-21`）。
    ///
    /// `length` 是**元素个数**（如 `ChunkBlockCount`），内部按 `length >> 1` 分配字节。
    pub fn new(element_count: i32) -> Self {
        let bytes = element_count >> 1;
        let mut layer = DataLayer {
            data: vec![0u8; bytes as usize],
            length: bytes,
            slot_max: bytes,
        };
        // 源构造函数调用 setAll(0)；由于 setAll 恒清零，等价于已清零。
        layer.set_all(0);
        layer
    }

    /// 源 `DataLayer(unsigned char* data, int length)`（`DataLayer.h:23-26`）。
    ///
    /// 接管已有缓冲区；`length` 为元素数。
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        let length = bytes.len() as i32;
        DataLayer {
            data: bytes,
            length,
            slot_max: length,
        }
    }

    /// 源 `isValid()`（`DataLayer.h:61-63`）。
    pub fn is_valid(&self) -> bool {
        !self.data.is_empty()
    }

    /// 源 `setAll(int br)`（`DataLayer.h:65-68`）。
    ///
    /// **复刻源缺陷**：`val = br & (br << 4)` 对任何 `br ∈ [0,15]` 恒为 0，
    /// 因此本函数实际效果恒为「全部清零」。实验证实 `setAll(15)` → `data[0] == 0x00`。
    ///
    /// 保留此签名与语义是为了字节级等价（光照初值依赖它）。
    /// 需要「批量填充某个值」时**不能**用本函数，见任务卡 §8 BUG-1。
    pub fn set_all(&mut self, br: i32) {
        let val = (br & (br << 4)) as u8;
        for b in self.data.iter_mut() {
            *b = val;
        }
    }

    /// 源 `get(int pos)`（`DataLayer.h:40-49`）。
    #[inline]
    pub fn get(&self, pos: i32) -> u8 {
        let slot = (pos >> 1) as usize;
        let part = pos & 1;
        if part == 0 {
            self.data[slot] & 0x0f
        } else {
            (self.data[slot] >> 4) & 0x0f
        }
    }

    /// 源 `set(int pos, int val)`（`DataLayer.h:50-59`）。只保留 `val` 的低 4 位。
    #[inline]
    pub fn set(&mut self, pos: i32, val: i32) {
        let slot = (pos >> 1) as usize;
        let part = pos & 1;
        if part == 0 {
            self.data[slot] = (self.data[slot] & 0xf0) | ((val & 0xf) as u8);
        } else {
            self.data[slot] = (self.data[slot] & 0x0f) | (((val & 0xf) as u8) << 4);
        }
    }

    /// 源 `get(x, y, z)`（`DataLayer.h:32-34`）：扁平索引 `x<<11 | z<<7 | y`。
    #[inline]
    pub fn get_at(&self, x: i32, y: i32, z: i32) -> u8 {
        self.get((x << 11) | (z << 7) | y)
    }

    /// 源 `set(x, y, z, val)`（`DataLayer.h:36-38`）。
    #[inline]
    pub fn set_at(&mut self, x: i32, y: i32, z: i32, val: i32) {
        self.set((x << 11) | (z << 7) | y, val);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_source() {
        assert_eq!(LEVEL_HEIGHT, 128);
        assert_eq!(CHUNK_WIDTH, 16);
        assert_eq!(CHUNK_DEPTH, 16);
        assert_eq!(CHUNK_COLUMNS, 256);
        assert_eq!(CHUNK_BLOCK_COUNT, 32768);
    }

    #[test]
    fn constructor_halves_length() {
        // 源：this->length = length >> 1
        let d = DataLayer::new(32768);
        assert_eq!(d.length, 16384);
        assert_eq!(d.slot_max, 16384);
        assert_eq!(d.data.len(), 16384);
    }

    #[test]
    fn packing_even_low_odd_high() {
        // 实验：set(0,5) set(1,10) → data[0] == 0xa5
        let mut d = DataLayer::new(32768);
        d.set(0, 5);
        d.set(1, 10);
        assert_eq!(d.data[0], 0xa5);
        assert_eq!(d.get(0), 5);
        assert_eq!(d.get(1), 10);
    }

    #[test]
    fn value_is_truncated_to_four_bits() {
        let mut d = DataLayer::new(32768);
        d.set(0, 0xff);
        assert_eq!(d.data[0], 0x0f);
        assert_eq!(d.get(0), 15);
    }

    #[test]
    fn three_d_index_matches_source() {
        // 源 DataLayer.h:33 `get(x << 11 | z << 7 | y)` —— 注意 **z 在中间，y 在最后**，
        // 不是按 (x,y,z) 的自然顺序。
        // x=1, y=2, z=3  →  1<<11 | 3<<7 | 2 = 2048 | 384 | 2 = 2434
        let mut d = DataLayer::new(32768);
        d.set_at(1, 2, 3, 7);
        assert_eq!(d.get_at(1, 2, 3), 7);
        assert_eq!((1 << 11) | (3 << 7) | 2, 2434);
        assert_eq!(d.get(2434), 7);

        // 反证：若误按 (x,y,z) 顺序组合会得到不同索引
        assert_ne!((1 << 11) | (2 << 7) | 3, 2434);
    }

    #[test]
    fn set_all_is_broken_in_source_and_we_replicate_it() {
        // 源：val = br & (br << 4)，对 br ∈ [0,15] 恒为 0
        for br in 0..=15 {
            let mut d = DataLayer::new(32768);
            d.set_all(br);
            assert_eq!(d.data[0], 0, "setAll({br}) 必须清零（源缺陷）");
        }
        // 反证：如果源写的是 (br | br<<4)，setAll(15) 应为 0xff
        assert_eq!(15 & (15 << 4), 0);
        assert_eq!(15 | (15 << 4), 0xff);
    }

    #[test]
    fn set_preserves_other_half() {
        let mut d = DataLayer::new(32768);
        d.set(0, 3);
        d.set(1, 4);
        d.set(0, 9);
        assert_eq!(d.get(0), 9);
        assert_eq!(d.get(1), 4, "修改低位不得影响高位");
    }
}
