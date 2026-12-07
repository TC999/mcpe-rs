//! 方块碰撞箱与 `Level::getCubes`（源 `world/level/tile/Tile.cpp` + `world/level/Level.cpp`）。
//!
//! 行为规格见 `docs/rewrite/tasks/PORT-WORLD-017.md`。
//!
//! # 范围
//!
//! 本模块只处理**静态**形状（只依赖方块 id 与坐标）。依赖 `level->getData` 或邻居的
//! 动态形状（栅栏、栅栏门、梯子、门、活板门、楼梯、半砖、玻璃板）留待 PORT-WORLD-018。
//!
//! # 关键陷阱
//!
//! 1. 有 **8 个类**的 `getAABB` 恒返回 `NULL`（无碰撞箱），但它们**不是**「所有小方块」：
//!    `Mushroom`(39/40)、`Sapling`(6)、`CropTile`(59)、`StemTile`(105)、`TallGrass`(31)
//!    都**没有**覆写 `getAABB`，因此走 `Tile::getAABB` 的**满格**碰撞箱。
//! 2. `FarmTile`(60) 的 `getAABB` **硬编码满格**，不读 `setShape` 设的 15/16 高度。

use crate::phys::AABB;

/// 源 `Level::DEPTH`。
pub const DEPTH: i32 = 128;

/// `getCubes` 需要的最小 `Level` 接口。
pub trait CollisionLevel {
    /// 源 `Level::getTile`：`y` 越界返回 0。
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8;

    /// 源 `Level::getData`：`y` 越界返回 0。
    ///
    /// 动态形状（栅栏门、梯子、活板门、半砖）依赖它。
    fn get_data(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }

    /// 源 `Level::hasChunkAt`。
    fn has_chunk_at(&self, x: i32, y: i32, z: i32) -> bool;
}

/// 源 `FenceTile::connectsTo` / `ThinFenceTile::attachsTo` 用到的
/// `Tile::isCubeShaped()`（默认 `true`，15 个类覆写为 `false`）。
///
/// 数据来源：逐类解析 `cpp/handheld/src/world/level/tile/*.h`，
/// 见 `docs/rewrite/tasks/PORT-WORLD-018.md` §3.1。
pub fn is_cube_shaped(id: u8) -> bool {
    !matches!(
        id,
        // Bush(37,38) CactusTile(81) FarmTile(60) FenceGateTile(107) FenceTile(85)
        // FireTile(51) LadderTile(65) LiquidTile(8,9,10,11) ReedTile(83)
        // SignTile(63,68) StairTile(53,67,108,109,114,128,156) ThinFenceTile(102)
        // TopSnowTile(78) TorchTile(50) WebTile(30)
        30 | 37
            | 38
            | 50
            | 51
            | 53
            | 60
            | 63
            | 65
            | 67
            | 68
            | 78
            | 81
            | 83
            | 85
            | 102
            | 107
            | 108
            | 109
            | 114
            | 128
            | 156
    )
}

/// 源 `Tile::solid[id]`（即 `isSolidRender()`）。
///
/// 与 `tile_table::is_solid` 的 `NON_SOLID_IDS` 一致，但语义不同：
/// 那个是**渲染**实心，这里是**形状**实心。两者在源中是同一个数组。
pub fn is_solid_render(id: u8) -> bool {
    crate::tile_table::is_solid(id)
}

/// 源 `FenceTile::connectsTo`（`FenceTile.h:102-114`）。
fn fence_connects_to<L: CollisionLevel + ?Sized>(
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    self_id: u8,
) -> bool {
    let tile = level.get_tile(x, y, z);
    if tile == self_id || tile == 107 {
        // 同 id 或 fenceGate
        return true;
    }
    // 源：Tile::tiles[tile] 非空 且 material->isSolidBlocking() 且 isCubeShaped()
    //     ⇒ 返回 material != Material::vegetable
    // vegetable 材质在本版 Tile 表中未使用（无方块注册为 vegetable），故该排除项恒真。
    if tile != 0 && is_solid_blocking(tile) && is_cube_shaped(tile) {
        return true;
    }
    false
}

/// 源 `ThinFenceTile::attachsTo`（`ThinFenceTile.h:125-127`）。
fn thin_fence_attaches_to(tile: u8, self_id: u8) -> bool {
    is_solid_render(tile) || tile == self_id || tile == 20 // glass
}

