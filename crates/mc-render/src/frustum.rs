//! 视锥剔除与区块排序（PORT-RENDER-012）。
//!
//! # clippy 豁免
//!
//! `neg_cmp_op_on_partial_ord`：源 `FrustumData.h` 用 `!(... > 0)` 形式
//! （`cubeFullyInFrustum` 的比较方向与 `cubeInFrustum` 相反是**源语义**），
//! f32 无 NaN 输入时等价于 `<=`，但为忠实源形式保留并整体豁免。
//!
//! # 范围
//!
//! 复刻 `Frustum.h:68-160`（平面提取 + normalize）与 `FrustumData.h:33-95`（四种判定）、
//! `DistanceChunkSorter.h:18-24`（排序加权）。proj/modl 矩阵由调用方传入
//!（Rust 无 GL 状态机，`glGetFloatv` 属调用侧）。

#![allow(clippy::neg_cmp_op_on_partial_ord)]

/// 视锥 6 平面（`FrustumData.h:14-26` 常量语义）。
///
/// `planes[side] = [A, B, C, D]`：平面方程 A·x + B·y + C·z + D > 0 为内侧。
#[derive(Debug, Clone)]
pub struct Frustum {
    pub planes: [[f32; 4]; 6],
}

/// 平面索引（`FrustumData.h:14-19`）。
pub mod side {
    pub const RIGHT: usize = 0;
    pub const LEFT: usize = 1;
    pub const BOTTOM: usize = 2;
    pub const TOP: usize = 3;
    pub const BACK: usize = 4;
    pub const FRONT: usize = 5;
}

impl Frustum {
    /// 源 `Frustum::calculateFrustum`（`Frustum.h:68-160`）。
    ///
    /// `proj`/`modl` 为 GL 列主序 4×4（glGetFloatv 输出）。
    /// 平面提取：RIGHT = clip 第 4 行 − 第 1 行，LEFT = +，BOTTOM = 第 4 行 + 第 2 行，
    /// TOP = −，BACK = 第 4 行 − 第 3 行，FRONT = +；normalize 用 `Mth::invSqrt`。
    pub fn calculate(proj: &[f32; 16], modl: &[f32; 16]) -> Frustum {
        let mut clip = [0.0f32; 16];
        // 源 :81-99：clip = modl × proj（16 项组合乘，逐项展开以匹配源索引）
        // #[allow] 抑制 const 索引 0*4/1*4 的 clippy 提示
        #[allow(clippy::erasing_op, clippy::identity_op)]
        for col in 0..4 {
            for row in 0..4 {
                clip[col * 4 + row] = modl[0 * 4 + row] * proj[col * 4 + 0]
                    + modl[1 * 4 + row] * proj[col * 4 + 1]
                    + modl[2 * 4 + row] * proj[col * 4 + 2]
                    + modl[3 * 4 + row] * proj[col * 4 + 3];
            }
        }

        let mut planes = [[0.0f32; 4]; 6];
        // 源 :105-159：六平面提取 + normalize
        // RIGHT = clip[3] - clip[0]（各取行分量）
        planes[side::RIGHT] = [
            clip[3] - clip[0],
            clip[7] - clip[4],
            clip[11] - clip[8],
            clip[15] - clip[12],
        ];
        planes[side::LEFT] = [
            clip[3] + clip[0],
            clip[7] + clip[4],
            clip[11] + clip[8],
            clip[15] + clip[12],
        ];
        planes[side::BOTTOM] = [
            clip[3] + clip[1],
            clip[7] + clip[5],
            clip[11] + clip[9],
            clip[15] + clip[13],
        ];
        planes[side::TOP] = [
            clip[3] - clip[1],
            clip[7] - clip[5],
            clip[11] - clip[9],
            clip[15] - clip[13],
        ];
        planes[side::BACK] = [
            clip[3] - clip[2],
            clip[7] - clip[6],
            clip[11] - clip[10],
            clip[15] - clip[14],
        ];
        planes[side::FRONT] = [
            clip[3] + clip[2],
            clip[7] + clip[6],
            clip[11] + clip[10],
            clip[15] + clip[14],
        ];

        // normalize（源 :49-62）：invMagnitude = Mth::invSqrt(A²+B²+C²)
        for plane in &mut planes {
            let inv_magnitude = mc_core::mth::inv_sqrt(
                plane[0] * plane[0] + plane[1] * plane[1] + plane[2] * plane[2],
            );
            plane[0] *= inv_magnitude;
            plane[1] *= inv_magnitude;
            plane[2] *= inv_magnitude;
            plane[3] *= inv_magnitude;
        }

        Frustum { planes }
    }

