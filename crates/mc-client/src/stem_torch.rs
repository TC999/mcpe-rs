//! 茎秆与火把几何（源 client/renderer/TileRenderer.cpp 的 tesselateStemInWorld/tesselateTorch）。
//! 对应 PORT-CLIENT-083：茎秆连接分支、火把 UV 与小十字参数。

/// 茎秆两个部分的描述：高度与是否带方向。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemPart {
    /// 段高度。
    pub height: f32,
    /// 是否带方向段（源 tesselateStemDirTexture）。
    pub directional: bool,
}

/// 源 tesselateStemInWorld 的分支：dir<0 单段（yy1），否则两段（0.5 + 方向）。
pub fn stem_parts(connect_dir: i32, yy1: f32) -> Vec<StemPart> {
    if connect_dir < 0 {
        vec![StemPart {
            height: yy1,
            directional: false,
        }]
    } else {
        vec![
            StemPart {
                height: 0.5,
                directional: false,
            },
            StemPart {
                height: yy1,
                directional: true,
            },
        ]
    }
}

/// 茎秆的位置 y 偏移（源 y - 1/16）。
pub fn stem_y_offset(y: i32) -> f32 {
    y as f32 - 1.0 / 16.0
}

/// 火把 UV 参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TorchUv {
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
    pub uc0: f32,
    pub vc0: f32,
    pub uc1: f32,
    pub vc1: f32,
}

pub fn torch_uv(tex: i32) -> TorchUv {
    let xt = (tex & 0xf) << 4;
    let yt = tex & 0xf0;
    let u0 = xt as f32 / 256.0;
    let u1 = (xt as f32 + 15.99) / 256.0;
    let v0 = yt as f32 / 256.0;
    let v1 = (yt as f32 + 15.99) / 256.0;
    TorchUv {
        u0,
        u1,
        v0,
        v1,
        uc0: u0 + 7.0 / 256.0,
        vc0: v0 + 6.0 / 256.0,
        uc1: u0 + 9.0 / 256.0,
        vc1: v0 + 8.0 / 256.0,
    }
}

/// 火把常量：小十字半径 1/16、高度 10/16。
pub const TORCH_RADIUS: f32 = 1.0 / 16.0;
pub const TORCH_HEIGHT: f32 = 10.0 / 16.0;