/// 源 `Material::isSolidBlocking()`：`!neverBuildable && blocksMotion()`。
///
/// 简化判据：方块存在且材质为 Base（非 Gas/Liquid/Decoration）。
fn is_solid_blocking(id: u8) -> bool {
    crate::tile_table::tile(id).is_some_and(|t| t.material.is_solid_blocking())
}

/// 源 `Tile::getAABB` 的静态部分。
///
/// 返回 `None` 对应源返回 `NULL`（该方块无碰撞箱）。
///
/// 注意：本函数**只覆盖静态形状**；动态形状（栅栏/门/楼梯等）当前返回默认满格，
/// 见 `PORT-WORLD-017` §2。
pub fn tile_aabb(id: u8, x: i32, y: i32, z: i32) -> Option<AABB> {
    let fx = x as f32;
    let fy = y as f32;
    let fz = z as f32;

    match id {
        // ---- 恒返回 NULL 的 8 个类 ----
        // Bush.h:45（花 37、玫瑰 38）
        37 | 38 => None,
        // LiquidTile.h:51（水 8/9、岩浆 10/11）
        8..=11 => None,
        // FireTile.h:44（火 51）
        51 => None,
        // WebTile.h:36（蛛网 30）
        30 => None,
        // TorchTile.h:23（火把 50）
        50 => None,
        // SignTile.h:28（告示牌 63、墙牌 68）
        63 | 68 => None,
        // TopSnowTile.h:23（顶层雪 78）
        78 => None,
        // ReedTile.h:61（甘蔗 83）
        83 => None,

        // ---- 静态特殊形状 ----
        // CactusTile.h:45-54：r = 1/16，y0 = y，y1 = y + 1 - r
        81 => {
            let r = 1.0f32 / 16.0;
            Some(AABB::new(
                fx + r,
                fy,
                fz + r,
                fx + 1.0 - r,
                fy + 1.0 - r,
                fz + 1.0 - r,
            ))
        }
        // FarmTile.h:23-31：硬编码满格（**不读** setShape 的 15/16）
        60 => Some(AABB::new(fx, fy, fz, fx + 1.0, fy + 1.0, fz + 1.0)),

        // ---- 默认：Tile.cpp:556-565 的满格 ----
        // 注意 id 0（空气）在源中 Tile::tiles[0] == NULL，调用方应自行跳过；
        // 这里仍返回满格以便调用方按需判断。
        _ => Some(AABB::new(fx, fy, fz, fx + 1.0, fy + 1.0, fz + 1.0)),
    }
}

/// 源 `Tile::addAABBs`（`Tile.cpp:548-554`）。
///
/// `query` 是源里的 `box`；只有 `box->intersects(aabb)` 为真才加入。
/// 注意 `intersects` 的语义是「相接算不相交」。
pub fn add_aabbs(id: u8, x: i32, y: i32, z: i32, query: &AABB, out: &mut Vec<AABB>) {
    // 源：Tile::tiles[0] == NULL ⇒ 空气不产生碰撞箱
    if id == 0 {
        return;
    }
    if let Some(aabb) = tile_aabb(id, x, y, z) {
        if query.intersects(&aabb) {
            out.push(aabb);
        }
    }
}

/// 源 `Level::getCubes`（`Level.cpp:1119-1161`）。
///
/// 三个易错点：
/// 1. 上界是 `floor(box.x1 + 1)`，**先加 1 再取整**
/// 2. y 循环从 `y0 - 1` 起（比 x/z 多一格）
/// 3. 空气（`tiles[0] == NULL`）不产生碰撞箱
pub fn get_cubes<L: CollisionLevel>(level: &L, query: &AABB, out: &mut Vec<AABB>) {
    out.clear();

    let x0 = floor_f32(query.x0);
    let x1 = floor_f32(query.x1 + 1.0);
    let y0 = floor_f32(query.y0);
    let y1 = floor_f32(query.y1 + 1.0);
    let z0 = floor_f32(query.z0);
    let z1 = floor_f32(query.z1 + 1.0);

    for x in x0..x1 {
        for z in z0..z1 {
            // 源：hasChunkAt(x, Level::DEPTH / 2, z)——y 只是为了让边界检查通过
            if !level.has_chunk_at(x, DEPTH / 2, z) {
                continue;
            }
            for y in (y0 - 1)..y1 {
                let id = level.get_tile(x, y, z);
                add_aabbs(id, x, y, z, query, out);
            }
        }
    }
}

