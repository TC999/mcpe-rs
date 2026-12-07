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

    /// 源 `Level::hasChunkAt`。
    fn has_chunk_at(&self, x: i32, y: i32, z: i32) -> bool;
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
