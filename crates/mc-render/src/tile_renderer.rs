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

    /// 源 `Level::getData(x, y, z)`（PORT-RENDER-004 起使用）。
    ///
    /// 默认返回 0，未使用该能力的实现无需覆写。
    fn get_data(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }

    /// 源 `Tile::getColor(level, x, y, z)`（PORT-RENDER-004 起使用）。
    ///
    /// 返回打包的 RGB（`(col >> 16) & 0xff` 为红等）。默认 0xffffffff（白，i32 下为 -1）。
    fn get_color(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        -1
    }

    /// 源 `Tile::lightEmission[id]`（PORT-RENDER-004 起使用）。
    ///
    /// 默认 0（不发光）。
    fn light_emission(&self, _tile_id: i32) -> i32 {
        0
    }

    /// 源 `level->getMaterial(x, y, z)` 的类别判断（PORT-RENDER-005 起使用）。
    ///
    /// 供 `getWaterHeight` 做「材质相等 / `isSolid`」判断。
    /// 默认 `MaterialKind::NonSolid`。
    fn get_material_kind(&self, _x: i32, _y: i32, _z: i32) -> MaterialKind {
        MaterialKind::NonSolid
    }

    /// 源 `Level::getTile(x, y, z)`（PORT-RENDER-006 栅栏连接判断使用）。默认 0（空气）。
    fn get_tile(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }

    /// 源语义「`material->isSolidBlocking() && isCubeShaped() && material != vegetable`」
    /// （`FenceTile.h:109-110`）。默认 false。
    fn can_fence_connect(&self, _tile_id: i32) -> bool {
        false
    }
}

/// 材质类别（源 `Material` 的渲染相关语义子集）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    /// 与当前液体同类（源 `m == this->material`）。
    Water,
    /// 岩浆（源 `Material::lava`，`getWaterHeight` 里按同类处理）。
    Lava,
    /// 固体（源 `tm->isSolid()` 为真）。
    Solid,
    /// 非固体（空气等，`getWaterHeight` 里 `h += 1`）。
    NonSolid,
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

// ═══════════════════════════════════════════════════════════════════════════════
// 特殊形状：悬挂/植物类（PORT-RENDER-004）
// 源 `TileRenderer.cpp:195-270, 272-329, 330-382, 384-422, 423-508, 1735-1741, 2749-2811`
// ═══════════════════════════════════════════════════════════════════════════════

/// 源 `TileRenderer::tesselateTorch`（`TileRenderer.cpp:330-382`）。
///
/// **20 个输入顶点**（顶面 4 + 四面各 4），四边形模式下展开为 30 个输出顶点。
///
/// # 易错点
///
/// 1. `x += 0.5f; z += 0.5f` **先执行**，再算 `x0/x1/z0/z1`；
/// 2. 顶面用子格 `uc/vc`（7~9、6~8），四面用全格 `u0/u1/v0/v1`；
/// 3. 顶面高度 `h = 10/16`，四面底端贴 `y+0`、顶端贴 `y+1`；
/// 4. 四个侧面的绕序各不相同，逐组对照源。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_torch(
    t: &mut Tesselator,
    tex: i32,
    x: f32,
    y: f32,
    z: f32,
    xxa: f32,
    zza: f32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let xt = ((tex & 0xf) << 4) as f32;
    let yt = (tex & 0xf0) as f32;
    let u0 = xt / 256.0;
    let u1 = (xt + 15.99) / 256.0;
    let v0 = yt / 256.0;
    let v1 = (yt + 15.99) / 256.0;

    let uc0 = u0 + 7.0 / 256.0;
    let vc0 = v0 + 6.0 / 256.0;
    let uc1 = u0 + 9.0 / 256.0;
    let vc1 = v0 + 8.0 / 256.0;

    // 源：先居中，再算 x0/x1/z0/z1
    let x = x + 0.5;
    let z = z + 0.5;
    let x0 = x - 0.5;
    let x1 = x + 0.5;
    let z0 = z - 0.5;
    let z1 = z + 0.5;
    let r = 1.0 / 16.0;

    let h = 10.0 / 16.0;

    // 顶面（uc/vc 子格）
    t.vertex_uv(
        x + xxa * (1.0 - h) - r,
        y + h,
        z + zza * (1.0 - h) - r,
        uc0,
        vc0,
    );
    t.vertex_uv(
        x + xxa * (1.0 - h) - r,
        y + h,
        z + zza * (1.0 - h) + r,
        uc0,
        vc1,
    );
    t.vertex_uv(
        x + xxa * (1.0 - h) + r,
        y + h,
        z + zza * (1.0 - h) + r,
        uc1,
        vc1,
    );
    t.vertex_uv(
        x + xxa * (1.0 - h) + r,
        y + h,
        z + zza * (1.0 - h) - r,
        uc1,
        vc0,
    );

    // 四面（全格 UV），绕序各不相同
    t.vertex_uv(x - r, y + 1.0, z0, u0, v0);
    t.vertex_uv(x - r + xxa, y + 0.0, z0 + zza, u0, v1);
    t.vertex_uv(x - r + xxa, y + 0.0, z1 + zza, u1, v1);
    t.vertex_uv(x - r, y + 1.0, z1, u1, v0);

    t.vertex_uv(x + r, y + 1.0, z1, u0, v0);
    t.vertex_uv(x + xxa + r, y + 0.0, z1 + zza, u0, v1);
    t.vertex_uv(x + xxa + r, y + 0.0, z0 + zza, u1, v1);
    t.vertex_uv(x + r, y + 1.0, z0, u1, v0);

    t.vertex_uv(x0, y + 1.0, z + r, u0, v0);
    t.vertex_uv(x0 + xxa, y + 0.0, z + r + zza, u0, v1);
    t.vertex_uv(x1 + xxa, y + 0.0, z + r + zza, u1, v1);
    t.vertex_uv(x1, y + 1.0, z + r, u1, v0);

    t.vertex_uv(x1, y + 1.0, z - r, u0, v0);
    t.vertex_uv(x1 + xxa, y + 0.0, z - r + zza, u0, v1);
    t.vertex_uv(x0 + xxa, y + 0.0, z - r + zza, u1, v1);
    t.vertex_uv(x0, y + 1.0, z - r, u1, v0);
}