/// 源 `Mth::floor`（`Mth.cpp:49-52`）：向负无穷取整。
fn floor_f32(v: f32) -> i32 {
    let i = v as i32;
    if v < i as f32 {
        i - 1
    } else {
        i
    }
}

/// 动态形状：依赖 `data` 与邻居。
///
/// 返回 `None` 表示源返回 `NULL`（无碰撞箱）。
///
/// 本函数只覆盖**单段**形状；`ThinFenceTile` 会产出 1~2 段，见 `add_aabbs_dynamic`。
pub fn tile_aabb_dynamic<L: CollisionLevel + ?Sized>(
    id: u8,
    data: i32,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
) -> Option<AABB> {
    let fx = x as f32;
    let fy = y as f32;
    let fz = z as f32;

    match id {
        // ---- FenceTile.h:30-56（id 85）：y1 = y + 1.5f，超出本格 ----
        85 => {
            let n = fence_connects_to(level, x, y, z - 1, id);
            let s = fence_connects_to(level, x, y, z + 1, id);
            let w = fence_connects_to(level, x - 1, y, z, id);
            let e = fence_connects_to(level, x + 1, y, z, id);

            let mut west = 6.0f32 / 16.0;
            let mut east = 10.0f32 / 16.0;
            let mut north = 6.0f32 / 16.0;
            let mut south = 10.0f32 / 16.0;

            if n {
                north = 0.0;
            }
            if s {
                south = 1.0;
            }
            if w {
                west = 0.0;
            }
            if e {
                east = 1.0;
            }

            Some(AABB::new(
                fx + west,
                fy,
                fz + north,
                fx + east,
                fy + 1.5,
                fz + south,
            ))
        }

        // ---- FenceGateTile.h:32-47（id 107）----
        107 => {
            if is_open_bit(data) {
                return None;
            }
            if data == 2 || data == 3 {
                // NORTH(2) / SOUTH(3)
                Some(AABB::new(
                    fx,
                    fy,
                    fz + 6.0 / 16.0,
                    fx + 1.0,
                    fy + 1.5,
                    fz + 10.0 / 16.0,
                ))
            } else {
                Some(AABB::new(
                    fx + 6.0 / 16.0,
                    fy,
                    fz,
                    fx + 10.0 / 16.0,
                    fy + 1.5,
                    fz + 1.0,
                ))
            }
        }

        // ---- LadderTile.h:22-32（id 65）----
        65 => {
            let r = 2.0f32 / 16.0;
            // 源：dir 不在 {2,3,4,5} 时不调用 setShape，沿用上一次形状（状态泄漏）。
            // 本实现按默认满格处理（PORT-WORLD-018 6 D-1）。
            let (x0, z0, x1, z1) = match data {
                2 => (0.0, 1.0 - r, 1.0, 1.0),
                3 => (0.0, 0.0, 1.0, r),
                4 => (1.0 - r, 0.0, 1.0, 1.0),
                5 => (0.0, 0.0, r, 1.0),
                _ => (0.0, 0.0, 1.0, 1.0),
            };
            Some(AABB::new(fx + x0, fy, fz + z0, fx + x1, fy + 1.0, fz + z1))
        }

        // ---- TrapDoorTile.cpp:52-61（id 96）----
        96 => {
            let r = 3.0f32 / 16.0;
            // 默认：底部薄板
            let (mut x0, mut z0, mut x1, mut y1, mut z1) = (0.0f32, 0.0f32, 1.0f32, r, 1.0f32);
            if is_open_bit(data) {
                match data & 3 {
                    0 => {
                        x0 = 0.0;
                        z0 = 1.0 - r;
                        x1 = 1.0;
                        y1 = 1.0;
                        z1 = 1.0;
                    }
                    1 => {
                        x0 = 0.0;
                        z0 = 0.0;
                        x1 = 1.0;
                        y1 = 1.0;
                        z1 = r;
                    }
                    2 => {
                        x0 = 1.0 - r;
                        z0 = 0.0;
                        x1 = 1.0;
                        y1 = 1.0;
                        z1 = 1.0;
                    }
                    _ => {
                        x0 = 0.0;
                        z0 = 0.0;
                        x1 = r;
                        y1 = 1.0;
                        z1 = 1.0;
                    }
                }
            }
            Some(AABB::new(fx + x0, fy, fz + z0, fx + x1, fy + y1, fz + z1))
        }

        // ---- StoneSlabTile.cpp:23-35（id 43 全砖 / 44 半砖）----
        43 => Some(AABB::new(fx, fy, fz, fx + 1.0, fy + 1.0, fz + 1.0)),
        44 => {
            // TOP_SLOT_BIT = 8
            let upper = (data & 8) != 0;
            if upper {
                Some(AABB::new(fx, fy + 0.5, fz, fx + 1.0, fy + 1.0, fz + 1.0))
            } else {
                Some(AABB::new(fx, fy, fz, fx + 1.0, fy + 0.5, fz + 1.0))
            }
        }

        // 其余走静态表
        _ => tile_aabb(id, x, y, z),
    }
}

