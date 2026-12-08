//! 方块面剔除与 UV 计算（源 `client/renderer/TileRenderer.cpp`）。
//!
//! # 范围
//!
//! 只处理 **普通方块**（`SHAPE_BLOCK`）的六个面。水/仙人掌/十字/楼梯/门/栅栏等
//! 特殊渲染形状由后续卡处理。环境光遮蔽（AO）路径也不在本模块。
//!
//! # 三个关键点
//!
//! 1. **六个面的亮度系数不同**：DOWN 0.5 / UP 1.0 / N/S 0.8 / W/E 0.6
//! 2. **UP 面的亮度替换是双条件**（`yy1 != 1 && !liquid`），其余五面单条件
//! 3. **侧面的 v 轴用 Y 且反转**（`16 - yy1*16`），与 UP/DOWN 用 Z 不同

use crate::tesselator::Tesselator;

/// 方块的六个面（源 `Facing`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockFace {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl BlockFace {
    pub const ALL: [BlockFace; 6] = [
        BlockFace::Down,
        BlockFace::Up,
        BlockFace::North,
        BlockFace::South,
        BlockFace::West,
        BlockFace::East,
    ];

    /// 源 `Facing::DOWN/UP/NORTH/SOUTH/WEST/EAST` 的数值。
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// 渲染所需的方块形状（源 `Tile::xx0..zz1`）。
///
/// 局部坐标，值域通常 0..1，但半砖/楼梯等会越界或收窄。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceParams {
    pub xx0: f32,
    pub yy0: f32,
    pub zz0: f32,
    pub xx1: f32,
    pub yy1: f32,
    pub zz1: f32,
}

impl FaceParams {
    /// 满格方块。
    pub const FULL: FaceParams = FaceParams {
        xx0: 0.0,
        yy0: 0.0,
        zz0: 0.0,
        xx1: 1.0,
        yy1: 1.0,
        zz1: 1.0,
    };

    pub fn new(xx0: f32, yy0: f32, zz0: f32, xx1: f32, yy1: f32, zz1: f32) -> Self {
        FaceParams {
            xx0,
            yy0,
            zz0,
            xx1,
            yy1,
            zz1,
        }
    }
}

/// `TileRenderer` 需要的世界查询接口。
///
/// 光照系统尚未在 `mc-world` 实现，故抽象为 trait，测试时用固定值。
pub trait RenderLevel {
    /// 源 `Tile::getBrightness(level, x, y, z)`。
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32;

    /// 源 `Tile::shouldRenderFace(level, x, y, z, face)`。
    ///
    /// 注意参数是**邻居坐标**，不是方块自身坐标。
    fn should_render_face(&self, x: i32, y: i32, z: i32, face: BlockFace) -> bool;
}

/// 计算 UV 范围（源各 `renderFace*` 的前半段）。
///
/// # 参数
///
/// - `tex`：图集索引（低 4 位是 x 索引，高 4 位是 y 索引）
/// - `axis0`/`axis1`：该面在 UV 平铺方向上的起止（通常是 xx 或 zz）
/// - `flip_v`：侧面为 `true`（用 `16 - yy*16` 反转）
///
/// # 四个易错点
///
/// 1. `xt = (tex & 0xf) << 4`、`yt = tex & 0xf0`（不是移位）
/// 2. `u1/v1` 减 `0.01f` 防渗色
/// 3. 越界回退用 `15.99f` 而非 `16.0f
/// 4. 越界回退是**整对**替换（u0 与 u1 同时改）
fn compute_uv(
    tex: i32,
    axis0: f32,
    axis1: f32,
    flip_v: bool,
    v_lo: f32,
    v_hi: f32,
) -> (f32, f32, f32, f32) {
    let xt = ((tex & 0xf) << 4) as f32;
    let yt = (tex & 0xf0) as f32;

    let mut u0 = (xt + axis0 * 16.0) / 256.0;
    let mut u1 = (xt + axis1 * 16.0 - 0.01) / 256.0;

    let (mut v0, mut v1) = if flip_v {
        // 侧面：v 轴用 Y 且反转
        (
            (yt + 16.0 - v_hi * 16.0) / 256.0,
            (yt + 16.0 - v_lo * 16.0 - 0.01) / 256.0,
        )
    } else {
        // 上下面：v 轴用 Z（不反转）
        (
            (yt + v_lo * 16.0) / 256.0,
            (yt + v_hi * 16.0 - 0.01) / 256.0,
        )
    };

    // 越界回退（整对替换，用 15.99f）
    if axis0 < 0.0 || axis1 > 1.0 {
        u0 = (xt + 0.0 * 15.99) / 256.0;
        u1 = (xt + 1.0 * 15.99) / 256.0;
    }
    if v_lo < 0.0 || v_hi > 1.0 {
        v0 = (yt + 0.0 * 15.99) / 256.0;
        v1 = (yt + 1.0 * 15.99) / 256.0;
    }

    (u0, u1, v0, v1)
}