/// 源 `TileRenderer::tesselateTorchInWorld`（`TileRenderer.cpp:195-220`）。
///
/// `dir`（`getData`）：0=立地 1=西 2=东 3=北 4=南。
/// 发光方块（`lightEmission > 0`）亮度强制 1.0。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_torch_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    tile_id: i32,
    tex: i32,
    fixed_texture: Option<i32>,
) -> bool {
    let dir = level.get_data(x, y, z);

    let mut br = level.get_brightness(x, y, z);
    if level.light_emission(tile_id) > 0 {
        br = 1.0;
    }
    t.color_f32_rgb(br, br, br);

    let r = 0.40f32;
    let r2 = 0.5f32 - r;
    let h = 0.20f32;
    let xf = x as f32;
    let yf = y as f32;
    let zf = z as f32;

    match dir {
        1 => tesselate_torch(t, tex, xf - r2, yf + h, zf, -r, 0.0, fixed_texture),
        2 => tesselate_torch(t, tex, xf + r2, yf + h, zf, r, 0.0, fixed_texture),
        3 => tesselate_torch(t, tex, xf, yf + h, zf - r2, 0.0, -r, fixed_texture),
        4 => tesselate_torch(t, tex, xf, yf + h, zf + r2, 0.0, r, fixed_texture),
        _ => tesselate_torch(t, tex, xf, yf, zf, 0.0, 0.0, fixed_texture),
    }
    true
}

/// 源 `TileRenderer::tesselateCrossTexture`（`TileRenderer.cpp:384-422`）。
///
/// **16 个输入顶点**（4 组四边形，构成 X 形交叉）。
pub fn tesselate_cross_texture(
    t: &mut Tesselator,
    tex: i32,
    x: f32,
    y: f32,
    z: f32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let xt = ((tex & 0xf) << 4) as f32;
    let yt = (tex & 0xf0) as f32;
    let u0 = xt / 256.0;
    let u1 = (xt + 15.99) / 256.0;
    let v0 = yt / 256.0;
    let v1 = (yt + 15.99) / 256.0;

    let x0 = x + 0.5 - 0.45;
    let x1 = x + 0.5 + 0.45;
    let z0 = z + 0.5 - 0.45;
    let z1 = z + 0.5 + 0.45;

    t.vertex_uv(x0, y + 1.0, z0, u0, v0);
    t.vertex_uv(x0, y + 0.0, z0, u0, v1);
    t.vertex_uv(x1, y + 0.0, z1, u1, v1);
    t.vertex_uv(x1, y + 1.0, z1, u1, v0);

    t.vertex_uv(x1, y + 1.0, z1, u0, v0);
    t.vertex_uv(x1, y + 0.0, z1, u0, v1);
    t.vertex_uv(x0, y + 0.0, z0, u1, v1);
    t.vertex_uv(x0, y + 1.0, z0, u1, v0);

    t.vertex_uv(x0, y + 1.0, z1, u0, v0);
    t.vertex_uv(x0, y + 0.0, z1, u0, v1);
    t.vertex_uv(x1, y + 0.0, z0, u1, v1);
    t.vertex_uv(x1, y + 1.0, z0, u1, v0);

    t.vertex_uv(x1, y + 1.0, z0, u0, v0);
    t.vertex_uv(x1, y + 0.0, z0, u0, v1);
    t.vertex_uv(x0, y + 0.0, z1, u1, v1);
    t.vertex_uv(x0, y + 1.0, z1, u1, v0);
}

/// 源 `TileRenderer::tesselateCrossInWorld`（`TileRenderer.cpp:272-306`）。
///
/// `is_tallgrass` 为真时执行种子抖动（源仅对 `Tile::tallgrass` 生效）。
///
/// # 关键：种子用 32 位回绕运算
///
/// 源 `long` 在 Windows（LLP64）与 Android（LP32）均为 **32 位**，
/// `seed * seed * 42317861` 必然回绕。Rust 必须用 `wrapping_mul`，
/// **不能**用 i64（值域约 2^62，会溢出 panic 或结果不同）。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_cross_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    is_tallgrass: bool,
    tex: i32,
    fixed_texture: Option<i32>,
) -> bool {
    let br = level.get_brightness(x, y, z);
    let col = level.get_color(x, y, z);
    let r = ((col >> 16) & 0xff) as f32 / 255.0;
    let g = ((col >> 8) & 0xff) as f32 / 255.0;
    let b = (col & 0xff) as f32 / 255.0;
    t.color_f32_rgb(br * r, br * g, br * b);

    let mut xt = x as f32;
    let mut yt = y as f32;
    let mut zt = z as f32;

    if is_tallgrass {
        // 源 :288-289：long（32 位）回绕运算
        let seed = x.wrapping_mul(3129871) ^ z.wrapping_mul(116129781) ^ y;
        let seed = seed
            .wrapping_mul(seed)
            .wrapping_mul(42317861)
            .wrapping_add(seed.wrapping_mul(11));
        xt += ((((seed >> 16) & 0xf) as f32 / 15.0) - 0.5) * 0.5;
        yt += ((((seed >> 20) & 0xf) as f32 / 15.0) - 1.0) * 0.2;
        zt += ((((seed >> 24) & 0xf) as f32 / 15.0) - 0.5) * 0.5;
    }

    tesselate_cross_texture(t, tex, xt, yt, zt, fixed_texture);
    true
}