/// 源 `isOpen(int data)`：(data & 4) != 0（FenceGateTile.h:89 / TrapDoorTile）。
fn is_open_bit(data: i32) -> bool {
    (data & 4) != 0
}

/// 源 ThinFenceTile::addAABBs（ThinFenceTile.h:56-82，id 102）。
///
/// **两段独立判定**，最多产出 2 个 AABB（孤立玻璃板是十字形）。
fn thin_fence_aabbs<L: CollisionLevel + ?Sized>(
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    query: &AABB,
    out: &mut Vec<AABB>,
) {
    let id = 102u8;
    let n = thin_fence_attaches_to(level.get_tile(x, y, z - 1), id);
    let s = thin_fence_attaches_to(level.get_tile(x, y, z + 1), id);
    let w = thin_fence_attaches_to(level.get_tile(x - 1, y, z), id);
    let e = thin_fence_attaches_to(level.get_tile(x + 1, y, z), id);

    let fx = x as f32;
    let fy = y as f32;
    let fz = z as f32;
    let r7 = 7.0f32 / 16.0;
    let r9 = 9.0f32 / 16.0;

    // 第一段：沿 x 轴的板
    let first = if (w && e) || (!w && !e && !n && !s) {
        Some(AABB::new(fx, fy, fz + r7, fx + 1.0, fy + 1.0, fz + r9))
    } else if w && !e {
        Some(AABB::new(fx, fy, fz + r7, fx + 0.5, fy + 1.0, fz + r9))
    } else if !w && e {
        Some(AABB::new(
            fx + 0.5,
            fy,
            fz + r7,
            fx + 1.0,
            fy + 1.0,
            fz + r9,
        ))
    } else {
        None
    };
    if let Some(b) = first {
        if query.intersects(&b) {
            out.push(b);
        }
    }

    // 第二段：沿 z 轴的板
    let second = if (n && s) || (!w && !e && !n && !s) {
        Some(AABB::new(fx + r7, fy, fz, fx + r9, fy + 1.0, fz + 1.0))
    } else if n && !s {
        Some(AABB::new(fx + r7, fy, fz, fx + r9, fy + 1.0, fz + 0.5))
    } else if !n && s {
        Some(AABB::new(
            fx + r7,
            fy,
            fz + 0.5,
            fx + r9,
            fy + 1.0,
            fz + 1.0,
        ))
    } else {
        None
    };
    if let Some(b) = second {
        if query.intersects(&b) {
            out.push(b);
        }
    }
}

/// 源 Tile::addAABBs 的动态版本：按 id 分派到单段或多段形状。
pub fn add_aabbs_dynamic<L: CollisionLevel + ?Sized>(
    id: u8,
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    query: &AABB,
    out: &mut Vec<AABB>,
) {
    if id == 0 {
        return;
    }
    // ThinFenceTile 覆写了 addAABBs，产 1~2 段
    if id == 102 {
        thin_fence_aabbs(level, x, y, z, query, out);
        return;
    }
    // StairTile 覆写了 addAABBs，最多 3 段
    if is_stairs(id) {
        stair_aabbs(level, x, y, z, query, out);
        return;
    }
    // DoorTile 占 2 格，getAABB 需跨格读 composite data
    if id == 64 || id == 71 {
        if let Some(b) = door_aabb(level, x, y, z) {
            if query.intersects(&b) {
                out.push(b);
            }
        }
        return;
    }
    let data = level.get_data(x, y, z);
    if let Some(b) = tile_aabb_dynamic(id, data, level, x, y, z) {
        if query.intersects(&b) {
            out.push(b);
        }
    }
}

