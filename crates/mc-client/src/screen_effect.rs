//! 水/火屏幕效果参数（源 client/renderer/ItemInHandRenderer.cpp 的 renderWater/renderFire）。
//! 对应 PORT-CLIENT-074：UV 偏移、顶点、平移/旋转参数。

/// 源 renderWater 的几何与 UV。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterOverlay {
    /// 顶点 (x, y, z) 4 个。
    pub verts: [(f32, f32, f32); 4],
    /// 对应 UV 4 个。
    pub uvs: [(f32, f32); 4],
    /// 颜色 alpha。
    pub alpha: f32,
}

pub fn water_overlay(y_rot: f32, x_rot: f32) -> WaterOverlay {
    let size = 4.0f32;
    let x0 = -1.0f32;
    let x1 = 1.0f32;
    let y0 = -1.0f32;
    let y1 = 1.0f32;
    let z0 = -0.5f32;
    let uo = -y_rot / 64.0;
    let vo = x_rot / 64.0;
    WaterOverlay {
        verts: [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)],
        uvs: [
            (size + uo, size + vo),
            (0.0 + uo, size + vo),
            (0.0 + uo, 0.0 + vo),
            (size + uo, 0.0 + vo),
        ],
        alpha: 0.5,
    }
}

/// 一次火焰层（源 renderFire 的循环体）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FireLayer {
    pub verts: [(f32, f32, f32); 4],
    pub uvs: [(f32, f32); 4],
    /// 平移 (x, y, z)。
    pub translate: (f32, f32, f32),
    /// 绕 Y 旋转角度（度）。
    pub rotate_y: f32,
}

pub fn fire_layers(fire_tex: i32) -> [FireLayer; 2] {
    let size = 1.0f32;
    let mut out = [FireLayer {
        verts: [(0.0, 0.0, 0.0); 4],
        uvs: [(0.0, 0.0); 4],
        translate: (0.0, 0.0, 0.0),
        rotate_y: 0.0,
    }; 2];
    for (i, layer) in out.iter_mut().enumerate() {
        let i = i as i32;
        let tex = fire_tex + i * 16;
        let xt = (tex & 0xf) << 4;
        let yt = tex & 0xf0;
        let u0 = xt as f32 / 256.0;
        let u1 = (xt as f32 + 15.99) / 256.0;
        let v0 = yt as f32 / 256.0;
        let v1 = (yt as f32 + 15.99) / 256.0;
        let x0 = (0.0 - size) / 2.0;
        let x1 = x0 + size;
        let y0 = 0.0 - size / 2.0;
        let y1 = y0 + size;
        let z0 = -0.5f32;
        *layer = FireLayer {
            verts: [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)],
            uvs: [(u1, v1), (u0, v1), (u0, v0), (u1, v0)],
            translate: (-((i * 2 - 1) as f32) * 0.24, -0.3, 0.0),
            rotate_y: ((i * 2 - 1) as f32) * 10.0,
        };
    }
    out
}