/// 源 `TileRenderer::tesselateStemTexture`（`TileRenderer.cpp:423-458`）。
///
/// **16 个输入顶点**。
///
/// # 易错点
///
/// `v1 = (yt + 15.99f * h) / 256`——**v1 乘 h**，u 不乘。
pub fn tesselate_stem_texture(
    t: &mut Tesselator,
    tex: i32,
    h: f32,
    x: f32,
    y: f32,
    z: f32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let xt = ((tex & 0xf) << 4) as f32;
    let yt = (tex & 0xf0) as f32;
    let u0 = xt / 256.0;
    let u1 = (xt + 15.99) / 256.0;
    let v0 = yt / 256.0;
    let v1 = (yt + 15.99 * h) / 256.0;

    let x0 = x + 0.5 - 0.45;
    let x1 = x + 0.5 + 0.45;
    let z0 = z + 0.5 - 0.45;
    let z1 = z + 0.5 + 0.45;

    t.vertex_uv(x0, y + h, z0, u0, v0);
    t.vertex_uv(x0, y + 0.0, z0, u0, v1);
    t.vertex_uv(x1, y + 0.0, z1, u1, v1);
    t.vertex_uv(x1, y + h, z1, u1, v0);

    t.vertex_uv(x1, y + h, z1, u0, v0);
    t.vertex_uv(x1, y + 0.0, z1, u0, v1);
    t.vertex_uv(x0, y + 0.0, z0, u1, v1);
    t.vertex_uv(x0, y + h, z0, u1, v0);

    t.vertex_uv(x0, y + h, z1, u0, v0);
    t.vertex_uv(x0, y + 0.0, z1, u0, v1);
    t.vertex_uv(x1, y + 0.0, z0, u1, v1);
    t.vertex_uv(x1, y + h, z0, u1, v0);

    t.vertex_uv(x1, y + h, z0, u0, v0);
    t.vertex_uv(x1, y + 0.0, z0, u0, v1);
    t.vertex_uv(x0, y + 0.0, z1, u1, v1);
    t.vertex_uv(x0, y + h, z1, u1, v0);
}

/// 源 `TileRenderer::tesselateStemDirTexture`（`TileRenderer.cpp:459-508`）。
///
/// **8 个输入顶点**（2 组四边形）。
///
/// # 易错点
///
/// 1. 贴图 **+16** 换行（源 `getTexture(0, data) + 16`）；
/// 2. 形状是**满格**（x0=x, x1=x+1），非 0.05/0.95；
/// 3. `(dir + 1) / 2 % 2 == 1` 是**整数除法**，交换 u0/u1；
/// 4. `dir < 2` → 竖面在 z=zm；`dir >= 2` → 竖面在 x=xm。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_stem_dir_texture(
    t: &mut Tesselator,
    tex: i32,
    dir: i32,
    h: f32,
    x: f32,
    y: f32,
    z: f32,
    fixed_texture: Option<i32>,
) {
    // 源：tex = getTexture(0, data) + 16
    let tex = fixed_texture.unwrap_or(tex + 16);
    let xt = ((tex & 0xf) << 4) as f32;
    let yt = (tex & 0xf0) as f32;
    let u0 = xt / 256.0;
    let u1 = (xt + 15.99) / 256.0;
    let v0 = yt / 256.0;
    let v1 = (yt + 15.99 * h) / 256.0;

    // 满格形状
    let x0 = x + 0.5 - 0.5;
    let x1 = x + 0.5 + 0.5;
    let z0 = z + 0.5 - 0.5;
    let z1 = z + 0.5 + 0.5;

    let xm = x + 0.5;
    let zm = z + 0.5;

    // 整数除法：(dir + 1) / 2 % 2 == 1 ⇒ 交换 u0/u1
    let (u0, u1) = if (dir + 1) / 2 % 2 == 1 {
        (u1, u0)
    } else {
        (u0, u1)
    };

    if dir < 2 {
        t.vertex_uv(x0, y + h, zm, u0, v0);
        t.vertex_uv(x0, y + 0.0, zm, u0, v1);
        t.vertex_uv(x1, y + 0.0, zm, u1, v1);
        t.vertex_uv(x1, y + h, zm, u1, v0);

        t.vertex_uv(x1, y + h, zm, u1, v0);
        t.vertex_uv(x1, y + 0.0, zm, u1, v1);
        t.vertex_uv(x0, y + 0.0, zm, u0, v1);
        t.vertex_uv(x0, y + h, zm, u0, v0);
    } else {
        t.vertex_uv(xm, y + h, z1, u0, v0);
        t.vertex_uv(xm, y + 0.0, z1, u0, v1);
        t.vertex_uv(xm, y + 0.0, z0, u1, v1);
        t.vertex_uv(xm, y + h, z0, u1, v0);

        t.vertex_uv(xm, y + h, z0, u1, v0);
        t.vertex_uv(xm, y + 0.0, z0, u1, v1);
        t.vertex_uv(xm, y + 0.0, z1, u0, v1);
        t.vertex_uv(xm, y + h, z1, u0, v0);
    }
}

/// 源 `TileRenderer::tesselateStemInWorld`（`TileRenderer.cpp:307-329`）。
///
/// `dir` / `yy1` 由调用方经 `updateShape` / `getConnectDir` 计算后传入
///（mc-world 职责，渲染层不维护方块状态）。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_stem_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    dir: i32,
    yy1: f32,
    tex: i32,
    fixed_texture: Option<i32>,
) -> bool {
    let br = level.get_brightness(x, y, z);
    let col = level.get_color(x, y, z);
    let r = ((col >> 16) & 0xff) as f32 / 255.0;
    let g = ((col >> 8) & 0xff) as f32 / 255.0;
    let b = (col & 0xff) as f32 / 255.0;
    t.color_f32_rgb(br * r, br * g, br * b);

    // 源：y - 1 / 16.0f = y - 0.0625f
    let yf = y as f32 - 1.0 / 16.0;
    let xf = x as f32;
    let zf = z as f32;

    if dir < 0 {
        tesselate_stem_texture(t, tex, yy1, xf, yf, zf, fixed_texture);
    } else {
        tesselate_stem_texture(t, tex, 0.5, xf, yf, zf, fixed_texture);
        tesselate_stem_dir_texture(t, tex, dir, yy1, xf, yf, zf, fixed_texture);
    }
    true
}

