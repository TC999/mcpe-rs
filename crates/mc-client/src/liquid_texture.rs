//! 液体纹理选择（源 world/level/tile/LiquidTile.h 的 getTexture）。
//! 对应 PORT-CLIENT-071：顶/底面用静态纹理，侧面用流动纹理。

pub fn liquid_texture(tex: i32, face: i32) -> i32 {
    if face == 0 || face == 1 {
        tex
    } else {
        tex + 1
    }
}
