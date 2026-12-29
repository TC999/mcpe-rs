//! 程序化纹理图集（源 Textures 的 terrain.png 占位）。
//!
//! 仓库未入库 assets/images/terrain.png（.gitignore:28 忽略 assets），
//! 为保证 S1「Windows 单人可玩」可启动，这里按源图集语义生成 256x256 的
//! 16x16 tile 占位纹理：每个 tile 用其图集索引的确定性配色，
//! 保证 UV 索引（低 4 位列 / 高 4 位行）与源一致（差异登记 D-3）。

/// 图集边长（源 terrain.png 256x256）。
pub const ATLAS_SIZE: u32 = 256;
/// 单 tile 边长。
pub const TILE_SIZE: u32 = 16;

/// 生成 256x256 RGBA 图集。
pub fn procedural_atlas() -> Vec<u8> {
    let mut out = vec![0u8; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize];
    for row in 0..16u32 {
        for col in 0..16u32 {
            let idx = (row << 4) | col;
            // tile 255 保留为纯白（HUD 2D 绘制用：白纹理 × 顶点色）
            if idx == 255 {
                for y in 0..TILE_SIZE {
                    for x in 0..TILE_SIZE {
                        let px = col * TILE_SIZE + x;
                        let py = row * TILE_SIZE + y;
                        let o = ((py * ATLAS_SIZE + px) * 4) as usize;
                        out[o] = 255;
                        out[o + 1] = 255;
                        out[o + 2] = 255;
                        out[o + 3] = 255;
                    }
                }
                continue;
            }
            // 确定性配色：让相邻 tile 可区分，便于肉眼确认 UV 正确
            let base = ((idx * 37) % 200) as u8 + 40;
            let r = base;
            let g = (255 - base).wrapping_add(((idx * 11) % 60) as u8);
            let b = ((idx * 53) % 180) as u8 + 40;
            for y in 0..TILE_SIZE {
                for x in 0..TILE_SIZE {
                    // 每 tile 画 2 像素边框，方便观察 tile 边界
                    let border = x < 1 || y < 1 || x >= TILE_SIZE - 1 || y >= TILE_SIZE - 1;
                    let px = col * TILE_SIZE + x;
                    let py = row * TILE_SIZE + y;
                    let o = ((py * ATLAS_SIZE + px) * 4) as usize;
                    if border {
                        out[o] = r / 3;
                        out[o + 1] = g / 3;
                        out[o + 2] = b / 3;
                    } else {
                        out[o] = r;
                        out[o + 1] = g;
                        out[o + 2] = b;
                    }
                    out[o + 3] = 255;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_size_and_opacity() {
        let a = procedural_atlas();
        assert_eq!(a.len(), (ATLAS_SIZE * ATLAS_SIZE * 4) as usize);
        assert!(a.chunks_exact(4).all(|px| px[3] == 255), "全不透明");
    }

    #[test]
    fn adjacent_tiles_differ() {
        let a = procedural_atlas();
        let px = |col: u32, row: u32| {
            let o = (((row * TILE_SIZE + 8) * ATLAS_SIZE) + col * TILE_SIZE + 8) as usize * 4;
            (a[o], a[o + 1], a[o + 2])
        };
        assert_ne!(px(0, 0), px(1, 0), "相邻 tile 颜色不同");
    }
}