/// 源 `TileRenderer::tesselateLadderInWorld`（`TileRenderer.cpp:222-270`）。
///
/// `face`（`getData`）：5=NORTH 侧、4=WEST 侧、3=SOUTH 侧、2=EAST 侧，
/// 只渲染对应面（顶点坐标偏移见源，逐行对照）。
pub fn tesselate_ladder_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    tex: i32,
    fixed_texture: Option<i32>,
) -> bool {
    let tex = fixed_texture.unwrap_or(tex);
    let br = level.get_brightness(x, y, z);
    t.color_f32_rgb(br, br, br);

    let xt = ((tex & 0xf) << 4) as f32;
    let yt = (tex & 0xf0) as f32;
    let u0 = xt / 256.0;
    let u1 = (xt + 15.99) / 256.0;
    let v0 = yt / 256.0;
    let v1 = (yt + 15.99) / 256.0;

    let face = level.get_data(x, y, z);
    let o = 0.0 / 16.0;
    let r = 0.05f32;
    let xf = x as f32;
    let yf = y as f32;
    let zf = z as f32;

    if face == 5 {
        t.vertex_uv(xf + r, yf + 1.0 + o, zf + 1.0 + o, u0, v0);
        t.vertex_uv(xf + r, yf + 0.0 - o, zf + 1.0 + o, u0, v1);
        t.vertex_uv(xf + r, yf + 0.0 - o, zf + 0.0 - o, u1, v1);
        t.vertex_uv(xf + r, yf + 1.0 + o, zf + 0.0 - o, u1, v0);
    }
    if face == 4 {
        t.vertex_uv(xf + 1.0 - r, yf + 0.0 - o, zf + 1.0 + o, u1, v1);
        t.vertex_uv(xf + 1.0 - r, yf + 1.0 + o, zf + 1.0 + o, u1, v0);
        t.vertex_uv(xf + 1.0 - r, yf + 1.0 + o, zf + 0.0 - o, u0, v0);
        t.vertex_uv(xf + 1.0 - r, yf + 0.0 - o, zf + 0.0 - o, u0, v1);
    }
    if face == 3 {
        t.vertex_uv(xf + 1.0 + o, yf + 0.0 - o, zf + r, u1, v1);
        t.vertex_uv(xf + 1.0 + o, yf + 1.0 + o, zf + r, u1, v0);
        t.vertex_uv(xf + 0.0 - o, yf + 1.0 + o, zf + r, u0, v0);
        t.vertex_uv(xf + 0.0 - o, yf + 0.0 - o, zf + r, u0, v1);
    }
    if face == 2 {
        t.vertex_uv(xf + 1.0 + o, yf + 1.0 + o, zf + 1.0 - r, u0, v0);
        t.vertex_uv(xf + 1.0 + o, yf + 0.0 - o, zf + 1.0 - r, u0, v1);
        t.vertex_uv(xf + 0.0 - o, yf + 0.0 - o, zf + 1.0 - r, u1, v1);
        t.vertex_uv(xf + 0.0 - o, yf + 1.0 + o, zf + 1.0 - r, u1, v0);
    }
    true
}

/// 源 `TileRenderer::tesselateRowTexture`（`TileRenderer.cpp:2749-2811`）。
///
/// **32 个输入顶点**（8 组四边形）：先两个 x 方向薄片（x0/x1），再两个 z 方向薄片。
pub fn tesselate_row_texture(
    t: &mut Tesselator,
    tex: i32,
    x: f32,
    y: f32,
    z: f32,
    fixed_texture: Option<i32>,
) {
    let tex = fixed_texture.unwrap_or(tex);
    let xt = ((tex & 0xf) << 4) as f32;
    let yt = (tex & 0xf0) as f32;
    let u0 = xt / 256.0;
    let u1 = (xt + 15.99) / 256.0;
    let v0 = yt / 256.0;
    let v1 = (yt + 15.99) / 256.0;

    // 第一组：x 方向两片（宽 0.5，z 满格）
    let x0 = x + 0.5 - 0.25;
    let x1 = x + 0.5 + 0.25;
    let z0 = z + 0.5 - 0.5;
    let z1 = z + 0.5 + 0.5;

    t.vertex_uv(x0, y + 1.0, z0, u0, v0);
    t.vertex_uv(x0, y + 0.0, z0, u0, v1);
    t.vertex_uv(x0, y + 0.0, z1, u1, v1);
    t.vertex_uv(x0, y + 1.0, z1, u1, v0);

    t.vertex_uv(x0, y + 1.0, z1, u0, v0);
    t.vertex_uv(x0, y + 0.0, z1, u0, v1);
    t.vertex_uv(x0, y + 0.0, z0, u1, v1);
    t.vertex_uv(x0, y + 1.0, z0, u1, v0);

    t.vertex_uv(x1, y + 1.0, z1, u0, v0);
    t.vertex_uv(x1, y + 0.0, z1, u0, v1);
    t.vertex_uv(x1, y + 0.0, z0, u1, v1);
    t.vertex_uv(x1, y + 1.0, z0, u1, v0);

    t.vertex_uv(x1, y + 1.0, z0, u0, v0);
    t.vertex_uv(x1, y + 0.0, z0, u0, v1);
    t.vertex_uv(x1, y + 0.0, z1, u1, v1);
    t.vertex_uv(x1, y + 1.0, z1, u1, v0);

    // 第二组：z 方向两片（宽 0.5，x 满格）
    let x0 = x + 0.5 - 0.5;
    let x1 = x + 0.5 + 0.5;
    let z0 = z + 0.5 - 0.25;
    let z1 = z + 0.5 + 0.25;

    t.vertex_uv(x0, y + 1.0, z0, u0, v0);
    t.vertex_uv(x0, y + 0.0, z0, u0, v1);
    t.vertex_uv(x1, y + 0.0, z0, u1, v1);
    t.vertex_uv(x1, y + 1.0, z0, u1, v0);

    t.vertex_uv(x1, y + 1.0, z0, u0, v0);
    t.vertex_uv(x1, y + 0.0, z0, u0, v1);
    t.vertex_uv(x0, y + 0.0, z0, u1, v1);
    t.vertex_uv(x0, y + 1.0, z0, u1, v0);

    t.vertex_uv(x1, y + 1.0, z1, u0, v0);
    t.vertex_uv(x1, y + 0.0, z1, u0, v1);
    t.vertex_uv(x0, y + 0.0, z1, u1, v1);
    t.vertex_uv(x0, y + 1.0, z1, u1, v0);

    t.vertex_uv(x0, y + 1.0, z1, u0, v0);
    t.vertex_uv(x0, y + 0.0, z1, u0, v1);
    t.vertex_uv(x1, y + 0.0, z1, u1, v1);
    t.vertex_uv(x1, y + 1.0, z1, u1, v0);
}