/// 源 `TileRenderer::renderFaceDown`（`TileRenderer.cpp:1743-1786`）。
pub fn render_face_down(
    t: &mut Tesselator,
    p: &FaceParams,
    x: f32,
    y: f32,
    z: f32,
    tex: i32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let (u0, u1, v0, v1) = compute_uv(tex, p.xx0, p.xx1, false, p.zz0, p.zz1);

    let x0 = x + p.xx0;
    let x1 = x + p.xx1;
    let y0 = y + p.yy0;
    let z0 = z + p.zz0;
    let z1 = z + p.zz1;

    t.vertex_uv(x0, y0, z1, u0, v1);
    t.vertex_uv(x0, y0, z0, u0, v0);
    t.vertex_uv(x1, y0, z0, u1, v0);
    t.vertex_uv(x1, y0, z1, u1, v1);
}

/// 源 `TileRenderer::renderFaceUp`（`TileRenderer.cpp:1788-1831`）。
pub fn render_face_up(
    t: &mut Tesselator,
    p: &FaceParams,
    x: f32,
    y: f32,
    z: f32,
    tex: i32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let (u0, u1, v0, v1) = compute_uv(tex, p.xx0, p.xx1, false, p.zz0, p.zz1);

    let x0 = x + p.xx0;
    let x1 = x + p.xx1;
    let y1 = y + p.yy1;
    let z0 = z + p.zz0;
    let z1 = z + p.zz1;

    // 绕序与 DOWN 相反
    t.vertex_uv(x1, y1, z1, u1, v1);
    t.vertex_uv(x1, y1, z0, u1, v0);
    t.vertex_uv(x0, y1, z0, u0, v0);
    t.vertex_uv(x0, y1, z1, u0, v1);
}

/// 源 `TileRenderer::renderNorth`（`TileRenderer.cpp:1833-1879`）。
pub fn render_north(
    t: &mut Tesselator,
    p: &FaceParams,
    x: f32,
    y: f32,
    z: f32,
    tex: i32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let (u0, u1, v0, v1) = compute_uv(tex, p.xx0, p.xx1, true, p.yy0, p.yy1);

    let x0 = x + p.xx0;
    let x1 = x + p.xx1;
    let y0 = y + p.yy0;
    let y1 = y + p.yy1;
    let z0 = z + p.zz0;

    t.vertex_uv(x0, y1, z0, u1, v0);
    t.vertex_uv(x1, y1, z0, u0, v0);
    t.vertex_uv(x1, y0, z0, u0, v1);
    t.vertex_uv(x0, y0, z0, u1, v1);
}

/// 源 `TileRenderer::renderSouth`（`TileRenderer.cpp:1882-1930`）。
pub fn render_south(
    t: &mut Tesselator,
    p: &FaceParams,
    x: f32,
    y: f32,
    z: f32,
    tex: i32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let (u0, u1, v0, v1) = compute_uv(tex, p.xx0, p.xx1, true, p.yy0, p.yy1);

    let x0 = x + p.xx0;
    let x1 = x + p.xx1;
    let y0 = y + p.yy0;
    let y1 = y + p.yy1;
    let z1 = z + p.zz1;

    t.vertex_uv(x0, y1, z1, u0, v0);
    t.vertex_uv(x0, y0, z1, u0, v1);
    t.vertex_uv(x1, y0, z1, u1, v1);
    t.vertex_uv(x1, y1, z1, u1, v0);
}

/// 源 `TileRenderer::renderWest`（`TileRenderer.cpp:1932-1980`）。
pub fn render_west(
    t: &mut Tesselator,
    p: &FaceParams,
    x: f32,
    y: f32,
    z: f32,
    tex: i32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    // 侧面用 zz 作 U 轴
    let (u0, u1, v0, v1) = compute_uv(tex, p.zz0, p.zz1, true, p.yy0, p.yy1);

    let x0 = x + p.xx0;
    let y0 = y + p.yy0;
    let y1 = y + p.yy1;
    let z0 = z + p.zz0;
    let z1 = z + p.zz1;

    t.vertex_uv(x0, y1, z1, u1, v0);
    t.vertex_uv(x0, y1, z0, u0, v0);
    t.vertex_uv(x0, y0, z0, u0, v1);
    t.vertex_uv(x0, y0, z1, u1, v1);
}

/// 源 `TileRenderer::renderEast`（`TileRenderer.cpp:1982-2030`）。
pub fn render_east(
    t: &mut Tesselator,
    p: &FaceParams,
    x: f32,
    y: f32,
    z: f32,
    tex: i32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let (u0, u1, v0, v1) = compute_uv(tex, p.zz0, p.zz1, true, p.yy0, p.yy1);

    let x1 = x + p.xx1;
    let y0 = y + p.yy0;
    let y1 = y + p.yy1;
    let z0 = z + p.zz0;
    let z1 = z + p.zz1;

    t.vertex_uv(x1, y0, z1, u0, v1);
    t.vertex_uv(x1, y0, z0, u1, v1);
    t.vertex_uv(x1, y1, z0, u1, v0);
    t.vertex_uv(x1, y1, z1, u0, v0);
}

