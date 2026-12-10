//! 液体深度（源 world/level/tile/LiquidTile.h 的 getDepth/getRenderedDepth）。
//! 对应 PORT-CLIENT-066：深度计算、data>=8 归零。

pub fn liquid_depth(match_material: bool, data: i32) -> i32 {
    if !match_material {
        -1
    } else {
        data
    }
}

pub fn liquid_rendered_depth(match_material: bool, data: i32) -> i32 {
    if !match_material {
        return -1;
    }
    let mut d = data;
    if d >= 8 {
        d = 0;
    }
    d
}