/// 源 `TileRenderer::tesselateRowInWorld`（`TileRenderer.cpp:1735-1741`）。
pub fn tesselate_row_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    tex: i32,
    fixed_texture: Option<i32>,
) -> bool {
    let br = level.get_brightness(x, y, z);
    t.color_f32_rgb(br, br, br);
    // 源：y - 1 / 16.0f = y - 0.0625f
    tesselate_row_texture(
        t,
        tex,
        x as f32,
        y as f32 - 1.0 / 16.0,
        z as f32,
        fixed_texture,
    );
    true
}

// ═══════════════════════════════════════════════════════════════════════════════
// 水方块（PORT-RENDER-005）
// 源 `TileRenderer.cpp:510-654`（tesselateWaterInWorld）、`:656-682`（getWaterHeight）
// 源 `LiquidTile.h:16-21`（getHeight）
// ═══════════════════════════════════════════════════════════════════════════════

/// 源 `LiquidTile::getHeight(int d)`（`LiquidTile.h:16-21`）。
///
/// `if (d >= 8) d = 0; return (d + 1) / 9.0f`。
pub fn liquid_get_height(d: i32) -> f32 {
    let d = if d >= 8 { 0 } else { d };
    (d + 1) as f32 / 9.0
}

/// 源 `TileRenderer::getWaterHeight`（`TileRenderer.cpp:656-682`）。
///
/// 四角采样（`(x,z), (x,z-1), (x+1,z), (x+1,z-1)`），
/// 顶格同类材质 → 满高 1；同类材质按深度加权（`d >= 8 || d == 0` 时 **×10**）；
/// 非固体邻居计 1 份。
///
/// `is_water`：true 时同类判定为 `MaterialKind::Water`，false 时为 `Lava`。
pub fn get_water_height<L: RenderLevel + ?Sized>(
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    is_water: bool,
) -> f32 {
    let self_kind = if is_water {
        MaterialKind::Water
    } else {
        MaterialKind::Lava
    };

    let mut h = 0.0f32;
    let mut count = 0.0f32;

    for i in 0..4 {
        // 源：xx = x - (i & 1); zz = z - ((i >> 1) & 1)
        let xx = x - (i & 1);
        let zz = z - ((i >> 1) & 1);

        // 顶格是同类液体 → 满高
        if level.get_material_kind(xx, y + 1, zz) == self_kind {
            return 1.0;
        }

        let tm = level.get_material_kind(xx, y, zz);
        if tm == self_kind {
            let d = level.get_data(xx, y, zz);
            if d >= 8 || d == 0 {
                h += liquid_get_height(d) * 10.0;
                count += 10.0;
            }
            h += liquid_get_height(d);
            count += 1.0;
        } else if tm != MaterialKind::Solid {
            h += 1.0;
            count += 1.0;
        }
    }

    1.0 - h / count
}

/// 源 `TileRenderer::tesselateWaterInWorld`（`TileRenderer.cpp:510-654`）。
///
/// # 参数
///
/// - `h`：四角高度 `h0..h3`（调用方经 `getWaterHeight` 计算）
/// - `angle`：坡角，`-1000` 表示无水流（调用方经 `getSlopeAngle` 计算）
/// - `tex_up`：`getTexture(1, data)`（顶面）
/// - `tex_up_slope`：`getTexture(2, data)`（有坡度时的波浪顶面）
/// - `tex_side`：`getTexture(face + 2, data)`，face 0..3 → 索引 2..5
///
/// # 易错点
///
/// 1. 顶面 UV 分母是 **256.5f**（消除大海洋 fp 抖动的刻意设计）；
/// 2. 侧面 `v01/v02` 用 `(1 - h)` 反转，`u1/v1` 减 `0.01f` 防渗色；
/// 3. 侧面亮度取**邻居坐标**，`face < 2 → ×0.8`，`face >= 2 → ×0.6`；
/// 4. 六面全不渲染 → 返回 `false`。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_water_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    h: [f32; 4],
    angle: f32,
    tex_up: i32,
    tex_up_slope: i32,
    tex_side: [i32; 4],
) -> bool {
    use mc_core::mth::{cos, sin};

    let up = level.should_render_face(x, y + 1, z, BlockFace::Up);
    let down = level.should_render_face(x, y - 1, z, BlockFace::Down);
    let dirs = [
        level.should_render_face(x, y, z - 1, BlockFace::North),
        level.should_render_face(x, y, z + 1, BlockFace::South),
        level.should_render_face(x - 1, y, z, BlockFace::West),
        level.should_render_face(x + 1, y, z, BlockFace::East),
    ];

    if !up && !down && !dirs[0] && !dirs[1] && !dirs[2] && !dirs[3] {
        return false;
    }

    let mut changed = false;
    let c10 = 0.5f32;
    let c11 = 1.0f32;
    let c2 = 0.8f32;
    let c3 = 0.6f32;

    let xf = x as f32;
    let yf = y as f32;
    let zf = z as f32;

    // ---- 顶面（UP）----
    if up {
        changed = true;
        let tex = if angle > -999.0 { tex_up_slope } else { tex_up };
        let xt = ((tex & 0xf) << 4) as f32;
        let yt = (tex & 0xf0) as f32;

        let mut uc = (xt + 0.5 * 16.0) / 256.0;
        let mut vc = (yt + 0.5 * 16.0) / 256.0;
        let mut angle = angle;
        if angle < -999.0 {
            angle = 0.0;
        } else {
            uc = (xt + 1.0 * 16.0) / 256.0;
            vc = (yt + 1.0 * 16.0) / 256.0;
        }
        // ★ 分母 256.5f（源刻意设计，勿改）
        let s = (sin(angle) * 8.0) / 256.5;
        let c = (cos(angle) * 8.0) / 256.5;

        let br = level.get_brightness(x, y, z);
        t.color_f32_rgb(c11 * br, c11 * br, c11 * br);
        t.vertex_uv(xf + 0.0, yf + h[0], zf + 0.0, uc - c - s, vc - c + s);
        t.vertex_uv(xf + 0.0, yf + h[1], zf + 1.0, uc - c + s, vc + c + s);
        t.vertex_uv(xf + 1.0, yf + h[2], zf + 1.0, uc + c + s, vc + c - s);
        t.vertex_uv(xf + 1.0, yf + h[3], zf + 0.0, uc + c - s, vc - c - s);
    }

    // ---- 底面（DOWN）----
    if down {
        let br = level.get_brightness(x, y - 1, z);
        t.color_f32_rgb(c10 * br, c10 * br, c10 * br);
        // 水方块形状为满格（源 tt->yy0/yy1 在函数末尾复位为 0/1）
        render_face_down(t, &FaceParams::FULL, xf, yf, zf, tex_side[2], None);
        changed = true;
    }

    // ---- 四个侧面 ----
    for face in 0..4 {
        let (xt_n, zt_n) = match face {
            0 => (x, z - 1),
            1 => (x, z + 1),
            2 => (x - 1, z),
            _ => (x + 1, z),
        };

        let tex = tex_side[face];
        let x_tex = ((tex & 0xf) << 4) as f32;
        let y_tex = (tex & 0xf0) as f32;

        if dirs[face] {
            // 源的高度/坐标映射表（:597-625）
            let (hh0, hh1, x0, x1, z0, z1) = match face {
                0 => (h[0], h[3], xf, xf + 1.0, zf, zf),
                1 => (h[2], h[1], xf + 1.0, xf, zf + 1.0, zf + 1.0),
                2 => (h[1], h[0], xf, xf, zf + 1.0, zf),
                _ => (h[3], h[2], xf + 1.0, xf + 1.0, zf, zf + 1.0),
            };

            changed = true;
            let u0 = (x_tex + 0.0 * 16.0) / 256.0;
            let u1 = (x_tex + 1.0 * 16.0 - 0.01) / 256.0;

            let v01 = (y_tex + (1.0 - hh0) * 16.0) / 256.0;
            let v02 = (y_tex + (1.0 - hh1) * 16.0) / 256.0;
            let v1 = (y_tex + 1.0 * 16.0 - 0.01) / 256.0;

            let mut br = level.get_brightness(xt_n, y, zt_n);
            if face < 2 {
                br *= c2;
            } else {
                br *= c3;
            }

            t.color_f32_rgb(c11 * br, c11 * br, c11 * br);
            t.vertex_uv(x0, yf + hh0, z0, u0, v01);
            t.vertex_uv(x1, yf + hh1, z1, u1, v02);
            t.vertex_uv(x1, yf + 0.0, z1, u1, v1);
            t.vertex_uv(x0, yf + 0.0, z0, u0, v1);
        }
    }

    changed
}