/// 源 `TileRenderer::tesselateBlockInWorld`（`TileRenderer.cpp:44-129`）。
///
/// 返回是否有面被渲染（源 `changed`）。
///
/// # 六个面的亮度系数（源 :54-57）
///
/// | 面 | 系数 |
/// |---|---|
/// | DOWN | 0.5 |
/// | UP | 1.0 |
/// | NORTH / SOUTH | 0.8 |
/// | WEST / EAST | 0.6 |
///
/// # 六个面的「中心亮度替换」条件（易错：UP 是双条件）
///
/// | 面 | 条件 |
/// |---|---|
/// | UP | `yy1 != 1 && !is_liquid` |
/// | NORTH | `zz0 > 0` |
/// | SOUTH | `zz1 < 1` |
/// | WEST | `xx0 > 0` |
/// | EAST | `xx1 < 1` |
/// | DOWN | （无） |
#[allow(clippy::too_many_arguments)]
pub fn tesselate_block_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    params: &FaceParams,
    x: i32,
    y: i32,
    z: i32,
    r: f32,
    g: f32,
    b: f32,
    is_grass: bool,
    is_liquid: bool,
    no_culling: bool,
    texture: &dyn Fn(BlockFace) -> i32,
    fixed_texture: Option<i32>,
) -> bool {
    let xf = x as f32;
    let yf = y as f32;
    let zf = z as f32;

    let mut changed = false;
    let c10 = 0.5f32;
    let c11 = 1.0f32;
    let c2 = 0.8f32;
    let c3 = 0.6f32;

    // 源：if (tt == Tile::grass) r = g = b = 1.0f;
    let (r, g, b) = if is_grass {
        (1.0f32, 1.0f32, 1.0f32)
    } else {
        (r, g, b)
    };

    let r10 = c10 * r;
    let r11 = c11 * r;
    let r2 = c2 * r;
    let r3 = c3 * r;
    let g10 = c10 * g;
    let g11 = c11 * g;
    let g2 = c2 * g;
    let g3 = c3 * g;
    let b10 = c10 * b;
    let b11 = c11 * b;
    let b2 = c2 * b;
    let b3 = c3 * b;

    let center_brightness = level.get_brightness(x, y, z);

    // ---- DOWN ----
    if no_culling || level.should_render_face(x, y - 1, z, BlockFace::Down) {
        let br = level.get_brightness(x, y - 1, z);
        t.color_f32(r10 * br, g10 * br, b10 * br, 1.0);
        render_face_down(
            t,
            params,
            xf,
            yf,
            zf,
            texture(BlockFace::Down),
            fixed_texture,
        );
        changed = true;
    }

    // ---- UP（双条件）----
    if no_culling || level.should_render_face(x, y + 1, z, BlockFace::Up) {
        let mut br = level.get_brightness(x, y + 1, z);
        if params.yy1 != 1.0 && !is_liquid {
            br = center_brightness;
        }
        t.color_f32(r11 * br, g11 * br, b11 * br, 1.0);
        render_face_up(t, params, xf, yf, zf, texture(BlockFace::Up), fixed_texture);
        changed = true;
    }

    // ---- NORTH ----
    if no_culling || level.should_render_face(x, y, z - 1, BlockFace::North) {
        let mut br = level.get_brightness(x, y, z - 1);
        if params.zz0 > 0.0 {
            br = center_brightness;
        }
        t.color_f32(r2 * br, g2 * br, b2 * br, 1.0);
        render_north(
            t,
            params,
            xf,
            yf,
            zf,
            texture(BlockFace::North),
            fixed_texture,
        );
        changed = true;
    }

    // ---- SOUTH ----
    if no_culling || level.should_render_face(x, y, z + 1, BlockFace::South) {
        let mut br = level.get_brightness(x, y, z + 1);
        if params.zz1 < 1.0 {
            br = center_brightness;
        }
        t.color_f32(r2 * br, g2 * br, b2 * br, 1.0);
        render_south(
            t,
            params,
            xf,
            yf,
            zf,
            texture(BlockFace::South),
            fixed_texture,
        );
        changed = true;
    }

    // ---- WEST ----
    if no_culling || level.should_render_face(x - 1, y, z, BlockFace::West) {
        let mut br = level.get_brightness(x - 1, y, z);
        if params.xx0 > 0.0 {
            br = center_brightness;
        }
        t.color_f32(r3 * br, g3 * br, b3 * br, 1.0);
        render_west(
            t,
            params,
            xf,
            yf,
            zf,
            texture(BlockFace::West),
            fixed_texture,
        );
        changed = true;
    }

    // ---- EAST ----
    if no_culling || level.should_render_face(x + 1, y, z, BlockFace::East) {
        let mut br = level.get_brightness(x + 1, y, z);
        if params.xx1 < 1.0 {
            br = center_brightness;
        }
        t.color_f32(r3 * br, g3 * br, b3 * br, 1.0);
        render_east(
            t,
            params,
            xf,
            yf,
            zf,
            texture(BlockFace::East),
            fixed_texture,
        );
        changed = true;
    }

    changed
}
