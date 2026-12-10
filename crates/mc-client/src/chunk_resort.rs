//! 区块位置环绕与范围（源 client/renderer/LevelRenderer.cpp 的 resortChunks）。
//! 对应 PORT-CLIENT-104：无限世界的区块位置折叠与 min/max 范围统计。

use crate::chunk_grid::{ChunkGrid, CHUNK_SIZE};

/// 环绕后的区间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkBounds {
    pub x_min: i32,
    pub x_max: i32,
    pub y_min: i32,
    pub y_max: i32,
    pub z_min: i32,
    pub z_max: i32,
}

/// 单轴折叠：xx = index*CHUNK_SIZE；off = xx+s1-center；
/// 若 off<0 则 off -= (s2-1)；off /= s2；xx -= off*s2。
pub fn fold_axis(index: i32, center: i32, s2: i32, s1: i32) -> i32 {
    let mut xx = index * CHUNK_SIZE;
    let mut off = xx + s1 - center;
    if off < 0 {
        off -= s2 - 1;
    }
    off /= s2;
    xx -= off * s2;
    xx
}

/// 源 resortChunks 的位置折叠与范围统计。
pub fn resort_positions(grid: &ChunkGrid, xc: i32, yc: i32, zc: i32) -> ChunkBounds {
    let xc = xc - CHUNK_SIZE / 2;
    let zc = zc - CHUNK_SIZE / 2;
    let _ = yc; // 源中 yc 的偏移被注释掉

    let s2 = grid.x_chunks * CHUNK_SIZE;
    let s1 = s2 / 2;

    let mut b = ChunkBounds {
        x_min: i32::MAX,
        x_max: i32::MIN,
        y_min: i32::MAX,
        y_max: i32::MIN,
        z_min: i32::MAX,
        z_max: i32::MIN,
    };

    for x in 0..grid.x_chunks {
        let xx = fold_axis(x, xc, s2, s1);
        b.x_min = b.x_min.min(xx);
        b.x_max = b.x_max.max(xx);

        for z in 0..grid.z_chunks {
            let zz = fold_axis(z, zc, s2, s1);
            b.z_min = b.z_min.min(zz);
            b.z_max = b.z_max.max(zz);

            for y in 0..grid.y_chunks {
                let yy = y * CHUNK_SIZE;
                b.y_min = b.y_min.min(yy);
                b.y_max = b.y_max.max(yy);
            }
        }
    }

    b
}