// ═══════════════════════════════════════════════════════════════════════════════
// 仙人掌/栅栏/栅栏门（PORT-RENDER-006）
// 源 `TileRenderer.cpp:1088-1195`（cactus）、`:1197-1250`（fence）、`:1252-1445`（gate）
// 源 `FenceTile.h:102-114`（connectsTo）、`FenceGateTile.h:89-95`（isOpen/getDirection）
// ═══════════════════════════════════════════════════════════════════════════════

/// 源 `Direction` 常量（`Direction.h:10-13`）。
pub mod direction {
    pub const SOUTH: i32 = 0;
    pub const WEST: i32 = 1;
    pub const NORTH: i32 = 2;
    pub const EAST: i32 = 3;
}

/// 源 `FenceGateTile::isOpen(data)`（`FenceGateTile.h:89-91`）：`(data & 4) != 0`。
pub fn fence_gate_is_open(data: i32) -> bool {
    (data & 4) != 0
}

/// 源 `FenceGateTile::getDirection(data)`（`FenceGateTile.h:93-95`）：`data & 3`。
pub fn fence_gate_direction(data: i32) -> i32 {
    data & 3
}

/// 源 `FenceTile::connectsTo(level, x, y, z)`（`FenceTile.h:102-114`）。
///
/// 邻居是同类栅栏或栅栏门 → 连接；邻居方块「固体且 cube 形状且非植物」→ 连接。
/// `self_id` 为栅栏自身 id，`fence_gate_id` 为栅栏门 id。
pub fn fence_connects_to<L: RenderLevel + ?Sized>(
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    self_id: i32,
    fence_gate_id: i32,
) -> bool {
    let tile = level.get_tile(x, y, z);
    if tile == self_id || tile == fence_gate_id {
        return true;
    }
    if tile > 0 {
        return level.can_fence_connect(tile);
    }
    false
}