    /// 源 `pointInFrustum`（`FrustumData.h:33-44`）：6 平面全 > 0。
    pub fn point_in(&self, x: f32, y: f32, z: f32) -> bool {
        for plane in &self.planes {
            if plane[0] * x + plane[1] * y + plane[2] * z + plane[3] <= 0.0 {
                return false;
            }
        }
        true
    }

    /// 源 `sphereInFrustum`（`FrustumData.h:45-56`）：6 平面 > -radius。
    pub fn sphere_in(&self, x: f32, y: f32, z: f32, radius: f32) -> bool {
        for plane in &self.planes {
            if plane[0] * x + plane[1] * y + plane[2] * z + plane[3] <= -radius {
                return false;
            }
        }
        true
    }

    /// 源 `cubeInFrustum`（`FrustumData.h:74-91`）：
    /// 逐平面 8 顶点全 ≤ 0 → 该平面整体在外 → 剔除；任一顶点 > 0 → 检查下一平面。
    pub fn cube_in(&self, x1: f32, y1: f32, z1: f32, x2: f32, y2: f32, z2: f32) -> bool {
        for plane in &self.planes {
            if plane[0] * x1 + plane[1] * y1 + plane[2] * z1 + plane[3] > 0.0 {
                continue;
            }
            if plane[0] * x2 + plane[1] * y1 + plane[2] * z1 + plane[3] > 0.0 {
                continue;
            }
            if plane[0] * x1 + plane[1] * y2 + plane[2] * z1 + plane[3] > 0.0 {
                continue;
            }
            if plane[0] * x2 + plane[1] * y2 + plane[2] * z1 + plane[3] > 0.0 {
                continue;
            }
            if plane[0] * x1 + plane[1] * y1 + plane[2] * z2 + plane[3] > 0.0 {
                continue;
            }
            if plane[0] * x2 + plane[1] * y1 + plane[2] * z2 + plane[3] > 0.0 {
                continue;
            }
            if plane[0] * x1 + plane[1] * y2 + plane[2] * z2 + plane[3] > 0.0 {
                continue;
            }
            if plane[0] * x2 + plane[1] * y2 + plane[2] * z2 + plane[3] > 0.0 {
                continue;
            }
            return false;
        }
        true
    }

    /// 源 `cubeFullyInFrustum`（`FrustumData.h:57-72`）：
    /// 逐平面 8 顶点全 > 0；任一不满足 → false。比较方向与 `cube_in` 相反。
    pub fn cube_fully_in(&self, x1: f32, y1: f32, z1: f32, x2: f32, y2: f32, z2: f32) -> bool {
        for plane in &self.planes {
            if !(plane[0] * x1 + plane[1] * y1 + plane[2] * z1 + plane[3] > 0.0) {
                return false;
            }
            if !(plane[0] * x2 + plane[1] * y1 + plane[2] * z1 + plane[3] > 0.0) {
                return false;
            }
            if !(plane[0] * x1 + plane[1] * y2 + plane[2] * z1 + plane[3] > 0.0) {
                return false;
            }
            if !(plane[0] * x2 + plane[1] * y2 + plane[2] * z1 + plane[3] > 0.0) {
                return false;
            }
            if !(plane[0] * x1 + plane[1] * y1 + plane[2] * z2 + plane[3] > 0.0) {
                return false;
            }
            if !(plane[0] * x2 + plane[1] * y1 + plane[2] * z2 + plane[3] > 0.0) {
                return false;
            }
            if !(plane[0] * x1 + plane[1] * y2 + plane[2] * z2 + plane[3] > 0.0) {
                return false;
            }
            if !(plane[0] * x2 + plane[1] * y2 + plane[2] * z2 + plane[3] > 0.0) {
                return false;
            }
        }
        true
    }
}