/// 源 Level::getCubes 的动态版本：与 get_cubes 相同，但走 add_aabbs_dynamic。
pub fn get_cubes_dynamic<L: CollisionLevel + ?Sized>(level: &L, query: &AABB, out: &mut Vec<AABB>) {
    out.clear();

    let x0 = floor_f32(query.x0);
    let x1 = floor_f32(query.x1 + 1.0);
    let y0 = floor_f32(query.y0);
    let y1 = floor_f32(query.y1 + 1.0);
    let z0 = floor_f32(query.z0);
    let z1 = floor_f32(query.z1 + 1.0);

    for x in x0..x1 {
        for z in z0..z1 {
            if !level.has_chunk_at(x, DEPTH / 2, z) {
                continue;
            }
            for y in (y0 - 1)..y1 {
                let id = level.get_tile(x, y, z);
                add_aabbs_dynamic(id, level, x, y, z, query, out);
            }
        }
    }
}

// ============================ 阶梯与门（PORT-WORLD-019）============================

/// 源 `StairTile::UPSIDEDOWN_BIT`（`StairTile.h:24`）。
pub const STAIR_UPSIDEDOWN_BIT: i32 = 4;

/// 源 `StairTile::DIR_*"`（`StairTile.h:27-30`）。
pub const STAIR_DIR_EAST: i32 = 0;
pub const STAIR_DIR_WEST: i32 = 1;
pub const STAIR_DIR_SOUTH: i32 = 2;
pub const STAIR_DIR_NORTH: i32 = 3;

/// 源 `StairTile::isStairs`（`StairTile.h:67-69`）。
pub fn is_stairs(id: u8) -> bool {
    matches!(id, 53 | 67 | 108 | 109 | 114 | 128 | 156)
}

/// 源 `StairTile::setBaseShape`（`StairTile.h:57-65`）。
fn stair_base_shape(data: i32, x: i32, y: i32, z: i32) -> AABB {
    let (fx, fy, fz) = (x as f32, y as f32, z as f32);
    if (data & STAIR_UPSIDEDOWN_BIT) != 0 {
        AABB::new(fx, fy + 0.5, fz, fx + 1.0, fy + 1.0, fz + 1.0)
    } else {
        AABB::new(fx, fy, fz, fx + 1.0, fy + 0.5, fz + 1.0)
    }
}

/// 源 `StairTile::isLockAttached`（`StairTile.h:71-78`）。
fn is_lock_attached<L: CollisionLevel + ?Sized>(
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    data: i32,
) -> bool {
    let lock_tile = level.get_tile(x, y, z);
    is_stairs(lock_tile) && level.get_data(x, y, z) == data
}