/// 源 `TileRenderer::tesselateCactusInWorld`（`TileRenderer.cpp:1096-1195`）。
///
/// 与普通方块相同的六面亮度逻辑，**侧面内缩 1/16**：
/// NORTH +z、SOUTH -z、WEST +x、EAST -x（渲染前 add，渲染后复位）。
/// DOWN/UP 不内缩。颜色来自 `getColor`（调用方解包后传入 r/g/b）。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_cactus_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    r: f32,
    g: f32,
    b: f32,
    no_culling: bool,
    texture: &dyn Fn(BlockFace) -> i32,
    fixed_texture: Option<i32>,
) -> bool {
    let c10 = 0.5f32;
    let c11 = 1.0f32;
    let c2 = 0.8f32;
    let c3 = 0.6f32;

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

    let s = 1.0 / 16.0;
    let xf = x as f32;
    let yf = y as f32;
    let zf = z as f32;

    // 仙人掌形状：1/16 内缩（除 UP 面为 15/16）
    let params = FaceParams::new(
        1.0 / 16.0,
        0.0,
        1.0 / 16.0,
        15.0 / 16.0,
        15.0 / 16.0,
        15.0 / 16.0,
    );

    let center_brightness = level.get_brightness(x, y, z);

    let mut changed = false;

    // DOWN（不内缩）
    if no_culling || level.should_render_face(x, y - 1, z, BlockFace::Down) {
        let br = level.get_brightness(x, y - 1, z);
        t.color_f32_rgb(r10 * br, g10 * br, b10 * br);
        render_face_down(
            t,
            &params,
            xf,
            yf,
            zf,
            texture(BlockFace::Down),
            fixed_texture,
        );
        changed = true;
    }

    // UP（不内缩，双条件亮度替换）
    if no_culling || level.should_render_face(x, y + 1, z, BlockFace::Up) {
        let mut br = level.get_brightness(x, y + 1, z);
        // 仙人掌 yy1 = 15/16 ≠ 1 且非液体 → 替换为中心亮度
        if params.yy1 != 1.0 {
            br = center_brightness;
        }
        t.color_f32_rgb(r11 * br, g11 * br, b11 * br);
        render_face_up(
            t,
            &params,
            xf,
            yf,
            zf,
            texture(BlockFace::Up),
            fixed_texture,
        );
        changed = true;
    }

    // NORTH（+z 内缩）
    if no_culling || level.should_render_face(x, y, z - 1, BlockFace::North) {
        let mut br = level.get_brightness(x, y, z - 1);
        if params.zz0 > 0.0 {
            br = center_brightness;
        }
        t.color_f32_rgb(r2 * br, g2 * br, b2 * br);
        t.add_offset(0.0, 0.0, s);
        render_north(
            t,
            &params,
            xf,
            yf,
            zf,
            texture(BlockFace::North),
            fixed_texture,
        );
        t.add_offset(0.0, 0.0, -s);
        changed = true;
    }

    // SOUTH（-z 内缩）
    if no_culling || level.should_render_face(x, y, z + 1, BlockFace::South) {
        let mut br = level.get_brightness(x, y, z + 1);
        if params.zz1 < 1.0 {
            br = center_brightness;
        }
        t.color_f32_rgb(r2 * br, g2 * br, b2 * br);
        t.add_offset(0.0, 0.0, -s);
        render_south(
            t,
            &params,
            xf,
            yf,
            zf,
            texture(BlockFace::South),
            fixed_texture,
        );
        t.add_offset(0.0, 0.0, s);
        changed = true;
    }

    // WEST（+x 内缩）
    if no_culling || level.should_render_face(x - 1, y, z, BlockFace::West) {
        let mut br = level.get_brightness(x - 1, y, z);
        if params.xx0 > 0.0 {
            br = center_brightness;
        }
        t.color_f32_rgb(r3 * br, g3 * br, b3 * br);
        t.add_offset(s, 0.0, 0.0);
        render_west(
            t,
            &params,
            xf,
            yf,
            zf,
            texture(BlockFace::West),
            fixed_texture,
        );
        t.add_offset(-s, 0.0, 0.0);
        changed = true;
    }

    // EAST（-x 内缩）
    if no_culling || level.should_render_face(x + 1, y, z, BlockFace::East) {
        let mut br = level.get_brightness(x + 1, y, z);
        if params.xx1 < 1.0 {
            br = center_brightness;
        }
        t.color_f32_rgb(r3 * br, g3 * br, b3 * br);
        t.add_offset(-s, 0.0, 0.0);
        render_east(
            t,
            &params,
            xf,
            yf,
            zf,
            texture(BlockFace::East),
            fixed_texture,
        );
        t.add_offset(s, 0.0, 0.0);
        changed = true;
    }

    changed
}

/// 源 `TileRenderer::tesselateFenceInWorld`（`TileRenderer.cpp:1197-1250`）。
///
/// **三段式**：主体（6/16..10/16 柱）+ 上横档（12/16..15/16）+ 下横档（6/16..9/16）。
/// 每段独立 `setShape` 后调用完整的 `tesselateBlockInWorld`。
/// 孤立栅栏（四向无连接）强制 `vertical = true`。
///
/// `connects`：`[l, r, u, d]`（西/东/北/南），由 `fence_connects_to` 计算。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_fence_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    connects: [bool; 4],
    r: f32,
    g: f32,
    b: f32,
    no_culling: bool,
    texture: &dyn Fn(BlockFace) -> i32,
) -> bool {
    // 源恒返回 true
    let changed = true;

    let (l, r_conn, u, d) = (connects[0], connects[1], connects[2], connects[3]);
    // 源：vertical = l||r；horizontal = u||d；两者都假时 vertical 强制为 true
    let vertical = l || r_conn || !(l || r_conn || u || d);
    let horizontal = u || d;

    let pillar_a = 6.0 / 16.0;
    let pillar_b = 10.0 / 16.0;

    let tess_shape = |t: &mut Tesselator, params: FaceParams| {
        tesselate_block_in_world(
            t, level, &params, x, y, z, r, g, b, false, // is_grass
            false, // is_liquid
            no_culling, texture, None,
        );
    };

    // 第一段：主体柱
    tess_shape(
        t,
        FaceParams::new(pillar_a, 0.0, pillar_a, pillar_b, 1.0, pillar_b),
    );

    let a2 = 7.0 / 16.0;
    let b2 = 9.0 / 16.0;
    let x0 = if l { 0.0 } else { a2 };
    let x1 = if r_conn { 1.0 } else { b2 };
    let z0 = if u { 0.0 } else { a2 };
    let z1 = if d { 1.0 } else { b2 };

    // 第二段：上横档（12/16..15/16）
    if vertical {
        tess_shape(t, FaceParams::new(x0, 12.0 / 16.0, a2, x1, 15.0 / 16.0, b2));
    }
    if horizontal {
        tess_shape(t, FaceParams::new(a2, 12.0 / 16.0, z0, b2, 15.0 / 16.0, z1));
    }

    // 第三段：下横档（6/16..9/16）
    if vertical {
        tess_shape(t, FaceParams::new(x0, 6.0 / 16.0, a2, x1, 9.0 / 16.0, b2));
    }
    if horizontal {
        tess_shape(t, FaceParams::new(a2, 6.0 / 16.0, z0, b2, 9.0 / 16.0, z1));
    }

    changed
}

