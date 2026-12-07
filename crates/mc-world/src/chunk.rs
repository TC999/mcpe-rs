//! 区块四段数据与序列化（源 `LevelChunk.cpp:630-704`）。
//!
//! 只移植**数据布局**，不含实体 / TileEntity / 光照传播（另立卡）。
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-001.md`。

use crate::data_layer::{DataLayer, CHUNK_BLOCK_COUNT};

/// 区块的四段数组，布局与源 `LevelChunk` 一致。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkData {
    /// 方块 ID，每方块 1 字节（源 `blocks`）。
    pub blocks: Vec<u8>,
    /// 方块元数据，4-bit（源 `data`）。
    pub data: DataLayer,
    /// 方块光，4-bit（源 `blockLight`）。
    pub block_light: DataLayer,
    /// 天空光，4-bit（源 `skyLight`）。
    pub sky_light: DataLayer,
}

impl Default for ChunkData {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkData {
    /// 全零区块（对应源 `LevelChunk(level, x, z)` 的构造路径）。
    pub fn new() -> Self {
        ChunkData {
            blocks: vec![0u8; CHUNK_BLOCK_COUNT as usize],
            data: DataLayer::new(CHUNK_BLOCK_COUNT),
            block_light: DataLayer::new(CHUNK_BLOCK_COUNT),
            sky_light: DataLayer::new(CHUNK_BLOCK_COUNT),
        }
    }

    /// 序列化后的总字节数（整块，`y0=0, y1=LEVEL_HEIGHT`）。
    pub fn serialized_len() -> usize {
        // blocks: 32768 字节；其余三段各 16384 字节
        CHUNK_BLOCK_COUNT as usize + 3 * (CHUNK_BLOCK_COUNT as usize / 2)
    }

    /// 源 `LevelChunk::getBlocksAndData`（`LevelChunk.cpp:630-665`）。
    ///
    /// 把 `[x0,x1) × [z0,z1) × [y0,y1)` 范围内的数据写入 `out[p..]`，返回新的 `p`。
    ///
    /// 段顺序固定：blocks → data → blockLight → skyLight。
    /// 每段内层循环顺序固定：外层 `x`，内层 `z`。
    ///
    /// # Panics
    /// 缓冲区不足或范围越界时 panic（源为 `memcpy` 越界 UB；按决策 B 改为 panic）。
    #[allow(clippy::too_many_arguments)]
    pub fn get_blocks_and_data(
        &self,
        out: &mut [u8],
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        mut p: i32,
    ) -> i32 {
        let mut len = y1 - y0;
        for x in x0..x1 {
            for z in z0..z1 {
                let slot = (x << 11) | (z << 7) | y0;
                let src = &self.blocks[slot as usize..(slot + len) as usize];
                out[p as usize..(p + len) as usize].copy_from_slice(src);
                p += len;
            }
        }

        // 半字节段：源 len = (y1 - y0) / 2（奇数时向下取整，见任务卡 RISK-1）
        len = (y1 - y0) / 2;
        for layer in [&self.data, &self.block_light, &self.sky_light] {
            for x in x0..x1 {
                for z in z0..z1 {
                    let slot = (((x << 11) | (z << 7) | y0) >> 1) as usize;
                    let src = &layer.data[slot..slot + len as usize];
                    out[p as usize..(p + len) as usize].copy_from_slice(src);
                    p += len;
                }
            }
        }

        p
    }

    /// 源 `LevelChunk::setBlocksAndData`（`LevelChunk.cpp:667-704`）。
    ///
    /// 严格逆操作。注意源在写完 blocks 后会调用 `recalcHeightmapOnly()`——
    /// 高度图属于 `LevelChunk` 而非本结构，故此处不实现（另立卡）。
    ///
    /// # Panics
    /// 缓冲区不足或范围越界时 panic（决策 B）。
    #[allow(clippy::too_many_arguments)]
    pub fn set_blocks_and_data(
        &mut self,
        input: &[u8],
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        mut p: i32,
    ) -> i32 {
        let mut len = y1 - y0;
        for x in x0..x1 {
            for z in z0..z1 {
                let slot = (x << 11) | (z << 7) | y0;
                self.blocks[slot as usize..(slot + len) as usize]
                    .copy_from_slice(&input[p as usize..(p + len) as usize]);
                p += len;
            }
        }

        len = (y1 - y0) / 2;
        for layer in [&mut self.data, &mut self.block_light, &mut self.sky_light] {
            for x in x0..x1 {
                for z in z0..z1 {
                    let slot = (((x << 11) | (z << 7) | y0) >> 1) as usize;
                    layer.data[slot..slot + len as usize]
                        .copy_from_slice(&input[p as usize..(p + len) as usize]);
                    p += len;
                }
            }
        }

        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_layer::{CHUNK_WIDTH, LEVEL_HEIGHT};

    #[test]
    fn serialized_len_is_expected() {
        // 32768 + 3 * 16384 = 81920
        assert_eq!(ChunkData::serialized_len(), 81920);
    }

    #[test]
    fn full_chunk_round_trip() {
        let mut c = ChunkData::new();
        // 填入可区分的图案
        for i in 0..c.blocks.len() {
            c.blocks[i] = (i % 251) as u8;
        }
        for i in 0..c.data.data.len() {
            c.data.data[i] = (i % 251) as u8;
            c.block_light.data[i] = ((i * 3) % 251) as u8;
            c.sky_light.data[i] = ((i * 7) % 251) as u8;
        }

        let mut buf = vec![0u8; ChunkData::serialized_len()];
        let end = c.get_blocks_and_data(&mut buf, 0, 0, 0, CHUNK_WIDTH, LEVEL_HEIGHT, 16, 0);
        assert!(end > 0);

        let mut back = ChunkData::new();
        let end2 = back.set_blocks_and_data(&buf, 0, 0, 0, 16, LEVEL_HEIGHT, 16, 0);
        assert_eq!(end, end2);
        assert_eq!(back.blocks, c.blocks);
        assert_eq!(back.data, c.data);
        assert_eq!(back.block_light, c.block_light);
        assert_eq!(back.sky_light, c.sky_light);
    }

    #[test]
    fn segment_order_is_blocks_then_data_then_light() {
        let mut c = ChunkData::new();
        c.blocks[0] = 0xAA;
        c.data.data[0] = 0xBB;
        c.block_light.data[0] = 0xCC;
        c.sky_light.data[0] = 0xDD;

        let mut buf = vec![0u8; ChunkData::serialized_len()];
        c.get_blocks_and_data(&mut buf, 0, 0, 0, 16, LEVEL_HEIGHT, 16, 0);

        // 第一段（blocks）起点
        assert_eq!(buf[0], 0xAA, "blocks 段在最前");
        // 第二段（data）起点 = 32768
        assert_eq!(buf[32768], 0xBB, "data 段紧随 blocks");
        // 第三段（blockLight）= 32768 + 16384
        assert_eq!(buf[32768 + 16384], 0xCC, "blockLight 段第三");
        // 第四段（skyLight）= 32768 + 2*16384
        assert_eq!(buf[32768 + 2 * 16384], 0xDD, "skyLight 段最后");
    }
}