/// 源 `FrustumCuller`（`FrustumCuller.h:9-37`）：prepare 偏移 + isVisible。
pub struct FrustumCuller {
    frustum: Frustum,
    x_off: f32,
    y_off: f32,
    z_off: f32,
}

impl FrustumCuller {
    /// 源构造（`:16-18`）：frustum 由外部 calculate 后传入（Rust 无 GL 状态）。
    pub fn new(frustum: Frustum) -> Self {
        FrustumCuller {
            frustum,
            x_off: 0.0,
            y_off: 0.0,
            z_off: 0.0,
        }
    }

    /// 源 `prepare`（`:20-24`）。
    pub fn prepare(&mut self, x_off: f32, y_off: f32, z_off: f32) {
        self.x_off = x_off;
        self.y_off = y_off;
        self.z_off = z_off;
    }

    /// 源 `cubeInFrustum`（`:30-32`）。
    pub fn cube_in(&self, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> bool {
        self.frustum.cube_in(
            x0 - self.x_off,
            y0 - self.y_off,
            z0 - self.z_off,
            x1 - self.x_off,
            y1 - self.y_off,
            z1 - self.z_off,
        )
    }

    /// 源 `cubeFullyInFrustum`（`:26-28`）。
    pub fn cube_fully_in(&self, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> bool {
        self.frustum.cube_fully_in(
            x0 - self.x_off,
            y0 - self.y_off,
            z0 - self.z_off,
            x1 - self.x_off,
            y1 - self.y_off,
            z1 - self.z_off,
        )
    }

    /// 源 `isVisible`（`:34-36`）。
    pub fn is_visible(&self, bb: &mc_world::phys::aabb::AABB) -> bool {
        self.cube_in(bb.x0, bb.y0, bb.z0, bb.x1, bb.y1, bb.z1)
    }
}

/// `AllowAllCuller`（`AllowAllCuller.h`）：恒可见。
pub struct AllowAllCuller;

impl AllowAllCuller {
    pub fn is_visible(&self, _bb: &mc_world::phys::aabb::AABB) -> bool {
        true
    }
}

/// 源 `DistanceChunkSorter`（`DistanceChunkSorter.h:18-24`）的排序键。
///
/// `distance_to_sqr` 复刻 `Chunk.cpp:187-193`；`y` 为区块原点 y。
/// 加权：距玩家 > 32 格且区块 y < 64 → 距离 ×10（优先渲染近处/高处）。
pub fn distance_sort_key(distance_to_sqr: f32, chunk_y: f32) -> f32 {
    let mut d = distance_to_sqr;
    if d > 32.0 * 32.0 && chunk_y < 64.0 {
        d *= 10.0;
    }
    d
}

/// 对 (chunk 坐标, player 坐标) 序列按源排序键升序排序（稳定排序）。
pub fn distance_chunk_sort(
    chunks: &[(i32, i32, i32)], // 区块原点
    player: (f32, f32, f32),
) -> Vec<usize> {
    // 源 distanceToSqr（Chunk.cpp:187-193）：player 到区块中心 xm/ym/zm
    // xm = x + CHUNK_SIZE/2（源 Chunk 构造，CHUNK_SIZE=16）
    let mut indexed: Vec<(f32, usize)> = chunks
        .iter()
        .enumerate()
        .map(|(i, (cx, cy, cz))| {
            let xm = *cx as f32 + 8.0;
            let ym = *cy as f32 + 8.0;
            let zm = *cz as f32 + 8.0;
            let d = (player.0 - xm) * (player.0 - xm)
                + (player.1 - ym) * (player.1 - ym)
                + (player.2 - zm) * (player.2 - zm);
            (distance_sort_key(d, *cy as f32), i)
        })
        .collect();
    indexed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    indexed.into_iter().map(|(_, i)| i).collect()
}