/// 源 `StairTile::setStepShape`（`StairTile.cpp:20-104`）。
///
/// 返回 `checkInnerPiece`：只有 true 时才尝试第三段（内角）。
fn stair_step_shape<L: CollisionLevel + ?Sized>(level: &L, x: i32, y: i32, z: i32) -> (AABB, bool) {
    let data = level.get_data(x, y, z);
    let dir = data & 0x3;

    let mut bottom = 0.5f32;
    let mut top = 1.0f32;
    if (data & STAIR_UPSIDEDOWN_BIT) != 0 {
        bottom = 0.0;
        top = 0.5;
    }

    let mut west = 0.0f32;
    let mut east = 1.0f32;
    let mut north = 0.0f32;
    let mut south = 0.5f32;
    let mut check_inner_piece = true;

    if dir == STAIR_DIR_EAST {
        west = 0.5;
        south = 1.0;

        let back_tile = level.get_tile(x + 1, y, z);
        let back_data = level.get_data(x + 1, y, z);
        if is_stairs(back_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (back_data & STAIR_UPSIDEDOWN_BIT)
        {
            let back_dir = back_data & 0x3;
            if back_dir == STAIR_DIR_NORTH && !is_lock_attached(level, x, y, z + 1, data) {
                south = 0.5;
                check_inner_piece = false;
            } else if back_dir == STAIR_DIR_SOUTH && !is_lock_attached(level, x, y, z - 1, data) {
                north = 0.5;
                check_inner_piece = false;
            }
        }
    } else if dir == STAIR_DIR_WEST {
        east = 0.5;
        south = 1.0;

        let back_tile = level.get_tile(x - 1, y, z);
        let back_data = level.get_data(x - 1, y, z);
        if is_stairs(back_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (back_data & STAIR_UPSIDEDOWN_BIT)
        {
            let back_dir = back_data & 0x3;
            if back_dir == STAIR_DIR_NORTH && !is_lock_attached(level, x, y, z + 1, data) {
                south = 0.5;
                check_inner_piece = false;
            } else if back_dir == STAIR_DIR_SOUTH && !is_lock_attached(level, x, y, z - 1, data) {
                north = 0.5;
                check_inner_piece = false;
            }
        }
    } else if dir == STAIR_DIR_SOUTH {
        north = 0.5;
        south = 1.0;

        let back_tile = level.get_tile(x, y, z + 1);
        let back_data = level.get_data(x, y, z + 1);
        if is_stairs(back_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (back_data & STAIR_UPSIDEDOWN_BIT)
        {
            let back_dir = back_data & 0x3;
            if back_dir == STAIR_DIR_WEST && !is_lock_attached(level, x + 1, y, z, data) {
                east = 0.5;
                check_inner_piece = false;
            } else if back_dir == STAIR_DIR_EAST && !is_lock_attached(level, x - 1, y, z, data) {
                west = 0.5;
                check_inner_piece = false;
            }
        }
    } else if dir == STAIR_DIR_NORTH {
        // ⚠️ 源此处**不覆盖** west/east/north/south 的初值，
        // 沿用函数开头的 (0, 1, 0, .5)（见 PORT-WORLD-019 RISK-1）。
        let back_tile = level.get_tile(x, y, z - 1);
        let back_data = level.get_data(x, y, z - 1);
        if is_stairs(back_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (back_data & STAIR_UPSIDEDOWN_BIT)
        {
            let back_dir = back_data & 0x3;
            if back_dir == STAIR_DIR_WEST && !is_lock_attached(level, x + 1, y, z, data) {
                east = 0.5;
                check_inner_piece = false;
            } else if back_dir == STAIR_DIR_EAST && !is_lock_attached(level, x - 1, y, z, data) {
                west = 0.5;
                check_inner_piece = false;
            }
        }
    }

    let (fx, fy, fz) = (x as f32, y as f32, z as f32);
    (
        AABB::new(
            fx + west,
            fy + bottom,
            fz + north,
            fx + east,
            fy + top,
            fz + south,
        ),
        check_inner_piece,
    )
}

/// 源 `StairTile::setInnerPieceShape`（`StairTile.cpp:110-196`）。
///
/// 初值 `(west, east, north, south) = (0, .5, .5, 1)`，看**前方**邻接楼梯。
fn stair_inner_piece_shape<L: CollisionLevel + ?Sized>(
    level: &L,
    x: i32,
    y: i32,
    z: i32,
) -> Option<AABB> {
    let data = level.get_data(x, y, z);
    let dir = data & 0x3;

    let mut bottom = 0.5f32;
    let mut top = 1.0f32;
    if (data & STAIR_UPSIDEDOWN_BIT) != 0 {
        bottom = 0.0;
        top = 0.5;
    }

    let mut west = 0.0f32;
    let mut east = 0.5f32;
    let mut north = 0.5f32;
    let mut south = 1.0f32;
    let mut has_inner_piece = false;

    if dir == STAIR_DIR_EAST {
        // 源 StairTile.cpp:129-143：**不覆盖** west/east，直接用初值 (0, .5)
        let front_tile = level.get_tile(x - 1, y, z);
        let front_data = level.get_data(x - 1, y, z);
        if is_stairs(front_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (front_data & STAIR_UPSIDEDOWN_BIT)
        {
            let front_dir = front_data & 0x3;
            if front_dir == STAIR_DIR_NORTH && !is_lock_attached(level, x + 1, y, z, data) {
                north = 0.0;
                south = 0.5;
                has_inner_piece = true;
            } else if front_dir == STAIR_DIR_SOUTH && !is_lock_attached(level, x - 1, y, z, data) {
                north = 0.5;
                south = 1.0;
                has_inner_piece = true;
            }
        }
    } else if dir == STAIR_DIR_WEST {
        let front_tile = level.get_tile(x + 1, y, z);
        let front_data = level.get_data(x + 1, y, z);
        if is_stairs(front_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (front_data & STAIR_UPSIDEDOWN_BIT)
        {
            west = 0.5;
            east = 1.0;
            let front_dir = front_data & 0x3;
            if front_dir == STAIR_DIR_NORTH && !is_lock_attached(level, x, y, z - 1, data) {
                north = 0.0;
                south = 0.5;
                has_inner_piece = true;
            } else if front_dir == STAIR_DIR_SOUTH && !is_lock_attached(level, x, y, z + 1, data) {
                north = 0.5;
                south = 1.0;
                has_inner_piece = true;
            }
        }
    } else if dir == STAIR_DIR_SOUTH {
        let front_tile = level.get_tile(x, y, z - 1);
        let front_data = level.get_data(x, y, z - 1);
        if is_stairs(front_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (front_data & STAIR_UPSIDEDOWN_BIT)
        {
            north = 0.0;
            south = 0.5;
            let front_dir = front_data & 0x3;
            if front_dir == STAIR_DIR_WEST && !is_lock_attached(level, x - 1, y, z, data) {
                has_inner_piece = true;
            } else if front_dir == STAIR_DIR_EAST && !is_lock_attached(level, x + 1, y, z, data) {
                west = 0.5;
                east = 1.0;
                has_inner_piece = true;
            }
        }
    } else if dir == STAIR_DIR_NORTH {
        let front_tile = level.get_tile(x, y, z + 1);
        let front_data = level.get_data(x, y, z + 1);
        if is_stairs(front_tile)
            && (data & STAIR_UPSIDEDOWN_BIT) == (front_data & STAIR_UPSIDEDOWN_BIT)
        {
            let front_dir = front_data & 0x3;
            if front_dir == STAIR_DIR_WEST && !is_lock_attached(level, x - 1, y, z, data) {
                has_inner_piece = true;
            } else if front_dir == STAIR_DIR_EAST && !is_lock_attached(level, x + 1, y, z, data) {
                west = 0.5;
                east = 1.0;
                has_inner_piece = true;
            }
        }
    }

    if has_inner_piece {
        let (fx, fy, fz) = (x as f32, y as f32, z as f32);
        Some(AABB::new(
            fx + west,
            fy + bottom,
            fz + north,
            fx + east,
            fy + top,
            fz + south,
        ))
    } else {
        None
    }
}

/// 源 `StairTile::addAABBs`（`StairTile.h:104-117`）：最多 3 段。
pub fn stair_aabbs<L: CollisionLevel + ?Sized>(
    level: &L,
    x: i32,
    y: i32,
    z: i32,
    query: &AABB,
    out: &mut Vec<AABB>,
) {
    let data = level.get_data(x, y, z);

    // 第 1 段：底座
    let base = stair_base_shape(data, x, y, z);
    if query.intersects(&base) {
        out.push(base);
    }

    // 第 2 段：台阶
    let (step, check_inner_piece) = stair_step_shape(level, x, y, z);
    if query.intersects(&step) {
        out.push(step);
    }

    // 第 3 段：内角（可选）
    if check_inner_piece {
        if let Some(inner) = stair_inner_piece_shape(level, x, y, z) {
            if query.intersects(&inner) {
                out.push(inner);
            }
        }
    }
}

/// 源 `DoorTile` 的位掩码（`DoorTile.h:20-25`）。
pub const DOOR_UPPER_BIT: i32 = 8;
const DOOR_C_DIR_MASK: i32 = 3;
const DOOR_C_OPEN_MASK: i32 = 4;
const DOOR_C_LOWER_DATA_MASK: i32 = 7;
const DOOR_C_RIGHT_HINGE_MASK: i32 = 16;

/// 源 `DoorTile::getCompositeData`（`DoorTile.cpp:214-230`）。
///
/// **跨格读取**：门占 2 格。上格的 bit0 是铰链，下格的 bit0 是方向——
/// 上下格 data 位语义不同（见 PORT-WORLD-019 RISK-2）。
pub fn door_composite_data<L: CollisionLevel + ?Sized>(level: &L, x: i32, y: i32, z: i32) -> i32 {
    let data = level.get_data(x, y, z);
    let is_upper = (data & DOOR_UPPER_BIT) != 0;
    let (lower_data, upper_data) = if is_upper {
        (level.get_data(x, y - 1, z), data)
    } else {
        (data, level.get_data(x, y + 1, z))
    };

    let is_right_hinge = (upper_data & 1) != 0;
    (lower_data & DOOR_C_LOWER_DATA_MASK)
        | if is_upper { 8 } else { 0 }
        | if is_right_hinge { 16 } else { 0 }
}

/// 源 `DoorTile::setShape`（`DoorTile.cpp:77-104`）。
fn door_shape(composite_data: i32, x: i32, y: i32, z: i32) -> AABB {
    let r = 3.0f32 / 16.0;
    let (fx, fy, fz) = (x as f32, y as f32, z as f32);
    let dir = composite_data & DOOR_C_DIR_MASK;
    let open = (composite_data & DOOR_C_OPEN_MASK) != 0;
    let has_right_hinge = (composite_data & DOOR_C_RIGHT_HINGE_MASK) != 0;

    // 默认：占据 2 格高（setShape(0, 0, 0, 1, 2, 1)）
    let (mut x0, mut x1, mut y1, mut z0, mut z1) = (0.0f32, 1.0f32, 2.0f32, 0.0f32, 1.0f32);
    if dir == 0 {
        if open {
            if !has_right_hinge {
                x0 = 0.0;
                x1 = 1.0;
                y1 = 1.0;
                z0 = 0.0;
                z1 = r;
            } else {
                x0 = 0.0;
                x1 = 1.0;
                y1 = 1.0;
                z0 = 1.0 - r;
                z1 = 1.0;
            }
        } else {
            x0 = 0.0;
            x1 = r;
            y1 = 1.0;
            z0 = 0.0;
            z1 = 1.0;
        }
    } else if dir == 1 {
        if open {
            if !has_right_hinge {
                x0 = 1.0 - r;
                x1 = 1.0;
                y1 = 1.0;
                z0 = 0.0;
                z1 = 1.0;
            } else {
                x0 = 0.0;
                x1 = r;
                y1 = 1.0;
                z0 = 0.0;
                z1 = 1.0;
            }
        } else {
            x0 = 0.0;
            x1 = 1.0;
            y1 = 1.0;
            z0 = 0.0;
            z1 = r;
        }
    } else if dir == 2 {
        if open {
            if !has_right_hinge {
                x0 = 0.0;
                x1 = 1.0;
                y1 = 1.0;
                z0 = 1.0 - r;
                z1 = 1.0;
            } else {
                x0 = 0.0;
                x1 = 1.0;
                y1 = 1.0;
                z0 = 0.0;
                z1 = r;
            }
        } else {
            x0 = 1.0 - r;
            x1 = 1.0;
            y1 = 1.0;
            z0 = 0.0;
            z1 = 1.0;
        }
    } else if dir == 3 {
        if open {
            if !has_right_hinge {
                x0 = 0.0;
                x1 = r;
                y1 = 1.0;
                z0 = 0.0;
                z1 = 1.0;
            } else {
                x0 = 1.0 - r;
                x1 = 1.0;
                y1 = 1.0;
                z0 = 0.0;
                z1 = 1.0;
            }
        } else {
            x0 = 0.0;
            x1 = 1.0;
            y1 = 1.0;
            z0 = 1.0 - r;
            z1 = 1.0;
        }
    }

    AABB::new(fx + x0, fy, fz + z0, fx + x1, fy + y1, fz + z1)
}

/// 源 `DoorTile::getAABB`（`DoorTile.cpp:68-71`）：单段。
pub fn door_aabb<L: CollisionLevel + ?Sized>(level: &L, x: i32, y: i32, z: i32) -> Option<AABB> {
    let composite = door_composite_data(level, x, y, z);
    Some(door_shape(composite, x, y, z))
}