/// 源 `TileRenderer::tesselateFenceGateInWorld`（`TileRenderer.cpp:1252-1445`）。
///
/// **边柱（2 段）永远渲染**；中央板仅关闭时渲染（EAST/WEST 方向 6 段、
/// NORTH/SOUTH 方向 6 段）；**打开时按方向渲染斜向门板（6 段）**。
#[allow(clippy::too_many_arguments)]
pub fn tesselate_fence_gate_in_world<L: RenderLevel + ?Sized>(
    t: &mut Tesselator,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    data: i32,
    r: f32,
    g: f32,
    b: f32,
    no_culling: bool,
    texture: &dyn Fn(BlockFace) -> i32,
) -> bool {
    let is_open = fence_gate_is_open(data);
    let dir = fence_gate_direction(data);

    let h00 = 6.0 / 16.0;
    let h01 = 9.0 / 16.0;
    let h10 = 12.0 / 16.0;
    let h11 = 15.0 / 16.0;
    let h20 = 5.0 / 16.0;
    let h21 = 1.0;

    let tess_shape = |t: &mut Tesselator, params: FaceParams| {
        tesselate_block_in_world(
            t, level, &params, x, y, z, r, g, b, false, false, no_culling, texture, None,
        );
    };

    // 边柱（永远渲染）
    if dir == direction::EAST || dir == direction::WEST {
        let x0 = 7.0 / 16.0;
        let x1 = 9.0 / 16.0;
        tess_shape(t, FaceParams::new(x0, h20, 0.0, x1, h21, 2.0 / 16.0));
        tess_shape(t, FaceParams::new(x0, h20, 14.0 / 16.0, x1, h21, 1.0));
    } else {
        let z0 = 7.0 / 16.0;
        let z1 = 9.0 / 16.0;
        tess_shape(t, FaceParams::new(0.0, h20, z0, 2.0 / 16.0, h21, z1));
        tess_shape(t, FaceParams::new(14.0 / 16.0, h20, z0, 1.0, h21, z1));
    }

    if !is_open {
        // 关闭：中央板
        if dir == direction::EAST || dir == direction::WEST {
            let x0 = 7.0 / 16.0;
            let x1 = 9.0 / 16.0;
            tess_shape(t, FaceParams::new(x0, h00, 6.0 / 16.0, x1, h11, 8.0 / 16.0));
            tess_shape(
                t,
                FaceParams::new(x0, h00, 8.0 / 16.0, x1, h11, 10.0 / 16.0),
            );
            tess_shape(
                t,
                FaceParams::new(x0, h00, 10.0 / 16.0, x1, h01, 14.0 / 16.0),
            );
            tess_shape(
                t,
                FaceParams::new(x0, h10, 10.0 / 16.0, x1, h11, 14.0 / 16.0),
            );
            tess_shape(t, FaceParams::new(x0, h00, 2.0 / 16.0, x1, h01, 6.0 / 16.0));
            tess_shape(t, FaceParams::new(x0, h10, 2.0 / 16.0, x1, h11, 6.0 / 16.0));
        } else {
            let z0 = 7.0 / 16.0;
            let z1 = 9.0 / 16.0;
            tess_shape(t, FaceParams::new(6.0 / 16.0, h00, z0, 8.0 / 16.0, h11, z1));
            tess_shape(
                t,
                FaceParams::new(8.0 / 16.0, h00, z0, 10.0 / 16.0, h11, z1),
            );
            tess_shape(
                t,
                FaceParams::new(10.0 / 16.0, h00, z0, 14.0 / 16.0, h01, z1),
            );
            tess_shape(
                t,
                FaceParams::new(10.0 / 16.0, h10, z0, 14.0 / 16.0, h11, z1),
            );
            tess_shape(t, FaceParams::new(2.0 / 16.0, h00, z0, 6.0 / 16.0, h01, z1));
            tess_shape(t, FaceParams::new(2.0 / 16.0, h10, z0, 6.0 / 16.0, h11, z1));
        }
    } else {
        // 打开：斜向门板
        match dir {
            direction::EAST => {
                let (z00, z01, z10, z11) = (0.0, 2.0 / 16.0, 14.0 / 16.0, 1.0);
                let (x0, x1, x2) = (9.0 / 16.0, 13.0 / 16.0, 15.0 / 16.0);
                tess_shape(t, FaceParams::new(x1, h00, z00, x2, h11, z01));
                tess_shape(t, FaceParams::new(x1, h00, z10, x2, h11, z11));
                tess_shape(t, FaceParams::new(x0, h00, z00, x1, h01, z01));
                tess_shape(t, FaceParams::new(x0, h00, z10, x1, h01, z11));
                tess_shape(t, FaceParams::new(x0, h10, z00, x1, h11, z01));
                tess_shape(t, FaceParams::new(x0, h10, z10, x1, h11, z11));
            }
            direction::WEST => {
                let (z00, z01, z10, z11) = (0.0, 2.0 / 16.0, 14.0 / 16.0, 1.0);
                let (x0, x1, x2) = (1.0 / 16.0, 3.0 / 16.0, 7.0 / 16.0);
                tess_shape(t, FaceParams::new(x0, h00, z00, x1, h11, z01));
                tess_shape(t, FaceParams::new(x0, h00, z10, x1, h11, z11));
                tess_shape(t, FaceParams::new(x1, h00, z00, x2, h01, z01));
                tess_shape(t, FaceParams::new(x1, h00, z10, x2, h01, z11));
                tess_shape(t, FaceParams::new(x1, h10, z00, x2, h11, z01));
                tess_shape(t, FaceParams::new(x1, h10, z10, x2, h11, z11));
            }
            direction::SOUTH => {
                let (x00, x01, x10, x11) = (0.0, 2.0 / 16.0, 14.0 / 16.0, 1.0);
                let (z0, z1, z2) = (9.0 / 16.0, 13.0 / 16.0, 15.0 / 16.0);
                tess_shape(t, FaceParams::new(x00, h00, z1, x01, h11, z2));
                tess_shape(t, FaceParams::new(x10, h00, z1, x11, h11, z2));
                tess_shape(t, FaceParams::new(x00, h00, z0, x01, h01, z1));
                tess_shape(t, FaceParams::new(x10, h00, z0, x11, h01, z1));
                tess_shape(t, FaceParams::new(x00, h10, z0, x01, h11, z1));
                tess_shape(t, FaceParams::new(x10, h10, z0, x11, h11, z1));
            }
            _ => {
                // NORTH
                let (x00, x01, x10, x11) = (0.0, 2.0 / 16.0, 14.0 / 16.0, 1.0);
                let (z0, z1, z2) = (1.0 / 16.0, 3.0 / 16.0, 7.0 / 16.0);
                tess_shape(t, FaceParams::new(x00, h00, z0, x01, h11, z1));
                tess_shape(t, FaceParams::new(x10, h00, z0, x11, h11, z1));
                tess_shape(t, FaceParams::new(x00, h00, z1, x01, h01, z2));
                tess_shape(t, FaceParams::new(x10, h00, z1, x11, h01, z2));
                tess_shape(t, FaceParams::new(x00, h10, z1, x01, h11, z2));
                tess_shape(t, FaceParams::new(x10, h10, z1, x11, h11, z2));
            }
        }
    }

    true
}
